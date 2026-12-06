# Rotated text in `Gfx::Painter` - the patch we owe upstream

`Painter` can draw text, and it can draw bitmaps through an `AffineTransform`, but it could not turn a glyph: every
`draw_text` overload places glyphs on a horizontal pen. A CAD drawing has vertical and angled labels, so the SerenityOS
port drew its rotated text with a bitmap face while the rest of the window used the OS font - two faces in one window.

This is the patch. It compiles, it turns text, and the first version was wrong in a way worth recording: the glyph
callback advanced the code-point iterator, so every second glyph was skipped. See "What was wrong" at the bottom.

## The patch

`ports/serenity/painter-rotated-text.patch` is the real `git diff` (211 insertions, three files), taken from a clean
clone of `SerenityOS/serenity` at `e70c5343` with the patch applied and the tests passing. Apply it with
`git apply` in a clone, then run the tests as below.

The three pieces are summarised here; the patch is the authority.

### 1. `Userland/Libraries/LibGfx/Painter.h` - two declarations

After the `draw_glyph(IntPoint, u32, Font const&, Color)` pair:

```cpp
    /// Draw one glyph rotated by `rotation_radians` (counter-clockwise in screen space) about its baseline start.
    void draw_glyph_rotated(FloatPoint baseline_start, u32, Font const&, Color, float rotation_radians);
```

Next to the other `draw_text` overloads that take a `Font`:

```cpp
    /// The same text, laid out the same way, with every glyph rotated about the block's alignment point. The block is
    /// not re-laid out: a rotated label keeps the width it would have had unrotated, which is what a caller that
    /// rotated a whole drawing's text wants.
    void draw_text(FloatRect const&, StringView, Font const&, TextAlignment, Color, TextElision, TextWrapping, float rotation_radians);
```

### 2. `Userland/Libraries/LibGfx/Painter.cpp` - the rotated glyph, then the text overload

`Painter::draw_glyph_rotated` walks the box the turned mask covers, maps every destination pixel back through the
inverse rotation, and reads the mask there (nearest neighbour: the mask is coverage, the destination is a screen). It
blends through the painter's own `set_physical_pixel`, so clipping and the draw op come for free.

The `draw_text` overload keeps the layout (`do_draw_text`) and rotates each glyph's placement about `rect`'s alignment
point, so centre-aligned text turns about its centre. The callback reads `*it` and leaves the iterator alone - the
line loop advances it.

Both are in the patch verbatim; quoting them here twice invited the two copies to drift apart.

### 3. `Tests/LibGfx/TestPainter.cpp` - two cases

Appended to the existing file (with `#include <LibGfx/Font/BitmapFont.h>`; the patch has them verbatim): one keeps a
zero rotation pixel-identical to the existing overload, the other builds its own 8x8 `BitmapFont` whose 'H' is a bar
across the top row and asserts where the ink lands - right of the origin straight, below it after a quarter turn. No
asset, no dependence on the machine's fonts.

## What is verified, and how

Ran on a clean clone (`git clone --depth 1 https://github.com/SerenityOS/serenity.git` at `e70c5343`), patched, built
with **Lagom** (the host build - `LibGfx` is in its test list, so the SerenityOS image is not needed):

```sh
git clone --depth 1 https://github.com/SerenityOS/serenity.git serenity-upstream
cd serenity-upstream && git apply /path/to/painter-rotated-text.patch
cmake -S Meta/Lagom -B Build/lagom -GNinja -DCMAKE_BUILD_TYPE=Release -DBUILD_LAGOM=ON
ninja -C Build/lagom TestPainter
cd Tests/LibGfx && ../../Build/lagom/bin/TestPainter
```

Result: **6/6 tests pass**, including the two added here. Re-checked the way a reviewer will: after `git checkout -- .`
on that clone, `git apply --check` of the patch file alone, then `git apply`, `ninja TestPainter`, run - 6/6 again. Neighbours that also draw text still pass
(`TestFontHandling` 14/14, `TestImageWriter` 26/26).

Two things the run taught that reading could not:

* **`IntRect`/`FloatRect` brace init is ambiguous** in a `draw_text` call - `{ 8, 8, 40, 20 }` converts to both, so a
  test has to name the type. (The existing overloads only became ambiguous here because the test is new; production
  code names its rects.)
* **`Tests/LibGfx/test-inputs/TestFont.font` reports zero-width glyphs** (`glyph_width('H') == 0`, `width("HH") == 1`),
  so a rendering test cannot use it: it exists to exercise the font *database*, not drawing. The test therefore builds
  its own 8x8 `BitmapFont` in code, with 'H' a bar across its top row - no asset, and the ink says which way the glyph
  turned (`right > 0` straight, `right == 0 && below > 0` after a quarter turn).

And on the target: `ports/serenity/os-rotated.png` is the sample plan's 90-degree label drawn by this `Painter` -
"BALCONY 1.2 WIDE", vertical, in Katica, clipped to the canvas.

## What was wrong (and what the error looked like)

The first version drew about **every second character** of the label. The temptation was to blame the mask metrics -
a bitmap font stores a padded cell, and `left_bearing` versus `bitmap().width()` do not describe the same rectangle at
a glance. That was a wrong diagnosis.

`draw_text_line` says what the contract is:

```cpp
auto it_copy = it; // The callback function will advance the iterator, so create a copy for this lookup.
...
draw_glyph({ point, glyph_size }, it);   // the loop's own iterator, by reference
```

The callback consumes what it draws; the loop then advances once more. My rotated callback read `*it` **and** did
`++it`, so the pen double-stepped: half the glyphs were laid out and never drawn, and the rest looked double-spaced.
Removing the `++it` fixed it completely.

The general lesson: when text comes out spaced or clipped, check who owns the iterator before suspecting metrics.

## How the port keeps this honest meanwhile

`crates/serenity-gui/src/text.rs` records rotated runs only when `text::set_recording_rotated(true)` - off by default,
with `--rotated-text` to turn it on. With it off, rotated labels stay on the bitmap face, which gets them right;
unrotated text goes through the window's font either way. A test asserts both sides of that gate.

## Getting it into upstream

The patch is done and its tests pass; what is left is the process:

1. Fork, apply `painter-rotated-text.patch`, push a branch.
2. `Meta/serenity.sh test TestPainter` (the SerenityOS test build) and the Lagom run above both green.
3. One commit: `LibGfx: Add rotated text drawing to Painter`, with the CLA signed for the author.
4. PR body: what it adds, the two API pieces, and the note that a rotated label keeps its unrotated line width.

The one open design question for review is the API shape: a trailing `float rotation_radians` on `draw_text` (what the
patch does - no call sites change, no new type) versus a named `Gfx::TextRotation` struct. The patch takes the smaller
change deliberately; a reviewer may prefer the struct, and that is a mechanical edit.
