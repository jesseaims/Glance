//! Colori e misure condivisi da overlay e anteprima (direzione "Manifesto svizzero").

use crate::config::{Config, Theme, parse_hex};

#[derive(Clone, Copy, Debug)]
pub struct Rgba(pub f32, pub f32, pub f32, pub f32);

impl Rgba {
    pub const fn hex(v: u32) -> Rgba {
        Rgba(((v >> 16) & 0xFF) as f32 / 255.0, ((v >> 8) & 0xFF) as f32 / 255.0, (v & 0xFF) as f32 / 255.0, 1.0)
    }
    pub fn alpha(self, a: f32) -> Rgba {
        Rgba(self.0, self.1, self.2, self.3 * a)
    }
}

pub const WARN: Rgba = Rgba::hex(0xF2B33D);
pub const CRIT: Rgba = Rgba::hex(0xFF5A4E);
pub const ACCENT_DEFAULT: Rgba = Rgba::hex(0x5B8CFF);

/// Tavolozza dell'overlay per il tema scelto.
pub struct Palette {
    pub ground: Rgba,
    pub text: Rgba,
    pub label: Rgba,
    pub unit: Rgba,
    pub absent: Rgba,
    pub bar: Rgba,
    pub accent: Rgba,
    pub warn: Rgba,
    pub crit: Rgba,
    pub divider: Rgba,
}

pub fn accent(cfg: &Config) -> Rgba {
    parse_hex(&cfg.accent)
        .map(|(r, g, b)| Rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0))
        .unwrap_or(ACCENT_DEFAULT)
}

pub fn palette(cfg: &Config) -> Palette {
    let accent = accent(cfg);
    match cfg.theme {
        Theme::Dark => Palette {
            ground: Rgba::hex(0x111214).alpha(cfg.bg_opacity),
            text: Rgba::hex(0xF1EFE9),
            label: Rgba::hex(0xB9B7B1),
            unit: Rgba::hex(0x9A9893),
            absent: Rgba::hex(0x7A7975),
            bar: accent.alpha(0.75),
            accent,
            warn: WARN,
            crit: CRIT,
            divider: Rgba::hex(0xF1EFE9).alpha(0.14),
        },
        Theme::Light => Palette {
            ground: Rgba::hex(0xF1EFE9).alpha(cfg.bg_opacity),
            text: Rgba::hex(0x111214),
            label: Rgba::hex(0x4A4946),
            unit: Rgba::hex(0x5E5D5A),
            absent: Rgba::hex(0x9A9893),
            bar: accent.alpha(0.85),
            accent,
            // Toni più scuri per restare leggibili su fondo chiaro.
            warn: Rgba::hex(0xB87A00),
            crit: Rgba::hex(0xD63A2F),
            divider: Rgba::hex(0x111214).alpha(0.14),
        },
    }
}

/// Misure di base dell'overlay a scala 1.0 e 96 DPI.
pub mod metrics {
    pub const VALUE: f32 = 16.0;
    pub const LABEL: f32 = 11.0;
    pub const UNIT: f32 = 10.5;
    pub const PAD_X: f32 = 12.0;
    pub const PAD_Y: f32 = 9.0;
    pub const ROW_GAP: f32 = 3.0;
    pub const COL_GAP: f32 = 12.0;
    pub const GROUP_GAP: f32 = 18.0;
    pub const BAR: f32 = 1.5;
    pub const RADIUS: f32 = 7.0;
}
