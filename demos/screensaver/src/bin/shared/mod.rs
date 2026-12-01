//! What the page-writing programs share: the font, the text encodings and the scene's marks.

use screensaver::{Frame, Saver};
use std::fmt::Write as _;

/// IBM Plex Mono, Latin-1 subset; its licence comment stays in each page that embeds it.
pub const FONT: &[u8] = include_bytes!("../../../../../fonts/IBMPlexMono-Regular-Latin1.woff2");

pub fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                s.push(T[(n >> (18 - 6 * i) & 63) as usize] as char)
            } else {
                s.push('=')
            }
        }
    }
    s
}

/// A JS/HTML-safe string literal: anything but plain letters and digits becomes a \u escape.
pub fn js_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        if c.is_ascii_alphanumeric() || c == ' ' || c == '.' || c == '_' || c == '-' || c == '=' {
            o.push(c)
        } else {
            let _ = write!(o, "\\u{{{:x}}}", c as u32);
        }
    }
    o + "\""
}

/// How many frames lie between two scene times at `fps`.
pub fn scene_frame_count(from: f64, to: f64, fps: u32) -> usize {
    ((to - from) * fps as f64).round().max(0.0) as usize
}

/// The scene's frames from `from` to `to` (seconds after `entry_end()`) at `fps`, only the cells inside
/// `crop` (col, row, cols, rows). Returns the marks (u16 little-endian index inside the crop, glyph index, grey,
/// per mark), the u32 little-endian start of each frame in marks (one more than there are frames), and the glyphs.
pub fn scene_marks(saver: &Saver, from: f64, to: f64, fps: u32, crop: (u16, u16, u16, u16)) -> (Vec<u8>, Vec<u8>, String) {
    let (c0, r0, cw, ch) = crop;
    let (gc, gr) = saver.grid();
    assert!(c0 as u32 + cw as u32 <= gc as u32 && r0 as u32 + ch as u32 <= gr as u32, "the crop leaves the grid");
    assert!(cw as usize * ch as usize <= 65536, "a crop of {cw}x{ch} cells does not fit a u16 index");
    let mut frame = Frame::new(gc, gr);
    let (mut marks, mut starts, mut glyphs) = (Vec::new(), Vec::new(), Vec::<char>::new());
    let mut total = 0u32;
    for k in 0..scene_frame_count(from, to, fps) {
        saver.frame_into(saver.entry_end() + from + k as f64 / fps as f64, &mut frame);
        starts.extend(total.to_le_bytes());
        for r in r0..r0 + ch {
            for c in c0..c0 + cw {
                let cell = frame.at(c, r);
                if cell.glyph == ' ' {
                    continue;
                }
                let g = glyphs.iter().position(|&x| x == cell.glyph).unwrap_or_else(|| {
                    glyphs.push(cell.glyph);
                    glyphs.len() - 1
                });
                assert!(g < 256, "more than 256 glyphs");
                marks.extend(((r - r0) as u16 * cw + (c - c0)).to_le_bytes());
                marks.push(g as u8);
                marks.push(cell.grey);
                total += 1;
            }
        }
    }
    starts.extend(total.to_le_bytes());
    (marks, starts, glyphs.into_iter().collect())
}
