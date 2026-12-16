
use std::collections::{HashMap, HashSet};

use mere_app::{Clipboard, Cursor, Event, Key, Mods};
use mere_draw::{Cmd, DrawList};
use mere_log::observe;
use mere_math::{Color, Rect, Vec2};
use mere_layout::{Avail, Dim, Measured, NodeId, Overflow, Position, Style, Tree};

use crate::edit::MemoryClipboard;
use crate::field::{FieldPaint, Focus, Typed, paint_field};
use crate::menu::Hung;
use crate::id::Id;
use crate::input::Input;
use crate::scroll::{ArrowDir, BarHot, ScrollMetrics, ScrollPaint, arrow_rects, arrows_shown, chevron, thumb_rect, track_rect};
use crate::text::{TextLook, Tone, baseline, ellipsize, ellipsize_start, half_leading, wrap_lines, wrap_lines_after};
use crate::theme::Theme;

#[derive(Clone, Debug, Default)]
pub struct CanvasKeys {
    pub focused: bool,
    pub keys: Vec<(Key, Mods)>,
}

#[derive(Copy, Clone, Debug)]
pub struct Resp {
    pub id: Id,
    pub rect: Option<Rect>,
    pub hovered: bool,
    pub held: bool,
    pub clicked: bool,
    pub pressed: bool,
}

pub(crate) enum Paint {
    None,
    Box { fill: Option<Color>, frame: Option<Color> },
    Text { text: String, look: TextLook, color: Color, underline: bool, strike: bool, cut: Cut, wrap: bool },
    Flow { lead: String, lead_color: Color, gap: f32, text: String, look: TextLook, color: Color },
    Running { frame: Color, bar: Color, share: f32 },
    Chevron { color: Color, up: bool },
    Field(Box<FieldPaint>),
    Scroll(ScrollPaint),
    Cmds(Vec<Cmd>),
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub(crate) enum Cut {
    None,
    End,
    Start,
}

pub struct Ui {
    theme: Theme,
    pub(crate) input: Input,
    pub(crate) tree: Tree,
    root: NodeId,
    pub(crate) stack: Vec<(NodeId, Id)>,
    paints: Vec<Paint>,
    keyed: Vec<(Id, NodeId)>,
    seen: HashSet<Id>,
    rects: HashMap<Id, Rect>,
    hits: HashMap<Id, Rect>,
    pub(crate) active: Option<Id>,
    pub(crate) grab: Option<f32>,
    pub(crate) scrolls: HashMap<Id, ScrollMetrics>,
    pub(crate) reveal: HashSet<Id>,
    pub(crate) spot: Option<Rect>,
    pub(crate) list: DrawList,
    pub(crate) size: Vec2,
    pub(crate) typed: Vec<Typed>,
    pub(crate) focus: Option<Focus>,
    pub(crate) lost: Option<Focus>,
    pub(crate) order: Vec<Id>,
    pub(crate) tab: Option<(Id, bool)>,
    pub(crate) redraw: bool,
    pub(crate) clipboard: Box<dyn Clipboard>,
    cursor: Cursor,
    clock: f64,
    tip_candidate: Option<(Id, String)>,
    tip_id: Option<Id>,
    tip_since: f64,
    tip_hidden: bool,
    pub(crate) opened: HashSet<Id>,
    pub(crate) last_group: Option<NodeId>,
    pub(crate) lifts: Vec<NodeId>,
    lift_depth: u32,
    lift_rects: Vec<Rect>,
    pub(crate) menu_hung: Option<Hung>,
    pub(crate) menu_built: bool,
    pub(crate) menu_close: Option<Id>,
    pub(crate) menu_rows: Option<Vec<Id>>,
    pub(crate) menu_first: Option<usize>,
    pub(crate) menu_step: Option<(Id, i32)>,
    pub(crate) menu_want: f32,
    pub(crate) menu_last_rows: Vec<Id>,
}

pub(crate) const CHEVRON: Vec2 = Vec2::new(crate::tokens::CHEVRON_W, crate::tokens::CHEVRON_H);

pub const TIP_DELAY: f64 = 0.5;
const TIP_WRAP: f32 = crate::tokens::TIP_WIDTH - 2.0 * (crate::tokens::FRAME + crate::tokens::INSET);

impl Ui {
    pub fn new(theme: Theme) -> Ui {
        let mut tree = Tree::new();
        let root = tree.new_node(Style::default());
        Ui {
            theme,
            input: Input::default(),
            tree,
            root,
            stack: Vec::new(),
            paints: vec![Paint::None],
            keyed: Vec::new(),
            seen: HashSet::new(),
            rects: HashMap::new(),
            hits: HashMap::new(),
            active: None,
            grab: None,
            scrolls: HashMap::new(),
            reveal: HashSet::new(),
            spot: None,
            list: DrawList::default(),
            size: Vec2::new(0.0, 0.0),
            typed: Vec::new(),
            focus: None,
            lost: None,
            order: Vec::new(),
            tab: None,
            redraw: false,
            clipboard: Box::new(MemoryClipboard::default()),
            cursor: Cursor::Arrow,
            clock: 0.0,
            tip_candidate: None,
            tip_id: None,
            tip_since: 0.0,
            tip_hidden: false,
            opened: HashSet::new(),
            last_group: None,
            lifts: Vec::new(),
            lift_depth: 0,
            lift_rects: Vec::new(),
            menu_hung: None,
            menu_built: false,
            menu_close: None,
            menu_rows: None,
            menu_first: None,
            menu_step: None,
            menu_want: 0.0,
            menu_last_rows: Vec::new(),
        }
    }

    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    pub fn set_theme(&mut self, t: Theme) {
        self.theme = t;
    }

    pub fn event(&mut self, e: &Event) -> bool {
        match *e {
            Event::Key { key: Key::Escape, .. } if self.menu_hung.is_some() => {
                self.menu_close = self.menu_hung.map(|h| h.id);
                true
            }
            Event::Key { key, mods } => {
                self.typed.push(Typed::Key(key, mods));
                true
            }
            Event::Char { ch } => {
                self.typed.push(Typed::Char(ch));
                true
            }
            Event::Ime(ref i) => {
                self.typed.push(Typed::Ime(i.clone()));
                true
            }
            _ => self.input.feed(e),
        }
    }

    pub fn ime_spot(&self) -> Option<Rect> {
        self.spot
    }

    pub fn focused(&self) -> Option<Id> {
        self.focus.as_ref().map(|f| f.id)
    }

    pub fn menu_open(&self) -> bool {
        self.menu_hung.is_some() && self.menu_close.is_none()
    }

    pub fn want_redraw(&self) -> bool {
        self.redraw
    }

    pub fn set_clipboard(&mut self, c: Box<dyn Clipboard>) {
        self.clipboard = c;
    }

    pub fn begin_frame(&mut self, size: Vec2) {
        self.tree = Tree::new();
        let style = Style { column: true, position: Position::Relative, ..Style::default() };
        self.root = self.tree.new_node(style);
        self.tree.set_name(self.root, "root");
        self.paints.clear();
        self.paints.push(Paint::None);
        self.stack.clear();
        self.stack.push((self.root, Id::ROOT));
        self.keyed.clear();
        self.seen.clear();
        self.order.clear();
        self.redraw = false;
        self.cursor = Cursor::Arrow;
        self.tip_candidate = None;
        self.list = DrawList::default();
        self.size = size;
        self.last_group = None;
        self.lifts.clear();
        self.lift_depth = 0;
        self.menu_begin_frame();
    }

    pub fn set_clock(&mut self, seconds: f64) {
        self.clock = seconds;
    }

    pub fn cursor(&self) -> Cursor {
        self.cursor
    }

    pub fn want_cursor(&mut self, c: Cursor) {
        self.cursor = c;
    }

    pub fn title(&mut self, id: Id, text: &str) {
        if text.is_empty() {
            return;
        }
        if let (Some(r), Some(p)) = (self.hits.get(&id), self.input.pos) {
            if r.contains(p) && !self.covered() {
                self.tip_candidate = Some((id, text.to_string()));
            }
        }
    }

    pub fn wake_in(&self) -> Option<f32> {
        if self.tip_candidate.is_none() || self.tip_hidden {
            return None;
        }
        let left = TIP_DELAY - (self.clock - self.tip_since);
        (left > 0.0).then_some(left as f32)
    }

    pub fn node(&mut self, key: &str, style: Style, children: impl FnOnce(&mut Ui)) -> Id {
        let id = self.key(key);
        self.open(key, id, style, Paint::None);
        children(self);
        self.close();
        id
    }

    pub fn canvas(&mut self, key: &str, style: Style, draw: impl FnOnce(&mut Ui, &Resp) -> Vec<Cmd>) -> Resp {
        let id = self.key(key);
        let resp = self.interact(id, false, Cursor::Arrow);
        let cmds = draw(self, &resp);
        self.open(key, id, style, Paint::Cmds(cmds));
        self.close();
        resp
    }

    pub fn canvas_focus(&mut self, key: &str, style: Style, disabled: bool, draw: impl FnOnce(&mut Ui, &Resp, &CanvasKeys) -> Vec<Cmd>) -> Resp {
        let id = self.key(key);
        let resp = self.interact(id, disabled, Cursor::Arrow);
        let focused = self.focusable(&resp, disabled);
        let mut keys = CanvasKeys { focused, keys: Vec::new() };
        if focused {
            let mut kept = Vec::new();
            for t in std::mem::take(&mut self.typed) {
                match t {
                    Typed::Key(Key::Tab, m) => {
                        self.tab = Some((id, m.shift));
                        kept.push(t);
                    }
                    Typed::Key(k @ (Key::Left | Key::Right | Key::Up | Key::Down | Key::Home | Key::End | Key::Enter | Key::Delete), m) => keys.keys.push((k, m)),
                    other => kept.push(other),
                }
            }
            self.typed = kept;
        }
        let cmds = draw(self, &resp, &keys);
        self.open(key, id, style, Paint::Cmds(cmds));
        self.close();
        resp
    }

    pub fn focus_ring(&self, rect: Rect) -> Cmd {
        Cmd::Frame { rect, width_px: 1.0, color: self.theme.text }
    }

    pub fn hover_area(&mut self, key: &str, style: Style, body: impl FnOnce(&mut Ui, Option<f32>)) -> Id {
        let id = self.key(key);
        let share = match (self.rects.get(&id), self.hits.get(&id), self.input.pos) {
            (Some(r), Some(seen), Some(p)) if r.w > 0.0 && seen.contains(p) && self.active.is_none() && !self.covered() => Some((p.x - r.x) / r.w),
            _ => None,
        };
        self.open(key, id, style, Paint::None);
        body(self, share);
        self.close();
        id
    }

    pub fn hover_box(&mut self, key: &str, style: Style, lit: Color, body: impl FnOnce(&mut Ui)) -> Id {
        let id = self.key(key);
        let over = !self.covered() && matches!((self.hits.get(&id), self.input.pos), (Some(seen), Some(p)) if seen.contains(p));
        let paint = if over { Paint::Box { fill: Some(lit), frame: None } } else { Paint::None };
        self.open(key, id, style, paint);
        body(self);
        self.close();
        id
    }

    pub fn hover_action(&mut self, key: &str, style: Style, lit: Color, body: impl FnOnce(&mut Ui)) -> Resp {
        let id = self.hover_box(key, style, lit, body);
        self.interact(id, false, Cursor::Hand)
    }

    pub fn overlay(&mut self, key: &str, style: Style, children: impl FnOnce(&mut Ui)) -> Id {
        let id = self.key(key);
        let t = self.theme;
        let node = self.open(key, id, style, Paint::Box { fill: Some(t.ground), frame: Some(t.edge) });
        self.lifts.push(node);
        self.lift_depth += 1;
        children(self);
        self.lift_depth -= 1;
        self.close();
        id
    }

    fn covered(&self) -> bool {
        self.lift_depth == 0 && self.input.pos.is_some_and(|p| self.lift_rects.iter().any(|r| r.contains(p)))
    }

    pub fn clock(&self) -> f64 {
        self.clock
    }

    pub fn size(&self) -> Vec2 {
        self.size
    }

    pub fn pointer(&self) -> Option<Vec2> {
        self.input.pos
    }

    pub fn clicks(&self) -> u8 {
        self.input.clicks
    }

    pub fn right_pressed(&self, id: Id) -> Option<Vec2> {
        let p = self.input.right_press?;
        let covered = self.lift_depth == 0 && self.lift_rects.iter().any(|r| r.contains(p));
        (self.hits.get(&id).is_some_and(|r| r.contains(p)) && !covered).then_some(p)
    }

    pub fn take_wheel(&mut self, id: Id) -> Option<(f32, Vec2)> {
        let over = self.hits.get(&id).copied();
        match (self.input.wheel_pos, over) {
            (Some(p), Some(r)) if self.input.wheel != 0.0 && r.contains(p) => {
                let n = self.input.wheel;
                self.input.wheel = 0.0;
                Some((n, p))
            }
            _ => None,
        }
    }

    pub fn rect(&self, id: Id) -> Option<Rect> {
        self.rects.get(&id).copied()
    }

    pub fn end_frame(&mut self) -> &DrawList {
        self.tree.compute(self.root, self.size);
        let mut abs = vec![Rect::default(); self.paints.len()];
        let mut vis = vec![Rect::default(); self.paints.len()];
        let window = Rect::new(0.0, 0.0, self.size.x, self.size.y);
        self.scrolls.clear();
        self.spot = None;
        let mut painter = Painter {
            tree: &self.tree,
            paints: &self.paints,
            list: &mut self.list,
            abs: &mut abs,
            vis: &mut vis,
            scrolls: &mut self.scrolls,
            spot: &mut self.spot,
            lifts: &self.lifts,
            later: Vec::new(),
        };
        painter.node(self.root, Vec2::new(0.0, 0.0), window);
        let later = std::mem::take(&mut painter.later);
        painter.lifts = &[];
        for &(n, origin) in &later {
            let rel = painter.tree.rect(n);
            let snap = |v: f32| v.round() - v;
            painter.node(n, Vec2::new(origin.x + snap(origin.x + rel.x), origin.y + snap(origin.y + rel.y)), window);
        }
        self.lift_rects = later.iter().map(|(n, _)| abs[n.0]).collect();
        if !self.menu_built {
            self.menu_hung = None;
        }
        let seen = &self.seen;
        self.opened.retain(|id| seen.contains(id));
        self.paint_tip();
        self.rects.clear();
        self.hits.clear();
        for &(id, n) in &self.keyed {
            self.rects.insert(id, abs[n.0]);
            self.hits.insert(id, vis[n.0]);
        }
        if self.input.released || self.active.is_some_and(|a| !self.seen.contains(&a)) {
            self.active = None;
        }
        if self.active.is_none() {
            self.grab = None;
        }
        for (id, m) in &self.scrolls {
            if m.overflow != m.gutter {
                observe!(Debug, "scroll {:x}: overflow {}, one more frame", id.0, m.overflow);
                self.redraw = true;
            }
        }
        self.settle_focus();
        self.typed.clear();
        self.lost = None;
        self.input.end_frame();
        &self.list
    }

    fn paint_tip(&mut self) {
        let now = self.tip_candidate.as_ref().map(|c| c.0);
        if now != self.tip_id {
            self.tip_id = now;
            self.tip_since = self.clock;
            self.tip_hidden = false;
        }
        if self.input.pressed {
            self.tip_hidden = true;
        }
        let (Some((_, text)), Some(at)) = (self.tip_candidate.clone(), self.input.pos) else { return };
        if self.tip_hidden || self.clock - self.tip_since < TIP_DELAY {
            return;
        }
        let t = self.theme;
        let look = TextLook::small(Tone::Text);
        let lines = wrap_lines(&text, look, TIP_WRAP);
        use crate::tokens::{FRAME, INSET, INSET_TIGHT};
        let w = lines.iter().map(|l| look.width(l)).fold(0.0, f32::max) + 2.0 * (FRAME + INSET);
        let h = lines.len() as f32 * look.line + 2.0 * (FRAME + INSET_TIGHT);
        let x = at.x.min(self.size.x - w).max(0.0);
        let below = at.y + 20.0;
        let y = if below + h <= self.size.y { below } else { (at.y - h - 4.0).max(0.0) };
        let r = Rect::new(x, y, w, h);
        self.list.fill(r, t.ground);
        self.list.frame(r, 1.0, t.edge);
        for (i, line) in lines.iter().enumerate() {
            draw_line(&mut self.list, line, look, t.text, x + FRAME + INSET, y + FRAME + INSET_TIGHT + i as f32 * look.line + half_leading(look));
        }
    }

    fn settle_focus(&mut self) {
        if let Some((from, back)) = self.tab.take() {
            let n = self.order.len();
            match self.order.iter().position(|&i| i == from) {
                Some(at) if n > 0 => {
                    let to = self.order[if back { (at + n - 1) % n } else { (at + 1) % n }];
                    observe!(Debug, "tab {} from {:x} to {:x}", if back { "back" } else { "forward" }, from.0, to.0);
                    self.focus = Some(Focus { id: to, state: None, select_all: true });
                    self.redraw = true;
                }
                _ => observe!(Warn, "tab from {:x} found no field to go to", from.0),
            }
        } else if let Some(f) = &self.focus {
            if !self.order.contains(&f.id) {
                observe!(Debug, "focus lost: {:x} was not built this frame", f.id.0);
                self.focus = None;
            }
        }
    }

    pub fn dump(&self) -> String {
        self.tree.dump(self.root)
    }


    pub(crate) fn add(&mut self, name: &str, style: Style, paint: Paint) -> NodeId {
        let n = self.tree.new_node(style);
        self.tree.set_name(n, name);
        self.paints.push(paint);
        debug_assert_eq!(n.0 + 1, self.paints.len());
        let parent = self.stack.last().expect("the root is always open").0;
        self.tree.append(parent, n);
        n
    }

    pub(crate) fn open(&mut self, name: &str, id: Id, style: Style, paint: Paint) -> NodeId {
        let n = self.add(name, style, paint);
        self.keyed.push((id, n));
        self.stack.push((n, id));
        n
    }

    pub(crate) fn restyle(&mut self, n: NodeId, style: Style) {
        *self.tree.style_mut(n) = style;
    }

    pub(crate) fn set_paint(&mut self, n: NodeId, paint: Paint) {
        self.paints[n.0] = paint;
    }

    pub(crate) fn close(&mut self) {
        self.stack.pop();
    }

    pub(crate) fn add_keyed_leaf(&mut self, name: &str, id: Id, style: Style, paint: Paint, measured: Measured) -> NodeId {
        let n = self.add(name, style, paint);
        self.keyed.push((id, n));
        self.tree.set_leaf(n, Box::new(move |_: Avail| measured));
        n
    }

    pub(crate) fn add_text(&mut self, text: &str, look: TextLook, color: Color, underline: bool, style: Style) -> NodeId {
        self.add_text_with(text, look, color, underline, false, Cut::None, style)
    }

    pub(crate) fn add_text_struck(&mut self, text: &str, look: TextLook, color: Color, strike: bool, style: Style) -> NodeId {
        self.add_text_with(text, look, color, false, strike, Cut::None, style)
    }

    pub(crate) fn add_ellipsis(&mut self, text: &str, look: TextLook, color: Color, underline: bool) -> NodeId {
        let style = Style { min_w: Dim::Px(0.0), ..Style::default() };
        self.add_text_with(text, look, color, underline, false, Cut::End, style)
    }

    pub(crate) fn add_ellipsis_start(&mut self, text: &str, look: TextLook, color: Color) -> NodeId {
        let style = Style { min_w: Dim::Px(0.0), ..Style::default() };
        self.add_text_with(text, look, color, false, false, Cut::Start, style)
    }

    fn add_text_with(&mut self, text: &str, look: TextLook, color: Color, underline: bool, strike: bool, cut: Cut, style: Style) -> NodeId {
        let owned = text.to_string();
        let width = look.width(text);
        let n = self.add("text", style, Paint::Text { text: owned, look, color, underline, strike, cut, wrap: false });
        let measured = Measured { size: Vec2::new(width, look.line), baseline: baseline(look) };
        self.tree.set_leaf(n, Box::new(move |_: Avail| measured));
        n
    }

    pub(crate) fn add_paragraph(&mut self, text: &str, look: TextLook, color: Color, style: Style) -> NodeId {
        let owned = text.to_string();
        let n = self.add("paragraph", style, Paint::Text { text: owned.clone(), look, color, underline: false, strike: false, cut: Cut::None, wrap: true });
        let base = baseline(look);
        self.tree.set_leaf(
            n,
            Box::new(move |a: Avail| {
                let words: Vec<&str> = owned.split_whitespace().collect();
                if words.is_empty() {
                    return Measured::default();
                }
                let size = match a.w {
                    Some(w) if w == 0.0 => {
                        let widest = words.iter().map(|x| look.width(x)).fold(0.0, f32::max);
                        Vec2::new(widest, words.len() as f32 * look.line)
                    }
                    Some(w) => {
                        let lines = wrap_lines(&owned, look, w);
                        let widest = lines.iter().map(|l| look.width(l)).fold(0.0, f32::max);
                        Vec2::new(widest, lines.len() as f32 * look.line)
                    }
                    None => Vec2::new(look.width(&words.join(" ")), look.line),
                };
                Measured { size, baseline: base }
            }),
        );
        n
    }

    pub(crate) fn add_flow(&mut self, lead: &str, lead_color: Color, gap: f32, text: &str, look: TextLook, color: Color, style: Style) -> NodeId {
        let paint = Paint::Flow { lead: lead.to_string(), lead_color, gap, text: text.to_string(), look, color };
        let n = self.add("flow", style, paint);
        let (lead, text) = (lead.to_string(), text.to_string());
        let base = baseline(look);
        self.tree.set_leaf(
            n,
            Box::new(move |a: Avail| {
                let lead_w = look.width(&lead) + gap;
                let size = match a.w {
                    Some(w) if w == 0.0 => {
                        let widest = text.split_whitespace().map(|x| look.width(x)).fold(lead_w, f32::max);
                        Vec2::new(widest, look.line)
                    }
                    Some(w) => {
                        let lines = wrap_lines_after(&text, look, w, lead_w);
                        let widest = lines.iter().enumerate().map(|(i, l)| look.width(l) + if i == 0 { lead_w } else { 0.0 }).fold(lead_w, f32::max);
                        Vec2::new(widest, lines.len().max(1) as f32 * look.line)
                    }
                    None => Vec2::new(lead_w + look.width(&text.split_whitespace().collect::<Vec<_>>().join(" ")), look.line),
                };
                Measured { size, baseline: base }
            }),
        );
        n
    }

    pub(crate) fn tone_color(&self, tone: Tone) -> Color {
        match tone {
            Tone::Text => self.theme.text,
            Tone::Muted => self.theme.muted,
            Tone::Warn => self.theme.warn,
        }
    }

    pub fn peek_key(&self, key: &str) -> Id {
        self.stack.last().expect("the root is always open").1.child(key)
    }

    pub(crate) fn key(&mut self, key: &str) -> Id {
        let id = self.stack.last().expect("the root is always open").1.child(key);
        if !self.seen.insert(id) {
            observe!(Warn, "id '{key}' used twice in one frame: the second one shares the first one's input");
        }
        id
    }

    pub(crate) fn interact(&mut self, id: Id, disabled: bool, cursor: Cursor) -> Resp {
        let rect = self.rects.get(&id).copied();
        let reach = self.hits.get(&id).copied();
        let over = !disabled && !self.covered() && matches!((reach, self.input.pos), (Some(r), Some(p)) if r.contains(p));
        let pressed = over && self.input.pressed && self.active.is_none();
        if pressed {
            self.active = Some(id);
        }
        let is_active = self.active == Some(id);
        let clicked = is_active && self.input.released && over;
        let held = is_active && self.input.down;
        let hovered = over && (!self.input.down || is_active);
        if clicked {
            observe!(Debug, "click {:x}", id.0);
        }
        if cursor != Cursor::Arrow && !disabled && (hovered || held) {
            self.cursor = cursor;
        }
        Resp { id, rect, hovered, held, clicked, pressed }
    }
}

pub(crate) fn draw_line(list: &mut DrawList, s: &str, look: TextLook, color: Color, x: f32, y: f32) {
    if look.tracking == 0.0 {
        list.text_weighted(Vec2::new(x, y), s, look.size, color, look.weight);
    } else {
        let mut buf = [0u8; 4];
        for (i, ch) in s.chars().enumerate() {
            list.text_weighted(Vec2::new(x + i as f32 * look.step(), y), &*ch.encode_utf8(&mut buf), look.size, color, look.weight);
        }
    }
}

struct Painter<'a> {
    tree: &'a Tree,
    paints: &'a [Paint],
    list: &'a mut DrawList,
    abs: &'a mut [Rect],
    vis: &'a mut [Rect],
    scrolls: &'a mut HashMap<Id, ScrollMetrics>,
    spot: &'a mut Option<Rect>,
    lifts: &'a [NodeId],
    later: Vec<(NodeId, Vec2)>,
}

impl Painter<'_> {
    fn node(&mut self, n: NodeId, origin: Vec2, clip: Rect) {
        let rel = self.tree.rect(n);
        let r = Rect::new(origin.x + rel.x, origin.y + rel.y, rel.w, rel.h);
        self.abs[n.0] = r;
        self.vis[n.0] = r.intersect(&clip);
        let clips = self.tree.style(n).overflow != Overflow::Visible;
        let child_clip = if clips { r.intersect(&clip) } else { clip };
        if clips {
            self.list.push_clip(r);
        }
        let paints = self.paints;
        let mut kid_origin = Vec2::new(r.x, r.y);
        let mut scrolled = None;
        match &paints[n.0] {
            Paint::None => {}
            Paint::Scroll(s) => {
                let content_h = self.tree.content_size(n).y;
                let max = (content_h - r.h).max(0.0);
                let off = s.y.clamp(0.0, max);
                kid_origin.y -= off;
                scrolled = Some((s, content_h, max, off));
            }
            Paint::Box { fill, frame } => {
                if let Some(c) = fill {
                    self.list.fill(r, *c);
                }
                if let Some(c) = frame {
                    self.list.frame(r, 1.0, *c);
                }
            }
            Paint::Running { frame, bar, share } => {
                self.list.frame(r, 1.0, *frame);
                self.list.fill(Rect::new(r.x + 1.0, r.y + 1.0, share.clamp(0.0, 1.0) * (r.w - 2.0), r.h - 2.0), *bar);
            }
            Paint::Field(f) => {
                if let Some(s) = paint_field(self.list, f, r, self.tree.style(n).pad) {
                    *self.spot = Some(s);
                }
            }
            Paint::Cmds(cmds) => {
                let d = Vec2::new(r.x, r.y);
                self.list.cmds.extend(cmds.iter().map(|c| c.translated(d)));
            }
            Paint::Chevron { color, up } => {
                const ROWS: [&[(f32, f32)]; 5] = [&[(0.0, 2.0), (6.0, 8.0)], &[(0.0, 3.0), (5.0, 8.0)], &[(1.0, 7.0)], &[(2.0, 6.0)], &[(3.0, 5.0)]];
                let top = r.y.floor();
                for (i, row) in ROWS.iter().enumerate() {
                    let y = if *up { ROWS.len() - 1 - i } else { i };
                    for &(a, b) in *row {
                        self.list.fill(Rect::new(r.x + a, top + y as f32, b - a, 1.0), *color);
                    }
                }
            }
            Paint::Flow { lead, lead_color, gap, text, look, color } => {
                let lead_w = look.width(lead) + gap;
                let top = r.y + half_leading(*look);
                draw_line(self.list, lead, *look, *lead_color, r.x, top);
                for (i, line) in wrap_lines_after(text, *look, r.w, lead_w).iter().enumerate() {
                    let x = if i == 0 { r.x + lead_w } else { r.x };
                    draw_line(self.list, line, *look, *color, x, top + i as f32 * look.line);
                }
            }
            Paint::Text { text, look, color, underline, strike, cut, wrap } => {
                if *wrap {
                    for (i, line) in wrap_lines(text, *look, r.w).iter().enumerate() {
                        let y = r.y + i as f32 * look.line + half_leading(*look);
                        draw_line(self.list, line, *look, *color, r.x, y);
                    }
                } else {
                    let y = r.y + half_leading(*look);
                    let drawn = match cut {
                        Cut::None => text.clone(),
                        Cut::End => ellipsize(text, *look, r.w),
                        Cut::Start => ellipsize_start(text, *look, r.w),
                    };
                    let cut = *cut != Cut::None && drawn == "\u{2026}" && r.w < look.step();
                    if cut {
                        self.list.push_clip(r);
                    }
                    draw_line(self.list, &drawn, *look, *color, r.x, y);
                    if cut {
                        self.list.pop_clip();
                    }
                    if *underline {
                        let w = look.width(&drawn).min(r.w);
                        self.list.fill(Rect::new(r.x, r.y + baseline(*look) + 3.0, w, 1.0), *color);
                    }
                    if *strike {
                        let w = look.width(&drawn).min(r.w);
                        let y = r.y + baseline(*look) - (0.3 * look.size).round();
                        self.list.fill(Rect::new(r.x, y, w, 1.0), *color);
                    }
                }
            }
        }
        let tree = self.tree;
        let kids = tree.children(n);
        let flow = |c: &&NodeId| tree.style(**c).position == Position::Static;
        for &c in kids.iter().filter(flow).chain(kids.iter().filter(|c| !flow(c))) {
            if self.lifts.contains(&c) {
                let seen = self.vis[n.0];
                if seen.w > 0.0 && seen.h > 0.0 {
                    self.later.push((c, kid_origin));
                }
            } else {
                self.node(c, kid_origin, child_clip);
            }
        }
        if let Some((s, content_h, max, off)) = scrolled {
            let overflow = content_h > r.h + 0.5;

            for i in 0..s.fade as usize {
                let band = Rect::new(r.x, r.y + r.h - s.fade + i as f32, r.w, 1.0);
                self.list.fill(band, s.ground.with_alpha((i as f32 + 0.5) / s.fade));
            }
            if overflow {
                let hue = |hot| if s.hot == hot { s.text } else { s.muted };
                self.list.fill(track_rect(r), s.line);
                self.list.fill(thumb_rect(r, content_h, max, off), hue(BarHot::Thumb));
                let (up, down) = arrow_rects(r);
                let (show_up, show_down) = arrows_shown(max, off);
                if show_up {
                    self.list.polyline(chevron(up, ArrowDir::Up), 1.0, hue(BarHot::Up));
                }
                if show_down {
                    self.list.polyline(chevron(down, ArrowDir::Down), 1.0, hue(BarHot::Down));
                }
            }
            self.scrolls.insert(
                s.id,
                ScrollMetrics { visible: self.vis[n.0], view: r, content_h, max, off, overflow, gutter: s.gutter },
            );
        }
        if clips {
            self.list.pop_clip();
        }
    }
}
