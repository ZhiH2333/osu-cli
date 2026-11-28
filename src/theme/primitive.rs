//! Primitive design tokens — raw values with no semantic meaning.

use ratatui::style::Color;

/// Raw color palette.
#[derive(Debug, Clone, Copy)]
pub struct PrimitiveColors {
    pub slate_950: Color,
    pub slate_900: Color,
    pub slate_700: Color,
    pub slate_400: Color,
    pub slate_100: Color,
    pub teal_400: Color,
    pub teal_300: Color,
    pub amber_400: Color,
    pub rose_400: Color,
    pub sky_400: Color,
    pub lime_400: Color,
    pub orange_400: Color,
    pub white: Color,
}

impl Default for PrimitiveColors {
    fn default() -> Self {
        Self {
            slate_950: Color::Rgb(10, 12, 16),
            slate_900: Color::Rgb(18, 22, 28),
            slate_700: Color::Rgb(55, 65, 81),
            slate_400: Color::Rgb(148, 163, 184),
            slate_100: Color::Rgb(241, 245, 249),
            teal_400: Color::Rgb(45, 212, 191),
            teal_300: Color::Rgb(94, 234, 212),
            amber_400: Color::Rgb(251, 191, 36),
            rose_400: Color::Rgb(251, 113, 133),
            sky_400: Color::Rgb(56, 189, 248),
            lime_400: Color::Rgb(163, 230, 53),
            orange_400: Color::Rgb(251, 146, 60),
            white: Color::Rgb(255, 255, 255),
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
            column_width: 5,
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
