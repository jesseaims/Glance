//! GPU NVIDIA tramite NVML, la libreria ufficiale installata con il driver.

use nvml_wrapper::Nvml;
use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor};

pub fn detect_name() -> Option<String> {
    let nvml = Nvml::init().ok()?;
    nvml.device_by_index(0).ok()?.name().ok()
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
}

pub struct Gpu {
    nvml: Nvml,
}

impl Gpu {
    pub fn open() -> Option<Gpu> {
        Nvml::init().ok().map(|nvml| Gpu { nvml })
    }

    /// Legge solo i valori richiesti.
    pub fn read(&self, w: GpuWants) -> GpuReading {
        let mut r = GpuReading::default();
        let Ok(dev) = self.nvml.device_by_index(0) else { return r };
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
            const GB: f32 = 1024.0 * 1024.0 * 1024.0;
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
}
