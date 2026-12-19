#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod autostart;
mod config;
mod hardware;
mod hotkey;
mod i18n;
mod model;
mod overlay;
mod pawnio_setup;
mod style;
mod tray;
mod monitors;
mod sensors;
mod settings_ui;
mod win;

slint::include_modules!();

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--probe") {
        probe();
    } else if args.iter().any(|a| a == "--settings") {
        settings_ui::run();
    } else {
        app::run(&args);
    }
}

/// Diagnostica: elenca l'hardware rilevato e stampa alcune letture.
fn probe() {
    for m in monitors::list() { println!("monitor {} {:?} primary={} dpi={} work={:?}", m.device, m.name, m.primary, m.dpi_scale, m.work); }
    let hw = hardware::detect();
    println!("PawnIO: {}", hw.pawnio.describe());
    println!("Memoria: {:?}", hw.memory_type);
    for c in &hw.components {
        println!("- {:<28} {:<10} {:?} driver={:?}", c.id, c.default_label, c.model, c.needs_driver);
    }
    let mut cfg = config::Config::default();
    cfg.merge_hardware(&hw);
    for c in &mut cfg.components {
        c.enabled = true;
        c.clock = true;
        c.memory = true;
        c.power = true;
        c.fan = true;
    }
    let mut hub = sensors::Hub::new(hw);
    for _ in 0..3 {
        let snap = hub.poll(&cfg);
        let mut keys: Vec<_> = snap.keys().cloned().collect();
        keys.sort();
        for k in keys {
            println!("{k:<28} {:?}", snap[&k]);
        }
        println!("--");
        std::thread::sleep(std::time::Duration::from_millis(1000));
    }
}
