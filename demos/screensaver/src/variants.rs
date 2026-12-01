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
        name: "reference",
        question: "The first entry, kept to compare the others against: one grey of 60 for 0.3 s, then black.",
        sets: &[],
    },
    Variant {
        name: "long-ramp",
        question: "A long soft ramp, from grey 110 to black over 2 to 3 s, falling fast then a long dark tail: does the band behind the front read as matter with depth?",
        sets: &[
            ("entry_peak_grey", 110.0),
            ("entry_ramp_seconds_min", 2.0),
            ("entry_ramp_seconds_max", 3.0),
            ("entry_bend_min", 1.4),
            ("entry_bend_max", 2.2),
        ],
    },
    Variant {
        name: "ramp-by-place",
        question: "The same ramp, but its length changes by place, from a quarter to nearly twice: does an uneven depth look more like matter than an even band?",
        sets: &[
            ("entry_peak_grey", 110.0),
            ("entry_ramp_seconds_min", 1.6),
            ("entry_ramp_seconds_max", 2.4),
            ("entry_ramp_by_place", 0.75),
            ("entry_bend_min", 1.2),
            ("entry_bend_max", 2.0),
        ],
    },
    Variant {
        name: "waves",
        question: "Three waves of grey along the ramp: does the black seem to come in successive passes?",
        sets: &[
            ("entry_peak_grey", 110.0),
            ("entry_ramp_seconds_min", 2.5),
            ("entry_ramp_seconds_max", 3.5),
            ("entry_bend_min", 1.0),
            ("entry_bend_max", 1.4),
            ("entry_waves", 3.0),
            ("entry_wave_depth", 0.7),
        ],
    },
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
