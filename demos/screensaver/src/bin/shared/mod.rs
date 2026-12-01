//! What the two page-writing programs share: the font, the text encodings, and the data a page replays.
//! Each program uses a part of it, so unused items are not a fault here.
#![allow(dead_code)]

use screensaver::entry::dither;
use screensaver::{Entry, Frame, Saver, Shade};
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

/// Per grain square, the frame at which it turns. Clamped to 254 so that a byte holds it.
pub fn entry_frames(entry: &Entry, fps: u32) -> Vec<u8> {
    entry.arrivals().iter().map(|&a| ((a as f64 * fps as f64).floor() as i64).clamp(0, 254) as u8).collect()
}

/// Neighbouring grain squares turn at nearly the same frame, so a row is sent as its first value and then
/// the steps, one 4-bit nibble each (step + 8, high nibble first); a jump beyond 7 is a 0 nibble then the
/// byte as two nibbles. One stream for all rows; the last byte is padded with a 0 nibble.
pub fn pack_rows(values: &[u8], cols: usize) -> Vec<u8> {
    let mut nibbles: Vec<u8> = Vec::with_capacity(values.len() + 8);
    let byte = |n: &mut Vec<u8>, v: u8| {
        n.push(v >> 4);
        n.push(v & 15);
    };
    for row in values.chunks(cols.max(1)) {
        byte(&mut nibbles, row[0]);
        for w in row.windows(2) {
            let d = w[1] as i16 - w[0] as i16;
            if (-7..=7).contains(&d) {
                nibbles.push((d + 8) as u8);
            } else {
                nibbles.push(0);
                byte(&mut nibbles, w[1]);
            }
        }
    }
    if nibbles.len() % 2 == 1 {
        nibbles.push(0);
    }
    nibbles.chunks(2).map(|p| p[0] << 4 | p[1]).collect()
}

/// The decoder of `pack_rows` for a page: `unpack(bytes, cols, count)` gives back a Uint8Array.
pub const UNPACK_JS: &str = r#"function unpack(b,cols,n){
  const o=new Uint8Array(n); let p=0;
  const nib=()=>{const v=b[p>>1]; return (p++&1)?v&15:v>>4;};
  for(let i=0;i<n;i++){
    if(i%cols===0){ o[i]=nib()<<4|nib(); }
    else { const d=nib(); o[i]=d?o[i-1]+d-8:nib()<<4|nib(); }
  }
  return o;
}"#;

/// Per grain square, its place value in one byte (0..255).
pub fn place_bytes(entry: &Entry) -> Vec<u8> {
    entry.places().iter().map(|&p| (p * 255.0).round().clamp(0.0, 255.0) as u8).collect()
}

/// Steps of the baked ramp: a grain's shade is read at its share of the ramp gone, to 1/RAMP_STEPS.
pub const RAMP_STEPS: usize = 128;

/// The entry's look baked for a page, as a JS object literal, so the page reads tables and holds no formula.
/// Every table holds indices into `pal`, base64 pairs of bytes (opacity, grey), as a look passes through at most
/// 256 shades. `endf`, the frame at which every grain is black; `lead`, the frames from the start to the front
/// of a grain whose arrival is frame 0; `pre`, base64 bytes, the shade `k` frames before the front for dither
/// spot b (row y & 3, column x & 3, b = (y & 3) * 4 + (x & 3)) at index (k - 1) * 16 + b, empty without a veil;
/// `inv`, base64 little-endian f32, for each place byte the share of the ramp one frame covers; `ramp`, base64
/// bytes, the shade at step s of the ramp for dither spot b at index s * 16 + b.
pub fn look_js(entry: &Entry, fps: u32) -> String {
    let look = &entry.look;
    let fps_f = fps as f32;
    let mut pal: Vec<Shade> = vec![Shade::CLEAR];
    let mut index = |s: Shade| -> u8 {
        let k = pal.iter().position(|&p| p == s).unwrap_or_else(|| {
            pal.push(s);
            pal.len() - 1
        });
        assert!(k < 256, "the look passes through more than 256 shades");
        k as u8
    };
    let mut pre = Vec::new();
    for k in 1.. {
        let row: Vec<Shade> = (0..16u32).map(|b| look.before(k as f32 / fps_f, dither(b & 3, b >> 2))).collect();
        if row.iter().all(|&s| s == Shade::CLEAR) {
            break;
        }
        pre.extend(row.into_iter().map(&mut index));
    }
    let inv: Vec<u8> = (0..256).flat_map(|u| (1.0 / (look.ramp(u as f32 / 255.0) * fps_f)).to_le_bytes()).collect();
    let mut ramp = Vec::with_capacity(RAMP_STEPS * 16);
    for s in 0..RAMP_STEPS {
        let x = (s as f32 + 0.5) / RAMP_STEPS as f32;
        for b in 0..16u32 {
            ramp.push(index(look.on_ramp(x, dither(b & 3, b >> 2))));
        }
    }
    let pal: Vec<u8> = pal.iter().flat_map(|s| [s.alpha, s.grey]).collect();
    format!(
        "{{endf:{},lead:{},pal:\"{}\",pre:\"{}\",inv:\"{}\",ramp:\"{}\"}}",
        (entry.end() * fps as f64).ceil() as u32,
        lead_frames(entry, fps),
        base64(&pal),
        base64(&pre),
        base64(&inv),
        base64(&ramp)
    )
}

/// The look's lead in whole frames: the variants choose leads that fall on a frame at 30 fps.
pub fn lead_frames(entry: &Entry, fps: u32) -> i64 {
    (entry.lead() * fps as f64).round() as i64
}

/// The page's side of `look_js`: `decodeLook` turns the tables into arrays and the palette into pixels, and
/// `shadeInto` writes one frame's pixels (canvas ImageData, little-endian RGBA) for a map of arrival frames.
pub const SHADE_JS: &str = r#"function decodeLook(L){
  const p=b64(L.pal); L.pal=new Uint32Array(p.length/2);
  for(let k=0;k<L.pal.length;k++){ const a=p[2*k], g=p[2*k+1]; L.pal[k]=(a<<24|g<<16|g<<8|g)>>>0; }
  L.pre=b64(L.pre); L.inv=new Float32Array(b64(L.inv).buffer); L.ramp=b64(L.ramp); return L;
}
function shadeInto(px,arr,place,cols,f,L){
  const V=L.pre.length/16, K=L.ramp.length/16, rows=arr.length/cols, P=L.pal;
  for(let y=0,i=0;y<rows;y++){
    const by=(y&3)<<2;
    for(let x=0;x<cols;x++,i++){
      const d=f-L.lead-arr[i];
      if(d<0){ px[i]=-d<=V?P[L.pre[(-d-1)*16+(by|(x&3))]]:0; continue; }
      const s=d*L.inv[place[i]];
      if(s>=1){ px[i]=0xFF000000; continue; }
      px[i]=P[L.ramp[Math.min(K-1,(s*K)|0)*16+(by|(x&3))]];
    }
  }
}"#;

/// What the seed drew, in one short English line for a page's corner.
pub fn drawn_text(entry: &Entry) -> String {
    let d = &entry.drawn;
    format!(
        "{:?} side, {} start{}, spread {:.1} s, ramp {:.1} s, bend {:.1}",
        entry.side,
        d.starts,
        if d.starts > 1 { "s" } else { "" },
        d.seconds,
        entry.look.ramp_seconds,
        entry.look.bend
    )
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

#[cfg(test)]
mod tests {
    use super::*;
    use screensaver::rand::hash;

    /// The same decoding as `UNPACK_JS`, written apart so that the two are checked against one rule.
    fn unpack(b: &[u8], cols: usize, n: usize) -> Vec<u8> {
        let mut p = 0;
        let mut nib = || {
            let v = b[p >> 1];
            let r = if p & 1 == 1 { v & 15 } else { v >> 4 };
            p += 1;
            r
        };
        let mut o = vec![0u8; n];
        for i in 0..n {
            if i % cols == 0 {
                o[i] = nib() << 4 | nib();
            } else {
                let d = nib();
                o[i] = if d != 0 { (o[i - 1] as i16 + d as i16 - 8) as u8 } else { nib() << 4 | nib() };
            }
        }
        o
    }

    /// The same reading as `SHADE_JS` for one grain, written apart so that the tables are checked against the core.
    fn baked(entry: &Entry, fps: u32, f: i64, i: usize) -> (u8, u8) {
        let look = &entry.look;
        let a = entry_frames(entry, fps)[i] as i64;
        let p = place_bytes(entry)[i];
        let (gx, gy) = ((i % entry.cols as usize) as u32, (i / entry.cols as usize) as u32);
        let d = f - lead_frames(entry, fps) - a;
        if d < 0 {
            let s = look.before(-d as f32 / fps as f32, screensaver::entry::dither(gx, gy));
            return (s.alpha, s.grey);
        }
        let s = d as f32 / (look.ramp(p as f32 / 255.0) * fps as f32);
        if s >= 1.0 {
            return (255, 0);
        }
        let step = ((s * RAMP_STEPS as f32) as usize).min(RAMP_STEPS - 1);
        let s = look.on_ramp((step as f32 + 0.5) / RAMP_STEPS as f32, screensaver::entry::dither(gx, gy));
        (s.alpha, s.grey)
    }

    #[test]
    fn the_baked_look_follows_the_core() {
        use screensaver::variants::ENTRY_VARIANTS;
        let fps = 30;
        for v in &ENTRY_VARIANTS {
            let e = Entry::new(5, &v.params(), 320, 180);
            assert!(look_js(&e, fps).starts_with("{endf:"));
            // The page works in whole frames and on a byte of place, so it is compared with the core at the
            // frame's own time, for a grain whose arrival falls on a frame: there, only the ramp's step differs.
            let (mut worst, mut far, mut n) = (0i32, 0, 0);
            let lead = lead_frames(&e, fps);
            assert!((e.lead() * fps as f64 - lead as f64).abs() < 1e-3, "{}: a lead off the frames", v.name);
            for i in (0..e.arrivals().len()).step_by(97) {
                let a = e.arrivals()[i] as f64 * fps as f64;
                if (a - a.floor()).abs() > 0.02 {
                    continue;
                }
                let front = a.floor() as i64 + lead;
                for f in front - 120..front + 120 {
                    let want = e.look.shade(((f - front) as f64 / fps as f64) as f32, (e.places()[i] * 255.0).round() / 255.0, {
                        let (gx, gy) = ((i % e.cols as usize) as u32, (i / e.cols as usize) as u32);
                        screensaver::entry::dither(gx, gy)
                    });
                    let got = baked(&e, fps, f, i);
                    let off = (want.grey as i32 - got.1 as i32).abs().max((want.alpha as i32 - got.0 as i32).abs());
                    worst = worst.max(off);
                    far += (off > 8) as usize;
                    n += 1;
                }
            }
            assert!(n > 0, "{}: no grain arrives on a frame", v.name);
            // One step of the ramp is 1/128 of it: a few levels on the steepest bend, or, rarely, a whole dither
            // level where the step's middle falls on the other side of a grain's threshold.
            let p = v.params();
            let level = if p.entry_dither_steps >= 1.0 {
                let top = if p.entry_black >= 0.5 { 255.0 } else { p.entry_peak_grey };
                (top / p.entry_dither_steps.round()).ceil() as i32 + 1
            } else {
                8
            };
            assert!(worst <= level, "{}: the baked look is {worst} levels away from the core", v.name);
            assert!(far * 20 <= n, "{}: {far} of {n} baked shades are more than 8 levels away", v.name);
        }
    }

    #[test]
    fn small_steps_round_trip_and_cost_a_nibble() {
        let mut v = 100i16;
        let values: Vec<u8> = (0..1000u64).map(|i| {
            v = (v + (hash(7, i) % 15) as i16 - 7).clamp(0, 254);
            v as u8
        }).collect();
        let packed = pack_rows(&values, 50);
        assert_eq!(unpack(&packed, 50, values.len()), values);
        // 20 rows: a byte each, then 49 nibbles each, at most (escapes are rare in a walk this gentle).
        assert!(packed.len() < values.len() * 6 / 10, "{} bytes for {} values", packed.len(), values.len());
    }

    #[test]
    fn large_jumps_and_odd_lengths_round_trip() {
        for (n, cols) in [(1usize, 1usize), (7, 3), (200, 13), (201, 201), (64, 8)] {
            let values: Vec<u8> = (0..n as u64).map(|i| (hash(3, i) % 255) as u8).collect();
            assert_eq!(unpack(&pack_rows(&values, cols), cols, n), values, "{n} values in rows of {cols}");
        }
        let edges = [0u8, 254, 0, 7, 0, 8, 1, 254, 247, 240, 233, 233];
        assert_eq!(unpack(&pack_rows(&edges, 12), 12, 12), edges);
        assert_eq!(unpack(&pack_rows(&edges, 5), 5, 12), edges);
    }
}
