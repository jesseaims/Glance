//! Installazione di PawnIO dall'interno di Glance: scarica l'installer ufficiale del driver
//! e i moduli dai rilasci GitHub del suo autore, senza dipendenze in più nell'exe.
//!
//! Per scaricare ed estrarre usa curl.exe e tar.exe di Windows (System32, da Windows 10 1803).
//! L'installer viene eseguito solo se la firma Authenticode è valida e intestata a namazso.eu;
//! i moduli sono firmati a loro volta e il driver rifiuta quelli non validi.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::PCWSTR;

use crate::i18n::t;
use crate::sensors::pawnio;
use crate::win;

const SETUP_URL: &str = "https://github.com/namazso/PawnIO.Setup/releases/latest/download/PawnIO_setup.exe";
const MODULES_API: &str = "https://api.github.com/repos/namazso/PawnIO.Modules/releases/latest";
/// Soggetto del certificato con cui è firmato l'installer ufficiale.
const SIGNER: &str = "CN=namazso.eu";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn system_tool(name: &str) -> PathBuf {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    root.join("System32").join(name)
}

fn run(tool: &str, args: &[&str]) -> Result<Vec<u8>, String> {
    let out = Command::new(system_tool(tool))
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|_| format!("{tool} {}", t("non disponibile in questa versione di Windows", "is not available in this version of Windows")))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(String::new())
    }
}

fn fetch(url: &str, dest: Option<&Path>) -> Result<Vec<u8>, String> {
    let mut args = vec!["-fsSL", "--retry", "2", "--max-time", "120", "-A", "Glance"];
    let dest_s;
    if let Some(d) = dest {
        dest_s = d.to_string_lossy().into_owned();
        args.extend(["-o", dest_s.as_str()]);
    }
    args.push(url);
    run("curl.exe", &args).map_err(|e| if e.is_empty() { t("Download non riuscito: controlla la connessione", "Download failed: check your connection").into() } else { e })
}

fn work_dir() -> Result<PathBuf, String> {
    let d = std::env::temp_dir().join("Glance-PawnIO");
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).map_err(|_| t("Impossibile creare la cartella temporanea", "Could not create the temporary folder").to_string())?;
    Ok(d)
}

/// Controlla la firma digitale del file: valida e intestata all'autore di PawnIO.
fn signed_by_author(file: &Path) -> bool {
    let script = format!(
        "$s = Get-AuthenticodeSignature -LiteralPath '{}'; if ($s.Status -eq 'Valid' -and $s.SignerCertificate.Subject -like '*{}*') {{ exit 0 }} else {{ exit 1 }}",
        file.display().to_string().replace('\'', "''"),
        SIGNER
    );
    Command::new(system_tool(r"WindowsPowerShell\v1.0\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Avvia un programma come amministratore (richiesta UAC) e aspetta che finisca.
fn run_elevated_and_wait(file: &Path) -> Result<(), String> {
    let file_w = win::wide(&file.to_string_lossy());
    let verb = win::wide("runas");
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file_w.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe {
        ShellExecuteExW(&mut info).map_err(|_| t("Installazione annullata", "Installation cancelled").to_string())?;
        if !info.hProcess.is_invalid() {
            WaitForSingleObject(info.hProcess, INFINITE);
            let mut code = 0u32;
            let _ = GetExitCodeProcess(info.hProcess, &mut code);
            let _ = CloseHandle(info.hProcess);
        }
    }
    Ok(())
}

/// Scarica e avvia l'installer del driver. L'utente conferma la richiesta UAC e l'installazione.
pub fn install_driver() -> Result<(), String> {
    let dir = work_dir()?;
    let setup = dir.join("PawnIO_setup.exe");
    fetch(SETUP_URL, Some(&setup))?;
    if !signed_by_author(&setup) {
        let _ = std::fs::remove_file(&setup);
        return Err(t("L'installer scaricato non ha una firma valida: non l'ho avviato", "The downloaded installer has no valid signature: it was not started").into());
    }
    let r = run_elevated_and_wait(&setup);
    let _ = std::fs::remove_dir_all(&dir);
    r?;
    if pawnio::installed() { Ok(()) } else { Err(t("PawnIO non risulta installato", "PawnIO does not appear to be installed").into()) }
}

/// Scarica l'ultimo rilascio dei moduli ed estrae i file .bin in %APPDATA%\Glance\modules.
pub fn download_modules() -> Result<(), String> {
    let json = fetch(MODULES_API, None)?;
    let release: serde_json::Value = serde_json::from_slice(&json).map_err(|_| t("Risposta di GitHub non valida", "Invalid response from GitHub").to_string())?;
    let url = release["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| a["browser_download_url"].as_str())
        .find(|u| u.starts_with("https://github.com/namazso/PawnIO.Modules/releases/download/") && u.ends_with(".zip"))
        .ok_or_else(|| t("Nessun pacchetto di moduli nell'ultimo rilascio", "No module package in the latest release").to_string())?
        .to_string();

    let dir = work_dir()?;
    let zip = dir.join("modules.zip");
    fetch(&url, Some(&zip))?;
    let dest = crate::config::dir().join("modules");
    std::fs::create_dir_all(&dest).map_err(|_| t("Impossibile creare la cartella dei moduli", "Could not create the modules folder").to_string())?;
    let zip_s = zip.to_string_lossy().into_owned();
    let dest_s = dest.to_string_lossy().into_owned();
    // Solo i file .bin: niente altro finisce nella cartella.
    let r = run("tar.exe", &["-xf", &zip_s, "-C", &dest_s, "--include", "*.bin"]);
    let _ = std::fs::remove_dir_all(&dir);
    r.map_err(|_| t("Estrazione dei moduli non riuscita", "Could not extract the modules").to_string())?;
    Ok(())
}

/// Porta PawnIO allo stato pronto: driver, poi moduli. `progress` riceve il passo in corso.
pub fn setup(progress: impl Fn(&str)) -> Result<(), String> {
    if !pawnio::installed() {
        progress(t(
            "Scarico l'installer di PawnIO… conferma la richiesta di Windows e segui l'installazione.",
            "Downloading the PawnIO installer… confirm the Windows prompt and follow the setup.",
        ));
        install_driver()?;
    }
    if !pawnio::modules_present() {
        progress(t("Scarico i moduli di PawnIO…", "Downloading PawnIO modules…"));
        download_modules()?;
    }
    progress(t("Fatto. Riavvio Glance per attivare le temperature…", "Done. Restarting Glance to turn on temperatures…"));
    Ok(())
}
