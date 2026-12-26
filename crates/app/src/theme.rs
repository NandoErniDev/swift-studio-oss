//! Colours for the editor and the chrome. Quiet, high contrast, no gradients.

use gpui::{Hsla, rgb};

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub dark: bool,
    pub bg: Hsla,
    pub bg_gutter: Hsla,
    pub bg_current_line: Hsla,
    pub bg_selection: Hsla,
    pub text: Hsla,
    pub dim: Hsla,
    pub caret: Hsla,
    pub keyword: Hsla,
    pub type_name: Hsla,
    pub string: Hsla,
    pub number: Hsla,
    pub comment: Hsla,
    pub attribute: Hsla,
    pub function: Hsla,
    pub property: Hsla,
    pub accent: Hsla,
    pub error: Hsla,
    pub find_match: Hsla,
    pub find_current: Hsla,
    pub border: Hsla,
    pub chrome: Hsla,
}

impl Theme {
    pub fn dark() -> Self {
        Self {
            dark: true,
            bg: rgb(0x1b1b1f).into(),
            bg_gutter: rgb(0x1b1b1f).into(),
            bg_current_line: rgb(0x232329).into(),
            bg_selection: rgb(0x35507a).into(),
            text: rgb(0xd8d8dc).into(),
            dim: rgb(0x6b6b75).into(),
            caret: rgb(0xeaeaf0).into(),
            keyword: rgb(0xc792ea).into(),
            type_name: rgb(0x7fd1c4).into(),
            string: rgb(0xa8d489).into(),
            number: rgb(0xe0b16b).into(),
            comment: rgb(0x6a7080).into(),
            attribute: rgb(0xdca561).into(),
            function: rgb(0x8cbcf5).into(),
            property: rgb(0xb4c7dc).into(),
            accent: rgb(0x6c9ef8).into(),
            error: rgb(0xe86a6a).into(),
            find_match: rgb(0x3a4466).into(),
            find_current: rgb(0x5a6a2f).into(),
            border: rgb(0x2c2c33).into(),
            chrome: rgb(0x202024).into(),
        }
    }

    pub fn light() -> Self {
        Self {
            dark: false,
            bg: rgb(0xfbfbfc).into(),
            bg_gutter: rgb(0xfbfbfc).into(),
            bg_current_line: rgb(0xf2f3f5).into(),
            bg_selection: rgb(0xcbdcf4).into(),
            text: rgb(0x23252b).into(),
            dim: rgb(0x8b8f98).into(),
            caret: rgb(0x1a1c21).into(),
            keyword: rgb(0x8b3fbf).into(),
            type_name: rgb(0x1a7f76).into(),
            string: rgb(0x2f7a3e).into(),
            number: rgb(0xa2601a).into(),
            comment: rgb(0x8a8f98).into(),
            attribute: rgb(0x9a6412).into(),
            function: rgb(0x1f5fbf).into(),
            property: rgb(0x3d4759).into(),
            accent: rgb(0x2a6ff0).into(),
            error: rgb(0xc43838).into(),
            find_match: rgb(0xf4e2a1).into(),
            find_current: rgb(0xf5c26b).into(),
            border: rgb(0xe2e3e7).into(),
            chrome: rgb(0xf4f4f6).into(),
        }
    }

    pub fn color_for(&self, kind: crate::highlight::Kind) -> Hsla {
        use crate::highlight::Kind;
        match kind {
            Kind::Plain => self.text,
            Kind::Keyword => self.keyword,
            Kind::Type => self.type_name,
            Kind::String => self.string,
            Kind::Number => self.number,
            Kind::Comment => self.comment,
            Kind::Attribute => self.attribute,
            Kind::Function => self.function,
            Kind::Property => self.property,
        }
    }
}
