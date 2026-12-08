//! The viewer's state without a window: the seed, the settings, the preset they started from, the entry solved
//! for them and the geometry of what is shown. Pure, so that every rule is tested without a display.

use screensaver::params::ENTRY_SETTINGS;
use screensaver::variants::ENTRY_VARIANTS;
use screensaver::{Entry, Params, Spread};

/// What a viewer holds. `seed`, `params` and `screen` are plain fields: `entry` compares them with what it was
/// built from, so no setter can forget to mark anything stale.
#[derive(Clone)]
pub struct Model {
    pub seed: u64,
    pub params: Params,
    /// Index in `ENTRY_VARIANTS` last chosen: the preset the label compares against.
    pub preset: usize,
    /// The screen the entry is solved for, in device pixels.
    pub screen: (u32, u32),
    built: Option<Built>,
    generation: u64,
    seen: u64,
}

/// What the current entry was made from, kept to decide what has to be solved again.
struct Built {
    seed: u64,
    screen: (u32, u32),
    params: Params,
    /// Kept apart because `Entry` owns its spread and `from_spread` takes one by value.
    spread: Spread,
    /// None once `build` gave it away: the spread stays for the next one.
    entry: Option<Entry>,
}

/// A model is cloned for its settings only: the entry it holds stays with it.
impl Clone for Built {
    fn clone(&self) -> Built {
        Built { seed: self.seed, screen: self.screen, params: self.params.clone(), spread: self.spread.clone(), entry: None }
    }
}

/// The fields `Spread::new` reads whatever the style.
const SPREAD_ALWAYS: [&str; 6] = [
    "entry_style", "entry_start_inside", "entry_start_corner", "entry_detail_px", "entry_detail_seconds", "entry_speckle_seconds",
];
/// Only the circuit's solve reads these. `entry_starts` and `entry_start_gap` are in its coarse map (the organic
/// style applies them later, in `Pace`, and the pressure style does not read them).
const SPREAD_CIRCUIT: [&str; 9] = [
    "entry_starts", "entry_start_gap", "entry_circuit_px", "entry_patch_px", "entry_unevenness", "entry_circuit_run_min",
    "entry_circuit_run_max", "entry_circuit_lanes", "entry_circuit_lane_speed",
];
const SPREAD_PRESSURE: [&str; 5] =
    ["entry_coarse_px", "entry_patch_px", "entry_unevenness", "entry_pressure_sharpness", "entry_pressure_zone_px"];

fn value_of(p: &Params, name: &str) -> Option<f32> {
    p.entries().into_iter().find(|(n, _)| *n == name).map(|(_, v)| v)
}

/// Whether going from `old` to `new` changes what `Spread::new` would make. The style decides which fields it
/// reads, so a change of style always solves again.
fn spread_differs(old: &Params, new: &Params) -> bool {
    if old.entry_style != new.entry_style {
        return true;
    }
    let extra: &[&str] = if new.entry_style >= 1.5 {
        &SPREAD_PRESSURE
    } else if new.entry_style >= 0.5 {
        &SPREAD_CIRCUIT
    } else {
        &[]
    };
    SPREAD_ALWAYS.iter().chain(extra).any(|n| value_of(old, n) != value_of(new, n))
}

impl Model {
    pub fn new(seed: u64, preset: usize, screen: (u32, u32)) -> Model {
        let mut m = Model { seed, params: Params::default(), preset, screen, built: None, generation: 0, seen: 0 };
        m.choose_preset(preset);
        m
    }

    /// The defaults with preset `i` over them, as the saver starts from; the label then names it.
    pub fn choose_preset(&mut self, i: usize) {
        let mut p = Params::default();
        ENTRY_VARIANTS[i].apply(&mut p).unwrap_or_else(|e| panic!("{e}"));
        self.params = p;
        self.preset = i;
    }

    /// Whether a setting's field has moved from the preset it started from: the settings are then "your own". Only
    /// the settings' fields count: a parameter no slider reaches cannot make the entry "your own".
    pub fn own_settings(&self) -> bool {
        let reference = ENTRY_VARIANTS[self.preset].params();
        !ENTRY_SETTINGS.iter().flat_map(|s| s.fields()).all(|f| value_of(&self.params, &f) == value_of(&reference, &f))
    }

    /// Sets one parameter by its field name (a count rounds, as `Params::set` does).
    pub fn set(&mut self, name: &str, value: f64) -> Result<(), String> {
        self.params.set(name, value as f32)
    }

    /// One parameter's value by field name.
    pub fn get(&self, name: &str) -> Option<f64> {
        value_of(&self.params, name).map(f64::from)
    }

    /// The entry for the current seed, screen and parameters. The spread is solved again only when it would
    /// differ (`spread_differs`, or a new seed or screen); a slider that only paces the spread reuses it, which is
    /// what keeps a drag smooth at 4K.
    pub fn entry(&mut self) -> &Entry {
        let stale = match &self.built {
            None => true,
            Some(b) => b.entry.is_none() || b.seed != self.seed || b.screen != self.screen || b.params != self.params,
        };
        if stale {
            let (w, h) = self.screen;
            let spread = match self.built.take() {
                Some(b) if b.seed == self.seed && b.screen == self.screen && !spread_differs(&b.params, &self.params) => b.spread,
                _ => Spread::new(self.seed, &self.params, w, h),
            };
            let entry = Entry::from_spread(spread.clone(), &self.params);
            self.built = Some(Built { seed: self.seed, screen: self.screen, params: self.params.clone(), spread, entry: Some(entry) });
            self.generation += 1;
        }
        self.built.as_ref().and_then(|b| b.entry.as_ref()).expect("built above")
    }

    /// The entry for the current settings, given away (to another thread): the spread stays, so that the next one
    /// that only paces it is not solved again.
    pub fn build(&mut self) -> Entry {
        self.entry();
        self.built.as_mut().and_then(|b| b.entry.take()).expect("built above")
    }

    /// True once after each new entry: the window uploads the time map again when it is.
    pub fn entry_changed(&mut self) -> bool {
        self.entry();
        let changed = self.generation != self.seen;
        self.seen = self.generation;
        changed
    }

    /// The line that starts the viewer again on this entry: the preset it started from (so that the panel names it),
    /// the seed and every setting's value. What a person copies to keep a look they tuned.
    pub fn command_line(&self) -> String {
        let args = self.play_args();
        format!("entry-viewer --preset {} {}", ENTRY_VARIANTS[self.preset].name, args[1..].join(" "))
    }

    /// The command line that plays this entry full screen: `--play --seed N` and one `--set` per field of every
    /// setting. `{}` of an `f32` is the shortest text that parses back to the same value.
    pub fn play_args(&self) -> Vec<String> {
        let mut args = vec!["--play".to_string(), "--seed".to_string(), self.seed.to_string()];
        for f in ENTRY_SETTINGS.iter().flat_map(|s| s.fields()) {
            let v = value_of(&self.params, &f).expect("a setting's field is a parameter");
            args.push("--set".into());
            args.push(format!("{f}={v}"));
        }
        // Read here, not stored: the language is the process's, and a copied line must keep it.
        if mere_words::lang() != mere_words::Lang::En {
            args.push("--lang".into());
            args.push(mere_words::lang().code().into());
        }
        args
    }
}

/// What the stage shows of the screen.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ViewKind {
    /// The whole screen, subsampled by the smallest whole stride that fits the stage.
    Whole,
    /// One device pixel per pixel of the entry, around `centre` (a screen pixel).
    Grain { centre: (u32, u32) },
}

/// Where and how the screen is drawn: `target` is the part of the stage used (x, y, w, h, device pixels),
/// `origin` the screen pixel at its top left, `stride` the screen pixels one target pixel stands for.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct View {
    pub target: [u32; 4],
    pub origin: [u32; 2],
    pub stride: u32,
}

/// The view of `screen` in `stage` (x, y, w, h). A whole stride and whole pixels everywhere, so that a pixel
/// shown is a pixel of the entry, never a mean; a view smaller than the stage is centred in it.
pub fn view_geometry(kind: ViewKind, screen: (u32, u32), stage: [u32; 4]) -> View {
    let [sx, sy, sw, sh] = stage;
    let (w, h) = (screen.0.max(1), screen.1.max(1));
    match kind {
        ViewKind::Whole => {
            let mut n = 1;
            while (w.div_ceil(n) > sw || h.div_ceil(n) > sh) && n < w.max(h) {
                n += 1;
            }
            let (tw, th) = (w.div_ceil(n), h.div_ceil(n));
            View { target: [sx + sw.saturating_sub(tw) / 2, sy + sh.saturating_sub(th) / 2, tw, th], origin: [0, 0], stride: n }
        }
        ViewKind::Grain { centre } => {
            let (tw, th) = (sw.min(w), sh.min(h));
            let ox = (centre.0 as i64 - (tw / 2) as i64).clamp(0, (w - tw) as i64) as u32;
            let oy = (centre.1 as i64 - (th / 2) as i64).clamp(0, (h - th) as i64) as u32;
            View { target: [sx + (sw - tw) / 2, sy + (sh - th) / 2, tw, th], origin: [ox, oy], stride: 1 }
        }
    }
}

/// The screen pixel shown at stage device pixel `p`; None outside the target.
pub fn screen_point(view: &View, p: (u32, u32)) -> Option<(u32, u32)> {
    let [tx, ty, tw, th] = view.target;
    if p.0 < tx || p.1 < ty || p.0 >= tx + tw || p.1 >= ty + th {
        return None;
    }
    Some((view.origin[0] + (p.0 - tx) * view.stride, view.origin[1] + (p.1 - ty) * view.stride))
}

/// The RGBA picture of the target's size whose pixel (x, y) is `full`'s pixel at origin + (x, y) x stride: plain
/// subsampling, so that a stand-in desktop under a reduced view holds the very pixels a full-size one does.
pub fn desktop_view(full: &[u8], screen: (u32, u32), view: &View) -> Vec<u8> {
    let [_, _, tw, th] = view.target;
    let mut out = Vec::with_capacity(tw as usize * th as usize * 4);
    for y in 0..th {
        let sy = (view.origin[1] + y * view.stride).min(screen.1 - 1) as usize;
        for x in 0..tw {
            let sx = (view.origin[0] + x * view.stride).min(screen.0 - 1) as usize;
            let i = (sy * screen.0 as usize + sx) * 4;
            out.extend_from_slice(&full[i..i + 4]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_picks_smallest_stride_and_centres() {
        let v = view_geometry(ViewKind::Whole, (1920, 1080), [10, 20, 1000, 700]);
        assert_eq!(v.stride, 2);
        assert_eq!(v.target, [10 + (1000 - 960) / 2, 20 + (700 - 540) / 2, 960, 540]);
        assert_eq!(v.origin, [0, 0]);
        assert_eq!(view_geometry(ViewKind::Whole, (1920, 1080), [0, 0, 1920, 1080]).stride, 1);
        // An odd size rounds the target up: the last source pixel is still shown.
        let v = view_geometry(ViewKind::Whole, (1001, 11), [0, 0, 500, 500]);
        assert_eq!((v.stride, v.target[2], v.target[3]), (3, 334, 4));
    }

    #[test]
    fn whole_screen_smaller_than_stage_is_centred_at_stride_one() {
        let v = view_geometry(ViewKind::Whole, (100, 50), [5, 5, 300, 200]);
        assert_eq!(v, View { target: [105, 80, 100, 50], origin: [0, 0], stride: 1 });
    }

    #[test]
    fn grain_clamps_origin_and_target() {
        let s = (1920, 1080);
        let st = [0, 0, 800, 600];
        let v = view_geometry(ViewKind::Grain { centre: (960, 540) }, s, st);
        assert_eq!((v.target, v.origin, v.stride), ([0, 0, 800, 600], [560, 240], 1));
        let v = view_geometry(ViewKind::Grain { centre: (0, 0) }, s, st);
        assert_eq!(v.origin, [0, 0]);
        let v = view_geometry(ViewKind::Grain { centre: (1919, 1079) }, s, st);
        assert_eq!(v.origin, [1120, 480]);
        // A screen smaller than the stage: the target is the screen, centred, from its first pixel.
        let v = view_geometry(ViewKind::Grain { centre: (50, 20) }, (100, 40), [10, 10, 300, 200]);
        assert_eq!((v.target, v.origin), ([110, 90, 100, 40], [0, 0]));
    }

    #[test]
    fn screen_point_maps_and_rejects() {
        let v = view_geometry(ViewKind::Whole, (1920, 1080), [10, 20, 1000, 700]);
        assert_eq!(screen_point(&v, (v.target[0], v.target[1])), Some((0, 0)));
        assert_eq!(screen_point(&v, (v.target[0] + 3, v.target[1] + 5)), Some((6, 10)));
        assert_eq!(screen_point(&v, (v.target[0] - 1, v.target[1])), None);
        assert_eq!(screen_point(&v, (v.target[0] + v.target[2], v.target[1])), None);
        let g = view_geometry(ViewKind::Grain { centre: (960, 540) }, (1920, 1080), [0, 0, 800, 600]);
        assert_eq!(screen_point(&g, (10, 20)), Some((570, 260)));
        let small = view_geometry(ViewKind::Grain { centre: (0, 0) }, (100, 40), [10, 10, 300, 200]);
        assert_eq!(screen_point(&small, (10, 10)), None);
        assert_eq!(screen_point(&small, (110, 90)), Some((0, 0)));
    }

    #[test]
    fn desktop_view_subsamples() {
        // 5 x 3 picture whose red channel is its own index.
        let (w, h) = (5u32, 3u32);
        let full: Vec<u8> = (0..w * h).flat_map(|i| [i as u8, 0, 0, 255]).collect();
        let v = View { target: [0, 0, 3, 2], origin: [0, 0], stride: 2 };
        let reds: Vec<u8> = desktop_view(&full, (w, h), &v).chunks(4).map(|p| p[0]).collect();
        assert_eq!(reds, vec![0, 2, 4, 10, 12, 14]);
        let g = View { target: [0, 0, 2, 2], origin: [2, 1], stride: 1 };
        let reds: Vec<u8> = desktop_view(&full, (w, h), &g).chunks(4).map(|p| p[0]).collect();
        assert_eq!(reds, vec![7, 8, 12, 13]);
    }
}
