//! Contatori prestazioni di Windows (PDH), gli stessi usati da Gestione attività.
//! Si usano i nomi inglesi dei contatori, così funziona su Windows in qualunque lingua.

use std::collections::HashMap;

use windows::Win32::System::Performance::{
    PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER,
    PDH_HQUERY, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhGetFormattedCounterValue, PdhOpenQueryW, PdhRemoveCounter,
};
use windows::core::PCWSTR;

use crate::win;

const PDH_MORE_DATA: u32 = 0x8000_07D2;
/// PDH_FMT_NOCAP100: non tagliare i valori a 100.
const FMT: windows::Win32::System::Performance::PDH_FMT = windows::Win32::System::Performance::PDH_FMT(PDH_FMT_DOUBLE.0 | 0x0000_8000);

pub struct Pdh {
    query: PDH_HQUERY,
    counters: HashMap<&'static str, PDH_HCOUNTER>,
}

unsafe impl Send for Pdh {}

impl Pdh {
    pub fn new() -> Option<Pdh> {
        let mut query = PDH_HQUERY::default();
        let r = unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) };
        (r == 0).then_some(Pdh { query, counters: HashMap::new() })
    }

    /// Aggiunge o rimuove un contatore in base a `wanted`: i contatori non richiesti non costano nulla.
    pub fn ensure(&mut self, path: &'static str, wanted: bool) {
        match (wanted, self.counters.get(path).copied()) {
            (true, None) => {
                let w = win::wide(path);
                let mut c = PDH_HCOUNTER::default();
                if unsafe { PdhAddEnglishCounterW(self.query, PCWSTR(w.as_ptr()), 0, &mut c) } == 0 {
                    self.counters.insert(path, c);
                }
            }
            (false, Some(c)) => {
                unsafe {
                    PdhRemoveCounter(c);
                }
                self.counters.remove(path);
            }
            _ => {}
        }
    }

    pub fn collect(&mut self) {
        if !self.counters.is_empty() {
            unsafe {
                PdhCollectQueryData(self.query);
            }
        }
    }

    pub fn value(&self, path: &'static str) -> Option<f64> {
        let c = *self.counters.get(path)?;
        let mut v = PDH_FMT_COUNTERVALUE::default();
        let r = unsafe { PdhGetFormattedCounterValue(c, FMT, None, &mut v) };
        (r == 0 && v.CStatus == 0).then(|| unsafe { v.Anonymous.doubleValue })
    }

    /// Valori di un contatore con istanze multiple (es. "\PhysicalDisk(*)\% Idle Time").
    pub fn values(&self, path: &'static str) -> Vec<(String, f64)> {
        let Some(&c) = self.counters.get(path) else { return Vec::new() };
        let mut size = 0u32;
        let mut count = 0u32;
        let r = unsafe {
            PdhGetFormattedCounterArrayW(c, FMT, &mut size, &mut count, None)
        };
        if r != PDH_MORE_DATA || size == 0 {
            return Vec::new();
        }
        let items = (size as usize).div_ceil(std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>());
        let mut buf = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); items + 1];
        let r = unsafe {
            PdhGetFormattedCounterArrayW(
                c,
                FMT,
                &mut size,
                &mut count,
                Some(buf.as_mut_ptr()),
            )
        };
        if r != 0 {
            return Vec::new();
        }
        buf[..count as usize]
            .iter()
            .filter(|it| it.FmtValue.CStatus == 0)
            .map(|it| unsafe {
                (it.szName.to_string().unwrap_or_default(), it.FmtValue.Anonymous.doubleValue)
            })
            .collect()
    }
}

impl Drop for Pdh {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}
