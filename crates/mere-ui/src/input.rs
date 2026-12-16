
use mere_app::{Button, Event};
use mere_math::Vec2;

#[derive(Copy, Clone, Debug, Default)]
pub struct Input {
    pub pos: Option<Vec2>,
    pub down: bool,
    pub pressed: bool,
    pub released: bool,
    pub press_pos: Option<Vec2>,
    pub clicks: u8,
    pub right_press: Option<Vec2>,
    pub wheel: f32,
    pub wheel_pos: Option<Vec2>,
}

impl Input {
    pub fn feed(&mut self, e: &Event) -> bool {
        match *e {
            Event::PointerMoved { pos } => {
                self.pos = Some(pos);
                true
            }
            Event::PointerDown { pos, button: Button::Left, clicks } => {
                self.pos = Some(pos);
                self.press_pos = Some(pos);
                self.clicks = clicks;
                self.down = true;
                self.pressed = true;
                true
            }
            Event::PointerDown { pos, button: Button::Right, .. } => {
                self.pos = Some(pos);
                self.right_press = Some(pos);
                true
            }
            Event::PointerUp { pos, button: Button::Left } => {
                self.pos = Some(pos);
                self.down = false;
                self.released = true;
                true
            }
            Event::PointerLeft => {
                self.pos = None;
                true
            }
            Event::Wheel { pos, delta } => {
                self.wheel += delta;
                self.wheel_pos = Some(pos);
                true
            }
            _ => false,
        }
    }

    pub(crate) fn end_frame(&mut self) {
        self.pressed = false;
        self.released = false;
        self.press_pos = None;
        self.right_press = None;
        self.wheel = 0.0;
        self.wheel_pos = None;
    }
}
