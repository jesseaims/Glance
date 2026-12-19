//! Accesso al driver PawnIO (https://pawnio.eu), necessario per le temperature di CPU,
//! scheda madre e RAM. Glance parla direttamente con il dispositivo del driver, senza DLL.
//!
//! Il driver esegue "moduli" firmati (file .bin dal progetto PawnIO.Modules): Glance li cerca
//! nella cartella `modules` accanto all'eseguibile oppure in %APPDATA%\Glance\modules.

use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0};
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};
use windows::core::PCWSTR;

use crate::i18n::t;
use crate::win::{self, Handle};

const DEVICE_PATH: &str = r"\\?\GLOBALROOT\Device\PawnIO";
const IOCTL_PIO_LOAD_BINARY: u32 = 0xA1B2_2084;
const IOCTL_PIO_EXECUTE_FN: u32 = 0xA1B2_2104;


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Il driver non è installato.
    NotInstalled,
    /// Installato, ma Glance non ha i privilegi di amministratore per usarlo.
    NeedsAdmin,
    /// Installato e accessibile, ma mancano i moduli .bin.
    MissingModules,
    Ready,
}

impl Status {
    pub fn describe(self) -> &'static str {
        match self {
            Status::NotInstalled => t("PawnIO non è installato", "PawnIO is not installed"),
            Status::NeedsAdmin => t("Serve l'avvio come amministratore", "Needs administrator rights"),
            Status::MissingModules => t("Mancano i moduli di PawnIO", "PawnIO modules are missing"),
            Status::Ready => t("PawnIO attivo", "PawnIO active"),
        }
    }
}

pub fn installed() -> bool {
    win::reg_string(
        HKEY_LOCAL_MACHINE,
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO",
        "DisplayVersion",
    )
    .is_some()
}

pub fn status() -> Status {
    if !installed() {
        return Status::NotInstalled;
    }
    if open_device().is_none() {
        return Status::NeedsAdmin;
    }
    if !modules_present() {
        return Status::MissingModules;
    }
    Status::Ready
}

fn open_device() -> Option<Handle> {
    win::open_device(DEVICE_PATH, (GENERIC_READ | GENERIC_WRITE).0)
}

pub fn module_dirs() -> Vec<std::path::PathBuf> {
    let mut dirs = Vec::new();
    if let Some(exe_dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
        dirs.push(exe_dir.join("modules"));
    }
    dirs.push(crate::config::dir().join("modules"));
    dirs
}

/// I moduli che servono a Glance sono presenti (basta guardare i file, non serve il driver).
pub fn modules_present() -> bool {
    module_dirs().iter().any(|d| d.join("AMDFamily17.bin").is_file())
}

fn module_bytes(name: &str) -> Option<Vec<u8>> {
    module_dirs().into_iter().find_map(|d| std::fs::read(d.join(format!("{name}.bin"))).ok())
}

/// Un modulo PawnIO caricato. Ogni modulo usa il proprio handle verso il driver.
pub struct Module {
    handle: Handle,
}

impl Module {
    pub fn load(name: &str) -> Option<Module> {
        let blob = module_bytes(name)?;
        let handle = open_device()?;
        win::ioctl(&handle, IOCTL_PIO_LOAD_BINARY, &blob, &mut [])?;
        Some(Module { handle })
    }

    /// Esegue una funzione del modulo: nome (max 31 caratteri) e argomenti a 64 bit.
    pub fn execute(&self, function: &str, input: &[u64], out_count: usize) -> Option<Vec<u64>> {
        let mut inbuf = vec![0u8; 32 + input.len() * 8];
        let name = function.as_bytes();
        if name.len() >= 32 {
            return None;
        }
        inbuf[..name.len()].copy_from_slice(name);
        for (i, v) in input.iter().enumerate() {
            inbuf[32 + i * 8..40 + i * 8].copy_from_slice(&v.to_le_bytes());
        }
        let mut out = vec![0u8; out_count * 8];
        let n = win::ioctl(&self.handle, IOCTL_PIO_EXECUTE_FN, &inbuf, &mut out)?;
        Some(
            out[..n.min(out.len())]
                .chunks_exact(8)
                .map(|c| u64::from_le_bytes(c.try_into().unwrap()))
                .collect(),
        )
    }
}

/// Mutex globali condivisi con gli altri programmi di monitoraggio (HWiNFO, LibreHardwareMonitor…),
/// così non si accede in contemporanea agli stessi registri.
pub struct GlobalLock {
    handle: HANDLE,
}

impl GlobalLock {
    pub fn new(name: &str) -> Option<GlobalLock> {
        let w = win::wide(&format!("Global\\{name}"));
        let handle = unsafe { CreateMutexW(None, false, PCWSTR(w.as_ptr())).ok()? };
        Some(GlobalLock { handle })
    }

    pub fn with<T>(&self, f: impl FnOnce() -> T) -> Option<T> {
        let r = unsafe { WaitForSingleObject(self.handle, 20) };
        if r != WAIT_OBJECT_0 && r != WAIT_ABANDONED {
            return None;
        }
        let out = f();
        unsafe {
            let _ = ReleaseMutex(self.handle);
        }
        Some(out)
    }
}

impl Drop for GlobalLock {
    fn drop(&mut self) {
        drop(Handle(self.handle));
    }
}
