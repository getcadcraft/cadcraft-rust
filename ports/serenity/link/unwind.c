/* SerenityOS normally gets these from libgcc_s, built as part of the cross toolchain. That toolchain cannot be
 * built on this host (host gcc-15 ICEs), so the two symbols rust's std backtrace printer needs are stubbed.
 * Panics abort here (panic_abort), so nothing walks the stack; printing a backtrace would show an empty one.
 * Replace this object with a real libunwind when the toolchain exists. */
#include <stddef.h>

void *_Unwind_GetIP(void *context) {
    (void)context;
    return NULL;
}

int _Unwind_Backtrace(int (*trace)(void *, void *), void *arg) {
    (void)trace;
    (void)arg;
    return 0;
}
