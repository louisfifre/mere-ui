//! The dissolve shader, offscreen: what it draws must equal the screensaver core's `Look::shade`.

use mere_app::Gfx;
use mere_draw::{Dissolve, DissolveView, TimesId};
use mere_math::Color;
use mere_win32::Renderer;

const GROUND: [u8; 3] = [200, 150, 100];
const BAYER: [u32; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
const SQUARE: u32 = 2;
const COLS: u32 = 32;
const ROWS: u32 = 24;

/// Columns 0..8 never reached, 8..16 long past, 16..32 at time 0.
fn times() -> Vec<f32> {
    (0..COLS * ROWS).map(|i| match i % COLS {
        0..8 => 100.0,
        8..16 => -100.0,
        _ => 0.0,
    }).collect()
}

fn ground() -> Color {
    Color { r: GROUND[0] as f32 / 255.0, g: GROUND[1] as f32 / 255.0, b: GROUND[2] as f32 / 255.0, a: 1.0 }
}

/// The curve 1 - (1 - x)^2 at each sixty-fourth.
fn curve() -> [f32; mere_draw::DISSOLVE_CURVE] {
    std::array::from_fn(|i| 1.0 - (1.0 - i as f32 / 64.0).powi(2))
}

fn dissolve(steps: u32, passage_grey: f32) -> Dissolve {
    // Half the curve gone, on its 32nd value: 1 - (1 - 0.5)^2 = 0.75.
    Dissolve { times: TimesId(1), square_px: SQUARE, now: 2.25, steps, seconds: 4.5, curve: curve(), passage_grey, view: DissolveView::WHOLE }
}

fn render(steps: u32, passage_grey: f32) -> Vec<u8> {
    let mut r = Renderer::offscreen(64, 48, 1.0).expect("renderer");
    r.upload_times(TimesId(1), COLS, ROWS, &times());
    r.begin(ground());
    r.draw_dissolve(&dissolve(steps, passage_grey));
    r.end();
    r.read_rgba().unwrap()
}

fn px(rgba: &[u8], x: u32, y: u32) -> [u8; 3] {
    let i = ((y * 64 + x) * 4) as usize;
    [rgba[i], rgba[i + 1], rgba[i + 2]]
}

fn near(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(&p, q)| (p as i32 - q as i32).abs() <= 1)
}

#[test]
fn the_dissolve_equals_the_cores_shade() {
    let rgba = render(255, 0.0);
    for y in 0..48 {
        for x in 0..64 {
            let (gx, gy) = (x / SQUARE, y / SQUARE);
            let want = match gx {
                0..8 => GROUND,
                8..16 => [0, 0, 0],
                _ => {
                    let d = (BAYER[((gy & 3) * 4 + (gx & 3)) as usize] as f32 + 0.5) / 16.0;
                    let level = ((0.75f32 * 255.0 + d).floor() / 255.0).min(1.0);
                    let alpha = (level * 255.0).round() / 255.0;
                    GROUND.map(|c| (c as f32 * (1.0 - alpha)).round() as u8)
                }
            };
            assert!(near(px(&rgba, x, y), want), "pixel ({x}, {y}): {:?}, wanted {want:?}", px(&rgba, x, y));
        }
    }
}

#[test]
fn one_bit_is_the_ground_or_black_by_the_threshold() {
    let rgba = render(1, 64.0);
    let mut black = 0;
    for gy in 0..ROWS {
        for gx in 16..COLS {
            let p = px(&rgba, gx * SQUARE, gy * SQUARE);
            if near(p, [0, 0, 0]) {
                black += 1;
            } else {
                assert!(near(p, GROUND), "square ({gx}, {gy}): {p:?}");
            }
        }
    }
    assert_eq!(black, (COLS - 16) * ROWS * 12 / 16);
}

#[test]
fn the_curve_is_read_on_a_line_between_its_values() {
    // Halfway between its 32nd and 33rd values, in 255 steps, the opacity is the mean of the two; before a
    // square's time it is clear.
    let mut r = Renderer::offscreen(64, 48, 1.0).expect("renderer");
    r.upload_times(TimesId(1), COLS, ROWS, &times());
    r.begin(ground());
    r.draw_dissolve(&Dissolve { now: 4.5 * 32.5 / 64.0, ..dissolve(255, 0.0) });
    r.end();
    let rgba = r.read_rgba().unwrap();
    let c = curve();
    let a = c[32] + (c[33] - c[32]) * 0.5;
    for y in 0..48 {
        for x in 0..64 {
            let (gx, gy) = (x / SQUARE, y / SQUARE);
            let want = match gx {
                0..8 => GROUND,
                8..16 => [0, 0, 0],
                _ => {
                    let d = (BAYER[((gy & 3) * 4 + (gx & 3)) as usize] as f32 + 0.5) / 16.0;
                    let level = ((a * 255.0 + d).floor() / 255.0).min(1.0);
                    let alpha = (level * 255.0).round() / 255.0;
                    GROUND.map(|c| (c as f32 * (1.0 - alpha)).round() as u8)
                }
            };
            assert!(near(px(&rgba, x, y), want), "pixel ({x}, {y}): {:?}, wanted {want:?}", px(&rgba, x, y));
        }
    }
}

#[test]
fn a_wrong_length_or_an_unknown_id_draws_nothing() {
    let mut r = Renderer::offscreen(64, 48, 1.0).expect("renderer");
    r.upload_times(TimesId(2), COLS, ROWS, &[0.0; 5]);
    r.upload_times(TimesId(3), 0, ROWS, &[]);
    for id in [TimesId(2), TimesId(3), TimesId(9)] {
        r.begin(ground());
        r.draw_dissolve(&Dissolve { times: id, ..dissolve(255, 0.0) });
        r.end();
        let rgba = r.read_rgba().unwrap();
        assert!(rgba.chunks_exact(4).all(|p| near([p[0], p[1], p[2]], GROUND)), "{id:?} drew something");
    }
}
