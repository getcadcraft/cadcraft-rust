//! Prints the Rust-side sizes and offsets of every struct in `serenity-sys`, in the same
//! format as `../layout.c`, so `compare.sh` can diff the two mechanically.
//!
//! Built for the host (x86_64 LP64), which has the same data model as SerenityOS x86_64, so
//! a mismatch means the binding is wrong, not that the host differs.

use core::mem::{offset_of, size_of};
use serenity_sys::types::{blkcnt_t, blksize_t, dev_t, ino_t, mode_t, nlink_t, off_t, pthread_key_t, pthread_once_t, pthread_t, time_t};
use serenity_sys::{DIR, errno, fcntl, fs, mman, poll, pthread, signal, time};

fn sz<T>() -> usize {
    size_of::<T>()
}

fn main() {
    println!("size {:<16} {}", "struct stat", sz::<fs::stat>());
    println!("off  {:<16} {}", "stat.st_dev", offset_of!(fs::stat, st_dev));
    println!("off  {:<16} {}", "stat.st_ino", offset_of!(fs::stat, st_ino));
    println!("off  {:<16} {}", "stat.st_mode", offset_of!(fs::stat, st_mode));
    println!("off  {:<16} {}", "stat.st_nlink", offset_of!(fs::stat, st_nlink));
    println!("off  {:<16} {}", "stat.st_uid", offset_of!(fs::stat, st_uid));
    println!("off  {:<16} {}", "stat.st_gid", offset_of!(fs::stat, st_gid));
    println!("off  {:<16} {}", "stat.st_rdev", offset_of!(fs::stat, st_rdev));
    println!("off  {:<16} {}", "stat.st_size", offset_of!(fs::stat, st_size));
    println!("off  {:<16} {}", "stat.st_blksize", offset_of!(fs::stat, st_blksize));
    println!("off  {:<16} {}", "stat.st_blocks", offset_of!(fs::stat, st_blocks));
    println!("off  {:<16} {}", "stat.st_atim", offset_of!(fs::stat, st_atim));

    println!("size {:<16} {}", "struct dirent", sz::<fs::dirent>());
    println!("off  {:<16} {}", "dirent.d_ino", offset_of!(fs::dirent, d_ino));
    println!("off  {:<16} {}", "dirent.d_off", offset_of!(fs::dirent, d_off));
    println!("off  {:<16} {}", "dirent.d_reclen", offset_of!(fs::dirent, d_reclen));
    println!("off  {:<16} {}", "dirent.d_type", offset_of!(fs::dirent, d_type));
    println!("off  {:<16} {}", "dirent.d_name", offset_of!(fs::dirent, d_name));

    println!("size {:<16} {}", "struct timespec", sz::<fs::timespec>());
    println!("off  {:<16} {}", "timespec.tv_sec", offset_of!(fs::timespec, tv_sec));
    println!("off  {:<16} {}", "timespec.tv_nsec", offset_of!(fs::timespec, tv_nsec));

    println!("size {:<16} {}", "struct tm", sz::<time::tm>());

    println!("size {:<16} {}", "pthread_mutex_t", sz::<pthread::pthread_mutex_t>());
    println!("off  {:<16} {}", "mutex.lock", offset_of!(pthread::pthread_mutex_t, lock));
    println!("off  {:<16} {}", "mutex.owner", offset_of!(pthread::pthread_mutex_t, owner));
    println!("off  {:<16} {}", "mutex.level", offset_of!(pthread::pthread_mutex_t, level));
    println!("off  {:<16} {}", "mutex.type", offset_of!(pthread::pthread_mutex_t, type_));

    println!("size {:<16} {}", "pthread_cond_t", sz::<pthread::pthread_cond_t>());
    println!("size {:<16} {}", "pthread_t", sz::<pthread_t>());
    println!("size {:<16} {}", "pthread_key_t", sz::<pthread_key_t>());
    println!("size {:<16} {}", "pthread_once_t", sz::<pthread_once_t>());

    println!("size {:<16} {}", "struct pollfd", sz::<poll::pollfd>());
    println!("size {:<16} {}", "sigset_t", sz::<signal::sigset_t>());
    println!("size {:<16} {}", "struct sigaction", sz::<signal::sigaction>());
    println!("size {:<16} {}", "siginfo_t", sz::<signal::siginfo_t>());
    println!("size {:<16} {}", "stack_t", sz::<signal::stack_t>());
    println!("size {:<16} {}", "mode_t", sz::<mode_t>());
    println!("size {:<16} {}", "off_t", sz::<off_t>());
    println!("size {:<16} {}", "ino_t", sz::<ino_t>());
    println!("size {:<16} {}", "dev_t", sz::<dev_t>());
    println!("size {:<16} {}", "nlink_t", sz::<nlink_t>());
    println!("size {:<16} {}", "blkcnt_t", sz::<blkcnt_t>());
    println!("size {:<16} {}", "blksize_t", sz::<blksize_t>());
    println!("size {:<16} {}", "time_t", sz::<time_t>());

    println!("val  {:<16} {}", "O_RDONLY", fcntl::O_RDONLY);
    println!("val  {:<16} {}", "O_WRONLY", fcntl::O_WRONLY);
    println!("val  {:<16} {}", "O_RDWR", fcntl::O_RDWR);
    println!("val  {:<16} {}", "O_CREAT", fcntl::O_CREAT);
    println!("val  {:<16} {}", "O_TRUNC", fcntl::O_TRUNC);
    println!("val  {:<16} {}", "O_APPEND", fcntl::O_APPEND);
    println!("val  {:<16} {}", "O_DIRECTORY", fcntl::O_DIRECTORY);
    println!("val  {:<16} {}", "O_CLOEXEC", fcntl::O_CLOEXEC);
    println!("val  {:<16} {}", "ENOENT", errno::ENOENT);
    println!("val  {:<16} {}", "EAGAIN", errno::EAGAIN);
    println!("val  {:<16} {}", "EEXIST", errno::EEXIST);
    println!("val  {:<16} {}", "EISDIR", errno::EISDIR);
    println!("val  {:<16} {}", "EDEADLK", errno::EDEADLK);
    println!("val  {:<16} {:o}", "S_IFMT", fs::S_IFMT);
    println!("val  {:<16} {:o}", "S_IFREG", fs::S_IFREG);
    println!("val  {:<16} {}", "CLOCK_MONOTONIC", time::CLOCK_MONOTONIC);
    println!("val  {:<16} {}", "SIGTERM", signal::SIGTERM);
    println!("val  {:<16} {}", "SIGWINCH", signal::SIGWINCH);
    println!("val  {:<16} {}", "POLLIN", poll::POLLIN);
    println!("val  {:<16} {}", "MAP_ANONYMOUS", mman::MAP_ANONYMOUS);

    // Keep the opaque DIR type referenced: it must exist for the signatures to make sense.
    let _opaque: Option<*mut DIR> = None;
}
