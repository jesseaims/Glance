//! GPU di qualsiasi marca.
//!
//! Le schede NVIDIA si leggono con NVML, la libreria installata con il driver, che dà tutti i dati.
//! Per AMD, Intel e le altre si usano le stesse fonti di Gestione attività: i contatori di Windows
//! per uso e memoria, e i dati di prestazione del driver grafico (D3DKMT) per temperatura,
//! frequenza e ventola, che i driver WDDM 2.4 e successivi espongono.

use nvml_wrapper::Nvml;
use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor};
use windows::Wdk::Graphics::Direct3D::{
    D3DKMT_ADAPTER_PERFDATA, D3DKMT_CLOSEADAPTER, D3DKMT_NODE_PERFDATA, D3DKMT_OPENADAPTERFROMLUID,
    D3DKMT_QUERYADAPTERINFO, D3DKMTCloseAdapter, D3DKMTOpenAdapterFromLuid, D3DKMTQueryAdapterInfo,
    KMTQAITYPE_ADAPTERPERFDATA, KMTQAITYPE_NODEPERFDATA, KMTQUERYADAPTERINFOTYPE,
};
use windows::Win32::Foundation::LUID;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1};

use super::pdh::Pdh;

const VENDOR_NVIDIA: u32 = 0x10DE;
const VENDOR_MICROSOFT: u32 = 0x1414;

/// Contatori di Windows usati per le GPU non NVIDIA.
pub const PDH_ENGINE: &str = r"\GPU Engine(*)\Utilization Percentage";
pub const PDH_MEMORY: &str = r"\GPU Adapter Memory(*)\Dedicated Usage";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    Nvml,
    Windows,
}

/// La GPU scelta all'avvio e cosa sa fornire.
#[derive(Clone, Debug)]
pub struct GpuInfo {
    pub name: String,
    pub backend: Backend,
    pub luid: (i32, u32),
    pub dedicated_bytes: u64,
    pub temp: bool,
    pub clock: bool,
    pub fan: bool,
}

/// Sceglie la scheda grafica da mostrare: quella con più memoria dedicata, cioè la dedicata
/// se ce n'è una accanto alla grafica integrata.
pub fn detect() -> Option<GpuInfo> {
    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }.ok()?;
    let mut best: Option<(String, u32, LUID, u64)> = None;
    for i in 0.. {
        let Ok(adapter) = (unsafe { factory.EnumAdapters1(i) }) else { break };
        let Ok(d) = (unsafe { adapter.GetDesc1() }) else { continue };
        if d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 || d.VendorId == VENDOR_MICROSOFT {
            continue;
        }
        let dedicated = d.DedicatedVideoMemory as u64;
        if best.as_ref().is_none_or(|b| dedicated > b.3) {
            let len = d.Description.iter().position(|c| *c == 0).unwrap_or(d.Description.len());
            let name = String::from_utf16_lossy(&d.Description[..len]).trim().to_string();
            best = Some((name, d.VendorId, d.AdapterLuid, dedicated));
        }
    }
    let (name, vendor, luid, dedicated) = best?;
    let luid = (luid.HighPart, luid.LowPart);
    // GLANCE_GPU=windows forza la lettura generica anche su NVIDIA, per provarla.
    let force_windows = std::env::var("GLANCE_GPU").is_ok_and(|v| v.eq_ignore_ascii_case("windows"));
    if vendor == VENDOR_NVIDIA
        && !force_windows
        && let Some(n) = Nvml::init().ok().and_then(|n| n.device_by_index(0).ok()?.name().ok())
    {
        return Some(GpuInfo { name: n, backend: Backend::Nvml, luid, dedicated_bytes: dedicated, temp: true, clock: true, fan: true });
    }
    // Quali dati espone il driver: si prova a leggerli una volta.
    let kmt = Kmt::open(luid);
    let perf = kmt.as_ref().and_then(|k| k.adapter());
    let node = kmt.as_ref().and_then(|k| k.node());
    Some(GpuInfo {
        name,
        backend: Backend::Windows,
        luid,
        dedicated_bytes: dedicated,
        temp: perf.is_some_and(|p| p.Temperature > 0),
        clock: node.is_some_and(|n| n.Frequency > 0),
        fan: perf.is_some_and(|p| p.FanRPM > 0),
    })
}

/// Collegamento al driver grafico tramite D3DKMT.
pub struct Kmt {
    handle: u32,
}

impl Kmt {
    fn open(luid: (i32, u32)) -> Option<Kmt> {
        let mut o = D3DKMT_OPENADAPTERFROMLUID { AdapterLuid: LUID { LowPart: luid.1, HighPart: luid.0 }, hAdapter: 0 };
        (unsafe { D3DKMTOpenAdapterFromLuid(&mut o) }.0 >= 0).then_some(Kmt { handle: o.hAdapter })
    }

    fn query<T>(&self, ty: KMTQUERYADAPTERINFOTYPE, mut data: T) -> Option<T> {
        let mut q = D3DKMT_QUERYADAPTERINFO {
            hAdapter: self.handle,
            Type: ty,
            pPrivateDriverData: &mut data as *mut T as *mut _,
            PrivateDriverDataSize: std::mem::size_of::<T>() as u32,
        };
        (unsafe { D3DKMTQueryAdapterInfo(&mut q) }.0 >= 0).then_some(data)
    }

    fn adapter(&self) -> Option<D3DKMT_ADAPTER_PERFDATA> {
        self.query(KMTQAITYPE_ADAPTERPERFDATA, D3DKMT_ADAPTER_PERFDATA::default())
    }

    /// Nodo 0: il motore 3D.
    fn node(&self) -> Option<D3DKMT_NODE_PERFDATA> {
        self.query(KMTQAITYPE_NODEPERFDATA, D3DKMT_NODE_PERFDATA::default())
    }
}

impl Drop for Kmt {
    fn drop(&mut self) {
        unsafe {
            let _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: self.handle });
        }
    }
}

#[derive(Default, Clone, Copy)]
pub struct GpuWants {
    pub usage: bool,
    pub temp: bool,
    pub clock: bool,
    pub memory: bool,
    pub power: bool,
    pub fan: bool,
}

#[derive(Default)]
pub struct GpuReading {
    pub usage: Option<f32>,
    pub temp: Option<f32>,
    pub clock: Option<f32>,
    pub mem_used_gb: Option<f32>,
    pub mem_total_gb: Option<f32>,
    pub power: Option<f32>,
    pub fan_percent: Option<f32>,
    pub fan_rpm: Option<f32>,
}

const GB: f32 = 1024.0 * 1024.0 * 1024.0;

pub enum Gpu {
    Nvml(Nvml),
    Windows { kmt: Option<Kmt>, luid_tag: String, total_gb: f32 },
}

impl Gpu {
    pub fn open(info: &GpuInfo) -> Option<Gpu> {
        match info.backend {
            Backend::Nvml => Nvml::init().ok().map(Gpu::Nvml),
            Backend::Windows => Some(Gpu::Windows {
                kmt: Kmt::open(info.luid),
                // Le istanze dei contatori contengono "luid_0x<alta>_0x<bassa>".
                luid_tag: format!("luid_0x{:08x}_0x{:08x}", info.luid.0 as u32, info.luid.1),
                total_gb: info.dedicated_bytes as f32 / GB,
            }),
        }
    }

    /// Legge solo i valori richiesti.
    pub fn read(&self, w: GpuWants, pdh: Option<&Pdh>) -> GpuReading {
        match self {
            Gpu::Nvml(nvml) => read_nvml(nvml, w),
            Gpu::Windows { kmt, luid_tag, total_gb } => {
                let mut r = GpuReading::default();
                let mine = |name: &str| name.to_ascii_lowercase().contains(luid_tag.as_str());
                if w.usage
                    && let Some(p) = pdh
                {
                    // Come Gestione attività: per ogni motore si sommano i processi, e si prende il motore più occupato.
                    let mut engines = std::collections::HashMap::<String, f64>::new();
                    for (name, v) in p.values(PDH_ENGINE).into_iter().filter(|(n, _)| mine(n)) {
                        let eng = name.split("_eng_").nth(1).and_then(|s| s.split('_').next()).unwrap_or("").to_string();
                        *engines.entry(eng).or_default() += v;
                    }
                    r.usage = Some(engines.values().copied().fold(0.0, f64::max).clamp(0.0, 100.0) as f32);
                }
                if w.memory
                    && let Some(p) = pdh
                {
                    let used: f64 = p.values(PDH_MEMORY).into_iter().filter(|(n, _)| mine(n)).map(|(_, v)| v).sum();
                    r.mem_used_gb = Some(used as f32 / GB);
                    r.mem_total_gb = (*total_gb > 0.0).then_some(*total_gb);
                }
                if let Some(k) = kmt {
                    if w.temp || w.fan {
                        let perf = k.adapter();
                        if w.temp {
                            r.temp = perf.map(|p| p.Temperature as f32 / 10.0).filter(|t| *t > 0.0 && *t < 150.0);
                        }
                        if w.fan {
                            r.fan_rpm = perf.map(|p| p.FanRPM as f32).filter(|f| *f > 0.0);
                        }
                    }
                    if w.clock {
                        // Frequenza in Hz.
                        r.clock = k.node().map(|n| n.Frequency as f32 / 1_000_000.0).filter(|f| *f > 0.0);
                    }
                }
                r
            }
        }
    }
}

fn read_nvml(nvml: &Nvml, w: GpuWants) -> GpuReading {
    let mut r = GpuReading::default();
    let Ok(dev) = nvml.device_by_index(0) else { return r };
    if w.usage {
        r.usage = dev.utilization_rates().ok().map(|u| u.gpu as f32);
    }
    if w.temp {
        r.temp = dev.temperature(TemperatureSensor::Gpu).ok().map(|t| t as f32);
    }
    if w.clock {
        r.clock = dev.clock_info(Clock::Graphics).ok().map(|c| c as f32);
    }
    if w.memory
        && let Ok(m) = dev.memory_info()
    {
        r.mem_used_gb = Some(m.used as f32 / GB);
        r.mem_total_gb = Some(m.total as f32 / GB);
    }
    if w.power {
        r.power = dev.power_usage().ok().map(|mw| mw as f32 / 1000.0);
    }
    if w.fan {
        r.fan_percent = dev.fan_speed(0).ok().map(|p| p as f32);
    }
    r
}
