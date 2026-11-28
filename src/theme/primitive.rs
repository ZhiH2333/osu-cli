//! Primitive design tokens — raw values with no semantic meaning.
//!
//! Palette inspired by `[RECOMMAND] R Skin v2.0` mania colours.

use ratatui::style::Color;

/// Raw color palette.
#[derive(Debug, Clone, Copy)]
pub struct PrimitiveColors {
    pub slate_950: Color,
    pub slate_900: Color,
    pub slate_700: Color,
    pub slate_400: Color,
    pub slate_100: Color,
    /// Skin Combo1 / accent pink.
    pub pink_400: Color,
    pub red_500: Color,
    pub blue_500: Color,
    pub cyan_400: Color,
    pub green_400: Color,
    pub yellow_400: Color,
    pub white: Color,
    pub black: Color,
}

impl Default for PrimitiveColors {
    fn default() -> Self {
        Self {
            slate_950: Color::Rgb(12, 12, 14),
            slate_900: Color::Rgb(28, 28, 32),
            slate_700: Color::Rgb(55, 55, 62),
            slate_400: Color::Rgb(140, 140, 150),
            slate_100: Color::Rgb(236, 236, 240),
            pink_400: Color::Rgb(255, 100, 250),
            red_500: Color::Rgb(255, 40, 40),
            blue_500: Color::Rgb(40, 90, 255),
            cyan_400: Color::Rgb(50, 230, 255),
            green_400: Color::Rgb(80, 220, 120),
            yellow_400: Color::Rgb(255, 212, 0),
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
            column_width: 7,
            column_gap: 1,
            receptor_row_height: 1,
            note_height: 1,
            hud_height: 4,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Primitives {
    pub colors: PrimitiveColors,
    pub space: PrimitiveSpace,
}
