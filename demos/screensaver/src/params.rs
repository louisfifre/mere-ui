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
    /// Time from the first black cell to the last.
    entry_seconds: f32 = 6.0;
    /// Length of the starting line, as a share of the side it starts on.
    entry_start_share: f32 = 0.2;
    /// How much the spreading speed varies by place: 0 spreads evenly, higher sends tendrils ahead and leaves pockets behind.
    entry_unevenness: f32 = 1.2;
    /// Side of one grain square of the entry in device pixels; used clamped to 1..=4.
    entry_grain_px: u32 = 2;
    /// Size in device pixels of the regions that spread fast or slow.
    entry_patch_px: f32 = 240.0;
    /// Side in device pixels of the squares the spread is solved on before it is refined per grain: smaller is finer and slower to prepare.
    entry_coarse_px: u32 = 16;
    /// Size in device pixels of the small bumps that make the front crumble.
    entry_detail_px: f32 = 12.0;
    /// How far those bumps delay the front.
    entry_detail_seconds: f32 = 0.35;
    /// Random delay per grain square: loose grains just ahead of and behind the front.
    entry_speckle_seconds: f32 = 0.12;
    /// How long a cell just reached shows a faint mark before it turns black.
    front_seconds: f32 = 0.3;
    /// Grey of those marks.
    front_grey: f32 = 60.0;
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
