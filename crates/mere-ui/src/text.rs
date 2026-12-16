
use mere_draw::Weight;

pub const ADVANCE_EM: f32 = 0.6;
pub const ASCENT_EM: f32 = 1.025;
pub const DESCENT_EM: f32 = 0.275;
pub const XHEIGHT_EM: f32 = 0.516;
pub const BODY_LINE: f32 = 18.0;

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Tone {
    Text,
    Muted,
    Warn,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct TextLook {
    pub size: f32,
    pub line: f32,
    pub weight: Weight,
    pub tone: Tone,
    pub tracking: f32,
}

impl TextLook {
    pub fn body(tone: Tone) -> TextLook {
        TextLook { size: 12.0, line: BODY_LINE, weight: Weight::Regular, tone, tracking: 0.0 }
    }
    pub fn status(tone: Tone) -> TextLook {
        TextLook { size: 11.0, line: 16.0, weight: Weight::Regular, tone, tracking: 0.0 }
    }
    pub fn heading() -> TextLook {
        TextLook { size: 12.0, line: 15.0, weight: Weight::SemiBold, tone: Tone::Text, tracking: 0.72 }
    }
    pub fn small(tone: Tone) -> TextLook {
        TextLook { size: 11.0, line: 16.5, weight: Weight::Regular, tone, tracking: 0.0 }
    }
    pub fn label() -> TextLook {
        TextLook { size: 11.0, line: 16.5, weight: Weight::Regular, tone: Tone::Muted, tracking: 0.88 }
    }
    pub(crate) fn step(&self) -> f32 {
        ADVANCE_EM * self.size + self.tracking
    }
    pub fn width(&self, s: &str) -> f32 {
        cells_of(s) as f32 * self.step()
    }
}

// UAX #11 reduced table: Wide and Fullwidth take 2 cells; half-width katakana (U+FF61..FF9F) stays 1.
pub fn cells(c: char) -> usize {
    const WIDE: [(u32, u32); 15] = [
        (0x1100, 0x115F),
        (0x2E80, 0x303E),
        (0x3041, 0x33FF),
        (0x3400, 0x4DBF),
        (0x4E00, 0x9FFF),
        (0xA000, 0xA4CF),
        (0xAC00, 0xD7A3),
        (0xF900, 0xFAFF),
        (0xFE30, 0xFE4F),
        (0xFF00, 0xFF60),
        (0xFFE0, 0xFFE6),
        (0x1F300, 0x1F64F),
        (0x1F900, 0x1F9FF),
        (0x20000, 0x2FFFD),
        (0x30000, 0x3FFFD),
    ];
    let u = c as u32;
    if WIDE.iter().any(|&(a, b)| (a..=b).contains(&u)) { 2 } else { 1 }
}

pub fn cells_of(s: &str) -> usize {
    s.chars().map(cells).sum()
}
pub fn ellipsize(s: &str, look: TextLook, w: f32) -> String {
    if look.width(s) <= w + 0.01 {
        return s.to_string();
    }
    let step = look.step();
    let n = ((w - step) / step + 1e-3).floor().max(0.0) as usize;
    let mut out = String::new();
    let mut used = 0;
    for c in s.chars() {
        if used + cells(c) > n {
            break;
        }
        used += cells(c);
        out.push(c);
    }
    out.push('\u{2026}');
    out
}

pub fn ellipsize_start(s: &str, look: TextLook, w: f32) -> String {
    if look.width(s) <= w + 0.01 {
        return s.to_string();
    }
    let step = look.step();
    let n = ((w - step) / step + 1e-3).floor().max(0.0) as usize;
    let mut kept = Vec::new();
    let mut used = 0;
    for c in s.chars().rev() {
        if used + cells(c) > n {
            break;
        }
        used += cells(c);
        kept.push(c);
    }
    let mut out = String::from('\u{2026}');
    out.extend(kept.iter().rev());
    out
}

pub fn wrap_lines(s: &str, look: TextLook, w: f32) -> Vec<String> {
    wrap_lines_after(s, look, w, 0.0)
}

pub fn wrap_lines_after(s: &str, look: TextLook, w: f32, lead: f32) -> Vec<String> {
    let step = look.step();
    let per_of = |room: f32| ((room + 0.01) / step).floor().max(1.0) as usize;
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut cur_n = 0usize;
    for word in s.split_whitespace() {
        let room = if lines.is_empty() { w - lead } else { w } + 0.01;
        let n = cells_of(word);
        let joined = if cur_n == 0 { n } else { cur_n + 1 + n };
        if joined as f32 * step <= room {
            if cur_n > 0 {
                cur.push(' ');
            }
            cur.push_str(word);
            cur_n = joined;
            continue;
        }
        let first_open = lines.is_empty() && cur_n == 0 && lead > 0.0;
        if cur_n > 0 {
            lines.push(std::mem::take(&mut cur));
            cur_n = 0;
        }
        if !first_open && n as f32 * step <= w + 0.01 {
            cur.push_str(word);
            cur_n = n;
            continue;
        }
        let chars: Vec<char> = word.chars().collect();
        let mut at = 0;
        while at < chars.len() {
            let per = per_of(if lines.is_empty() { w - lead } else { w });
            let (mut end, mut used) = (at, 0);
            while end < chars.len() && (end == at || used + cells(chars[end]) <= per) {
                used += cells(chars[end]);
                end += 1;
            }
            let piece: String = chars[at..end].iter().collect();
            at = end;
            if at < chars.len() {
                lines.push(piece);
            } else {
                cur_n = used;
                cur = piece;
            }
        }
    }
    if cur_n > 0 {
        lines.push(cur);
    }
    lines
}

pub fn text_width(s: &str, size: f32) -> f32 {
    cells_of(s) as f32 * ADVANCE_EM * size
}

// DirectWrite's line box is the content box, not CSS's half-leading box: text is drawn lower by that half-leading.
pub(crate) fn half_leading(look: TextLook) -> f32 {
    (look.line - (ASCENT_EM + DESCENT_EM) * look.size) / 2.0
}

pub(crate) fn baseline(look: TextLook) -> f32 {
    half_leading(look) + ASCENT_EM * look.size
}
