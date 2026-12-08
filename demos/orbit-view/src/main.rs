//! The orbit view's demo. `orbit-view` opens the window; `orbit-view --shot PATH [--width PX] [--height PX]
//! [--turn PX]` writes one offscreen picture and exits, `--turn` first dragging the sphere that many pixels to
//! the right through the same pointer path as the window.

use mere_app::{App, Button, Event};
use mere_log::{Level, observe};
use mere_math::Vec2;
use orbit_view::Demo;
use std::process::ExitCode;

const USAGE: &str = "usage: orbit-view\n       orbit-view --shot PATH [--width PX] [--height PX] [--turn PX]";

struct Args {
    shot: Option<String>,
    width: u32,
    height: u32,
    turn: f32,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut a = Args { shot: None, width: 640, height: 480, turn: 0.0 };
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let v = it.next().cloned().ok_or_else(|| format!("{flag} needs a value"))?;
        let bad = || format!("bad {flag}: `{v}`");
        match flag.as_str() {
            "--shot" => a.shot = Some(v.clone()),
            "--width" => a.width = v.parse().map_err(|_| bad())?,
            "--height" => a.height = v.parse().map_err(|_| bad())?,
            "--turn" => a.turn = v.parse().map_err(|_| bad())?,
            other => return Err(format!("unknown argument `{other}`")),
        }
    }
    if a.width == 0 || a.height == 0 {
        return Err("a picture has no size".into());
    }
    Ok(a)
}

fn shoot(a: &Args, path: &str) -> Result<(), String> {
    let mut demo = Demo::new();
    let pic = |demo: &mut Demo| mere_win32::shot(demo, a.width, a.height, 1.0).map_err(|e| format!("the picture failed: {e}"));
    pic(&mut demo)?;
    if a.turn != 0.0 {
        let c = Vec2::new(a.width as f32 / 2.0, a.height as f32 / 2.0);
        let to = Vec2::new(c.x + a.turn, c.y);
        demo.event(Event::PointerMoved { pos: c });
        demo.event(Event::PointerDown { pos: c, button: Button::Left, clicks: 1 });
        pic(&mut demo)?;
        demo.event(Event::PointerMoved { pos: to });
        pic(&mut demo)?;
        demo.event(Event::PointerUp { pos: to, button: Button::Left });
        pic(&mut demo)?;
        demo.settle();
    }
    let rgba = pic(&mut demo)?;
    std::fs::write(path, mere_png::encode(a.width, a.height, &rgba)).map_err(|e| format!("cannot write {path}: {e}"))?;
    println!("{path}");
    Ok(())
}

fn main() -> ExitCode {
    let _log = mere_log::flush_on_drop();
    mere_log::add_sink(mere_log::stderr_sink(Level::Info));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a = match parse(&args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    if let Some(path) = &a.shot {
        return match shoot(&a, path) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                observe!(Error, "{e}");
                ExitCode::FAILURE
            }
        };
    }
    match mere_win32::run("Orbit view", &mut Demo::new()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            observe!(Error, "the window failed: {e}");
            ExitCode::FAILURE
        }
    }
}
