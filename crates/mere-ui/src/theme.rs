
use mere_math::Color;

use crate::tokens::palette::*;
use crate::tokens::{FADE_DISABLED, FADE_TINT};

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Theme {
    pub ground: Color,
    pub line: Color,
    pub text: Color,
    pub fill: Color,
    pub on_fill: Color,
    pub muted: Color,
    pub warn: Color,
    pub grid: Color,
    pub track: Color,
    pub edge: Color,
    pub select: Color,
    pub select_text: Color,
    pub body: f32,
    pub small: f32,
}

impl Theme {
    pub fn dark() -> Theme {
        let text = Color::hex(GREY_100);
        Theme {
            ground: Color::hex(GREY_1000),
            line: Color::hex(GREY_800),
            text,
            fill: Color::hex(GREY_200),
            on_fill: Color::hex(GREY_1000),
            muted: Color::hex(GREY_400),
            warn: Color::hex(AMBER_300),
            grid: Color::hex(GREY_0).with_alpha(0.16),
            track: Color::hex(GREY_600),
            edge: Color::hex(GREY_700),
            select: Color::hex(GREY_700),
            select_text: text,
            body: 12.0,
            small: 11.0,
        }
    }

    pub fn light() -> Theme {
        let text = Color::hex(GREY_950);
        Theme {
            ground: Color::hex(GREY_50),
            line: Color::hex(GREY_200),
            text,
            fill: Color::hex(GREY_800),
            on_fill: Color::hex(GREY_50),
            muted: Color::hex(GREY_600),
            warn: Color::hex(AMBER_600),
            grid: Color::hex(GREY_1000).with_alpha(0.12),
            track: Color::hex(GREY_400),
            edge: Color::hex(GREY_300),
            select: Color::hex(GREY_300),
            select_text: text,
            body: 12.0,
            small: 11.0,
        }
    }

    pub fn faded(&self, c: Color, opacity: f32) -> Color {
        mix(c, opacity, self.ground)
    }

    pub fn disabled_if(&self, c: Color, disabled: bool) -> Color {
        if disabled { self.faded(c, FADE_DISABLED) } else { c }
    }

    pub fn tint(&self) -> Color {
        mix(self.text, FADE_TINT, self.ground)
    }
}

pub fn mix(top: Color, opacity: f32, under: Color) -> Color {
    let m = |a: f32, b: f32| a * opacity + b * (1.0 - opacity);
    Color { r: m(top.r, under.r), g: m(top.g, under.g), b: m(top.b, under.b), a: 1.0 }
}
