// Prints the sizes and offsets of the C structs that `serenity-sys` mirrors.
//
// Built against SerenityOS's real headers (the source tree is passed with -I), so the
// numbers come from the C compiler reading the same declarations the OS itself uses.
// The Rust side (`rust/layout_probe`) prints the same fields from `serenity-sys`, and
// `compare.sh` diffs the two. Both are x86_64 LP64, so the host gcc measures the same
// ABI the target uses.

#include <stdio.h>
#include <stddef.h>
#include <stdint.h>
#include <sys/types.h>
#include <sys/stat.h>
#include <dirent.h>
#include <pthread.h>
#include <time.h>
#include <poll.h>
#include <signal.h>
#include <fcntl.h>
#include <errno.h>
#include <sys/mman.h>

#define SZ(T) printf("size %-16s %zu\n", #T, sizeof(T))

int main(void)
{
    SZ(struct stat);
    printf("off  stat.st_dev      %zu\n", offsetof(struct stat, st_dev));
    printf("off  stat.st_ino      %zu\n", offsetof(struct stat, st_ino));
    printf("off  stat.st_mode     %zu\n", offsetof(struct stat, st_mode));
    printf("off  stat.st_nlink    %zu\n", offsetof(struct stat, st_nlink));
    printf("off  stat.st_uid      %zu\n", offsetof(struct stat, st_uid));
    printf("off  stat.st_gid      %zu\n", offsetof(struct stat, st_gid));
    printf("off  stat.st_rdev     %zu\n", offsetof(struct stat, st_rdev));
    printf("off  stat.st_size     %zu\n", offsetof(struct stat, st_size));
    printf("off  stat.st_blksize  %zu\n", offsetof(struct stat, st_blksize));
    printf("off  stat.st_blocks   %zu\n", offsetof(struct stat, st_blocks));
    printf("off  stat.st_atim     %zu\n", offsetof(struct stat, st_atim));

    SZ(struct dirent);
    printf("off  dirent.d_ino     %zu\n", offsetof(struct dirent, d_ino));
    printf("off  dirent.d_off     %zu\n", offsetof(struct dirent, d_off));
    printf("off  dirent.d_reclen  %zu\n", offsetof(struct dirent, d_reclen));
    printf("off  dirent.d_type    %zu\n", offsetof(struct dirent, d_type));
    printf("off  dirent.d_name    %zu\n", offsetof(struct dirent, d_name));

    SZ(struct timespec);
    printf("off  timespec.tv_sec  %zu\n", offsetof(struct timespec, tv_sec));
    printf("off  timespec.tv_nsec %zu\n", offsetof(struct timespec, tv_nsec));

    SZ(struct tm);

    SZ(pthread_mutex_t);
    printf("off  mutex.lock       %zu\n", offsetof(pthread_mutex_t, lock));
    printf("off  mutex.owner      %zu\n", offsetof(pthread_mutex_t, owner));
    printf("off  mutex.level      %zu\n", offsetof(pthread_mutex_t, level));
    printf("off  mutex.type       %zu\n", offsetof(pthread_mutex_t, type));

    SZ(pthread_cond_t);
    SZ(pthread_t);
    SZ(pthread_key_t);
    SZ(pthread_once_t);

    SZ(struct pollfd);
    SZ(sigset_t);
    SZ(struct sigaction);
    SZ(siginfo_t);
    SZ(stack_t);
    SZ(mode_t);
    SZ(off_t);
    SZ(ino_t);
    SZ(dev_t);
    SZ(nlink_t);
    SZ(blkcnt_t);
    SZ(blksize_t);
    SZ(time_t);

    printf("val  O_RDONLY         %d\n", O_RDONLY);
    printf("val  O_WRONLY         %d\n", O_WRONLY);
    printf("val  O_RDWR           %d\n", O_RDWR);
    printf("val  O_CREAT          %d\n", O_CREAT);
    printf("val  O_TRUNC          %d\n", O_TRUNC);
    printf("val  O_APPEND         %d\n", O_APPEND);
    printf("val  O_DIRECTORY      %d\n", O_DIRECTORY);
    printf("val  O_CLOEXEC        %d\n", O_CLOEXEC);
    printf("val  ENOENT           %d\n", ENOENT);
    printf("val  EAGAIN           %d\n", EAGAIN);
    printf("val  EEXIST           %d\n", EEXIST);
    printf("val  EISDIR           %d\n", EISDIR);
    printf("val  EDEADLK          %d\n", EDEADLK);
    printf("val  S_IFMT           %o\n", (unsigned)S_IFMT);
    printf("val  S_IFREG          %o\n", (unsigned)S_IFREG);
    printf("val  CLOCK_MONOTONIC  %d\n", (int)CLOCK_MONOTONIC);
    printf("val  SIGTERM          %d\n", SIGTERM);
    printf("val  SIGWINCH         %d\n", SIGWINCH);
    printf("val  POLLIN           %d\n", (int)POLLIN);
    printf("val  MAP_ANONYMOUS    %d\n", MAP_ANONYMOUS);
    return 0;
}
