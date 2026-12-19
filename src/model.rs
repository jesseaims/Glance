//! Cosa mostra l'overlay: righe e celle già formattate. Lo usano sia l'overlay Direct2D
//! sia l'anteprima nella finestra impostazioni, così le due cose non divergono mai.

use crate::config::{ComponentCfg, Config};
use crate::hardware::{Caps, Hardware};
use crate::sensors::{Fan, Reading, Snapshot};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellState {
    Normal,
    Warn,
    Crit,
    /// Dato non disponibile (es. manca PawnIO): si mostra "—".
    Absent,
}

#[derive(Clone, Debug)]
pub struct Cell {
    pub value: String,
    pub unit: String,
    pub state: CellState,
}

/// Colonne in ordine fisso, così i valori restano allineati riga per riga.
pub const COLUMNS: usize = 6;
pub const COL_USAGE: usize = 0;
pub const COL_TEMP: usize = 1;

#[derive(Clone, Debug)]
pub struct Row {
    pub id: String,
    pub label: String,
    pub cells: [Option<Cell>; COLUMNS],
    /// Percentuale d'uso per la barra sotto la riga.
    pub usage: Option<f32>,
}

fn absent() -> Cell {
    Cell { value: "—".into(), unit: String::new(), state: CellState::Absent }
}

fn cell(v: Option<f32>, fmt: impl Fn(f32) -> (String, String)) -> Cell {
    match v {
        Some(x) => {
            let (value, unit) = fmt(x);
            Cell { value, unit, state: CellState::Normal }
        }
        None => absent(),
    }
}

fn offered(caps: &Caps, drv: &Caps, f: impl Fn(&Caps) -> bool) -> bool {
    f(caps) || f(drv)
}

pub fn rows(cfg: &Config, hw: &Hardware, snap: &Snapshot) -> Vec<Row> {
    let empty = Reading::default();
    cfg.components
        .iter()
        .filter(|c| c.is_visible())
        .filter_map(|c| {
            let comp = hw.component(&c.id)?;
            let r = snap.get(&c.id).unwrap_or(&empty);
            let mut row = row(c, &comp.caps, &comp.needs_driver, r);
            if cfg.show_model && c.label == comp.default_label {
                row.label = comp.short_name.clone();
            }
            Some(row)
        })
        .filter(|r| r.cells.iter().any(|c| c.is_some()))
        .collect()
}

fn row(c: &ComponentCfg, caps: &Caps, drv: &Caps, r: &Reading) -> Row {
    let mut cells: [Option<Cell>; COLUMNS] = Default::default();
    if c.usage && offered(caps, drv, |k| k.usage) {
        cells[COL_USAGE] = Some(cell(r.usage, |v| (format!("{:.0}", v), "%".into())));
    }
    if c.temp && offered(caps, drv, |k| k.temp) {
        let mut t = cell(r.temp, |v| (format!("{:.0}", v), "°".into()));
        if let Some(v) = r.temp {
            t.state = if v >= c.crit {
                CellState::Crit
            } else if v >= c.warn {
                CellState::Warn
            } else {
                CellState::Normal
            };
        }
        cells[COL_TEMP] = Some(t);
    }
    if c.clock && offered(caps, drv, |k| k.clock) {
        cells[2] = Some(cell(r.clock, |mhz| (format!("{:.2}", mhz / 1000.0), "GHz".into())));
    }
    if c.memory && offered(caps, drv, |k| k.memory) {
        cells[3] = Some(cell(r.mem_used, |gb| (format!("{:.1}", gb), "GB".into())));
    }
    if c.power && offered(caps, drv, |k| k.power) {
        cells[4] = Some(cell(r.power, |w| (format!("{:.0}", w), "W".into())));
    }
    if c.fan && offered(caps, drv, |k| k.fan) {
        cells[5] = Some(match r.fan {
            Some(Fan::Rpm(v)) => Cell { value: format!("{:.0}", v), unit: "rpm".into(), state: CellState::Normal },
            Some(Fan::Percent(v)) => Cell { value: format!("{:.0}", v), unit: "% fan".into(), state: CellState::Normal },
            None => absent(),
        });
    }
    Row {
        id: c.id.clone(),
        label: c.label.clone(),
        usage: if cells[COL_USAGE].is_some() { r.usage } else { None },
        cells,
    }
}

/// Testi "più larghi possibili" per colonna: le colonne non cambiano larghezza a ogni aggiornamento.
pub fn column_template(col: usize) -> (&'static str, &'static str) {
    match col {
        0 => ("100", "%"),
        1 => ("100", "°"),
        2 => ("5.00", "GHz"),
        3 => ("88.8", "GB"),
        4 => ("888", "W"),
        _ => ("8888", "rpm"),
    }
}
