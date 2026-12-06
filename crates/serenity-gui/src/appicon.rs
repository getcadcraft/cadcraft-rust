//! The application's own icon (`SER136`), drawn the same way the toolbar's icons are: in code, on a 16-unit grid, so
//! the window, the taskbar button and the launcher can all show the same mark without an image file in the repository.
//!
//! SerenityOS draws a window's icon in its title bar and WindowServer puts the same bitmap on the taskbar button, so
//! this is the icon a person sees for the running app. It is a 16x16 *and* a 32x32 drawing of the same thing: a plan's
//! corner with a dimension line and a column, on the app's own blue, in the app's own accent. The pixels are supplied at
//! the size asked for rather than scaled from one bitmap, because a 32 px icon of a 16 px drawing is a blur.

use crate::chrome::Rect;
use crate::raster::Frame;

/// The blue the icon is drawn on: the window's accent, darkened so white lines on it read at 16 px.
pub const APP_BLUE: u32 = 0x002E63B8;
/// A light edge, so the icon does not melt into a dark title bar.
pub const APP_EDGE: u32 = 0x00A8D4FF;
/// The plan's lines.
pub const APP_INK: u32 = 0x00FFF6E8;
/// The stroke being drawn, in a warm amber that reads against both the blue field and the white plan.
pub const APP_MARK: u32 = 0x00FFC24E;

/// The icon's pixels for a `size`-pixel square, as `0xAARRGGBB` words (the frame's order; the shim converts them to
/// Serenity's RGBA8888). Everything is drawn in 16-unit space and scaled, so 16 and 32 are the same drawing.
pub fn pixels(size: usize) -> Vec<u32> {
    let size = size.max(8);
    let mut buf = vec![0u32; size * size];
    {
        let mut f = Frame::new(&mut buf, size, size);
        f.clear(0);
        let unit = size as f64 / 16.0;
        let px = |v: f64| (v * unit).round() as i64;
        // a blue field with the corners cut, so the taskbar shows a tile and not a block of paint
        let field = Rect { x: 0, y: 0, w: size as i64, h: size as i64 };
        f.fill_rect(field.x, field.y, field.w, field.h, APP_BLUE);
        // the light edge, one pixel in, so it does not cover the corners cut below. At 16 px it doubles the frame and
        // turns the tile into a picture frame, so the small icon relies on the cut corners alone.
        if size >= 24 {
            f.stroke_rect(1, 1, size as i64 - 2, size as i64 - 2, APP_EDGE);
        }
        let corner = px(1.0).max(1);
        for (cx, cy) in [
            (field.x, field.y),
            (field.right() - corner, field.y),
            (field.x, field.bottom() - corner),
            (field.right() - corner, field.bottom() - corner),
        ] {
            f.cut_rect(cx, cy, corner, corner);
        }
        // the plan: a room's outline, one unit thick, sitting inside the field
        let t = px(1.0).max(1);
        // two pixels at 16, or the diagonal is a dashed line of single pixels over the blue field
        let st = if size < 24 { 2 } else { px(1.5).max(1) };
        let (l, tp, r, b) = (px(2.5), px(2.5), px(13.5), px(13.5));
        f.fill_rect(l, tp, (r - l).max(t), t, APP_INK); // top
        f.fill_rect(l, b - t, (r - l).max(t), t, APP_INK); // bottom
        f.fill_rect(l, tp, t, (b - tp).max(t), APP_INK); // left
        f.fill_rect(r - t, tp, t, (b - tp).max(t), APP_INK); // right
        // the stroke being drawn: an amber line across the room, with a nib at its end - amber, because the accent
        // blue is the field and a blue stroke on a blue field is a gap, not a stroke. At 16 px the stroke is shorter
        // and thinner: a full diagonal plus its nib covers the room's interior and the icon becomes a blob.
        let small = size < 24;
        let (x0, y0, x1, y1) = if small { (px(6.5), px(10.5), px(10.0), px(7.0)) } else { (px(5.0), px(11.0), px(11.0), px(5.0)) };
        let steps = ((x1 - x0).abs().max((y1 - y0).abs())).max(1);
        for i in 0..=steps {
            let x = x0 + (x1 - x0) * i / steps;
            let y = y0 + (y1 - y0) * i / steps;
            f.fill_rect(x, y, st, st, APP_MARK);
        }
        let nib = st * 2;
        f.fill_rect(x1 - st, y1 - st, nib.max(st), nib.max(st), APP_MARK);
    }
    buf
}

/// CRC-32 (IEEE, the polynomial PNG's chunks use), for the encoder below.
fn crc32(bytes: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for b in bytes {
        c ^= u32::from(*b);
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    c ^ 0xFFFF_FFFF
}

/// Adler-32, the checksum a zlib stream ends with.
fn adler32(bytes: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for x in bytes {
        a = (a + u32::from(*x)) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

/// Append a PNG chunk: length, type, data, CRC of type+data.
fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let mut body = kind.to_vec();
    body.extend_from_slice(data);
    out.extend_from_slice(&body);
    out.extend_from_slice(&crc32(&body).to_be_bytes());
}

/// The icon as a PNG, at `size` pixels: what the launcher and `/res/icons` need. The zlib stream is written as
/// **stored** (uncompressed) deflate blocks, so this needs no compression crate - a 16x16 icon is 1 KB either way, and
/// the PNG format is the only difference from `pixels`.
pub fn png(size: usize) -> Vec<u8> {
    let px = pixels(size);
    // the icon's words are 0xAARRGGBB; a PNG holds RGBA bytes
    let mut rgba = Vec::with_capacity(size * size * 4);
    for p in px {
        rgba.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8, (p >> 24) as u8]);
    }
    encode_rgba(size as u32, size as u32, &rgba)
}

/// Any RGBA pixels as a PNG: `w` × `h`, four bytes a pixel, row 0 at the top. The icon's own writer, generalised so
/// a test (and the picture tests in `SER146`) can make a file the app's decoder reads without a PNG library. A short
/// buffer is padded with opaque black rows rather than read past its end.
pub fn encode_rgba(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    let (w, h) = (w.max(1), h.max(1));
    let want = (w as usize).saturating_mul(h as usize).saturating_mul(4);
    // the raw image: one filter byte (0 = none) and four bytes per pixel per row
    let mut raw = Vec::with_capacity(want.saturating_add(h as usize));
    for y in 0..h as usize {
        raw.push(0);
        for x in 0..w as usize {
            let at = y.saturating_mul(w as usize).saturating_add(x).saturating_mul(4);
            match rgba.get(at..at.saturating_add(4)) {
                Some(p) => raw.extend_from_slice(p),
                None => raw.extend_from_slice(&[0, 0, 0, 255]),
            }
        }
    }
    // zlib: header, then stored blocks of at most 65535 bytes, then Adler-32 of the raw data
    let mut z = vec![0x78u8, 0x01];
    let blocks: Vec<&[u8]> = if raw.is_empty() { vec![&[]] } else { raw.chunks(65535).collect() };
    let last = blocks.len().saturating_sub(1);
    for (i, block) in blocks.iter().enumerate() {
        z.push(if i == last { 1 } else { 0 });
        let len = block.len() as u16;
        z.extend_from_slice(&len.to_le_bytes());
        z.extend_from_slice(&(!len).to_le_bytes());
        z.extend_from_slice(block);
    }
    z.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut out = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8 bits per channel, colour type 6 (RGBA), no interlace
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

/// The icon as a Windows **ICO** at `size` pixels, for a shortcut or an installer: the Windows header (reserved, type 1,
/// one image) and one PNG-compressed image. Windows Vista and later read a 256 px PNG entry natively, and a single entry
/// is a valid ICO, so this needs no BMP encoder.
pub fn ico(size: usize) -> Vec<u8> {
    let png = png(size);
    let mut out = Vec::with_capacity(22 + png.len());
    out.extend_from_slice(&0u16.to_le_bytes()); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // type: icon
    out.extend_from_slice(&1u16.to_le_bytes()); // one image
    let px = u8::try_from(size.min(256)).unwrap_or(0); // 0 means 256 in an ICO entry
    out.extend_from_slice(&[if size >= 256 { 0 } else { px }, if size >= 256 { 0 } else { px }, 0, 0]);
    out.extend_from_slice(&1u16.to_le_bytes()); // colour planes
    out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
    out.extend_from_slice(&u32::try_from(png.len()).unwrap_or(0).to_le_bytes());
    out.extend_from_slice(&22u32.to_le_bytes()); // the PNG's offset: the two headers above
    out.extend_from_slice(&png);
    out
}

/// The icon as a macOS **ICNS**: the container and its PNG payloads at the modern sizes (`icp4` 16, `icp5` 32, `ic07`
/// 128, `ic08` 256, `ic09` 512, `ic10` 1024). macOS picks the size it needs from these; a bundle's `.icns` only has to
/// be one of these files.
pub fn icns() -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"icns");
    out.extend_from_slice(&0u32.to_be_bytes()); // the length, filled in below
    for (kind, size) in [(*b"icp4", 16usize), (*b"icp5", 32), (*b"ic07", 128), (*b"ic08", 256), (*b"ic09", 512), (*b"ic10", 1024)] {
        let png = png(size);
        out.extend_from_slice(&kind);
        let len = u32::try_from(png.len().saturating_add(8)).unwrap_or(0);
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(&png);
    }
    let total = u32::try_from(out.len()).unwrap_or(0);
    out[4..8].copy_from_slice(&total.to_be_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coverage(pixels: &[u32]) -> (usize, usize) {
        let painted = pixels.iter().filter(|p| **p >> 24 != 0).count();
        (painted, pixels.len())
    }

    /// The icon is drawn for the sizes a window and a launcher ask for, and it fills enough of each to be seen.
    #[test]
    fn the_app_icon_is_drawn_at_every_size_asked_for() {
        for size in [16usize, 32, 48] {
            let px = pixels(size);
            assert_eq!(px.len(), size * size);
            let (painted, total) = coverage(&px);
            assert!(painted > total / 2, "{size}px: only {painted} of {total} pixels are drawn");
            assert!(painted < total, "{size}px: the icon is a solid square, not a mark");
        }
    }

    /// The corners are cut, so the taskbar shows a tile and not a block of blue.
    #[test]
    fn the_field_has_cut_corners() {
        let px = pixels(16);
        assert_eq!(px[0] >> 24, 0, "the top-left pixel should be transparent");
        assert_eq!(px[15] >> 24, 0, "the top-right pixel should be transparent");
        assert_ne!(px[8 * 16 + 8] >> 24, 0, "the middle should be painted");
    }

    /// The two sizes are the same drawing: the dark field plus the plan's ink, in the same proportions.
    #[test]
    fn the_two_sizes_are_the_same_mark() {
        for size in [16usize, 32] {
            let px = pixels(size);
            let ink = px.iter().filter(|p| **p & 0x00FF_FFFF == (APP_INK & 0x00FF_FFFF)).count();
            let ratio = ink as f64 / (size * size) as f64;
            assert!(ratio > 0.03 && ratio < 0.25, "{size}px: the plan's ink is {:.0}% of the icon", ratio * 100.0);
        }
    }

    /// The two other icon containers a release needs: a Windows ICO and a macOS ICNS, each holding this icon's own PNGs.
    #[test]
    fn the_icon_is_an_ico_and_an_icns() {
        let ico = ico(256);
        assert_eq!(&ico[..4], &[0, 0, 1, 0], "not an ICO header");
        assert_eq!(u16::from_le_bytes([ico[4], ico[5]]), 1, "the ICO does not hold one image");
        let at = u32::from_le_bytes(ico.get(18..22).expect("the entry").try_into().expect("four bytes")) as usize;
        assert_eq!(at, 22, "the PNG does not start after the ICO headers");
        assert_eq!(ico.get(at..at + 8), Some(&b"\x89PNG\r\n\x1a\n"[..]), "the ICO's image is not a PNG");

        let icns = icns();
        assert_eq!(&icns[..4], b"icns", "not an ICNS header");
        let total = u32::from_be_bytes(icns.get(4..8).expect("the length").try_into().expect("four bytes")) as usize;
        assert_eq!(total, icns.len(), "the ICNS length does not match the file");
        // walk the chunks: each is a type, a length including the header, and a PNG
        let mut at = 8;
        let mut kinds = Vec::new();
        while at + 8 <= icns.len() {
            let kind: [u8; 4] = icns.get(at..at + 4).expect("a type").try_into().expect("four bytes");
            let len = u32::from_be_bytes(icns.get(at + 4..at + 8).expect("a length").try_into().expect("four bytes")) as usize;
            assert!(len >= 8 && at + len <= icns.len(), "chunk {kind:?} has length {len}");
            assert_eq!(icns.get(at + 8..at + 16), Some(&b"\x89PNG\r\n\x1a\n"[..]), "chunk {kind:?} is not a PNG");
            kinds.push(kind);
            at += len;
        }
        assert_eq!(at, icns.len(), "the chunks do not fill the ICNS");
        for want in [*b"icp4", *b"icp5", *b"ic07", *b"ic08", *b"ic09", *b"ic10"] {
            assert!(kinds.contains(&want), "the ICNS has no {want:?} chunk: {kinds:?}");
        }
    }

    /// The PNG is a PNG: the signature, the size it says, chunks whose CRCs check out, and a zlib stream whose stored
    /// blocks give back exactly the pixels `pixels()` drew.
    #[test]
    fn the_icon_is_a_png_that_holds_its_own_pixels() {
        for size in [16usize, 32] {
            let png = png(size);
            assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n", "{size}: no PNG signature");
            // IHDR: width, height, 8-bit RGBA
            let w = u32::from_be_bytes(png[16..20].try_into().expect("four bytes"));
            let h = u32::from_be_bytes(png[20..24].try_into().expect("four bytes"));
            assert_eq!((w, h), (size as u32, size as u32), "{size}: IHDR says {w}x{h}");
            assert_eq!(&png[24..29], &[8, 6, 0, 0, 0], "{size}: not 8-bit RGBA");
            // walk the chunks, checking every CRC the way a decoder would
            let mut at = 8;
            let mut idat: Vec<u8> = Vec::new();
            while at + 8 <= png.len() {
                let len = u32::from_be_bytes(png[at..at + 4].try_into().expect("four bytes")) as usize;
                let kind: [u8; 4] = png[at + 4..at + 8].try_into().expect("four bytes");
                let body = &png[at + 8..at + 8 + len];
                let crc = u32::from_be_bytes(png[at + 8 + len..at + 12 + len].try_into().expect("four bytes"));
                let mut cover = kind.to_vec();
                cover.extend_from_slice(body);
                assert_eq!(crc, crc32(&cover), "{size}: chunk {:?} has a bad CRC", core::str::from_utf8(&kind));
                if &kind == b"IDAT" {
                    idat.extend_from_slice(body);
                }
                at += 12 + len;
            }
            assert_eq!(at, png.len(), "{size}: trailing bytes after the last chunk");
            // the stored deflate blocks, back to the raw image
            assert_eq!(&idat[..2], &[0x78, 0x01], "{size}: not a zlib header");
            let mut raw = Vec::new();
            let mut p = 2;
            loop {
                let last = idat[p] & 1 == 1;
                let len = u16::from_le_bytes([idat[p + 1], idat[p + 2]]) as usize;
                let nlen = u16::from_le_bytes([idat[p + 3], idat[p + 4]]);
                assert_eq!(nlen, !(len as u16), "{size}: a stored block's NLEN is not the complement of LEN");
                raw.extend_from_slice(&idat[p + 5..p + 5 + len]);
                p += 5 + len;
                if last {
                    break;
                }
            }
            assert_eq!(p + 4, idat.len(), "{size}: the zlib stream has bytes after its Adler-32");
            assert_eq!(raw.len(), size * (size * 4 + 1), "{size}: the raw image is the wrong size");
            // and the pixels in it are the ones the icon draws
            let px = pixels(size);
            for y in 0..size {
                assert_eq!(raw[y * (size * 4 + 1)], 0, "{size}: row {y} is not filter 0");
                for x in 0..size {
                    let o = y * (size * 4 + 1) + 1 + x * 4;
                    let p = px[y * size + x];
                    assert_eq!(
                        [raw[o], raw[o + 1], raw[o + 2], raw[o + 3]],
                        [(p >> 16) as u8, (p >> 8) as u8, p as u8, (p >> 24) as u8],
                        "{size}: pixel ({x}, {y}) differs"
                    );
                }
            }
        }
    }
}
