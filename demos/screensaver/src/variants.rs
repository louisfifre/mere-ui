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
    ("entry_style", 0.0),
    ("entry_bits", 1.0),
    ("entry_grain_px", 2.0),
    ("entry_seconds", 6.25),
    ("entry_spread_curve_x1", 0.0),
    ("entry_spread_curve_y1", 0.0),
    ("entry_spread_curve_x2", 1.0),
    ("entry_spread_curve_y2", 1.0),
    ("entry_starts", 1.0),
    ("entry_start_gap", 0.3),
    ("entry_wobble", 0.5),
    ("entry_roughness", 1.0),
    ("entry_darken_seconds", 3.0),
    ("entry_darken_curve_x1", 0.5),
    ("entry_darken_curve_y1", 0.85),
    ("entry_darken_curve_x2", 0.85),
    ("entry_darken_curve_y2", 1.0),
    ("entry_passage_grey", 0.0),
    ("entry_pattern", 0.0),
    ("entry_circuit_fill", 0.0),
];
const BLOB: &[(&str, f32)] = &[
    ("entry_style", 0.0),
    ("entry_bits", 1.0),
    ("entry_grain_px", 2.0),
    ("entry_seconds", 4.5),
    ("entry_spread_curve_x1", 0.3),
    ("entry_spread_curve_y1", 0.0),
    ("entry_spread_curve_x2", 0.7),
    ("entry_spread_curve_y2", 0.7),
    ("entry_starts", 1.0),
    ("entry_start_gap", 0.3),
    ("entry_wobble", 0.8),
    ("entry_roughness", 0.1),
    ("entry_darken_seconds", 0.15),
    ("entry_darken_curve_x1", 0.55),
    ("entry_darken_curve_y1", 0.05),
    ("entry_darken_curve_x2", 0.9),
    ("entry_darken_curve_y2", 0.55),
    ("entry_passage_grey", 0.0),
    ("entry_pattern", 0.0),
    ("entry_circuit_fill", 0.0),
];
const CIRCUIT: &[(&str, f32)] = &[
    ("entry_style", 1.0),
    ("entry_bits", 1.0),
    ("entry_grain_px", 2.0),
    ("entry_seconds", 4.25),
    ("entry_spread_curve_x1", 0.25),
    ("entry_spread_curve_y1", 0.05),
    ("entry_spread_curve_x2", 0.65),
    ("entry_spread_curve_y2", 0.5),
    ("entry_starts", 1.0),
    ("entry_start_gap", 0.3),
    ("entry_wobble", 0.5),
    ("entry_roughness", 0.2),
    ("entry_darken_seconds", 0.125),
    ("entry_darken_curve_x1", 0.5),
    ("entry_darken_curve_y1", 0.85),
    ("entry_darken_curve_x2", 0.85),
    ("entry_darken_curve_y2", 1.0),
    ("entry_passage_grey", 0.0),
    ("entry_pattern", 0.0),
    ("entry_circuit_fill", 0.0),
    ("entry_unevenness", 0.35),
    ("entry_circuit_px", 8.0),
    ("entry_circuit_run_min", 8.0),
    ("entry_circuit_run_max", 48.0),
    ("entry_circuit_lanes", 0.15),
    ("entry_circuit_lane_speed", 12.0),
    ("entry_patch_px", 280.0),
];

const CIRCUIT_SOLID: &[(&str, f32)] = &[
    ("entry_style", 1.0),
    ("entry_bits", 1.0),
    ("entry_grain_px", 2.0),
    ("entry_seconds", 4.25),
    ("entry_spread_curve_x1", 0.25),
    ("entry_spread_curve_y1", 0.05),
    ("entry_spread_curve_x2", 0.65),
    ("entry_spread_curve_y2", 0.5),
    ("entry_starts", 1.0),
    ("entry_start_gap", 0.3),
    ("entry_wobble", 0.5),
    ("entry_roughness", 0.2),
    ("entry_darken_seconds", 0.125),
    ("entry_darken_curve_x1", 0.5),
    ("entry_darken_curve_y1", 0.85),
    ("entry_darken_curve_x2", 0.85),
    ("entry_darken_curve_y2", 1.0),
    ("entry_passage_grey", 0.0),
    ("entry_pattern", 0.0),
    ("entry_circuit_fill", 4.0),
    ("entry_unevenness", 0.35),
    ("entry_circuit_px", 8.0),
    ("entry_circuit_run_min", 8.0),
    ("entry_circuit_run_max", 48.0),
    ("entry_circuit_lanes", 0.15),
    ("entry_circuit_lane_speed", 12.0),
    ("entry_patch_px", 280.0),
];
const PRESSURE: &[(&str, f32)] = &[
    ("entry_style", 2.0),
    ("entry_bits", 1.0),
    ("entry_grain_px", 2.0),
    ("entry_seconds", 5.0),
    ("entry_spread_curve_x1", 0.0),
    ("entry_spread_curve_y1", 0.0),
    ("entry_spread_curve_x2", 1.0),
    ("entry_spread_curve_y2", 1.0),
    ("entry_starts", 1.0),
    ("entry_start_gap", 0.3),
    ("entry_wobble", 0.5),
    ("entry_roughness", 0.0),
    ("entry_darken_seconds", 0.05),
    ("entry_darken_curve_x1", 0.0),
    ("entry_darken_curve_y1", 0.0),
    ("entry_darken_curve_x2", 1.0),
    ("entry_darken_curve_y2", 1.0),
    ("entry_passage_grey", 0.0),
    ("entry_pattern", 1.0),
    ("entry_circuit_fill", 0.0),
    ("entry_unevenness", 0.6),
    ("entry_patch_px", 500.0),
    ("entry_pressure_zone_px", 96.0),
    ("entry_pressure_sharpness", 2.0),
    ("entry_coarse_px", 16.0),
];

// The maintainer's own look, tuned in the entry viewer on 2026-12-01 and kept ("my preset was good, we keep that
// one"): one-bit with a short spread that leaves slowly and a short darkening that holds the grain light, then ends
// it at once. The numbers were read from the maintainer's screenshot of the viewer; both curves were measured on
// that picture from the places of their handles, to about 0.02.
const ONE_BIT_TIGHT: &[(&str, f32)] = &[
    ("entry_style", 0.0),
    ("entry_bits", 1.0),
    ("entry_grain_px", 2.0),
    ("entry_seconds", 1.25),
    ("entry_spread_curve_x1", 0.63),
    ("entry_spread_curve_y1", 0.0),
    ("entry_spread_curve_x2", 0.39),
    ("entry_spread_curve_y2", 0.39),
    ("entry_starts", 1.0),
    ("entry_start_gap", 0.0),
    ("entry_wobble", 0.75),
    ("entry_roughness", 0.25),
    ("entry_darken_seconds", 1.05),
    ("entry_darken_curve_x1", 0.59),
    ("entry_darken_curve_y1", 0.0),
    ("entry_darken_curve_x2", 0.0),
    ("entry_darken_curve_y2", 0.0),
    ("entry_passage_grey", 0.0),
    ("entry_pattern", 0.0),
    ("entry_circuit_fill", 0.0),
];

/// The entry's variants, each a starting point a person can then move: every setting of `ENTRY_SETTINGS` and
/// the style are set, so that the look does not depend on the defaults.
pub const ENTRY_VARIANTS: [Variant; 6] = [
    Variant {
        name: "one-bit",
        question: "The second round's one-bit, as the maintainer approved it, now from one place: each grain is the desktop or black, the black grows as one wobbling shape with a crumbling edge, and each grain goes to black over 3 s, fast at first, then slower.",
        sets: ONE_BIT,
    },
    Variant {
        name: "blob",
        question: "One blob from one place, black is black: a thin band of grain at the edge, a sharp line behind it, and solid black that only grows; slow to leave its place, then faster across the screen.",
        sets: BLOB,
    },
    Variant {
        name: "circuit",
        question: "The circuit spread from one place, in one bit: the black eats the screen in squares of 8 px along horizontal and vertical runs, shoots along a few fast lanes that branch and join, and draws its diagonals as staircases; each grain turns black at once.",
        sets: CIRCUIT,
    },
    Variant {
        name: "pressure",
        question: "The black spreads by proximity from one place: each grain turns black when there is enough black around it, so dots appear alone ahead of the edge, crowd closer near it, and behind the edge everything is black.",
        sets: PRESSURE,
    },
    Variant {
        name: "circuit-solid",
        question: "The circuit with its lanes, crosses and staircases, but the black as one plane: a patch of desktop it closes in is eaten from its rim at once, four times faster than the edge.",
        sets: CIRCUIT_SOLID,
    },
    Variant {
        name: "one-bit-tight",
        question: "The maintainer's own one-bit: the black leaves its one place slowly, then rushes across the screen in little more than a second; the grain covers most of the screen as it passes, a little ragged at its edge, and the solid black follows from the start.",
        sets: ONE_BIT_TIGHT,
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
