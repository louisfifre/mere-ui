
use mere_app::{Cursor, Key};
use mere_math::Rect;
use mere_layout::{Dim, Edges, Insets, Margin, Position, Side, Style};

use crate::field::{Focus, Typed};
use crate::id::Id;
use crate::line::LineLook;
use crate::split::SplitState;
use crate::tab::{TabLook, TabOpts};
use crate::widgets::ActionLook;
use crate::tokens::{CONTROL_COMPACT, FRAME, GAP_TIGHT, INSET_TIGHT};
use crate::ui::{Paint, Resp, Ui};

#[derive(Copy, Clone, Debug)]
pub enum Trigger<'a> {
    Line(&'a str),
    Tab(&'a str),
    Split { word: &'a str, look: ActionLook, word_disabled: bool },
}

#[derive(Copy, Clone, Debug, Default)]
pub struct MenuOpts {
    pub up: bool,
    pub disabled: bool,
    pub height: Option<f32>,
    pub start: Option<usize>,
    pub over: Option<Rect>,
}

#[derive(Copy, Clone, Debug)]
pub struct MenuResp {
    pub line: Resp,
    pub list: Option<Id>,
    pub open: bool,
    pub opened: bool,
    pub closed: bool,
    pub enter: bool,
    pub word: Option<Resp>,
}

#[derive(Copy, Clone, Debug)]
pub(crate) struct Hung {
    pub id: Id,
    pub list: Id,
    pub line: Id,
}

#[derive(Copy, Clone, Default)]
pub(crate) struct Keys {
    pub space: bool,
    pub step: i32,
}

impl Ui {
    pub(crate) fn has_focus(&self, id: Id) -> bool {
        self.focus.as_ref().is_some_and(|f| f.id == id)
    }

    pub(crate) fn give_focus(&mut self, id: Id) {
        if !self.has_focus(id) {
            self.lost = self.focus.replace(Focus { id, state: None, select_all: false });
        }
    }

    pub(crate) fn focusable(&mut self, resp: &Resp, disabled: bool) -> bool {
        let id = resp.id;
        if disabled {
            if self.has_focus(id) {
                self.focus = None;
            }
            return false;
        }
        self.order.push(id);
        if resp.pressed {
            self.give_focus(id);
        } else if self.input.pressed && self.has_focus(id) {
            self.focus = None;
        }
        if let Some(rows) = &mut self.menu_rows {
            rows.push(id);
            if self.menu_first == Some(rows.len() - 1) {
                self.menu_first = None;
                self.give_focus(id);
            }
        }
        self.has_focus(id)
    }

    pub(crate) fn focus_keys(&mut self, id: Id) -> Keys {
        let mut keys = Keys::default();
        for t in &self.typed {
            match t {
                Typed::Key(Key::Tab, m) => self.tab = Some((id, m.shift)),
                Typed::Key(Key::Up, _) => keys.step = -1,
                Typed::Key(Key::Down, _) => keys.step = 1,
                Typed::Char(' ') => keys.space = true,
                _ => {}
            }
        }
        self.typed.retain(|t| !matches!(t, Typed::Char(' ') | Typed::Key(Key::Up | Key::Down, _)));
        keys
    }

    fn enter_typed(&self) -> bool {
        self.typed.iter().any(|t| matches!(t, Typed::Key(Key::Enter, _)))
    }

    pub(crate) fn row_keys(&mut self, id: Id, focused: bool) -> bool {
        let keys = if focused { self.focus_keys(id) } else { Keys::default() };
        if keys.step != 0 {
            self.menu_step = Some((id, keys.step));
        }
        keys.space
    }

    pub fn menu(&mut self, key: &str, trigger: Trigger, open: &mut bool, opts: MenuOpts, rows: impl FnOnce(&mut Ui)) -> MenuResp {
        let id = self.key(key);
        let (mut opened, mut closed) = (false, false);
        if self.menu_close == Some(id) {
            self.menu_close = None;
            if *open {
                *open = false;
                closed = true;
            }
        }
        if !*open && !closed && self.menu_hung.is_some_and(|h| h.id == id) {
            closed = true;
        }
        let tab = matches!(trigger, Trigger::Tab(_));
        let split = matches!(trigger, Trigger::Split { .. });
        let wrap = if tab {
            Style { position: Position::Relative, margin: Margin { left: Side::Px(-FRAME), ..Margin::default() }, ..Style::default() }
        } else {
            Style { column: true, w: Dim::Pct(100.0), min_w: Dim::Px(0.0), position: Position::Relative, ..Style::default() }
        };
        self.open(key, id, wrap, Paint::None);
        let mut word = None;
        if let Trigger::Split { look, word_disabled, .. } = trigger {
            let wid = self.key("word");
            let cursor = if matches!(look, ActionLook::Running { .. }) { Cursor::Arrow } else { Cursor::Hand };
            let mut r = self.interact(wid, word_disabled, cursor);
            if self.focusable(&r, word_disabled) {
                let keys = self.focus_keys(wid);
                r.clicked |= keys.space || self.enter_typed();
            }
            word = Some(r);
        }
        let lid = self.key("line");
        let resp = self.interact(lid, opts.disabled, Cursor::Hand);
        let focused = self.focusable(&resp, opts.disabled);
        let keys = if focused { self.focus_keys(lid) } else { Keys::default() };
        let mut into = None;
        let enter_open = split && focused && !*open && self.enter_typed();
        if opts.disabled {
            closed |= std::mem::replace(open, false);
        } else if word.is_some_and(|w| w.clicked) && *open {
            *open = false;
            closed = true;
        } else if resp.clicked || keys.space || enter_open {
            *open = !*open;
            if *open {
                opened = true;
            } else {
                closed = true;
            }
        } else if keys.step != 0 {
            if !*open {
                *open = true;
                opened = true;
            }
            into = Some(keys.step);
        }
        let in_list = self.focus.as_ref().is_none_or(|f| self.menu_last_rows.contains(&f.id));
        if closed && !opts.disabled && in_list {
            self.give_focus(lid);
        }
        let has = self.has_focus(lid);
        match trigger {
            Trigger::Split { word: text, look, word_disabled } => {
                let w = word.expect("a split has its word");
                let state = SplitState { word_lit: w.hovered || w.held, chevron_lit: resp.hovered || resp.held, word_focus: self.has_focus(w.id), chevron_focus: has };
                self.split_parts(w.id, lid, text, look, word_disabled, opts.disabled, opts.up, state);
            }
            Trigger::Line(text) => {
                let look = LineLook { height: opts.height.unwrap_or(CONTROL_COMPACT), disabled: opts.disabled, focused: has, up: opts.up };
                self.menu_line("line", lid, text, look);
            }
            Trigger::Tab(word) => {
                let lit = resp.hovered || resp.held;
                let (_, color) = self.tab_box("line", lid, lit, word, TabLook::Strip, TabOpts { pressed: *open, disabled: opts.disabled }, Margin::default());
                self.add_chevron(false, color, opts.up);
                self.close();
            }
        }

        let mut list = None;
        let mut mine = Vec::new();
        if *open {
            let zero = Dim::Px(0.0);
            let mut inset = Insets { left: zero, right: zero, ..Insets::default() };
            if tab {
                inset = Insets { left: zero, right: Dim::Auto, ..Insets::default() };
            }
            let mut margin = Margin::default();
            if opts.up {
                inset.bottom = Dim::Pct(100.0);
                margin.bottom = Side::Px(GAP_TIGHT);
            } else {
                inset.top = Dim::Pct(100.0);
                margin.top = Side::Px(GAP_TIGHT);
            }
            let style = Style { position: Position::Absolute, inset, margin, column: true, pad: Edges::vh(FRAME + INSET_TIGHT, FRAME), ..Style::default() };
            let mut style = style;
            if let (Some(over), Some(wrap), false) = (opts.over, self.rect(id), tab) {
                style.inset.left = Dim::Px((over.x - wrap.x).round());
                style.inset.right = Dim::Auto;
                style.w = Dim::Px(over.w.round());
            }
            self.menu_rows = Some(Vec::new());
            self.menu_first = match into {
                Some(1) => Some(0),
                Some(_) => None,
                None => opened.then_some(opts.start.unwrap_or(0)),
            };
            self.menu_step = None;
            self.menu_want = 0.0;
            let list_id = self.overlay("list", style, rows);
            if tab {
                let line = resp.rect.unwrap_or_default();
                let width = (self.menu_want + 2.0 * FRAME).max(line.w).ceil();
                let left = (self.size().x - line.x - width).min(0.0).max(-line.x);
                let node = *self.lifts.last().expect("the list was just built");
                let s = self.tree.style_mut(node);
                s.w = Dim::Px(width);
                s.inset.left = Dim::Px(left);
            }
            mine = self.menu_rows.take().unwrap_or_default();
            self.menu_last_rows.clone_from(&mine);
            self.menu_first = None;
            let to = match (into, self.menu_step.take()) {
                (Some(-1), _) => mine.last().copied(),
                (_, Some((from, step))) => mine.iter().position(|&r| r == from).and_then(|at| mine.get((at as i64 + step as i64).max(0) as usize)).copied(),
                _ => None,
            };
            if let Some(to) = to.filter(|&to| !self.has_focus(to)) {
                self.give_focus(to);
                self.redraw = true;
            }
            self.menu_hung = Some(Hung { id, list: list_id, line: if split { id } else { lid } });
            self.menu_built = true;
            list = Some(list_id);
        }
        self.close();
        let ours = self.focus.as_ref().is_some_and(|f| f.id == lid || mine.contains(&f.id));
        let enter = ours && self.enter_typed();
        MenuResp { line: resp, list, open: *open, opened, closed, enter, word }
    }

    pub(crate) fn menu_begin_frame(&mut self) {
        self.menu_built = false;
        let Some(h) = self.menu_hung else { return };
        let Some(p) = self.input.press_pos.filter(|_| self.input.pressed) else { return };
        let inside = |id| self.rect(id).is_some_and(|r: Rect| r.contains(p));
        if inside(h.list) || inside(h.line) {
            return;
        }
        self.menu_close = Some(h.id);
        self.input.pressed = false;
        self.input.press_pos = None;
    }
}
