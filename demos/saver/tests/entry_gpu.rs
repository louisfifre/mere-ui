//! The entry drawn by the GPU over a stand-in desktop equals the core's CPU reference, pixel by pixel.

use mere_app::{App, Event, Gfx};
use mere_draw::{Dissolve, DissolveView, TimesId};
use mere_math::Color;
use saver::{Clock, Desktop, SaverApp, stand_in};
use screensaver::entry::dither;
use screensaver::{Params, Saver, Shade};
use std::path::Path;

const W: u32 = 400;
const H: u32 = 240;

type Setting = (&'static str, f32);

/// An entry variant, then settings moved over it: every preset, and the ends of the sliders.
const CASES: [(&str, &[Setting]); 13] = [
    ("one-bit", &[]),
    ("blob", &[]),
    ("circuit", &[]),
    ("one-bit", &[("entry_bits", 3.0), ("entry_grain_px", 1.0)]),
    ("blob", &[("entry_bits", 8.0), ("entry_passage_grey", 40.0), ("entry_grain_px", 4.0), ("entry_darken_seconds", 5.0), ("entry_starts", 4.0), ("entry_wobble", 1.0)]),
    ("one-bit", &[("entry_bits", 2.0), ("entry_roughness", 2.0), ("entry_darken_seconds", 0.05), ("entry_darken_curve_x1", 1.0), ("entry_darken_curve_y1", 0.0), ("entry_darken_curve_x2", 0.0), ("entry_darken_curve_y2", 1.0)]),
    ("blob", &[("entry_bits", 4.0), ("entry_darken_curve_x1", 0.0), ("entry_darken_curve_y1", 1.0), ("entry_darken_curve_x2", 0.0), ("entry_darken_curve_y2", 1.0), ("entry_darken_seconds", 2.0)]),
    ("pressure", &[]),
    ("circuit-solid", &[]),
    ("one-bit", &[("entry_pattern", 1.0)]),
    ("blob", &[("entry_pattern", 1.0)]),
    ("circuit", &[("entry_circuit_fill", 2.0)]),
    ("one-bit-tight", &[]),
];

fn params((name, settings): (&str, &[Setting])) -> Params {
    let mut p = screensaver::variants::entry_variant(name).unwrap().params();
    for (n, v) in settings {
        p.set(n, *v).unwrap();
    }
    p
}

fn near(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(&p, q)| (p as i32 - q as i32).abs() <= 1)
}

fn over(desk: [u8; 3], s: Shade) -> [u8; 3] {
    let a = s.alpha as f32 / 255.0;
    desk.map(|d| (d as f32 * (1.0 - a) + s.grey as f32 * a).round() as u8)
}

/// The shade of level `j` of `n`: the core's own formula at the middle of the level, which floors back to `j`;
/// built by hand if it ever does not.
fn level_shade(look: &screensaver::Look, j: i32, n: f32, d: f32) -> Shade {
    let s = look.shade_at((j as f32 + 0.5 - d) / n, d);
    let want = (j as f32 / n * 255.0).round() as u8;
    if s.alpha == want {
        return s;
    }
    let a = j as f32 / n;
    Shade { alpha: want, grey: (look.passage_grey * 4.0 * a * (1.0 - a)).round() as u8 }
}

fn px(rgba: &[u8], x: u32, y: u32) -> [u8; 3] {
    let i = ((y * W + x) * 4) as usize;
    [rgba[i], rgba[i + 1], rgba[i + 2]]
}

fn write(name: &str, rgba: &[u8]) {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, mere_png::encode(W, H, rgba)).unwrap();
    println!("wrote {}", path.display());
}

struct Outcome {
    flips: usize,
    failure: Option<String>,
    expected: Vec<u8>,
}

fn compare(saver: &Saver, desk: &[u8], t: f64, got: &[u8]) -> Outcome {
    let entry = saver.entry();
    let n = entry.look.steps();
    let mut out = Outcome { flips: 0, failure: None, expected: vec![255; got.len()] };
    for y in 0..H {
        for x in 0..W {
            let (gx, gy) = (x / entry.grain, y / entry.grain);
            let s = entry.shade(t, (gy * entry.cols + gx) as usize);
            let di = ((y * W + x) * 4) as usize;
            let d_rgb = [desk[di], desk[di + 1], desk[di + 2]];
            let want = over(d_rgb, s);
            out.expected[di..di + 3].copy_from_slice(&want);
            let have = px(got, x, y);
            if near(have, want) {
                continue;
            }
            // The GPU's float may round a grain's level the other way than the CPU's: one level off.
            let level = (s.alpha as f32 / 255.0 * n).round() as i32;
            let d = dither(gx, gy);
            let flip = [level - 1, level + 1]
                .into_iter()
                .filter(|&j| j >= 0 && j <= n as i32)
                .any(|j| near(have, over(d_rgb, level_shade(&entry.look, j, n, d))));
            if flip {
                out.flips += 1;
            } else if out.failure.is_none() {
                out.failure = Some(format!("pixel ({x}, {y}): expected {want:?}, actual {have:?}"));
            }
        }
    }
    out
}

fn shot(seed: u64, p: &Params, t: f64, desktop: Desktop) -> Vec<u8> {
    let mut app = SaverApp::new(seed, p.clone(), Clock::Fixed(t), Some(desktop));
    mere_win32::shot(&mut app, W, H, 1.0).expect("offscreen frame")
}

#[test]
fn the_gpu_entry_equals_the_cores_reference() {
    let (mut comparisons, mut flipped) = (0usize, 0usize);
    for seed in [1u64, 7] {
        for (c, settings) in CASES.iter().enumerate() {
            let p = params(*settings);
            let saver = Saver::new(seed, &p, W, H);
            let desktop = if (c + seed as usize) % 2 == 0 { Desktop::Light } else { Desktop::Dark };
            let desk = stand_in(desktop, W, H);
            for share in [0.25, 0.5, 0.8] {
                let t = saver.entry_end() * share;
                let got = shot(seed, &p, t, desktop);
                let o = compare(&saver, &desk, t, &got);
                println!("seed {seed} case {} {desktop:?} t={t:.2}: {} flips of {}", c + 1, o.flips, W * H);
                if let Some(f) = &o.failure {
                    write("saver_entry_gpu.png", &got);
                    write("saver_entry_expected.png", &o.expected);
                    panic!("seed {seed} case {} t={t:.2}: {f}", c + 1);
                }
                comparisons += 1;
                flipped += o.flips;
                assert!(o.flips * 1000 <= (W * H) as usize, "seed {seed} case {}: {} level flips", c + 1, o.flips);
            }
        }
    }
    println!("{comparisons} comparisons, {flipped} pixels differing by a level");
}

#[test]
fn the_entry_starts_on_the_desktop_and_ends_black() {
    for (seed, desktop) in [(1u64, Desktop::Light), (7, Desktop::Dark)] {
        let p = Params::default();
        let end = Saver::new(seed, &p, W, H).entry_end();
        let desk = stand_in(desktop, W, H);
        let start = shot(seed, &p, 0.0, desktop);
        for y in 0..H {
            for x in 0..W {
                let i = ((y * W + x) * 4) as usize;
                assert!(near(px(&start, x, y), [desk[i], desk[i + 1], desk[i + 2]]), "t=0, pixel ({x}, {y})");
            }
        }
        let last = shot(seed, &p, end - 0.001, desktop);
        for y in 0..H {
            for x in 0..W {
                assert!(near(px(&last, x, y), [0, 0, 0]), "just before the end, pixel ({x}, {y}): {:?}", px(&last, x, y));
            }
        }
    }
}

const GROUND: [u8; 3] = [204, 102, 51];

/// The smallest app that draws the entry's dissolve into a view of a picture of another size than the entry.
struct ViewApp<'a> {
    saver: &'a Saver,
    t: f64,
    view: DissolveView,
}

impl App for ViewApp<'_> {
    fn start(&mut self, gfx: &mut dyn Gfx) {
        let e = self.saver.entry();
        gfx.upload_times(TimesId(0), e.cols, e.rows, e.arrivals());
    }
    fn event(&mut self, _: Event) -> bool {
        true
    }
    fn frame(&mut self, gfx: &mut dyn Gfx, _: f32) -> bool {
        let e = self.saver.entry();
        let [r, g, b] = GROUND.map(|c| c as f32 / 255.0);
        gfx.begin(Color { r, g, b, a: 1.0 });
        gfx.draw_dissolve(&Dissolve {
            times: TimesId(0),
            square_px: e.grain,
            now: self.t as f32,
            steps: e.look.steps() as u32,
            seconds: e.look.darken,
            curve: e.look.curve,
            passage_grey: e.look.passage_grey,
            view: self.view,
        });
        true
    }
}

fn check_view(stride: u32, origin: [u32; 2]) {
    const PW: u32 = 800;
    const PH: u32 = 600;
    let rect = [37u32, 21, 640, 360];
    let p = Params::default();
    let saver = Saver::new(1, &p, 1920, 1080);
    let entry = saver.entry();
    let t = saver.entry_end() * 0.5;
    let mut app = ViewApp { saver: &saver, t, view: DissolveView { target: rect, origin, stride } };
    let got = mere_win32::shot(&mut app, PW, PH, 1.0).expect("offscreen frame");
    let n = entry.look.steps();
    let mut flips = 0usize;
    for y in 0..PH {
        for x in 0..PW {
            let i = ((y * PW + x) * 4) as usize;
            let have = [got[i], got[i + 1], got[i + 2]];
            let inside = x >= rect[0] && x < rect[0] + rect[2] && y >= rect[1] && y < rect[1] + rect[3];
            if !inside {
                assert_eq!(have, GROUND, "outside the rectangle, pixel ({x}, {y})");
                continue;
            }
            let sx = origin[0] + (x - rect[0]) * stride;
            let sy = origin[1] + (y - rect[1]) * stride;
            // The origin plus the stride reaches past the map's edge; the shader keeps the last square there.
            let (gx, gy) = ((sx / entry.grain).min(entry.cols - 1), (sy / entry.grain).min(entry.rows - 1));
            let s = entry.shade(t, (gy * entry.cols + gx) as usize);
            let want = over(GROUND, s);
            if near(have, want) {
                continue;
            }
            let level = (s.alpha as f32 / 255.0 * n).round() as i32;
            let d = dither(gx, gy);
            let flip = [level - 1, level + 1]
                .into_iter()
                .filter(|&j| j >= 0 && j <= n as i32)
                .any(|j| near(have, over(GROUND, level_shade(&entry.look, j, n, d))));
            assert!(flip, "stride {stride}, pixel ({x}, {y}) of the picture: expected {want:?}, actual {have:?}");
            flips += 1;
        }
    }
    assert!(flips * 1000 <= (rect[2] * rect[3]) as usize, "stride {stride}: {flips} level flips");
}

#[test]
fn a_dissolve_view_subsamples_the_entry_with_a_stride_of_three() {
    check_view(3, [96, 54]);
}

#[test]
fn a_dissolve_view_at_stride_one_shows_the_real_grain() {
    check_view(1, [96, 54]);
}
