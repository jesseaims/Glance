//! Strumento di sviluppo: converte un font WOFF2 in TTF con il decompressore di DirectWrite.
//! Uso: cargo run --example unpack_font -- <input.woff2> <output.ttf>
use windows::Win32::Graphics::DirectWrite::*;

fn main() -> windows::core::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&args[1]).expect("input");
    unsafe {
        let f: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let stream = f.UnpackFontFile(DWRITE_CONTAINER_TYPE_WOFF2, data.as_ptr() as _, data.len() as u32)?;
        let size = stream.GetFileSize()?;
        let mut ptr = std::ptr::null_mut();
        let mut ctx = std::ptr::null_mut();
        stream.ReadFileFragment(&mut ptr, 0, size, &mut ctx)?;
        let bytes = std::slice::from_raw_parts(ptr as *const u8, size as usize).to_vec();
        stream.ReleaseFileFragment(ctx);
        std::fs::write(&args[2], &bytes).expect("output");
        println!("{} -> {} ({} byte)", args[1], args[2], bytes.len());
    }
    Ok(())
}
