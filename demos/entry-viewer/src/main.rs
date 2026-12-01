//! The entry viewer. For now only `--play` (the saver window with the viewer's settings); the window itself
//! comes with the next part.

use entry_viewer::text;
use mere_log::{Level, observe};
use saver::{Clock, SaverApp};
use screensaver::Params;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

const USAGE: &str = "usage: entry-viewer --play [--seed N] [--set NAME=VALUE]...";

struct Play {
    seed: u64,
    params: Params,
}

/// Parses what `Model::play_args` writes, after `--play`.
fn parse_play(args: &[String]) -> Result<Play, String> {
    let mut seed = None;
    let mut params = Params::default();
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let mut value = || it.next().cloned().ok_or_else(|| format!("{flag} needs a value"));
        match flag.as_str() {
            "--seed" => seed = Some(value()?.parse().map_err(|_| "bad --seed".to_string())?),
            "--set" => {
                let v = value()?;
                let (n, x) = v.split_once('=').ok_or_else(|| format!("--set wants NAME=VALUE, got `{v}`"))?;
                let x: f32 = x.parse().map_err(|_| format!("parameter `{n}`: `{x}` is not a number"))?;
                params.set(n, x)?;
            }
            other => return Err(format!("unknown argument `{other}`")),
        }
    }
    Ok(Play { seed: seed.unwrap_or_else(clock_seed), params })
}

/// A seed from the clock, mixed once so that two starts a nanosecond apart differ in every bit.
fn clock_seed() -> u64 {
    let x = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
    (x ^ (x >> 33)).wrapping_mul(0xff51afd7ed558ccd)
}

fn main() -> ExitCode {
    mere_log::add_sink(mere_log::stderr_sink(Level::Info));
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) != Some("--play") {
        eprintln!("{}", text::NO_WINDOW_YET);
        return ExitCode::from(2);
    }
    let play = match parse_play(&args[1..]) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    observe!(Info, "seed {}: replay with --seed {}", play.seed, play.seed);
    let mut app = SaverApp::new(play.seed, play.params, Clock::Live(None), None);
    let run = mere_win32::run_saver(text::WINDOW_TITLE, &mut app);
    observe!(Info, "{}", app.timing());
    match run {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            observe!(Error, "the saver window failed: {e}");
            ExitCode::FAILURE
        }
    }
}
