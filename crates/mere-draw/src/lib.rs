
use mere_math::{Color, Rect, Vec2};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct ImageId(pub u32);

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct TimesId(pub u32);

pub const DISSOLVE_CURVE: usize = 65;

#[derive(Clone, Debug, PartialEq)]
pub struct Dissolve {
    pub times: TimesId,
    pub square_px: u32,
    pub now: f32,
    pub steps: u32,
    pub seconds: f32,
    pub curve: [f32; DISSOLVE_CURVE],
    pub passage_grey: f32,
    pub view: DissolveView,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DissolveView {
    pub target: [u32; 4],
    pub origin: [u32; 2],
    pub stride: u32,
}

impl DissolveView {
    pub const WHOLE: DissolveView = DissolveView { target: [0, 0, 0, 0], origin: [0, 0], stride: 1 };
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Default)]
pub enum Weight {
    #[default]
    Regular,
    SemiBold,
}

#[derive(Clone, Debug)]
pub enum Cmd {
    Fill { rect: Rect, color: Color },
    Frame { rect: Rect, width_px: f32, color: Color },
    Text { at: Vec2, text: String, size: f32, color: Color, weight: Weight },
    PushClip { rect: Rect },
    PopClip,
    Image { image: ImageId, rect: Rect },
    Disc { center: Vec2, radius: f32, color: Color },
    Ring { center: Vec2, radius: f32, width: f32, color: Color },
    Polyline { points: Vec<Vec2>, width: f32, color: Color },
    Shape { rect: Rect, grid: f32, figures: Vec<Vec<Vec2>>, color: Color, crisp: bool },
}

impl Cmd {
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
    pub fn text(&mut self, at: Vec2, text: impl Into<String>, size: f32, color: Color) {
        self.text_weighted(at, text, size, color, Weight::Regular);
    }
    pub fn text_weighted(&mut self, at: Vec2, text: impl Into<String>, size: f32, color: Color, weight: Weight) {
        self.cmds.push(Cmd::Text { at, text: text.into(), size, color, weight });
    }
    pub fn push_clip(&mut self, rect: Rect) {
        self.cmds.push(Cmd::PushClip { rect });
    }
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
    pub fn crisp_polyline(&mut self, points: &[Vec2], color: Color) {
        self.fill_cells(&crisp_cells(points), color);
    }
    pub fn crisp_polyline_in(&mut self, points: &[Vec2], bounds: Rect, color: Color) {
        self.fill_cells(&crisp_cells_in(points, bounds), color);
    }
    fn fill_cells(&mut self, cells: &[(i32, i32)], color: Color) {
        let mut i = 0;
        while i < cells.len() {
            let (x, y) = cells[i];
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

pub fn crisp_cells_in(points: &[Vec2], bounds: Rect) -> Vec<(i32, i32)> {
    let (x0, x1) = (bounds.x.floor() as i32, (bounds.x + bounds.w).floor() as i32);
    let (y0, y1) = (bounds.y.floor() as i32, (bounds.y + bounds.h).floor() as i32);
    let mut cells = crisp_cells(points);
    cells.retain(|&(x, y)| x >= x0 && x < x1 && y >= y0 && y < y1);
    cells
}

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

    fn connected(cells: &[(i32, i32)]) -> bool {
        cells.windows(2).all(|w| (w[1].0 - w[0].0).abs() <= 1 && (w[1].1 - w[0].1).abs() <= 1 && w[0] != w[1])
    }

    #[test]
    fn a_crisp_line_of_any_slope_is_one_pixel_wide_and_whole() {
        let v = |x, y| Vec2::new(x, y);
        for (a, b) in [(v(2.0, 3.0), v(20.0, 3.0)), (v(4.5, 1.2), v(4.5, 17.9)), (v(0.0, 0.0), v(9.0, 9.0)), (v(1.0, 9.0), v(31.0, 1.0)), (v(30.0, 2.0), v(3.0, 15.0)), (v(5.0, 30.0), v(8.0, 1.0))] {
            let cells = crisp_cells(&[a, b]);
            let (w, h) = (((b.x.floor() - a.x.floor()).abs()) as usize, ((b.y.floor() - a.y.floor()).abs()) as usize);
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
        let fig = vec![vec![Vec2::new(0.0, 0.0), Vec2::new(4.0, 0.0), Vec2::new(4.0, 4.0)]];
        match (Cmd::Shape { rect: Rect::new(1.0, 2.0, 16.0, 16.0), grid: 24.0, figures: fig.clone(), color: c, crisp: true }).translated(d) {
            Cmd::Shape { rect, grid, figures, crisp, .. } => {
                assert_eq!((rect, grid, figures, crisp), (Rect::new(11.0, 22.0, 16.0, 16.0), 24.0, fig, true))
            }
            _ => panic!(),
        }
    }
}

