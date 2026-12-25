use rune::{color::hex, Color};
use rune_kit::{Kit, PaletteFocus, PaletteSeed};

pub const ACCENT: &str = "#5e6ad2";
pub const ACCENT_HOT: &str = "#8b9cff";
pub const DARK_BG: &str = "#08090a";
pub const DARK_FG: &str = "#f7f8f8";
pub const LIGHT_BG: &str = "#f7f8f8";
pub const LIGHT_FG: &str = "#17181a";

fn color(value: &str, fallback: Color) -> Color {
    hex(value).unwrap_or(fallback)
}

pub fn linear_kit(dark: bool) -> Kit {
    let (bg, fg) = if dark {
        (DARK_BG, DARK_FG)
    } else {
        (LIGHT_BG, LIGHT_FG)
    };
    let seed = PaletteSeed {
        bg: color(bg, Color::BLACK),
        fg: color(fg, Color::WHITE),
        accent: color(ACCENT, Color::WHITE),
    };
    Kit::from_palette_focus(seed, PaletteFocus::Accent)
}

pub fn accent() -> Color {
    color(ACCENT, Color::WHITE)
}

pub fn accent_hot() -> Color {
    color(ACCENT_HOT, Color::WHITE)
}

pub fn cyan() -> Color {
    color("#4dd0e1", Color::WHITE)
}

pub fn success() -> Color {
    color("#4cb782", Color::WHITE)
}

pub fn warning() -> Color {
    color("#f2c94c", Color::WHITE)
}

pub fn danger() -> Color {
    color("#eb5757", Color::WHITE)
}

pub fn violet() -> Color {
    color("#9b7ced", Color::WHITE)
}

pub fn with_alpha(mut color: Color, alpha: f32) -> Color {
    color.a = alpha;
    color
}
