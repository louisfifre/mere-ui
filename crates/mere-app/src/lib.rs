
use mere_draw::{Dissolve, DrawList, ImageId, TimesId};
use mere_math::{Color, Mat4, Rect, Vec2};
use mere_mesh::{Material, MeshId, Vertex};

pub mod process;

pub use process::Launcher;

pub trait Gfx {
    fn size_px(&self) -> (u32, u32);
    fn scale(&self) -> f32;
    fn upload_image(&mut self, id: ImageId, width: u32, height: u32, rgba: &[u8]);
    fn upload_mesh(&mut self, id: MeshId, vertices: &[Vertex], indices: &[u32]);
    fn upload_times(&mut self, id: TimesId, cols: u32, rows: u32, seconds: &[f32]);
    fn begin(&mut self, ground: Color);
    fn draw_mesh(&mut self, viewport: Rect, mesh: MeshId, view_proj: &Mat4, material: Material);
    fn draw_list(&mut self, list: &DrawList);
    fn draw_dissolve(&mut self, dissolve: &Dissolve);
    fn end(&mut self);
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ime {
    Start,
    Update { text: String, cursor: usize },
    Commit { text: String },
    End,
}

#[derive(Clone, Debug)]
pub enum Event {
    Resized { width_px: u32, height_px: u32, scale: f32 },
    PointerMoved { pos: Vec2 },
    PointerDown { pos: Vec2, button: Button, clicks: u8 },
    PointerUp { pos: Vec2, button: Button },
    Wheel { pos: Vec2, delta: f32 },
    Key { key: Key, mods: Mods },
    Char { ch: char },
    CloseRequested,
    Scheme { dark: bool },
    Window { maximized: bool },
    PointerLeft,
    Ime(Ime),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Hit {
    Client,
    Caption,
    Resize(Edge),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Edge {
    N,
    S,
    E,
    W,
    NW,
    NE,
    SW,
    SE,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum Cursor {
    #[default]
    Arrow,
    Hand,
    IBeam,
    Crosshair,
    Grab,
    ResizeNS,
    ResizeEW,
    ResizeNWSE,
    ResizeNESW,
}

impl Hit {
    pub fn cursor(self) -> Cursor {
        match self {
            Hit::Client | Hit::Caption => Cursor::Arrow,
            Hit::Resize(Edge::N | Edge::S) => Cursor::ResizeNS,
            Hit::Resize(Edge::E | Edge::W) => Cursor::ResizeEW,
            Hit::Resize(Edge::NW | Edge::SE) => Cursor::ResizeNWSE,
            Hit::Resize(Edge::NE | Edge::SW) => Cursor::ResizeNESW,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum WindowRequest {
    Minimize,
    ToggleMaximize,
    Close,
    Title(String),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Middle,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Key {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Backspace,
    Delete,
    Enter,
    Escape,
    Tab,
    A,
    C,
    V,
    X,
    Z,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub ctrl: bool,
    pub shift: bool,
}

pub trait Clipboard {
    fn get(&mut self) -> Option<String>;
    fn set(&mut self, text: &str);
}

pub trait App {
    fn event(&mut self, event: Event) -> bool;
    fn frame(&mut self, gfx: &mut dyn Gfx, seconds: f32) -> bool;
    fn start(&mut self, gfx: &mut dyn Gfx);
    fn hit(&self, _pos: Vec2) -> Hit {
        Hit::Client
    }
    fn cursor(&self) -> Cursor {
        Cursor::Arrow
    }
    fn take_request(&mut self) -> Option<WindowRequest> {
        None
    }
    fn wake_in(&self) -> Option<f32> {
        None
    }
    fn tick(&mut self) -> bool {
        false
    }
    fn ime_spot(&self) -> Option<Rect> {
        None
    }
}
