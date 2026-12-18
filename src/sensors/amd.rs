//! Temperatura e consumo dei processori AMD Ryzen (famiglie 17h–1Ah: Zen, Zen+, Zen 2–5)
//! tramite il modulo PawnIO "AMDFamily17". Vale sia per il 5800X sia per il 7800X3D.

use std::time::Instant;

use super::pawnio::{GlobalLock, Module};

const SMN_THM_TCON_CUR_TMP: u64 = 0x0005_9800;
const MSR_RAPL_PWR_UNIT: u64 = 0xC001_0299;
const MSR_PKG_ENERGY_STAT: u64 = 0xC001_029B;

pub fn cpu_family() -> u32 {
    #[cfg(target_arch = "x86_64")]
    {
        let eax = std::arch::x86_64::__cpuid(1).eax;
        let base = (eax >> 8) & 0xF;
        if base == 0xF { base + ((eax >> 20) & 0xFF) } else { base }
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        0
    }
}

pub fn family_supported() -> bool {
    (0x17..=0x1A).contains(&cpu_family())
}

pub struct AmdCpu {
    module: Module,
    pci_lock: Option<GlobalLock>,
    tctl_offset: f32,
    energy_unit: Option<f64>,
    last_energy: Option<(u32, Instant)>,
}

impl AmdCpu {
    pub fn open(cpu_name: &str) -> Option<AmdCpu> {
        if !family_supported() {
            return None;
        }
        let module = Module::load("AMDFamily17")?;
        // Alcuni modelli vecchi riportano Tctl con un offset rispetto alla temperatura reale.
        let tctl_offset = [("1600X", 20.0), ("1700X", 20.0), ("1800X", 20.0), ("2700X", 10.0)]
            .iter()
            .find(|(m, _)| cpu_name.contains(m))
            .map(|(_, o)| *o)
            .unwrap_or(0.0);
        let energy_unit = module
            .execute("ioctl_read_msr", &[MSR_RAPL_PWR_UNIT], 1)
            .and_then(|v| v.first().copied())
            .map(|v| 1.0 / f64::from(1u32 << ((v >> 8) & 0x1F)));
        Some(AmdCpu {
            module,
            pci_lock: GlobalLock::new("Access_PCI"),
            tctl_offset,
            energy_unit,
            last_energy: None,
        })
    }

    /// Temperatura Tctl/Tdie in °C.
    pub fn temperature(&self) -> Option<f32> {
        let read = || self.module.execute("ioctl_read_smn", &[SMN_THM_TCON_CUR_TMP], 1);
        let v = match &self.pci_lock {
            Some(lock) => lock.with(read)??,
            None => read()?,
        };
        let raw = *v.first()? as u32;
        let mut t = (raw >> 21) as f32 * 0.125;
        if raw & (1 << 19) != 0 {
            t -= 49.0;
        }
        t -= self.tctl_offset;
        (t > 0.0 && t < 125.0).then_some(t)
    }

    /// Consumo del package in watt (dal contatore di energia RAPL).
    pub fn package_power(&mut self) -> Option<f32> {
        let unit = self.energy_unit?;
        let raw = *self.module.execute("ioctl_read_msr", &[MSR_PKG_ENERGY_STAT], 1)?.first()? as u32;
        let now = Instant::now();
        let watts = self.last_energy.and_then(|(prev, at)| {
            let dt = now.duration_since(at).as_secs_f64();
            (dt > 0.05).then(|| (raw.wrapping_sub(prev) as f64 * unit / dt) as f32)
        });
        self.last_energy = Some((raw, now));
        watts.filter(|w| *w >= 0.0 && *w < 1000.0)
    }
}
