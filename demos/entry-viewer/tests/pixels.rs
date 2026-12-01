//! The window's stage shows the entry pixel for pixel: the target rectangle of a picture of the viewer equals the
//! core's CPU reference at the pixels the view keeps (one in N of the whole screen, or every one at the real grain).

use entry_viewer::model::{Model, ViewKind};
use entry_viewer::viewer::{PANEL_W, Viewer};
use mere_ui::Theme;
use saver::{Desktop, stand_in};
use screensaver::entry::dither;
use screensaver::{Look, Shade};

const SCREEN: (u32, u32) = (1920, 1080);
const WINDOW: (u32, u32) = (1600, 1000);
const T: f64 = 2.5;

fn near(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(&p, q)| (p as i32 - q as i32).abs() <= 1)
}

fn over(desk: [u8; 3], s: Shade) -> [u8; 3] {
    let a = s.alpha as f32 / 255.0;
    desk.map(|d| (d as f32 * (1.0 - a) + s.grey as f32 * a).round() as u8)
}

/// The shade of level `j` of `n`, as in `saver/tests/entry_gpu.rs`: the GPU's float may round a grain's level the
/// other way than the CPU's, which is the one difference allowed.
fn level_shade(look: &Look, j: i32, n: f32, d: f32) -> Shade {
    let s = look.shade_at((j as f32 + 0.5 - d) / n, d);
    let want = (j as f32 / n * 255.0).round() as u8;
    if s.alpha == want {
        return s;
    }
    let a = j as f32 / n;
    Shade { alpha: want, grey: (look.passage_grey * 4.0 * a * (1.0 - a)).round() as u8 }
}

fn check(preset: usize, kind: ViewKind) {
    let mut viewer = Viewer::new(Model::new(1, preset, SCREEN), Theme::dark()).view_kind(kind).at(T);
    let got = mere_win32::shot(&mut viewer, WINDOW.0, WINDOW.1, 1.0).expect("offscreen frame");
    let view = viewer.last_view().expect("the stage was laid out");
    let [tx, ty, tw, th] = view.target;
    assert!(tw > 100 && th > 100 && tx + tw <= WINDOW.0 && ty + th <= WINDOW.1, "target {:?}", view.target);
    // The panel is at the left: the stage starts past it.
    assert!(tx as f32 >= PANEL_W, "the stage starts at {tx}, inside the panel");
    if matches!(kind, ViewKind::Whole) {
        assert!(view.stride > 1, "the whole screen does not fit at one pixel in this window");
    }

    let desk = stand_in(Desktop::Light, SCREEN.0, SCREEN.1);
    // The transport bar floats over the stage: what it covers is the bar's, not the entry's.
    let bar = viewer.transport_rect().expect("the transport bar was laid out");
    let entry = viewer.model().entry();
    let n = entry.look.steps();
    let under = |x: u32, y: u32| x >= bar[0] && x < bar[0] + bar[2] && y >= bar[1] && y < bar[1] + bar[3];
    let mut covered = 0usize;
    let (mut flips, mut clear, mut black) = (0usize, 0usize, 0usize);
    for y in 0..th {
        for x in 0..tw {
            if under(tx + x, ty + y) {
                covered += 1;
                continue;
            }
            let (sx, sy) = (view.origin[0] + x * view.stride, view.origin[1] + y * view.stride);
            let (sx, sy) = (sx.min(SCREEN.0 - 1), sy.min(SCREEN.1 - 1));
            let (gx, gy) = ((sx / entry.grain).min(entry.cols - 1), (sy / entry.grain).min(entry.rows - 1));
            let s = entry.shade(T, (gy * entry.cols + gx) as usize);
            let di = ((sy * SCREEN.0 + sx) * 4) as usize;
            let d_rgb = [desk[di], desk[di + 1], desk[di + 2]];
            let want = over(d_rgb, s);
            let gi = (((ty + y) * WINDOW.0 + tx + x) * 4) as usize;
            let have = [got[gi], got[gi + 1], got[gi + 2]];
            clear += (s.alpha == 0) as usize;
            black += (want == [0, 0, 0]) as usize;
            if near(have, want) {
                continue;
            }
            let level = (s.alpha as f32 / 255.0 * n).round() as i32;
            let d = dither(gx, gy);
            let flip = [level - 1, level + 1]
                .into_iter()
                .filter(|&j| j >= 0 && j <= n as i32)
                .any(|j| near(have, over(d_rgb, level_shade(&entry.look, j, n, d))));
            assert!(flip, "pixel ({x}, {y}) of the target, screen pixel ({sx}, {sy}): expected {want:?}, actual {have:?}");
            flips += 1;
        }
    }
    let area = (tw * th) as usize - covered;
    // The bar covers a strip of the stage, never most of the entry.
    assert!(covered * 10 <= area, "the transport bar covers {covered} of {area} pixels");
    assert!(flips * 1000 <= area, "{flips} level flips of {area}");
    // A picture of nothing but desktop or nothing but black would pass for the wrong reason.
    assert!(clear > area / 20 && black > area / 20, "t={T} is not mid-entry: {clear} clear, {black} black of {area}");
}

#[test]
fn the_whole_view_is_the_entry_subsampled() {
    check(0, ViewKind::Whole);
}

#[test]
fn the_real_grain_view_is_the_entry_pixel_for_pixel() {
    check(0, ViewKind::Grain { centre: (SCREEN.0 * 2 / 3, SCREEN.1 / 2) });
}
