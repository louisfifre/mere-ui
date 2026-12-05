//! A list of items under a search field: the choice is moved by Up and Down while the keyboard stays where it is
//! (in the field, or on a row), so a person can type to narrow the list and walk it without leaving the field.
//!
//! The caller owns the search text, the choice and the scroll offset; the list only settles the choice among the
//! matches and reports what the keys asked. Home and End belong to the field's caret when there is a field.

use mere_app::Key;
use mere_layout::{Dim, Style};

use crate::field::{FieldOpts, Typed};
use crate::id::Id;
use crate::row::ImmediateRow;
use crate::scroll::{ScrollOpts, scroll_style};
use crate::text::{TextLook, Tone};
use crate::tokens::GAP;
use crate::ui::Ui;

/// One row of a search list: its label (what the search matches) and an optional detail on the right.
#[derive(Copy, Clone, Debug, Default)]
pub struct SearchItem<'a> {
    pub label: &'a str,
    pub detail: &'a str,
}

#[derive(Copy, Clone, Debug, Default)]
pub struct SearchListOpts<'a> {
    /// Shown in the empty search field.
    pub placeholder: &'a str,
    /// Shown, muted, when no item matches.
    pub no_match: &'a str,
    /// The list has a search field above its rows; without it, it is a plain list moved by the keys.
    pub field: bool,
    /// Gives the keyboard to the list this frame (to the field when there is one, else to the chosen row). Pass it on one frame only.
    pub focus: bool,
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct SearchListResp {
    /// `chosen` changed this frame (a press, a key, or the search leaving it out).
    pub chosen_changed: bool,
    /// Enter was pressed while the list had the keyboard: the caller opens the chosen item.
    pub opened: bool,
    /// Escape was pressed while the list had the keyboard (and no menu was open): the caller may go back.
    pub back: bool,
    /// The search text changed this frame.
    pub search_changed: bool,
    /// The field or one of the rows has the keyboard after this frame.
    pub focused: bool,
}

/// The indices of the items whose label holds the search, trimmed and without regard to case, in their order; all of them for an empty search.
pub fn matching(items: &[SearchItem], search: &str) -> Vec<usize> {
    let needle = search.trim().to_lowercase();
    items.iter().enumerate().filter(|(_, it)| needle.is_empty() || it.label.to_lowercase().contains(&needle)).map(|(i, _)| i).collect()
}

/// Puts `chosen` among the matches; true when it moved.
fn settle(matches: &[usize], chosen: &mut Option<usize>) -> bool {
    if chosen.is_some_and(|c| matches.contains(&c)) {
        return false;
    }
    let first = matches.first().copied();
    let moved = *chosen != first;
    *chosen = first;
    moved
}

fn row_id(rows: Id, i: usize) -> Id {
    rows.child(&format!("row{i}"))
}

impl Ui {
    /// A list of items with an optional search field above it. `chosen` is an index into `items`; it always ends among the matching items (the first one when the search leaves it out, None when nothing matches). `y` is the list's scroll offset, kept by the caller.
    pub fn search_list(&mut self, key: &str, items: &[SearchItem], search: &mut String, chosen: &mut Option<usize>, y: &mut f32, opts: SearchListOpts) -> SearchListResp {
        let mut resp = SearchListResp::default();
        let list = self.stack.last().expect("the root is always open").1.child(key);
        let field_id = list.child("search");
        let rows_id = list.child("rows");

        let mut matches = matching(items, search);
        resp.chosen_changed |= settle(&matches, chosen);

        let held = self.focused();
        let on_field = opts.field && held == Some(field_id);
        let on_row = held.is_some_and(|f| !on_field && (0..items.len()).any(|i| row_id(rows_id, i) == f));
        let mut moved_by_key = false;
        if on_field || on_row {
            let menu = self.menu_open();
            let mut kept = Vec::new();
            for t in std::mem::take(&mut self.typed) {
                let Typed::Key(k, _) = t else {
                    kept.push(t);
                    continue;
                };
                let pos = chosen.and_then(|c| matches.iter().position(|&m| m == c));
                let to = match k {
                    Key::Up => Some(match pos {
                        Some(p) => p.saturating_sub(1),
                        None => matches.len().saturating_sub(1),
                    }),
                    Key::Down => Some(match pos {
                        Some(p) => (p + 1).min(matches.len().saturating_sub(1)),
                        None => 0,
                    }),
                    Key::Home if !opts.field => Some(0),
                    Key::End if !opts.field => Some(matches.len().saturating_sub(1)),
                    Key::Enter => {
                        resp.opened = true;
                        continue;
                    }
                    Key::Escape if !menu => {
                        resp.back = true;
                        continue;
                    }
                    _ => {
                        kept.push(t);
                        continue;
                    }
                };
                if let Some(&i) = to.and_then(|p| matches.get(p)) {
                    if *chosen != Some(i) {
                        *chosen = Some(i);
                        resp.chosen_changed = true;
                        moved_by_key = true;
                    }
                }
            }
            self.typed = kept;
        }
        if moved_by_key && on_row {
            if let Some(c) = *chosen {
                self.give_focus(row_id(rows_id, c));
            }
        }
        // The chosen row is brought into view by its own measured place, so rows with a detail line (taller than
        // `LIST_ROW`) count right; on the list's first frame nothing is measured yet, so it waits for the next one.
        let measured = self.scrolls.get(&rows_id).copied();
        if measured.is_none() && chosen.is_some() {
            self.reveal.insert(rows_id);
        }
        if let (Some(m), Some(c)) = (measured, *chosen) {
            let pending = self.reveal.remove(&rows_id);
            if moved_by_key || pending {
                if let Some(row) = self.rect(row_id(rows_id, c)) {
                    let top = row.y - m.view.y + m.off;
                    let bottom = top + row.h;
                    if top < *y {
                        *y = top;
                    } else if bottom > *y + m.view.h {
                        *y = bottom - m.view.h;
                    }
                }
            }
        }
        if opts.focus && !opts.field {
            if let Some(c) = *chosen {
                self.give_focus(row_id(rows_id, c));
            }
        }

        let style = Style { column: true, grow: 1.0, min_h: Dim::Px(0.0), ..Style::default() };
        let mut field_focused = false;
        self.node(key, style, |ui| {
            if opts.field {
                let f = FieldOpts { placeholder: opts.placeholder, width: Dim::Pct(100.0), focus: opts.focus, ..FieldOpts::default() };
                let r = ui.text_field("search", search, f);
                field_focused = r.focused;
                if r.changed {
                    resp.search_changed = true;
                    matches = matching(items, search);
                    resp.chosen_changed |= settle(&matches, chosen);
                    *y = 0.0;
                }
                ui.node("under", Style { h: Dim::Px(GAP), shrink: 0.0, ..Style::default() }, |_| {});
            }
            if matches.is_empty() {
                ui.paragraph(opts.no_match, TextLook::body(Tone::Muted));
                return;
            }
            let mut picked = None;
            ui.scroll("rows", y, scroll_style(), ScrollOpts { fade: 0.0 }, |ui| {
                for &i in &matches {
                    let row = ImmediateRow { label: items[i].label, detail: items[i].detail, selected: *chosen == Some(i), ..ImmediateRow::default() };
                    if ui.immediate_row(&format!("row{i}"), row).clicked {
                        picked = Some(i);
                    }
                }
            });
            if let Some(i) = picked {
                if *chosen != Some(i) {
                    *chosen = Some(i);
                    resp.chosen_changed = true;
                }
            }
        });
        resp.focused = field_focused || self.focused().is_some_and(|f| (0..items.len()).any(|i| row_id(rows_id, i) == f));
        resp
    }
}
