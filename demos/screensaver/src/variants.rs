//! Named looks of the scene: each changes a few parameters of the reference to answer one question.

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
        sets: &[("flow_count", 8.0), ("trail_seconds", 3.2), ("trail_samples", 40.0), ("flow_speed", 0.9), ("wiggle_amp", 1.6)],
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

impl Variant {
    /// The default parameters with this variant's changes; panics on an unknown name, which a test catches.
    pub fn params(&self) -> Params {
        let mut p = Params::default();
        for (name, value) in self.sets {
            p.set(name, *value).unwrap_or_else(|e| panic!("variant {}: {e}", self.name));
        }
        p
    }
}

pub fn variant(name: &str) -> Option<&'static Variant> {
    VARIANTS.iter().find(|v| v.name == name)
}
