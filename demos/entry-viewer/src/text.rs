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
pub const HELP_MARK: &str = "?";
/// The two switches of the bar: each label names what it sets and never changes; the switch reads on or off.
pub const DARK_DESKTOP: &str = "Dark desktop";
pub const REAL_GRAIN: &str = "Real grain";
pub const ON: &str = "on";
pub const OFF: &str = "off";
pub const PLAY_FULL_SCREEN: &str = "Play full screen";
pub const KEYS_HELP: &str = "Keys: 1 to 6 presets · R replay · Space pause · N next seed · D desktop · G whole screen or real grain · C copy the settings";
pub const PRESETS: &str = "Presets";
pub const SETTINGS: &str = "Settings";
pub const SHOW_PANEL: &str = "Show the panel";
pub const HIDE_PANEL: &str = "Put the panel away";
pub const RESIZE_PANEL: &str = "Drag to resize the panel · double-click for its first width";
pub const MINIMIZE: &str = "Minimise";
pub const MAXIMIZE: &str = "Maximise";
pub const RESTORE: &str = "Restore";
pub const CLOSE: &str = "Close";
pub const COPIED: &str = "Settings copied: paste the line in a terminal to start the viewer on this look again.";
pub const CURVE_FIELDS: [&str; 4] = ["x1", "y1", "x2", "y2"];

/// The preset row's label once a setting has moved from the preset it started from.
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

/// A moment of the entry, in seconds: the clock at the left of the time slider, and its end at the right.
pub fn seconds(t: f64) -> String {
    format!("{t:.1} s")
}

/// What the seed's help says: which seed is on show, and how to keep it.
pub fn seed_help(seed: u64) -> String {
    format!("This entry is drawn from seed {seed}. Next seed draws another. C copies the line that starts the viewer on this seed with your settings.")
}

/// A number setting's value with the digits its step has.
pub fn number_value(v: f64, decimals: usize) -> String {
    format!("{v:.decimals$}")
}

/// A curve setting's four numbers, each named by its field.
pub fn curve_value(c: &[f64; 4]) -> String {
    CURVE_FIELDS.iter().zip(c).map(|(n, v)| format!("{n} {v:.2}")).collect::<Vec<_>>().join(" · ")
}
