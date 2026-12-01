//! The one place for parameters. Every value that changes what is seen is here, none hidden in the code.

/// What a field of `Params` can hold: the two counts are stored as `u32` but set from a number.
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
    // At least 1: a slot count or a sample count of 0 would divide by zero.
    fn from_f32(v: f32) -> u32 {
        (v.round() as u32).max(1)
    }
    fn to_f32(self) -> f32 {
        self as f32
    }
}

// One list gives the struct, its defaults, `set` and `entries`, so a field cannot be in one and missing from another.
macro_rules! params {
    ($($(#[$doc:meta])* $name:ident: $ty:ty = $def:expr;)*) => {
        #[derive(Clone, Debug, PartialEq)]
        pub struct Params { $($(#[$doc])* pub $name: $ty,)* }

        impl Default for Params {
            fn default() -> Params { Params { $($name: $def,)* } }
        }

        impl Params {
            /// Sets the field of that exact name; an unknown name is an error naming it.
            pub fn set(&mut self, name: &str, value: f32) -> Result<(), String> {
                match name {
                    $(stringify!($name) => { self.$name = <$ty as Field>::from_f32(value); Ok(()) })*
                    _ => Err(format!("unknown parameter `{name}`")),
                }
            }
            /// Every field's name and value, in declaration order, for a preview to show.
            pub fn entries(&self) -> Vec<(&'static str, f32)> {
                vec![$((stringify!($name), <$ty as Field>::to_f32(self.$name)),)*]
            }
        }
    };
}

params! {
    /// Side of one square cell in display pixels; the grid of a display is width/cell_px by height/cell_px.
    cell_px: f32 = 24.0;
    /// Size of the IBM Plex Mono glyph drawn in a cell, for whoever draws the frame (not used by the core's math).
    glyph_px: f32 = 13.0;
    /// Grey (0..255) of the brightest mark: a flow's head, near, fully faded in.
    grey_max: f32 = 90.0;
    /// A mark whose grey would fall under this is not drawn: where a fading flow disappears.
    grey_min: f32 = 26.0;
    /// A mark under this share of full intensity is drawn `.`, the faint end of a trail.
    faint_share: f32 = 0.25;
    // The entry. Each value here is one value: no pair from which a seed draws, since the seed already changes
    // where the black starts and the shape of its outline. What is animated, and what is not:
    // - animated, each by a duration and a curve: the advance of the black's edge across the screen
    //   (`entry_seconds`, `entry_spread_curve_*`) and the darkening of one grain once the edge reaches it
    //   (`entry_darken_seconds`, `entry_darken_curve_*`);
    // - fixed for the whole entry: the bits, the grain size, the starting places and their count, the outline
    //   (wobble, lumps), the roughness, the passage grey and the style.
    // A curve is a cubic Bezier from (0, 0) to (1, 1) through (x1, y1) and (x2, y2), as CSS's `cubic-bezier`,
    // each number used clamped to 0..=1 so that it never runs back; (0, 0, 1, 1) is linear.
    /// Seconds the black's edge takes to cross the screen, from its first starting place to the last grain.
    entry_seconds: f32 = 6.25;
    /// The spread's curve: the share of the way the edge has gone (y) at each share of `entry_seconds` (x).
    entry_spread_curve_x1: f32 = 0.0;
    entry_spread_curve_y1: f32 = 0.0;
    entry_spread_curve_x2: f32 = 1.0;
    entry_spread_curve_y2: f32 = 1.0;
    /// How many places the black starts from; the first opens at once, each other one `entry_start_gap` later.
    entry_starts: u32 = 1;
    /// How long each further starting place waits after the one before, as a share of the time the first alone
    /// takes to cover the screen.
    entry_start_gap: f32 = 0.3;
    /// Share of starting places the seed puts inside the screen (a point, the centre included), from 0 to 1.
    entry_start_inside: f32 = 0.35;
    /// Share of starting places the seed puts at a corner; the rest are points on a side.
    entry_start_corner: f32 = 0.2;
    /// Organic: how far the outline departs from a circle, 0..=1: its speed varies with the direction by up to
    /// 40 % of this, in a few broad lobes, and broad lumps push it by up to a quarter of `entry_lump_px` times this.
    entry_wobble: f32 = 0.5;
    /// Organic: size in device pixels of the broad lumps of the outline.
    entry_lump_px: f32 = 500.0;
    /// Side of one grain square of the entry in device pixels; used clamped to 1..=4.
    entry_grain_px: u32 = 2;
    /// Side in device pixels of the squares the spread is solved on before it is refined per grain: smaller is finer and slower to prepare.
    entry_coarse_px: u32 = 16;
    /// How the front moves: 0 organic, one connected shape growing from its starting place with a wobbling
    /// outline; 1 circuit, along horizontal and vertical runs only, square by square, with fast lanes that branch
    /// and join and staircases for diagonals; 2 pressure, by proximity: a grain turns black when there is enough
    /// black around it.
    entry_style: f32 = 0.0;
    /// Circuit and pressure: variation of the spreading speed by place: 0 spreads evenly, higher makes some regions
    /// spread slower and others faster.
    entry_unevenness: f32 = 0.35;
    /// Circuit and pressure: size in device pixels of the regions that spread fast or slow.
    entry_patch_px: f32 = 280.0;
    /// Circuit: side in device pixels of the squares the front eats one by one.
    entry_circuit_px: u32 = 8;
    /// Circuit: share of the runs of each row and column that are fast lanes.
    entry_circuit_lanes: f32 = 0.25;
    /// Circuit: shortest run, in squares.
    entry_circuit_run_min: u32 = 4;
    /// Circuit: longest run.
    entry_circuit_run_max: u32 = 24;
    /// Circuit: how many times faster the front runs along a lane.
    entry_circuit_lane_speed: f32 = 6.0;
    /// Circuit: how many times faster than the front's own pace of one square a pocket (a part of the desktop the
    /// black has closed in) is eaten from its rim; 0 leaves it until the front gets there.
    entry_circuit_fill: f32 = 0.0;
    /// Pressure: width in device pixels of the zone whose black pushes a grain: wider gives a wider band of grain.
    entry_pressure_zone_px: f32 = 96.0;
    /// Pressure: how much more a grain is pushed near the black than far from it: higher gives a sharper edge.
    entry_pressure_sharpness: f32 = 2.0;
    /// Size in device pixels of the small bumps that make the front crumble.
    entry_detail_px: f32 = 12.0;
    /// How far those bumps delay the front, at a roughness of 1.
    entry_detail_seconds: f32 = 0.35;
    /// Random delay per grain square, at a roughness of 1: loose grains just ahead of and behind the front.
    entry_speckle_seconds: f32 = 0.12;
    /// How rough the spreading front is: a factor on the two delays above, 0 a smooth front, 1 the first
    /// rounds' crumbling one, 2 twice as rough. Used clamped to 0..=2.
    entry_roughness: f32 = 1.0;
    // The entry's look. The defaults are the one-bit variant, the second round's, which the maintainer approved.
    /// Bits of opacity a grain can show, 1..=8: 1 is the desktop or black, only the density of black grains
    /// growing; each bit more doubles the levels; 8 is every opacity a byte holds, smooth.
    entry_bits: u32 = 1;
    /// Seconds one grain takes from the desktop to black once the front reaches it.
    entry_darken_seconds: f32 = 3.0;
    /// The darkening's curve: the grain's opacity (y) at each share of `entry_darken_seconds` (x). The default is
    /// the second round's `1 - (1 - x)^1.7` within 0.003.
    entry_darken_curve_x1: f32 = 0.5;
    entry_darken_curve_y1: f32 = 0.85;
    entry_darken_curve_x2: f32 = 0.85;
    entry_darken_curve_y2: f32 = 1.0;
    /// The grey (0..255) a grain passes through at half opacity, 0 at both ends; 0 is black only. Above 0 it can
    /// lighten a desktop darker than it, which the window cannot see.
    entry_passage_grey: f32 = 0.0;
    /// How the black grains are placed in the band at the edge: 0 in the 4 x 4 ordered dither's regular grid, 1
    /// as spaced points from a blue-noise table (read as spaced from 0.5). Spaced, each grain turns black at once
    /// at its own moment, so the bits and the passage grey change nothing (the darkening time and curve still set the band's width and how the density of dots rises across it).
    entry_pattern: f32 = 0.0;
    /// Fade-in time of the scene once everything is black.
    handover_seconds: f32 = 4.0;
    /// Vertical field of view of the fixed camera; wider marks depth more.
    fov_degrees: f32 = 50.0;
    /// Nearest distance at which flows live, in world units in front of the camera.
    depth_near: f32 = 8.0;
    /// Farthest such distance.
    depth_far: f32 = 40.0;
    /// How much darker a flow is at depth_far than at depth_near (0 same, 1 black).
    depth_dim: f32 = 0.55;
    /// The most flows seen at once: each of these slots holds one flow at a time, then a pause.
    flow_count: u32 = 18;
    /// Shortest cycle of a slot (one flow then a pause), seconds.
    flow_period_min: f32 = 7.0;
    /// Longest cycle.
    flow_period_max: f32 = 12.0;
    /// Shortest share of the cycle a flow is seen; the rest is the pause.
    flow_life_share_min: f32 = 0.6;
    /// Longest such share.
    flow_life_share_max: f32 = 0.85;
    /// A flow fades in over this at its start and out over this at its end.
    flow_fade_seconds: f32 = 1.5;
    /// World units per second along a flow's way: at depth 20 about six cells a second on a 90-row grid.
    flow_speed: f32 = 1.2;
    /// x of the common direction all flows pass along, like a current (normalised with y and z).
    drift_x: f32 = 1.0;
    /// Its y (up).
    drift_y: f32 = 0.25;
    /// Its z (towards the camera is +z).
    drift_z: f32 = -0.15;
    /// How far each flow's own way departs from the common direction.
    drift_spread: f32 = 0.35;
    /// World units of the slow waves around a flow's straight way.
    wiggle_amp: f32 = 0.9;
    /// Radians per second of the slowest wave; two more at 2x and 3x, of amplitude /2 and /3.
    wiggle_freq: f32 = 0.7;
    /// How far back in time a flow's trail reaches: longer gives longer lines.
    trail_seconds: f32 = 1.6;
    /// Points along the trail, joined by straight segments.
    trail_samples: u32 = 24;
    /// A segment shorter than this on screen (the flow moving along the line of sight) is drawn `·`.
    depth_glyph_cells: f32 = 0.25;
    /// Flows that travel together as one shoal; 1 = each flow alone.
    flow_group_size: u32 = 1;
    /// World units by which a shoal's members stand apart.
    group_spread: f32 = 1.2;
    /// Longest delay of a member behind its shoal's leader.
    group_lag_seconds: f32 = 0.5;
    /// Share of a trail, from its head, written as characters of code instead of direction marks.
    code_share: f32 = 0.0;
}


/// What a setting holds: one number on a slider, or one curve.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Kind {
    /// A number moved over `min..=max` by `step`.
    Number { min: f32, max: f32, step: f32 },
    /// A cubic Bezier from (0, 0) to (1, 1), held in the four `Params` fields `<name>_x1`, `_y1`, `_x2`, `_y2`,
    /// each 0..=1, as CSS's `cubic-bezier(x1, y1, x2, y2)`; (0, 0, 1, 1) is linear.
    Curve,
}

/// A setting of the entry a person moves by hand: one value and one plain sentence that says what it changes on
/// screen, so that every viewer, the page and a native window alike, shows the same words beside the control.
/// The tests hold the entry's guarantees at both ends of every number.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Setting {
    /// The `Params` field it moves, or the prefix of a curve's four fields.
    pub name: &'static str,
    /// A short label for the control.
    pub label: &'static str,
    pub kind: Kind,
    /// What it changes on screen, in one sentence.
    pub sentence: &'static str,
}

impl Setting {
    /// The `Params` fields this setting moves: its name, or a curve's four fields in the order x1, y1, x2, y2.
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

/// Everything a viewer can move without solving the spread again, the two main settings first (levels, then
/// grain), then the spread, then the darkening of a grain. The style, the starting places' count and the outline
/// change the spread itself: a viewer solves it again for them.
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
