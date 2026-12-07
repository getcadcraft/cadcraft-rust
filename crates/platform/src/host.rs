//! The `std` backend: what the host (and the normal test suite) uses.
//!
//! It exists so the same API the SerenityOS backend implements is exercised by `cargo test` on the
//! developer machine; a port whose only implementation is the exotic one cannot be tested.

use super::{DirEntry, Error, Metadata, OpenOptions, Result, SeekFrom};
use std::io::{Read, Seek, Write};
use std::string::{String, ToString};
use std::vec::Vec;

pub fn errno_text(errno: i32) -> &'static str {
    // Linux numbers; the SerenityOS backend uses SerenityOS's table instead.
    match errno {
        2 => "no such file or directory",
        9 => "bad file descriptor",
        13 => "permission denied",
        17 => "file exists",
        20 => "not a directory",
        21 => "is a directory",
        24 => "too many open files",
        28 => "no space left on device",
        32 => "broken pipe",
        _ => "I/O error",
    }
}

fn err(e: std::io::Error) -> Error {
    Error::new(e.raw_os_error(), "I/O error")
}

#[derive(Debug)]
pub struct File(std::fs::File);

impl File {
    pub fn open(path: &str, opts: OpenOptions) -> Result<Self> {
        let mut o = std::fs::OpenOptions::new();
        o.read(opts.read).write(opts.write).append(opts.append).create(opts.create).truncate(opts.truncate);
        o.open(path).map(File).map_err(err)
    }
    pub fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        self.0.read(buf).map_err(err)
    }
    pub fn write(&mut self, buf: &[u8]) -> Result<usize> {
        self.0.write(buf).map_err(err)
    }
    pub fn seek(&mut self, from: SeekFrom) -> Result<u64> {
        let p = match from {
            SeekFrom::Start(n) => std::io::SeekFrom::Start(n),
            SeekFrom::End(n) => std::io::SeekFrom::End(n),
            SeekFrom::Current(n) => std::io::SeekFrom::Current(n),
        };
        self.0.seek(p).map_err(err)
    }
    pub fn flush(&mut self) -> Result<()> {
        self.0.flush().map_err(err)
    }
    pub fn metadata(&self) -> Result<Metadata> {
        let m = self.0.metadata().map_err(err)?;
        Ok(Metadata { is_file: m.is_file(), is_dir: m.is_dir(), is_symlink: m.file_type().is_symlink(), len: m.len() })
    }
}

pub fn metadata(path: &str) -> Result<Metadata> {
    let m = std::fs::symlink_metadata(path).map_err(err)?;
    Ok(Metadata { is_file: m.is_file(), is_dir: m.is_dir(), is_symlink: m.file_type().is_symlink(), len: m.len() })
}

pub fn read_dir(path: &str) -> Result<Vec<DirEntry>> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(path).map_err(err)? {
        let e = e.map_err(err)?;
        out.push(DirEntry { name: e.file_name().to_string_lossy().to_string(), is_dir: e.path().is_dir() });
    }
    Ok(out)
}

pub fn create_dir(path: &str) -> Result<()> {
    std::fs::create_dir(path).map_err(err)
}

pub fn remove_file(path: &str) -> Result<()> {
    std::fs::remove_file(path).map_err(err)
}

pub fn rename(from: &str, to: &str) -> Result<()> {
    std::fs::rename(from, to).map_err(err)
}

pub fn monotonic_ms() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let start = *START.get_or_init(std::time::Instant::now);
    u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
}

pub fn unix_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

pub fn sleep_ms(ms: u64) {
    std::thread::sleep(std::time::Duration::from_millis(ms));
}

pub fn args() -> Vec<String> {
    std::env::args().skip(1).collect()
}

pub fn var(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

pub fn write_fd(fd: i32, bytes: &[u8]) {
    use std::io::Write as _;
    match fd {
        1 => {
            let mut out = std::io::stdout().lock();
            let _ = out.write_all(bytes);
            let _ = out.flush();
        }
        _ => {
            let mut err = std::io::stderr().lock();
            let _ = err.write_all(bytes);
            let _ = err.flush();
        }
    }
}
