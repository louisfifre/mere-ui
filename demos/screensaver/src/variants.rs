//! Named looks of the scene and of the entry: each changes a few parameters of the reference to answer one question.
//! A scene variant changes no parameter of the entry. An entry variant sets every setting of the entry a person
//! can move, so that it looks right without touching a slider, plus the spread's style; it never changes where
//! the seed places the starts.

use crate::params::Params;

pub struct Variant {
    /// Kebab-case and stable: a program or a test names a variant by it.
    pub name: &'static str,
    /// The one question this variant answers.
    pub question: &'static str,
    /// Parameters changed from the defaults, by name.
    pub sets: &'static [(&'static str, f32)],
}

pub const VARIANTS: [Variant; 6] = [
    Variant { name: "reference", question: "The first scene, kept unchanged to compare the others against.", sets: &[] },
    Variant {
        name: "brighter",
        question: "Brighter greys, from 40 to 170 out of 255: do the flows read without drawing the eye?",
        sets: &[("grey_min", 40.0), ("grey_max", 170.0)],
    },
    Variant {
        name: "fine-cells",
        question: "Smaller cells, 16 px with 10 px glyphs: finer lines, or a dust of marks?",
        sets: &[("cell_px", 16.0), ("glyph_px", 10.0)],
    },
    Variant {
        name: "few-long",
        question: "Eight long, slow, curving trails instead of eighteen short ones: calmer, or more present?",
        sets: &[("flow_count", 8.0), ("trail_seconds", 3.0), ("trail_samples", 40.0), ("flow_speed", 0.9), ("wiggle_amp", 1.6)],
    },
    Variant {
        name: "shoals",
        question: "Flows travelling in shoals of six rather than alone: does a group read better than scattered lines?",
        sets: &[("flow_count", 24.0), ("flow_group_size", 6.0)],
    },
    Variant {
        name: "code",
        question: "Characters of code instead of direction strokes: closer to \"pixel, character, code\", or too busy?",
        sets: &[("code_share", 1.0)],
    },
];

// Each entry variant sets every setting a person can move (`ENTRY_SETTINGS`) and the spread's style, in that
// order, then what its own spread needs.
const ONE_BIT: &[(&str, f32)] = &[
    ("entry_bits", 1.0),
    ("entry_grain_px", 2.0),
    ("entry_seconds_min", 5.0),
    ("entry_seconds_max", 7.5),
    ("entry_spread_power", 1.0),
    ("entry_reach_seconds", 0.0),
    ("entry_veil", 0.0),
    ("entry_ramp_seconds_min", 2.5),
    ("entry_ramp_seconds_max", 3.5),
    ("entry_bend_min", 1.4),
    ("entry_bend_max", 2.0),
    ("entry_passage_grey", 0.0),
    ("entry_roughness", 1.0),
    ("entry_style", 0.0),
];
const WAVE: &[(&str, f32)] = &[
    ("entry_bits", 1.0),
    ("entry_grain_px", 2.0),
    ("entry_seconds_min", 3.5),
    ("entry_seconds_max", 5.0),
    ("entry_spread_power", 0.7),
    ("entry_reach_seconds", 1.2),
    ("entry_veil", 0.12),
    ("entry_ramp_seconds_min", 0.5),
    ("entry_ramp_seconds_max", 0.7),
    ("entry_bend_min", 1.4),
    ("entry_bend_max", 1.8),
    ("entry_passage_grey", 0.0),
    ("entry_roughness", 1.0),
    ("entry_style", 0.0),
];
const CIRCUIT: &[(&str, f32)] = &[
    ("entry_bits", 1.0),
    ("entry_grain_px", 2.0),
    ("entry_seconds_min", 3.5),
    ("entry_seconds_max", 5.0),
    ("entry_spread_power", 0.7),
    ("entry_reach_seconds", 0.0),
    ("entry_veil", 0.0),
    ("entry_ramp_seconds_min", 0.1),
    ("entry_ramp_seconds_max", 0.15),
    ("entry_bend_min", 1.4),
    ("entry_bend_max", 1.8),
    ("entry_passage_grey", 0.0),
    ("entry_roughness", 0.2),
    ("entry_style", 1.0),
    ("entry_unevenness_min", 0.2),
    ("entry_unevenness_max", 0.5),
    ("entry_circuit_px", 8.0),
    ("entry_circuit_run_min", 8.0),
    ("entry_circuit_run_max", 48.0),
    ("entry_circuit_lanes", 0.15),
    ("entry_circuit_lane_speed", 12.0),
];

/// The entry's starting points, on number keys in the preview. Each sets every setting a person can move, so it
/// looks right as it is; the sliders then move from there.
pub const ENTRY_VARIANTS: [Variant; 3] = [
    Variant {
        name: "one-bit",
        question: "The second round's one-bit, as the maintainer approved it: each grain is the desktop or black, the front comes in a crumbling wave and each grain goes to black over 2.5 to 3.5 s, fast at first, then slower.",
        sets: ONE_BIT,
    },
    Variant {
        name: "wave",
        question: "One piece per grain, in one bit: a thin density of black grains reaches 1.2 s ahead of the front and grows without slowing, then at the front it speeds up at once and is black about half a second later; the front is slow near its start and faster across the screen.",
        sets: WAVE,
    },
    Variant {
        name: "circuit",
        question: "The circuit spread, in one bit: the black eats the screen in squares of 8 px along horizontal and vertical runs, shoots along a few fast lanes that branch and join, and draws its diagonals as staircases; each grain turns black at once.",
        sets: CIRCUIT,
    },
];

impl Variant {
    /// The default parameters with this variant's changes; panics on an unknown name, which a test catches.
    pub fn params(&self) -> Params {
        let mut p = Params::default();
        self.apply(&mut p).unwrap_or_else(|e| panic!("{e}"));
        p
    }

    /// This variant's changes over `p`: how a scene variant and an entry variant are put together.
    pub fn apply(&self, p: &mut Params) -> Result<(), String> {
        for (name, value) in self.sets {
            p.set(name, *value).map_err(|e| format!("variant {}: {e}", self.name))?;
        }
        Ok(())
    }
}

pub fn variant(name: &str) -> Option<&'static Variant> {
    VARIANTS.iter().find(|v| v.name == name)
}

pub fn entry_variant(name: &str) -> Option<&'static Variant> {
    ENTRY_VARIANTS.iter().find(|v| v.name == name)
}
