//! The scene after the entry: a few dim glyphs on black, and nothing before the entry is over.

use saver::{Clock, Desktop, SaverApp};
use screensaver::Params;
use std::path::Path;

const W: u32 = 1920;
const H: u32 = 1080;

fn shot(t: f64, desktop: Option<Desktop>) -> (Vec<u8>, f64) {
    let p = Params::default();
    let mut app = SaverApp::new(1, p, Clock::Fixed(t), desktop);
    // The entry's end depends on the seed and the size alone, so a first app tells it.
    let rgba = mere_win32::shot(&mut app, W, H, 1.0).expect("offscreen frame");
    (rgba, app.saver().unwrap().entry_end())
}

fn end_of_entry() -> f64 {
    let (_, end) = shot(0.0, None);
    end
}

fn write(name: &str, rgba: &[u8]) {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, mere_png::encode(W, H, rgba)).unwrap();
    println!("wrote {}", path.display());
}

#[test]
fn the_scene_is_dim_glyphs_on_black() {
    let p = Params::default();
    let end = end_of_entry();
    let t = end + p.handover_seconds as f64 + 2.0;
    let (rgba, _) = shot(t, None);
    let (mut bright, mut lit) = (0usize, 0usize);
    for px in rgba.chunks_exact(4) {
        let top = px[0].max(px[1]).max(px[2]);
        assert!(top as f32 <= p.grey_max + 2.0, "a pixel of {px:?} is brighter than the scene's grey_max");
        bright += (top > 10) as usize;
        lit += (top > 0) as usize;
    }
    println!("{bright} pixels brighter than 10, {lit} not black, of {}", W * H);
    assert!(bright > 0, "the scene shows nothing");
    assert!(lit * 10 < (W * H) as usize, "the scene is not mostly black");
    write("saver_scene.png", &rgba);

    let (at_end, _) = shot(end, None);
    assert!(at_end.chunks_exact(4).all(|p| p[..3].iter().all(|&c| c <= 1)), "the scene shows before the entry is over");

    let (half, _) = shot(end / 2.0, Some(Desktop::Light));
    write("saver_entry_half.png", &half);
}
