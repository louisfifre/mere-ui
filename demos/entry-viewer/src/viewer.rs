//! The viewer as an application of the kit, laid out as the world preview of Outpost Tools: its own bar at the top
//! (the panel's button, the view switches and the window buttons, in place of the system's title bar), the panel at
//! the left (its sections folds, the preset and every setting of the core's table a value row whose sentence is its
//! help, resized by its grip and put away by its button), and the stage, which shows the entry pixel for pixel under
//! a transport bar that floats over its bottom.
//!
//! In the window the entry is solved on a thread of its own, so that a setting dragged at 4K does not stop the
//! window (a solve takes 50 to 300 ms there); a picture solves it in place, so that it shows the settings it was given.
//!
//! The Ui and the state are two fields so that the Ui can build with the state borrowed mutably.

use crate::model::{Model, View, ViewKind, desktop_view, screen_point, view_geometry};
use crate::text;
use mere_app::{App, Clipboard, Cursor, Event, Gfx, Hit, WindowRequest};
use mere_draw::{Dissolve, DissolveView, DrawList, ImageId, TimesId};
use mere_layout::{Align, Dim, Edges, Insets, Justify, Position, Style};
use mere_log::observe;
use mere_math::{Rect, Vec2};
use mere_ui::tokens::{BAR, CONTROL_COMPACT, GAP, GAP_WIDE, INSET_TIGHT};
use mere_ui::{
    ActionLook, CurveEdit, GUTTER, HELP_MARK_W, HelpText, IconLook, IconOpts, Id, NumberSpec, Part, SelectOpts, StagePlan, TextLook, Theme, Tone,
    Ui, ValueResp, ValueRow, WindowWords, chrome_hit, chrome_icons, curve_edit, help_anchor, slider,
};
use saver::{Desktop, stand_in};
use screensaver::Entry;
use screensaver::Params;
use screensaver::params::{ENTRY_SETTINGS, Kind, Setting};
use screensaver::variants::ENTRY_VARIANTS;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

/// The left panel's first width, in logical px; a double press on its grip gives it back.
pub const PANEL_W: f32 = 440.0;
/// The narrowest a drag makes the panel: a label still has room beside the note and the control.
pub const PANEL_MIN: f32 = 340.0;
/// The narrowest a drag of the panel leaves the stage.
const STAGE_MIN: f32 = 480.0;
/// The window's least size: the panel at its least, the stage at its least and the transport bar on one line.
pub const MIN_SIZE: (f32, f32) = (PANEL_MIN + STAGE_MIN + 3.0 * GAP_WIDE, 600.0);
/// The time slider's width.
const TIME_SLIDER_W: f32 = 260.0;
/// The control column of every value row: a setting's slider takes it whole, a curve's square fits in it.
const CONTROL_W: f32 = 180.0;
const CURVE_SIDE: f32 = 160.0;
/// The open help past the settings' indices: the preset's.
pub const PRESET_HELP: usize = ENTRY_SETTINGS.len();
/// The time slider's step, in seconds.
const TIME_STEP: f64 = 0.05;
/// A frame after a stall (a window being dragged) moves the clock by at most this, so that the entry does not jump.
const MAX_STEP: f64 = 0.25;

/// A parameter's value as it is written: an `f32` read back as an `f64` carries digits it never had.
fn exact(x: f32) -> f64 {
    format!("{x}").parse().unwrap_or(x as f64)
}

/// Digits after the point of a step as it is written.
fn decimals(step: f32) -> usize {
    format!("{step}").split_once('.').map_or(0, |(_, d)| d.len())
}

/// What an entry is solved for.
type Ask = (u64, Params, (u32, u32));

/// The thread that solves the entry while the window goes on: one ask in flight at a time, the latest settings asked
/// as soon as it is back, so that a drag gives the newest entry the thread can make and never queues stale ones.
struct Solver {
    ask: Sender<Ask>,
    back: Receiver<Entry>,
    asked: Ask,
    pending: bool,
    /// The entry on show.
    shown: Entry,
}

impl Solver {
    /// Solves the first entry here, then hands the model, its spread kept, to the thread.
    fn start(model: &mut Model) -> Solver {
        let shown = model.build();
        let asked = (model.seed, model.params.clone(), model.screen);
        let (ask, asks) = channel::<Ask>();
        let (give, back) = channel::<Entry>();
        let mut m = model.clone();
        std::thread::spawn(move || {
            while let Ok(mut a) = asks.recv() {
                while let Ok(newer) = asks.try_recv() {
                    a = newer;
                }
                (m.seed, m.params, m.screen) = a;
                let started = Instant::now();
                let e = m.build();
                observe!(Debug, "entry rebuilt in {:.1} ms", started.elapsed().as_secs_f64() * 1e3);
                if give.send(e).is_err() {
                    break;
                }
            }
        });
        Solver { ask, back, asked, pending: false, shown }
    }

    /// Takes the entry the thread finished, and asks for the model's settings when they are not the ones on show or
    /// asked; true when a new entry is to be shown.
    fn poll(&mut self, model: &Model) -> bool {
        let mut changed = false;
        if let Ok(e) = self.back.try_recv() {
            self.shown = e;
            self.pending = false;
            changed = true;
        }
        let want = (model.seed, model.params.clone(), model.screen);
        if !self.pending && want != self.asked {
            self.pending = self.ask.send(want.clone()).is_ok();
            self.asked = want;
        }
        changed
    }
}

/// Everything but the Ui.
struct State {
    model: Model,
    /// In the window: the thread that solves the entry. None for a picture, which solves it in place.
    solver: Option<Solver>,
    live: bool,
    /// The entry's time, in seconds.
    t: f64,
    playing: bool,
    last: Instant,
    born: Instant,
    dark_desktop: bool,
    kind: ViewKind,
    panel_y: f32,
    panel_open: bool,
    /// The panel's width as a hand left it.
    panel_w: f32,
    /// The press on the grip being dragged: where the pointer was and the panel's width then.
    grip: Option<(f32, f32)>,
    /// What a value row is wide this frame: the panel less the scrollbar's gutter.
    row_w: f32,
    /// One editor state per setting of the table, used by the curves.
    curves: Vec<CurveEdit>,
    /// The setting whose help is open (`PRESET_HELP` for the preset's).
    help: Option<usize>,
    seed_help: bool,
    /// Each fold of the panel open: presets, settings.
    folds: [bool; 2],
    /// The preset's select and whether its list was open, so that Space is left to them while they have the keyboard.
    select: Id,
    select_open: bool,
    view_id: Id,
    transport: Id,
    /// The bar, and what in it a press must not take for a drag of the window.
    bar: Id,
    bar_buttons: Vec<Id>,
    maximized: bool,
    request: Option<WindowRequest>,
    clipboard: Option<Box<dyn Clipboard>>,
    /// The settings were just copied: the line under the stage says so until the next press.
    copied: bool,
    view: Option<View>,
    full: Option<(bool, Vec<u8>)>,
    uploaded: Option<(View, bool, (u32, u32))>,
    size: (u32, u32),
    scale: f32,
    full_screen: bool,
    /// A frame has been built: the first one has no measure of the panel to scroll by.
    settled: bool,
    /// Where the panel was asked to start: kept apart because the builds of the first frame clamp `panel_y` to a
    /// reach that the next build, with the gutter's narrower text, makes longer.
    scroll_request: f32,
}

impl State {
    /// The entry on show: the thread's last one in the window, the model's own for a picture.
    fn entry(&mut self) -> &Entry {
        match &self.solver {
            Some(s) => &s.shown,
            None => self.model.entry(),
        }
    }

    fn end(&mut self) -> f64 {
        self.entry().end()
    }

    fn choose_preset(&mut self, i: usize) {
        self.model.choose_preset(i);
        observe!(Info, "preset {}", ENTRY_VARIANTS[i].name);
    }

    fn next_seed(&mut self) {
        self.model.seed = self.model.seed.wrapping_add(1);
        observe!(Info, "seed {}: replay with --seed {}", self.model.seed, self.model.seed);
    }

    fn replay(&mut self) {
        self.t = 0.0;
        self.playing = true;
    }

    /// Play or pause; played from the end it starts again, since there is nothing left to see.
    fn toggle_play(&mut self) {
        if !self.playing && self.t >= self.end() {
            self.t = 0.0;
        }
        self.playing = !self.playing;
    }

    /// Whole to real grain, centred on `centre` (the screen's middle when None), and back.
    fn toggle_grain(&mut self, centre: Option<(u32, u32)>) {
        self.kind = match self.kind {
            ViewKind::Whole => ViewKind::Grain { centre: centre.unwrap_or((self.model.screen.0 / 2, self.model.screen.1 / 2)) },
            ViewKind::Grain { .. } => ViewKind::Whole,
        };
    }

    fn caption(&self, view: &View) -> String {
        let (w, h) = self.model.screen;
        match self.kind {
            ViewKind::Whole => text::whole_caption(w, h, view.stride),
            ViewKind::Grain { .. } => text::grain_caption(view.origin[0], view.origin[1], w, h),
        }
    }

    /// This executable with the settings of the entry on show, full screen over the desktop; not waited for.
    fn play_full_screen(&self) {
        let args = self.model.play_args();
        let exe = match std::env::current_exe() {
            Ok(e) => e,
            Err(e) => {
                observe!(Error, "cannot find this program: {e}");
                return;
            }
        };
        observe!(Info, "play full screen: {} {}", exe.display(), args.join(" "));
        if let Err(e) = std::process::Command::new(&exe).args(&args).spawn() {
            observe!(Error, "cannot start {}: {e}", exe.display());
        }
    }

    /// The line that starts the viewer on these settings, to the clipboard and to the log.
    fn copy_settings(&mut self) {
        let line = self.model.command_line();
        observe!(Info, "settings: {line}");
        if let Some(c) = self.clipboard.as_mut() {
            c.set(&line);
        }
        self.copied = true;
    }

    fn key_char(&mut self, ui: &Ui, ch: char) {
        match ch {
            '1'..='6' => {
                let i = ch as usize - '1' as usize;
                if i < ENTRY_VARIANTS.len() {
                    self.choose_preset(i);
                }
            }
            'r' | 'R' => self.replay(),
            ' ' => {
                // The preset's select takes Space itself while it has the keyboard; a slider or a curve never reads it.
                if !self.select_open && ui.focused() != Some(self.select) {
                    self.toggle_play();
                }
            }
            'n' | 'N' => self.next_seed(),
            'd' | 'D' => self.dark_desktop = !self.dark_desktop,
            'g' | 'G' => self.toggle_grain(None),
            'c' | 'C' => self.copy_settings(),
            _ => {}
        }
    }
}

pub struct Viewer {
    ui: Ui,
    s: State,
}

impl Viewer {
    pub fn new(model: Model, theme: Theme) -> Viewer {
        let now = Instant::now();
        Viewer {
            ui: Ui::new(theme),
            s: State {
                model,
                solver: None,
                live: false,
                t: 0.0,
                playing: true,
                last: now,
                born: now,
                dark_desktop: false,
                kind: ViewKind::Whole,
                panel_y: 0.0,
                panel_open: true,
                panel_w: PANEL_W,
                grip: None,
                row_w: PANEL_W - GUTTER,
                curves: vec![CurveEdit::default(); ENTRY_SETTINGS.len()],
                help: None,
                seed_help: false,
                folds: [true; 2],
                select: Id::ROOT,
                select_open: false,
                view_id: Id::ROOT,
                transport: Id::ROOT,
                bar: Id::ROOT,
                bar_buttons: Vec::new(),
                maximized: false,
                request: None,
                clipboard: None,
                copied: false,
                view: None,
                full: None,
                uploaded: None,
                size: (0, 0),
                scale: 1.0,
                full_screen: false,
                settled: false,
                scroll_request: 0.0,
            },
        }
    }

    /// For the window: the entry is solved on a thread of its own from `start` on, and the settings go to `clipboard`.
    pub fn live(mut self, clipboard: Box<dyn Clipboard>) -> Viewer {
        self.s.live = true;
        self.s.clipboard = Some(clipboard);
        self
    }

    /// Holds the clock at `t` seconds, paused: for a picture.
    pub fn at(mut self, t: f64) -> Viewer {
        self.s.t = t;
        self.s.playing = false;
        self
    }

    pub fn dark_desktop(mut self, dark: bool) -> Viewer {
        self.s.dark_desktop = dark;
        self
    }

    pub fn view_kind(mut self, kind: ViewKind) -> Viewer {
        self.s.kind = kind;
        self
    }

    /// The panel shown or put away.
    pub fn panel_open(mut self, open: bool) -> Viewer {
        self.s.panel_open = open;
        self
    }

    /// Opens the help of the setting `name` (a curve by its prefix), the preset's for "preset" or the seed's for
    /// "seed": for a picture of it.
    pub fn help_open(mut self, name: &str) -> Result<Viewer, String> {
        match name {
            "preset" => self.s.help = Some(PRESET_HELP),
            "seed" => self.s.seed_help = true,
            _ => self.s.help = Some(ENTRY_SETTINGS.iter().position(|s| s.name == name).ok_or_else(|| format!("no setting named {name}"))?),
        }
        Ok(self)
    }

    /// Scrolls the panel by `px` (kept within the panel once it is measured): for a picture of its end.
    pub fn panel_scrolled(mut self, px: f32) -> Viewer {
        self.s.panel_y = px;
        self.s.scroll_request = px;
        self
    }

    /// Where and how the screen was drawn in the last frame.
    pub fn last_view(&self) -> Option<View> {
        self.s.view
    }

    /// The transport bar's rectangle in the last frame, in device pixels: what of the stage it covers.
    pub fn transport_rect(&self) -> Option<[u32; 4]> {
        self.ui.rect(self.s.transport).map(|r| device_rect(r, self.s.scale))
    }

    /// The end of the entry on show, in seconds.
    pub fn entry_end(&mut self) -> f64 {
        self.s.end()
    }

    pub fn time(&self) -> f64 {
        self.s.t
    }

    pub fn model(&mut self) -> &mut Model {
        &mut self.s.model
    }

    /// Whether an entry is being solved on the thread.
    pub fn solving(&self) -> bool {
        self.s.solver.as_ref().is_some_and(|s| s.pending)
    }
}

/// The view switches, the panel's button and the window buttons, in the bar that stands for the title bar.
fn bar(ui: &mut Ui, s: &mut State) {
    let style = Style { h: Dim::Px(BAR), shrink: 0.0, align_items: Align::Center, gap: Vec2::new(GAP_WIDE, 0.0), pad: Edges::new(0.0, 0.0, 0.0, INSET_TIGHT), ..Style::default() };
    let mut buttons = Vec::new();
    s.bar = ui.node("bar", style, |ui| {
        let icon = &chrome_icons().panels[0][s.panel_open as usize];
        let r = ui.icon_action("panel", icon, IconLook::Caption, IconOpts::default());
        ui.title(r.id, if s.panel_open { text::HIDE_PANEL.text() } else { text::SHOW_PANEL.text() });
        buttons.push(r.id);
        if r.clicked {
            s.panel_open = !s.panel_open;
            s.grip = None;
        }
        let mut dark = s.dark_desktop;
        if switch(ui, "desktop", text::DARK_DESKTOP.text(), &mut dark, &mut buttons) {
            s.dark_desktop = dark;
        }
        let mut grain = matches!(s.kind, ViewKind::Grain { .. });
        if switch(ui, "grain", text::REAL_GRAIN.text(), &mut grain, &mut buttons) {
            s.toggle_grain(None);
        }
        // The kit's one framed action that is not a state: it starts something, so it must read as a button.
        let r = ui.action("full", text::PLAY_FULL_SCREEN.text(), ActionLook::Primary);
        buttons.push(r.id);
        if r.clicked {
            s.full_screen = true;
        }
        ui.node("space", Style { grow: 1.0, ..Style::default() }, |_| {});
        let words = WindowWords { minimize: text::MINIMIZE.text(), maximize: text::MAXIMIZE.text(), restore: text::RESTORE.text(), close: text::CLOSE.text() };
        let w = ui.window_buttons("ends", s.maximized, words);
        buttons.extend(w.ids);
        if w.request.is_some() {
            s.request = w.request;
        }
    });
    s.bar_buttons = buttons;
}

/// A switch of the bar, as Outpost Tools shows a setting: a label that names what it sets and never changes, then the
/// kit's toggle reading on or off. Answers whether it was pressed; the toggle's box is one of the bar's buttons.
fn switch(ui: &mut Ui, key: &str, label: &str, on: &mut bool, buttons: &mut Vec<Id>) -> bool {
    let mut pressed = false;
    ui.node(key, Style { align_items: Align::Center, gap: Vec2::new(GAP, 0.0), shrink: 0.0, ..Style::default() }, |ui| {
        ui.label(label, Tone::Text);
        let r = ui.toggle("field", on, text::ON.text(), text::OFF.text());
        buttons.push(r.id);
        pressed = r.clicked;
    });
    pressed
}

/// Play, Replay, the clock and its slider, and Next seed with the seed's help: a box over the stage's bottom.
fn transport(ui: &mut Ui, s: &mut State) {
    let anchor = Style { pad: Edges::all(GAP), ..help_anchor() };
    let mut row_id = Id::ROOT;
    s.transport = ui.overlay("transport", anchor, |ui| {
        let row = Style { gap: Vec2::new(GAP_WIDE, 0.0), align_items: Align::Center, shrink: 0.0, ..Style::default() };
        row_id = ui.node("row", row, |ui| {
            let word = if s.playing { text::PAUSE.text() } else { text::PLAY.text() };
            if ui.action("play", word, ActionLook::Primary).clicked {
                s.toggle_play();
            }
            if ui.action("replay", text::REPLAY.text(), ActionLook::Plain).clicked {
                s.replay();
            }
            let end = s.end();
            // The clock at the left moves with the entry; it keeps the end's width, so that the slider does not move.
            let body = TextLook::body(Tone::Text);
            let clock = Style { w: Dim::Px(body.width(&text::seconds(end)).ceil()), shrink: 0.0, justify: Justify::End, ..Style::default() };
            ui.node("clock", clock, |ui| ui.text(&text::seconds(s.t), body));
            let mut t = s.t;
            let spec = NumberSpec { min: 0.0, max: end, step: TIME_STEP };
            slider(ui, "time", &mut t, spec, TIME_SLIDER_W);
            if t != s.t {
                // Dragging the clock is looking at a still: it stops.
                s.t = t;
                s.playing = false;
            }
            ui.text(&text::seconds(end), TextLook::body(Tone::Muted));
            if ui.action("next", text::NEXT_SEED.text(), ActionLook::Plain).clicked {
                s.next_seed();
            }
            let mark = Style { position: Position::Relative, w: Dim::Px(HELP_MARK_W), h: Dim::Px(body.line), shrink: 0.0, ..Style::default() };
            ui.node("seed", mark, |ui| {
                if ui.help_mark(text::HELP_MARK, Vec2::new(0.0, 0.0), true, s.seed_help).clicked {
                    s.seed_help = !s.seed_help;
                }
            });
        });
        if s.seed_help {
            let hint = text::seed_help(s.model.seed);
            if ui.help_panel("seedHelp", row_id, HelpText { title: text::SEED.text(), hint: &hint, facts: "" }).closed {
                s.seed_help = false;
            }
        }
    });
}

fn stage(ui: &mut Ui, s: &mut State, caption: &str) {
    let fills = Style { grow: 1.0, shrink: 1.0, basis: Dim::Px(0.0), min_w: Dim::Px(0.0), min_h: Dim::Px(0.0), ..Style::default() };
    let screen = Style { column: true, position: Position::Relative, ..fills };
    ui.node("screen", screen, |ui| {
        // The hand, as on every clickable thing of the kit, wherever a press switches the view: on the screen's
        // picture in the whole screen, anywhere in the real grain.
        let target = s.view.map(|v| {
            let [x, y, w, h] = v.target.map(|n| n as f32 / s.scale);
            Rect::new(x, y, w, h)
        });
        let whole = matches!(s.kind, ViewKind::Whole);
        let resp = ui.canvas("view", fills, |ui, r| {
            let on_picture = ui.pointer().is_some_and(|p| target.is_some_and(|t| t.contains(p)));
            if r.hovered && (on_picture || !whole) {
                ui.want_cursor(Cursor::Hand);
            }
            Vec::new()
        });
        s.view_id = resp.id;
        if resp.pressed {
            match (s.view, ui.pointer()) {
                (Some(view), Some(p)) if whole => {
                    let at = screen_point(&view, ((p.x * s.scale).round().max(0.0) as u32, (p.y * s.scale).round().max(0.0) as u32));
                    if at.is_some() {
                        s.toggle_grain(at);
                    }
                }
                _ if !whole => s.toggle_grain(None),
                _ => {}
            }
        }
        // Over the stage's bottom, centred, where a player's controls are looked for: the whole screen is centred
        // above it and, in a stage of another shape than the screen's, the bar falls in the room the view leaves.
        let float = Style {
            position: Position::Absolute,
            inset: Insets { left: Dim::Px(0.0), right: Dim::Px(0.0), bottom: Dim::Px(GAP_WIDE), ..Insets::default() },
            justify: Justify::Center,
            ..Style::default()
        };
        ui.node("float", float, |ui| transport(ui, s));
    });
    let line = Style { pad: Edges::new(GAP, 0.0, 0.0, 0.0), shrink: 0.0, ..Style::default() };
    ui.node("lines", Style { column: true, ..line }, |ui| {
        ui.paragraph(caption, TextLook::small(Tone::Muted));
        if s.copied {
            ui.paragraph(text::COPIED.text(), TextLook::small(Tone::Text));
        } else {
            ui.paragraph(text::KEYS_HELP.text(), TextLook::small(Tone::Muted));
        }
    });
}

/// Turns a press on a row's help mark into its help open (or closed again), and the help's cross into none.
fn help_press(s: &mut State, which: usize, r: &ValueResp) {
    if r.mark.clicked {
        s.help = if s.help == Some(which) { None } else { Some(which) };
    }
    if r.help.is_some_and(|h| h.closed) {
        s.help = None;
    }
}

/// The preset: chosen in a select, its question in the help.
fn presets(ui: &mut Ui, s: &mut State) {
    let mut open = s.folds[0];
    ui.fold("presets", text::PRESETS.text(), &mut open, |ui| {
        let v = &ENTRY_VARIANTS[s.model.preset];
        let label = if s.model.own_settings() { text::own_settings(v.name) } else { text::PRESET.text().to_string() };
        let help = (s.help == Some(PRESET_HELP)).then_some(HelpText { title: v.name, hint: v.question, facts: "" });
        let row = ValueRow { label: &label, note: "", mark: text::HELP_MARK, width: s.row_w, control_w: CONTROL_W, gutter: 0.0 };
        let names: Vec<String> = ENTRY_VARIANTS.iter().map(|v| v.name.to_string()).collect();
        let mut chosen = s.model.preset;
        let mut picked = None;
        let r = ui.value_row("preset", row, help, |ui| {
            picked = Some(ui.select_menu("select", &names, &mut chosen, SelectOpts { height: Some(CONTROL_COMPACT), ..SelectOpts::default() }));
        });
        help_press(s, PRESET_HELP, &r);
        if let Some(r) = picked {
            s.select = r.resp.id;
            s.select_open = r.open;
            if r.changed {
                s.choose_preset(chosen);
            }
        }
    });
    s.folds[0] = open;
}

/// One setting as a value row: its value as the note, its slider or curve as the control, its sentence as the help.
/// A curve's four numbers are the help's last line: the drawing says the rest.
fn setting(ui: &mut Ui, s: &mut State, i: usize, set: &Setting) {
    let fields = set.fields();
    let now: Vec<f64> = fields.iter().map(|f| exact(s.model.get(f).unwrap_or(0.0) as f32)).collect();
    let (note, facts) = match set.kind {
        Kind::Number { step, .. } => (text::number_value(now[0], decimals(step)), String::new()),
        Kind::Curve => (String::new(), text::curve_value(&[now[0], now[1], now[2], now[3]])),
    };
    let help = (s.help == Some(i)).then_some(HelpText { title: set.label, hint: set.sentence, facts: &facts });
    let row = ValueRow { label: set.label, note: &note, mark: text::HELP_MARK, width: s.row_w, control_w: CONTROL_W, gutter: 0.0 };
    let model = &mut s.model;
    let curve = &mut s.curves[i];
    let r = ui.value_row(set.name, row, help, |ui| match set.kind {
        Kind::Number { min, max, step } => {
            let spec = NumberSpec { min: exact(min), max: exact(max), step: exact(step) };
            let mut v = now[0];
            slider(ui, "field", &mut v, spec, CONTROL_W);
            if (v - now[0]).abs() > 1e-9 {
                let _ = model.set(set.name, v);
            }
        }
        Kind::Curve => {
            let mut c = [now[0], now[1], now[2], now[3]];
            curve_edit(ui, "field", &mut c, CURVE_SIDE, curve);
            for (k, f) in fields.iter().enumerate() {
                if (c[k] - now[k]).abs() > 1e-9 {
                    let _ = model.set(f, c[k]);
                }
            }
        }
    });
    help_press(s, i, &r);
}

fn panel(ui: &mut Ui, s: &mut State) {
    let mut y = s.panel_y;
    ui.panel_scroll("panel", &mut y, |ui| {
        presets(ui, s);
        let mut open = s.folds[1];
        ui.fold("settings", text::SETTINGS.text(), &mut open, |ui| {
            for (i, set) in ENTRY_SETTINGS.iter().enumerate() {
                setting(ui, s, i, set);
            }
        });
        s.folds[1] = open;
    });
    s.panel_y = y;
}

/// The panel's width at a window `width` logical px wide: what a hand left, kept between its least and what leaves
/// the stage its own.
fn panel_width(wanted: f32, width: f32) -> f32 {
    let most = (width - STAGE_MIN - 3.0 * GAP_WIDE).max(PANEL_MIN);
    wanted.clamp(PANEL_MIN, most).floor()
}

/// The stage's rectangle in whole device pixels: each edge rounded, so that two rectangles that touch still do.
fn device_rect(r: Rect, scale: f32) -> [u32; 4] {
    let edge = |v: f32| (v * scale).round().max(0.0) as u32;
    let (x0, y0, x1, y1) = (edge(r.x), edge(r.y), edge(r.x + r.w), edge(r.y + r.h));
    [x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0)]
}

impl Viewer {
    /// One build of the Ui; returns the list and the view the stage gets.
    fn build(&mut self) -> (DrawList, Option<View>, String) {
        let (w, h) = self.s.size;
        let scale = self.s.scale;
        let size = Vec2::new(w as f32 / scale, h as f32 / scale);
        self.ui.begin_frame(size);
        // The grip's drag is applied before the build, so that the frame it happens in already shows it.
        if let (Some((from, start)), Some(p)) = (self.s.grip, self.ui.pointer()) {
            self.s.panel_w = panel_width(start + p.x - from, size.x);
        }
        let panel_w = panel_width(self.s.panel_w, size.x);
        self.s.row_w = panel_w - GUTTER;
        let caption = match self.s.view {
            Some(v) => self.s.caption(&v),
            None => String::new(),
        };
        let mut unused = [0.0f32; 2];
        let s = &mut self.s;
        let body = Style { column: true, w: Dim::Pct(100.0), h: Dim::Pct(100.0), ..Style::default() };
        let mut grip = None;
        self.ui.node("body", body, |ui| {
            bar(ui, s);
            // After the bar, whose button may just have put the panel away.
            let plan = StagePlan {
                widths: [s.panel_open.then_some(panel_w), None],
                stacked: false,
                stage_h: 0.0,
                gap: GAP_WIDE,
                pad: Edges::new(0.0, GAP_WIDE, GAP_WIDE, GAP_WIDE),
            };
            let resp = ui.stage_template("page", plan, &mut unused, |ui, part| match part {
                Part::Stage => stage(ui, s, &caption),
                Part::Side(_) => panel(ui, s),
            });
            grip = resp.grips[0];
            if let Some(g) = grip {
                ui.title(g.resp.id, text::RESIZE_PANEL.text());
            }
        });
        // A press takes hold of the panel's width, a double press gives back its first one; the hold ends with the press.
        match grip {
            Some(g) if g.resp.pressed && g.reset => {
                s.panel_w = PANEL_W;
                s.grip = None;
            }
            Some(g) if g.resp.pressed => s.grip = self.ui.pointer().map(|p| (p.x, panel_w)),
            Some(g) if !g.resp.held => s.grip = None,
            None => s.grip = None,
            _ => {}
        }
        let list = self.ui.end_frame().clone();
        let view = self.ui.rect(self.s.view_id).map(|r| device_rect(r, scale)).filter(|r| r[2] > 0 && r[3] > 0).map(|stage| {
            view_geometry(self.s.kind, self.s.model.screen, stage)
        });
        (list, view, caption)
    }
}

impl App for Viewer {
    fn start(&mut self, gfx: &mut dyn Gfx) {
        let (w, h) = gfx.size_px();
        self.s.size = (w, h);
        self.s.scale = gfx.scale();
        // A new backend holds nothing of ours.
        self.s.uploaded = None;
        if self.s.live && self.s.solver.is_none() {
            self.s.solver = Some(Solver::start(&mut self.s.model));
        } else {
            let _ = self.s.model.entry_changed();
        }
        let e = self.s.entry();
        gfx.upload_times(TimesId(0), e.cols, e.rows, e.arrivals());
    }

    fn event(&mut self, e: Event) -> bool {
        match &e {
            Event::Resized { width_px, height_px, scale } => {
                self.s.size = (*width_px, *height_px);
                self.s.scale = *scale;
            }
            Event::Char { ch } => self.s.key_char(&self.ui, *ch),
            Event::PointerDown { .. } => self.s.copied = false,
            Event::Window { maximized } => self.s.maximized = *maximized,
            _ => {}
        }
        self.ui.event(&e);
        true
    }

    fn frame(&mut self, gfx: &mut dyn Gfx, _: f32) -> bool {
        let now = Instant::now();
        let dt = now.duration_since(self.s.last).as_secs_f64().min(MAX_STEP);
        self.s.last = now;
        let end = self.s.end();
        if self.s.playing {
            self.s.t += dt;
        }
        if self.s.t >= end {
            self.s.t = end;
            self.s.playing = false;
        }
        self.ui.set_clock(self.s.born.elapsed().as_secs_f64());

        // A build may need another: the caption names the view, which is known only once the stage is laid out,
        // and a scrollbar's gutter appears the frame after the content first overflows.
        let (mut list, mut view, mut caption) = self.build();
        // The first frame has measured nothing yet, and what the gutter takes from the panel's width re-wraps its
        // sentences, so the scroll's reach is only right from the third build.
        for pass in 0..3 {
            let now_caption = view.map(|v| self.s.caption(&v)).unwrap_or_default();
            if now_caption == caption && !self.ui.want_redraw() && (self.s.settled || pass >= 2) {
                break;
            }
            self.s.view = view;
            if !self.s.settled {
                self.s.panel_y = self.s.scroll_request;
            }
            (list, view, caption) = self.build();
        }
        self.s.view = view;
        self.s.settled = true;
        if self.s.full_screen {
            self.s.full_screen = false;
            self.s.play_full_screen();
        }

        let started = Instant::now();
        let changed = match self.s.solver.as_mut() {
            Some(solver) => solver.poll(&self.s.model),
            None => self.s.model.entry_changed(),
        };
        if changed {
            let e = self.s.entry();
            gfx.upload_times(TimesId(0), e.cols, e.rows, e.arrivals());
            let end = e.end();
            if self.s.solver.is_none() {
                observe!(Debug, "entry rebuilt in {:.1} ms", started.elapsed().as_secs_f64() * 1e3);
            }
            self.s.t = self.s.t.min(end);
        }

        let ground = self.ui.theme().ground;
        gfx.begin(ground);
        // The stage first and the interface over it: the transport bar and the helps lie over the entry. Nothing of
        // the interface but them is painted where the stage is.
        if let Some(view) = view {
            let scale = self.s.scale;
            let dark = self.s.dark_desktop;
            let screen = self.s.model.screen;
            if self.s.full.as_ref().is_none_or(|(d, _)| *d != dark) {
                let kind = if dark { Desktop::Dark } else { Desktop::Light };
                self.s.full = Some((dark, stand_in(kind, screen.0, screen.1)));
            }
            // Only a new view, desktop or stage size makes a new picture; a frame of the clock does not.
            if self.s.uploaded != Some((view, dark, screen)) {
                let full = &self.s.full.as_ref().expect("made above").1;
                gfx.upload_image(ImageId(0), view.target[2], view.target[3], &desktop_view(full, screen, &view));
                self.s.uploaded = Some((view, dark, screen));
            }
            let [x, y, w, h] = view.target.map(|v| v as f32 / scale);
            let mut desk = DrawList::default();
            desk.image(ImageId(0), Rect::new(x, y, w, h));
            gfx.draw_list(&desk);
            let t = self.s.t as f32;
            let entry = self.s.entry();
            let look = &entry.look;
            gfx.draw_dissolve(&Dissolve {
                times: TimesId(0),
                square_px: entry.grain,
                now: t,
                steps: look.steps() as u32,
                seconds: look.darken,
                curve: look.curve,
                passage_grey: look.passage_grey,
                view: DissolveView { target: view.target, origin: view.origin, stride: view.stride },
            });
        }
        gfx.draw_list(&list);
        gfx.end();
        self.s.playing || changed || self.solving() || self.ui.want_redraw()
    }

    fn hit(&self, pos: Vec2) -> Hit {
        let size = Vec2::new(self.s.size.0 as f32 / self.s.scale, self.s.size.1 as f32 / self.s.scale);
        chrome_hit(&self.ui, pos, size, self.s.maximized, self.s.bar, &self.s.bar_buttons)
    }

    fn cursor(&self) -> Cursor {
        self.ui.cursor()
    }

    fn take_request(&mut self) -> Option<WindowRequest> {
        self.s.request.take()
    }

    fn wake_in(&self) -> Option<f32> {
        self.ui.wake_in()
    }
}
