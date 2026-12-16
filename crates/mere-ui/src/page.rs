
use mere_math::Vec2;
use mere_layout::{Align, Dim, Margin, Side, Style};

use crate::chrome::{IconLook, IconOpts};
use crate::icon::Icon;
use crate::id::Id;
use crate::text::{TextLook, Tone};
use crate::tokens::{CONTROL_LARGE, GAP, GAP_WIDE};
use crate::ui::{Resp, Ui};

#[derive(Copy, Clone, Debug)]
pub struct PageHeadResp {
    pub head: Id,
    pub back: Resp,
}

impl Ui {
    pub fn page_head(&mut self, key: &str, back: &Icon, title: &str, end: impl FnOnce(&mut Ui)) -> PageHeadResp {
        let mut resp = None;
        let style = Style { align_items: Align::Center, gap: Vec2::new(GAP, 0.0), min_h: Dim::Px(CONTROL_LARGE), margin: Margin { bottom: Side::Px(GAP_WIDE), ..Margin::default() }, ..Style::default() };
        let head = self.node(key, style, |ui| {
            resp = Some(ui.icon_action("back", back, IconLook::Bare, IconOpts::default()));
            let grow = Style { grow: 1.0, min_w: Dim::Px(0.0), ..Style::default() };
            ui.node("title", grow, |ui| ui.ellipsis(title, TextLook { tone: Tone::Text, ..TextLook::heading() }));
            end(ui);
        });
        PageHeadResp { head, back: resp.expect("the line was built") }
    }
}
