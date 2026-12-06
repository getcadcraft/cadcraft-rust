//! The hardware report preview (0.12.1 `compute/report.js` `hardwarePayload`, shell `shell.hw.*`): the exact object the
//! app would send, shown in Settings › Hardware specs so a person can read it before sharing. This port is the desktop
//! app, so the report carries the machine's own facts: the operating system and architecture, the processor count, the
//! memory (read from `/proc/meminfo` when the system has it) and the app and version. No network code and no
//! account: the switch only decides whether a future sender may use it, and nothing here sends.
//!
//! The object keeps the reference's shape (`v`, `app`, `build`, `surface`, `os`, `browser`, `browser_major`, `tier`,
//! `facts`, `screen`) so a report from this window can be read by the same page; `facts.arch` is this port's addition and
//! `gpu`/`webgl2` stay null (the window has no WebGPU adapter query at this level).

use serde_json::{Value, json};

/// The report format version (`REPORT_VERSION`).
pub const REPORT_VERSION: u32 = 1;

/// What the window knows about this machine and build.
#[derive(Clone, Debug, PartialEq)]
pub struct Facts {
    /// the app slug ("cadcraft")
    pub app: String,
    /// the build's version or commit ("0.12.1", "dev")
    pub build: String,
    /// the operating system family, in the reference's names: windows, linux, macos, android, ios, chromeos
    pub os: String,
    /// the target architecture
    pub arch: String,
    /// processor cores available to this process
    pub cores: Option<u32>,
    /// memory in whole GiB, one decimal as the reference's `memoryGB`
    pub memory_gb: Option<f64>,
    /// the length unit / the edition ("desktop")
    pub surface: String,
    /// whether the page is isolated (always false for a desktop window)
    pub isolated: bool,
}

impl Default for Facts {
    fn default() -> Self {
        Facts {
            app: "cadcraft".into(),
            build: env!("CARGO_PKG_VERSION").into(),
            os: os_name(std::env::consts::OS),
            arch: std::env::consts::ARCH.to_string(),
            cores: std::thread::available_parallelism().ok().map(|n| n.get() as u32),
            memory_gb: memory_gb(),
            surface: "desktop".into(),
            isolated: false,
        }
    }
}

/// The reference's OS family name for a `std::env::consts::OS`.
pub fn os_name(os: &str) -> String {
    match os {
        "windows" => "windows",
        "macos" => "macos",
        "android" => "android",
        "ios" => "ios",
        other => other,
    }
    .to_string()
}

/// The machine's memory in GiB, from `/proc/meminfo`'s `MemTotal` (Linux) or none. Other systems say nothing rather than
/// guess (the reference's browser probe reads `navigator.deviceMemory`; a desktop window has no such API here).
pub fn memory_gb() -> Option<f64> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = text.lines().find(|l| l.starts_with("MemTotal:"))?;
    let kb = line.split_whitespace().nth(1)?.parse::<f64>().ok()?;
    let gb = kb / 1024.0 / 1024.0;
    gb.is_finite().then(|| (gb * 10.0).round() / 10.0)
}

/// `hardwarePayload(...)`: the object Settings shows ("See exactly what is sent"). Pure: every number is checked finite.
pub fn payload(f: &Facts) -> Value {
    let cores = f.cores.filter(|n| *n > 0);
    let memory = f.memory_gb.filter(|m| m.is_finite() && *m >= 0.0);
    json!({
        "v": REPORT_VERSION,
        "app": f.app,
        "build": f.build,
        "surface": f.surface,
        "os": f.os,
        "browser": "",
        "browser_major": Value::Null,
        "tier": "",
        "facts": {
            "gpu": Value::Null,
            "webgl2": Value::Null,
            "cores": cores,
            "memoryGB": memory,
            "isolated": f.isolated,
            "arch": f.arch,
            "wasm": { "simd": false, "threads": false },
        },
        "screen": { "w": Value::Null, "h": Value::Null, "dpr": Value::Null },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> Facts {
        Facts {
            app: "cadcraft".into(),
            build: "0.12.1".into(),
            os: "linux".into(),
            arch: "x86_64".into(),
            cores: Some(16),
            memory_gb: Some(31.3),
            surface: "desktop".into(),
            isolated: false,
        }
    }

    #[test]
    fn the_preview_has_the_reference_shape_and_the_machines_facts() {
        let v = payload(&facts());
        assert_eq!(v["v"], 1);
        assert_eq!(v["app"], "cadcraft");
        assert_eq!(v["build"], "0.12.1");
        assert_eq!(v["surface"], "desktop");
        assert_eq!(v["os"], "linux");
        assert_eq!(v["facts"]["cores"], 16);
        assert_eq!(v["facts"]["memoryGB"], 31.3);
        assert_eq!(v["facts"]["arch"], "x86_64");
        assert!(v["facts"]["gpu"].is_null());
        assert!(v["facts"]["webgl2"].is_null());
        assert_eq!(v["facts"]["wasm"]["simd"], false);
        assert!(v["screen"]["w"].is_null());
    }

    #[test]
    fn a_machine_that_cannot_say_sends_nothing_it_does_not_know() {
        let mut f = facts();
        f.cores = None;
        f.memory_gb = Some(f64::NAN);
        let v = payload(&f);
        assert!(v["facts"]["cores"].is_null());
        assert!(v["facts"]["memoryGB"].is_null(), "a NaN is never written as a number");
    }

    #[test]
    fn os_names_follow_the_reference() {
        assert_eq!(os_name("linux"), "linux");
        assert_eq!(os_name("macos"), "macos");
        assert_eq!(os_name("windows"), "windows");
        assert_eq!(os_name("freebsd"), "freebsd");
    }
}
