//! The design system's values, the same as its tokens: the palette, the spacing scale and the roles that use it,
//! the sizes on a 4 px grid and the four fades. A widget takes its measures from here and never types a number
//! of its own, so a change of the system is a change of this file.
//!
//! A padding in a widget's `Style` counts the box's 1 px frame, which is drawn inside the box: a framed control
//! pads `FRAME + INSET`, a bare one `INSET`.

/// The palette: raw colours with no meaning, as `0xrrggbb`. Greys step evenly in perceived lightness (OKLab L),
/// amber and red sit on the same steps; `grey_0` is white and `grey_1000` black.
pub mod palette {
    pub const GREY_0: u32 = 0xffffff;
    pub const GREY_50: u32 = 0xf5f5f5;
    pub const GREY_100: u32 = 0xebebeb;
    pub const GREY_200: u32 = 0xcecece;
    pub const GREY_300: u32 = 0xb1b1b1;
    pub const GREY_400: u32 = 0x959595;
    pub const GREY_500: u32 = 0x7a7a7a;
    pub const GREY_600: u32 = 0x606060;
    pub const GREY_700: u32 = 0x484848;
    pub const GREY_800: u32 = 0x303030;
    pub const GREY_900: u32 = 0x1b1b1b;
    pub const GREY_950: u32 = 0x0f0f0f;
    pub const GREY_1000: u32 = 0x000000;

    pub const AMBER_50: u32 = 0xfaf4ee;
    pub const AMBER_100: u32 = 0xf8e8d8;
    pub const AMBER_200: u32 = 0xefc596;
    pub const AMBER_300: u32 = 0xe2a356;
    pub const AMBER_400: u32 = 0xcc8305;
    pub const AMBER_500: u32 = 0xa86b07;
    pub const AMBER_600: u32 = 0x865401;
    pub const AMBER_700: u32 = 0x653e00;
    pub const AMBER_800: u32 = 0x452901;
    pub const AMBER_900: u32 = 0x271602;
    pub const AMBER_950: u32 = 0x140e08;

    pub const RED_50: u32 = 0xfef2f0;
    pub const RED_100: u32 = 0xfee5e0;
    pub const RED_200: u32 = 0xfebab0;
    pub const RED_300: u32 = 0xff8b7b;
    pub const RED_400: u32 = 0xf55949;
    pub const RED_500: u32 = 0xdb2e23;
    pub const RED_600: u32 = 0xb70304;
    pub const RED_700: u32 = 0x8b0102;
    pub const RED_800: u32 = 0x5f0503;
    pub const RED_900: u32 = 0x310e0a;
    pub const RED_950: u32 = 0x170c0a;
}

/// Every frame, rule and track.
pub const FRAME: f32 = 1.0;

// The spacing scale: the only values a space may take.
pub const SPACE_2: f32 = 2.0;
pub const SPACE_4: f32 = 4.0;
pub const SPACE_8: f32 = 8.0;
pub const SPACE_12: f32 = 12.0;
pub const SPACE_24: f32 = 24.0;
pub const SPACE_32: f32 = 32.0;
pub const SPACE_48: f32 = 48.0;
pub const SPACE_64: f32 = 64.0;
pub const SPACE_96: f32 = 96.0;
pub const SPACE_128: f32 = 128.0;
pub const SPACE_192: f32 = 192.0;
pub const SPACE_256: f32 = 256.0;

// Spacing roles: what a space is for. Insets are inside a control, from its frame to its word.
// How a space is chosen: a padding inside a control is an INSET_*, a space between things of one group a GAP_*,
// between sections SECTION, between regions REGION; a size is one of the sizes on the 4 px grid. A measure that none
// of them stands for is a component measure below, named by its component, with why it has its value. No literal
// measure lives outside this file (tests/measures.rs). Drawn geometry inside a Paint and font metrics are not measures
// of the layout and stay where they are drawn.
pub const INSET_HAIR: f32 = SPACE_2;
pub const INSET_TIGHT: f32 = SPACE_4;
pub const INSET: f32 = SPACE_8;
pub const INSET_WIDE: f32 = SPACE_12;
pub const GAP_TIGHT: f32 = SPACE_4;
pub const GAP: f32 = SPACE_8;
pub const GAP_WIDE: f32 = SPACE_12;
pub const SECTION: f32 = SPACE_24;
pub const REGION: f32 = SPACE_48;

// Sizes, on a 4 px grid.
pub const SWATCH: f32 = 12.0;
pub const ICON: f32 = 16.0;
pub const CONTROL_COMPACT: f32 = 24.0;
pub const CONTROL: f32 = 28.0;
pub const ICON_SQUARE: f32 = 32.0;
pub const CONTROL_LARGE: f32 = 36.0;
pub const BAR: f32 = 40.0;
/// A small icon's square (`help::SMALL_ICON`), drawn one pixel per unit.
pub const ICON_SMALL: f32 = 12.0;
/// The widest a tooltip grows, frame included, before its text wraps.
pub const TIP_WIDTH: f32 = 384.0;

// Component measures: a measure that belongs to one component and that no size or role above stands for. Each says
// why it has its value; the component's module gives it its own name.

/// `Paint::Chevron`'s rows: 8 px wide and 5 tall.
pub const CHEVRON_W: f32 = 8.0;
pub const CHEVRON_H: f32 = 5.0;
/// The toggle's switch, 28 by 16, its square knob 8. 28 and a gap of 8 leave the word "off" in the 8 ch (57.6 px)
/// of a setting's field column.
pub const TOGGLE_W: f32 = 28.0;
pub const TOGGLE_H: f32 = 16.0;
pub const TOGGLE_KNOB: f32 = 8.0;
/// The stop action's square, centred in its `CONTROL_LARGE` box.
pub const STOP_SQUARE: f32 = 8.0;
/// The single selector's dot, centred in its outline.
pub const SELECTOR_DOT: f32 = 6.0;
/// The slider thumb's radius: the toggle's knob belongs to another control.
pub const SLIDER_THUMB_R: f32 = 6.0;
/// The curve editor's handle radius, and how near a press must fall to a handle to take it.
pub const CURVE_HANDLE_R: f32 = 5.0;
pub const CURVE_GRAB: f32 = 10.0;
/// The point list's points: a press within 8 px of one on either axis takes it, and a point is a 5 px square at rest
/// and a 7 px one under the pointer or selected (half a side beyond its centre pixel: 2 and 3).
pub const POINT_GRAB: f32 = 8.0;
pub const POINT_HALF: f32 = 2.0;
pub const POINT_HALF_LIT: f32 = 3.0;
/// The scrollbar's thumb: 3 px wide so that the 1 px track runs in its middle column, never shorter than 16.
pub const SCROLL_THUMB_W: f32 = 3.0;
pub const SCROLL_THUMB_MIN: f32 = 16.0;
/// A window with its own frame: the sizing bands along its sides are 5 px and its corners 8 x 8 (the launcher's
/// `.grip`, lines 94-103). They are hit areas, never drawn.
pub const WINDOW_GRIP: f32 = 5.0;
pub const WINDOW_CORNER: f32 = 8.0;
/// A list row's width and share columns at their least: 8 ch and 6 ch of the 12 px body (`min-width` in `ch`).
pub const LIST_WIDTH_MIN: f32 = 57.6;
pub const LIST_SHARE_MIN: f32 = 43.2;
/// The same columns in a list's legend and part heads, whose `ch` is of the 11 px small text: 8 ch and 6 ch. The
/// cells are right-aligned, so their right edges still meet the rows'.
pub const LIST_HEAD_WIDTH_MIN: f32 = 52.8;
pub const LIST_HEAD_SHARE_MIN: f32 = 39.6;
/// The height of a trend row's plot slot.
pub const TREND_PLOT_H: f32 = 32.0;
/// A list line's new-version slot, wide enough for an arrow and a version of eight characters in the small look,
/// and its action slot, wide enough for "Updating…" or a check and "Added".
pub const LINE_NEW_W: f32 = 72.0;
pub const LINE_ACTION_W: f32 = 64.0;
/// The record browser's three panes: the groups and records at their width, the page at its least.
pub const BROWSER_GROUPS_W: f32 = 240.0;
pub const BROWSER_RECORDS_W: f32 = 340.0;
pub const BROWSER_PAGE_MIN: f32 = 360.0;

// Fades: a colour at this opacity over the ground (`Theme::faded`).
/// A filled control under the pointer.
pub const FADE_LIT: f32 = 0.85;
/// Rows set back while one is being chosen; an absent row's swatch.
pub const FADE_DIM: f32 = 0.5;
/// Every disabled control. At 0.6 a disabled muted word keeps 3:1 on the dark ground (2.5:1 on the light one):
/// set back, still readable.
pub const FADE_DISABLED: f32 = 0.6;
/// The light fill under the pointer of a window button or a hover box.
pub const FADE_TINT: f32 = 0.08;
