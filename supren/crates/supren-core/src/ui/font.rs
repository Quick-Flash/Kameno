/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embedded_graphics::{
    mono_font::{MonoFont, MonoTextStyle, MonoTextStyleBuilder, ascii::*},
    pixelcolor::BinaryColor,
    prelude::*,
    text::{Alignment, Baseline, LineHeight, Text, TextStyle, TextStyleBuilder},
};

use crate::ui::display::DISPLAY_WIDTH;

#[derive(Clone, Copy)]
pub enum Font {
    ExtraExtraSmall,
    ExtraSmall,
    Small,
    MediumSmall,
    Medium,
    MediumLarge,
    Large,
    LargeBold,
    Header,
}

impl Font {
    pub fn get_font(&self) -> &'static MonoFont<'static> {
        match self {
            Font::ExtraExtraSmall => &FONT_4X6,
            Font::ExtraSmall => &FONT_5X7,
            Font::Small => &FONT_5X8,
            Font::MediumSmall => &FONT_6X9,
            Font::Medium => &FONT_6X10,
            Font::MediumLarge => &FONT_6X12,
            Font::Large => &FONT_6X13,
            Font::LargeBold => &FONT_6X13_BOLD,
            Font::Header => &FONT_10X20,
        }
    }

    pub fn line_height(&self, spacing: i32) -> i32 {
        self.get_font().character_size.height as i32 + spacing
    }
}

pub struct TextLayout<'a, D> {
    disp: &'a mut D,
    font: Font,
    alignment: Alignment,
    baseline: Baseline,
    spacing: i32,
    x: i32,
    y: i32,
    text_color: BinaryColor,
    // Cached styles
    char_style: MonoTextStyle<'static, BinaryColor>,
    text_style: TextStyle,
}

impl<'a, D> TextLayout<'a, D>
where
    D: DrawTarget<Color = BinaryColor>,
{
    pub fn new(
        disp: &'a mut D,
        font: Font,
        alignment: Alignment,
        baseline: Baseline,
        spacing: i32,
        start_y: i32,
    ) -> Self {
        let text_color = BinaryColor::On;
        let char_style = MonoTextStyleBuilder::new()
            .font(font.get_font())
            .text_color(text_color)
            .build();

        let text_style = TextStyleBuilder::new()
            .alignment(alignment)
            .baseline(baseline)
            .line_height(LineHeight::Pixels(spacing as u32)) // This only affects multi-line text
            .build();

        Self {
            disp,
            font,
            alignment,
            baseline,
            spacing,
            x: 0,
            y: start_y, // Use start_y directly for predictability
            text_color,
            char_style,
            text_style,
        }
    }

    #[inline]
    pub fn text_newline(&mut self, text: &str) {
        // Use cached styles
        let anchor = match self.alignment {
            Alignment::Left => Point::new(0, self.y),
            Alignment::Center => Point::new(DISPLAY_WIDTH / 2, self.y),
            Alignment::Right => Point::new(DISPLAY_WIDTH, self.y),
        };

        Text::with_text_style(text, anchor, self.char_style, self.text_style)
            .draw(self.disp)
            .ok();

        // Reset X and increment Y
        self.x = 0;
        self.y += self.font.line_height(self.spacing);
    }

    #[inline]
    pub fn text_no_newline(&mut self, text: &str) {
        // Use cached styles
        let anchor = match self.alignment {
            Alignment::Left => Point::new(self.x, self.y),
            Alignment::Center => Point::new(DISPLAY_WIDTH / 2, self.y),
            Alignment::Right => Point::new(DISPLAY_WIDTH, self.y),
        };

        Text::with_text_style(text, anchor, self.char_style, self.text_style)
            .draw(self.disp)
            .ok();

        // Advance X cursor by text width
        self.x += self.font.get_font().character_size.width as i32 * text.len() as i32;
    }

    #[inline]
    pub fn add_space(&mut self) {
        self.y += self.font.line_height(self.spacing);
    }

    #[inline]
    pub fn set_spacing(&mut self, spacing: i32) {
        self.spacing = spacing;
    }

    #[inline]
    pub fn set_font(&mut self, font_size: Font) {
        self.font = font_size;

        self.char_style = MonoTextStyleBuilder::new()
            .font(self.font.get_font())
            .text_color(self.text_color)
            .build();
    }

    #[inline]
    pub fn set_alignment(&mut self, alignment: Alignment) {
        self.alignment = alignment;

        self.text_style = TextStyleBuilder::new()
            .alignment(self.alignment)
            .baseline(self.baseline)
            .line_height(LineHeight::Pixels(self.spacing as u32))
            .build();
    }
}
