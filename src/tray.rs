//! Icona nell'area di notifica con il suo menu.

use crate::i18n::t;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_SETVERSION, NOTIFYICON_VERSION_4,
    NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, HICON, IMAGE_ICON, LR_DEFAULTSIZE, LoadImageW,
    MF_CHECKED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, SetForegroundWindow, TPM_BOTTOMALIGN, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TrackPopupMenu,
};
use windows::core::PCWSTR;

use crate::win;

pub const WM_TRAY: u32 = 0x8000 + 1; // WM_APP + 1

pub const CMD_TOGGLE: usize = 1;
pub const CMD_SETTINGS: usize = 2;
pub const CMD_MOVE: usize = 3;
pub const CMD_QUIT: usize = 4;

pub fn app_icon(size: i32) -> HICON {
    unsafe {
        let module = GetModuleHandleW(None).unwrap_or_default();
        // L'icona è la risorsa numero 1 (vedi resources/glance.rc).
        LoadImageW(Some(module.into()), PCWSTR(1 as *const u16), IMAGE_ICON, size, size, if size == 0 { LR_DEFAULTSIZE } else { Default::default() })
            .map(|h| HICON(h.0))
            .unwrap_or_default()
    }
}

fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    };
    nid.Anonymous.uVersion = NOTIFYICON_VERSION_4;
    nid
}

pub fn add(hwnd: HWND) {
    let mut nid = data(hwnd);
    nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
    nid.uCallbackMessage = WM_TRAY;
    // La misura delle icone piccole per lo schermo attuale (16 px a 100%, 24 a 150%...).
    nid.hIcon = app_icon(unsafe { windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_CXSMICON) });
    let tip = win::wide("Glance");
    nid.szTip[..tip.len()].copy_from_slice(&tip);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
        let _ = Shell_NotifyIconW(NIM_SETVERSION, &nid);
    }
}

pub fn remove(hwnd: HWND) {
    let nid = data(hwnd);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

/// Mostra il menu e restituisce il comando scelto (0 = nessuno).
pub fn menu(hwnd: HWND, visible: bool, moving: bool) -> usize {
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return 0 };
        let item = |id: usize, text: &str, checked: bool| {
            let w = win::wide(text);
            let flags = MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED };
            let _ = AppendMenuW(m, flags, id, PCWSTR(w.as_ptr()));
        };
        item(CMD_TOGGLE, t("Mostra overlay", "Show overlay"), visible);
        item(CMD_MOVE, if moving { t("Fine spostamento", "Stop moving") } else { t("Sposta overlay", "Move overlay") }, moving);
        item(CMD_SETTINGS, t("Impostazioni…", "Settings…"), false);
        let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
        item(CMD_QUIT, t("Esci", "Quit"), false);
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        // Necessario perché il menu si chiuda cliccando altrove.
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, pt.x, pt.y, None, hwnd, None);
        let _ = DestroyMenu(m);
        cmd.0 as usize
    }
}
