use mere_app::{App, Button, Event};
use mere_math::Vec2;
use orbit_view::Demo;

const W: u32 = 320;
const H: u32 = 240;

fn pic(demo: &mut Demo) -> Vec<u8> {
    mere_win32::shot(demo, W, H, 1.0).expect("offscreen picture")
}

fn px(rgba: &[u8], x: u32, y: u32) -> [u8; 4] {
    let i = ((y * W + x) * 4) as usize;
    [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
}

#[test]
fn sphere_stands_in_the_middle() {
    let mut demo = Demo::new();
    let rgba = pic(&mut demo);
    assert_ne!(px(&rgba, W / 2, H / 2), px(&rgba, 2, 2));
    // A corner is the page's ground: the same as another corner.
    assert_eq!(px(&rgba, 2, 2), px(&rgba, W - 3, H - 3));
}

#[test]
fn a_drag_turns_the_sphere() {
    let mut demo = Demo::new();
    let before = pic(&mut demo);
    let eye = demo.eye();
    let c = Vec2::new(W as f32 / 2.0, H as f32 / 2.0);
    let to = Vec2::new(c.x + 80.0, c.y);
    demo.event(Event::PointerMoved { pos: c });
    demo.event(Event::PointerDown { pos: c, button: Button::Left, clicks: 1 });
    pic(&mut demo);
    demo.event(Event::PointerMoved { pos: to });
    pic(&mut demo);
    demo.event(Event::PointerUp { pos: to, button: Button::Left });
    pic(&mut demo);
    demo.settle();
    let after = pic(&mut demo);
    assert_ne!(demo.eye(), eye);
    let row = |p: &[u8]| p[(H / 2 * W * 4) as usize..((H / 2 + 1) * W * 4) as usize].to_vec();
    assert_ne!(row(&before), row(&after));
}
