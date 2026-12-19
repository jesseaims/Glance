//! Processo principale: overlay, icona nella tray, scorciatoia e lettura dei sensori.
//!
//! - Il thread principale gestisce le finestre e disegna.
//! - Un thread separato legge i sensori all'intervallo scelto, solo se l'overlay è visibile.
//! - Le impostazioni sono un processo a parte: quando salvano, mandano WM_RELOAD a questa finestra.

use std::cell::RefCell;
use std::process::Child;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromRect};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

use crate::config::{Anchor, Config};
use crate::hardware::{self, Hardware};
use crate::monitors::{self, Monitor};
use crate::overlay::{self, Gfx, GridWindow, Overlay};
use crate::sensors::{Hub, Snapshot, pawnio};
use crate::{autostart, hotkey, model, tray, win};

pub const HOST_CLASS: &str = "GlanceHost";
pub const GRID_CLASS: &str = "GlanceGrid";
pub const WM_DATA: u32 = WM_APP + 2;
pub const WM_RELOAD: u32 = WM_APP + 3;
pub const WM_OPEN_SETTINGS: u32 = WM_APP + 4;
pub const WM_TOGGLE_MOVE: u32 = WM_APP + 5;
/// Chiude Glance e lo riapre (per esempio dopo l'installazione di PawnIO), con le impostazioni aperte.
pub const WM_RESTART: u32 = WM_APP + 6;

struct SharedState {
    cfg: Arc<Config>,
    snap: Snapshot,
    quit: bool,
}

struct Shared {
    state: Mutex<SharedState>,
    wake: Condvar,
}

struct App {
    cfg: Config,
    hw: Hardware,
    gfx: Gfx,
    host: HWND,
    overlay: Overlay,
    grid: GridWindow,
    shared: Arc<Shared>,
    settings: Option<Child>,
    taskbar_created: u32,
    /// Monitor letti all'inizio del trascinamento.
    drag_monitors: Vec<Monitor>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn with_app<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

pub fn run(args: &[String]) {
    // Riavvio: aspetta che la copia precedente sia uscita, così il posto dell'istanza unica è libero.
    if let Some(pid) = arg_value(args, "--after").and_then(|v| v.parse::<u32>().ok()) {
        wait_for_exit(pid);
    }
    // Con PawnIO installato servono i privilegi di amministratore: si riavvia elevato.
    // Va fatto prima di prendere il mutex dell'istanza unica, altrimenti la copia elevata
    // lo trova ancora occupato da questa e si chiude subito.
    if find_host().is_none() && pawnio::installed() && !autostart::is_elevated() && !args.iter().any(|a| a == "--no-elevate") {
        if relaunch_elevated(args) {
            return;
        }
    }

    // Un'istanza sola: se Glance è già aperto, gli chiediamo di aprire le impostazioni.
    let name = win::wide("Local\\GlanceMain");
    let mutex = unsafe { CreateMutexW(None, true, PCWSTR(name.as_ptr())) };
    if unsafe { windows::Win32::Foundation::GetLastError() } == windows::Win32::Foundation::ERROR_ALREADY_EXISTS {
        if let Some(h) = find_host() {
            unsafe {
                let _ = PostMessageW(Some(h), WM_OPEN_SETTINGS, WPARAM(0), LPARAM(0));
            }
        }
        return;
    }
    let _mutex = mutex;

    let mut cfg = Config::load();
    crate::i18n::set(&cfg.lang);
    let hw = hardware::detect();
    let first_run = !crate::config::path().exists();
    if cfg.merge_hardware(&hw) || first_run {
        let _ = cfg.save();
    }

    let Ok(gfx) = Gfx::new() else { return };
    let host = create_window(HOST_CLASS, "Glance", host_proc, WINDOW_EX_STYLE(0), WS_OVERLAPPED);
    // Glance gira da amministratore: lascia passare i messaggi che arrivano da programmi
    // senza privilegi (un secondo avvio dal collegamento, la finestra impostazioni).
    for m in [WM_OPEN_SETTINGS, WM_RELOAD, WM_TOGGLE_MOVE, WM_RESTART] {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::ChangeWindowMessageFilterEx(
                host,
                m,
                windows::Win32::UI::WindowsAndMessaging::MSGFLT_ALLOW,
                None,
            );
        }
    }
    let ov_hwnd = create_window(
        "GlanceOverlay",
        "Glance overlay",
        overlay_proc,
        WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        WS_POPUP,
    );
    let grid_hwnd = create_window(
        GRID_CLASS,
        "Glance griglia",
        grid_proc,
        WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        WS_POPUP,
    );

    tray::add(host);
    hotkey::register(host, &cfg.hotkey);
    let taskbar_created = unsafe { RegisterWindowMessageW(PCWSTR(win::wide("TaskbarCreated").as_ptr())) };

    let shared = Arc::new(Shared {
        state: Mutex::new(SharedState { cfg: Arc::new(cfg.clone()), snap: Snapshot::new(), quit: false }),
        wake: Condvar::new(),
    });
    let worker = {
        let shared = shared.clone();
        let hw = hw.clone();
        let host_raw = host.0 as isize;
        std::thread::spawn(move || sensor_loop(shared, hw, HWND(host_raw as _)))
    };

    APP.with(|a| {
        *a.borrow_mut() = Some(App {
            cfg,
            hw,
            gfx,
            host,
            overlay: Overlay::new(ov_hwnd),
            grid: GridWindow::new(grid_hwnd),
            shared: shared.clone(),
            settings: None,
            taskbar_created,
            drag_monitors: Vec::new(),
        })
    });

    if first_run || args.iter().any(|a| a == "--open-settings") {
        open_settings();
    }

    unsafe {
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    shared.state.lock().unwrap().quit = true;
    shared.wake.notify_all();
    let _ = worker.join();
    tray::remove(host);
    // "Esci" chiude tutto Glance, anche la finestra impostazioni (è un processo a parte).
    let child = APP.with(|a| a.borrow_mut().as_mut().and_then(|app| app.settings.take()));
    close_settings(child);
    if RESTART.with(|r| r.get())
        && let Ok(exe) = std::env::current_exe()
    {
        let _ = std::process::Command::new(exe)
            .args(["--after", &std::process::id().to_string(), "--open-settings"])
            .spawn();
    }
}

thread_local! {
    static RESTART: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn arg_value<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(|s| s.as_str())
}

fn wait_for_exit(pid: u32) {
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            WaitForSingleObject(h, 10_000);
            let _ = windows::Win32::Foundation::CloseHandle(h);
        }
    }
}

/// Chiude la finestra impostazioni con garbo; se entro un secondo non è uscita, termina il suo processo.
fn close_settings(child: Option<Child>) {
    if let Some(h) = find_settings() {
        unsafe {
            let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
    if let Some(mut c) = child {
        for _ in 0..20 {
            if c.try_wait().ok().flatten().is_some() {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = c.kill();
    }
}

fn sensor_loop(shared: Arc<Shared>, hw: Hardware, host: HWND) {
    let mut hub = Hub::new(hw);
    let host_raw = host.0 as isize;
    loop {
        let cfg = {
            let st = shared.state.lock().unwrap();
            if st.quit {
                return;
            }
            st.cfg.clone()
        };
        let interval = Duration::from_millis(cfg.interval_ms as u64);
        if cfg.visible {
            let snap = hub.poll(&cfg);
            shared.state.lock().unwrap().snap = snap;
            unsafe {
                let _ = PostMessageW(Some(HWND(host_raw as _)), WM_DATA, WPARAM(0), LPARAM(0));
            }
        }
        // Attesa fino al prossimo giro, o prima se cambiano le impostazioni.
        let st = shared.state.lock().unwrap();
        if st.quit {
            return;
        }
        let same = Arc::ptr_eq(&st.cfg, &cfg);
        if same {
            let wait = if cfg.visible { interval } else { Duration::from_secs(3600) };
            let _ = shared.wake.wait_timeout(st, wait);
        }
    }
}

fn find_host() -> Option<HWND> {
    let class = win::wide(HOST_CLASS);
    unsafe { FindWindowW(PCWSTR(class.as_ptr()), PCWSTR::null()).ok() }
}

fn relaunch_elevated(args: &[String]) -> bool {
    // Con l'avvio automatico attivo, l'attività pianificata ha già i privilegi: niente richiesta UAC.
    if args.len() <= 1 && autostart::run_now() {
        return true;
    }
    let Ok(exe) = std::env::current_exe() else { return false };
    let exe = win::wide(&exe.to_string_lossy());
    let params = win::wide(&args.iter().skip(1).map(|a| format!("\"{a}\"")).collect::<Vec<_>>().join(" "));
    let verb = win::wide("runas");
    let r = unsafe {
        ShellExecuteW(None, PCWSTR(verb.as_ptr()), PCWSTR(exe.as_ptr()), PCWSTR(params.as_ptr()), PCWSTR::null(), SW_SHOWNORMAL)
    };
    // Valori > 32 indicano successo; se l'utente rifiuta il prompt UAC si prosegue senza privilegi.
    r.0 as isize > 32
}

fn create_window(
    class: &str,
    title: &str,
    proc_: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
    ex: WINDOW_EX_STYLE,
    style: WINDOW_STYLE,
) -> HWND {
    unsafe {
        let module = GetModuleHandleW(None).unwrap_or_default();
        let class_w = win::wide(class);
        let title_w = win::wide(title);
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(proc_),
            hInstance: module.into(),
            lpszClassName: PCWSTR(class_w.as_ptr()),
            hIcon: tray::app_icon(0),
            hCursor: LoadCursorW(None, IDC_SIZEALL).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassExW(&wc);
        CreateWindowExW(
            ex,
            PCWSTR(class_w.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            style,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(module.into()),
            None,
        )
        .unwrap_or_default()
    }
}

// ---------- azioni ----------

fn redraw(app: &mut App) {
    if !app.cfg.visible && !app.overlay.moving {
        app.overlay.hide();
        return;
    }
    let snap = app.shared.state.lock().unwrap().snap.clone();
    let rows = model::rows(&app.cfg, &app.hw, &snap);
    let Some(mon) = monitors::find(app.cfg.monitor.as_deref()) else { return };
    app.overlay.render(&app.gfx, &app.cfg, &mon, &rows);
    if app.overlay.moving {
        app.grid.show(&app.gfx, &mon, &app.cfg);
    }
}

fn publish(app: &mut App) {
    let mut st = app.shared.state.lock().unwrap();
    st.cfg = Arc::new(app.cfg.clone());
    drop(st);
    app.shared.wake.notify_all();
}

fn toggle_visible() {
    with_app(|app| {
        app.cfg.visible = !app.cfg.visible;
        let _ = app.cfg.save();
        publish(app);
        redraw(app);
    });
}

/// Esc e Invio chiudono la modalità spostamento: registrati solo mentre serve.
const ESC_ID: i32 = 2;
const ENTER_ID: i32 = 3;

fn set_moving(moving: bool) {
    with_app(|app| {
        if moving != app.overlay.moving {
            use windows::Win32::UI::Input::KeyboardAndMouse::{MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey, VK_ESCAPE, VK_RETURN};
            unsafe {
                if moving {
                    let _ = RegisterHotKey(Some(app.host), ESC_ID, MOD_NOREPEAT, VK_ESCAPE.0 as u32);
                    let _ = RegisterHotKey(Some(app.host), ENTER_ID, MOD_NOREPEAT, VK_RETURN.0 as u32);
                } else {
                    let _ = UnregisterHotKey(Some(app.host), ESC_ID);
                    let _ = UnregisterHotKey(Some(app.host), ENTER_ID);
                }
            }
        }
        app.overlay.set_moving(moving);
        if !moving {
            app.grid.hide();
        }
        redraw(app);
    });
}

fn open_settings() {
    with_app(|app| {
        if let Some(child) = &mut app.settings
            && child.try_wait().ok().flatten().is_none()
        {
            focus_settings();
            return;
        }
        if let Ok(exe) = std::env::current_exe() {
            app.settings = std::process::Command::new(exe).arg("--settings").spawn().ok();
        }
    });
}

/// Titolo della finestra impostazioni, nelle due lingue.
pub const SETTINGS_TITLES: [&str; 2] = ["Glance — Impostazioni", "Glance — Settings"];

fn find_settings() -> Option<HWND> {
    SETTINGS_TITLES.iter().find_map(|t| {
        let w = win::wide(t);
        unsafe { FindWindowW(PCWSTR::null(), PCWSTR(w.as_ptr())).ok() }
    })
}

fn focus_settings() {
    if let Some(h) = find_settings() {
        unsafe {
            let _ = ShowWindow(h, SW_RESTORE);
            let _ = SetForegroundWindow(h);
        }
    }
}

fn reload() {
    with_app(|app| {
        let moving = app.overlay.moving;
        app.cfg = Config::load();
        crate::i18n::set(&app.cfg.lang);
        hotkey::register(app.host, &app.cfg.hotkey);
        publish(app);
        if moving {
            app.grid.hide();
        }
        redraw(app);
    });
}

// ---------- procedure delle finestre ----------

unsafe extern "system" fn host_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_DATA => {
                with_app(redraw);
                LRESULT(0)
            }
            WM_RELOAD => {
                reload();
                LRESULT(0)
            }
            WM_OPEN_SETTINGS => {
                open_settings();
                LRESULT(0)
            }
            WM_RESTART => {
                RESTART.with(|r| r.set(true));
                PostQuitMessage(0);
                LRESULT(0)
            }
            WM_TOGGLE_MOVE => {
                // wParam: 0 = termina, 1 = inizia, 2 = alterna.
                let moving = with_app(|a| a.overlay.moving).unwrap_or(false);
                set_moving(match wp.0 {
                    0 => false,
                    1 => true,
                    _ => !moving,
                });
                LRESULT(0)
            }
            WM_HOTKEY if wp.0 as i32 == ESC_ID || wp.0 as i32 == ENTER_ID => {
                set_moving(false);
                LRESULT(0)
            }
            WM_HOTKEY if wp.0 as i32 == hotkey::HOTKEY_ID => {
                toggle_visible();
                LRESULT(0)
            }
            tray::WM_TRAY => {
                match (lp.0 & 0xFFFF) as u32 {
                    WM_LBUTTONUP | NIN_SELECT_ | NIN_KEYSELECT_ => open_settings(),
                    WM_CONTEXTMENU | WM_RBUTTONUP => {
                        // Il menu fa girare i messaggi: nessun prestito attivo mentre è aperto.
                        let (visible, moving) = with_app(|a| (a.cfg.visible, a.overlay.moving)).unwrap_or((true, false));
                        match tray::menu(hwnd, visible, moving) {
                            tray::CMD_TOGGLE => toggle_visible(),
                            tray::CMD_SETTINGS => open_settings(),
                            tray::CMD_MOVE => set_moving(!moving),
                            tray::CMD_QUIT => PostQuitMessage(0),
                            _ => {}
                        }
                    }
                    _ => {}
                }
                LRESULT(0)
            }
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
                with_app(redraw);
                DefWindowProcW(hwnd, msg, wp, lp)
            }
            _ if msg != 0 && Some(msg) == with_app(|a| a.taskbar_created) => {
                // Explorer è ripartito: l'icona nella tray va rimessa.
                tray::add(hwnd);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

const NIN_SELECT_: u32 = WM_USER;
const NIN_KEYSELECT_: u32 = WM_USER + 1;

const SNAP_DISTANCE: f32 = 28.0;

unsafe extern "system" fn overlay_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_NCHITTEST => {
                if with_app(|a| a.overlay.moving).unwrap_or(false) {
                    LRESULT(HTCAPTION as isize)
                } else {
                    LRESULT(HTTRANSPARENT as isize)
                }
            }
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_ENTERSIZEMOVE => {
                with_app(|a| a.drag_monitors = monitors::list());
                LRESULT(0)
            }
            WM_MOVING => {
                // Aggancio magnetico ai moduli della griglia del monitor.
                let r = &mut *(lp.0 as *mut RECT);
                with_app(|a| {
                    if let Some((mon, anchor)) = nearest_anchor(a, r)
                        && let Some(anchor) = anchor
                    {
                        let mut c = a.cfg.clone();
                        c.anchor = anchor;
                        let (w, h) = (r.right - r.left, r.bottom - r.top);
                        let (x, y) = overlay::position(&c, &mon, w, h, overlay::halo_px(&a.cfg, &mon));
                        *r = RECT { left: x, top: y, right: x + w, bottom: y + h };
                        a.grid.show(&a.gfx, &mon, &a.cfg);
                    }
                });
                LRESULT(1)
            }
            WM_EXITSIZEMOVE => {
                with_app(|a| {
                    let mut r = RECT::default();
                    let _ = GetWindowRect(hwnd, &mut r);
                    if let Some((mon, anchor)) = nearest_anchor(a, &r) {
                        let halo = overlay::halo_px(&a.cfg, &mon);
                        a.cfg.monitor = Some(mon.device.clone());
                        match anchor {
                            Some(an) => a.cfg.anchor = an,
                            None => {
                                a.cfg.anchor = Anchor::Custom;
                                a.cfg.custom_pos = (
                                    ((r.left + halo - mon.full.left) as f32 / mon.dpi_scale).round() as i32,
                                    ((r.top + halo - mon.full.top) as f32 / mon.dpi_scale).round() as i32,
                                );
                            }
                        }
                        let _ = a.cfg.save();
                        publish(a);
                        redraw(a);
                    }
                });
                LRESULT(0)
            }
            WM_NCLBUTTONDBLCLK => {
                set_moving(false);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

/// Monitor sotto l'overlay e, se è abbastanza vicino, la posizione della griglia a cui agganciarlo.
fn nearest_anchor(a: &App, r: &RECT) -> Option<(Monitor, Option<Anchor>)> {
    let hmon = unsafe { MonitorFromRect(r, MONITOR_DEFAULTTONEAREST) };
    let list = if a.drag_monitors.is_empty() { monitors::list() } else { a.drag_monitors.clone() };
    let mut info = windows::Win32::Graphics::Gdi::MONITORINFO {
        cbSize: std::mem::size_of::<windows::Win32::Graphics::Gdi::MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        let _ = windows::Win32::Graphics::Gdi::GetMonitorInfoW(hmon, &mut info);
    }
    let mon = list.into_iter().find(|m| m.full == info.rcMonitor)?;
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let halo = overlay::halo_px(&a.cfg, &mon);
    let limit = SNAP_DISTANCE * mon.dpi_scale;
    let mut best: Option<(Anchor, f32)> = None;
    for anchor in Anchor::GRID {
        let mut c = a.cfg.clone();
        c.anchor = anchor;
        let (x, y) = overlay::position(&c, &mon, w, h, halo);
        let d = (((x - r.left).pow(2) + (y - r.top).pow(2)) as f32).sqrt();
        if d < limit && best.is_none_or(|(_, bd)| d < bd) {
            best = Some((anchor, d));
        }
    }
    Some((mon, best.map(|(a, _)| a)))
}

unsafe extern "system" fn grid_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}
