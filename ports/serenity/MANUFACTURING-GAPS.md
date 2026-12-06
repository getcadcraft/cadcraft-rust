# Manufacturing as the forcing function

Recorded 2026-11-07, from the port's motivation: CAD/CAM/BIM is one of the essential use cases an OS needs before a
general audience can use it for work. This note checks that argument against what SerenityOS actually has, because
the value of the claim is the requirements it names.

## Why manufacturing is the right forcing function

A CAD/CAM/BIM suite's requirements are **absolute**, not aesthetic:

- a mis-parsed DWG is a scrapped part, so file-format fidelity outranks UI polish;
- a coordinate rounded the wrong way at 500 000 m is a misplaced foundation;
- a crash during a three-hour drawing is a lost day's work;
- a plot that does not match the screen sends the wrong revision to the shop floor.

Software that only has to look right can live with approximations. Software that has to be **manufactured from**
cannot. That is what makes it a forcing function: it converts "would be nice" OS work into "the app is wrong
without it".

## The checklist, against this SerenityOS tree **and its 371 ports**

An earlier version of this table looked only at the base system (`Kernel/`, `Userland/`) and got colour management
wrong. The rows below were re-checked against `Ports/AvailablePorts.md` and the `Ports/` directory as well, with the
port names given so the claim can be re-verified.

| Capability the suite needs | SerenityOS today | Evidence |
|---|---|---|
| POSIX file I/O, `fsync`, atomic rename | yes | `LibCore/System.cpp` (`fsync`), `rename` |
| `f64` precision, large coordinates | language-level; no OS obstacle | — |
| 2D/vector + text rendering | **yes, via ports** | `cairo`, `pixman`, `freetype`, `harfbuzz`, `fontconfig`, `libpng`/`libjpeg`/`libtiff`/`libwebp` |
| PDF **reading/rendering** | yes, via port | `poppler` |
| PDF **writing** (plot) | app-side | the app writes the file; no OS involvement |
| Serial devices (CNC controllers, plotters) | yes | `Kernel/Devices/Serial`, `Kernel/Bus/SerialIO` |
| USB (input, storage, instruments) | yes | `Kernel/Bus/USB` (EHCI/UHCI, `USBClasses.h`) |
| Multi-monitor | yes | `WindowServer/ScreenLayout`, `HardwareScreenBackend` |
| **Printing** (physical plot) | **no** | no `cups`, `ghostscript`, `gutenprint`, `hplip` or `sane` port and no spooler or printer device in the base system; `poppler` only renders PDFs |
| **Colour management** | **partial** | `lcms2` 2.19.1 is ported — an ICC engine is available for soft-proofing — but there is no OS-level colour management (no `colord`, no colour-managed compositor, no print pipeline) |
| **Network file shares** (PDM, shared drawings) | **no mounts** | no `samba`/`libsmbclient`/`cifs`/`nfs`/`sshfs` port; `rsync` (with the `dropbear` SSH port) gives file *transfer*, not a shared folder |
| **Stylus / tablet input** | **no** | no `libinput`, `xorg` or tablet handling in `LibGUI`/`WindowServer`; the `wayland` port is client libraries only |
| GPU acceleration | **software** | guest GL is `LibGL` + `LibAccelGfx`; no `mesa`, `virglrenderer` or `vulkan` port, and `SDL2` does not provide a GPU driver. QEMU-side `gl=on` needs virglrenderer on the **host** |
| Crash safety / recovery | app-level | the shell writes recovery copies; `cc-platform` can too |

So the four gaps between "runs CadCraft" and "a shop can work on it" are still printing, shared folders, stylus, and
colour *integration* (the ICC engine exists, the pipeline around it does not). The 2D stack is in better shape than
the base tree alone suggests — a CAD viewport and a plotted PDF have everything they need from `cairo`/`pixman`/
`freetype`/`harfbuzz`.

## The nuance worth keeping

"Before a general audience can use it" is the part to be careful with. A general audience's first demands are
browsing, documents, mail, video, printing and hardware that just works — manufacturing is a *professional* use
case. The stronger form of the argument is:

> Manufacturing is the best **forcing function** and the strongest **economic** argument, because it demands most
> of the boring stack (printing, devices, colour, file sharing, reliability) at a standard where "approximately
> right" is unacceptable — while also being a use case people pay for.

That framing also points the next work: the webview route can ship CAD on SerenityOS today, but the four gaps above
are what turn it into something a shop could adopt, and they are all upstream SerenityOS work, not CadCraft work.
Worth reporting to the SerenityOS side as a concrete list rather than as "CAD would be nice".
