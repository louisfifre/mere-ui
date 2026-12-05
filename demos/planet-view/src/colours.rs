//! The colours are derived from the card's own words by hashing, so the kit carries no fact of the game: a
//! word gives the same hue wherever it appears, and a card with other words gives other colours.

use crate::card::Json;

/// FNV-1a, 32 bits, over the word's UTF-8 bytes, taken mod 360 as a hue in degrees.
pub fn hue(word: &str) -> f32 {
    let mut h: u32 = 0x811c_9dc5;
    for b in word.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    (h % 360) as f32
}

pub fn hsl(h: f32, s: f32, l: f32) -> [u8; 3] {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [r, g, b].map(|v| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8)
}

pub fn base_colour(name: &str) -> [u8; 3] {
    hsl(hue(name), 0.45, 0.45)
}

pub fn band_colour(word: &str) -> [u8; 3] {
    hsl(hue(word), 0.55, 0.55)
}

/// The card's name and its band words: its "resources" strings, or the name alone when there are none.
pub fn words(card: &Json) -> (String, Vec<String>) {
    let name = card.get("name").and_then(Json::as_str).unwrap_or("").to_string();
    let mut bands: Vec<String> = card
        .get("resources")
        .and_then(Json::as_arr)
        .map(|a| a.iter().filter_map(|j| j.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    if bands.is_empty() {
        bands.push(name.clone());
    }
    (name, bands)
}

/// RGBA equirectangular: the base colour, with `n` bands as latitude stripes. The height is split into
/// 2n+1 equal rows; odd rows take the bands in order, even rows the base.
pub fn texture(card: &Json, width: u32, height: u32) -> Vec<u8> {
    let (name, bands) = words(card);
    let base = base_colour(&name);
    let n = bands.len() as u32;
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        let row = y * (2 * n + 1) / height;
        let c = if row % 2 == 1 { band_colour(&bands[(row / 2) as usize]) } else { base };
        for _ in 0..width {
            rgba.extend_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    rgba
}
