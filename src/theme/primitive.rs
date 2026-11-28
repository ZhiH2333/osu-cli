//! Primitive design tokens — raw values with no semantic meaning.

use ratatui::style::Color;

#[derive(Debug, Clone, Copy)]
pub struct PrimitiveColors {
    pub bg: Color,
    pub panel: Color,
    pub rule: Color,
    pub gray: Color,
    pub white: Color,
    pub sky: Color,
    pub gold: Color,
    #[allow(dead_code)]
    pub purple: Color,
    pub green: Color,
    pub orange: Color,
    pub red: Color,
    pub sel_bg: Color,
    #[allow(dead_code)]
    pub black: Color,
}

impl Default for PrimitiveColors {
    fn default() -> Self {
        Self {
            bg: Color::Rgb(18, 24, 30),
            panel: Color::Rgb(28, 28, 36),
            rule: Color::Rgb(52, 44, 64),
            gray: Color::Rgb(130, 130, 130),
            white: Color::Rgb(235, 235, 235),
            sky: Color::Rgb(102, 191, 255),
            gold: Color::Rgb(255, 203, 0),
            purple: Color::Rgb(200, 122, 255),
            green: Color::Rgb(0, 228, 48),
            orange: Color::Rgb(255, 161, 0),
            red: Color::Rgb(230, 41, 55),
            sel_bg: Color::Rgb(70, 55, 80),
            black: Color::Rgb(0, 0, 0),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PrimitiveSpace {
    pub column_width: u16,
    pub column_gap: u16,
    pub receptor_row_height: u16,
    pub note_height: u16,
    pub hud_height: u16,
}

impl Default for PrimitiveSpace {
    fn default() -> Self {
        Self {
            column_width: 9,
            column_gap: 0,
            receptor_row_height: 1,
            note_height: 1,
            hud_height: 3,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Primitives {
    pub colors: PrimitiveColors,
    pub space: PrimitiveSpace,
}
