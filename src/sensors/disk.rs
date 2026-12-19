//! Dischi: elenco, modello e temperatura tramite le API di archiviazione di Windows.
//! Non servono driver né privilegi di amministratore: le query usano handle senza diritti di accesso.

use crate::win::{self, Handle};

const IOCTL_STORAGE_QUERY_PROPERTY: u32 = 0x002D_1400;
const IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS: u32 = 0x0056_0000;

const STORAGE_DEVICE_PROPERTY: u32 = 0;
const STORAGE_DEVICE_SEEK_PENALTY_PROPERTY: u32 = 7;
const STORAGE_DEVICE_TEMPERATURE_PROPERTY: u32 = 52;

const BUS_ATA: u32 = 3;
const BUS_USB: u32 = 7;
const BUS_SATA: u32 = 11;
const BUS_NVME: u32 = 17;

#[derive(Clone, Debug)]
pub struct DiskInfo {
    pub number: u32,
    pub model: String,
    pub serial: String,
    pub bus: u32,
    pub ssd: bool,
    pub system: bool,
    pub has_temp: bool,
}

impl DiskInfo {
    pub fn id(&self) -> String {
        if self.serial.is_empty() {
            format!("disk:{}#{}", self.model, self.number)
        } else {
            format!("disk:{}", self.serial)
        }
    }

    pub fn kind_label(&self) -> &'static str {
        match (self.bus, self.ssd) {
            (BUS_NVME, _) => "NVMe",
            (BUS_USB, _) => "USB",
            (_, true) => "SSD",
            _ => "HDD",
        }
    }

    pub fn default_thresholds(&self) -> (f32, f32) {
        match (self.bus, self.ssd) {
            (BUS_NVME, _) => (65.0, 75.0),
            (_, true) => (55.0, 65.0),
            _ => (48.0, 55.0),
        }
    }
}

fn open_disk(number: u32) -> Option<Handle> {
    win::open_device(&format!(r"\\.\PhysicalDrive{number}"), 0)
}

/// STORAGE_PROPERTY_QUERY: PropertyId, QueryType (0 = standard), AdditionalParameters.
fn query(h: &Handle, property: u32, out: &mut [u8]) -> Option<usize> {
    let mut q = [0u8; 12];
    q[0..4].copy_from_slice(&property.to_le_bytes());
    win::ioctl(h, IOCTL_STORAGE_QUERY_PROPERTY, &q, out)
}

pub fn enumerate() -> Vec<DiskInfo> {
    let system = system_disk_number();
    let mut list = Vec::new();
    for number in 0..32 {
        let Some(h) = open_disk(number) else { continue };
        let mut buf = [0u8; 1024];
        let Some(n) = query(&h, STORAGE_DEVICE_PROPERTY, &mut buf) else { continue };
        if n < 36 {
            continue;
        }
        // STORAGE_DEVICE_DESCRIPTOR: offset di vendor (12), prodotto (16), seriale (24), bus (28).
        let vendor = win::ascii_at(&buf, win::read_u32(&buf, 12) as usize);
        let product = win::ascii_at(&buf, win::read_u32(&buf, 16) as usize);
        let serial = win::ascii_at(&buf, win::read_u32(&buf, 24) as usize);
        let bus = win::read_u32(&buf, 28);
        let model = match (vendor.is_empty(), product.is_empty()) {
            (false, false) if !product.starts_with(&vendor) => format!("{vendor} {product}"),
            (_, false) => product,
            _ => format!("{} {number}", crate::i18n::t("Disco", "Disk")),
        };
        let ssd = bus == BUS_NVME || !seek_penalty(&h).unwrap_or(true);
        let has_temp = read_temp(&h).is_some();
        let _ = (BUS_ATA, BUS_SATA);
        list.push(DiskInfo {
            number,
            model,
            serial: serial.trim_end_matches('.').to_string(),
            bus,
            ssd,
            system: system == Some(number),
            has_temp,
        });
    }
    // Disco di sistema per primo, poi in ordine di numero.
    list.sort_by_key(|d| (!d.system, d.number));
    list
}

fn seek_penalty(h: &Handle) -> Option<bool> {
    let mut buf = [0u8; 12];
    query(h, STORAGE_DEVICE_SEEK_PENALTY_PROPERTY, &mut buf)?;
    Some(buf[8] != 0)
}

/// STORAGE_TEMPERATURE_DATA_DESCRIPTOR: InfoCount a 12, prima STORAGE_TEMPERATURE_INFO a 24 (Temperature a +2).
fn read_temp(h: &Handle) -> Option<f32> {
    let mut buf = [0u8; 256];
    let n = query(h, STORAGE_DEVICE_TEMPERATURE_PROPERTY, &mut buf)?;
    if n < 28 {
        return None;
    }
    let count = win::read_u16(&buf, 12);
    if count == 0 {
        return None;
    }
    let t = i16::from_le_bytes([buf[26], buf[27]]);
    // Valori assurdi = sensore non valido.
    (t > -40 && t < 150 && t != 0).then_some(t as f32)
}

fn system_disk_number() -> Option<u32> {
    let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    let h = win::open_device(&format!(r"\\.\{drive}"), 0)?;
    // VOLUME_DISK_EXTENTS: NumberOfDiskExtents (4) + padding (4) + DISK_EXTENT { DiskNumber, ... }.
    let mut buf = [0u8; 64];
    win::ioctl(&h, IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS, &[], &mut buf)?;
    (win::read_u32(&buf, 0) > 0).then(|| win::read_u32(&buf, 8))
}

/// Lettore di temperatura per un disco: tiene aperto l'handle tra una lettura e l'altra.
pub struct DiskTemp {
    number: u32,
    handle: Option<Handle>,
}

impl DiskTemp {
    pub fn new(number: u32) -> Self {
        Self { number, handle: None }
    }

    pub fn read(&mut self) -> Option<f32> {
        if self.handle.is_none() {
            self.handle = open_disk(self.number);
        }
        let t = read_temp(self.handle.as_ref()?);
        if t.is_none() {
            self.handle = None; // riprova ad aprirlo al giro successivo
        }
        t
    }
}

