//! Lazer-inspired dark shell colors.

use crate::render::Rgb;

pub const BG: Rgb = Rgb::new(18, 18, 24);
pub const BG_PANEL: Rgb = Rgb::new(28, 28, 36);
pub const BG_CARD: Rgb = Rgb::new(36, 36, 46);
pub const BG_CARD_SEL: Rgb = Rgb::new(245, 245, 250);
pub const BG_OVERLAY: Rgb = Rgb::new(22, 20, 28);
pub const BG_SIDEBAR: Rgb = Rgb::new(32, 30, 40);

pub const TEXT: Rgb = Rgb::new(240, 240, 245);
pub const TEXT_DIM: Rgb = Rgb::new(140, 140, 155);
pub const TEXT_ON_LIGHT: Rgb = Rgb::new(28, 28, 36);
pub const ACCENT: Rgb = Rgb::new(102, 191, 255);

pub const PINK: Rgb = Rgb::new(240, 80, 140);
pub const GREEN: Rgb = Rgb::new(80, 200, 120);
pub const BLUE: Rgb = Rgb::new(70, 150, 255);
pub const PURPLE: Rgb = Rgb::new(160, 100, 255);
pub const GOLD: Rgb = Rgb::new(255, 203, 0);
pub const ORANGE: Rgb = Rgb::new(255, 140, 60);

pub fn grade_rgb(g: &str) -> Rgb {
    match g.chars().next() {
        Some('S') => Rgb::new(240, 80, 200),
        Some('A') => GREEN,
        Some('B') => ACCENT,
        Some('C') => GOLD,
        Some('D') => PINK,
        _ => TEXT,
    }
}

pub fn od_tint(od: f32) -> Rgb {
    if od < 2.0 {
        GREEN
    } else if od < 4.0 {
        ACCENT
    } else if od < 6.0 {
        GOLD
    } else {
        PINK
    }
}
