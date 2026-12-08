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
    /// A line one logical pixel wide through the points, with no antialiasing: the cells `crisp_cells` gives,
    /// each a fill of a whole logical pixel, so that under an integer scale each is one sharp square. A run of
    /// cells on one row is one fill.
    pub fn crisp_polyline(&mut self, points: &[Vec2], color: Color) {
        self.fill_cells(&crisp_cells(points), color);
    }
    /// `crisp_polyline` cut to `bounds`: the cells outside it are not drawn. A plot whose values leave its range
    /// (a fixed 0-100 % axis, a spike) is cut at the plot's edge instead of drawing over its neighbours.
    pub fn crisp_polyline_in(&mut self, points: &[Vec2], bounds: Rect, color: Color) {
        self.fill_cells(&crisp_cells_in(points, bounds), color);
    }
    // One place for the merging of runs: a run only joins cells that are exact neighbours on one row, so a gap
    // left by clipping breaks it.
    fn fill_cells(&mut self, cells: &[(i32, i32)], color: Color) {
        let mut i = 0;
        while i < cells.len() {
            let (x, y) = cells[i];
            // A run goes one way along its row: left or right, never both.
            let step = match cells.get(i + 1) {
                Some(&(nx, ny)) if ny == y && (nx - x).abs() == 1 => nx - x,
                _ => 0,
            };
            let mut n = 1;
            while step != 0 && cells.get(i + n) == Some(&(x + step * n as i32, y)) {
                n += 1;
            }
            let left = if step < 0 { x - (n as i32 - 1) } else { x };
            self.fill(Rect::new(left as f32, y as f32, n as f32, 1.0), color);
            i += n;
        }
    }
}

/// The cells of `crisp_cells` that lie inside `bounds`, in the same order: a cell (x, y) is inside when
/// `floor(bounds.x) <= x < floor(bounds.x + bounds.w)`, and the same for y. A line is cut at the edge of its
/// plot, where a value out of range would otherwise be drawn over the neighbours.
pub fn crisp_cells_in(points: &[Vec2], bounds: Rect) -> Vec<(i32, i32)> {
    let (x0, x1) = (bounds.x.floor() as i32, (bounds.x + bounds.w).floor() as i32);
    let (y0, y1) = (bounds.y.floor() as i32, (bounds.y + bounds.h).floor() as i32);
    let mut cells = crisp_cells(points);
    cells.retain(|&(x, y)| x >= x0 && x < x1 && y >= y0 && y < y1);
    cells
}

/// The logical pixels a crisp line through the points covers, in order, each once where two segments meet:
/// the cell of a point is the pixel it falls in (its coordinates rounded down), and a segment steps from cell
/// to cell as Bresenham's line does, one cell per step along its longer axis, so that a line of any slope is
/// one pixel wide and has no gap. Fewer than two points give the one cell of the point, or none.
pub fn crisp_cells(points: &[Vec2]) -> Vec<(i32, i32)> {
    let cell = |p: &Vec2| (p.x.floor() as i32, p.y.floor() as i32);
    let mut out = Vec::new();
    let Some(first) = points.first() else { return out };
    out.push(cell(first));
    for pair in points.windows(2) {
        let (mut x, mut y) = cell(&pair[0]);
        let (x1, y1) = cell(&pair[1]);
        let (dx, dy) = ((x1 - x).abs(), -(y1 - y).abs());
        let (sx, sy) = (if x < x1 { 1 } else { -1 }, if y < y1 { 1 } else { -1 });
        let mut err = dx + dy;
        while (x, y) != (x1, y1) {
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
            out.push((x, y));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // Every cell touches the one before it, side or corner: no gap.
    fn connected(cells: &[(i32, i32)]) -> bool {
        cells.windows(2).all(|w| (w[1].0 - w[0].0).abs() <= 1 && (w[1].1 - w[0].1).abs() <= 1 && w[0] != w[1])
    }

    #[test]
    fn a_crisp_line_of_any_slope_is_one_pixel_wide_and_whole() {
        let v = |x, y| Vec2::new(x, y);
        for (a, b) in [(v(2.0, 3.0), v(20.0, 3.0)), (v(4.5, 1.2), v(4.5, 17.9)), (v(0.0, 0.0), v(9.0, 9.0)), (v(1.0, 9.0), v(31.0, 1.0)), (v(30.0, 2.0), v(3.0, 15.0)), (v(5.0, 30.0), v(8.0, 1.0))] {
            let cells = crisp_cells(&[a, b]);
            let (w, h) = (((b.x.floor() - a.x.floor()).abs()) as usize, ((b.y.floor() - a.y.floor()).abs()) as usize);
            // One cell per step along the longer axis, ends included: so one cell per column (or row).
            assert_eq!(cells.len(), w.max(h) + 1, "{a:?} to {b:?}");
            assert_eq!(cells[0], (a.x.floor() as i32, a.y.floor() as i32));
            assert_eq!(*cells.last().unwrap(), (b.x.floor() as i32, b.y.floor() as i32));
            assert!(connected(&cells), "{a:?} to {b:?}: {cells:?}");
        }
    }

    #[test]
    fn segments_of_a_crisp_line_share_their_joint_once() {
        let cells = crisp_cells(&[Vec2::new(0.0, 0.0), Vec2::new(5.0, 0.0), Vec2::new(5.0, 4.0), Vec2::new(0.0, 9.0)]);
        assert!(connected(&cells));
        assert_eq!(cells.iter().filter(|c| **c == (5, 0)).count(), 1);
        assert_eq!(cells.iter().filter(|c| **c == (5, 4)).count(), 1);
        assert_eq!(crisp_cells(&[Vec2::new(3.7, 2.2)]), vec![(3, 2)]);
        assert!(crisp_cells(&[]).is_empty());
    }

    #[test]
    fn a_crisp_polyline_fills_exactly_its_cells_with_whole_pixels() {
        let points = [Vec2::new(1.0, 1.0), Vec2::new(12.0, 3.0), Vec2::new(2.0, 8.0), Vec2::new(2.0, 2.0)];
        let mut list = DrawList::default();
        list.crisp_polyline(&points, Color::hex(0xffffff));
        let mut filled = std::collections::BTreeSet::new();
        for cmd in &list.cmds {
            let Cmd::Fill { rect, .. } = cmd else { panic!("a crisp line is fills only: {cmd:?}") };
            assert_eq!((rect.x.fract(), rect.y.fract(), rect.w.fract(), rect.h), (0.0, 0.0, 0.0, 1.0), "{rect:?}");
            for x in 0..rect.w as i32 {
                filled.insert((rect.x as i32 + x, rect.y as i32));
            }
        }
        let cells: std::collections::BTreeSet<_> = crisp_cells(&points).into_iter().collect();
        assert_eq!(filled, cells);
        // Runs along a row are merged: fewer fills than cells.
        assert!(list.cmds.len() < cells.len());
    }

    #[test]
    fn a_clipped_line_keeps_only_the_cells_inside_the_bounds() {
        let v = |x, y| Vec2::new(x, y);
        let points = [v(-6.5, 3.5), v(4.5, -9.5), v(14.5, 20.5), v(30.5, 6.5)];
        let bounds = Rect::new(2.0, 1.0, 20.0, 12.0);
        let mut list = DrawList::default();
        list.crisp_polyline_in(&points, bounds, Color::hex(0xffffff));
        let mut filled = std::collections::BTreeSet::new();
        for cmd in &list.cmds {
            let Cmd::Fill { rect, .. } = cmd else { panic!("{cmd:?}") };
            for x in 0..rect.w as i32 {
                filled.insert((rect.x as i32 + x, rect.y as i32));
            }
        }
        assert!(!filled.is_empty());
        assert!(filled.iter().all(|&(x, y)| (2..22).contains(&x) && (1..13).contains(&y)), "{filled:?}");
        let inside: std::collections::BTreeSet<_> =
            crisp_cells(&points).into_iter().filter(|&(x, y)| (2..22).contains(&x) && (1..13).contains(&y)).collect();
        assert_eq!(filled, inside);
    }

    #[test]
    fn bounds_that_hold_the_whole_line_change_nothing() {
        let points = [Vec2::new(1.0, 1.0), Vec2::new(12.0, 3.0), Vec2::new(2.0, 8.0)];
        let (mut a, mut b) = (DrawList::default(), DrawList::default());
        a.crisp_polyline(&points, Color::hex(0xffffff));
        b.crisp_polyline_in(&points, Rect::new(0.0, 0.0, 50.0, 50.0), Color::hex(0xffffff));
        assert_eq!(format!("{:?}", a.cmds), format!("{:?}", b.cmds));
    }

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

