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

pub const ENTRY_VARIANTS: [Variant; 6] = [
    Variant {
        name: "dithered",
        question: "The descent in four greys spread by an ordered dither: does a fine texture of grains read better than a smooth grey?",
        sets: &[
            ("entry_peak_grey", 110.0),
            ("entry_ramp_seconds_min", 2.0),
            ("entry_ramp_seconds_max", 3.0),
            ("entry_bend_min", 1.4),
            ("entry_bend_max", 2.0),
            ("entry_dither_steps", 4.0),
        ],
    },
    Variant {
        name: "veil-ahead",
        question: "A veil of black runs 1.5 s ahead of the front, up to half dark: does the desktop seem to dim before it goes?",
        sets: &[
            ("entry_peak_grey", 90.0),
            ("entry_ramp_seconds_min", 1.5),
            ("entry_ramp_seconds_max", 2.5),
            ("entry_bend_min", 1.4),
            ("entry_bend_max", 2.0),
            ("entry_veil_seconds", 1.5),
            ("entry_veil_alpha", 0.5),
        ],
    },
    Variant {
        name: "black-fade",
        question: "The dither of dithered, but in black at a rising opacity from the desktop itself, in four levels, fast then slow over 2 to 3 s: is it the same style without the jump to grey at the front?",
        sets: &[
            ("entry_black", 1.0),
            ("entry_ramp_seconds_min", 2.0),
            ("entry_ramp_seconds_max", 3.0),
            ("entry_bend_min", 1.4),
            ("entry_bend_max", 2.2),
            ("entry_dither_steps", 4.0),
        ],
    },
    Variant {
        name: "one-bit",
        question: "Each grain is either the desktop or black, and only the share of black grains grows, over 2.5 to 3.5 s: does the pixel look carry the style?",
        sets: &[
            ("entry_black", 1.0),
            ("entry_ramp_seconds_min", 2.5),
            ("entry_ramp_seconds_max", 3.5),
            ("entry_bend_min", 1.4),
            ("entry_bend_max", 2.0),
            ("entry_dither_steps", 1.0),
        ],
    },
    Variant {
        name: "long-veil",
        question: "The veil as the start of the same descent: it reaches 3.5 s ahead, comes to 60 % at the front, and the front only finishes it: one movement that covers most of the screen?",
        sets: &[
            ("entry_black", 1.0),
            ("entry_ramp_seconds_min", 2.0),
            ("entry_ramp_seconds_max", 3.0),
            ("entry_bend_min", 1.4),
            ("entry_bend_max", 2.0),
            ("entry_dither_steps", 4.0),
            ("entry_veil_seconds", 3.5),
            ("entry_veil_alpha", 0.6),
        ],
    },
    Variant {
        name: "grey-passage",
        question: "The descent of black-fade passing through a low grey, up to 48 at half opacity: does it add matter on a light desktop, and is the lightening of a dark one seen?",
        sets: &[
            ("entry_black", 1.0),
            ("entry_passage_grey", 48.0),
            ("entry_ramp_seconds_min", 2.0),
            ("entry_ramp_seconds_max", 3.0),
            ("entry_bend_min", 1.4),
            ("entry_bend_max", 2.2),
            ("entry_dither_steps", 4.0),
        ],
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
