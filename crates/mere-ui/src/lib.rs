//! The immediate-mode interface: the application describes the interface again on every frame, and this
//! crate lays it out (`mere-layout`), answers the pointer, and returns a draw list for any backend.
//!
//! One frame, in this order:
//! 1. `Ui::event` for every event received since the last frame (pointer state is only stored);
//! 2. `Ui::begin_frame(size)`;
//! 3. the application's calls: `node`, `label`, `action`, `toggle`, `fold`, `tab`, `detail_tab`, `number`,
//!    `text_field`, `ellipsis`, `scroll`, `list_row`, `list_head`, `trend_row`, `selector`, `menu`, `group`, `selection_row`...
//!    Each widget answers with what the
//!    pointer did to it, judged against where the widget stood in the LAST frame (what the person saw and
//!    pointed at), so the first frame of a widget has no interaction;
//! 4. `Ui::end_frame()`: layout, painting into the returned `DrawList`, then the pointer's one-frame edges
//!    are cleared.
//!
//! This crate names no operating system: the draw list is drawn by whichever backend the application uses.

mod anim;
mod chrome;
mod compose;
mod curve_edit;
mod edit;
mod field;
mod fold;
mod help;
mod icon;
mod id;
mod input;
mod number;
mod line;
mod list;
mod list_line;
mod page;
mod section;
mod menu;
mod orbit;
mod split;
mod group;
mod row;
mod rule;
mod select;
mod series;
mod point_list;
mod slider;
mod selector;
mod scroll;
mod record_browser;
mod search_list;
mod tab;
mod template;
mod text;
mod theme;
pub mod tokens;
mod ui;
mod value;
mod widgets;

pub use anim::{SLIDE_SECONDS, Slide, ease};
pub use chrome::{ChromeIcons, CORNER, GRIP, IconLook, IconOpts, TOOL_GAP, TOOL_PAD_L, TOOL_PAD_R, WindowButtons, WindowWords, chrome_hit, chrome_icons, grip, tool_action_width};
pub use curve_edit::{CurveEdit, bezier_point, curve_edit};
pub use slider::{slider, slider_value};
pub use series::{Series, SeriesResp, series_graph, series_lines};
pub use point_list::{PointListEdit, point_list_edit};
pub use edit::MemoryClipboard;
pub use icon::Icon;
pub use field::{FieldLook, FieldOpts, FieldResp};
pub use rule::Rule;
pub use select::{SelectOpts, SelectResp, TabMenuResp, TabMenuRow};
pub use group::GroupResp;
pub use row::{INDICATOR_W, ImmediateRow, LIST_PAD, LIST_ROW, SelectionRow};
pub use selector::{MARK_SIZE, MarkOpts, Selector, SelectorOpts};
pub use list::{ListRow, PLOT_H, PartOpts, ROW_GAP, RowOpts, SHARE_MIN, SWATCH_W, WIDTH_MIN};
pub use menu::{MenuOpts, MenuResp, Trigger};
pub use orbit::OrbitView;
pub use split::SplitOpts;
pub use number::{NumberOpts, NumberSpec};
pub use scroll::{ARROW, GUTTER, ScrollOpts, ScrollResp, THUMB_MIN, THUMB_W, WHEEL_STEP, arrows_shown, scroll_style};
pub use fold::FoldOpts;
pub use search_list::{SearchItem, SearchListOpts, SearchListResp, matching};
pub use record_browser::{BrowserResp, BrowserState, BrowserWords, GROUPS_W, Group, PAGE_MIN, Pane, Property, RECORDS_W, Record, WIDE_MIN};
pub use list_line::{LINE_ACTION_W, LINE_END_W, LINE_NEW_W, LineAction, LineEnd, ListLine, ListLineResp};
pub use page::PageHeadResp;
pub use section::ACTIONS_GAP;
pub use help::{HELP_MARK_W, HelpResp, HelpText, SMALL_ICON, help_anchor, help_label};
pub use id::Id;
pub use input::Input;
pub use tab::{TabLook, TabOpts, choice_style, details_style, strip_style};
pub use text::{ADVANCE_EM, ASCENT_EM, BODY_LINE, DESCENT_EM, XHEIGHT_EM, TextLook, Tone, cells, cells_of, ellipsize, ellipsize_start, text_width, wrap_lines, wrap_lines_after};
pub use template::{GripResp, Part, SPLIT_GRIP_W, StagePlan, StageResp};
pub use theme::{Theme, mix};
pub use value::{ValueResp, ValueRow, value_grid};
pub use ui::{CanvasKeys, Resp, TIP_DELAY, Ui};
pub use widgets::{ActionLook, ActionOpts, TOGGLE_H, TOGGLE_W, ToggleOpts};
