# The machine this port was built on, and what that means for trusting results

Every input this document assumes is pinned in [`provision/inputs.env`](provision/inputs.env), and
[`provision/check.sh`](provision/check.sh) verifies them; `provision/README.md` is the map from each one to the
script that creates it. The SerenityOS commit the OS build came from is recorded there (`e70c5343`): the tree on
this machine has no git objects, so it is pinned rather than re-derived.

Recorded 2026-11-07, because several anomalies during the port were blamed on the build host and the answer matters
for how much weight any single measurement here deserves.

## The facts

| Fact | Consequence |
|---|---|
| **Non-ECC memory, with AMD TSME on** | No EDAC counters exist (`/sys/devices/system/edac/mc/mc*/ce_count` is absent; only `EDAC MC: Ver: 3.0.0`), and no MCE is ever logged. But TSME encrypts all memory with XTS, which *amplifies* a bitflip: one flipped ciphertext bit corrupts the whole 16-byte plaintext block. A corrupted pointer or length then faults immediately, so DRAM errors arrive as **crashes, not silent wrong results**. This is the single best explanation for the compiler crashes below: the same host gcc 15 segfaulted on unrelated files of the same project (gcc's `gimple-match-6.cc`, Jakt's `Dictionary.h`, `codegen.cpp`, `parser.cpp`) with *both* SIGSEGV and SIGBUS — different locations and signals each run, which is the signature of faulty memory, not of a compiler bug. |
| `/home` is **f2fs** | No data checksums, so a bad write on disk is equally invisible. A truncated `.so` or `.rlib` behaves exactly like corruption. |
| The volume was **94–95 % full** for much of the session | An out-of-space write during an install produces a file that *looks* like corruption. Several multi-GB target directories and toolchain copies were removed (33 GB free now). |
| Two toolchains were rebuilt/reinstalled during the port | The `1.99.0` install was found with a `rustc` that segfaulted on `rustc -vV`; reinstalling fixed it. Cause never established — a bad write (memory or disk) explains it as well as a bad download does. |

## What was verified, not assumed

- The patched std toolchain copy (`~/cadcraft-port/toolchains/serenity-std`) is **byte-identical** to its rustup
  source for `bin/rustc` and `lib/librustc_driver-*.so` (SHA-256). So the copy itself is not corrupt.
- Download integrity was checked for the SerenityOS toolchain tarballs (SHA-256 against the published values).
- Every claim in this directory is backed by something a corrupted bit would usually break loudly: `ar t`/`nm` on the
  staticlib, the 64-measurement ABI check, and 190 host tests.

## The policy this implies

1. **Tests are the oracle, not the exit code.** A build that passes is re-checked by content (`nm`, `readelf`, test
   counts), so a flaky bit rarely becomes a false "done".
2. **After any compiler crash, oops or `-j`-level weirdness, clean and rebuild the affected crate** (`cargo clean -p
   <crate>`) rather than trusting the incrementally-built artifact. With TSME on, a crash is *evidence* of a fault
   having been caught, so the artifact from a crash-adjacent run is suspect even if it links.
3. **Cap parallelism** (`-j 4`…`-j 8` here): `-j 10` produced SIGSEGV/ICE on `encoding_rs` and `jiff`, which
   disappeared at lower settings. Whether that is memory pressure, a bad DIMM or a rustc bug is unknown and will stay
   unknown without a soak test.
4. **The memory question is now the top suspect, not a footnote.** `memtester 6G 1` passed (one pass, ~19 % of RAM) and
   SMART shows zero media/data-integrity errors, so the storage path is clean — the faults are in DRAM/CPU. Run
   `memtest86+` from a bootable medium for a few hours; that is the only check that covers all of RAM at once. A
   6 GB user-space pass cannot exonerate a DIMM.
