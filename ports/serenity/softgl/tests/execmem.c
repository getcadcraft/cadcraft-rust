/* Mesa spike: which ways of getting executable memory does SerenityOS allow a normal program?
 * llvmpipe compiles shaders to machine code at run time; this decides whether it can work on a stock install. */
#include <errno.h>
#include <fcntl.h>
#include <serenity.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

static const unsigned char code[] = { 0xb8, 0x2a, 0x00, 0x00, 0x00, 0xc3 }; /* mov eax, 42; ret */
typedef int (*fn)(void);

static void result(const char* what, void* p, int failed)
{
    if (failed || p == MAP_FAILED) {
        printf("%-58s REFUSED (%s)\n", what, strerror(errno));
        return;
    }
    printf("%-58s ok, code returned %d\n", what, ((fn)p)());
}

static void file_case(const char* what, const char* path, int fixed)
{
    unsigned char page[4096];
    memset(page, 0xcc, sizeof page);
    memcpy(page, code, sizeof code);
    int fd = open(path, O_WRONLY | O_CREAT | O_TRUNC, 0700);
    if (fd < 0 || write(fd, page, sizeof page) != (ssize_t)sizeof page) {
        printf("%-58s could not write %s (%s)\n", what, path, strerror(errno));
        return;
    }
    close(fd);
    fd = open(path, O_RDONLY);
    void* want = NULL;
    int flags = MAP_PRIVATE;
    if (fixed) {
        /* a JIT must know the address before the code is final: reserve, then map the file over the reservation */
        want = mmap(NULL, 1 << 20, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
        if (want == MAP_FAILED) {
            printf("%-58s could not reserve (%s)\n", what, strerror(errno));
            return;
        }
        want = (char*)want + 65536;
        flags |= MAP_FIXED;
    }
    void* p = mmap(want, 4096, PROT_READ | PROT_EXEC, flags, fd, 0);
    result(what, p, 0);
    close(fd);
    unlink(path);
}

int main(void)
{
    void* p = mmap(NULL, 4096, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    memcpy(p, code, sizeof code);
    result("1 anonymous: write, then mprotect to read+exec", p, mprotect(p, 4096, PROT_READ | PROT_EXEC));

    p = mmap(NULL, 4096, PROT_READ | PROT_WRITE | PROT_EXEC, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (p != MAP_FAILED)
        memcpy(p, code, sizeof code);
    result("2 anonymous: read+write+exec at once", p, 0);

    file_case("3 file in /tmp written, then mapped read+exec", "/tmp/cc-execmem.bin", 0);
    file_case("4 file in /home/anon written, then mapped read+exec", "/home/anon/cc-execmem.bin", 0);
    file_case("5 as 3, at a chosen address inside a reservation", "/tmp/cc-execmem.bin", 1);

    int fd = anon_create(4096, 0);
    if (fd < 0) {
        printf("%-58s anon_create failed (%s)\n", "6 anonymous file", strerror(errno));
    } else {
        void* w = mmap(NULL, 4096, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
        if (w == MAP_FAILED) {
            printf("%-58s could not map for writing (%s)\n", "6 anonymous file", strerror(errno));
        } else {
            memcpy(w, code, sizeof code);
            munmap(w, 4096);
            p = mmap(NULL, 4096, PROT_READ | PROT_EXEC, MAP_SHARED, fd, 0);
            result("6 anonymous file (anon_create): written, unmapped, mapped r+x", p, 0);
        }
    }
    return 0;
}
