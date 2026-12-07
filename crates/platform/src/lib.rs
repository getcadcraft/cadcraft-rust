//! CadCraft L0: the operating system, behind one small API.
//!
//! One crate knows which OS it is on. `std` is built for SerenityOS from this tree (`ports/serenity`), so this
//! layer is not a `std` substitute: it is the single place where the port names its platform, which is why the
//! layers above stay OS-agnostic and `unsafe`-free. Two backends implement it:
//!
//! - **host**: plain `std`, so the whole API is exercised by the normal test suite;
//! - **SerenityOS**: SerenityOS's libc, through [`serenity_sys`] (`ports/serenity/serenity-sys`).
//!
//! The API is deliberately small and path-based (`&str`), because that is what the callers already do.
//! It is `unsafe`-free: the `unsafe` lives in `serenity-sys`, one audited boundary.

#![deny(unsafe_code)]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable,
    clippy::indexing_slicing
)]

use std::string::String;
use std::vec::Vec;

#[cfg(not(target_os = "serenity"))]
mod host;
#[cfg(target_os = "serenity")]
mod serenity;

#[cfg(not(target_os = "serenity"))]
use host as imp;
#[cfg(target_os = "serenity")]
use serenity as imp;

/// What went wrong, with the OS error number when there was one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// The raw `errno`, when the failure came from the OS.
    pub errno: Option<i32>,
    /// A human-readable description, without the path (callers add it).
    pub message: String,
}

impl Error {
    #[must_use]
    pub fn new(errno: Option<i32>, message: &str) -> Self {
        Self { errno, message: message.into() }
    }
    /// A message for the user: `"<message>: <what the OS says>"`.
    #[must_use]
    pub fn describe(&self) -> String {
        match self.errno {
            Some(e) => std::format!("{}: {}", self.message, errno_text(e)),
            None => self.message.clone(),
        }
    }
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(&self.describe())
    }
}

pub type Result<T> = core::result::Result<T, Error>;

/// The text of an error number, from the platform's own table.
#[must_use]
pub fn errno_text(errno: i32) -> &'static str {
    imp::errno_text(errno)
}

/// How a file is opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OpenOptions {
    pub read: bool,
    pub write: bool,
    pub append: bool,
    pub create: bool,
    pub truncate: bool,
}

impl OpenOptions {
    #[must_use]
    pub fn read_only() -> Self {
        Self { read: true, ..Self::default() }
    }
    #[must_use]
    pub fn write_create_truncate() -> Self {
        Self { write: true, create: true, truncate: true, ..Self::default() }
    }
    #[must_use]
    pub fn append_create() -> Self {
        Self { write: true, append: true, create: true, ..Self::default() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeekFrom {
    Start(u64),
    End(i64),
    Current(i64),
}

/// An open file.
#[derive(Debug)]
pub struct File(imp::File);

impl File {
    pub fn open(path: &str, opts: OpenOptions) -> Result<Self> {
        imp::File::open(path, opts).map(File)
    }
    pub fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        self.0.read(buf)
    }
    pub fn read_exact(&mut self, buf: &mut [u8]) -> Result<()> {
        let mut done = 0;
        while let Some(rest) = buf.get_mut(done..) {
            if rest.is_empty() {
                break;
            }
            let n = self.0.read(rest)?;
            if n == 0 {
                return Err(Error::new(None, "unexpected end of file"));
            }
            done = done.saturating_add(n).min(buf.len());
        }
        Ok(())
    }
    pub fn write_all(&mut self, buf: &[u8]) -> Result<()> {
        let mut done = 0;
        while let Some(rest) = buf.get(done..) {
            if rest.is_empty() {
                break;
            }
            let n = self.0.write(rest)?;
            if n == 0 {
                return Err(Error::new(None, "write returned 0"));
            }
            done = done.saturating_add(n).min(buf.len());
        }
        Ok(())
    }
    pub fn seek(&mut self, from: SeekFrom) -> Result<u64> {
        self.0.seek(from)
    }
    pub fn flush(&mut self) -> Result<()> {
        self.0.flush()
    }
    /// Whether the file has no bytes left (the pair clippy wants beside `len`).
    pub fn is_empty(&mut self) -> Result<bool> {
        Ok(self.len()? == 0)
    }
    pub fn len(&mut self) -> Result<u64> {
        let here = self.0.seek(SeekFrom::Current(0))?;
        let end = self.0.seek(SeekFrom::End(0))?;
        self.0.seek(SeekFrom::Start(here))?;
        Ok(end)
    }
    pub fn metadata(&self) -> Result<Metadata> {
        self.0.metadata()
    }
}

/// What a path is and how big.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Metadata {
    pub is_file: bool,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub len: u64,
}

/// One name in a directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirEntry {
    pub name: String,
    pub is_dir: bool,
}

/// A file's whole contents.
pub fn read(path: &str) -> Result<Vec<u8>> {
    let mut f = File::open(path, OpenOptions::read_only())?;
    let len = f.len()?;
    let mut buf = std::vec![0u8; usize::try_from(len).map_err(|_| Error::new(None, "file too large"))?];
    f.read_exact(&mut buf)?;
    Ok(buf)
}

/// Replace a file's contents (create, truncate, write, flush).
pub fn write(path: &str, bytes: &[u8]) -> Result<()> {
    let mut f = File::open(path, OpenOptions::write_create_truncate())?;
    f.write_all(bytes)?;
    f.flush()
}

pub fn metadata(path: &str) -> Result<Metadata> {
    imp::metadata(path)
}

/// A directory's entries, without `.` and `..`, sorted by name so callers are deterministic.
pub fn read_dir(path: &str) -> Result<Vec<DirEntry>> {
    let mut v = imp::read_dir(path)?;
    v.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(v)
}

pub fn create_dir(path: &str) -> Result<()> {
    imp::create_dir(path)
}

/// `create_dir` for every missing component of `path`.
pub fn create_dir_all(path: &str) -> Result<()> {
    if metadata(path).is_ok_and(|m| m.is_dir) {
        return Ok(());
    }
    // Keep the path absolute: without this the first component of "/tmp/x" would build "tmp/x"
    // relative to the working directory.
    let mut prefix = String::new();
    if path.starts_with('/') {
        prefix.push('/');
    }
    for part in path.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if !prefix.is_empty() && !prefix.ends_with('/') {
            prefix.push('/');
        }
        prefix.push_str(part);
        match metadata(&prefix) {
            Ok(m) if m.is_dir => {}
            Ok(_) => return Err(Error::new(None, "not a directory")),
            Err(_) => create_dir(&prefix)?,
        }
    }
    Ok(())
}

pub fn remove_file(path: &str) -> Result<()> {
    imp::remove_file(path)
}

pub fn rename(from: &str, to: &str) -> Result<()> {
    imp::rename(from, to)
}

/// Milliseconds from an arbitrary fixed point; only differences are meaningful.
pub fn monotonic_ms() -> u64 {
    imp::monotonic_ms()
}

/// Milliseconds since the Unix epoch (wall clock; for timestamps and reports, never for timing).
pub fn unix_ms() -> u64 {
    imp::unix_ms()
}

pub fn sleep_ms(ms: u64) {
    imp::sleep_ms(ms);
}

/// The command line, without the program name.
pub fn args() -> Vec<String> {
    imp::args()
}

pub fn var(name: &str) -> Option<String> {
    imp::var(name)
}

/// Write to standard error; the platform's own error reporting path.
pub fn eprint(s: &str) {
    imp::write_fd(2, s.as_bytes());
}

pub fn print(s: &str) {
    imp::write_fd(1, s.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_a_file() {
        let dir = std::format!("/tmp/cc-platform-{}", monotonic_ms());
        create_dir_all(&dir).expect("mkdir");
        let path = std::format!("{dir}/a.txt");
        write(&path, b"hello").expect("write");
        assert_eq!(read(&path).expect("read"), b"hello");
        assert!(metadata(&path).expect("stat").is_file);
        rename(&path, &std::format!("{dir}/b.txt")).expect("rename");
        assert_eq!(read_dir(&dir).expect("readdir").len(), 1);
        remove_file(&std::format!("{dir}/b.txt")).expect("unlink");
        assert!(read(&path).is_err());
    }

    #[test]
    fn seek_and_len() {
        let dir = std::format!("/tmp/cc-platform-seek-{}", monotonic_ms());
        create_dir_all(&dir).expect("mkdir");
        let path = std::format!("{dir}/a.bin");
        write(&path, b"0123456789").expect("write");
        let mut f = File::open(&path, OpenOptions::read_only()).expect("open");
        assert_eq!(f.len().expect("len"), 10);
        f.seek(SeekFrom::Start(4)).expect("seek");
        let mut b = [0u8; 3];
        f.read_exact(&mut b).expect("read");
        assert_eq!(&b, b"456");
        remove_file(&path).expect("unlink");
    }
}

/// A thin wrapper over `std::sync::OnceLock` the callers already name (`cc_platform::once::Once`).
///
/// Same shape for the calls the port makes (`new`, `get_or_init`, `get`, `set`), so the call sites do not change.
pub mod once {
    /// One value, initialised at most once.
    #[derive(Debug)]
    pub struct Once<T>(std::sync::OnceLock<T>);

    impl<T> Default for Once<T> {
        fn default() -> Self {
            Self::new()
        }
    }

    impl<T> Once<T> {
        #[must_use]
        pub const fn new() -> Self {
            Self(std::sync::OnceLock::new())
        }
        /// The value, initialised by `f` on first use.
        pub fn get_or_init(&self, f: impl FnOnce() -> T) -> &T {
            self.0.get_or_init(f)
        }
        /// The value, if it has been initialised.
        pub fn get(&self) -> Option<&T> {
            self.0.get()
        }
        /// Set the value; a second call changes nothing and returns the value back.
        pub fn set(&self, v: T) -> core::result::Result<(), T> {
            self.0.set(v)
        }
    }
}
