//! Avvio automatico all'accesso a Windows, con privilegi elevati e senza richiesta UAC,
//! tramite un'attività dell'Utilità di pianificazione. Crearla richiede i privilegi di amministratore.

use std::os::windows::process::CommandExt;
use std::process::Command;

const TASK: &str = "Glance";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn schtasks(args: &[&str]) -> bool {
    Command::new("schtasks")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn is_enabled() -> bool {
    schtasks(&["/Query", "/TN", TASK])
}

/// Restituisce false se l'operazione non è riuscita (di solito: mancano i privilegi di amministratore).
pub fn set(enabled: bool) -> bool {
    if enabled {
        let Ok(exe) = std::env::current_exe() else { return false };
        let tr = format!("\"{}\" --autostart", exe.display());
        schtasks(&["/Create", "/F", "/TN", TASK, "/SC", "ONLOGON", "/RL", "HIGHEST", "/DELAY", "0000:10", "/TR", &tr])
    } else {
        !is_enabled() || schtasks(&["/Delete", "/F", "/TN", TASK])
    }
}

/// Avvia subito l'attività dell'avvio automatico: Glance parte già come amministratore,
/// senza richiesta UAC. False se l'attività non esiste.
pub fn run_now() -> bool {
    is_enabled() && schtasks(&["/Run", "/TN", TASK])
}

pub fn is_elevated() -> bool {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let _guard = crate::win::Handle(token);
        let mut elev = TOKEN_ELEVATION::default();
        let mut len = 0u32;
        GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elev as *mut _ as *mut _),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        )
        .is_ok()
            && elev.TokenIsElevated != 0
    }
}
