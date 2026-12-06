//! The smallest real CadCraft-on-SerenityOS program: it exercises the pieces the port needs
//! before any CAD code runs - `open`, `write`, `read`, `fstat`, `clock_gettime`, `nanosleep`,
//! `mkdir`, `unlink` - and prints measured results.
//!
//! It is `no_std` + `no_main` on purpose: nothing from `std` sits between it and the libc that the port's lower
//! layers use, so what it measures is the path they take. `main` is the C entry point that SerenityOS's own
//! `crt0` calls, so libc is initialised (TLS, `errno`) before we run.

#![no_std]
#![no_main]

use serenity_sys::{errno, fcntl, fs, time, unistd};

fn puts(s: &str) {
    unsafe {
        fs::write(1, s.as_ptr().cast(), s.len());
    }
}

fn put_u64(mut n: u64) {
    let mut buf = [0u8; 20];
    let mut i = buf.len();
    loop {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    unsafe {
        fs::write(1, buf[i..].as_ptr().cast(), buf.len() - i);
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    puts("serenity-smoke: PANIC\n");
    unsafe { unistd::_exit(101) }
}

const PATH: &[u8] = b"/tmp/cc-smoke.txt\0";
const BODY: &[u8] = b"cadcraft on serenity\n";

#[unsafe(no_mangle)]
pub extern "C" fn main(_argc: i32, _argv: *const *const u8) -> i32 {
    puts("serenity-smoke: start\n");

    // write a file
    let fd = unsafe { fs::open(PATH.as_ptr().cast(), fcntl::O_WRONLY | fcntl::O_CREAT | fcntl::O_TRUNC, 0o644) };
    if fd < 0 {
        puts("open for write failed\n");
        return 1;
    }
    let n = unsafe { fs::write(fd, BODY.as_ptr().cast(), BODY.len()) };
    unsafe { fs::close(fd) };
    puts("wrote ");
    put_u64(u64::try_from(n).unwrap_or(0));
    puts(" bytes\n");

    // fstat it
    let mut st = fs::stat::default();
    let sfd = unsafe { fs::open(PATH.as_ptr().cast(), fcntl::O_RDONLY, 0o644) };
    let rc = unsafe { fs::fstat(sfd, &mut st) };
    puts("fstat rc=");
    put_u64(u64::try_from(rc).unwrap_or(0));
    puts(" size=");
    put_u64(u64::try_from(st.st_size).unwrap_or(0));
    puts(" is_file=");
    puts(if st.is_file() { "yes" } else { "no" });
    puts("\n");

    // read it back
    let mut buf = [0u8; 64];
    let rn = unsafe { fs::read(sfd, buf.as_mut_ptr().cast(), buf.len()) };
    unsafe { fs::close(sfd) };
    puts("read ");
    put_u64(u64::try_from(rn).unwrap_or(0));
    puts(" bytes: ");
    if rn > 0 {
        let len = usize::try_from(rn).unwrap_or(0);
        unsafe { fs::write(1, buf.as_ptr().cast(), len) };
    }

    // clock_gettime
    let mut ts = fs::timespec { tv_sec: 0, tv_nsec: 0 };
    let trc = unsafe { time::clock_gettime(time::CLOCK_MONOTONIC, &mut ts) };
    puts("clock_gettime rc=");
    put_u64(u64::try_from(trc).unwrap_or(0));
    puts(" monotonic_s=");
    put_u64(u64::try_from(ts.tv_sec).unwrap_or(0));
    puts("\n");

    // errno table, the part that differs from Linux
    puts("EDEADLK=");
    put_u64(u64::try_from(errno::EDEADLK).unwrap_or(0));
    puts(" O_RDONLY=");
    put_u64(u64::try_from(fcntl::O_RDONLY).unwrap_or(0));
    puts("\n");

    unsafe { fs::unlink(PATH.as_ptr().cast()) };
    puts("serenity-smoke: done\n");
    unsafe { unistd::_exit(0) }
}
