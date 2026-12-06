# Design notes: does CadCraft clash with SerenityOS?

Richard's question, answered with the two palettes instead of taste. Short version: **no clash — they are the same
family, and SerenityOS already ships the matching themes.** The friction, if any, will be metrics, not colour.

## The colours, measured

SerenityOS ships 23 themes in `Base/res/themes/`; three of them are relevant:

| Role | `Default.ini` | `Redmond.ini` | `Silver.ini` |
|---|---|---|---|
| window / button face | `#d4d0c8` | `#bfb8bf` | `#dddddd` |
| base (fields) | `#ffffff` | `#ffffff` | `#f3f3f3` |
| menu base | `#ffffff` | `#bfb8bf` | `#dedede` |
| accent | `#ab6e4a` | `#0000ab` | `#63639c` |
| desktop | `#505050` | `#008080` | `#63639c` |
| tooltip | `#ffffe1` | `#ffffe1` | `#ffffe1` |

`#d4d0c8` is the Win95/98 3D face colour, `#008080` is the Win95 desktop teal, `#0000ab` is the 98 title-bar blue,
and `#ffffe1` is the 9x tooltip yellow. SerenityOS's default look is a **late-90s** one by design — its own
description says so, and it ships `Redmond`, `Redmond 2000`, `Redmond Glass`, `Redmond Plastic`, `Silver` and
`Cupertino` alongside `Dark`, `Nord`, `Gruvbox Dark` and friends.

CadCraft's chrome — in the screenshots and in `app/cadcraft.css` — is grey bevelled panels, sunken white fields and
a blue info bar: the same family. The only distinctly *modern* element is Studio's rounded, saturated app tiles.

Conclusion: a 90s-styled app is idiom, not contrast, on Serenity. If anything the mismatch Richard is imagining is
inverted — a *modern* flat app in 9x chrome would be the odd one, and that is not what CadCraft is.

## Why the app cannot meet the OS half-way

There is no theme layer to set. The JS repo (6 148 files) has no `theme`/`palette`/`skin` module and no theme CSS;
the chrome colours are literals in `app/cadcraft.css`. So "make CadCraft follow the system theme" is a CSS change,
not a configuration, and the practical answer is the opposite: **choose the OS theme** (`Default` or `Redmond`) and
the window frame, menus and dialogs are already right. Everything inside the window is the app's own CSS and never
sees the OS theme.

## The three things that actually need checking

1. **Font metrics.** `app/cadcraft.css` names only `var(--font-mono, ui-monospace, monospace)`; every other rule
   inherits, so the *browser's* default face decides the metrics. SerenityOS's default UI fonts are its own
   (`Csilla`, `Ataraxia`, `Cathode`, …), with different advance widths from the Segoe UI/Inter the UI was measured
   against. A dense 11 px CAD layout — toolbar rows, the properties grid, the status bar — is exactly where that
   shows up as wrapped labels and shifted hit targets. Check this before any palette work.
2. **Native dialogs.** Open/Save go through Serenity's file picker, which will be Serenity-styled regardless. That
   is the one place the two idioms really meet, and the fix is acceptance, not theming.
3. **Scrollbars and window metrics.** Same family of issue as fonts: widths baked into a web layout against one
   platform's scrollbars.

## What this means for the port

- Route A (webview shell): pick `Default`/`Redmond` for a native-looking frame; spend the effort on fonts and
  target sizes, not colours.
- Route B (native Rust/egui): `cc-ui-egui` already has a `Tokens` theme with presets, so a `Serenity` preset using
  the numbers above is a small, testable change — and unlike route A, the app *can* follow the OS theme there.
