
use mere_math::Rect;
use mere_layout::{Align, Dim, Edges, Margin, Side, Style};

use crate::id::Id;
use crate::menu::{MenuOpts, MenuResp, Trigger};
use crate::text::{TextLook, Tone};
use mere_draw::Weight;
use crate::tokens::{CONTROL_LARGE, FADE_LIT, FRAME, INSET_WIDE};
use crate::ui::{Paint, Ui};
use crate::widgets::ActionLook;

#[derive(Copy, Clone, Debug, Default)]
pub struct SplitOpts {
    pub word_disabled: bool,
    pub chevron_disabled: bool,
    pub up: bool,
    pub list_over: Option<Rect>,
}

#[derive(Copy, Clone)]
pub(crate) struct SplitState {
    pub word_lit: bool,
    pub chevron_lit: bool,
    pub word_focus: bool,
    pub chevron_focus: bool,
}

impl Ui {
    pub fn split_action(&mut self, key: &str, word: &str, look: ActionLook, open: &mut bool, opts: SplitOpts, rows: impl FnOnce(&mut Ui)) -> MenuResp {
        debug_assert!(matches!(look, ActionLook::Primary | ActionLook::Running { .. }), "a split action is primary or running");
        let menu = MenuOpts { up: opts.up, disabled: opts.chevron_disabled, over: opts.list_over, ..MenuOpts::default() };
        self.menu(key, Trigger::Split { word, look, word_disabled: opts.word_disabled }, open, menu, rows)
    }

    pub(crate) fn split_parts(&mut self, word_id: Id, chevron_id: Id, text: &str, look: ActionLook, word_off: bool, chevron_off: bool, up: bool, st: SplitState) {
        let t = *self.theme();
        let running = match look {
            ActionLook::Running { share } => Some(share),
            _ => None,
        };
        let faded = word_off || chevron_off;
        let primary = |lit: bool, focus: bool| {
            let (fill, frame, ink) = if faded {
                (None, if focus { t.text } else { t.edge }, if lit || focus { t.text } else { t.muted })
            } else if lit {
                let c = t.faded(t.fill, FADE_LIT);
                (Some(c), c, t.on_fill)
            } else {
                (Some(t.fill), t.fill, t.on_fill)
            };
            let frame = if focus && !faded { t.on_fill } else { frame };
            (Paint::Box { fill, frame: Some(frame) }, ink)
        };
        let filled = running.is_none() && !faded;
        let row = Style { w: Dim::Pct(100.0), h: Dim::Px(CONTROL_LARGE), ..Style::default() };
        self.node("split", row, |ui| {
            let word_style = Style { h: Dim::Px(CONTROL_LARGE), pad: Edges::vh(FRAME, FRAME + INSET_WIDE), align_items: Align::Center, grow: 1.0, min_w: Dim::Px(0.0), ..Style::default() };
            let look_word = TextLook { weight: Weight::SemiBold, ..TextLook::body(Tone::Text) };
            let (paint, ink) = match running {
                Some(share) => (Paint::Running { frame: if faded { t.edge } else { t.text }, bar: t.line, share }, t.text),
                None => primary(st.word_lit, st.word_focus),
            };
            ui.open("word", word_id, word_style, paint);
            ui.add_text(text, look_word, ink, false, Style::default());
            ui.close();
            if filled {
                ui.add("rule", Style { w: Dim::Px(FRAME), h: Dim::Px(CONTROL_LARGE), shrink: 0.0, ..Style::default() }, Paint::Box { fill: Some(t.ground), frame: None });
            }
            let overlap = if filled { Margin::default() } else { Margin { left: Side::Px(-FRAME), ..Margin::default() } };
            let chevron_style = Style { w: Dim::Px(CONTROL_LARGE), h: Dim::Px(CONTROL_LARGE), shrink: 0.0, align_items: Align::Center, margin: overlap, ..Style::default() };
            let (paint, ink) = match running {
                Some(_) => (Paint::Box { fill: None, frame: Some(if faded { t.edge } else { t.text }) }, t.text),
                None => primary(st.chevron_lit, st.chevron_focus),
            };
            ui.open("line", chevron_id, chevron_style, paint);
            ui.add("chevron", Style { w: Dim::Px(crate::ui::CHEVRON.x), h: Dim::Px(crate::ui::CHEVRON.y), shrink: 0.0, margin: Margin { left: Side::Auto, right: Side::Auto, ..Margin::default() }, ..Style::default() }, Paint::Chevron { color: ink, up });
            ui.close();
        });
    }
}
