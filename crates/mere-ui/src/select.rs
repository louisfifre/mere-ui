
use crate::menu::{MenuOpts, Trigger};
use crate::row::ImmediateRow;
use crate::tokens::CONTROL;
use crate::ui::{Resp, Ui};

#[derive(Copy, Clone, Debug, Default)]
pub struct SelectOpts {
    pub disabled: bool,
    pub height: Option<f32>,
    pub up: bool,
}

#[derive(Copy, Clone, Debug)]
pub struct SelectResp {
    pub resp: Resp,
    pub changed: bool,
    pub open: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TabMenuRow {
    pub text: String,
    pub disabled: bool,
}

#[derive(Copy, Clone, Debug)]
pub struct TabMenuResp {
    pub resp: Resp,
    pub picked: Option<usize>,
    pub open: bool,
}

impl Ui {
    fn was_open(&self, key: &str) -> bool {
        self.opened.contains(&self.peek_key(key))
    }

    fn keep_open(&mut self, key: &str, open: bool) {
        let id = self.peek_key(key);
        if open {
            self.opened.insert(id);
        } else {
            self.opened.remove(&id);
        }
    }

    pub fn select_menu(&mut self, key: &str, options: &[String], chosen: &mut usize, opts: SelectOpts) -> SelectResp {
        let mut open = self.was_open(key);
        let mut pick = None;
        let shown = options.get(*chosen).map_or("", String::as_str);
        let menu = MenuOpts { up: opts.up, disabled: opts.disabled, height: Some(opts.height.unwrap_or(CONTROL)), start: Some(*chosen), over: None };
        let current = *chosen;
        let r = self.menu(key, Trigger::Line(shown), &mut open, menu, |ui| {
            ui.group("options", |ui| {
                for (i, o) in options.iter().enumerate() {
                    let row = ImmediateRow { label: o, selected: i == current, ..ImmediateRow::default() };
                    if ui.immediate_row(&i.to_string(), row).clicked {
                        pick = Some(i);
                    }
                }
            });
        });
        if let Some(i) = pick {
            *chosen = i;
            open = false;
        }
        self.keep_open(key, open);
        SelectResp { resp: r.line, changed: pick.is_some(), open }
    }

    pub fn tab_menu(&mut self, key: &str, label: &str, rows: &[TabMenuRow]) -> TabMenuResp {
        let mut open = self.was_open(key);
        let mut picked = None;
        let r = self.menu(key, Trigger::Tab(label), &mut open, MenuOpts::default(), |ui| {
            ui.group("rows", |ui| {
                for (i, row) in rows.iter().enumerate() {
                    let row = ImmediateRow { label: &row.text, disabled: row.disabled, ..ImmediateRow::default() };
                    if ui.immediate_row(&i.to_string(), row).clicked {
                        picked = Some(i);
                    }
                }
            });
        });
        if picked.is_some() {
            open = false;
        }
        self.keep_open(key, open);
        TabMenuResp { resp: r.line, picked, open }
    }
}
