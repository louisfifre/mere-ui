
use screensaver::params::ENTRY_SETTINGS;
use screensaver::variants::ENTRY_VARIANTS;
use screensaver::{Entry, Params, Spread};

#[derive(Clone)]
pub struct Model {
    pub seed: u64,
    pub params: Params,
    pub preset: usize,
    pub screen: (u32, u32),
    built: Option<Built>,
    generation: u64,
    seen: u64,
}

struct Built {
    seed: u64,
    screen: (u32, u32),
    params: Params,
    spread: Spread,
    entry: Option<Entry>,
}

impl Clone for Built {
    fn clone(&self) -> Built {
        Built { seed: self.seed, screen: self.screen, params: self.params.clone(), spread: self.spread.clone(), entry: None }
    }
}

const SPREAD_ALWAYS: [&str; 6] = [
    "entry_style", "entry_start_inside", "entry_start_corner", "entry_detail_px", "entry_detail_seconds", "entry_speckle_seconds",
];
const SPREAD_CIRCUIT: [&str; 9] = [
    "entry_starts", "entry_start_gap", "entry_circuit_px", "entry_patch_px", "entry_unevenness", "entry_circuit_run_min",
    "entry_circuit_run_max", "entry_circuit_lanes", "entry_circuit_lane_speed",
];
const SPREAD_PRESSURE: [&str; 5] =
    ["entry_coarse_px", "entry_patch_px", "entry_unevenness", "entry_pressure_sharpness", "entry_pressure_zone_px"];

fn value_of(p: &Params, name: &str) -> Option<f32> {
    p.entries().into_iter().find(|(n, _)| *n == name).map(|(_, v)| v)
}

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

    pub fn choose_preset(&mut self, i: usize) {
        let mut p = Params::default();
        ENTRY_VARIANTS[i].apply(&mut p).unwrap_or_else(|e| panic!("{e}"));
        self.params = p;
        self.preset = i;
    }

    pub fn own_settings(&self) -> bool {
        let reference = ENTRY_VARIANTS[self.preset].params();
        !ENTRY_SETTINGS.iter().flat_map(|s| s.fields()).all(|f| value_of(&self.params, &f) == value_of(&reference, &f))
    }

    pub fn set(&mut self, name: &str, value: f64) -> Result<(), String> {
        self.params.set(name, value as f32)
    }

    pub fn get(&self, name: &str) -> Option<f64> {
        value_of(&self.params, name).map(f64::from)
    }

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

    pub fn build(&mut self) -> Entry {
        self.entry();
        self.built.as_mut().and_then(|b| b.entry.take()).expect("built above")
    }

    pub fn entry_changed(&mut self) -> bool {
        self.entry();
        let changed = self.generation != self.seen;
        self.seen = self.generation;
        changed
    }

    pub fn command_line(&self) -> String {
        let args = self.play_args();
        format!("entry-viewer --preset {} {}", ENTRY_VARIANTS[self.preset].name, args[1..].join(" "))
    }

    pub fn play_args(&self) -> Vec<String> {
        let mut args = vec!["--play".to_string(), "--seed".to_string(), self.seed.to_string()];
        for f in ENTRY_SETTINGS.iter().flat_map(|s| s.fields()) {
            let v = value_of(&self.params, &f).expect("a setting's field is a parameter");
            args.push("--set".into());
            args.push(format!("{f}={v}"));
        }
        if mere_words::lang() != mere_words::Lang::En {
            args.push("--lang".into());
            args.push(mere_words::lang().code().into());
        }
        args
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ViewKind {
    Whole,
    Grain { centre: (u32, u32) },
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct View {
    pub target: [u32; 4],
    pub origin: [u32; 2],
    pub stride: u32,
}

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

pub fn screen_point(view: &View, p: (u32, u32)) -> Option<(u32, u32)> {
    let [tx, ty, tw, th] = view.target;
    if p.0 < tx || p.1 < ty || p.0 >= tx + tw || p.1 >= ty + th {
        return None;
    }
    Some((view.origin[0] + (p.0 - tx) * view.stride, view.origin[1] + (p.1 - ty) * view.stride))
}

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
