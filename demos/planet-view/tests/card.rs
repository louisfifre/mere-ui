use planet_view::{colours, pick_card, TEX_H, TEX_W};

#[test]
fn texture_is_not_flat() {
    let Ok(path) = std::env::var("PLANET_CARD") else {
        eprintln!("skipped: PLANET_CARD is not set");
        return;
    };
    let text = std::fs::read_to_string(&path).expect("the card file reads");
    let card = pick_card(&text, None).expect("a card");
    let t = colours::texture(&card, TEX_W, TEX_H);
    assert_eq!(t.len(), (TEX_W * TEX_H * 4) as usize);
    assert!(t.chunks(4).any(|p| p[..3] != t[..3]), "one flat colour");
}

#[test]
fn hash_is_deterministic_and_words_differ() {
    assert_eq!(colours::hue("alpha"), colours::hue("alpha"));
    assert_ne!(colours::hue("alpha"), colours::hue("beta"));
    assert!(colours::hue("alpha") < 360.0);
}

#[test]
fn bands_alternate_with_base() {
    let card = pick_card(r#"{"cards":[{"name":"A","resources":["x","y"]}]}"#, Some("A")).unwrap();
    let t = colours::texture(&card, 4, 10);
    let px = |y: usize| t[y * 16..y * 16 + 3].to_vec();
    assert_eq!(px(0), colours::base_colour("A"));
    assert_eq!(px(2), colours::band_colour("x"));
    assert_eq!(px(6), colours::band_colour("y"));
}
