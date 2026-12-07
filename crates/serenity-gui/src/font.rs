//! A 5×7 bitmap font, drawn into the raster.
//!
//! CadCraft's drawings carry annotations (`cc_drawing::Text`: position, height, rotation, alignment), and a viewer
//! that drops them shows half a drawing. Serenity's own text path is `Gfx::Font` inside LibGUI, which is not
//! reachable from the raster (Rust owns the pixels), so the window carries its own small font.
//!
//! Scope, stated plainly: uppercase ASCII, digits and the punctuation a drawing label uses; lowercase is folded
//! to uppercase; rotation is not applied yet (the geometry carries it, the raster ignores it — documented as a
//! gap in `ports/serenity/README.md`). It is *original* work — no font file, no licence question — which is why
//! it is hand-defined here rather than extracted from a system font.
//!
//! Glyphs are 7 rows of 5 bits, MSB = leftmost column.

/// Width of one glyph cell in the font's own units.
pub const GLYPH_W: usize = 5;
/// Height of one glyph cell in the font's own units.
pub const GLYPH_H: usize = 7;

/// The rows of one glyph, MSB = leftmost column. `None` for a character the font does not have.
pub fn glyph(c: char) -> Option<[u8; GLYPH_H]> {
    const fn rows(rows: [&str; GLYPH_H]) -> [u8; GLYPH_H] {
        let mut out = [0u8; GLYPH_H];
        let mut r = 0;
        while r < GLYPH_H {
            let bytes = rows[r].as_bytes();
            let mut b = 0u8;
            let mut i = 0;
            while i < GLYPH_W {
                b <<= 1;
                if i < bytes.len() && bytes[i] == b'#' {
                    b |= 1;
                }
                i += 1;
            }
            out[r] = b;
            r += 1;
        }
        out
    }

    Some(match c {
        ' ' => [0, 0, 0, 0, 0, 0, 0],
        '0' => rows([".###.", "#...#", "#..##", "#.#.#", "##..#", "#...#", ".###."]),
        '1' => rows(["..#..", ".##..", "..#..", "..#..", "..#..", "..#..", ".###."]),
        '2' => rows([".###.", "#...#", "....#", "...#.", "..#..", ".#...", "#####"]),
        '3' => rows(["#####", "...#.", "..#..", "...#.", "....#", "#...#", ".###."]),
        '4' => rows(["...#.", "..##.", ".#.#.", "#..#.", "#####", "...#.", "...#."]),
        '5' => rows(["#####", "#....", "####.", "....#", "....#", "#...#", ".###."]),
        '6' => rows(["..##.", ".#...", "#....", "####.", "#...#", "#...#", ".###."]),
        '7' => rows(["#####", "....#", "...#.", "..#..", ".#...", ".#...", ".#..."]),
        '8' => rows([".###.", "#...#", "#...#", ".###.", "#...#", "#...#", ".###."]),
        '9' => rows([".###.", "#...#", "#...#", ".####", "....#", "...#.", ".##.."]),
        'A' => rows([".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"]),
        'B' => rows(["####.", "#...#", "#...#", "####.", "#...#", "#...#", "####."]),
        'C' => rows([".###.", "#...#", "#....", "#....", "#....", "#...#", ".###."]),
        'D' => rows(["####.", "#...#", "#...#", "#...#", "#...#", "#...#", "####."]),
        'E' => rows(["#####", "#....", "#....", "####.", "#....", "#....", "#####"]),
        'F' => rows(["#####", "#....", "#....", "####.", "#....", "#....", "#...."]),
        'G' => rows([".###.", "#...#", "#....", "#.###", "#...#", "#...#", ".####"]),
        'H' => rows(["#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"]),
        'I' => rows([".###.", "..#..", "..#..", "..#..", "..#..", "..#..", ".###."]),
        'J' => rows(["..###", "...#.", "...#.", "...#.", "...#.", "#..#.", ".##.."]),
        'K' => rows(["#...#", "#..#.", "#.#..", "##...", "#.#..", "#..#.", "#...#"]),
        'L' => rows(["#....", "#....", "#....", "#....", "#....", "#....", "#####"]),
        'M' => rows(["#...#", "##.##", "#.#.#", "#.#.#", "#...#", "#...#", "#...#"]),
        'N' => rows(["#...#", "##..#", "#.#.#", "#..##", "#...#", "#...#", "#...#"]),
        'O' => rows([".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."]),
        'P' => rows(["####.", "#...#", "#...#", "####.", "#....", "#....", "#...."]),
        'Q' => rows([".###.", "#...#", "#...#", "#...#", "#.#.#", "#..#.", ".##.#"]),
        'R' => rows(["####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#"]),
        'S' => rows([".####", "#....", "#....", ".###.", "....#", "....#", "####."]),
        'T' => rows(["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."]),
        'U' => rows(["#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."]),
        'V' => rows(["#...#", "#...#", "#...#", "#...#", "#...#", ".#.#.", "..#.."]),
        'W' => rows(["#...#", "#...#", "#...#", "#.#.#", "#.#.#", "##.##", "#...#"]),
        'X' => rows(["#...#", "#...#", ".#.#.", "..#..", ".#.#.", "#...#", "#...#"]),
        'Y' => rows(["#...#", "#...#", ".#.#.", "..#..", "..#..", "..#..", "..#.."]),
        'Z' => rows(["#####", "....#", "...#.", "..#..", ".#...", "#....", "#####"]),
        '.' => rows([".....", ".....", ".....", ".....", ".....", ".##..", ".##.."]),
        ',' => rows([".....", ".....", ".....", ".....", ".##..", ".##..", ".#..."]),
        '-' => rows([".....", ".....", ".....", "#####", ".....", ".....", "....."]),
        '+' => rows([".....", "..#..", "..#..", "#####", "..#..", "..#..", "....."]),
        '/' => rows(["....#", "....#", "...#.", "..#..", ".#...", "#....", "#...."]),
        '\\' => rows(["#....", "#....", ".#...", "..#..", "...#.", "....#", "....#"]),
        ':' => rows([".....", ".##..", ".##..", ".....", ".##..", ".##..", "....."]),
        ';' => rows([".....", ".##..", ".##..", ".....", ".##..", ".##..", ".#..."]),
        '(' => rows(["...#.", "..#..", ".#...", ".#...", ".#...", "..#..", "...#."]),
        ')' => rows([".#...", "..#..", "...#.", "...#.", "...#.", "..#..", ".#..."]),
        '[' => rows([".###.", ".#...", ".#...", ".#...", ".#...", ".#...", ".###."]),
        ']' => rows([".###.", "...#.", "...#.", "...#.", "...#.", "...#.", ".###."]),
        '=' => rows([".....", ".....", "#####", ".....", "#####", ".....", "....."]),
        '_' => rows([".....", ".....", ".....", ".....", ".....", ".....", "#####"]),
        '#' => rows([".#.#.", ".#.#.", "#####", ".#.#.", "#####", ".#.#.", ".#.#."]),
        '%' => rows(["##.#.", "##.#.", "...#.", "..#..", ".#...", ".#.##", ".#.##"]),
        '*' => rows([".....", "#.#.#", ".###.", "#####", ".###.", "#.#.#", "....."]),
        '\'' => rows([".##..", ".##..", ".#...", ".....", ".....", ".....", "....."]),
        '"' => rows([".#.#.", ".#.#.", ".....", ".....", ".....", ".....", "....."]),
        '!' => rows(["..#..", "..#..", "..#..", "..#..", "..#..", ".....", "..#.."]),
        '?' => rows([".###.", "#...#", "....#", "...#.", "..#..", ".....", "..#.."]),
        '<' => rows(["...#.", "..#..", ".#...", "#....", ".#...", "..#..", "...#."]),
        '>' => rows([".#...", "..#..", "...#.", "....#", "...#.", "..#..", ".#..."]),
        '&' => rows([".##..", "#..#.", "#.#..", ".#...", "#.#.#", "#..#.", ".##.#"]),
        '@' => rows([".###.", "#...#", "#.###", "#.#.#", "#.###", "#....", ".###."]),
        '^' => rows(["..#..", ".#.#.", "#...#", ".....", ".....", ".....", "....."]),
        '~' => rows([".....", ".....", ".#...", "#.#.#", "...#.", ".....", "....."]),
        '|' => rows(["..#..", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."]),
        _ => return None,
    })
}

/// The columns a glyph actually uses: `(first, last)` inclusive, or `None` for a blank glyph (a space).
pub fn ink_columns(c: char) -> Option<(usize, usize)> {
    let rows = glyph(c.to_ascii_uppercase())?;
    let mut first = usize::MAX;
    let mut last = 0;
    for bits in rows {
        for col in 0..GLYPH_W {
            if bits & (1 << (GLYPH_W - 1 - col)) != 0 {
                first = first.min(col);
                last = last.max(col);
            }
        }
    }
    (first != usize::MAX).then_some((first, last))
}

/// How wide a character is in font units, including one column of spacing. A blank glyph (space) is `GLYPH_W`
/// wide; a narrow one (`.`, `I`, `1`) is 2-3, a wide one (`M`, `W`) the full 6. This is what makes the face
/// proportional: measuring every character as `GLYPH_W + 1` was the reason our text ran ~30 % wider than the
/// mockup's.
pub fn advance_of(c: char) -> f64 {
    if c == ' ' {
        return (GLYPH_W as f64 + 1.0) * 0.75;
    }
    match ink_columns(c) {
        Some((first, last)) => (last - first + 2) as f64,
        None => (GLYPH_W as f64 + 1.0) * 0.75,
    }
}

/// How many pixels one character advances when the face is drawn at `height` pixels: the raster's own metric, so a
/// layout that measures text and the painter that draws it cannot disagree (measuring with a guessed 6 px per
/// character made every band's labels overlap).
pub fn advance(height: f64) -> f64 {
    let scale = (height / GLYPH_H as f64).clamp(1.0, 64.0);
    (GLYPH_W as f64 + 1.0) * scale
}

/// The width of `text` at `height` pixels: the sum of the characters' own advances, which is what the painter does.
pub fn text_width(text: &str, height: f64) -> f64 {
    let scale = (height / GLYPH_H as f64).clamp(1.0, 64.0);
    text.chars().map(advance_of).sum::<f64>() * scale
}

#[cfg(test)]
mod metrics_tests {
    use super::*;

    #[test]
    fn narrow_characters_are_narrower_than_wide_ones() {
        // proportional, not fixed: three i's are not as wide as three m's
        let i = text_width("III", 10.0);
        let m = text_width("MMM", 10.0);
        assert!(i < m, "III {i} should be narrower than MMM {m}");
        // twelve i's fit in about the width of eight m's
        assert!(text_width("IIIIIIIIIIII", 10.0) < text_width("MMMMMMMM", 10.0) * 1.2);
    }

    #[test]
    fn a_space_is_its_own_width_and_its_own_line_still_measures() {
        assert!(text_width("A A", 10.0) > text_width("AA", 10.0));
        assert!(text_width("", 10.0) == 0.0);
    }

    #[test]
    fn every_glyph_stays_inside_its_advance() {
        // the painter trims a glyph to its ink and advances by ink+1, so no glyph may be wider than its advance
        for c in 'A'..='Z' {
            let (first, last) = ink_columns(c).expect("a letter has ink");
            let ink = (last - first + 1) as f64;
            assert!(ink + 1.0 <= advance_of(c) + 1e-9, "{c}: ink {ink} over advance {}", advance_of(c));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_glyph_has_seven_rows_and_five_columns_of_bits() {
        for c in "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ.,-+/\\:;()[]=_#%*'\"!?<>&@^~|".chars() {
            let g = glyph(c).unwrap_or_else(|| panic!("no glyph for {c:?}"));
            assert!(!g.iter().all(|r| *r == 0), "{c:?} is blank");
            assert!(g.iter().all(|r| *r & 0b11100000 == 0), "{c:?} uses a sixth column");
        }
    }

    #[test]
    fn a_missing_character_is_not_silently_a_box() {
        assert!(glyph('é').is_none());
        assert!(glyph(' ').is_some());
    }

    #[test]
    fn the_letter_i_has_a_stem_and_serifs() {
        let i = glyph('I').unwrap();
        assert!(i[0] != 0 && i[6] != 0, "top and bottom bars");
        assert!(i[3] != 0, "stem");
    }
}
