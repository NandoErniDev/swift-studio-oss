//! Visual theme: quiet, dense, light and dark.

use gpui::{hsla, FontWeight, Hsla, Pixels, Rgba};

fn c(r: u32, g: u32, b: u32, a: f32) -> Hsla {
    Rgba {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a,
    }
    .into()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Light,
    Dark,
}

impl Mode {
    pub fn toggle(&mut self) {
        *self = match self {
            Mode::Light => Mode::Dark,
            Mode::Dark => Mode::Light,
        };
    }
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub mode: Mode,
    pub bg: Hsla,
    pub bg_raised: Hsla,
    pub bg_sunken: Hsla,
    pub bg_hover: Hsla,
    pub bg_active: Hsla,
    pub border: Hsla,
    pub text: Hsla,
    pub text_muted: Hsla,
    pub text_dim: Hsla,
    pub accent: Hsla,
    pub accent_soft: Hsla,
    pub selection: Hsla,
    pub current_line: Hsla,
    pub keyword: Hsla,
    pub type_name: Hsla,
    pub string: Hsla,
    pub number: Hsla,
    pub comment: Hsla,
    pub attribute: Hsla,
    pub function: Hsla,
    pub constant: Hsla,
    pub error: Hsla,
    pub warning: Hsla,
    pub caret: Hsla,
}

impl Theme {
    pub fn light() -> Self {
        Theme {
            mode: Mode::Light,
            bg: c(0xFB, 0xFB, 0xFA, 1.0),
            bg_raised: c(0xF2, 0xF2, 0xF0, 1.0),
            bg_sunken: c(0xEC, 0xEC, 0xEA, 1.0),
            bg_hover: c(0xE7, 0xE7, 0xE4, 1.0),
            bg_active: c(0xDD, 0xDD, 0xD9, 1.0),
            border: c(0xD8, 0xD8, 0xD3, 1.0),
            text: c(0x1D, 0x1D, 0x1F, 1.0),
            text_muted: c(0x6B, 0x6B, 0x70, 1.0),
            text_dim: c(0x9A, 0x9A, 0x9E, 1.0),
            accent: c(0x0A, 0x84, 0xFF, 1.0),
            accent_soft: c(0x0A, 0x84, 0xFF, 0.18),
            selection: c(0x0A, 0x84, 0xFF, 0.20),
            current_line: c(0x00, 0x00, 0x00, 0.035),
            keyword: c(0xA6, 0x26, 0xA8, 1.0),
            type_name: c(0x1C, 0x6E, 0xA8, 1.0),
            string: c(0xB4, 0x3A, 0x28, 1.0),
            number: c(0x38, 0x78, 0x2F, 1.0),
            comment: c(0x8A, 0x8A, 0x82, 1.0),
            attribute: c(0xB0, 0x6A, 0x1C, 1.0),
            function: c(0x2A, 0x5E, 0xB8, 1.0),
            constant: c(0x1C, 0x6E, 0xA8, 1.0),
            error: c(0xD7, 0x3A, 0x2E, 1.0),
            warning: c(0xC2, 0x86, 0x00, 1.0),
            caret: c(0x0A, 0x84, 0xFF, 1.0),
        }
    }

    pub fn dark() -> Self {
        Theme {
            mode: Mode::Dark,
            bg: c(0x1B, 0x1C, 0x1E, 1.0),
            bg_raised: c(0x22, 0x23, 0x26, 1.0),
            bg_sunken: c(0x16, 0x17, 0x19, 1.0),
            bg_hover: c(0x2A, 0x2C, 0x30, 1.0),
            bg_active: c(0x33, 0x35, 0x3A, 1.0),
            border: c(0x30, 0x32, 0x36, 1.0),
            text: c(0xE6, 0xE6, 0xE3, 1.0),
            text_muted: c(0x9A, 0x9C, 0xA1, 1.0),
            text_dim: c(0x66, 0x68, 0x6E, 1.0),
            accent: c(0x4C, 0x9A, 0xFF, 1.0),
            accent_soft: c(0x4C, 0x9A, 0xFF, 0.22),
            selection: c(0x4C, 0x9A, 0xFF, 0.26),
            current_line: c(0xFF, 0xFF, 0xFF, 0.045),
            keyword: c(0xD8, 0x8B, 0xE0, 1.0),
            type_name: c(0x7F, 0xC1, 0xE8, 1.0),
            string: c(0xE8, 0x9B, 0x7F, 1.0),
            number: c(0xA8, 0xD4, 0x8A, 1.0),
            comment: c(0x76, 0x7A, 0x82, 1.0),
            attribute: c(0xE2, 0xB3, 0x6B, 1.0),
            function: c(0x8F, 0xC4, 0xF0, 1.0),
            constant: c(0x9E, 0xC9, 0xE8, 1.0),
            error: c(0xFF, 0x7A, 0x6E, 1.0),
            warning: c(0xE8, 0xC0, 0x5A, 1.0),
            caret: c(0x4C, 0x9A, 0xFF, 1.0),
        }
    }

    pub fn for_mode(mode: Mode) -> Self {
        match mode {
            Mode::Light => Theme::light(),
            Mode::Dark => Theme::dark(),
        }
    }

    pub fn line_height(&self) -> Pixels {
        gpui::px(20.0)
    }

    pub fn font_size(&self) -> Pixels {
        gpui::px(12.5)
    }

    pub fn ui_size(&self) -> Pixels {
        gpui::px(11.5)
    }

    pub fn weight_normal(&self) -> FontWeight {
        FontWeight::NORMAL
    }

    pub fn weight_medium(&self) -> FontWeight {
        FontWeight::MEDIUM
    }

    pub fn modulate(&self, color: Hsla, factor: f32) -> Hsla {
        let mut out = color;
        out.l = (out.l * factor).clamp(0.0, 1.0);
        out
    }

    pub fn selection_for(&self, muted: bool) -> Hsla {
        if muted {
            let mut s = self.selection;
            s.a *= 0.55;
            s
        } else {
            self.selection
        }
    }
}

pub fn highlight_color(theme: &Theme, k: crate::swift::Highlight) -> Hsla {
    use crate::swift::Highlight as H;
    match k {
        H::Keyword => theme.keyword,
        H::Type => theme.type_name,
        H::String => theme.string,
        H::Number => theme.number,
        H::Comment => theme.comment,
        H::Attribute => theme.attribute,
        H::Function => theme.function,
        H::Constant => theme.constant,
        H::Property => theme.text,
        H::Operator => theme.text_muted,
        H::Punctuation => theme.text_muted,
    }
}

#[allow(dead_code)]
pub fn accent_gradient() -> (Hsla, Hsla) {
    (hsla(210.0 / 360.0, 0.9, 0.5, 1.0), hsla(280.0 / 360.0, 0.6, 0.6, 1.0))
}
