//! How busy this PC is, and what keeps it busy. The widget measures that itself. A program
//! that knows better names for what is running can do it instead: it replaces a small file
//! every 5 seconds. README.md describes the format.

use crate::meter::Meter;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Below the home directory.
const FILE: &str = ".local/state/heavy-gate/pc.json";
/// An older file means that the program has stopped.
const MAX_AGE_SECONDS: f64 = 30.0;

#[derive(Deserialize)]
struct Reading {
    /// When it was measured, in seconds since 1970.
    t: f64,
    #[serde(flatten)]
    load: Load,
}

/// The renderer gets it under the same names as in the file.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Load {
    pub cpu: Cpu,
    pub ram: Ram,
    pub gpu: Option<Gpu>,
    /// Tasks that can't start until there is more free memory. Only another program can
    /// know them.
    pub waiting: Option<Vec<Task>>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Cpu {
    pub pct: f64,
    #[serde(default = "logical_cores")]
    pub cores: f64,
    pub top: Vec<User>,
}

fn logical_cores() -> f64 {
    std::thread::available_parallelism().map_or(1.0, |cores| cores.get() as f64)
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Ram {
    pub used_mb: f64,
    pub total_mb: f64,
    pub top: Vec<User>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Gpu {
    /// Not every graphics card tells it.
    pub temp: Option<f64>,
    pub pct: f64,
    #[serde(default)]
    pub top: Vec<GpuUser>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct GpuUser {
    pub who: String,
    pub what: String,
    pub pct: f64,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct User {
    pub who: String,
    /// The program that uses most of it.
    pub what: String,
    pub cores: f64,
    pub mb: f64,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Task {
    who: String,
    what: String,
    since: f64,
}

#[derive(Default)]
pub struct Reader {
    /// Only once it is needed.
    meter: Option<Meter>,
}

impl Reader {
    /// `None` if Windows doesn't tell.
    pub fn read(&mut self) -> Option<Load> {
        read_file(&crate::home_dir().join(FILE), Utc::now().timestamp() as f64)
            .or_else(|| self.meter.get_or_insert_with(Meter::open).read())
    }
}

/// `None` if no other program measures this PC.
fn read_file(path: &Path, now: f64) -> Option<Load> {
    // Twice, as the first attempt may meet the file while it is being replaced.
    let raw = std::fs::read(path).or_else(|_| std::fs::read(path)).ok()?;
    let reading: Reading = serde_json::from_slice(&raw).ok()?;
    ((now - reading.t).abs() <= MAX_AGE_SECONDS).then_some(reading.load)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_a_current_reading_only() {
        let path = std::env::temp_dir().join(format!("pc-{}.json", std::process::id()));
        let read = |now| read_file(&path, now);
        assert_eq!(read(1000.0), None);

        let user = serde_json::json!({ "who": "쇼핑몰", "what": "node", "cores": 2.5, "mb": 9216 });
        let mut file = serde_json::json!({
            "t": 1000.4,
            "cpu": { "pct": 98, "pct_1m": 97, "cores": 128, "top": [user] },
            "ram": { "used_mb": 71680, "total_mb": 128659, "top": [user] },
            "gpu": { "temp": 60, "pct": 79, "used_mb": 15663, "total_mb": 32607 },
            "waiting": [{ "who": "쇼핑몰", "what": "app-build", "since": 900.0 }]
        });
        std::fs::write(&path, file.to_string()).unwrap();
        let load = read(1003.0).unwrap();
        assert_eq!((load.cpu.pct, load.cpu.top[0].who.as_str()), (98.0, "쇼핑몰"));
        assert_eq!(load.cpu.cores, 128.0);
        assert_eq!((load.ram.top[0].cores, load.ram.top[0].mb), (2.5, 9216.0));
        let gpu = load.gpu.unwrap();
        assert_eq!((gpu.temp, gpu.top.len()), (Some(60.0), 0));
        assert_eq!(load.waiting.unwrap()[0].since, 900.0);
        // The program has stopped.
        assert_eq!(read(1031.0), None);

        file["cpu"].as_object_mut().unwrap().remove("cores");
        file["gpu"]["top"] = serde_json::json!([{ "who": "a", "what": "b", "pct": 58, "mb": 1 }]);
        std::fs::write(&path, file.to_string()).unwrap();
        let load = read(1003.0).unwrap();
        assert!(load.cpu.cores >= 1.0);
        assert_eq!(load.gpu.unwrap().top[0].pct, 58.0);

        file["gpu"] = serde_json::Value::Null;
        std::fs::write(&path, file.to_string()).unwrap();
        assert_eq!(read(1003.0).unwrap().gpu, None);
        std::fs::write(&path, "{").unwrap();
        assert_eq!(read(1003.0), None);
        std::fs::remove_file(&path).unwrap();
    }
}
