//! The series graph card under the integer scale 3, as `mere_win32::shot_pixel` draws a frame: an offscreen renderer
//! at scale 3 with `set_pixel(3)`, the frame drawn three times smaller and copied without blending. Every logical
//! pixel of a plot must come out as one 3 x 3 square of one colour.
//! Writes `card_series-graph_x3_dark.png` to the target's `tmp`.

use mere_app::Gfx;
use mere_draw::Cmd;
use mere_ui::Theme;
use mere_win32::Renderer;
use widgets::cards::series_graph;

const PIXEL: u32 = 3;

fn near(a: [u8; 3], c: mere_math::Color) -> bool {
    [c.r, c.g, c.b].map(|v| (v * 255.0).round() as i32).iter().zip(a).all(|(w, g)| (*w - g as i32).abs() <= 1)
}

#[test]
fn every_lit_pixel_of_a_plot_is_a_three_by_three_square_of_one_colour() {
    let theme = Theme::dark();
    let card = series_graph::card(theme);
    let (w, h) = (card.size.0 * PIXEL, card.size.1 * PIXEL);
    let mut r = Renderer::offscreen(w, h, PIXEL as f32).expect("offscreen renderer");
    r.set_pixel(PIXEL).expect("the integer scale");
    r.begin(theme.ground);
    r.draw_list(&card.list);
    r.end();
    let rgba = r.read_rgba().unwrap();
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("card_series-graph_x3_dark.png");
    std::fs::write(&path, mere_png::encode(w, h, &rgba)).unwrap();
    println!("wrote {}", path.display());

    let at = |x: u32, y: u32| {
        let i = ((y * w + x) * 4) as usize;
        [rgba[i], rgba[i + 1], rgba[i + 2]]
    };
    // The whole picture is made of squares: the frame was drawn small and enlarged, never smoothed.
    for by in 0..card.size.1 {
        for bx in 0..card.size.0 {
            let first = at(bx * PIXEL, by * PIXEL);
            for (dx, dy) in (0..PIXEL).flat_map(|dx| (0..PIXEL).map(move |dy| (dx, dy))) {
                assert_eq!(at(bx * PIXEL + dx, by * PIXEL + dy), first, "block ({bx}, {by})");
            }
        }
    }
    // Each fill of the plots (the card holds no other) shows as squares of the line's colour.
    // Each fill of the plots (the card holds no other) shows as squares of its colour, the last one drawn over a
    // pixel being the one seen (the mark over the "now" line).
    let mut last = std::collections::BTreeMap::new();
    for cmd in &card.list.cmds {
        let Cmd::Fill { rect, color } = cmd else { continue };
        assert!(*color == theme.text || *color == theme.muted, "{color:?}");
        for y in 0..rect.h as u32 {
            for x in 0..rect.w as u32 {
                last.insert((rect.x as u32 + x, rect.y as u32 + y), *color);
            }
        }
    }
    for (&(x, y), color) in &last {
        let got = at(x * PIXEL + 1, y * PIXEL + 1);
        assert!(near(got, *color), "pixel ({x}, {y}): {got:?}");
    }
    assert!(last.len() > 300, "the lines are drawn: {} pixels", last.len());
}
