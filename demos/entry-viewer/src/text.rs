//! The viewer's own words, in one place. A setting's label and sentence are not here: they come from
//! `screensaver::params::ENTRY_SETTINGS`, so that every viewer says the same thing beside a control.

use mere_words::{lang, words};

/// A symbol, not a word: the same in every language.
pub const HELP_MARK: &str = "?";
pub const CURVE_FIELDS: [&str; 4] = ["x1", "y1", "x2", "y2"];

words! {
    /// The window's title.
    WINDOW_TITLE = "Entry viewer", "Visionneuse de l'entrée";
    PRESET = "Preset", "Préréglage";
    REPLAY = "Replay", "Rejouer";
    PAUSE = "Pause", "Pause";
    PLAY = "Play", "Lecture";
    NEXT_SEED = "Next seed", "Graine suivante";
    SEED = "Seed", "Graine";
    /// The two switches of the bar: each label names what it sets and never changes; the switch reads on or off.
    DARK_DESKTOP = "Dark desktop", "Bureau sombre";
    REAL_GRAIN = "Real grain", "Grain réel";
    ON = "on", "activé";
    OFF = "off", "désactivé";
    PLAY_FULL_SCREEN = "Play full screen", "Lire en plein écran";
    KEYS_HELP = "Keys: 1 to 6 presets · R replay · Space pause · N next seed · D desktop · G whole screen or real grain · C copy the settings", "Touches : 1 à 6 préréglages · R rejouer · Espace pause · N graine suivante · D bureau · G écran entier ou grain réel · C copier les réglages";
    PRESETS = "Presets", "Préréglages";
    SETTINGS = "Settings", "Réglages";
    SHOW_PANEL = "Show the panel", "Afficher le panneau";
    HIDE_PANEL = "Put the panel away", "Ranger le panneau";
    RESIZE_PANEL = "Drag to resize the panel · double-click for its first width", "Glisser pour redimensionner le panneau · double-clic pour sa largeur d'origine";
    MINIMIZE = "Minimise", "Réduire";
    MAXIMIZE = "Maximise", "Agrandir";
    RESTORE = "Restore", "Restaurer";
    CLOSE = "Close", "Fermer";
    COPIED = "Settings copied: paste the line in a terminal to start the viewer on this look again.", "Réglages copiés : collez la ligne dans un terminal pour rouvrir la visionneuse sur ce rendu.";
    /// The preset row's label once a setting has moved from the preset it started from.
    OWN_SETTINGS = "Your own settings (started from {name})", "Vos propres réglages (partis de {name})";
    WHOLE_CAPTION = "Whole screen {w} × {h}, one pixel in {n}", "Écran entier {w} × {h}, un pixel sur {n}";
    GRAIN_CAPTION = "Real grain, from pixel ({x}, {y}) of {w} × {h}", "Grain réel, depuis le pixel ({x}, {y}) de {w} × {h}";
    SEED_HELP = "This entry is drawn from seed {seed}. Next seed draws another. C copies the line that starts the viewer on this seed with your settings.", "Cette entrée est tirée de la graine {seed}. Graine suivante en tire une autre. C copie la ligne qui rouvre la visionneuse sur cette graine avec vos réglages.";
}

// Numbers keep the decimal point in both languages: formatting numbers by language is not done yet.

pub fn own_settings(name: &str) -> String {
    OWN_SETTINGS.fill(lang(), &[("name", &name)])
}

/// Caption of the whole-screen view: one pixel in `n` is shown.
pub fn whole_caption(w: u32, h: u32, n: u32) -> String {
    WHOLE_CAPTION.fill(lang(), &[("w", &w), ("h", &h), ("n", &n)])
}

/// Caption of the real-grain view: one device pixel per pixel of the entry, from (`x`, `y`).
pub fn grain_caption(x: u32, y: u32, w: u32, h: u32) -> String {
    GRAIN_CAPTION.fill(lang(), &[("x", &x), ("y", &y), ("w", &w), ("h", &h)])
}

/// A moment of the entry, in seconds: the clock at the left of the time slider, and its end at the right.
pub fn seconds(t: f64) -> String {
    format!("{t:.1} s")
}

/// What the seed's help says: which seed is on show, and how to keep it.
pub fn seed_help(seed: u64) -> String {
    SEED_HELP.fill(lang(), &[("seed", &seed)])
}

/// A number setting's value with the digits its step has.
pub fn number_value(v: f64, decimals: usize) -> String {
    format!("{v:.decimals$}")
}

/// A curve setting's four numbers, each named by its field.
pub fn curve_value(c: &[f64; 4]) -> String {
    CURVE_FIELDS.iter().zip(c).map(|(n, v)| format!("{n} {v:.2}")).collect::<Vec<_>>().join(" · ")
}
