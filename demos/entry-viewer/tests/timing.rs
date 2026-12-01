//! What a setting's move and a frame cost at 4K, measured and printed, not asserted (but each below 5 s, so a test
//! never hangs silently). Run with `cargo test -p entry-viewer --release --test timing -- --nocapture`.

use entry_viewer::model::{Model, ViewKind};
use entry_viewer::viewer::Viewer;
use mere_app::{App, Event};
use mere_ui::Theme;
use mere_win32::Renderer;
use screensaver::params::{ENTRY_SETTINGS, Kind};
use screensaver::variants::ENTRY_VARIANTS;
use std::time::Instant;

const SCREEN: (u32, u32) = (3840, 2160);
const WINDOW: (u32, u32) = (2560, 1400);
const FRAMES: usize = 30;

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

#[test]
fn the_cost_of_a_setting_moved_at_4k() {
    for (p, preset) in ENTRY_VARIANTS.iter().enumerate() {
        let mut m = Model::new(1, p, SCREEN);
        let t = Instant::now();
        m.entry();
        println!("{}: first entry {:.0} ms", preset.name, ms(t));
        for set in ENTRY_SETTINGS {
            let field = &set.fields()[0];
            let now = m.get(field).unwrap();
            let next = match set.kind {
                Kind::Number { min, max, step } => {
                    let up = now + step as f64;
                    if up <= max as f64 { up } else { (now - step as f64).max(min as f64) }
                }
                Kind::Curve => (now + 0.05).min(1.0),
            };
            m.set(field, next).unwrap();
            let t = Instant::now();
            m.entry();
            let took = ms(t);
            println!("  {:<28} {took:>7.0} ms", set.name);
            assert!(took < 5000.0);
            m.set(field, now).unwrap();
            m.entry();
        }
    }
}

#[test]
fn the_frame_time_of_the_viewer_at_4k() {
    let mut r = Renderer::offscreen(WINDOW.0, WINDOW.1, 1.0).expect("renderer");
    for (name, kind) in [("whole", ViewKind::Whole), ("grain", ViewKind::Grain { centre: (1920, 1080) })] {
        let mut v = Viewer::new(Model::new(1, 0, SCREEN), Theme::dark()).view_kind(kind);
        let t = Instant::now();
        v.start(&mut r);
        v.event(Event::Resized { width_px: WINDOW.0, height_px: WINDOW.1, scale: 1.0 });
        v.frame(&mut r, 0.0);
        r.read_rgba().unwrap();
        println!("{name}: start and first frame {:.0} ms", ms(t));
        let t = Instant::now();
        for _ in 0..FRAMES {
            v.frame(&mut r, 0.0);
        }
        r.read_rgba().unwrap();
        let each = ms(t) / FRAMES as f64;
        println!("{name}: {each:.1} ms a frame playing, mean of {FRAMES}");
        assert!(each < 5000.0);
    }
}

/// A drag in the window: a new value every frame. The window's thread only asks; the solves come back as they can.
#[test]
fn the_frame_time_while_a_setting_is_dragged_at_4k() {
    let mut r = Renderer::offscreen(WINDOW.0, WINDOW.1, 1.0).expect("renderer");
    let mut v = Viewer::new(Model::new(1, 0, SCREEN), Theme::dark()).live(Box::new(mere_ui::MemoryClipboard::default()));
    v.start(&mut r);
    v.event(Event::Resized { width_px: WINDOW.0, height_px: WINDOW.1, scale: 1.0 });
    v.frame(&mut r, 0.0);
    let (mut worst, mut sum) = (0.0f64, 0.0f64);
    let t = Instant::now();
    for k in 0..120 {
        v.model().set("entry_roughness", 0.5 + (k % 50) as f64 * 0.01).unwrap();
        let f = Instant::now();
        v.frame(&mut r, 0.0);
        worst = worst.max(ms(f));
        sum += ms(f);
        // A display's pace.
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
    r.read_rgba().unwrap();
    println!("drag: {:.1} ms a frame on the window's thread, {worst:.1} at worst, over {:.1} s", sum / 120.0, t.elapsed().as_secs_f64());
}
