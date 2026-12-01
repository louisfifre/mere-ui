//! The viewer as an application of the kit, laid out as the world preview of Outpost Tools: the panel at the left,
//! its sections folds, the preset and every setting of the core's table a value row whose sentence is its help, and a
//! stage that shows the entry pixel for pixel under a transport bar that is always there.
//!
//! The Ui and the state are two fields so that the Ui can build with the state borrowed mutably.

use crate::model::{Model, View, ViewKind, desktop_view, screen_point, view_geometry};
use crate::text;
use mere_app::{App, Cursor, Event, Gfx};
use mere_draw::{Dissolve, DissolveView, DrawList, ImageId, TimesId};
use mere_layout::{Align, Dim, Edges, Justify, Style};
use mere_log::observe;
use mere_math::{Rect, Vec2};
use mere_ui::tokens::{CONTROL_COMPACT, GAP, GAP_WIDE};
use mere_ui::{
    ActionLook, CurveEdit, GUTTER, HelpText, Id, NumberSpec, Part, SelectOpts, StagePlan, TextLook, Theme, Tone, Ui, ValueResp,
    ValueRow, curve_edit, slider,
};
use saver::{Desktop, stand_in};
use screensaver::params::{ENTRY_SETTINGS, Kind, Setting};
use screensaver::variants::ENTRY_VARIANTS;
use std::time::Instant;

/// The left panel's width, in logical px.
pub const PANEL_W: f32 = 440.0;
/// A row's width as the panel lays it out, less the scrollbar's gutter: what its label's lines are broken at.
const ROW_W: f32 = PANEL_W - GUTTER;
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

/// Everything but the Ui.
struct State {
    model: Model,
    /// The entry's time, in seconds.
    t: f64,
    playing: bool,
    last: Instant,
    born: Instant,
    dark_desktop: bool,
    kind: ViewKind,
    panel_y: f32,
    /// One editor state per setting of the table, used by the curves.
    curves: Vec<CurveEdit>,
    /// The setting whose help is open (`PRESET_HELP` for the preset's).
    help: Option<usize>,
    /// Each fold of the panel open: presets, view, settings.
    folds: [bool; 3],
    /// The preset's select and whether its list was open, so that Space is left to them while they have the keyboard.
    select: Id,
    select_open: bool,
    view_id: Id,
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
    fn end(&mut self) -> f64 {
        self.model.entry().end()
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
        if !self.playing && self.t >= self.model.entry().end() {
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

    fn key_char(&mut self, ui: &Ui, ch: char) {
        match ch {
            '1'..='5' => {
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
                t: 0.0,
                playing: true,
                last: now,
                born: now,
                dark_desktop: false,
                kind: ViewKind::Whole,
                panel_y: 0.0,
                curves: vec![CurveEdit::default(); ENTRY_SETTINGS.len()],
                help: None,
                folds: [true; 3],
                select: Id::ROOT,
                select_open: false,
                view_id: Id::ROOT,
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

    /// Opens the help of the setting `name` (a curve by its prefix), or the preset's for "preset": for a picture of it.
    pub fn help_open(mut self, name: &str) -> Result<Viewer, String> {
        self.s.help = match name {
            "preset" => Some(PRESET_HELP),
            _ => Some(ENTRY_SETTINGS.iter().position(|s| s.name == name).ok_or_else(|| format!("no setting named {name}"))?),
        };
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

    pub fn time(&self) -> f64 {
        self.s.t
    }

    pub fn model(&mut self) -> &mut Model {
        &mut self.s.model
    }
}

fn transport(ui: &mut Ui, s: &mut State) {
    let style = Style { wrap: true, gap: Vec2::new(GAP_WIDE, GAP), align_items: Align::Center, pad: Edges::new(0.0, 0.0, GAP, 0.0), shrink: 0.0, ..Style::default() };
    ui.node("bar", style, |ui| {
        let word = if s.playing { text::PAUSE } else { text::PLAY };
        if ui.action("play", word, ActionLook::Primary).clicked {
            s.toggle_play();
        }
        if ui.action("replay", text::REPLAY, ActionLook::Plain).clicked {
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
        ui.text(&text::seed_is(s.model.seed), TextLook::body(Tone::Text));
        if ui.action("next", text::NEXT_SEED, ActionLook::Plain).clicked {
            s.next_seed();
        }
    });
}

fn stage(ui: &mut Ui, s: &mut State, caption: &str) {
    transport(ui, s);
    let fills = Style { grow: 1.0, shrink: 1.0, basis: Dim::Px(0.0), min_w: Dim::Px(0.0), min_h: Dim::Px(0.0), ..Style::default() };
    // The view is this canvas, between the bar and the lines: the entry is never under a control.
    let resp = ui.canvas("view", fills, |_, _| Vec::new());
    s.view_id = resp.id;
    if resp.pressed {
        match (s.view, ui.pointer()) {
            (Some(view), Some(p)) if matches!(s.kind, ViewKind::Whole) => {
                let at = screen_point(&view, ((p.x * s.scale).round().max(0.0) as u32, (p.y * s.scale).round().max(0.0) as u32));
                if at.is_some() {
                    s.toggle_grain(at);
                }
            }
            (_, _) if matches!(s.kind, ViewKind::Grain { .. }) => s.toggle_grain(None),
            _ => {}
        }
    }
    let line = Style { pad: Edges::new(GAP, 0.0, 0.0, 0.0), shrink: 0.0, ..Style::default() };
    ui.node("lines", Style { column: true, ..line }, |ui| {
        ui.paragraph(caption, TextLook::small(Tone::Muted));
        ui.paragraph(text::KEYS_HELP, TextLook::small(Tone::Muted));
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

/// The preset: chosen in a select, as the preview chooses among names, its question in the help.
fn presets(ui: &mut Ui, s: &mut State) {
    let mut open = s.folds[0];
    ui.fold("presets", text::PRESETS, &mut open, |ui| {
        let v = &ENTRY_VARIANTS[s.model.preset];
        let label = if s.model.own_settings() { text::own_settings(v.name) } else { text::PRESET.to_string() };
        let help = (s.help == Some(PRESET_HELP)).then_some(HelpText { title: v.name, hint: v.question, facts: "" });
        let row = ValueRow { label: &label, note: "", mark: text::HELP_MARK, width: ROW_W, control_w: CONTROL_W, gutter: 0.0 };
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

fn view_group(ui: &mut Ui, s: &mut State) {
    let mut open = s.folds[1];
    ui.fold("view", text::VIEW, &mut open, |ui| {
        let mut dark = s.dark_desktop;
        if ui.toggle("desktop", &mut dark, text::DARK_DESKTOP, text::LIGHT_DESKTOP).clicked {
            s.dark_desktop = dark;
        }
        let mut grain = matches!(s.kind, ViewKind::Grain { .. });
        if ui.toggle("grain", &mut grain, text::REAL_GRAIN, text::WHOLE_SCREEN).clicked {
            s.toggle_grain(None);
        }
        if ui.action("full", text::PLAY_FULL_SCREEN, ActionLook::Plain).clicked {
            s.full_screen = true;
        }
    });
    s.folds[1] = open;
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
    let row = ValueRow { label: set.label, note: &note, mark: text::HELP_MARK, width: ROW_W, control_w: CONTROL_W, gutter: 0.0 };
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
        view_group(ui, s);
        let mut open = s.folds[2];
        ui.fold("settings", text::SETTINGS, &mut open, |ui| {
            for (i, set) in ENTRY_SETTINGS.iter().enumerate() {
                setting(ui, s, i, set);
            }
        });
        s.folds[2] = open;
    });
    s.panel_y = y;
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
        self.ui.begin_frame(Vec2::new(w as f32 / scale, h as f32 / scale));
        let caption = match self.s.view {
            Some(v) => self.s.caption(&v),
            None => String::new(),
        };
        let plan = StagePlan { widths: [Some(PANEL_W), None], stacked: false, stage_h: 0.0, gap: GAP_WIDE, pad: Edges::all(GAP_WIDE) };
        let mut unused = [0.0f32; 2];
        let s = &mut self.s;
        let resp = self.ui.stage_template("page", plan, &mut unused, |ui, part| match part {
            Part::Stage => stage(ui, s, &caption),
            Part::Side(_) => panel(ui, s),
        });
        let _ = resp;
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
        let _ = self.s.model.entry_changed();
        let e = self.s.model.entry();
        gfx.upload_times(TimesId(0), e.cols, e.rows, e.arrivals());
    }

    fn event(&mut self, e: Event) -> bool {
        match &e {
            Event::Resized { width_px, height_px, scale } => {
                self.s.size = (*width_px, *height_px);
                self.s.scale = *scale;
            }
            Event::Char { ch } => self.s.key_char(&self.ui, *ch),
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
        let changed = self.s.model.entry_changed();
        if changed {
            let e = self.s.model.entry();
            gfx.upload_times(TimesId(0), e.cols, e.rows, e.arrivals());
            let end = e.end();
            observe!(Debug, "entry rebuilt in {:.1} ms", started.elapsed().as_secs_f64() * 1e3);
            self.s.t = self.s.t.min(end);
        }

        let ground = self.ui.theme().ground;
        gfx.begin(ground);
        gfx.draw_list(&list);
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
            let entry = self.s.model.entry();
            let look = &entry.look;
            gfx.draw_dissolve(&Dissolve {
                times: TimesId(0),
                square_px: entry.grain,
                now: self.s.t as f32,
                steps: look.steps() as u32,
                seconds: look.darken,
                curve: look.curve,
                passage_grey: look.passage_grey,
                view: DissolveView { target: view.target, origin: view.origin, stride: view.stride },
            });
        }
        gfx.end();
        self.s.playing || changed || self.ui.want_redraw()
    }

    fn cursor(&self) -> Cursor {
        self.ui.cursor()
    }

    fn wake_in(&self) -> Option<f32> {
        self.ui.wake_in()
    }
}
