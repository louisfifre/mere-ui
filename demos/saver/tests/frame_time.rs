//! Frame times at 4K, measured and printed, not asserted (but each below 2 s, so a test never hangs silently).
//! Run with `cargo test -p saver --release -- --nocapture`. The log tells the device: "using WARP" is software.

use mere_app::{App, Event};
use mere_win32::Renderer;
use saver::{Clock, SaverApp};
use screensaver::Params;
use std::time::Instant;

const W: u32 = 3840;
const H: u32 = 2160;
const FRAMES: usize = 30;

#[test]
fn the_frame_time_of_the_entry_and_the_scene_at_4k() {
    mere_log::add_sink(mere_log::stderr_sink(mere_log::Level::Info));
    let mut r = Renderer::offscreen(W, H, 1.0).expect("renderer");
    // No stand-in desktop: the window draws none, the live desktop shows through.
    let mut app = SaverApp::new(1, Params::default(), Clock::Fixed(0.0), None);

    let started = Instant::now();
    app.start(&mut r);
    let start = started.elapsed();
    app.event(Event::Resized { width_px: W, height_px: H, scale: 1.0 });
    println!("start: {:.1} ms (the core's preparation and the upload)", start.as_secs_f64() * 1e3);
    // A debug build prepares the core far slower than a release one: the bound is for the release figures.
    assert!(cfg!(debug_assertions) || start.as_secs_f64() < 2.0);

    let saver = app.saver().unwrap();
    let end = saver.entry_end();
    let handover = Params::default().handover_seconds as f64;
    let entry_times: Vec<f64> = (0..FRAMES).map(|k| end * 0.5 * k as f64 / FRAMES as f64).collect();
    let scene_times: Vec<f64> = (0..FRAMES).map(|k| end + handover + k as f64 * 0.1).collect();
    let lit: usize = scene_times.iter().map(|&t| saver.frame(t).lit()).sum();

    for (name, times) in [("entry", &entry_times), ("scene", &scene_times)] {
        let began = Instant::now();
        for &t in times.iter() {
            app.set_fixed(t);
            app.frame(&mut r, 0.0);
        }
        r.read_rgba().expect("read back");
        let ms = began.elapsed().as_secs_f64() * 1e3 / FRAMES as f64;
        println!("{name}: {ms:.2} ms a frame at {W} x {H}, mean of {FRAMES}");
        assert!(cfg!(debug_assertions) || ms < 2000.0, "{name} frames take {ms} ms");
        if name == "scene" {
            println!("scene: {:.1} lit cells a frame", lit as f64 / FRAMES as f64);
        }
    }
}

/// The scene keeps few cells lit (the core's tests bound it at 5 %), but a person can raise that with
/// `--set`: this draws every cell of the 4K grid lit, one text command each, the most a frame can hold.
#[test]
fn the_frame_time_of_a_full_grid_of_glyphs_at_4k() {
    use mere_app::Gfx;
    use mere_draw::{Cmd, DrawList, Weight};
    use mere_math::{Color, Vec2};
    let p = Params::default();
    let mut r = Renderer::offscreen(W, H, 1.0).expect("renderer");
    let (cols, rows) = screensaver::Saver::grid_for(&p, W, H);
    let glyphs = ['-', '/', '|', '\\', '.', '·'];
    let mut list = DrawList::default();
    for row in 0..rows {
        for col in 0..cols {
            let g = 0.1 + 0.25 * ((row as usize * 7 + col as usize * 3) % 4) as f32 / 4.0;
            list.cmds.push(Cmd::Text {
                at: Vec2::new(col as f32 * p.cell_px + 8.0, row as f32 * p.cell_px + 4.0),
                text: glyphs[(row as usize + col as usize) % glyphs.len()].to_string(),
                size: p.glyph_px,
                color: Color { r: g, g, b: g, a: 1.0 },
                weight: Weight::default(),
            });
        }
    }
    let began = Instant::now();
    for _ in 0..FRAMES {
        r.begin(Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 });
        r.draw_list(&list);
        r.end();
    }
    r.read_rgba().expect("read back");
    let ms = began.elapsed().as_secs_f64() * 1e3 / FRAMES as f64;
    println!("full grid: {ms:.2} ms a frame for {} glyphs at {W} x {H}, mean of {FRAMES}", list.cmds.len());
    assert!(cfg!(debug_assertions) || ms < 2000.0, "a full grid takes {ms} ms");
}
