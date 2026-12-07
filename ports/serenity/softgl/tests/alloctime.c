/* Mesa spike: what does a fresh large block of memory cost on SerenityOS? (a frame allocates several) */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
static volatile unsigned long sink;
static double now_ms(void) { struct timespec ts; clock_gettime(CLOCK_MONOTONIC, &ts); return ts.tv_sec * 1000.0 + ts.tv_nsec / 1e6; }
int main(void)
{
    size_t n = 4u << 20; /* one 1280x800 RGBA frame is 4.1 MB */
    int rounds = 20;
    double a = now_ms();
    for (int i = 0; i < rounds; ++i) { volatile char* p = malloc(n); for (size_t k = 0; k < n; k += 4096) p[k] = (char)i; sink += p[n / 2]; free((void*)p); }
    printf("malloc + touch every page + free of 4 MB: %.2f ms each\n", (now_ms() - a) / rounds);
    char* keep = malloc(n);
    memset(keep, 1, n);
    a = now_ms();
    for (int i = 0; i < rounds; ++i) { memset(keep, i, n); sink += ((volatile char*)keep)[i]; }
    printf("fill of an already-touched 4 MB block: %.2f ms each\n", (now_ms() - a) / rounds);
    char* other = malloc(n);
    memset(other, 2, n);
    a = now_ms();
    for (int i = 0; i < rounds; ++i) { memcpy(other, keep, n); sink += ((volatile char*)other)[i]; }
    printf("memcpy of 4 MB between touched blocks: %.2f ms each\n", (now_ms() - a) / rounds);
    return 0;
}
