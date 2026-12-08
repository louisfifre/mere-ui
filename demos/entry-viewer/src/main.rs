//! The entry viewer: a window of the kit where the entry is played with its settings, `--shot` for one offscreen
//! frame of that window, and `--play` for the saver window with the viewer's settings.

use entry_viewer::model::{Model, ViewKind};
use entry_viewer::text;
use entry_viewer::viewer::{MIN_SIZE, Viewer};
use mere_log::{Level, observe};
use mere_ui::Theme;
use saver::{Clock, SaverApp};
use screensaver::Params;
use screensaver::variants::ENTRY_VARIANTS;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

const USAGE: &str = "usage: entry-viewer [--seed N] [--preset NAME] [--set NAME=VALUE]... [--screen WxH] [--desktop light|dark] [--view whole|grain] [--panel open|closed] [--light]\n       entry-viewer --shot PATH [--at S] [--width PX] [--height PX] [--scroll PX] [--help SETTING|preset|seed] [the options above]\n       entry-viewer --play [--seed N] [--set NAME=VALUE]... [--lang en|fr]";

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
            "--lang" => parse_lang(&value()?)?,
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

/// Sets the language of every word from a `--lang` value; the parsers run before anything builds a word.
fn parse_lang(code: &str) -> Result<(), String> {
    let lang = mere_words::Lang::from_code(code).ok_or_else(|| format!("--lang is en or fr, got `{code}`"))?;
    mere_words::set_lang(lang);
    Ok(())
}

/// What the window and the picture share.
struct Args {
    shot: Option<String>,
    at: f64,
    width: u32,
    height: u32,
    scroll: f32,
    help: Option<String>,
    screen: Option<(u32, u32)>,
    seed: Option<u64>,
    preset: usize,
    sets: Vec<(String, f64)>,
    dark_desktop: bool,
    grain: bool,
    panel: bool,
    light: bool,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut a = Args {
        shot: None,
        at: 2.0,
        width: 1600,
        height: 1000,
        scroll: 0.0,
        help: None,
        screen: None,
        seed: None,
        preset: 0,
        sets: Vec::new(),
        dark_desktop: false,
        grain: false,
        panel: true,
        light: false,
    };
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        if flag == "--light" {
            a.light = true;
            continue;
        }
        let v = it.next().cloned().ok_or_else(|| format!("{flag} needs a value"))?;
        let num = |what: &str| format!("bad {what}: `{v}`");
        match flag.as_str() {
            "--shot" => a.shot = Some(v),
            "--at" => a.at = v.parse().map_err(|_| num("--at"))?,
            "--width" => a.width = v.parse().map_err(|_| num("--width"))?,
            "--height" => a.height = v.parse().map_err(|_| num("--height"))?,
            "--scroll" => a.scroll = v.parse().map_err(|_| num("--scroll"))?,
            "--help" => a.help = Some(v),
            "--lang" => parse_lang(&v)?,
            "--seed" => a.seed = Some(v.parse().map_err(|_| num("--seed"))?),
            "--screen" => {
                let (w, h) = v.split_once('x').ok_or_else(|| num("--screen (WxH)"))?;
                a.screen = Some((w.parse().map_err(|_| num("--screen"))?, h.parse().map_err(|_| num("--screen"))?));
            }
            "--preset" => {
                a.preset = ENTRY_VARIANTS
                    .iter()
                    .position(|p| p.name == v)
                    .ok_or_else(|| format!("no preset `{v}` (one of {})", ENTRY_VARIANTS.iter().map(|p| p.name).collect::<Vec<_>>().join(", ")))?
            }
            "--set" => {
                let (n, x) = v.split_once('=').ok_or_else(|| format!("--set wants NAME=VALUE, got `{v}`"))?;
                a.sets.push((n.to_string(), x.parse().map_err(|_| format!("parameter `{n}`: `{x}` is not a number"))?));
            }
            "--desktop" => {
                a.dark_desktop = match v.as_str() {
                    "light" => false,
                    "dark" => true,
                    other => return Err(format!("--desktop is light or dark, got `{other}`")),
                }
            }
            "--view" => {
                a.grain = match v.as_str() {
                    "whole" => false,
                    "grain" => true,
                    other => return Err(format!("--view is whole or grain, got `{other}`")),
                }
            }
            "--panel" => {
                a.panel = match v.as_str() {
                    "open" => true,
                    "closed" => false,
                    other => return Err(format!("--panel is open or closed, got `{other}`")),
                }
            }
            other => return Err(format!("unknown argument `{other}`")),
        }
    }
    if a.width == 0 || a.height == 0 || a.screen.is_some_and(|(w, h)| w == 0 || h == 0) {
        return Err("a picture or a screen has no size".into());
    }
    Ok(a)
}

fn run(a: Args) -> ExitCode {
    // The picture's screen is fixed so that a picture is the same on every machine; the window's is the display's.
    let screen = a.screen.unwrap_or_else(|| if a.shot.is_some() { (1920, 1080) } else { mere_win32::screen_px().unwrap_or((1920, 1080)) });
    let seed = a.seed.unwrap_or_else(|| if a.shot.is_some() { 1 } else { clock_seed() });
    observe!(Info, "seed {seed}: replay with --seed {seed}");
    let mut model = Model::new(seed, a.preset, screen);
    for (n, x) in &a.sets {
        if let Err(e) = model.set(n, *x) {
            eprintln!("{e}\n{USAGE}");
            return ExitCode::from(2);
        }
    }
    let theme = if a.light { Theme::light() } else { Theme::dark() };
    let mut viewer = Viewer::new(model, theme).dark_desktop(a.dark_desktop).panel_open(a.panel);
    if a.grain {
        viewer = viewer.view_kind(ViewKind::Grain { centre: (screen.0 / 2, screen.1 / 2) });
    }
    if let Some(path) = &a.shot {
        let mut viewer = viewer.at(a.at).panel_scrolled(a.scroll);
        if let Some(name) = &a.help {
            viewer = match viewer.help_open(name) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{e}
{USAGE}");
                    return ExitCode::from(2);
                }
            };
        }
        return match mere_win32::shot(&mut viewer, a.width, a.height, 1.0) {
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
    // The window draws its own bar (`viewer::bar`): the system's title bar is gone, its buttons are the kit's.
    let mut viewer = viewer.live(Box::new(mere_win32::SystemClipboard));
    let frame = mere_win32::Frame { own: true, min: MIN_SIZE, ..Default::default() };
    match mere_win32::run_with(text::WINDOW_TITLE.text(), &mut viewer, frame) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            observe!(Error, "the window failed: {e}");
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    let _log = mere_log::flush_on_drop();
    mere_log::add_sink(mere_log::stderr_sink(Level::Info));
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--play") {
        let play = match parse_play(&args[1..]) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("{e}\n{USAGE}");
                return ExitCode::from(2);
            }
        };
        observe!(Info, "seed {}: replay with --seed {}", play.seed, play.seed);
        let mut app = SaverApp::new(play.seed, play.params, Clock::Live(None), None);
        let run = mere_win32::run_saver(text::WINDOW_TITLE.text(), &mut app);
        observe!(Info, "{}", app.timing());
        return match run {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                observe!(Error, "the saver window failed: {e}");
                ExitCode::FAILURE
            }
        };
    }
    match parse(&args) {
        Ok(a) => run(a),
        Err(e) => {
            eprintln!("{e}\n{USAGE}");
            ExitCode::from(2)
        }
    }
}
