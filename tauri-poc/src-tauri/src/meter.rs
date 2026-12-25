//! Measures this PC like the Task Manager does: with what Windows knows about every process
//! and about every graphics card, whoever made it. That needs no special rights.

use crate::pc::{Cpu, Gpu, GpuUser, Load, Ram, User};
use std::collections::HashMap;
use std::ffi::c_void;
use std::time::{Duration, Instant};
use windows_sys::core::w;
use windows_sys::Wdk::Graphics::Direct3D::{
    D3DKMTCloseAdapter, D3DKMTOpenAdapterFromLuid, D3DKMTQueryAdapterInfo,
    KMTQAITYPE_ADAPTERPERFDATA, D3DKMT_ADAPTER_PERFDATA, D3DKMT_CLOSEADAPTER,
    D3DKMT_OPENADAPTERFROMLUID, D3DKMT_QUERYADAPTERINFO,
};
use windows_sys::Wdk::System::SystemInformation::{
    NtQuerySystemInformation, SystemProcessInformation,
};
use windows_sys::Win32::Foundation::{LUID, STATUS_INFO_LENGTH_MISMATCH, UNICODE_STRING};
use windows_sys::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
    PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE,
    PDH_HCOUNTER, PDH_HQUERY,
};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::{GetActiveProcessorCount, ALL_PROCESSOR_GROUPS};

/// Every share is an average since the look before. In less time than this it would jump
/// about, after more it says nothing about now.
const GAP: std::ops::Range<Duration> = Duration::from_secs(1)..Duration::from_secs(20);
/// How many users are named.
const TOP: usize = 5;
/// Its processor time is what nobody used.
const IDLE: u32 = 0;

pub struct Meter {
    engines: Option<Engines>,
    before: Option<Look>,
}

struct Look {
    at: Instant,
    processes: HashMap<u32, Process>,
}

/// What one process or several of them use.
#[derive(Clone, Copy, Default)]
struct Use {
    cores: f64,
    mb: f64,
    /// Percent of the graphics card.
    gpu: f64,
}

impl Meter {
    pub fn open() -> Meter {
        Meter { engines: Engines::open(), before: None }
    }

    /// `None` if Windows doesn't tell.
    pub fn read(&mut self) -> Option<Load> {
        let is_recent = |look: &Look| look.at.elapsed() < GAP.end;
        let before = match self.before.take().filter(is_recent) {
            Some(before) => before,
            None => self.look()?,
        };
        std::thread::sleep(GAP.start.saturating_sub(before.at.elapsed()));
        let after = self.look()?;
        let load = self.compare(&before, &after);
        self.before = Some(after);
        load
    }

    fn look(&self) -> Option<Look> {
        if let Some(engines) = &self.engines {
            engines.look();
        }
        Some(Look { at: Instant::now(), processes: processes()? })
    }

    fn compare(&self, before: &Look, after: &Look) -> Option<Load> {
        let seconds = (after.at - before.at).as_secs_f64();
        let cores_used = |pid: &u32, process: &Process| {
            // Windows gives the number of an ended process to a new one.
            let earlier = before.processes.get(pid).filter(|earlier| earlier.born == process.born);
            let spent = process.spent - earlier.map_or(0, |earlier| earlier.spent);
            spent as f64 / 1e7 / seconds
        };
        let cores = f64::from(unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) });
        let idle_cores = cores_used(&IDLE, after.processes.get(&IDLE)?);

        let busiest = self.engines.as_ref().and_then(|engines| busiest_engine(&engines.uses()));
        let mut uses: HashMap<_, Use> = HashMap::new();
        for (pid, process) in after.processes.iter().filter(|(pid, _)| **pid != IDLE) {
            let total = uses.entry((process.owner(), process.name.as_str())).or_default();
            total.cores += cores_used(pid, process);
            total.mb += process.mb;
            total.gpu += busiest.as_ref().and_then(|busiest| busiest.users.get(pid)).unwrap_or(&0.0);
        }
        let user = |(who, what, uses): (&str, &str, Use)| User {
            who: who.into(),
            what: what.into(),
            cores: uses.cores,
            mb: uses.mb,
        };
        let (used_mb, total_mb) = memory();
        Some(Load {
            cpu: Cpu {
                pct: ((1.0 - idle_cores / cores) * 100.0).clamp(0.0, 100.0),
                cores,
                top: biggest(&uses, |uses| uses.cores).into_iter().map(user).collect(),
            },
            ram: Ram {
                used_mb,
                total_mb,
                top: biggest(&uses, |uses| uses.mb).into_iter().map(user).collect(),
            },
            gpu: busiest.map(|busiest| Gpu {
                temp: busiest.card.temperature(),
                pct: busiest.percent.min(100.0),
                top: biggest(&uses, |uses| uses.gpu)
                    .into_iter()
                    .filter(|(.., uses)| uses.gpu >= 0.5)
                    .map(|(who, what, uses)| GpuUser { who: who.into(), what: what.into(), pct: uses.gpu })
                    .collect(),
            }),
            waiting: None,
        })
    }
}

/// The owners that use most, each with its program that uses most of that.
fn biggest<'a>(
    uses: &HashMap<(&'a str, &'a str), Use>,
    amount: fn(&Use) -> f64,
) -> Vec<(&'a str, &'a str, Use)> {
    let mut owners: HashMap<&str, (&str, Use, f64)> = HashMap::new();
    for ((who, what), program) in uses {
        let (main, total, most) = owners.entry(who).or_insert((what, Use::default(), 0.0));
        total.cores += program.cores;
        total.mb += program.mb;
        total.gpu += program.gpu;
        if amount(program) > *most {
            (*main, *most) = (what, amount(program));
        }
    }
    let mut rows: Vec<_> = owners.into_iter().map(|(who, (main, total, _))| (who, main, total)).collect();
    rows.sort_by(|a, b| amount(&b.2).total_cmp(&amount(&a.2)));
    rows.truncate(TOP);
    rows
}

// ---- processes and memory

struct Process {
    /// Without `.exe`.
    name: String,
    is_windows: bool,
    born: i64,
    /// Time on the processor, in 100 ns.
    spent: i64,
    /// What would be free again if it ended.
    mb: f64,
}

impl Process {
    /// The many programs that come with Windows count as one.
    fn owner(&self) -> &str {
        if self.is_windows { "Windows" } else { &self.name }
    }
}

/// The beginning of what Windows tells about a process.
#[repr(C)]
struct Entry {
    /// Bytes to the next one, 0 in the last one.
    next: u32,
    _threads: u32,
    private_bytes: u64,
    _faults: [u32; 2],
    _cycles: u64,
    born: i64,
    user: i64,
    kernel: i64,
    name: UNICODE_STRING,
    _priority: i32,
    pid: usize,
}

fn processes() -> Option<HashMap<u32, Process>> {
    // As numbers of 8 bytes, because that is how the entries are aligned.
    let mut table: Vec<u64> = Vec::new();
    let mut length = 1 << 20;
    loop {
        table.resize(length as usize / 8, 0);
        let room = (table.len() * 8) as u32;
        let to = table.as_mut_ptr().cast();
        match unsafe { NtQuerySystemInformation(SystemProcessInformation, to, room, &mut length) } {
            0 => break,
            // Until the next attempt there may be more of them.
            STATUS_INFO_LENGTH_MISMATCH => length += length / 4,
            _ => return None,
        }
    }
    let windows_folder = windows_folder();
    let mut found = HashMap::new();
    let mut at: *const u8 = table.as_ptr().cast();
    loop {
        let entry = unsafe { &*at.cast::<Entry>() };
        let pid = entry.pid as u32;
        let name = unsafe { text(&entry.name) };
        let name = name.strip_suffix(".exe").or(name.strip_suffix(".EXE")).unwrap_or(&name);
        found.insert(pid, Process {
            name: name.into(),
            is_windows: is_windows(name, &image_path(pid), &windows_folder),
            born: entry.born,
            spent: entry.user + entry.kernel,
            mb: entry.private_bytes as f64 / f64::from(1 << 20),
        });
        if entry.next == 0 {
            return Some(found);
        }
        at = unsafe { at.add(entry.next as usize) };
    }
}

unsafe fn text(from: &UNICODE_STRING) -> String {
    if from.Buffer.is_null() {
        return String::new();
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(from.Buffer, from.Length as usize / 2))
}

/// Where the file of a process is, as `\Device\HarddiskVolume3\Windows\explorer.exe`. Asking
/// the process itself is not allowed for those of other users.
fn image_path(pid: u32) -> String {
    const PROCESS_ID_INFORMATION: i32 = 88;
    #[repr(C)]
    struct Question {
        pid: usize,
        path: UNICODE_STRING,
    }
    let mut room = [0u16; 1024];
    let path = UNICODE_STRING {
        Length: 0,
        MaximumLength: size_of_val(&room) as u16,
        Buffer: room.as_mut_ptr(),
    };
    let mut question = Question { pid: pid as usize, path };
    let length = size_of::<Question>() as u32;
    let asked = (&raw mut question).cast();
    let status = unsafe {
        NtQuerySystemInformation(PROCESS_ID_INFORMATION, asked, length, std::ptr::null_mut())
    };
    if status == 0 { unsafe { text(&question.path) } } else { String::new() }
}

/// Without the drive, in small letters: `windows\`.
fn windows_folder() -> String {
    let folder = std::env::var("SystemRoot").unwrap_or_default().to_lowercase();
    format!("{}\\", folder.split_once('\\').map_or("windows", |(_, folder)| folder))
}

fn is_windows(name: &str, path: &str, windows_folder: &str) -> bool {
    match path.splitn(4, '\\').nth(3) {
        Some(file) => file.to_lowercase().starts_with(windows_folder),
        // Parts of the system have no file. Neither has what runs in WSL and Docker, which
        // is one process for Windows.
        None => !name.starts_with("vmmem"),
    }
}

/// Used and all of it, in MB.
fn memory() -> (f64, f64) {
    let mut status = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe { GlobalMemoryStatusEx(&mut status) };
    let mb = |bytes: u64| (bytes >> 20) as f64;
    (mb(status.ullTotalPhys - status.ullAvailPhys), mb(status.ullTotalPhys))
}

// ---- graphics cards

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
struct Card {
    luid: (u32, u32),
    /// Several cards can work as one.
    index: u32,
}

impl Card {
    /// In °C. Not every driver tells.
    fn temperature(self) -> Option<f64> {
        let mut open = D3DKMT_OPENADAPTERFROMLUID {
            AdapterLuid: LUID { HighPart: self.luid.0 as i32, LowPart: self.luid.1 },
            hAdapter: 0,
        };
        let mut data = D3DKMT_ADAPTER_PERFDATA { PhysicalAdapterIndex: self.index, ..Default::default() };
        let status = unsafe {
            if D3DKMTOpenAdapterFromLuid(&mut open) != 0 {
                return None;
            }
            let status = D3DKMTQueryAdapterInfo(&mut D3DKMT_QUERYADAPTERINFO {
                hAdapter: open.hAdapter,
                Type: KMTQAITYPE_ADAPTERPERFDATA,
                pPrivateDriverData: (&raw mut data).cast::<c_void>(),
                PrivateDriverDataSize: size_of_val(&data) as u32,
            });
            D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: open.hAdapter });
            status
        };
        (status == 0 && data.Temperature > 0).then(|| f64::from(data.Temperature) / 10.0)
    }
}

/// The parts of the graphics cards that work at the same time, like the one for 3D and the
/// one for videos, and how long each process has kept each of them busy.
struct Engines {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
}

#[derive(Debug, PartialEq)]
struct EngineUse {
    pid: u32,
    card: Card,
    engine: u32,
    percent: f64,
}

impl Engines {
    fn open() -> Option<Engines> {
        let path = w!("\\GPU Engine(*)\\Utilization Percentage");
        let (mut query, mut counter) = (std::ptr::null_mut(), std::ptr::null_mut());
        let is_open = unsafe {
            PdhOpenQueryW(std::ptr::null(), 0, &mut query) == 0
                && PdhAddEnglishCounterW(query, path, 0, &mut counter) == 0
        };
        is_open.then_some(Engines { query, counter })
    }

    fn look(&self) {
        unsafe { PdhCollectQueryData(self.query) };
    }

    /// Between the last two looks.
    fn uses(&self) -> Vec<EngineUse> {
        let (mut size, mut count) = (0, 0);
        let mut items: Vec<PDH_FMT_COUNTERVALUE_ITEM_W> = Vec::new();
        let get = |size: &mut u32, count: &mut u32, to: *mut PDH_FMT_COUNTERVALUE_ITEM_W| unsafe {
            PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, size, count, to)
        };
        // First only how much room it needs: also for the names, which stand behind the items.
        get(&mut size, &mut count, std::ptr::null_mut());
        items.reserve(size as usize / size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>() + 1);
        if get(&mut size, &mut count, items.as_mut_ptr()) != 0 {
            return Vec::new();
        }
        unsafe { items.set_len(count as usize) };
        // A process that has just begun has no value yet.
        let is_known = |item: &&PDH_FMT_COUNTERVALUE_ITEM_W| {
            matches!(item.FmtValue.CStatus, PDH_CSTATUS_VALID_DATA | PDH_CSTATUS_NEW_DATA)
        };
        items
            .iter()
            .filter(is_known)
            .filter_map(|item| unsafe {
                let length = (0..).take_while(|i| *item.szName.add(*i) != 0).count();
                let name = String::from_utf16_lossy(std::slice::from_raw_parts(item.szName, length));
                engine_use(&name, item.FmtValue.Anonymous.doubleValue)
            })
            .collect()
    }
}

/// From `pid_4711_luid_0x00000000_0x00012BAC_phys_0_eng_3_engtype_Copy`.
fn engine_use(name: &str, percent: f64) -> Option<EngineUse> {
    let parts: Vec<&str> = name.split('_').collect();
    let ["pid", pid, "luid", high, low, "phys", index, "eng", engine, ..] = parts[..] else {
        return None;
    };
    let hex = |text: &str| u32::from_str_radix(text.strip_prefix("0x")?, 16).ok();
    Some(EngineUse {
        pid: pid.parse().ok()?,
        card: Card { luid: (hex(high)?, hex(low)?), index: index.parse().ok()? },
        engine: engine.parse().ok()?,
        percent,
    })
}

struct BusiestEngine {
    card: Card,
    percent: f64,
    /// Percent by process.
    users: HashMap<u32, f64>,
}

/// It stands for all: a card that is full of 3D work is full, even if it could play a video.
fn busiest_engine(uses: &[EngineUse]) -> Option<BusiestEngine> {
    let mut engines: HashMap<(Card, u32), f64> = HashMap::new();
    for one in uses {
        *engines.entry((one.card, one.engine)).or_default() += one.percent;
    }
    // While all of them rest it is always the same one.
    let (busiest, percent) =
        engines.into_iter().max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))?;
    let mut users: HashMap<u32, f64> = HashMap::new();
    for one in uses.iter().filter(|one| (one.card, one.engine) == busiest) {
        *users.entry(one.pid).or_default() += one.percent;
    }
    Some(BusiestEngine { card: busiest.0, percent, users })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_who_uses_most() {
        let used = |cores, mb| Use { cores, mb, gpu: 0.0 };
        let uses = HashMap::from([
            (("Windows", "svchost"), used(0.5, 900.0)),
            (("Windows", "powershell"), used(2.0, 100.0)),
            (("chrome", "chrome"), used(1.5, 4000.0)),
            (("node", "node"), used(3.0, 500.0)),
        ]);
        let names = |amount| {
            let rows = biggest(&uses, amount);
            rows.iter().map(|(who, what, uses)| (*who, *what, amount(uses))).collect::<Vec<_>>()
        };
        assert_eq!(
            names(|uses| uses.cores),
            [("node", "node", 3.0), ("Windows", "powershell", 2.5), ("chrome", "chrome", 1.5)]
        );
        assert_eq!(names(|uses| uses.mb)[1], ("Windows", "svchost", 1000.0));
    }

    #[test]
    fn tells_what_comes_with_windows() {
        let is_windows = |name, path| is_windows(name, path, "windows\\");
        assert!(is_windows("explorer", "\\Device\\HarddiskVolume3\\WINDOWS\\explorer.exe"));
        assert!(is_windows("Memory Compression", "MemCompression"));
        assert!(is_windows("System", ""));
        assert!(!is_windows("node", "\\Device\\HarddiskVolume3\\Program Files\\nodejs\\node.exe"));
        assert!(!is_windows("tool", "\\Device\\HarddiskVolume3\\windows-tools\\tool.exe"));
        assert!(!is_windows("vmmemWSL", "vmmemWSL"));
    }

    #[test]
    fn the_busiest_engine_stands_for_the_card() {
        let one = |name: &str, percent| engine_use(name, percent).unwrap();
        let uses = [
            one("pid_10_luid_0x00000000_0x00012BAC_phys_0_eng_0_engtype_3D", 30.0),
            one("pid_20_luid_0x00000000_0x00012BAC_phys_0_eng_0_engtype_3D", 25.0),
            one("pid_10_luid_0x00000000_0x00012BAC_phys_0_eng_5_engtype_VideoDecode", 40.0),
            one("pid_30_luid_0x00000000_0x000196F8_phys_0_eng_0_engtype_3D", 50.0),
        ];
        let busiest = busiest_engine(&uses).unwrap();
        assert_eq!(busiest.card, Card { luid: (0, 0x12BAC), index: 0 });
        assert_eq!(busiest.percent, 55.0);
        assert_eq!(busiest.users, HashMap::from([(10, 30.0), (20, 25.0)]));

        assert!(busiest_engine(&[]).is_none());
        assert_eq!(engine_use("_Total", 1.0), None);
    }

    /// This one asks Windows.
    #[test]
    fn measures_this_pc() {
        let load = Meter::open().read().unwrap();
        let share = |part: f64, whole: f64| part > 0.0 && part <= whole;
        assert!((0.0..=100.0).contains(&load.cpu.pct));
        assert!(share(load.ram.used_mb, load.ram.total_mb));
        assert_eq!((load.cpu.top.len(), load.ram.top.len()), (TOP, TOP));
        assert!(share(load.ram.top[0].mb, load.ram.used_mb));
        assert!(load.cpu.top.iter().all(|user| user.cores <= load.cpu.cores));
        assert!(load.ram.top.iter().any(|user| user.who == "Windows"));
    }
}
