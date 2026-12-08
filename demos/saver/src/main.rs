//! Starts the saver: a window over the display, or one picture of it with `--shot`.

use mere_log::{Level, observe};
use saver::{Clock, Desktop, SaverApp};
use screensaver::Params;
use screensaver::variants::entry_variant;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

const USAGE: &str = "usage: saver [--seed N] [--set NAME=VALUE]... [--seconds S] [--log DIR] [--shot PATH --at S [--width PX] [--height PX] [--desktop light|dark]]";

struct Args {
    seed: Option<u64>,
    params: Params,
    seconds: Option<f64>,
    log: Option<String>,
    shot: Option<String>,
    at: f64,
    width: u32,
    height: u32,
    desktop: Desktop,
}

fn parse(args: &[String]) -> Result<Args, String> {
    // The look the maintainer kept; `--set` changes it from there.
    let look = entry_variant("one-bit-tight").expect("the kept look is in the table").params();
    let mut a = Args { seed: None, params: look, seconds: None, log: None, shot: None, at: 0.0, width: 1920, height: 1080, desktop: Desktop::Light };
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let mut value = || it.next().cloned().ok_or_else(|| format!("{flag} needs a value"));
        match flag.as_str() {
            "--seed" => a.seed = Some(value()?.parse().map_err(|_| "bad --seed".to_string())?),
            "--set" => {
                let v = value()?;
                let (n, x) = v.split_once('=').ok_or_else(|| format!("--set wants NAME=VALUE, got `{v}`"))?;
                let x: f32 = x.parse().map_err(|_| format!("parameter `{n}`: `{x}` is not a number"))?;
                a.params.set(n, x)?;
            }
            "--log" => a.log = Some(value()?),
            "--seconds" => a.seconds = Some(value()?.parse().map_err(|_| "bad --seconds".to_string())?),
            "--shot" => a.shot = Some(value()?),
            "--at" => a.at = value()?.parse().map_err(|_| "bad --at".to_string())?,
            "--width" => a.width = value()?.parse().map_err(|_| "bad --width".to_string())?,
            "--height" => a.height = value()?.parse().map_err(|_| "bad --height".to_string())?,
            "--desktop" => {
                a.desktop = match value()?.as_str() {
                    "light" => Desktop::Light,
                    "dark" => Desktop::Dark,
                    other => return Err(format!("--desktop is light or dark, got `{other}`")),
                }
            }
            other => return Err(format!("unknown argument `{other}`")),
        }
    }
    if a.width == 0 || a.height == 0 {
        return Err("the picture has no size".into());
    }
    Ok(a)
}

/// A seed from the clock, mixed once so that two starts a nanosecond apart differ in every bit.
fn clock_seed() -> u64 {
    let x = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
    (x ^ (x >> 33)).wrapping_mul(0xff51afd7ed558ccd)
}

fn main() -> ExitCode {
    // Held to the end of main, so that the last figures still queued reach the console and the file.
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
    if let Some(dir) = &a.log {
        mere_log::install_panic_hook();
        match mere_log::jsonl_sink(std::path::Path::new(dir), "saver", Level::Info, 1 << 20, 3) {
            Ok(sink) => mere_log::add_sink(sink),
            Err(e) => eprintln!("cannot open the log in {dir}: {e}"),
        }
    }
    let seed = a.seed.unwrap_or_else(clock_seed);
    observe!(Info, "seed {seed}: replay with --seed {seed}");

    if let Some(path) = &a.shot {
        let mut app = SaverApp::new(seed, a.params, Clock::Fixed(a.at), Some(a.desktop));
        return match mere_win32::shot(&mut app, a.width, a.height, 1.0) {
            Ok(rgba) => match std::fs::write(path, mere_png::encode(a.width, a.height, &rgba)) {
                Ok(()) => {
                    println!("{path}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    observe!(Error, "cannot write {path}: {e}");
                    ExitCode::FAILURE
                }
            },
            Err(e) => {
                observe!(Error, "the picture failed: {e}");
                ExitCode::FAILURE
            }
        };
    }

    let mut app = SaverApp::new(seed, a.params, Clock::Live(None), None);
    if let Some(s) = a.seconds {
        app = app.with_close_after(s);
    }
    let run = mere_win32::run_saver("Screensaver", &mut app);
    observe!(Info, "{}", app.timing());
    match run {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            observe!(Error, "the saver window failed: {e}");
            ExitCode::FAILURE
        }
    }
}
