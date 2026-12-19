//! Raccolta dei valori. Ad ogni giro si leggono solo i dati che l'overlay mostra davvero:
//! un componente o un dato disattivato non viene mai interrogato, e le risorse che servivano
//! solo a lui (NVML, contatori, driver) vengono rilasciate.

pub mod amd;
pub mod disk;
pub mod gpu;
pub mod intel;
pub mod pawnio;
pub mod pdh;

use std::collections::HashMap;

use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

use crate::config::Config;
use crate::hardware::{ComponentKind, Hardware};

#[derive(Clone, Copy, Debug)]
pub enum Fan {
    Rpm(f32),
    Percent(f32),
}

#[derive(Clone, Debug, Default)]
pub struct Reading {
    pub usage: Option<f32>,
    pub temp: Option<f32>,
    /// MHz
    pub clock: Option<f32>,
    /// GB
    pub mem_used: Option<f32>,
    pub mem_total: Option<f32>,
    /// W
    pub power: Option<f32>,
    pub fan: Option<Fan>,
}

pub type Snapshot = HashMap<String, Reading>;

const CPU_UTIL: &str = r"\Processor Information(_Total)\% Processor Utility";
const CPU_PERF: &str = r"\Processor Information(_Total)\% Processor Performance";
const CPU_FREQ: &str = r"\Processor Information(_Total)\Processor Frequency";
const DISK_IDLE: &str = r"\PhysicalDisk(*)\% Idle Time";

pub struct Hub {
    hw: Hardware,
    pdh: Option<Pdh>,
    gpu: Option<gpu::Gpu>,
    gpu_failed: bool,
    cpu_sensor: Option<CpuSensor>,
    cpu_failed: bool,
    disk_temps: HashMap<u32, disk::DiskTemp>,
}

use pdh::Pdh;

impl Hub {
    pub fn new(hw: Hardware) -> Hub {
        Hub {
            hw,
            pdh: Pdh::new(),
            gpu: None,
            gpu_failed: false,
            cpu_sensor: None,
            cpu_failed: false,
            disk_temps: HashMap::new(),
        }
    }

    pub fn hardware(&self) -> &Hardware {
        &self.hw
    }

    pub fn poll(&mut self, cfg: &Config) -> Snapshot {
        let visible = |id: &str| cfg.components.iter().find(|c| c.id == id && c.is_visible());
        let cpu = visible("cpu").filter(|_| self.hw.component("cpu").is_some());
        let gpu_cfg = visible("gpu").filter(|_| self.hw.component("gpu").is_some());
        let ram = visible("ram");
        let disks: Vec<(String, u32, bool, bool)> = self
            .hw
            .components
            .iter()
            .filter(|c| c.kind == ComponentKind::Disk)
            .filter_map(|c| {
                let cc = visible(&c.id)?;
                Some((c.id.clone(), c.disk_number?, cc.usage, cc.temp && c.caps.temp))
            })
            .collect();

        // Contatori di Windows: solo quelli che servono.
        if let Some(p) = &mut self.pdh {
            p.ensure(CPU_UTIL, cpu.is_some_and(|c| c.usage));
            p.ensure(CPU_PERF, cpu.is_some_and(|c| c.clock));
            p.ensure(CPU_FREQ, cpu.is_some_and(|c| c.clock));
            p.ensure(DISK_IDLE, disks.iter().any(|d| d.2));
            let gpu_pdh = self.hw.gpu.as_ref().is_some_and(|g| g.backend == gpu::Backend::Windows);
            p.ensure(gpu::PDH_ENGINE, gpu_pdh && gpu_cfg.is_some_and(|g| g.usage));
            p.ensure(gpu::PDH_MEMORY, gpu_pdh && gpu_cfg.is_some_and(|g| g.memory));
            p.collect();
        }

        let mut snap = Snapshot::new();

        if let Some(c) = cpu {
            let mut r = Reading::default();
            if let Some(p) = &self.pdh {
                if c.usage {
                    r.usage = p.value(CPU_UTIL).map(|v| v.clamp(0.0, 100.0) as f32);
                }
                if c.clock {
                    r.clock = match (p.value(CPU_PERF), p.value(CPU_FREQ)) {
                        (Some(perf), Some(base)) if base > 0.0 => Some((base * perf / 100.0) as f32),
                        _ => None,
                    };
                }
            }
            let needs_sensor = (c.temp || c.power) && self.hw.pawnio == pawnio::Status::Ready;
            if needs_sensor && self.cpu_sensor.is_none() && !self.cpu_failed {
                let name = self.hw.component("cpu").map(|c| c.model.clone()).unwrap_or_default();
                self.cpu_sensor = CpuSensor::open(&name);
                self.cpu_failed = self.cpu_sensor.is_none();
            }
            if !needs_sensor {
                self.cpu_sensor = None;
            }
            if let Some(a) = &mut self.cpu_sensor {
                if c.temp {
                    r.temp = a.temperature();
                }
                if c.power {
                    r.power = a.package_power();
                }
            }
            snap.insert("cpu".into(), r);
        } else {
            self.cpu_sensor = None;
        }

        if let Some(g) = gpu_cfg {
            if self.gpu.is_none() && !self.gpu_failed {
                self.gpu = self.hw.gpu.as_ref().and_then(gpu::Gpu::open);
                self.gpu_failed = self.gpu.is_none();
            }
            if let Some(dev) = &self.gpu {
                let gr = dev.read(
                    gpu::GpuWants {
                        usage: g.usage,
                        temp: g.temp,
                        clock: g.clock,
                        memory: g.memory,
                        power: g.power,
                        fan: g.fan,
                    },
                    self.pdh.as_ref(),
                );
                snap.insert(
                    "gpu".into(),
                    Reading {
                        usage: gr.usage,
                        temp: gr.temp,
                        clock: gr.clock,
                        mem_used: gr.mem_used_gb,
                        mem_total: gr.mem_total_gb,
                        power: gr.power,
                        fan: gr.fan_percent.map(Fan::Percent).or(gr.fan_rpm.map(Fan::Rpm)),
                    },
                );
            }
        } else {
            // Nessun dato GPU richiesto: si rilascia NVML o il driver.
            self.gpu = None;
            self.gpu_failed = false;
        }

        if let Some(m) = ram
            && (m.usage || m.memory)
        {
            let mut st = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
            if unsafe { GlobalMemoryStatusEx(&mut st) }.is_ok() {
                const GB: f32 = 1024.0 * 1024.0 * 1024.0;
                let total = st.ullTotalPhys as f32 / GB;
                let used = (st.ullTotalPhys - st.ullAvailPhys) as f32 / GB;
                snap.insert(
                    "ram".into(),
                    Reading {
                        usage: m.usage.then_some(st.dwMemoryLoad as f32),
                        mem_used: m.memory.then_some(used),
                        mem_total: m.memory.then_some(total),
                        ..Default::default()
                    },
                );
            }
        }

        if !disks.is_empty() {
            let idle = self.pdh.as_ref().map(|p| p.values(DISK_IDLE)).unwrap_or_default();
            self.disk_temps.retain(|n, _| disks.iter().any(|d| d.1 == *n && d.3));
            for (id, number, want_usage, want_temp) in disks {
                let mut r = Reading::default();
                if want_usage {
                    r.usage = idle
                        .iter()
                        .find(|(name, _)| {
                            name.split_whitespace().next().and_then(|n| n.parse::<u32>().ok()) == Some(number)
                        })
                        .map(|(_, v)| (100.0 - *v).clamp(0.0, 100.0) as f32);
                }
                if want_temp {
                    r.temp = self.disk_temps.entry(number).or_insert_with(|| disk::DiskTemp::new(number)).read();
                }
                snap.insert(id, r);
            }
        } else {
            self.disk_temps.clear();
        }

        snap
    }
}

/// Sensore di temperatura e consumo della CPU, tramite PawnIO.
enum CpuSensor {
    Amd(amd::AmdCpu),
    Intel(intel::IntelCpu),
}

impl CpuSensor {
    fn open(name: &str) -> Option<CpuSensor> {
        amd::AmdCpu::open(name).map(CpuSensor::Amd).or_else(|| intel::IntelCpu::open().map(CpuSensor::Intel))
    }

    fn temperature(&self) -> Option<f32> {
        match self {
            CpuSensor::Amd(a) => a.temperature(),
            CpuSensor::Intel(i) => i.temperature(),
        }
    }

    fn package_power(&mut self) -> Option<f32> {
        match self {
            CpuSensor::Amd(a) => a.package_power(),
            CpuSensor::Intel(i) => i.package_power(),
        }
    }
}
