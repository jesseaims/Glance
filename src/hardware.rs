//! Rilevamento automatico dell'hardware montato.
//!
//! Glance non ha liste di modelli fisse: all'avvio legge cosa c'è nel PC e decide quali
//! dati può offrire per ogni componente. Quando cambi i pezzi, le voci nuove compaiono da sole.

use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::Win32::System::SystemInformation::{GetSystemFirmwareTable, RSMB};

use crate::sensors::disk;
use crate::sensors::pawnio;
use crate::win;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComponentKind {
    Cpu,
    Gpu,
    Ram,
    Mobo,
    Disk,
}

impl ComponentKind {
    pub fn from_id(id: &str) -> Option<ComponentKind> {
        Some(match id {
            "cpu" => ComponentKind::Cpu,
            "gpu" => ComponentKind::Gpu,
            "ram" => ComponentKind::Ram,
            "mobo" => ComponentKind::Mobo,
            _ if id.starts_with("disk:") => ComponentKind::Disk,
            _ => return None,
        })
    }
}

/// Quali dati un componente può fornire.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caps {
    pub usage: bool,
    pub temp: bool,
    pub clock: bool,
    pub memory: bool,
    pub power: bool,
    pub fan: bool,
}

#[derive(Clone, Debug)]
pub struct Component {
    pub id: String,
    pub kind: ComponentKind,
    /// Nome del modello, es. "AMD Ryzen 7 5800X".
    pub model: String,
    /// Nome breve per l'overlay, es. "Ryzen 7 5800X" o "RTX 3060 Ti".
    pub short_name: String,
    pub default_label: String,
    /// Dati disponibili adesso.
    pub caps: Caps,
    /// Dati che diventano disponibili installando PawnIO.
    pub needs_driver: Caps,
    pub default_thresholds: (f32, f32),
    /// Solo per i dischi: numero del disco fisico.
    pub disk_number: Option<u32>,
    /// Solo per i dischi: è quello di Windows.
    pub system_disk: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryType {
    Ddr4,
    Ddr5,
    Other,
}

#[derive(Clone, Debug)]
pub struct Hardware {
    pub components: Vec<Component>,
    pub pawnio: pawnio::Status,
    pub memory_type: MemoryType,
    pub cpu_vendor_amd: bool,
    /// La scheda grafica scelta e come leggerla.
    pub gpu: Option<crate::sensors::gpu::GpuInfo>,
}

impl Hardware {
    pub fn component(&self, id: &str) -> Option<&Component> {
        self.components.iter().find(|c| c.id == id)
    }
}

pub fn detect() -> Hardware {
    let pawnio = pawnio::status();
    let driver = pawnio == pawnio::Status::Ready;
    let mut components = Vec::new();

    // CPU
    let cpu_name = win::reg_string(
        HKEY_LOCAL_MACHINE,
        r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
        "ProcessorNameString",
    )
    .unwrap_or_else(|| "CPU".to_string());
    let cpu_name = tidy_name(&cpu_name);
    let amd = cpu_name.contains("AMD");
    // Temperature e consumi si leggono tramite PawnIO: Ryzen (famiglie 17h–1Ah) e Intel Core.
    let sensor = (amd && crate::sensors::amd::family_supported()) || crate::sensors::intel::supported();
    let cpu_driver = Caps { temp: sensor, power: sensor, ..Default::default() };
    components.push(Component {
        id: "cpu".into(),
        kind: ComponentKind::Cpu,
        short_name: short_name(ComponentKind::Cpu, &cpu_name),
        model: cpu_name.clone(),
        default_label: "CPU".into(),
        caps: Caps {
            usage: true,
            clock: true,
            temp: cpu_driver.temp && driver,
            power: cpu_driver.power && driver,
            ..Default::default()
        },
        needs_driver: if driver { Caps::default() } else { cpu_driver },
        default_thresholds: cpu_thresholds(&cpu_name),
        disk_number: None,
        system_disk: false,
    });

    // GPU: NVIDIA tramite NVML, le altre tramite Windows.
    let gpu = crate::sensors::gpu::detect();
    if let Some(g) = &gpu {
        let model = tidy_name(&g.name);
        let nvml = g.backend == crate::sensors::gpu::Backend::Nvml;
        components.push(Component {
            id: "gpu".into(),
            kind: ComponentKind::Gpu,
            short_name: short_name(ComponentKind::Gpu, &model),
            model,
            default_label: "GPU".into(),
            caps: Caps {
                usage: true,
                temp: g.temp,
                clock: g.clock,
                memory: nvml || g.dedicated_bytes > 0,
                power: nvml,
                fan: g.fan,
            },
            needs_driver: Caps::default(),
            default_thresholds: (75.0, 83.0),
            disk_number: None,
            system_disk: false,
        });
    }

    // RAM: la temperatura esiste solo sui moduli DDR5 (sensore nell'SPD hub).
    let memory_type = memory_type();
    let ram_temp = memory_type == MemoryType::Ddr5 && amd;
    components.push(Component {
        id: "ram".into(),
        kind: ComponentKind::Ram,
        model: match memory_type {
            MemoryType::Ddr4 => "DDR4".into(),
            MemoryType::Ddr5 => "DDR5".into(),
            MemoryType::Other => "RAM".into(),
        },
        short_name: match memory_type {
            MemoryType::Ddr4 => "DDR4".into(),
            MemoryType::Ddr5 => "DDR5".into(),
            MemoryType::Other => "RAM".into(),
        },
        default_label: "RAM".into(),
        caps: Caps { usage: true, memory: true, temp: false, ..Default::default() },
        needs_driver: Caps { temp: ram_temp, ..Default::default() },
        default_thresholds: (55.0, 70.0),
        disk_number: None,
        system_disk: false,
    });

    // Scheda madre: sensori del chip Super I/O, solo tramite PawnIO.
    let board = [
        win::reg_string(HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\BIOS", "BaseBoardManufacturer"),
        win::reg_string(HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\BIOS", "BaseBoardProduct"),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" ");
    let board_name = if board.is_empty() { crate::i18n::t("Scheda madre", "Motherboard").into() } else { tidy_name(&board) };
    components.push(Component {
        id: "mobo".into(),
        short_name: short_name(ComponentKind::Mobo, &board_name),
        kind: ComponentKind::Mobo,
        model: board_name,
        default_label: "MOBO".into(),
        caps: Caps::default(),
        needs_driver: Caps { temp: true, fan: true, ..Default::default() },
        default_thresholds: (60.0, 75.0),
        disk_number: None,
        system_disk: false,
    });

    // Dischi
    let disks = disk::enumerate();
    let mut counts = std::collections::HashMap::<&'static str, u32>::new();
    for d in &disks {
        *counts.entry(d.kind_label()).or_default() += 1;
    }
    let mut seen = std::collections::HashMap::<&'static str, u32>::new();
    for d in disks {
        let base = d.kind_label();
        let n = seen.entry(base).or_default();
        *n += 1;
        let label = if counts[base] > 1 { format!("{base} {n}") } else { base.to_string() };
        components.push(Component {
            id: d.id(),
            kind: ComponentKind::Disk,
            short_name: short_name(ComponentKind::Disk, &tidy_name(&d.model)),
            model: tidy_name(&d.model),
            default_label: label,
            caps: Caps { usage: true, temp: d.has_temp, ..Default::default() },
            needs_driver: Caps::default(),
            default_thresholds: d.default_thresholds(),
            disk_number: Some(d.number),
            system_disk: d.system,
        });
    }

    Hardware { components, pawnio, memory_type, cpu_vendor_amd: amd, gpu }
}

/// Nomi commerciali più leggibili: "AMD Ryzen 7 5800X 8-Core Processor" -> "AMD Ryzen 7 5800X".
pub fn tidy_name(s: &str) -> String {
    let mut out = s.replace("(R)", "").replace("(TM)", "").replace("(tm)", "");
    for (from, to) in [("ASUSTeK COMPUTER INC.", "ASUS"), ("Micro-Star International Co., Ltd.", "MSI"), ("Gigabyte Technology Co., Ltd.", "Gigabyte"), ("ASRock", "ASRock")] {
        out = out.replace(from, to);
    }
    // Togli "8-Core Processor", "Processor", "CPU @ ...".
    let words: Vec<&str> = out.split_whitespace().collect();
    let cut = words
        .iter()
        .position(|w| w.ends_with("-Core") || *w == "Processor" || *w == "CPU" || *w == "@")
        .unwrap_or(words.len());
    let mut res = words[..cut.max(1)].join(" ");
    if res.is_empty() {
        res = s.trim().to_string();
    }
    // Nomi di schede madri spesso in maiuscolo: "TUF GAMING B450-PLUS II" -> "TUF Gaming B450-Plus II".
    res.replace("GAMING", "Gaming").replace("-PLUS", "-Plus")
}

/// Nome breve da mostrare nell'overlay al posto di "CPU", "GPU" e così via: senza la marca
/// quando il modello basta a riconoscerlo. "AMD Ryzen 7 5800X" -> "Ryzen 7 5800X",
/// "NVIDIA GeForce RTX 3060 Ti" -> "RTX 3060 Ti", "Intel Core i7-13700K" -> "i7-13700K".
pub fn short_name(kind: ComponentKind, model: &str) -> String {
    let words: Vec<&str> = model.split_whitespace().collect();
    let drop: &[&str] = match kind {
        ComponentKind::Cpu => &["AMD", "Intel"],
        ComponentKind::Gpu => &["NVIDIA", "GeForce", "AMD", "ATI", "Radeon", "Intel", "Graphics", "GPU"],
        ComponentKind::Mobo => &["ASUS", "MSI", "Gigabyte", "ASRock", "Biostar", "EVGA", "NZXT", "Dell", "HP", "Lenovo"],
        ComponentKind::Disk | ComponentKind::Ram => &[],
    };
    let mut kept: Vec<&str> = words.iter().copied().filter(|w| !drop.iter().any(|d| d.eq_ignore_ascii_case(w))).collect();
    // "13th Gen Core i7-13700K" -> "i7-13700K"; "Core Ultra 7 265K" resta com'è.
    if kind == ComponentKind::Cpu
        && let Some(i) = kept.windows(2).position(|w| w[0] == "Core" && w[1].starts_with('i') && w[1].contains('-'))
    {
        kept.drain(..=i);
    }
    // "AMD Radeon Graphics" o "Intel Graphics": senza marca non resterebbe niente.
    if kept.is_empty() {
        kept = words.iter().copied().filter(|w| !["AMD", "Intel", "NVIDIA", "ATI"].contains(w)).collect();
    }
    if kept.is_empty() { model.trim().to_string() } else { kept.join(" ") }
}

fn cpu_thresholds(name: &str) -> (f32, f32) {
    let n = name.to_ascii_uppercase();
    if n.contains("X3D") {
        (80.0, 89.0) // 7800X3D: limite 89 °C
    } else if n.contains("RYZEN") {
        (80.0, 88.0) // 5800X: limite 90 °C
    } else if n.contains("INTEL") {
        (85.0, 95.0)
    } else {
        (80.0, 90.0)
    }
}

/// Tipo di memoria dalla tabella SMBIOS (struttura 17, "Memory Device").
fn memory_type() -> MemoryType {
    unsafe {
        let size = GetSystemFirmwareTable(RSMB, 0, None);
        if size == 0 {
            return MemoryType::Other;
        }
        let mut buf = vec![0u8; size as usize];
        if GetSystemFirmwareTable(RSMB, 0, Some(&mut buf)) == 0 {
            return MemoryType::Other;
        }
        // Intestazione RawSMBIOSData: 8 byte, poi le strutture.
        let data = &buf[8.min(buf.len())..];
        let mut i = 0usize;
        while i + 4 <= data.len() {
            let ty = data[i];
            let len = data[i + 1] as usize;
            if len < 4 || i + len > data.len() {
                break;
            }
            if ty == 17 && len > 0x12 {
                let size = win::read_u16(data, i + 0x0C);
                if size != 0 {
                    return match data[i + 0x12] {
                        0x1A => MemoryType::Ddr4,
                        0x22 => MemoryType::Ddr5,
                        _ => MemoryType::Other,
                    };
                }
            }
            if ty == 127 {
                break;
            }
            // Salta la sezione delle stringhe, che finisce con due zeri.
            let mut j = i + len;
            while j + 1 < data.len() && !(data[j] == 0 && data[j + 1] == 0) {
                j += 1;
            }
            i = j + 2;
        }
    }
    MemoryType::Other
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nomi_brevi() {
        let cases = [
            (ComponentKind::Cpu, "AMD Ryzen 7 5800X 8-Core Processor", "Ryzen 7 5800X"),
            (ComponentKind::Cpu, "AMD Ryzen 7 7800X3D 8-Core Processor", "Ryzen 7 7800X3D"),
            (ComponentKind::Cpu, "13th Gen Intel(R) Core(TM) i7-13700K", "i7-13700K"),
            (ComponentKind::Cpu, "Intel(R) Core(TM) i5-9600K CPU @ 3.70GHz", "i5-9600K"),
            (ComponentKind::Cpu, "Intel(R) Core(TM) Ultra 7 265K", "Core Ultra 7 265K"),
            (ComponentKind::Gpu, "NVIDIA GeForce RTX 3060 Ti", "RTX 3060 Ti"),
            (ComponentKind::Gpu, "AMD Radeon RX 7800 XT", "RX 7800 XT"),
            (ComponentKind::Gpu, "Intel(R) Arc(TM) A770 Graphics", "Arc A770"),
            (ComponentKind::Gpu, "AMD Radeon(TM) Graphics", "Radeon Graphics"),
            (ComponentKind::Mobo, "ASUSTeK COMPUTER INC. TUF GAMING B450-PLUS II", "TUF Gaming B450-Plus II"),
        ];
        for (kind, raw, want) in cases {
            assert_eq!(short_name(kind, &tidy_name(raw)), want, "{raw}");
        }
    }
}
