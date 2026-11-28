//! Primitive design tokens — raw values with no semantic meaning.
//!
//! Clean dark mania palette: near-black field, bright column accents.

use ratatui::style::Color;

/// Raw color palette.
#[derive(Debug, Clone, Copy)]
pub struct PrimitiveColors {
    pub slate_950: Color,
    pub slate_900: Color,
    pub slate_700: Color,
    pub slate_400: Color,
    pub slate_100: Color,
    pub pink_400: Color,
    pub red_500: Color,
    pub blue_500: Color,
    pub cyan_400: Color,
    #[allow(dead_code)]
    pub green_400: Color,
    pub yellow_400: Color,
    pub white: Color,
    pub black: Color,
}

impl Default for PrimitiveColors {
    fn default() -> Self {
        Self {
            slate_950: Color::Rgb(8, 8, 10),
            slate_900: Color::Rgb(16, 16, 20),
            slate_700: Color::Rgb(42, 42, 50),
            slate_400: Color::Rgb(130, 130, 140),
            slate_100: Color::Rgb(232, 232, 238),
            pink_400: Color::Rgb(255, 120, 200),
            red_500: Color::Rgb(255, 70, 110),
            blue_500: Color::Rgb(90, 170, 255),
            cyan_400: Color::Rgb(120, 240, 255),
            green_400: Color::Rgb(100, 230, 160),
            yellow_400: Color::Rgb(255, 210, 80),
            white: Color::Rgb(255, 255, 255),
            black: Color::Rgb(0, 0, 0),
        }
    }
}

/// Spacing / sizing units (terminal cells).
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
            column_gap: 1,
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
