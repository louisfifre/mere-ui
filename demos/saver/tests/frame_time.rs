//! Frame times at 4K, measured and printed, not asserted (but each below 2 s, so a test never hangs silently).
//! Run with `cargo test -p saver --release -- --nocapture`. The log tells the device: "using WARP" is software.

use mere_app::{App, Event};
use mere_win32::Renderer;
use saver::{Clock, Desktop, SaverApp};
use screensaver::Params;
use std::time::Instant;

const W: u32 = 3840;
const H: u32 = 2160;
const FRAMES: usize = 30;

#[test]
fn the_frame_time_of_the_entry_and_the_scene_at_4k() {
    mere_log::add_sink(mere_log::stderr_sink(mere_log::Level::Info));
    let mut r = Renderer::offscreen(W, H, 1.0).expect("renderer");
    let mut app = SaverApp::new(1, Params::default(), Clock::Fixed(0.0), Some(Desktop::Light));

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
