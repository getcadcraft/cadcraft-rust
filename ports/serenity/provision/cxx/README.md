# The C++ runtime and headers, in the order the build needs them

The OS build needs some of these *before* there is a sysroot, which is why the headers are their own script:

```sh
ports/serenity/provision/cxx/make-libcxx-headers.sh   # patched libc++ headers (no sysroot needed)
ports/serenity/provision/serenity-host.sh             # driver wrappers point at those headers
ports/serenity/patch-serenity.sh
ports/serenity/provision/make-jakt.sh                 # needs the host clang, not the sysroot
ports/serenity/build-os.sh                            # sysroot, kernel, userland, image
ports/serenity/provision/cxx/make-cxx-runtime.sh      # builtins, libc++abi, unwind.o, linker wrapper
```

`make-cxx-runtime.sh` runs the headers step itself, so running it alone is safe; the split exists so the OS
build can be configured and built first.
