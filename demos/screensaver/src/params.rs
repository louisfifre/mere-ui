
trait Field: Copy {
    fn from_f32(v: f32) -> Self;
    fn to_f32(self) -> f32;
}
impl Field for f32 {
    fn from_f32(v: f32) -> f32 {
        v
    }
    fn to_f32(self) -> f32 {
        self
    }
}
impl Field for u32 {
    fn from_f32(v: f32) -> u32 {
        (v.round() as u32).max(1)
    }
    fn to_f32(self) -> f32 {
        self as f32
    }
}

macro_rules! params {
    ($($(#[$doc:meta])* $name:ident: $ty:ty = $def:expr;)*) => {
        #[derive(Clone, Debug, PartialEq)]
        pub struct Params { $($(#[$doc])* pub $name: $ty,)* }

        impl Default for Params {
            fn default() -> Params { Params { $($name: $def,)* } }
        }

        impl Params {
            pub fn set(&mut self, name: &str, value: f32) -> Result<(), String> {
                match name {
                    $(stringify!($name) => { self.$name = <$ty as Field>::from_f32(value); Ok(()) })*
                    _ => Err(format!("unknown parameter `{name}`")),
                }
            }
            pub fn entries(&self) -> Vec<(&'static str, f32)> {
                vec![$((stringify!($name), <$ty as Field>::to_f32(self.$name)),)*]
            }
        }
    };
}

params! {
    cell_px: f32 = 24.0;
    glyph_px: f32 = 13.0;
    grey_max: f32 = 90.0;
    grey_min: f32 = 26.0;
    faint_share: f32 = 0.25;
    entry_seconds: f32 = 6.25;
    entry_spread_curve_x1: f32 = 0.0;
    entry_spread_curve_y1: f32 = 0.0;
    entry_spread_curve_x2: f32 = 1.0;
    entry_spread_curve_y2: f32 = 1.0;
    entry_starts: u32 = 1;
    entry_start_gap: f32 = 0.3;
    entry_start_inside: f32 = 0.35;
    entry_start_corner: f32 = 0.2;
    entry_wobble: f32 = 0.5;
    entry_lump_px: f32 = 500.0;
    entry_grain_px: u32 = 2;
    entry_coarse_px: u32 = 16;
    entry_style: f32 = 0.0;
    entry_unevenness: f32 = 0.35;
    entry_patch_px: f32 = 280.0;
    entry_circuit_px: u32 = 8;
    entry_circuit_lanes: f32 = 0.25;
    entry_circuit_run_min: u32 = 4;
    entry_circuit_run_max: u32 = 24;
    entry_circuit_lane_speed: f32 = 6.0;
    entry_circuit_fill: f32 = 0.0;
    entry_pressure_zone_px: f32 = 96.0;
    entry_pressure_sharpness: f32 = 2.0;
    entry_detail_px: f32 = 12.0;
    entry_detail_seconds: f32 = 0.35;
    entry_speckle_seconds: f32 = 0.12;
    entry_roughness: f32 = 1.0;
    entry_bits: u32 = 1;
    entry_darken_seconds: f32 = 3.0;
    entry_darken_curve_x1: f32 = 0.5;
    entry_darken_curve_y1: f32 = 0.85;
    entry_darken_curve_x2: f32 = 0.85;
    entry_darken_curve_y2: f32 = 1.0;
    entry_passage_grey: f32 = 0.0;
    entry_pattern: f32 = 0.0;
    handover_seconds: f32 = 4.0;
    fov_degrees: f32 = 50.0;
    depth_near: f32 = 8.0;
    depth_far: f32 = 40.0;
    depth_dim: f32 = 0.55;
    flow_count: u32 = 18;
    flow_period_min: f32 = 7.0;
    flow_period_max: f32 = 12.0;
    flow_life_share_min: f32 = 0.6;
    flow_life_share_max: f32 = 0.85;
    flow_fade_seconds: f32 = 1.5;
    flow_speed: f32 = 1.2;
    drift_x: f32 = 1.0;
    drift_y: f32 = 0.25;
    drift_z: f32 = -0.15;
    drift_spread: f32 = 0.35;
    wiggle_amp: f32 = 0.9;
    wiggle_freq: f32 = 0.7;
    trail_seconds: f32 = 1.6;
    trail_samples: u32 = 24;
    depth_glyph_cells: f32 = 0.25;
    flow_group_size: u32 = 1;
    group_spread: f32 = 1.2;
    group_lag_seconds: f32 = 0.5;
    code_share: f32 = 0.0;
}


#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Kind {
    Number { min: f32, max: f32, step: f32 },
    Curve,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Setting {
    pub name: &'static str,
    pub label: &'static str,
    pub kind: Kind,
    pub sentence: &'static str,
}

impl Setting {
    pub fn fields(&self) -> Vec<String> {
        match self.kind {
            Kind::Number { .. } => vec![self.name.to_string()],
            Kind::Curve => ["x1", "y1", "x2", "y2"].iter().map(|k| format!("{}_{k}", self.name)).collect(),
        }
    }
}

const fn number(name: &'static str, label: &'static str, min: f32, max: f32, step: f32, sentence: &'static str) -> Setting {
    Setting { name, label, kind: Kind::Number { min, max, step }, sentence }
}

const fn curve(name: &'static str, label: &'static str, sentence: &'static str) -> Setting {
    Setting { name, label, kind: Kind::Curve, sentence }
}

pub const ENTRY_SETTINGS: [Setting; 14] = [
    number("entry_bits", "Bits", 1.0, 8.0, 1.0,
        "How many shades a grain can show between the desktop and black: 1 is the desktop or black and nothing between, each bit more doubles the shades."),
    number("entry_grain_px", "Grain", 1.0, 4.0, 1.0,
        "The side of one grain in screen pixels: 1 is the screen's own pixel, 2 a square of four pixels."),
    number("entry_seconds", "Spread time", 1.0, 12.0, 0.25,
        "How many seconds the edge of the black takes to cross the whole screen from where it starts."),
    curve("entry_spread_curve", "Spread curve",
        "How the edge's speed changes on its way: linear keeps one speed, a curve that starts flat leaves slowly and then rushes across the screen."),
    number("entry_starts", "Starting places", 1.0, 4.0, 1.0,
        "How many places the black starts from: one grows as a single shape, more grow as shapes that meet."),
    number("entry_start_gap", "Start gap", 0.0, 1.0, 0.05,
        "How long each further starting place waits after the one before, as a share of the spread time; it changes nothing with one place."),
    number("entry_wobble", "Wobble", 0.0, 1.0, 0.05,
        "How far the outline of the black departs from a circle: 0 is round, 1 has broad lobes and bulges (the organic style only)."),
    number("entry_roughness", "Roughness", 0.0, 2.0, 0.05,
        "How ragged the edge is up close: 0 is a clean line, 1 a crumbling edge with loose grains, 2 twice as ragged."),
    number("entry_darken_seconds", "Darken time", 0.05, 5.0, 0.05,
        "How many seconds one grain takes from the desktop to black once the edge reaches it: short gives a thin band of grain at the edge, long a wide one."),
    curve("entry_darken_curve", "Darken curve",
        "How that darkening is spread over its time: linear darkens evenly, a curve that starts flat keeps the band light and ends it in a sharp line of solid black."),
    number("entry_passage_grey", "Passage grey", 0.0, 64.0, 1.0,
        "A grey the grains pass through on their way to black, 0 for black only: it shows on a light desktop and can lighten a dark one."),
    number("entry_style", "Style", 0.0, 2.0, 1.0,
        "How the black moves: 0 grows as one organic shape, 1 eats the screen square by square along rows and columns like a circuit, 2 spreads by proximity: grains turn black where there is already black around them."),
    number("entry_pattern", "Grain pattern", 0.0, 1.0, 1.0,
        "How the black grains are placed in the band at the edge: 0 in a regular grid of dots, 1 as dots spaced apart like seeds sown by hand, few and far apart away from the black and closer near it; with 1 each grain turns black at once, so Bits and Passage grey change nothing."),
    number("entry_circuit_fill", "Hole filling", 0.0, 8.0, 0.5,
        "Circuit only: how fast a patch of desktop the black has closed in is eaten from its rim, as a multiple of the edge's own speed; 0 leaves it until the edge gets there, so the black keeps small holes for a while."),
];
