//! Impostazioni di Glance, salvate in %APPDATA%\Glance\config.json.
//!
//! Il file ha un solo scrittore alla volta: la finestra impostazioni quando è aperta,
//! altrimenti il processo principale (solo per la posizione trascinata e la visibilità).

use std::path::PathBuf;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::hardware::{ComponentKind, Hardware};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Layout {
    Vertical,
    Horizontal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Anchor {
    TopLeft,
    TopCenter,
    TopRight,
    MiddleLeft,
    MiddleRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
    /// Posizione libera, trascinata a mano: vedi `Config::custom_pos`.
    Custom,
}

impl Anchor {
    pub const GRID: [Anchor; 8] = [
        Anchor::TopLeft,
        Anchor::TopCenter,
        Anchor::TopRight,
        Anchor::MiddleLeft,
        Anchor::MiddleRight,
        Anchor::BottomLeft,
        Anchor::BottomCenter,
        Anchor::BottomRight,
    ];

    pub fn index(self) -> i32 {
        Self::GRID.iter().position(|a| *a == self).map(|i| i as i32).unwrap_or(-1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    Dark,
    Light,
}

/// Una voce dell'overlay. `id` è stabile: "cpu", "gpu", "ram", "mobo", "disk:<seriale>".
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ComponentCfg {
    pub id: String,
    pub label: String,
    pub enabled: bool,
    pub usage: bool,
    pub temp: bool,
    pub clock: bool,
    pub memory: bool,
    pub power: bool,
    pub fan: bool,
    /// Soglie di temperatura in °C: sopra `warn` il valore diventa arancione, sopra `crit` rosso.
    pub warn: f32,
    pub crit: f32,
}

impl Default for ComponentCfg {
    fn default() -> Self {
        Self {
            id: String::new(),
            label: String::new(),
            enabled: false,
            usage: true,
            temp: true,
            clock: false,
            memory: false,
            power: false,
            fan: false,
            warn: 70.0,
            crit: 85.0,
        }
    }
}

impl ComponentCfg {
    pub fn kind(&self) -> Option<ComponentKind> {
        ComponentKind::from_id(&self.id)
    }

    /// Ha senso mostrarla? Accesa e con almeno un dato selezionato.
    pub fn is_visible(&self) -> bool {
        self.enabled && (self.usage || self.temp || self.clock || self.memory || self.power || self.fan)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub version: u32,
    pub visible: bool,
    pub layout: Layout,
    /// Nome dispositivo del monitor (es. "\\.\DISPLAY2"); None = monitor principale.
    pub monitor: Option<String>,
    pub anchor: Anchor,
    /// Distanza dal bordo in pixel logici (96 DPI).
    pub margin: i32,
    /// Posizione libera relativa all'angolo in alto a sinistra del monitor, in pixel logici.
    pub custom_pos: (i32, i32),
    /// Scala dell'overlay, 0.8 – 2.0.
    pub scale: f32,
    /// Opacità dello sfondo, 0.0 – 1.0.
    pub bg_opacity: f32,
    pub theme: Theme,
    /// Colore di accento "#RRGGBB".
    pub accent: String,
    pub interval_ms: u32,
    /// Scorciatoia globale per mostrare/nascondere, es. "Ctrl+Shift+O". Vuota = nessuna.
    pub hotkey: String,
    pub autostart: bool,
    /// Lingua dell'interfaccia: "auto" (quella di Windows), "it" o "en".
    /// Le impostazioni salvate prima dell'inglese restano in italiano.
    #[serde(default = "lang_before_english")]
    pub lang: String,
    /// Nelle righe dell'overlay il modello ("RTX 3060 Ti") al posto del tipo ("GPU").
    /// Vale solo per le righe che non hai rinominato.
    pub show_model: bool,
    pub components: Vec<ComponentCfg>,
}

pub const ACCENT_DEFAULT: &str = "#8CA0BB";
/// Accento predefinito delle versioni precedenti, sostituito da quello del logo.
const ACCENT_OLD: &[&str] = &["#5B8CFF", "#7FD6B4"];
pub const INTERVALS: [u32; 4] = [250, 500, 1000, 2000];

impl Default for Config {
    fn default() -> Self {
        Self {
            version: 1,
            visible: true,
            layout: Layout::Vertical,
            monitor: None,
            anchor: Anchor::TopLeft,
            margin: 16,
            custom_pos: (40, 40),
            scale: 1.0,
            bg_opacity: 0.55,
            theme: Theme::Dark,
            accent: ACCENT_DEFAULT.to_string(),
            interval_ms: 1000,
            hotkey: "Ctrl+Shift+O".to_string(),
            autostart: false,
            lang: "auto".to_string(),
            show_model: false,
            components: Vec::new(),
        }
    }
}

fn lang_before_english() -> String {
    "it".to_string()
}

pub fn dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("Glance")
}

pub fn path() -> PathBuf {
    dir().join("config.json")
}

pub fn modified() -> Option<SystemTime> {
    std::fs::metadata(path()).and_then(|m| m.modified()).ok()
}

impl Config {
    pub fn load() -> Config {
        let mut cfg = std::fs::read_to_string(path())
            .ok()
            .and_then(|s| serde_json::from_str::<Config>(s.trim_start_matches('\u{feff}')).ok())
            .unwrap_or_default();
        cfg.sanitize();
        cfg
    }

    pub fn save(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(dir())?;
        let json = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        // Scrittura atomica: file temporaneo e poi rinomina, così il lettore non vede mai metà file.
        let tmp = dir().join("config.json.tmp");
        std::fs::write(&tmp, json)?;
        std::fs::rename(tmp, path())
    }

    fn sanitize(&mut self) {
        self.scale = self.scale.clamp(0.8, 2.0);
        self.bg_opacity = self.bg_opacity.clamp(0.0, 1.0);
        self.margin = self.margin.clamp(0, 400);
        if !INTERVALS.contains(&self.interval_ms) {
            self.interval_ms = 1000;
        }
        if parse_hex(&self.accent).is_none() || ACCENT_OLD.iter().any(|o| o.eq_ignore_ascii_case(&self.accent)) {
            self.accent = ACCENT_DEFAULT.to_string();
        }
    }

    /// Aggiunge le voci per i componenti appena rilevati, con valori predefiniti adatti al modello.
    /// Le voci di componenti non più presenti restano salvate ma non vengono mostrate.
    /// Restituisce true se la configurazione è cambiata.
    pub fn merge_hardware(&mut self, hw: &Hardware) -> bool {
        let mut changed = false;
        for comp in &hw.components {
            if let Some(existing) = self.components.iter_mut().find(|c| c.id == comp.id) {
                if existing.label.is_empty() {
                    existing.label = comp.default_label.clone();
                    changed = true;
                }
                continue;
            }
            let (warn, crit) = comp.default_thresholds;
            let enabled = matches!(comp.kind, ComponentKind::Cpu | ComponentKind::Gpu | ComponentKind::Ram);
            self.components.push(ComponentCfg {
                id: comp.id.clone(),
                label: comp.default_label.clone(),
                enabled,
                usage: comp.caps.usage,
                // Anche se serve PawnIO: l'overlay mostra "—" e le impostazioni spiegano perché.
                temp: comp.caps.temp || comp.needs_driver.temp,
                warn,
                crit,
                ..Default::default()
            });
            changed = true;
        }
        changed
    }
}

pub fn parse_hex(s: &str) -> Option<(u8, u8, u8)> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some(((v >> 16) as u8, (v >> 8) as u8, v as u8))
}
