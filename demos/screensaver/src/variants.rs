//! Named looks of the scene and of the entry: each changes a few parameters of the reference to answer one question.
//! A scene variant changes no parameter of the entry, and an entry variant changes only the entry's look, never
//! when a grain is reached: the same seed gives the same arrival map under every variant.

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

/// The entry's starting points for a person's own settings, on number keys in the preview: each sets the levels
/// and the passage grey, and only them, so that the curve, the grain and the roughness stay the person's.
pub const ENTRY_VARIANTS: [Variant; 4] = [
    Variant {
        name: "one-bit",
        question: "Each grain is the desktop or black, and only the density of black grains grows along the one curve: the base that works on any display.",
        sets: &[("entry_bits", 1.0), ("entry_passage_grey", 0.0)],
    },
    Variant {
        name: "few-bits",
        question: "Three bits, seven steps of black between the desktop and black, spread by the dither: a finer texture that still reads as grains.",
        sets: &[("entry_bits", 3.0), ("entry_passage_grey", 0.0)],
    },
    Variant {
        name: "smooth",
        question: "Eight bits, every opacity a byte holds: the same curve with no texture left.",
        sets: &[("entry_bits", 8.0), ("entry_passage_grey", 0.0)],
    },
    Variant {
        name: "smooth-grey",
        question: "Smooth, passing through a grey of 48 at half opacity: matter on a light desktop, a little light on a dark one.",
        sets: &[("entry_bits", 8.0), ("entry_passage_grey", 48.0)],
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
