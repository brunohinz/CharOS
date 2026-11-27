//! Cores do CharOS. Cada tema é um "fósforo" de monitor antigo: fundo, tom apagado,
//! tom principal, tom brilhante e cor de alerta.

use ratatui::style::{Color, Style};
use std::sync::atomic::{AtomicBool, Ordering};

pub type Rgb = (u8, u8, u8);

/// Se o terminal aceita cor de 24 bits. Senão, as cores são aproximadas para a paleta de 256.
pub static TRUECOLOR: AtomicBool = AtomicBool::new(true);

pub struct Theme {
    pub name: &'static str,
    pub bg: Rgb,
    pub dim: Rgb,
    pub base: Rgb,
    pub bright: Rgb,
    pub alert: Rgb,
}

pub static THEMES: [Theme; 5] = [
    Theme { name: "Fósforo verde", bg: (3, 9, 5), dim: (22, 92, 46), base: (64, 255, 128), bright: (205, 255, 215), alert: (255, 90, 80) },
    Theme { name: "Âmbar", bg: (11, 7, 2), dim: (112, 72, 4), base: (255, 178, 20), bright: (255, 232, 170), alert: (255, 80, 60) },
    Theme { name: "Ciano", bg: (2, 7, 12), dim: (4, 78, 108), base: (40, 220, 255), bright: (200, 250, 255), alert: (255, 90, 120) },
    Theme { name: "Magenta", bg: (10, 2, 10), dim: (100, 22, 90), base: (255, 70, 220), bright: (255, 205, 250), alert: (255, 210, 60) },
    Theme { name: "Papel", bg: (9, 9, 9), dim: (92, 92, 92), base: (218, 218, 218), bright: (255, 255, 255), alert: (255, 90, 80) },
];

pub fn detect() {
    let get = |k: &str| std::env::var(k).unwrap_or_default().to_lowercase();
    let forced = get("CHAROS_TRUECOLOR");
    let on = if !forced.is_empty() {
        forced == "1" || forced == "yes" || forced == "sim"
    } else if get("TERM_PROGRAM") == "apple_terminal" {
        false
    } else {
        let ct = get("COLORTERM");
        let term = get("TERM");
        ct.contains("truecolor")
            || ct.contains("24bit")
            || ["foot", "kitty", "alacritty", "wezterm", "ghostty", "direct"].iter().any(|t| term.contains(t))
    };
    TRUECOLOR.store(on, Ordering::Relaxed);
}

pub fn color(c: Rgb) -> Color {
    if TRUECOLOR.load(Ordering::Relaxed) {
        Color::Rgb(c.0, c.1, c.2)
    } else {
        Color::Indexed(ansi256(c))
    }
}

pub fn fg(c: Rgb) -> Style {
    Style::new().fg(color(c))
}

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    (l(a.0, b.0), l(a.1, b.1), l(a.2, b.2))
}

fn ansi256((r, g, b): Rgb) -> u8 {
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    if mx - mn < 12 {
        let avg = (r as u16 + g as u16 + b as u16) / 3;
        if avg < 8 {
            return 16;
        }
        if avg > 246 {
            return 231;
        }
        return 232 + ((avg - 8) * 24 / 239).min(23) as u8;
    }
    let q = |v: u8| ((v as u16 * 5 + 127) / 255) as u8;
    16 + 36 * q(r) + 6 * q(g) + q(b)
}
