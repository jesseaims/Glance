//! Temperatura e consumo dei processori Intel (Core dalla 2ª generazione in poi)
//! tramite il modulo PawnIO "IntelMSR", con i registri documentati da Intel.

use std::time::Instant;

use super::pawnio::Module;

const MSR_TEMPERATURE_TARGET: u64 = 0x1A2;
const MSR_PACKAGE_THERM_STATUS: u64 = 0x1B1;
const MSR_RAPL_POWER_UNIT: u64 = 0x606;
const MSR_PKG_ENERGY_STATUS: u64 = 0x611;

#[cfg(target_arch = "x86_64")]
fn cpuid(leaf: u32) -> std::arch::x86_64::CpuidResult {
    std::arch::x86_64::__cpuid(leaf)
}

/// Processore Intel con sensore termico del package (CPUID 6, EAX bit 6).
pub fn supported() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        let v = cpuid(0);
        let vendor = [v.ebx, v.edx, v.ecx].iter().flat_map(|r| r.to_le_bytes()).collect::<Vec<u8>>();
        vendor == b"GenuineIntel" && v.eax >= 6 && cpuid(6).eax & (1 << 6) != 0
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        false
    }
}

pub struct IntelCpu {
    module: Module,
    tjmax: f32,
    energy_unit: Option<f64>,
    last_energy: Option<(u32, Instant)>,
}

impl IntelCpu {
    pub fn open() -> Option<IntelCpu> {
        if !supported() {
            return None;
        }
        let module = Module::load("IntelMSR")?;
        let read = |msr| module.execute("ioctl_read_msr", &[msr], 1).and_then(|v| v.first().copied());
        // Temperatura massima di giunzione; se il registro non la riporta, 100 °C.
        let tjmax = read(MSR_TEMPERATURE_TARGET).map(|v| ((v >> 16) & 0xFF) as f32).filter(|t| *t >= 60.0).unwrap_or(100.0);
        let energy_unit = read(MSR_RAPL_POWER_UNIT).map(|v| 1.0 / f64::from(1u32 << ((v >> 8) & 0x1F)));
        Some(IntelCpu { module, tjmax, energy_unit, last_energy: None })
    }

    /// Temperatura del package in °C: il registro dà la distanza da TjMax.
    pub fn temperature(&self) -> Option<f32> {
        let v = *self.module.execute("ioctl_read_msr", &[MSR_PACKAGE_THERM_STATUS], 1)?.first()?;
        let t = self.tjmax - ((v >> 16) & 0x7F) as f32;
        (t > 0.0 && t < 125.0).then_some(t)
    }

    /// Consumo del package in watt (dal contatore di energia RAPL).
    pub fn package_power(&mut self) -> Option<f32> {
        let unit = self.energy_unit?;
        let raw = *self.module.execute("ioctl_read_msr", &[MSR_PKG_ENERGY_STATUS], 1)?.first()? as u32;
        let now = Instant::now();
        let watts = self.last_energy.and_then(|(prev, at)| {
            let dt = now.duration_since(at).as_secs_f64();
            (dt > 0.05).then(|| (raw.wrapping_sub(prev) as f64 * unit / dt) as f32)
        });
        self.last_energy = Some((raw, now));
        watts.filter(|w| *w >= 0.0 && *w < 1000.0)
    }
}
