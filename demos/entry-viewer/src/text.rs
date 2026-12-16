
use mere_words::{lang, words};

pub const HELP_MARK: &str = "?";
pub const CURVE_FIELDS: [&str; 4] = ["x1", "y1", "x2", "y2"];

words! {
    WINDOW_TITLE = "Entry viewer", "Visionneuse de l'entrée";
    PRESET = "Preset", "Préréglage";
    REPLAY = "Replay", "Rejouer";
    PAUSE = "Pause", "Pause";
    PLAY = "Play", "Lecture";
    NEXT_SEED = "Next seed", "Graine suivante";
    SEED = "Seed", "Graine";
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
    OWN_SETTINGS = "Your own settings (started from {name})", "Vos propres réglages (partis de {name})";
    WHOLE_CAPTION = "Whole screen {w} × {h}, one pixel in {n}", "Écran entier {w} × {h}, un pixel sur {n}";
    GRAIN_CAPTION = "Real grain, from pixel ({x}, {y}) of {w} × {h}", "Grain réel, depuis le pixel ({x}, {y}) de {w} × {h}";
    SEED_HELP = "This entry is drawn from seed {seed}. Next seed draws another. C copies the line that starts the viewer on this seed with your settings.", "Cette entrée est tirée de la graine {seed}. Graine suivante en tire une autre. C copie la ligne qui rouvre la visionneuse sur cette graine avec vos réglages.";
}


pub fn own_settings(name: &str) -> String {
    OWN_SETTINGS.fill(lang(), &[("name", &name)])
}

pub fn whole_caption(w: u32, h: u32, n: u32) -> String {
    WHOLE_CAPTION.fill(lang(), &[("w", &w), ("h", &h), ("n", &n)])
}

pub fn grain_caption(x: u32, y: u32, w: u32, h: u32) -> String {
    GRAIN_CAPTION.fill(lang(), &[("x", &x), ("y", &y), ("w", &w), ("h", &h)])
}

pub fn seconds(t: f64) -> String {
    format!("{t:.1} s")
}

pub fn seed_help(seed: u64) -> String {
    SEED_HELP.fill(lang(), &[("seed", &seed)])
}

pub fn number_value(v: f64, decimals: usize) -> String {
    format!("{v:.decimals$}")
}

pub fn curve_value(c: &[f64; 4]) -> String {
    CURVE_FIELDS.iter().zip(c).map(|(n, v)| format!("{n} {v:.2}")).collect::<Vec<_>>().join(" · ")
}
