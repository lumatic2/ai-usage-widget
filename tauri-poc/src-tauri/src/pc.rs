//! How busy this PC is, and what keeps it busy. The widget doesn't measure that
//! itself: another program replaces a small file every 5 seconds. Without that
//! file there is no PC strip. README.md describes the format.

use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::io::ErrorKind;
use std::path::Path;

/// Below the home directory.
const FILE: &str = ".local/state/heavy-gate/pc.json";
/// An older file means that the program has stopped.
const MAX_AGE_SECONDS: f64 = 30.0;

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Pc {
    /// `None` while nobody is measuring.
    load: Option<Load>,
}

/// The renderer gets it under the same names as in the file.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
struct Load {
    /// When it was measured, in seconds since 1970.
    t: f64,
    cpu: Cpu,
    ram: Ram,
    gpu: Option<Gpu>,
    /// Tasks that can't start until there is more free memory.
    waiting: Vec<Task>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
struct Cpu {
    pct: f64,
    #[serde(default = "logical_cores")]
    cores: f64,
    top: Vec<User>,
}

fn logical_cores() -> f64 {
    std::thread::available_parallelism().map_or(1.0, |cores| cores.get() as f64)
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
struct Ram {
    used_mb: f64,
    total_mb: f64,
    top: Vec<User>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
struct Gpu {
    temp: f64,
    pct: f64,
    /// Not every program can tell who uses the graphics card.
    #[serde(default)]
    top: Vec<GpuUser>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
struct GpuUser {
    who: String,
    what: String,
    pct: f64,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
struct User {
    who: String,
    /// The program that uses most of it.
    what: String,
    cores: f64,
    mb: f64,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
struct Task {
    who: String,
    what: String,
    since: f64,
}

/// `None` if no program measures this PC.
pub fn read() -> Option<Pc> {
    read_at(&crate::home_dir().join(FILE), Utc::now().timestamp() as f64)
}

fn read_at(path: &Path, now: f64) -> Option<Pc> {
    // Twice, as the first attempt may meet the file while it is being replaced.
    let raw = match std::fs::read(path).or_else(|_| std::fs::read(path)) {
        Err(error) if error.kind() == ErrorKind::NotFound => return None,
        raw => raw.unwrap_or_default(),
    };
    let load = serde_json::from_slice(&raw).ok();
    Some(Pc { load: load.filter(|load: &Load| (now - load.t).abs() <= MAX_AGE_SECONDS) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_a_current_reading_only() {
        let path = std::env::temp_dir().join(format!("pc-{}.json", std::process::id()));
        assert_eq!(read_at(&path, 1000.0), None);

        let user = serde_json::json!({ "who": "쇼핑몰", "what": "node", "cores": 2.5, "mb": 9216 });
        let mut file = serde_json::json!({
            "t": 1000.4,
            "cpu": { "pct": 98, "pct_1m": 97, "cores": 128, "top": [user] },
            "ram": { "used_mb": 71680, "total_mb": 128659, "top": [user] },
            "gpu": { "temp": 60, "pct": 79, "used_mb": 15663, "total_mb": 32607 },
            "waiting": [{ "who": "쇼핑몰", "what": "app-build", "since": 900.0 }]
        });
        std::fs::write(&path, file.to_string()).unwrap();
        let load = read_at(&path, 1003.0).unwrap().load.unwrap();
        assert_eq!((load.cpu.pct, load.cpu.top[0].who.as_str()), (98.0, "쇼핑몰"));
        assert_eq!(load.cpu.cores, 128.0);
        assert_eq!((load.ram.top[0].cores, load.ram.top[0].mb), (2.5, 9216.0));
        let gpu = load.gpu.unwrap();
        assert_eq!((gpu.temp, gpu.top.len(), load.waiting[0].since), (60.0, 0, 900.0));
        // The program has stopped.
        assert_eq!(read_at(&path, 1031.0), Some(Pc { load: None }));

        file["cpu"].as_object_mut().unwrap().remove("cores");
        file["gpu"]["top"] = serde_json::json!([{ "who": "a", "what": "b", "pct": 58, "mb": 1 }]);
        std::fs::write(&path, file.to_string()).unwrap();
        let load = read_at(&path, 1003.0).unwrap().load.unwrap();
        assert!(load.cpu.cores >= 1.0);
        assert_eq!(load.gpu.unwrap().top[0].pct, 58.0);

        file["gpu"] = serde_json::Value::Null;
        std::fs::write(&path, file.to_string()).unwrap();
        assert_eq!(read_at(&path, 1003.0).unwrap().load.unwrap().gpu, None);
        std::fs::write(&path, "{").unwrap();
        assert_eq!(read_at(&path, 1003.0), Some(Pc { load: None }));
        std::fs::remove_file(&path).unwrap();
    }
}
