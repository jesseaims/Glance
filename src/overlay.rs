//! La finestra overlay: trasparente, sempre in primo piano, non riceve clic né focus.
//! Disegnata con Direct2D/DirectWrite in una bitmap con trasparenza per pixel
//! (UpdateLayeredWindow): nessun timer né animazione, si ridisegna solo quando arrivano dati nuovi.

use windows::Win32::Foundation::{COLORREF, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_RENDER_TARGET_USAGE_NONE,
    D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES, D2D1_DASH_STYLE_DASH, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
    D2D1CreateFactory, ID2D1DCRenderTarget, ID2D1Factory, ID2D1RenderTarget,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_FEATURE, DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_TEXT_RANGE,
    DWriteCreateFactory, IDWriteFactory5, IDWriteFontCollection1, IDWriteTextFormat, IDWriteTextLayout,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC,
    CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HBITMAP, HDC, ReleaseDC, SelectObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, HWND_TOPMOST, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SetWindowLongPtrW, SetWindowPos, ShowWindow, ULW_ALPHA, UpdateLayeredWindow,
    WS_EX_TRANSPARENT,
};
use windows::core::{Interface, PCWSTR};

use crate::config::{Anchor, Config, Layout};
use crate::model::{self, CellState, Row};
use crate::monitors::Monitor;
use crate::style::{self, Palette, Rgba, metrics as m};

static FONT: &[u8] = include_bytes!("../assets/fonts/Geist-Latin.ttf");
const FAMILY: &str = "Geist";

fn pt(x: f32, y: f32) -> windows_numerics::Vector2 {
    windows_numerics::Vector2 { x, y }
}

fn color(c: Rgba) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: c.0, g: c.1, b: c.2, a: c.3 }
}

/// Fabbriche Direct2D/DirectWrite e il font incorporato. Una sola istanza per processo.
pub struct Gfx {
    d2d: ID2D1Factory,
    dw: IDWriteFactory5,
    fonts: Option<IDWriteFontCollection1>,
    rt: ID2D1DCRenderTarget,
}

impl Gfx {
    pub fn new() -> windows::core::Result<Gfx> {
        unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dw: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let fonts = load_font(&dw).ok();
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                // Software: il riquadro è minuscolo e così non si carica il driver DirectX della GPU (~70 MB).
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let rt = d2d.CreateDCRenderTarget(&props)?;
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            Ok(Gfx { d2d, dw, fonts, rt })
        }
    }

    fn format(&self, size: f32, weight: i32) -> Option<IDWriteTextFormat> {
        let family = crate::win::wide(if self.fonts.is_some() { FAMILY } else { "Segoe UI" });
        let locale = crate::win::wide("it-it");
        unsafe {
            self.dw
                .CreateTextFormat(
                    PCWSTR(family.as_ptr()),
                    self.fonts.as_ref().map(|c| c.cast().unwrap()).as_ref(),
                    DWRITE_FONT_WEIGHT(weight),
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    PCWSTR(locale.as_ptr()),
                )
                .ok()
        }
    }

    fn layout(&self, text: &str, fmt: &IDWriteTextFormat) -> Option<IDWriteTextLayout> {
        let w: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let l = self.dw.CreateTextLayout(&w, fmt, 4096.0, 4096.0).ok()?;
            // Cifre tabulari: i numeri non "ballano" quando cambiano.
            if let Ok(t) = self.dw.CreateTypography() {
                let _ = t.AddFontFeature(DWRITE_FONT_FEATURE { nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, parameter: 1 });
                let _ = l.SetTypography(&t, DWRITE_TEXT_RANGE { startPosition: 0, length: w.len() as u32 });
            }
            Some(l)
        }
    }
}

fn load_font(dw: &IDWriteFactory5) -> windows::core::Result<IDWriteFontCollection1> {
    unsafe {
        let loader = dw.CreateInMemoryFontFileLoader()?;
        dw.RegisterFontFileLoader(&loader)?;
        let file = loader.CreateInMemoryFontFileReference(dw, FONT.as_ptr() as _, FONT.len() as u32, None)?;
        let builder = dw.CreateFontSetBuilder()?;
        builder.AddFontFile(&file)?;
        let set = builder.CreateFontSet()?;
        dw.CreateFontCollectionFromFontSet(&set)
    }
}

/// Un blocco di testo misurato, pronto da disegnare.
struct Text {
    layout: IDWriteTextLayout,
    width: f32,
    height: f32,
    baseline: f32,
}

impl Text {
    fn new(gfx: &Gfx, s: &str, fmt: &IDWriteTextFormat) -> Option<Text> {
        let layout = gfx.layout(s, fmt)?;
        unsafe {
            let mut mt = Default::default();
            layout.GetMetrics(&mut mt).ok()?;
            let mut lines = [Default::default(); 1];
            let mut count = 0;
            let _ = layout.GetLineMetrics(Some(&mut lines), &mut count);
            Some(Text { width: mt.widthIncludingTrailingWhitespace, height: mt.height, baseline: lines[0].baseline, layout })
        }
    }
}

struct Formats {
    value: IDWriteTextFormat,
    label: IDWriteTextFormat,
    unit: IDWriteTextFormat,
}

/// Una superficie di disegno con trasparenza per pixel, riusata finché non cambia dimensione.
struct Surface {
    dc: HDC,
    bmp: HBITMAP,
    w: i32,
    h: i32,
}

impl Surface {
    fn new(w: i32, h: i32) -> Option<Surface> {
        unsafe {
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            ReleaseDC(None, screen);
            let bi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            SelectObject(dc, bmp.into());
            Some(Surface { dc, bmp, w, h })
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

pub struct Overlay {
    pub hwnd: HWND,
    surface: Option<Surface>,
    shown: bool,
    pub moving: bool,
    /// Ultima posizione e dimensione applicate (pixel fisici).
    pub rect: RECT,
}

fn snap(v: f32) -> f32 {
    v.round()
}

impl Overlay {
    pub fn new(hwnd: HWND) -> Overlay {
        Overlay { hwnd, surface: None, shown: false, moving: false, rect: RECT::default() }
    }

    pub fn hide(&mut self) {
        if self.shown {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
            self.shown = false;
        }
    }

    /// In modalità "sposta" l'overlay riceve il mouse e si può trascinare.
    pub fn set_moving(&mut self, moving: bool) {
        self.moving = moving;
        unsafe {
            let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            let ex = if moving { ex & !(WS_EX_TRANSPARENT.0 as isize) } else { ex | WS_EX_TRANSPARENT.0 as isize };
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, ex);
        }
    }

    /// Disegna le righe e posiziona la finestra sul monitor scelto.
    pub fn render(&mut self, gfx: &Gfx, cfg: &Config, monitor: &Monitor, rows: &[Row]) {
        if rows.is_empty() && !self.moving {
            self.hide();
            return;
        }
        let s = cfg.scale * monitor.dpi_scale;
        let pal = style::palette(cfg);
        let Some(fmts) = (|| {
            Some(Formats {
                value: gfx.format(m::VALUE * s, 600)?,
                label: gfx.format(m::LABEL * s, 500)?,
                unit: gfx.format(m::UNIT * s, 500)?,
            })
        })() else {
            return;
        };
        let placeholder;
        let rows = if rows.is_empty() {
            placeholder = vec![Row {
                id: String::new(),
                label: "Glance".into(),
                cells: Default::default(),
                usage: None,
            }];
            &placeholder[..]
        } else {
            rows
        };
        let scene = match cfg.layout {
            Layout::Vertical => vertical(gfx, &fmts, rows, s),
            Layout::Horizontal => horizontal(gfx, &fmts, rows, s),
        };
        let Some(scene) = scene else { return };

        // Margine attorno al riquadro per il contorno della modalità "sposta".
        let halo = halo_px(cfg, monitor) as f32;
        let w = (scene.w + 2.0 * halo).ceil() as i32;
        let h = (scene.h + 2.0 * halo).ceil() as i32;
        if self.surface.as_ref().is_none_or(|sf| sf.w != w || sf.h != h) {
            self.surface = Surface::new(w, h);
        }
        let Some(sf) = &self.surface else { return };

        unsafe {
            let rt = &gfx.rt;
            if rt.BindDC(sf.dc, &RECT { left: 0, top: 0, right: w, bottom: h }).is_err() {
                return;
            }
            rt.BeginDraw();
            rt.Clear(Some(&color(Rgba(0.0, 0.0, 0.0, 0.0))));
            let base: &ID2D1RenderTarget = &rt.cast().unwrap();
            draw_scene(base, &gfx.d2d, &scene, &pal, halo, s, cfg.bg_opacity, self.moving);
            if rt.EndDraw(None, None).is_err() {
                // Target perso (es. cambio scheda video): si ricrea al prossimo giro.
                self.surface = None;
                return;
            }
        }

        let (x, y) = position(cfg, monitor, w, h, halo as i32);
        self.rect = RECT { left: x, top: y, right: x + w, bottom: y + h };
        self.present(x, y);
    }

    fn present(&mut self, x: i32, y: i32) {
        let Some(sf) = &self.surface else { return };
        unsafe {
            let screen = GetDC(None);
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let _ = UpdateLayeredWindow(
                self.hwnd,
                Some(screen),
                Some(&POINT { x, y }),
                Some(&SIZE { cx: sf.w, cy: sf.h }),
                Some(sf.dc),
                Some(&POINT { x: 0, y: 0 }),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            ReleaseDC(None, screen);
            if !self.shown {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.shown = true;
            }
            // I giochi in borderless a volte si mettono sopra: si riafferma il primo piano.
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
}

/// Margine trasparente attorno al riquadro, in pixel fisici.
pub fn halo_px(cfg: &Config, mon: &Monitor) -> i32 {
    snap(4.0 * cfg.scale * mon.dpi_scale) as i32
}

/// La griglia 3×3 del monitor, visibile solo in modalità "sposta": mostra dove l'overlay si aggancia.
pub struct GridWindow {
    hwnd: HWND,
    surface: Option<Surface>,
    shown_on: Option<RECT>,
}

impl GridWindow {
    pub fn new(hwnd: HWND) -> GridWindow {
        GridWindow { hwnd, surface: None, shown_on: None }
    }

    pub fn hide(&mut self) {
        if self.shown_on.take().is_some() {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
            self.surface = None;
        }
    }

    pub fn show(&mut self, gfx: &Gfx, mon: &Monitor, cfg: &Config) {
        if self.shown_on == Some(mon.full) {
            return;
        }
        let r = mon.full;
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        self.surface = Surface::new(w, h);
        let Some(sf) = &self.surface else { return };
        let pal = style::palette(cfg);
        let s = mon.dpi_scale;
        unsafe {
            let rt = &gfx.rt;
            if rt.BindDC(sf.dc, &RECT { left: 0, top: 0, right: w, bottom: h }).is_err() {
                return;
            }
            rt.BeginDraw();
            rt.Clear(Some(&color(Rgba(0.0, 0.0, 0.0, 0.12))));
            let line = rt.CreateSolidColorBrush(&color(Rgba(0.953, 0.914, 0.855, 0.35)), None).ok();
            let dot = rt.CreateSolidColorBrush(&color(pal.accent), None).ok();
            let props = D2D1_STROKE_STYLE_PROPERTIES { dashStyle: D2D1_DASH_STYLE_DASH, ..Default::default() };
            let stroke = gfx.d2d.CreateStrokeStyle(&props, None).ok();
            if let Some(b) = &line {
                for i in 1..3 {
                    let x = (w as f32 * i as f32 / 3.0).round() + 0.5;
                    let y = (h as f32 * i as f32 / 3.0).round() + 0.5;
                    rt.DrawLine(pt(x, 0.0), pt(x, h as f32), b, 1.0 * s, stroke.as_ref());
                    rt.DrawLine(pt(0.0, y), pt(w as f32, y), b, 1.0 * s, stroke.as_ref());
                }
            }
            if let Some(b) = &dot {
                // Un segno per ognuna delle 8 posizioni di aggancio.
                let mg = cfg.margin as f32 * s;
                let xs = [mg, w as f32 / 2.0, w as f32 - mg];
                let ys = [mg, h as f32 / 2.0, h as f32 - mg];
                for (iy, y) in ys.iter().enumerate() {
                    for (ix, x) in xs.iter().enumerate() {
                        if ix == 1 && iy == 1 {
                            continue;
                        }
                        let e = windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                            point: pt(*x, *y),
                            radiusX: 4.0 * s,
                            radiusY: 4.0 * s,
                        };
                        rt.FillEllipse(&e, b);
                    }
                }
            }
            // Didascalia al centro: come si sposta e come si esce.
            if let Some(fmt) = gfx.format(13.0 * s, 500)
                && let Some(t) = Text::new(gfx, crate::i18n::t("Trascina l'overlay  ·  Doppio clic o Esc per finire", "Drag the overlay  ·  Double-click or Esc to finish"), &fmt)
            {
                let (px, py) = (14.0 * s, 9.0 * s);
                let x = ((w as f32 - t.width) / 2.0).round();
                let y = ((h as f32 - t.height) / 2.0).round();
                let pill = D2D_RECT_F { left: x - px, top: y - py, right: x + t.width + px, bottom: y + t.height + py };
                if let Ok(bg) = rt.CreateSolidColorBrush(&color(Rgba(0.043, 0.063, 0.098, 0.92)), None) {
                    let r = 8.0 * s;
                    rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: pill, radiusX: r, radiusY: r }, &bg);
                }
                if let Ok(fg) = rt.CreateSolidColorBrush(&color(Rgba(0.953, 0.914, 0.855, 1.0)), None) {
                    rt.DrawTextLayout(pt(x, y), &t.layout, &fg, D2D1_DRAW_TEXT_OPTIONS_NONE);
                }
            }
            let _ = rt.EndDraw(None, None);
            let screen = GetDC(None);
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            let _ = UpdateLayeredWindow(
                self.hwnd,
                Some(screen),
                Some(&POINT { x: r.left, y: r.top }),
                Some(&SIZE { cx: w, cy: h }),
                Some(sf.dc),
                Some(&POINT { x: 0, y: 0 }),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            ReleaseDC(None, screen);
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        self.shown_on = Some(r);
    }
}

/// Posizione dell'angolo in alto a sinistra della finestra, in pixel fisici.
pub fn position(cfg: &Config, mon: &Monitor, w: i32, h: i32, halo: i32) -> (i32, i32) {
    let r = mon.full;
    let margin = (cfg.margin as f32 * mon.dpi_scale).round() as i32 - halo;
    let (mw, mh) = (r.right - r.left, r.bottom - r.top);
    let left = r.left + margin;
    let right = r.right - w - margin;
    let cx = r.left + (mw - w) / 2;
    let top = r.top + margin;
    let bottom = r.bottom - h - margin;
    let cy = r.top + (mh - h) / 2;
    let (x, y) = match cfg.anchor {
        Anchor::TopLeft => (left, top),
        Anchor::TopCenter => (cx, top),
        Anchor::TopRight => (right, top),
        Anchor::MiddleLeft => (left, cy),
        Anchor::MiddleRight => (right, cy),
        Anchor::BottomLeft => (left, bottom),
        Anchor::BottomCenter => (cx, bottom),
        Anchor::BottomRight => (right, bottom),
        Anchor::Custom => (
            r.left + (cfg.custom_pos.0 as f32 * mon.dpi_scale).round() as i32 - halo,
            r.top + (cfg.custom_pos.1 as f32 * mon.dpi_scale).round() as i32 - halo,
        ),
    };
    // Mai fuori dallo schermo.
    (x.clamp(r.left - halo, (r.right - w + halo).max(r.left)), y.clamp(r.top - halo, (r.bottom - h + halo).max(r.top)))
}

// ---------- impaginazione ----------

struct Item {
    text: Text,
    x: f32,
    /// Posizione della linea di base.
    base: f32,
    tone: Tone,
}

#[derive(Clone, Copy)]
enum Tone {
    Value(CellState),
    Unit(CellState),
    Label,
}

struct Bar {
    x: f32,
    y: f32,
    w: f32,
}

struct Scene {
    w: f32,
    h: f32,
    items: Vec<Item>,
    bars: Vec<Bar>,
    dividers: Vec<(f32, f32, f32)>,
}

/// Una cella misurata: numero + unità affiancati.
struct Measured {
    value: Text,
    unit: Option<Text>,
    state: CellState,
}

fn measure_cell(gfx: &Gfx, f: &Formats, value: &str, unit: &str, state: CellState) -> Option<Measured> {
    Some(Measured {
        value: Text::new(gfx, value, &f.value)?,
        unit: if unit.is_empty() { None } else { Some(Text::new(gfx, unit, &f.unit)?) },
        state,
    })
}

fn cell_width(c: &Measured, s: f32) -> f32 {
    c.value.width + c.unit.as_ref().map(|u| u.width + 1.5 * s).unwrap_or(0.0)
}

fn push_cell(items: &mut Vec<Item>, c: Measured, right_edge: f32, base: f32, s: f32) {
    let mut x = right_edge;
    if let Some(u) = c.unit {
        x -= u.width;
        items.push(Item { x, base, tone: Tone::Unit(c.state), text: u });
        x -= 1.5 * s;
    }
    x -= c.value.width;
    items.push(Item { x, base, tone: Tone::Value(c.state), text: c.value });
}

fn vertical(gfx: &Gfx, f: &Formats, rows: &[Row], s: f32) -> Option<Scene> {
    // Colonne presenti in almeno una riga, larghezza stabile grazie ai testi campione.
    let mut col_w = [0f32; model::COLUMNS];
    let mut used = [false; model::COLUMNS];
    for r in rows {
        for (i, c) in r.cells.iter().enumerate() {
            if c.is_some() {
                used[i] = true;
            }
        }
    }
    for i in 0..model::COLUMNS {
        if used[i] {
            let (v, u) = model::column_template(i);
            col_w[i] = cell_width(&measure_cell(gfx, f, v, u, CellState::Normal)?, s);
        }
    }
    let labels: Vec<Text> = rows.iter().map(|r| Text::new(gfx, &r.label, &f.label)).collect::<Option<_>>()?;
    let label_w = labels.iter().map(|t| t.width).fold(0.0, f32::max);
    let value_h = Text::new(gfx, "0", &f.value)?;

    let pad_x = snap(m::PAD_X * s);
    let pad_y = snap(m::PAD_Y * s);
    let gap = snap(m::COL_GAP * s);
    let row_h = snap(value_h.height + m::ROW_GAP * s);
    let mut items = Vec::new();
    let mut bars = Vec::new();
    let mut y = pad_y;
    let mut width = pad_x + label_w;
    for i in 0..model::COLUMNS {
        if used[i] {
            width += gap + col_w[i];
        }
    }
    width += pad_x;
    let has_bars = rows.iter().any(|r| r.usage.is_some());

    for (r, label) in rows.iter().zip(labels) {
        let base = snap(y + value_h.baseline);
        items.push(Item { x: pad_x, base, tone: Tone::Label, text: label });
        let mut x = pad_x + label_w;
        for i in 0..model::COLUMNS {
            if !used[i] {
                continue;
            }
            x += gap + col_w[i];
            if let Some(c) = &r.cells[i] {
                push_cell(&mut items, measure_cell(gfx, f, &c.value, &c.unit, c.state)?, snap(x), base, s);
            }
        }
        if let Some(u) = r.usage {
            // La barra è lunga esattamente quanto la percentuale d'uso.
            let full = width - 2.0 * pad_x;
            bars.push(Bar { x: pad_x, y: snap(y + row_h - 2.0 * s), w: (full * u / 100.0).clamp(0.0, full).round() });
        }
        y += row_h + if has_bars { snap(2.0 * s) } else { 0.0 };
    }
    Some(Scene { w: width, h: y + pad_y - snap(m::ROW_GAP * s), items, bars, dividers: Vec::new() })
}

fn horizontal(gfx: &Gfx, f: &Formats, rows: &[Row], s: f32) -> Option<Scene> {
    let pad_x = snap(m::PAD_X * s);
    let pad_y = snap(m::PAD_Y * s);
    let gap = snap(8.0 * s);
    let group = snap(m::GROUP_GAP * s);
    let value_h = Text::new(gfx, "0", &f.value)?;
    let base = snap(pad_y + value_h.baseline);
    let height = snap(pad_y * 2.0 + value_h.height + 3.0 * s);
    let mut items = Vec::new();
    let mut bars = Vec::new();
    let mut dividers = Vec::new();
    let mut x = pad_x;
    for (ri, r) in rows.iter().enumerate() {
        if ri > 0 {
            dividers.push((snap(x + group / 2.0 - group) + 0.5, snap(pad_y + 2.0 * s), snap(height - pad_y - 2.0 * s)));
        }
        let start = x;
        let label = Text::new(gfx, &r.label, &f.label)?;
        let lw = label.width;
        items.push(Item { x, base, tone: Tone::Label, text: label });
        x += lw;
        for (i, c) in r.cells.iter().enumerate() {
            let Some(c) = c else { continue };
            let (tv, tu) = model::column_template(i);
            let w = cell_width(&measure_cell(gfx, f, tv, tu, CellState::Normal)?, s);
            x += gap + w;
            push_cell(&mut items, measure_cell(gfx, f, &c.value, &c.unit, c.state)?, snap(x), base, s);
        }
        if let Some(u) = r.usage {
            bars.push(Bar { x: start, y: snap(height - pad_y + 1.0 * s), w: ((x - start) * u / 100.0).round() });
        }
        x += group;
    }
    Some(Scene { w: x - group + pad_x, h: height, items, bars, dividers })
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_scene(
    rt: &ID2D1RenderTarget,
    d2d: &ID2D1Factory,
    sc: &Scene,
    pal: &Palette,
    off: f32,
    s: f32,
    opacity: f32,
    moving: bool,
) {
    unsafe {
        let brush = |c: Rgba| rt.CreateSolidColorBrush(&color(c), None).ok();
        let rect = D2D_RECT_F { left: off, top: off, right: off + sc.w, bottom: off + sc.h };
        let radius = m::RADIUS * s;
        if let Some(b) = brush(pal.ground) {
            rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect, radiusX: radius, radiusY: radius }, &b);
        }
        if moving && let Some(b) = brush(pal.accent) {
            let o = 2.5 * s;
            let r2 = D2D_RECT_F { left: rect.left - o + 0.75, top: rect.top - o + 0.75, right: rect.right + o - 0.75, bottom: rect.bottom + o - 0.75 };
            let props = D2D1_STROKE_STYLE_PROPERTIES { dashStyle: D2D1_DASH_STYLE_DASH, ..Default::default() };
            let stroke = d2d.CreateStrokeStyle(&props, None).ok();
            rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r2, radiusX: radius + o, radiusY: radius + o }, &b, 1.5 * s, stroke.as_ref());
        }
        // Senza sfondo il testo deve reggersi da solo su qualsiasi scena: ombra morbida sotto.
        let shadow = if opacity < 0.35 { brush(Rgba(0.0, 0.0, 0.0, 0.55 * (1.0 - opacity / 0.35))) } else { None };
        if let Some(b) = brush(pal.divider) {
            for (x, y0, y1) in &sc.dividers {
                rt.FillRectangle(&D2D_RECT_F { left: off + x - 0.5, top: off + y0, right: off + x + 0.5, bottom: off + y1 }, &b);
            }
        }
        if let Some(b) = brush(pal.bar) {
            for bar in &sc.bars {
                if bar.w >= 0.5 {
                    rt.FillRectangle(
                        &D2D_RECT_F { left: off + bar.x, top: off + bar.y, right: off + bar.x + bar.w, bottom: off + bar.y + (m::BAR * s).max(1.0) },
                        &b,
                    );
                }
            }
        }
        for it in &sc.items {
            let c = match it.tone {
                Tone::Label => pal.label,
                Tone::Value(CellState::Warn) | Tone::Unit(CellState::Warn) => pal.warn,
                Tone::Value(CellState::Crit) | Tone::Unit(CellState::Crit) => pal.crit,
                Tone::Value(CellState::Absent) | Tone::Unit(CellState::Absent) => pal.absent,
                Tone::Value(CellState::Normal) => pal.text,
                Tone::Unit(CellState::Normal) => pal.unit,
            };
            let pos = pt(off + it.x, off + it.base - it.text.baseline);
            if let Some(sb) = &shadow {
                rt.DrawTextLayout(pt(pos.x, pos.y + 1.0 * s.max(1.0)), &it.text.layout, sb, D2D1_DRAW_TEXT_OPTIONS_NONE);
            }
            if let Some(b) = brush(c) {
                rt.DrawTextLayout(pos, &it.text.layout, &b, D2D1_DRAW_TEXT_OPTIONS_NONE);
            }
        }
    }
}
