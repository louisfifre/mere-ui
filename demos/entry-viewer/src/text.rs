//! The viewer's own words, in one place. A setting's label and sentence are not here: they come from
//! `screensaver::params::ENTRY_SETTINGS`, so that every viewer says the same thing beside a control.

/// The window's title.
pub const WINDOW_TITLE: &str = "Entry viewer";
pub const PRESET: &str = "Preset";
pub const REPLAY: &str = "Replay";
pub const PAUSE: &str = "Pause";
pub const PLAY: &str = "Play";
pub const NEXT_SEED: &str = "Next seed";
pub const SEED: &str = "Seed";
pub const TIME: &str = "Time";
pub const LIGHT_DESKTOP: &str = "Light desktop";
pub const DARK_DESKTOP: &str = "Dark desktop";
pub const WHOLE_SCREEN: &str = "Whole screen";
pub const REAL_GRAIN: &str = "Real grain";
pub const PLAY_FULL_SCREEN: &str = "Play full screen";
pub const KEYS_HELP: &str = "Keys: 1 to 5 presets · R replay · Space pause · N next seed · D desktop · G whole screen or real grain";
pub const PRESETS: &str = "Presets";
pub const VIEW: &str = "View";
pub const SETTINGS: &str = "Settings";
pub const CURVE_FIELDS: [&str; 4] = ["x1", "y1", "x2", "y2"];

/// The preset line while every setting is the preset's.
pub fn preset_named(name: &str) -> String {
    format!("{PRESET}: {name}")
}

/// The preset line once a setting has moved from the preset it started from.
pub fn own_settings(name: &str) -> String {
    format!("Your own settings (started from {name})")
}

/// Caption of the whole-screen view: one pixel in `n` is shown.
pub fn whole_caption(w: u32, h: u32, n: u32) -> String {
    format!("Whole screen {w} × {h}, one pixel in {n}")
}

/// Caption of the real-grain view: one device pixel per pixel of the entry, from (`x`, `y`).
pub fn grain_caption(x: u32, y: u32, w: u32, h: u32) -> String {
    format!("Real grain, from pixel ({x}, {y}) of {w} × {h}")
}

/// The clock beside the Time slider: where the entry is and where it ends, in seconds.
pub fn time_of(t: f64, end: f64) -> String {
    format!("{t:.1} s of {end:.1} s")
}

/// The seed of the entry on show.
pub fn seed_is(seed: u64) -> String {
    format!("{SEED} {seed}")
}

/// A number setting's value with the digits its step has.
pub fn number_value(v: f64, decimals: usize) -> String {
    format!("{v:.decimals$}")
}

/// A curve setting's four numbers, each named by its field.
pub fn curve_value(c: &[f64; 4]) -> String {
    CURVE_FIELDS.iter().zip(c).map(|(n, v)| format!("{n} {v:.2}")).collect::<Vec<_>>().join(" · ")
}
