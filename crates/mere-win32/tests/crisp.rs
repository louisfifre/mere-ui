//! The pixel style: a crisp line has no grey fringe, and under an integer scale every logical pixel of the
//! whole frame (crisp line, antialiased disc, text) is one square of N x N physical pixels.

use mere_app::{App, Event, Gfx};
use mere_draw::DrawList;
use mere_math::{Color, Vec2};

const W: u32 = 64;
const H: u32 = 40;
const GROUND: u32 = 0x101418;
const INK: u32 = 0xe8c060;

struct Plot;

impl App for Plot {
    fn start(&mut self, _: &mut dyn Gfx) {}
    fn event(&mut self, _: Event) -> bool {
        false
    }
    fn frame(&mut self, gfx: &mut dyn Gfx, _: f32) -> bool {
        gfx.begin(Color::hex(GROUND));
        let mut list = DrawList::default();
        let v = Vec2::new;
        // A small series: flat, shallow, steep, falling, then a 1-in-3 slope.
        list.crisp_polyline(&[v(2.0, 30.0), v(10.0, 30.0), v(20.0, 24.0), v(24.0, 6.0), v(34.0, 20.0), v(62.0, 11.0)], Color::hex(INK));
        list.disc(v(50.0, 31.0), 5.5, Color::hex(0x60a0e8));
        list.text(v(2.0, 1.0), "x", 10.0, Color::hex(0xffffff));
        gfx.draw_list(&list);
        gfx.end();
        false
    }
}

fn rgb(rgba: &[u8], w: u32, x: u32, y: u32) -> u32 {
    let i = ((y * w + x) * 4) as usize;
    (rgba[i] as u32) << 16 | (rgba[i + 1] as u32) << 8 | rgba[i + 2] as u32
}

fn save(name: &str, w: u32, h: u32, rgba: &[u8]) {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, mere_png::encode(w, h, rgba)).expect("write png");
}

#[test]
fn a_crisp_line_has_only_its_own_colour() {
    // Drawn alone, so that the disc's and the text's antialiasing cannot be mistaken for the line's.
    struct Line;
    impl App for Line {
        fn start(&mut self, _: &mut dyn Gfx) {}
        fn event(&mut self, _: Event) -> bool {
            false
        }
        fn frame(&mut self, gfx: &mut dyn Gfx, _: f32) -> bool {
            gfx.begin(Color::hex(GROUND));
            let mut list = DrawList::default();
            let v = Vec2::new;
            list.crisp_polyline(&[v(1.5, 38.2), v(20.0, 2.0), v(40.0, 30.0), v(63.0, 25.0)], Color::hex(INK));
            gfx.draw_list(&list);
            gfx.end();
            false
        }
    }
    let rgba = mere_win32::shot(&mut Line, W, H, 1.0).expect("offscreen frame");
    let cells: std::collections::HashSet<_> =
        mere_draw::crisp_cells(&[Vec2::new(1.5, 38.2), Vec2::new(20.0, 2.0), Vec2::new(40.0, 30.0), Vec2::new(63.0, 25.0)]).into_iter().collect();
    for y in 0..H {
        for x in 0..W {
            let want = if cells.contains(&(x as i32, y as i32)) { INK } else { GROUND };
            assert_eq!(rgb(&rgba, W, x, y), want, "pixel ({x}, {y})");
        }
    }
}

#[test]
fn an_integer_scale_makes_every_pixel_a_square() {
    let one = mere_win32::shot_pixel(&mut Plot, W, H, 1).expect("offscreen frame");
    save("crisp_x1.png", W, H, &one);
    for n in [2, 3] {
        let (w, h) = (W * n, H * n);
        let big = mere_win32::shot_pixel(&mut Plot, w, h, n).expect("offscreen frame");
        save(&format!("crisp_x{n}.png"), w, h, &big);
        // Each physical pixel is the logical pixel it belongs to, exactly: no blend between squares.
        for y in 0..h {
            for x in 0..w {
                let (a, b) = (rgb(&big, w, x, y), rgb(&one, W, x / n, y / n));
                assert_eq!(a, b, "x{n}: pixel ({x}, {y}) is {a:06x}, its logical pixel {b:06x}");
            }
        }
    }
}

#[test]
fn an_integer_scale_reports_the_scale_and_the_full_size() {
    struct Probe(Option<((u32, u32), f32)>);
    impl App for Probe {
        fn start(&mut self, _: &mut dyn Gfx) {}
        fn event(&mut self, _: Event) -> bool {
            false
        }
        fn frame(&mut self, gfx: &mut dyn Gfx, _: f32) -> bool {
            self.0 = Some((gfx.size_px(), gfx.scale()));
            gfx.begin(Color::hex(GROUND));
            gfx.end();
            false
        }
    }
    let mut p = Probe(None);
    // A size that does not divide: the last partial square is still drawn.
    let rgba = mere_win32::shot_pixel(&mut p, 101, 50, 3).expect("offscreen frame");
    assert_eq!(p.0, Some(((101, 50), 3.0)));
    assert_eq!(rgb(&rgba, 101, 100, 49), GROUND);
}
