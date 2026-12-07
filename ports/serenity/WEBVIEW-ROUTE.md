# The webview route (and what Richard's screenshots show)

Recorded 2026-11-07, after two screenshots of CadCraft Studio running on SerenityOS.

## What is actually known (corrected 2026-11-07)

The two screenshots that suggested a working port were **mockups, not real builds** (the author's own words). Treat
nothing in the earlier version of this note as evidence that the suite runs on SerenityOS. It does not, yet.

The real attempt is a load of `https://getcadcraft.com/use/cadcraft` in SerenityOS's own Browser, and it
**partially renders**: the chrome, the toolbar, the left panel and the canvas grid appear, while the layer list is
empty and the panels behind the canvas stay bare. Nobody has the console output yet, so the cause is not established.

Two measurements taken while chasing it:

- **The app is 2D-canvas, not WebGL.** `app/` creates no WebGL context at all — every `getContext(...)` is `2d`
  (`view.js` and friends). An earlier count of "108 WebGL call sites" here was a bad regex: it matched the *word*
  "WebGL" inside the 51 locale help catalogs (102 MB of them). So "no GL" in the VM cannot be what breaks CadCraft;
  a GL-free guest is fine for it. (The Rust fork is the one that wants a GPU: `cc-render` is `wgpu`.)
- **The VM uses ~0.5 of a core under load (0.1 at idle).** That is *demand*, not a quota — a healthy figure for a
  browser engine on one thread. So the question is not "how many cores" but "how much work does one guest core do":
  under TCG each guest instruction costs many host instructions, and a single-threaded JS engine cannot use the
  spare vCPUs anyway. The same 0.5 core on KVM is a different machine entirely. Measure throughput, not occupancy.

## Correction to what this port's docs said earlier

Earlier notes here claimed SerenityOS has "`LibWeb` but no embeddable webview API", which made the shell route look
impossible. **That was wrong.** SerenityOS ships `LibWebView` with an in-tree, GML-instantiable
`WebView::OutOfProcessWebView` (`Userland/Libraries/LibWebView`), and its own Browser and Help applications use it.
A chromeless shell window is a `GUI::Window` with that widget as its main widget and a `load(URL)` call — tens of
lines of C++, not a platform project.

The engine behind it is a **fork of Ladybird** (SerenityOS carries `Ladybird/` in-tree), not a hobby subset — which
is why a CSS-and-JS-heavy CAD app runs there at all. That removes the largest risk this route had: "the engine
cannot run the app". What remains is the app's assumptions about the platform (fonts and metrics, storage origin,
file dialogs), not its rendering.

What is genuinely not portable is **Tauri as written**: it drives WebView2/WebKitGTK/WKWebView, none of which exist
here. That is a statement about Tauri, not about embedding.

## The two routes, side by side

| | A. LibWebView shell (demonstrated) | B. Native Rust (this branch) |
|---|---|---|
| What runs | the JS suite (Studio + apps) at 0.8.x | the Rust test version |
| Work left | bundle + install + shell window (+ origin/storage questions) | GUI backend (egui → software raster → `LibGUI`), full toolchain, 30+ crates onto `cc-platform` |
| Cost today | small; it already works | large; blocked here on the cross-GCC |
| Depends on `LibWeb` | yes (a browser engine in the image) | no |
| Gives | the real, current product on SerenityOS | one native binary; headless CLI; no web engine |
| Verdict | **ship this** | keep as the strategic path |

They are not competitors for the same job: A puts the product on SerenityOS now; B is what a native,
web-engine-free port would need, and its headless half (the CLI and engines) is useful on its own.

## What route A's shell must provide

From `desktop-shell/src-tauri/src/protocol.rs`, the shell is not just a window: it serves the app folder at a
**stable origin** so the web app's storage and isolation behave.

- A fixed origin. Tauri uses `cadcraft://localhost/` (Linux/macOS) or `http://cadcraft.localhost/` (Windows) — not
  `file://`, because the app keeps recovery copies in browser storage. On SerenityOS the equivalent is a window
  whose `OutOfProcessWebView` loads the bundle from a fixed path (or a registered scheme, if `LibWeb` allows one);
  `file://` works for a first run but changes storage semantics and should be checked against the app's recovery
  code before calling it done.
- `COOP`/`COEP`-style isolation and any threads the page wants. The Rust fork's web build measures wasm threads as
  slower and does not ship them (M15.1), so this is likely a non-issue for 0.8.x, but the shell's headers decide it.
- Filesystem access: `unveil("/usr/share/cadcraft" r)` for the bundle, plus the web-content portal paths the Help
  app unveils (`/tmp/session/%sid/portal/webcontent`), and whatever the file bridge needs for open/save.

## What to ask Richard for

1. The shell source (repo or branch) — a shell is small, but its origin and unveil choices are the port.
2. How the bundle is packaged and installed (`/usr/share/cadcraft/...`?) and whether it is a `Ports/` recipe.
3. Whether browser storage survives a restart (the recovery copies), and whether Open/Save go through
   `LibWeb`'s file portal or a bridge of his own.

Those three answers decide whether route A needs a `desktop-shell`-shaped file bridge (`window.cadcraftDesktop` in
`files.rs`) or is complete as it stands.
