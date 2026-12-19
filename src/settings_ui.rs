//! Finestra impostazioni (processo separato: `glance.exe --settings`).
//! Ogni modifica viene salvata subito e l'overlay si aggiorna dal vivo.
//! Chiudendo la finestra il processo termina: a finestra chiusa non costa nulla.

use crate::i18n::t;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, SW_SHOWNORMAL};
use windows::core::PCWSTR;

use crate::app::{HOST_CLASS, WM_RELOAD, WM_TOGGLE_MOVE};
use crate::config::{self, Anchor, ComponentCfg, Config, INTERVALS, Layout, Theme};
use crate::hardware::{self, ComponentKind, Hardware};
use crate::model::{self as om, CellState};
use crate::monitors::{self, Monitor};
use crate::sensors::{Hub, Snapshot, pawnio};
use crate::{SettingsWindow, autostart, hotkey, win};
use crate::{ComponentItem, MetricItem, MonitorItem, Pal, PreviewCell, PreviewRow};

struct State {
    cfg: Config,
    hw: Hardware,
    hub: Hub,
    snap: Snapshot,
    monitors: Vec<Monitor>,
    saved_at: Option<SystemTime>,
}

type Shared = Rc<RefCell<State>>;

pub fn run() {
    // Una sola finestra impostazioni alla volta.
    let name = win::wide("Local\\GlanceSettings");
    let _mutex = unsafe { windows::Win32::System::Threading::CreateMutexW(None, true, PCWSTR(name.as_ptr())) };
    if unsafe { windows::Win32::Foundation::GetLastError() } == windows::Win32::Foundation::ERROR_ALREADY_EXISTS {
        return;
    }

    let mut cfg = Config::load();
    crate::i18n::set(&cfg.lang);
    let hw = hardware::detect();
    if cfg.merge_hardware(&hw) {
        let _ = cfg.save();
    }
    let ui = match SettingsWindow::new() {
        Ok(ui) => ui,
        Err(_) => return,
    };
    let state: Shared = Rc::new(RefCell::new(State {
        cfg,
        hub: Hub::new(hw.clone()),
        hw,
        snap: Snapshot::new(),
        monitors: monitors::list(),
        saved_at: config::modified(),
    }));
    {
        let mut st = state.borrow_mut();
        // L'anteprima mostra sempre valori veri, anche se l'overlay è nascosto.
        let mut c = st.cfg.clone();
        c.visible = true;
        st.snap = st.hub.poll(&c);
    }
    ui.set_version(env!("CARGO_PKG_VERSION").into());
    ui.global::<crate::L>().set_en(crate::i18n::en());
    refresh(&ui, &state.borrow());
    wire(&ui, &state);
    // Scheda iniziale (usata anche per i controlli visivi): --tab 0|1|2
    let args: Vec<String> = std::env::args().collect();
    if let Some(t) = args.iter().position(|a| a == "--tab").and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()) {
        ui.set_tab(t);
    }
    if let Some(id) = args.iter().position(|a| a == "--select").and_then(|i| args.get(i + 1)) {
        ui.set_selected_id(id.as_str().into());
    }

    // Aggiorna l'anteprima con letture reali e ricarica la configurazione se cambia da fuori
    // (es. dopo aver trascinato l'overlay).
    let timer = slint::Timer::default();
    {
        let weak = ui.as_weak();
        let state = state.clone();
        timer.start(slint::TimerMode::Repeated, Duration::from_millis(1000), move || {
            let Some(ui) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let m = config::modified();
            if m.is_some() && m != st.saved_at {
                st.cfg = Config::load();
                st.saved_at = m;
            }
            let mut c = st.cfg.clone();
            c.visible = true;
            st.snap = st.hub.poll(&c);
            refresh(&ui, &st);
            ui.set_moving(grid_visible());
        });
    }
    let _ = ui.run();
}

/// La griglia a schermo intero è visibile solo durante lo spostamento dell'overlay.
fn grid_visible() -> bool {
    let class = win::wide(crate::app::GRID_CLASS);
    unsafe {
        FindWindowW(PCWSTR(class.as_ptr()), PCWSTR::null())
            .map(|h| windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(h).as_bool())
            .unwrap_or(false)
    }
}

fn notify_main(msg: u32, wp: usize) {
    let class = win::wide(HOST_CLASS);
    unsafe {
        if let Ok(h) = FindWindowW(PCWSTR(class.as_ptr()), PCWSTR::null()) {
            let _ = PostMessageW(Some(h), msg, WPARAM(wp), LPARAM(0));
        }
    }
}

/// Salva, avvisa l'overlay e ridisegna la finestra.
fn commit(ui: &SettingsWindow, st: &mut State) {
    let _ = st.cfg.save();
    st.saved_at = config::modified();
    notify_main(WM_RELOAD, 0);
    refresh(ui, st);
}

fn metric_list(c: &ComponentCfg, comp: &hardware::Component) -> Vec<MetricItem> {
    let mut out = Vec::new();
    let mut add = |key: &str, name: &str, on: bool, cap: bool, drv: bool| {
        if cap || drv {
            out.push(MetricItem { key: key.into(), name: name.into(), on, available: cap });
        }
    };
    let (caps, drv) = (comp.caps, comp.needs_driver);
    let mem_name = match comp.kind {
        ComponentKind::Gpu => "VRAM",
        _ => t("GB usati", "GB used"),
    };
    let fan_name = match comp.kind {
        ComponentKind::Mobo => t("Ventole", "Fans"),
        _ => t("Ventola", "Fan"),
    };
    add("usage", t("Uso", "Usage"), c.usage, caps.usage, drv.usage);
    add("temp", "Temp", c.temp, caps.temp, drv.temp);
    add("clock", "Clock", c.clock, caps.clock, drv.clock);
    add("memory", mem_name, c.memory, caps.memory, drv.memory);
    add("power", "Watt", c.power, caps.power, drv.power);
    add("fan", fan_name, c.fan, caps.fan, drv.fan);
    out
}

fn detail(comp: &hardware::Component, hw: &Hardware) -> String {
    match comp.kind {
        ComponentKind::Ram => match hw.memory_type {
            hardware::MemoryType::Ddr4 => format!("{} · {}", comp.model, t("senza sensore di temperatura", "no temperature sensor")),
            _ => comp.model.clone(),
        },
        ComponentKind::Disk if comp.system_disk => format!("{} · {}", comp.model, t("disco di sistema", "system disk")),
        _ => comp.model.clone(),
    }
}

fn anchor_text(a: Anchor) -> &'static str {
    match a {
        Anchor::TopLeft => t("In alto a sinistra. Clicca un riquadro per spostarlo.", "Top left. Click a cell to move it."),
        Anchor::TopCenter => t("In alto al centro. Clicca un riquadro per spostarlo.", "Top center. Click a cell to move it."),
        Anchor::TopRight => t("In alto a destra. Clicca un riquadro per spostarlo.", "Top right. Click a cell to move it."),
        Anchor::MiddleLeft => t("A metà, a sinistra. Clicca un riquadro per spostarlo.", "Middle left. Click a cell to move it."),
        Anchor::MiddleRight => t("A metà, a destra. Clicca un riquadro per spostarlo.", "Middle right. Click a cell to move it."),
        Anchor::BottomLeft => t("In basso a sinistra. Clicca un riquadro per spostarlo.", "Bottom left. Click a cell to move it."),
        Anchor::BottomCenter => t("In basso al centro. Clicca un riquadro per spostarlo.", "Bottom center. Click a cell to move it."),
        Anchor::BottomRight => t("In basso a destra. Clicca un riquadro per spostarlo.", "Bottom right. Click a cell to move it."),
        Anchor::Custom => t("Posizione libera, scelta trascinando. Clicca un riquadro per agganciarlo.", "Free position, set by dragging. Click a cell to snap it."),
    }
}

fn refresh(ui: &SettingsWindow, st: &State) {
    let cfg = &st.cfg;
    if let Some((r, g, b)) = config::parse_hex(&cfg.accent) {
        ui.global::<Pal>().set_accent(slint::Color::from_rgb_u8(r, g, b));
    }

    // Componenti presenti nel PC, nell'ordine scelto.
    let items: Vec<ComponentItem> = cfg
        .components
        .iter()
        .filter_map(|c| {
            let comp = st.hw.component(&c.id)?;
            Some(ComponentItem {
                id: c.id.clone().into(),
                label: c.label.clone().into(),
                model: comp.model.clone().into(),
                detail: detail(comp, &st.hw).into(),
                enabled: c.enabled,
                metrics: ModelRc::new(VecModel::from(metric_list(c, comp))),
                has_temp: comp.caps.temp || comp.needs_driver.temp,
                warn: c.warn.round() as i32,
                crit: c.crit.round() as i32,
            })
        })
        .collect();
    set_model(&ui.get_components(), items, |m| ui.set_components(m));

    // Anteprima: le stesse righe dell'overlay vero.
    let rows = om::rows(cfg, &st.hw, &st.snap);
    let mut cols = [false; om::COLUMNS];
    for r in &rows {
        for (i, c) in r.cells.iter().enumerate() {
            cols[i] |= c.is_some();
        }
    }
    let prows: Vec<PreviewRow> = rows
        .iter()
        .map(|r| PreviewRow {
            id: r.id.clone().into(),
            label: r.label.clone().into(),
            cells: ModelRc::new(VecModel::from(
                r.cells
                    .iter()
                    .map(|c| match c {
                        Some(c) => PreviewCell {
                            present: true,
                            value: c.value.clone().into(),
                            unit: c.unit.clone().into(),
                            state: match c.state {
                                CellState::Normal => 0,
                                CellState::Warn => 1,
                                CellState::Crit => 2,
                                CellState::Absent => 3,
                            },
                        },
                        None => PreviewCell::default(),
                    })
                    .collect::<Vec<_>>(),
            )),
            usage: r.usage.unwrap_or(0.0),
            has_usage: r.usage.is_some(),
        })
        .collect();
    ui.set_preview_rows(ModelRc::new(VecModel::from(prows)));
    ui.set_preview_cols(ModelRc::new(VecModel::from(cols.to_vec())));
    ui.set_preview_label_chars(rows.iter().map(|r| r.label.chars().count()).max().unwrap_or(3) as i32);

    let mon_items: Vec<MonitorItem> = st
        .monitors
        .iter()
        .map(|m| MonitorItem {
            name: m.name.clone().into(),
            aspect: (m.full.right - m.full.left) as f32 / (m.full.bottom - m.full.top).max(1) as f32,
        })
        .collect();
    let names: Vec<SharedString> = st
        .monitors
        .iter()
        .enumerate()
        .map(|(i, m)| format!("{} · {}", i + 1, m.name).into())
        .collect();
    let mon_index = monitor_index(st);
    ui.set_monitors(ModelRc::new(VecModel::from(mon_items)));
    ui.set_monitor_names(ModelRc::new(VecModel::from(names)));
    ui.set_monitor_index(mon_index as i32);

    ui.set_anchor(cfg.anchor.index());
    if let Some(m) = st.monitors.get(mon_index) {
        let w = (m.full.right - m.full.left) as f32 / m.dpi_scale;
        let h = (m.full.bottom - m.full.top) as f32 / m.dpi_scale;
        ui.set_custom_x(cfg.custom_pos.0 as f32 / w.max(1.0));
        ui.set_custom_y(cfg.custom_pos.1 as f32 / h.max(1.0));
    }
    ui.set_anchor_text(anchor_text(cfg.anchor).into());
    ui.set_layout_index(if cfg.layout == Layout::Horizontal { 1 } else { 0 });
    ui.set_scale(cfg.scale);
    ui.set_bg_opacity(cfg.bg_opacity);
    ui.set_margin(cfg.margin);
    ui.set_theme_index(if cfg.theme == Theme::Light { 1 } else { 0 });
    ui.set_name_index(if cfg.show_model { 1 } else { 0 });
    ui.set_lang_index(crate::i18n::LANGS.iter().position(|l| *l == cfg.lang).unwrap_or(0) as i32);
    ui.set_accent_hex(cfg.accent.to_uppercase().into());
    ui.set_interval_index(INTERVALS.iter().position(|v| *v == cfg.interval_ms).unwrap_or(2) as i32);
    ui.set_hotkey(cfg.hotkey.replace('+', " ").into());
    ui.set_autostart(cfg.autostart);
    ui.set_overlay_visible(cfg.visible);

    let status = st.hw.pawnio;
    ui.set_pawnio_ready(status == pawnio::Status::Ready);
    ui.set_pawnio_status(status.describe().into());
    ui.set_pawnio_hint(
        match status {
            pawnio::Status::NotInstalled => t(
                "Servono il driver PawnIO e l'avvio come amministratore: Glance li scarica e installa per te.",
                "They need the PawnIO driver and running as administrator: Glance downloads and installs it for you.",
            ),
            pawnio::Status::NeedsAdmin => t("PawnIO è installato: riavvia Glance come amministratore.", "PawnIO is installed: restart Glance as administrator."),
            pawnio::Status::MissingModules => t(
                "PawnIO è installato, ma mancano i suoi moduli: Glance li scarica per te.",
                "PawnIO is installed, but its modules are missing: Glance downloads them for you.",
            ),
            pawnio::Status::Ready => t("Temperature di CPU e scheda madre attive.", "CPU and motherboard temperatures are on."),
        }
        .into(),
    );
    ui.set_pawnio_action(
        match status {
            pawnio::Status::NotInstalled => t("Installa PawnIO", "Install PawnIO"),
            pawnio::Status::NeedsAdmin => t("Riavvia come amministratore", "Restart as administrator"),
            _ => t("Scarica i moduli", "Download modules"),
        }
        .into(),
    );
    let needed = status != pawnio::Status::Ready
        && st.hw.components.iter().any(|c| {
            let d = c.needs_driver;
            d.temp || d.power || d.fan
        });
    ui.set_pawnio_needed(needed);
}

/// Aggiorna un modello solo dove cambia: le righe non si ricreano e il focus non si perde.
fn set_model(current: &ModelRc<ComponentItem>, items: Vec<ComponentItem>, set: impl FnOnce(ModelRc<ComponentItem>)) {
    if let Some(vm) = current.as_any().downcast_ref::<VecModel<ComponentItem>>()
        && vm.row_count() == items.len()
    {
        for (i, it) in items.into_iter().enumerate() {
            let old = vm.row_data(i).unwrap();
            if !same_item(&old, &it) {
                vm.set_row_data(i, it);
            }
        }
        return;
    }
    set(ModelRc::new(VecModel::from(items)));
}

fn same_item(a: &ComponentItem, b: &ComponentItem) -> bool {
    a.id == b.id
        && a.label == b.label
        && a.detail == b.detail
        && a.enabled == b.enabled
        && a.warn == b.warn
        && a.crit == b.crit
        && a.metrics.row_count() == b.metrics.row_count()
        && a.metrics.iter().zip(b.metrics.iter()).all(|(x, y)| x == y)
}

fn monitor_index(st: &State) -> usize {
    st.cfg
        .monitor
        .as_deref()
        .and_then(|d| st.monitors.iter().position(|m| m.device == d))
        .or_else(|| st.monitors.iter().position(|m| m.primary))
        .unwrap_or(0)
}

fn open_url(url: &str) {
    let verb = win::wide("open");
    let target = win::wide(url);
    unsafe {
        ShellExecuteW(None, PCWSTR(verb.as_ptr()), PCWSTR(target.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    }
}

fn wire(ui: &SettingsWindow, state: &Shared) {
    // Registra una callback che modifica la configurazione e salva.
    macro_rules! on {
        ($setter:ident, |$st:ident, $ui:ident $(, $arg:ident : $t:ty)*| $body:block) => {{
            let weak = ui.as_weak();
            let state = state.clone();
            ui.$setter(move |$($arg: $t),*| {
                let Some($ui) = weak.upgrade() else { return };
                let mut guard = state.borrow_mut();
                let $st: &mut State = &mut guard;
                $body
            });
        }};
    }
    fn comp<'a>(st: &'a mut State, id: &str) -> Option<&'a mut ComponentCfg> {
        st.cfg.components.iter_mut().find(|c| c.id == id)
    }

    on!(on_toggle_visible, |st, ui, v: bool| {
        st.cfg.visible = v;
        commit(&ui, st);
    });
    on!(on_toggle_component, |st, ui, id: SharedString, v: bool| {
        if let Some(c) = comp(st, &id) {
            c.enabled = v;
        }
        commit(&ui, st);
    });
    on!(on_toggle_metric, |st, ui, id: SharedString, key: SharedString, v: bool| {
        if let Some(c) = comp(st, &id) {
            match key.as_str() {
                "usage" => c.usage = v,
                "temp" => c.temp = v,
                "clock" => c.clock = v,
                "memory" => c.memory = v,
                "power" => c.power = v,
                "fan" => c.fan = v,
                _ => {}
            }
            // Attivare un dato accende anche il componente.
            if v {
                c.enabled = true;
            }
        }
        commit(&ui, st);
    });
    on!(on_rename, |st, ui, id: SharedString, text: SharedString| {
        let t = text.trim();
        if let Some(c) = comp(st, &id)
            && !t.is_empty()
        {
            c.label = t.chars().take(10).collect();
        }
        commit(&ui, st);
    });
    on!(on_set_thresholds, |st, ui, id: SharedString, warn: i32, crit: i32| {
        if let Some(c) = comp(st, &id) {
            c.warn = warn.clamp(20, 120) as f32;
            c.crit = crit.clamp(21, 125).max(warn + 1) as f32;
        }
        commit(&ui, st);
    });
    on!(on_move_component, |st, ui, id: SharedString, dir: i32| {
        // Sposta tra i componenti visibili in questo PC, saltando quelli non presenti.
        let present: Vec<usize> = st
            .cfg
            .components
            .iter()
            .enumerate()
            .filter(|(_, c)| st.hw.component(&c.id).is_some())
            .map(|(i, _)| i)
            .collect();
        if let Some(p) = present.iter().position(|&i| st.cfg.components[i].id == id.as_str()) {
            let q = p as i32 + dir;
            if q >= 0 && (q as usize) < present.len() {
                st.cfg.components.swap(present[p], present[q as usize]);
            }
        }
        commit(&ui, st);
    });
    on!(on_set_monitor, |st, ui, i: i32| {
        if let Some(m) = st.monitors.get(i as usize) {
            st.cfg.monitor = Some(m.device.clone());
        }
        commit(&ui, st);
    });
    on!(on_set_anchor, |st, ui, i: i32| {
        if let Some(a) = Anchor::GRID.get(i as usize) {
            st.cfg.anchor = *a;
        }
        commit(&ui, st);
    });
    on!(on_set_layout, |st, ui, i: i32| {
        st.cfg.layout = if i == 1 { Layout::Horizontal } else { Layout::Vertical };
        commit(&ui, st);
    });
    on!(on_set_scale, |st, ui, v: f32| {
        st.cfg.scale = (v * 20.0).round() / 20.0;
        commit(&ui, st);
    });
    on!(on_set_opacity, |st, ui, v: f32| {
        st.cfg.bg_opacity = (v * 20.0).round() / 20.0;
        commit(&ui, st);
    });
    on!(on_set_margin, |st, ui, v: i32| {
        st.cfg.margin = v;
        commit(&ui, st);
    });
    on!(on_set_lang, |st, ui, i: i32| {
        st.cfg.lang = crate::i18n::LANGS.get(i as usize).copied().unwrap_or("auto").to_string();
        crate::i18n::set(&st.cfg.lang);
        ui.global::<crate::L>().set_en(crate::i18n::en());
        commit(&ui, st);
    });
    on!(on_set_names, |st, ui, i: i32| {
        st.cfg.show_model = i == 1;
        commit(&ui, st);
    });
    on!(on_set_theme, |st, ui, i: i32| {
        st.cfg.theme = if i == 1 { Theme::Light } else { Theme::Dark };
        commit(&ui, st);
    });
    on!(on_set_accent, |st, ui, hex: SharedString| {
        st.cfg.accent = hex.to_string();
        commit(&ui, st);
    });
    on!(on_set_interval, |st, ui, i: i32| {
        st.cfg.interval_ms = INTERVALS.get(i as usize).copied().unwrap_or(1000);
        commit(&ui, st);
    });
    on!(on_clear_hotkey, |st, ui| {
        st.cfg.hotkey.clear();
        ui.set_hotkey_error("".into());
        commit(&ui, st);
    });
    on!(on_hotkey_key, |st, ui, text: SharedString, ctrl: bool, shift: bool, alt: bool, meta: bool| {
        let Some(key) = key_name(&text) else { return };
        if key == "Esc" {
            ui.set_capturing(false);
            return;
        }
        let mut parts = Vec::new();
        if ctrl {
            parts.push("Ctrl".to_string());
        }
        if shift {
            parts.push("Shift".to_string());
        }
        if alt {
            parts.push("Alt".to_string());
        }
        if meta {
            parts.push("Win".to_string());
        }
        parts.push(key);
        let combo = parts.join("+");
        ui.set_capturing(false);
        if hotkey::parse(&combo).is_none() {
            ui.set_hotkey_error(t("Aggiungi Ctrl, Alt o Shift (oppure usa un tasto F1–F24)", "Add Ctrl, Alt or Shift (or use an F1–F24 key)").into());
            return;
        }
        ui.set_hotkey_error("".into());
        st.cfg.hotkey = combo;
        commit(&ui, st);
    });
    on!(on_set_autostart, |st, ui, v: bool| {
        if autostart::set(v) {
            st.cfg.autostart = v;
            ui.set_autostart_error("".into());
        } else {
            ui.set_autostart_error(t("Non riuscito: apri Glance come amministratore e riprova", "Failed: open Glance as administrator and try again").into());
        }
        commit(&ui, st);
    });

    {
        let weak = ui.as_weak();
        ui.on_start_capture(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_hotkey_error("".into());
                ui.set_capturing(true);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_start_move(move || {
            notify_main(WM_TOGGLE_MOVE, 1);
            if let Some(ui) = weak.upgrade() {
                ui.set_moving(true);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_open_pawnio(move || {
            let Some(ui) = weak.upgrade() else { return };
            if ui.get_pawnio_busy() {
                return;
            }
            ui.set_pawnio_busy(true);
            ui.set_pawnio_error(false);
            ui.set_pawnio_progress(t("Preparo…", "Getting ready…").into());
            let weak = weak.clone();
            std::thread::spawn(move || {
                let say = |msg: String, busy: bool, error: bool| {
                    let _ = weak.upgrade_in_event_loop(move |ui| {
                        ui.set_pawnio_progress(msg.into());
                        ui.set_pawnio_busy(busy);
                        ui.set_pawnio_error(error);
                    });
                };
                match crate::pawnio_setup::setup(|m| say(m.to_string(), true, false)) {
                    // Glance si chiude e si riapre: il driver e i moduli vengono caricati all'avvio.
                    Ok(()) => notify_main(crate::app::WM_RESTART, 0),
                    Err(e) => say(e, false, true),
                }
            });
        });
    }
    ui.on_open_folder(|| {
        let _ = std::fs::create_dir_all(config::dir());
        open_url(&config::dir().to_string_lossy());
    });
}

/// Nome del tasto premuto, dal testo dell'evento Slint.
fn key_name(text: &str) -> Option<String> {
    let mut chars = text.chars();
    let c = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    let code = c as u32;
    // Tasti funzione: Slint usa i codici privati di Unicode da U+F704 (F1).
    if (0xF704..=0xF71B).contains(&code) {
        return Some(format!("F{}", code - 0xF704 + 1));
    }
    if code == 0x1B {
        return Some("Esc".into());
    }
    // Con Ctrl premuto le lettere arrivano come caratteri di controllo (Ctrl+A = 0x01).
    if (1..=26).contains(&code) {
        return Some(((b'A' + code as u8 - 1) as char).to_string());
    }
    if c.is_ascii_alphanumeric() {
        return Some(c.to_ascii_uppercase().to_string());
    }
    match code {
        0xF727 => Some("Insert".into()),
        0xF729 => Some("Home".into()),
        0xF72B => Some("End".into()),
        0xF72C => Some("PageUp".into()),
        0xF72D => Some("PageDown".into()),
        _ => None,
    }
}
