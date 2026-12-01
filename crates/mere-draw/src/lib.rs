//! Interface drawing as plain data: a list of commands any backend can draw, or a test can read.

use mere_math::{Color, Rect, Vec2};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct ImageId(pub u32);

/// The handle of an uploaded time map, for `Dissolve`: one time in seconds per square of a few device pixels.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct TimesId(pub u32);

/// Values in a dissolve's curve: its opacity at shares 0, 1/64, ..., 1 of its time.
pub const DISSOLVE_CURVE: usize = 65;

/// The kit's third built-in shader (`docs/design.md`, R13): it covers the whole target square by square, each
/// square of `square_px` device pixels turning from clear to an opaque grey along one curve from its own time in
/// the map: clear before it, then over `seconds` the opacity `curve` gives, read at the share of `seconds` gone
/// with a straight line between its two nearest values, then opaque. It is shown in `steps` steps spread by a
/// 4 x 4 ordered dither; the grey is `passage_grey x 4 a (1 - a)` at opacity a. Drawn over what the target holds:
/// `under x (1 - a) + grey x a`, or the live desktop under a transparent window. `view` says where it is drawn
/// and which part of the map it shows; `DissolveView::WHOLE` is the whole target at one pixel per map pixel.
#[derive(Clone, Debug, PartialEq)]
pub struct Dissolve {
    pub times: TimesId,
    /// Side of one square in device pixels, at least 1: square (gx, gy) covers pixels gx * square_px to
    /// (gx + 1) * square_px - 1 across, the same down.
    pub square_px: u32,
    /// The clock, in the seconds of the map.
    pub now: f32,
    /// Steps between clear and opaque, 1 to 255: 2^bits - 1.
    pub steps: u32,
    /// Seconds from a square's time to opaque, above 0.
    pub seconds: f32,
    /// The opacity at each sixty-fourth of `seconds`, from 0 to 1 and never going down, so that a square never
    /// lightens.
    pub curve: [f32; DISSOLVE_CURVE],
    /// The grey at half opacity, 0 to 255.
    pub passage_grey: f32,
    pub view: DissolveView,
}

/// Where a dissolve is drawn and which part of its map it shows. `WHOLE` covers the target from pixel (0, 0)
/// at one target pixel per map pixel, as before views existed.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DissolveView {
    /// The target rectangle in device pixels: x, y, width, height; a width or height of 0 means the whole target.
    pub target: [u32; 4],
    /// The pixel of the map's picture (map square times square_px) shown at the rectangle's top-left.
    pub origin: [u32; 2],
    /// Map pixels per target pixel, at least 1: 1 shows the real grain, N keeps one pixel in N each way
    /// (plain subsampling, never a mean).
    pub stride: u32,
}

impl DissolveView {
    pub const WHOLE: DissolveView = DissolveView { target: [0, 0, 0, 0], origin: [0, 0], stride: 1 };
}

/// How heavy text is drawn: the page uses regular and the 600 weight of its main button.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Default)]
pub enum Weight {
    #[default]
    Regular,
    SemiBold,
}

#[derive(Clone, Debug)]
pub enum Cmd {
    Fill { rect: Rect, color: Color },
    /// A frame of `width` physical pixels, drawn inside `rect`: 1 is the page's hairline at any scale.
    Frame { rect: Rect, width_px: f32, color: Color },
    Text { at: Vec2, text: String, size: f32, color: Color, weight: Weight },
    /// What is drawn up to the matching `PopClip` is cut to `rect`. Clips nest: the visible part is the
    /// intersection of the rects pushed so far.
    PushClip { rect: Rect },
    PopClip,
    /// The whole uploaded image stretched over `rect` (DIP), nearest-neighbour: each texel is a hard-edged
    /// block, as the page's pixelated canvas.
    Image { image: ImageId, rect: Rect },
    /// An antialiased filled circle.
    Disc { center: Vec2, radius: f32, color: Color },
    /// An antialiased circle outline of `width` DIP, centred on `radius` (a canvas stroke).
    Ring { center: Vec2, radius: f32, width: f32, color: Color },
    /// An open stroke of width DIP through the points: round joins, flat ends (SVG stroke-linejoin: round
    /// with the default butt caps). Fewer than two points draw nothing.
    Polyline { points: Vec<Vec2>, width: f32, color: Color },
    /// A filled shape: closed figures in a grid of `grid` units laid over `rect` (an SVG path in its viewBox),
    /// nonzero rule. `crisp`: every vertex snapped to the device pixel grid and filled aliased (pixel icons);
    /// else antialiased (slopes).
    Shape { rect: Rect, grid: f32, figures: Vec<Vec<Vec2>>, color: Color, crisp: bool },
}

impl Cmd {
    /// The same command moved by d: its rect, text position or centre. A clip's end has no place, so it stays.
    pub fn translated(&self, d: Vec2) -> Cmd {
        let mv = |r: Rect| Rect::new(r.x + d.x, r.y + d.y, r.w, r.h);
        let mp = |p: Vec2| Vec2::new(p.x + d.x, p.y + d.y);
        match self {
            Cmd::Fill { rect, color } => Cmd::Fill { rect: mv(*rect), color: *color },
            Cmd::Frame { rect, width_px, color } => Cmd::Frame { rect: mv(*rect), width_px: *width_px, color: *color },
            Cmd::Text { at, text, size, color, weight } => {
                Cmd::Text { at: mp(*at), text: text.clone(), size: *size, color: *color, weight: *weight }
            }
            Cmd::PushClip { rect } => Cmd::PushClip { rect: mv(*rect) },
            Cmd::PopClip => Cmd::PopClip,
            Cmd::Image { image, rect } => Cmd::Image { image: *image, rect: mv(*rect) },
            Cmd::Disc { center, radius, color } => Cmd::Disc { center: mp(*center), radius: *radius, color: *color },
            Cmd::Ring { center, radius, width, color } => {
                Cmd::Ring { center: mp(*center), radius: *radius, width: *width, color: *color }
            }
            Cmd::Polyline { points, width, color } => {
                Cmd::Polyline { points: points.iter().map(|p| mp(*p)).collect(), width: *width, color: *color }
            }
            Cmd::Shape { rect, grid, figures, color, crisp } => {
                Cmd::Shape { rect: mv(*rect), grid: *grid, figures: figures.clone(), color: *color, crisp: *crisp }
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct DrawList {
    pub cmds: Vec<Cmd>,
}

impl DrawList {
    pub fn fill(&mut self, rect: Rect, color: Color) {
        self.cmds.push(Cmd::Fill { rect, color });
    }
    pub fn frame(&mut self, rect: Rect, width_px: f32, color: Color) {
        self.cmds.push(Cmd::Frame { rect, width_px, color });
    }
    /// `at` is the top-left corner of the text's line box.
    pub fn text(&mut self, at: Vec2, text: impl Into<String>, size: f32, color: Color) {
        self.text_weighted(at, text, size, color, Weight::Regular);
    }
    /// Like 	ext, in the given weight.
    pub fn text_weighted(&mut self, at: Vec2, text: impl Into<String>, size: f32, color: Color, weight: Weight) {
        self.cmds.push(Cmd::Text { at, text: text.into(), size, color, weight });
    }
    /// Starts clipping to `rect`: the box of an `overflow: hidden` or scrolling area. Clips nest; what is drawn
    /// between this and the matching `pop_clip` is cut to the rect.
    pub fn push_clip(&mut self, rect: Rect) {
        self.cmds.push(Cmd::PushClip { rect });
    }
    /// Ends the clip of the last `push_clip`.
    pub fn pop_clip(&mut self) {
        self.cmds.push(Cmd::PopClip);
    }
    pub fn image(&mut self, image: ImageId, rect: Rect) {
        self.cmds.push(Cmd::Image { image, rect });
    }
    pub fn disc(&mut self, center: Vec2, radius: f32, color: Color) {
        self.cmds.push(Cmd::Disc { center, radius, color });
    }
    pub fn ring(&mut self, center: Vec2, radius: f32, width: f32, color: Color) {
        self.cmds.push(Cmd::Ring { center, radius, width, color });
    }
    pub fn polyline(&mut self, points: Vec<Vec2>, width: f32, color: Color) {
        self.cmds.push(Cmd::Polyline { points, width, color });
    }
    pub fn shape(&mut self, rect: Rect, grid: f32, figures: Vec<Vec<Vec2>>, color: Color, crisp: bool) {
        self.cmds.push(Cmd::Shape { rect, grid, figures, color, crisp });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translated_moves_every_variant_and_keeps_the_rest() {
        let d = Vec2::new(10.0, 20.0);
        let c = Color::hex(0x123456);
        match (Cmd::Fill { rect: Rect::new(1.0, 2.0, 3.0, 4.0), color: c }).translated(d) {
            Cmd::Fill { rect, color } => assert_eq!((rect, color), (Rect::new(11.0, 22.0, 3.0, 4.0), c)),
            _ => panic!(),
        }
        match (Cmd::Frame { rect: Rect::new(1.0, 2.0, 3.0, 4.0), width_px: 1.0, color: c }).translated(d) {
            Cmd::Frame { rect, width_px, .. } => assert_eq!((rect, width_px), (Rect::new(11.0, 22.0, 3.0, 4.0), 1.0)),
            _ => panic!(),
        }
        match (Cmd::Text { at: Vec2::new(1.0, 2.0), text: "hi".into(), size: 12.0, color: c, weight: Weight::SemiBold }).translated(d) {
            Cmd::Text { at, text, size, weight, .. } => {
                assert_eq!((at, text.as_str(), size, weight), (Vec2::new(11.0, 22.0), "hi", 12.0, Weight::SemiBold))
            }
            _ => panic!(),
        }
        match (Cmd::PushClip { rect: Rect::new(1.0, 2.0, 3.0, 4.0) }).translated(d) {
            Cmd::PushClip { rect } => assert_eq!(rect, Rect::new(11.0, 22.0, 3.0, 4.0)),
            _ => panic!(),
        }
        assert!(matches!(Cmd::PopClip.translated(d), Cmd::PopClip));
        match (Cmd::Image { image: ImageId(7), rect: Rect::new(1.0, 2.0, 3.0, 4.0) }).translated(d) {
            Cmd::Image { image, rect } => assert_eq!((image, rect), (ImageId(7), Rect::new(11.0, 22.0, 3.0, 4.0))),
            _ => panic!(),
        }
        match (Cmd::Disc { center: Vec2::new(1.0, 2.0), radius: 5.0, color: c }).translated(d) {
            Cmd::Disc { center, radius, .. } => assert_eq!((center, radius), (Vec2::new(11.0, 22.0), 5.0)),
            _ => panic!(),
        }
        match (Cmd::Ring { center: Vec2::new(1.0, 2.0), radius: 5.0, width: 2.0, color: c }).translated(d) {
            Cmd::Ring { center, radius, width, .. } => assert_eq!((center, radius, width), (Vec2::new(11.0, 22.0), 5.0, 2.0)),
            _ => panic!(),
        }
        match (Cmd::Polyline { points: vec![Vec2::new(1.0, 2.0), Vec2::new(3.0, 4.0)], width: 1.5, color: c }).translated(d) {
            Cmd::Polyline { points, width, .. } => {
                assert_eq!((points, width), (vec![Vec2::new(11.0, 22.0), Vec2::new(13.0, 24.0)], 1.5))
            }
            _ => panic!(),
        }
        // A shape moves its rect only: its figures are in grid units, relative to the rect.
        let fig = vec![vec![Vec2::new(0.0, 0.0), Vec2::new(4.0, 0.0), Vec2::new(4.0, 4.0)]];
        match (Cmd::Shape { rect: Rect::new(1.0, 2.0, 16.0, 16.0), grid: 24.0, figures: fig.clone(), color: c, crisp: true }).translated(d) {
            Cmd::Shape { rect, grid, figures, crisp, .. } => {
                assert_eq!((rect, grid, figures, crisp), (Rect::new(11.0, 22.0, 16.0, 16.0), 24.0, fig, true))
            }
            _ => panic!(),
        }
    }
}

