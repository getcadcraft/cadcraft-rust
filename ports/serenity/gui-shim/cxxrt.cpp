/* cxxrt.cpp — the two runtime pieces this target has no library for.
 *
 * Everything else the C++ ABI needs is libc++abi (ports/serenity/CXX-RUNTIME.md) or SerenityOS's libc. These two
 * are neither: one is a compiler-rt builtin the C++ libraries call, the other is a libc++abi entry point that
 * SerenityOS's libc does not implement (it has the process-wide __cxa_atexit, not the per-thread one).
 */

#include <pthread.h>
#include <stdint.h>
#include <stdlib.h>

/* compiler-rt's __extendhfsf2: IEEE 754 half (binary16) → single (binary32). Emitted by clang wherever the C++
 * libraries do math on _Float16 (LibGfx's colour transforms do). This is the standard bit layout, including
 * subnormals, infinities and NaNs. */
extern "C" float __extendhfsf2(uint16_t h)
{
    uint32_t sign = static_cast<uint32_t>(h & 0x8000u) << 16;
    uint32_t exponent = (h >> 10) & 0x1Fu;
    uint32_t mantissa = h & 0x3FFu;
    uint32_t bits;
    if (exponent == 0x1Fu) {
        // infinity or NaN: exponent all ones, mantissa shifted into place
        bits = sign | 0x7F800000u | (mantissa << 13);
    } else if (exponent != 0) {
        bits = sign | ((exponent - 15 + 127) << 23) | (mantissa << 13);
    } else if (mantissa == 0) {
        // +/- zero
        bits = sign;
    } else {
        // subnormal half: normalise the mantissa
        uint32_t e = 0;
        while ((mantissa & 0x400u) == 0) {
            mantissa <<= 1;
            ++e;
        }
        mantissa &= 0x3FFu;
        bits = sign | ((127 - 15 - e) << 23) | (mantissa << 13);
    }
    float out;
    __builtin_memcpy(&out, &bits, sizeof(out));
    return out;
}

/* __cxa_thread_atexit_impl: libc++abi's thread_local destructors call it, and SerenityOS's libc does not provide
 * it. One LIFO list per thread, hung off a pthread key whose destructor runs the list at thread exit — the
 * documented contract, on a full pthreads implementation. */
struct ThreadExitEntry {
    void (*dtor)(void*);
    void* obj;
    ThreadExitEntry* next;
};

namespace {
pthread_key_t g_thread_exit_key;
pthread_once_t g_thread_exit_once = PTHREAD_ONCE_INIT;

void run_thread_exit_entries(void* head)
{
    auto* entry = static_cast<ThreadExitEntry*>(head);
    while (entry) {
        auto* next = entry->next;
        if (entry->dtor)
            entry->dtor(entry->obj);
        free(entry);
        entry = next;
    }
}

void make_thread_exit_key()
{
    pthread_key_create(&g_thread_exit_key, run_thread_exit_entries);
}
}

extern "C" int __cxa_thread_atexit_impl(void (*dtor)(void*), void* obj, void*)
{
    pthread_once(&g_thread_exit_once, make_thread_exit_key);
    auto* entry = static_cast<ThreadExitEntry*>(malloc(sizeof(ThreadExitEntry)));
    if (!entry)
        return -1;
    entry->dtor = dtor;
    entry->obj = obj;
    entry->next = static_cast<ThreadExitEntry*>(pthread_getspecific(g_thread_exit_key));
    return pthread_setspecific(g_thread_exit_key, entry);
}
