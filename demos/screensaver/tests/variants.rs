use screensaver::variants::{VARIANTS, variant};
use screensaver::{Params, Saver};

#[test]
fn every_variant_builds_with_known_names() {
    for v in &VARIANTS {
        let _ = v.params();
        assert!(variant(v.name).is_some(), "{} not found by name", v.name);
    }
    assert!(variant("no-such-variant").is_none());
}

#[test]
fn names_are_unique_and_kebab_case() {
    for (i, v) in VARIANTS.iter().enumerate() {
        assert!(!v.name.is_empty() && !v.name.starts_with('-') && !v.name.ends_with('-'), "name {:?}", v.name);
        assert!(v.name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'), "name {:?}", v.name);
        assert!(!v.question.is_empty(), "{} has no question", v.name);
        assert!(VARIANTS[..i].iter().all(|o| o.name != v.name), "name {} twice", v.name);
    }
}

#[test]
fn the_reference_is_the_defaults() {
    let r = &VARIANTS[0];
    assert_eq!(r.name, "reference");
    assert_eq!(r.params(), Params::default());
    let (a, b) = (Saver::new(3, &r.params(), 1920, 1080), Saver::new(3, &Params::default(), 1920, 1080));
    let end = a.entry_end();
    for t in [0.0, 2.5, end, end + 5.0, end + 17.3, end + 120.0] {
        assert_eq!(a.frame(t), b.frame(t), "reference differs at t = {t}");
    }
}
