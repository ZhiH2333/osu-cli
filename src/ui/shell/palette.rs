//! Lazer-inspired dark shell colors.

use crate::render::Rgb;

pub const BG: Rgb = Rgb::new(14, 14, 20);
pub const BG_PANEL: Rgb = Rgb::new(26, 26, 34);
pub const BG_CARD: Rgb = Rgb::new(34, 34, 44);
/// Selected set/diff — dark accent, bright text (not near-white).
pub const BG_CARD_SEL: Rgb = Rgb::new(48, 58, 88);
pub const BG_DIFF: Rgb = Rgb::new(28, 42, 36);
pub const BG_DIFF_SEL: Rgb = Rgb::new(36, 72, 52);
pub const BG_OVERLAY: Rgb = Rgb::new(20, 18, 26);
pub const BG_SIDEBAR: Rgb = Rgb::new(30, 28, 38);

pub const TEXT: Rgb = Rgb::new(240, 240, 245);
pub const TEXT_DIM: Rgb = Rgb::new(150, 150, 165);
pub const TEXT_ON_LIGHT: Rgb = Rgb::new(20, 20, 28);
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
    star_rgb(od)
}

/// Approximate osu! difficulty colour spectrum by star rating.
pub fn star_rgb(stars: f32) -> Rgb {
    let s = stars.max(0.0);
    // Key stops used by osu! (simplified): blue → cyan → green → yellow → orange → red → purple
    let stops: [(f32, Rgb); 7] = [
        (0.0, Rgb::new(66, 144, 251)),
        (1.5, Rgb::new(79, 192, 255)),
        (2.0, Rgb::new(79, 255, 213)),
        (2.5, Rgb::new(124, 255, 79)),
        (3.75, Rgb::new(246, 255, 79)),
        (5.0, Rgb::new(255, 104, 104)),
        (6.5, Rgb::new(255, 78, 217)),
    ];
    if s >= stops[stops.len() - 1].0 {
        return stops[stops.len() - 1].1;
    }
    for i in 0..stops.len() - 1 {
        let (a, ca) = stops[i];
        let (b, cb) = stops[i + 1];
        if s >= a && s <= b {
            let t = if b > a { (s - a) / (b - a) } else { 0.0 };
            return Rgb::new(
                (f32::from(ca.r) + (f32::from(cb.r) - f32::from(ca.r)) * t) as u8,
                (f32::from(ca.g) + (f32::from(cb.g) - f32::from(ca.g)) * t) as u8,
                (f32::from(ca.b) + (f32::from(cb.b) - f32::from(ca.b)) * t) as u8,
            );
        }
    }
    stops[0].1
}
