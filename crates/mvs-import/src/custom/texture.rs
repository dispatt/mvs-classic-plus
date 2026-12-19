//! A PNG as the texture kind's MVTX entry: decoded to RGBA8 and cooked the way the kind cooks its own RGBA8 textures
//! (`kinds::texture::cook`): the top mip at most `COOK_SIDE` a side, a mip chain, every mip DXT5.

use std::path::Path;

use crate::kinds::texture::cook::cook_dxt5;
use crate::kinds::texture::{TextureHeader, TextureMip, format_code, texture_header_size, write_header};

/// A PNG's texels as RGBA8, with its size.
pub fn read_png(path: &Path) -> Result<(Vec<u8>, u32, u32), String> {
    let what = path.display().to_string();
    let file = std::fs::File::open(path).map_err(|e| format!("{what}: {e}"))?;
    let mut dec = png::Decoder::new(std::io::BufReader::new(file));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = dec.read_info().map_err(|e| format!("{what}: {e}"))?;
    let mut buf = vec![0u8; r.output_buffer_size().ok_or_else(|| format!("{what}: too large"))?];
    let info = r.next_frame(&mut buf).map_err(|e| format!("{what}: {e}"))?;
    let (w, h) = (info.width, info.height);
    let px = &buf[..info.buffer_size()];
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => px.to_vec(),
        png::ColorType::Rgb => px.as_chunks::<3>().0.iter().flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => px.as_chunks::<2>().0.iter().flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        png::ColorType::Grayscale => px.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return Err(format!("{what}: an indexed PNG after expansion")),
    };
    Ok((rgba, w, h))
}

/// The MVTX entry of the PNG at `png` (colour when `srgb`; a normal map's blue rebuilt from red and green, as the
/// build's two-channel normal maps leave it to the shader).
pub fn png_texture_entry(path: &str, png: &Path, srgb: bool, normal: bool) -> Result<Vec<u8>, String> {
    let (mut rgba, w, h) = read_png(png)?;
    if normal {
        for p in rgba.as_chunks_mut::<4>().0 {
            let (x, y) = (f32::from(p[0]) / 127.5 - 1.0, f32::from(p[1]) / 127.5 - 1.0);
            let z = (1.0 - x * x - y * y).max(0.0).sqrt();
            p[2] = ((z * 0.5 + 0.5) * 255.0).round() as u8;
            p[3] = 255;
        }
    }
    let mips = cook_dxt5(&rgba, w, h, srgb);
    let mut at = texture_header_size(mips.len());
    let mut list = Vec::with_capacity(mips.len());
    for c in &mips {
        let (Ok(width), Ok(height), Ok(length)) =
            (u16::try_from(c.width), u16::try_from(c.height), u32::try_from(c.bytes.len()))
        else {
            return Err(format!("{path}: a mip of {} x {}", c.width, c.height));
        };
        list.push(TextureMip { width, height, offset: at as u32, length });
        at = (at + c.bytes.len() + 15) & !15;
    }
    let last = list[list.len() - 1];
    let mut entry = vec![0u8; (last.offset + last.length) as usize];
    let header = TextureHeader {
        format: format_code("DXT5").ok_or_else(|| format!("{path}: no DXT5 format"))?,
        srgb,
        cube: false,
        width: list[0].width,
        height: list[0].height,
        depth: 1,
        streamed: 0,
        mips: list,
    };
    write_header(&header, &mut entry);
    for (c, m) in mips.iter().zip(&header.mips) {
        entry[m.offset as usize..(m.offset + m.length) as usize].copy_from_slice(&c.bytes);
    }
    Ok(entry)
}
