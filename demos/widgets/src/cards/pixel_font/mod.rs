//! The Pixel font card: candidate monospace pixel fonts side by side at x1, x2 and x3, so that the maintainer
//! chooses the kit's pixel font from the frame the window shows. It stands until that choice, and is no font engine:
//! each font is a table of only the glyphs its lines need, cut from the font's own BDF bitmaps, and every lit pixel
//! is a filled square of whole device pixels (a run of lit pixels one rect), so nothing passes through DirectWrite
//! and nothing is smoothed. Each table keeps its font's licence beside it.
//!
//! One block per scale, `SPACE_96` apart; in a block the fonts stand one under the other, `SPACE_48` apart, each
//! first naming itself in its own pixels (muted), then the same lines: a French and an English line of measures,
//! French interface words, every French accent with the digits, and the alphabet.

use mere_draw::DrawList;
use mere_math::{Color, Rect};
use mere_ui::Theme;
use mere_ui::tokens::{SPACE_48, SPACE_64, SPACE_96};

use super::Card;

mod cozette;
mod spleen_16;
mod terminus_12;
mod terminus_16;
mod unifont;

/// A monospace bitmap font cut to the card's glyphs: a `w` x `h` cell, each glyph one `u16` per row of the
/// cell, its leftmost pixel the highest bit.
pub struct PixelFont {
    pub w: u32,
    pub h: u32,
    pub glyphs: &'static [(char, &'static [u16])],
}

impl PixelFont {
    fn glyph(&self, c: char) -> Option<&'static [u16]> {
        self.glyphs.iter().find(|(g, _)| *g == c).map(|(_, rows)| *rows)
    }
}

/// The candidates, each with the line that names it (its cell and its licence).
pub const FONTS: &[(&str, &PixelFont)] = &[
    ("Terminus 8x16 · OFL-1.1", &terminus_16::FONT),
    ("Terminus 6x12 · OFL-1.1", &terminus_12::FONT),
    ("Spleen 8x16 · BSD-2-Clause", &spleen_16::FONT),
    ("Cozette 6x13 · MIT", &cozette::FONT),
    ("Unifont 8x16 · GPL-2.0+ / OFL-1.1", &unifont::FONT),
];

/// The lines every font shows under its name.
pub const LINES: &[&str] = &[
    "Température GPU 72 °C · 1 843 MHz · 98 %",
    "GPU temperature 72 °C · fan 1 240 rpm · load 98 %",
    "« Arrêter » · Réglages · Fenêtre · cœur · Œuvre",
    "éèêàâçùûîôëïœ «» ÉÀÇ 0123456789 [ ] ( ) / : - _ +",
    "abcdefghijklmnopqrstuvwxyz ABCDEFGHIJKLMNOPQRSTUVWXYZ",
];

const SCALES: [u32; 3] = [1, 2, 3];

/// Draws `text` with its top left corner at (`x`, `y`), every font pixel `scale` device pixels square. A glyph
/// the table lacks is drawn as an outlined cell, so that a gap shows on the picture instead of passing unseen.
fn draw_line(out: &mut DrawList, font: &PixelFont, text: &str, x: u32, y: u32, scale: u32, color: Color) {
    let s = scale as f32;
    for (i, c) in text.chars().enumerate() {
        let cx = x + i as u32 * font.w * scale;
        let Some(rows) = font.glyph(c) else {
            out.frame(Rect::new(cx as f32, y as f32, (font.w * scale) as f32, (font.h * scale) as f32), 1.0, color);
            continue;
        };
        for (r, &bits) in rows.iter().enumerate() {
            let py = (y + r as u32 * scale) as f32;
            let mut px = 0;
            while px < 16 {
                if bits & (0x8000 >> px) == 0 {
                    px += 1;
                    continue;
                }
                let start = px;
                while px < 16 && bits & (0x8000 >> px) != 0 {
                    px += 1;
                }
                let left = (cx + start * scale) as f32;
                out.fill(Rect::new(left, py, (px - start) as f32 * s, s), color);
            }
        }
    }
}

pub fn card(theme: Theme) -> Card {
    let pad = SPACE_64 as u32;
    let mut list = DrawList::default();
    let (mut y, mut width) = (pad, 0);
    for (si, &scale) in SCALES.iter().enumerate() {
        if si > 0 {
            y += SPACE_96 as u32 - SPACE_48 as u32;
        }
        for (name, font) in FONTS {
            let line_h = font.h * scale;
            let head = format!("{name} · ×{scale}");
            draw_line(&mut list, font, &head, pad, y, scale, theme.muted);
            let mut longest = head.chars().count() as u32;
            y += line_h;
            for text in LINES {
                draw_line(&mut list, font, text, pad, y, scale, theme.text);
                longest = longest.max(text.chars().count() as u32);
                y += line_h;
            }
            width = width.max(longest * font.w * scale);
            y += SPACE_48 as u32;
        }
    }
    let height = y - SPACE_48 as u32 + pad;
    Card { list, size: (width + 2 * pad, height) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A glyph missing from a table would show as an outlined cell: every font holds every character it is asked for.
    #[test]
    fn every_font_holds_every_glyph_of_its_lines() {
        for (name, font) in FONTS {
            let head = FONTS.iter().map(|(n, _)| *n).collect::<String>() + " · ×123";
            for c in LINES.iter().copied().chain([head.as_str()]).flat_map(str::chars) {
                assert!(font.glyph(c).is_some(), "{name} lacks {c:?}");
            }
            let whole = font.glyphs.iter().all(|(_, rows)| rows.len() == font.h as usize);
            assert!(whole, "{name}: a glyph is not {} rows", font.h);
        }
    }
}
