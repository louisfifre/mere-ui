
use mere_math::Vec2;

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub enum Dim {
    #[default]
    Auto,
    Px(f32),
    Pct(f32),
}

impl Dim {
    pub fn resolve(self, basis: Option<f32>) -> Option<f32> {
        match self {
            Dim::Auto => None,
            Dim::Px(v) => Some(v),
            Dim::Pct(p) => basis.map(|b| b * p / 100.0),
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Display {
    #[default]
    Flex,
    Grid,
    Block,
    None,
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Edges {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Edges {
    pub const fn all(v: f32) -> Edges {
        Edges { left: v, top: v, right: v, bottom: v }
    }
    pub const fn vh(v: f32, h: f32) -> Edges {
        Edges { left: h, top: v, right: h, bottom: v }
    }
    pub const fn new(top: f32, right: f32, bottom: f32, left: f32) -> Edges {
        Edges { left, top, right, bottom }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Side {
    Px(f32),
    Auto,
}

impl Side {
    pub fn px(self) -> f32 {
        match self {
            Side::Px(v) => v,
            Side::Auto => 0.0,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Margin {
    pub left: Side,
    pub top: Side,
    pub right: Side,
    pub bottom: Side,
}

impl Default for Margin {
    fn default() -> Margin {
        Margin::all(0.0)
    }
}

impl Margin {
    pub const fn all(v: f32) -> Margin {
        Margin { left: Side::Px(v), top: Side::Px(v), right: Side::Px(v), bottom: Side::Px(v) }
    }
    pub const fn horizontal_auto() -> Margin {
        Margin { left: Side::Auto, top: Side::Px(0.0), right: Side::Auto, bottom: Side::Px(0.0) }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
    #[default]
    Stretch,
    Baseline,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Justify {
    #[default]
    Start,
    Center,
    End,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Track {
    Px(f32),
    Auto,
    MinMaxFr0(f32),
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Tracks {
    len: u8,
    list: [Track; Tracks::MAX],
}

impl Default for Tracks {
    fn default() -> Tracks {
        Tracks { len: 0, list: [Track::Auto; Tracks::MAX] }
    }
}

impl Tracks {
    pub const MAX: usize = 8;

    pub fn new(list: &[Track]) -> Tracks {
        assert!(list.len() <= Tracks::MAX, "a grid has at most {} columns, got {}", Tracks::MAX, list.len());
        let mut t = Tracks::default();
        t.len = list.len() as u8;
        t.list[..list.len()].copy_from_slice(list);
        t
    }

    pub fn as_slice(&self) -> &[Track] {
        &self.list[..self.len as usize]
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Position {
    #[default]
    Static,
    Relative,
    Absolute,
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Insets {
    pub left: Dim,
    pub top: Dim,
    pub right: Dim,
    pub bottom: Dim,
}

impl Insets {
    pub const fn all(d: Dim) -> Insets {
        Insets { left: d, top: d, right: d, bottom: d }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Overflow {
    #[default]
    Visible,
    Hidden,
    ScrollY,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Style {
    pub display: Display,
    pub column: bool,
    pub wrap: bool,
    pub gap: Vec2,
    pub grow: f32,
    pub shrink: f32,
    pub basis: Dim,
    pub order: i32,
    pub w: Dim,
    pub h: Dim,
    pub min_w: Dim,
    pub min_h: Dim,
    pub max_w: Dim,
    pub max_h: Dim,
    pub aspect: Option<f32>,
    pub pad: Edges,
    pub margin: Margin,
    pub align_items: Align,
    pub align_self: Option<Align>,
    pub justify: Justify,
    pub cols: Tracks,
    pub col_span_all: bool,
    pub justify_items: Align,
    pub justify_self: Option<Align>,
    pub position: Position,
    pub inset: Insets,
    pub overflow: Overflow,
}

impl Default for Style {
    fn default() -> Style {
        Style {
            display: Display::Flex,
            column: false,
            wrap: false,
            gap: Vec2::new(0.0, 0.0),
            grow: 0.0,
            shrink: 1.0,
            basis: Dim::Auto,
            order: 0,
            w: Dim::Auto,
            h: Dim::Auto,
            min_w: Dim::Auto,
            min_h: Dim::Auto,
            max_w: Dim::Auto,
            max_h: Dim::Auto,
            aspect: None,
            pad: Edges::default(),
            margin: Margin::default(),
            align_items: Align::Stretch,
            align_self: None,
            justify: Justify::Start,
            cols: Tracks::default(),
            col_span_all: false,
            justify_items: Align::Stretch,
            justify_self: None,
            position: Position::Static,
            inset: Insets::all(Dim::Auto),
            overflow: Overflow::Visible,
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Avail {
    pub w: Option<f32>,
    pub h: Option<f32>,
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Measured {
    pub size: Vec2,
    pub baseline: f32,
}
