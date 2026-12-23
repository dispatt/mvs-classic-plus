//! (the fork's own) Makes the Modded Perks package (`modded-perks.mvs`), which the launcher's Mods page installs, from
//! `packages/modded-perks.json` and a store, which names the build and kind versions a package must match. It holds
//! the port's own words and numbers, nothing of the game's.
//!
//!   modded-package <modded-perks.json> --store <dir> [--version 0.1] [--name "Modded Perks"] [--art <dir>]
//!     [--out modded-perks.mvs]
//!
//! `--art`: a folder of perk icons, `<PerkId>.png`, packed for the perks that have one.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use mvs_data::modded::ModdedPerks;
use mvs_release::zip;
use mvs_store::bundle::{BUNDLE_FORMAT, BUNDLE_MANIFEST, BUNDLE_MERGE, Bundle};

fn main() -> ExitCode {
    let mut src = None;
    let mut store = None;
    let mut version = "0.1".to_owned();
    let mut out = PathBuf::from("modded-perks.mvs");
    let mut name = "Modded Perks".to_owned();
    let mut art = None;
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--store" => store = it.next().map(PathBuf::from),
            "--version" => version = it.next().unwrap_or_default(),
            "--name" => name = it.next().unwrap_or_default(),
            "--art" => art = it.next().map(PathBuf::from),
            "--out" => out = it.next().map(PathBuf::from).unwrap_or_default(),
            _ if src.is_none() && !a.starts_with("--") => src = Some(PathBuf::from(a)),
            _ => {
                eprintln!("modded-package: {a}?");
                return ExitCode::from(2);
            }
        }
    }
    let (Some(src), Some(store)) = (src, store) else {
        eprintln!(
            "modded-package <modded-perks.json> --store <dir> [--version 0.1] [--name <name>] [--art <dir>] [--out <file>]"
        );
        return ExitCode::from(2);
    };
    match make(&src, &store, name, version, art.as_deref(), &out) {
        Ok(()) => {
            println!("{}", out.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("modded-package: {e}");
            ExitCode::FAILURE
        }
    }
}

fn make(src: &Path, store: &Path, name: String, version: String, art: Option<&Path>, out: &Path) -> Result<(), String> {
    let at = |p: &Path, e: &dyn std::fmt::Display| format!("{}: {e}", p.display());
    let text = std::fs::read(src).map_err(|e| at(src, &e))?;
    let perks: ModdedPerks = serde_json::from_slice(&text).map_err(|e| at(src, &e))?;
    let base = mvs_store::manage::read_manifest(store).map_err(|e| at(store, &e))?;
    let base = base.ok_or_else(|| at(store, &"no store here"))?;
    let part = out.with_extension("pack.tmp");
    let mut w = mvs_store::writer::PackWriter::create(&part).map_err(|e| at(&part, &e))?;
    let entry = mvs_data::value::encode(&perks).map_err(|e| e.to_string())?;
    w.add(mvs_data::path::MODDED_PERKS, "application/json", &entry).map_err(|e| at(&part, &e))?;
    w.finish().map_err(|e| at(&part, &e))?;
    let pack = std::fs::read(&part).map_err(|e| at(&part, &e))?;
    std::fs::remove_file(&part).map_err(|e| at(&part, &e))?;
    let file = format!("{}.pack", mvs_data::KIND);
    let mut icons = Vec::new();
    if let Some(art) = art {
        for p in &perks.perks {
            let png = art.join(format!("{}.png", p.id));
            if png.is_file() {
                icons.push((mvs_data::path::modded_icon(&p.id), std::fs::read(&png).map_err(|e| at(&png, &e))?));
            }
        }
    }
    // status icons: masks in the layout of the game's own, so they are coloured like them
    let revenge = art.map(|a| a.join(format!("{}.png", mvs_data::modded::REVENGE_ID))).filter(|p| p.is_file());
    let revenge = match revenge {
        Some(p) => mvs_import::custom::texture::read_png(&p)?,
        None => plus(),
    };
    let masks = [(mvs_data::modded::PLUS_ID, plus()), (mvs_data::modded::REVENGE_ID, revenge)];
    let art_pack = {
        let mut w = mvs_store::writer::PackWriter::create(&part).map_err(|e| at(&part, &e))?;
        for (path, png) in &icons {
            w.add(path, "image/png", png).map_err(|e| at(&part, &e))?;
        }
        w.finish().map_err(|e| at(&part, &e))?;
        let data = std::fs::read(&part).map_err(|e| at(&part, &e))?;
        std::fs::remove_file(&part).map_err(|e| at(&part, &e))?;
        data
    };
    let mask_pack = {
        let mut w = mvs_store::writer::PackWriter::create(&part).map_err(|e| at(&part, &e))?;
        for (id, (rgba, width, height)) in &masks {
            let entry = mask(rgba, *width, *height);
            w.add(&mvs_data::modded::mask_path(id), "application/octet-stream", &entry).map_err(|e| at(&part, &e))?;
        }
        w.finish().map_err(|e| at(&part, &e))?;
        let data = std::fs::read(&part).map_err(|e| at(&part, &e))?;
        std::fs::remove_file(&part).map_err(|e| at(&part, &e))?;
        data
    };
    let art_file = "image.pack";
    let mut packs = vec![(mvs_data::KIND.to_owned(), file.clone())];
    packs.push(("image".to_owned(), art_file.to_owned()));
    packs.push(("texture".to_owned(), "texture.pack".to_owned()));
    let bundle = Bundle {
        format: BUNDLE_FORMAT,
        key: mvs_data::modded::PACKAGE_KEY.to_owned(),
        name,
        version,
        build_id: base.build_id.clone(),
        kinds: base.kinds.iter().map(|(k, r)| (k.clone(), r.version)).collect(),
        packs: packs.into_iter().collect(),
        runtime: None,
    };
    let manifest = serde_json::to_vec_pretty(&bundle).map_err(|e| e.to_string())?;
    let mut entries = vec![
        zip::Entry { name: BUNDLE_MANIFEST.into(), data: manifest, executable: false },
        zip::Entry { name: BUNDLE_MERGE.into(), data: b"{}".to_vec(), executable: false },
        zip::Entry { name: file, data: pack, executable: false },
    ];
    entries.push(zip::Entry { name: art_file.into(), data: art_pack, executable: false });
    entries.push(zip::Entry { name: "texture.pack".into(), data: mask_pack, executable: false });
    std::fs::write(out, zip::write(&entries)?).map_err(|e| at(out, &e))
}

/// The outline colour of an icon picture; its fill is the red of the game's own art.
const INK: f32 = 16.0;

/// The "+" status icon as a picture: a red cross outlined in navy, 128 pixels square.
fn plus() -> (Vec<u8>, u32, u32) {
    const SIDE: i32 = 128;
    // inside a cross of two bars `half` wide and `long` from the middle
    let cross = |x: i32, y: i32, half: i32, long: i32| {
        let (x, y) = ((2 * x + 1 - SIDE).abs() / 2, (2 * y + 1 - SIDE).abs() / 2);
        x.min(y) < half && x.max(y) < long
    };
    let mut rgba = Vec::new();
    for y in 0..SIDE {
        for x in 0..SIDE {
            rgba.extend(match (cross(x, y, 18, 52), cross(x, y, 28, 62)) {
                (true, _) => [255, 41, 75, 255],
                (false, true) => [16, 18, 36, 255],
                _ => [16, 18, 36, 0],
            });
        }
    }
    (rgba, SIDE as u32, SIDE as u32)
}

/// A picture (red fill, navy outline, clear around) as a status icon mask, an MVTX entry of RGBA8 mips laid out as
/// the game's own `UI_Debuff_*` textures: red the fill, green the outline, blue the outline's drop shadow, alpha
/// outline and shadow together.
fn mask(rgba: &[u8], width: u32, height: u32) -> Vec<u8> {
    use mvs_import::kinds::texture::{TextureHeader, TextureMip, format_code, texture_header_size, write_header};
    const SIDE: usize = 128;
    const FIT: f32 = 118.0;
    const SHADOW: (usize, usize) = (3, 2);
    let scale = FIT / width.max(height) as f32;
    let (left, top) = ((SIDE as f32 - width as f32 * scale) / 2.0, (SIDE as f32 - height as f32 * scale) / 2.0);
    let mut top_mip = vec![[0u8; 4]; SIDE * SIDE];
    for y in 0..SIDE {
        for x in 0..SIDE {
            let (mut fill, mut ink) = (0.0, 0.0);
            for k in 0..16 {
                let sx = (x as f32 + ((k % 4) as f32 + 0.5) / 4.0 - left) / scale;
                let sy = (y as f32 + ((k / 4) as f32 + 0.5) / 4.0 - top) / scale;
                if sx < 0.0 || sy < 0.0 || sx >= width as f32 || sy >= height as f32 {
                    continue;
                }
                let p = &rgba[(sy as usize * width as usize + sx as usize) * 4..][..4];
                let red = ((f32::from(p[0]) - INK) / (255.0 - INK)).clamp(0.0, 1.0);
                let a = f32::from(p[3]) / 255.0;
                fill += red * a;
                // (a half clear navy is the picture's own shadow, which the mask makes itself)
                ink += (1.0 - red) * ((a - 0.6) / 0.35).clamp(0.0, 1.0);
            }
            top_mip[y * SIDE + x] = [(fill / 16.0 * 237.0) as u8, (ink / 16.0 * 255.0) as u8, 0, 0];
        }
    }
    for y in 0..SIDE {
        for x in 0..SIDE {
            let shadow =
                if x >= SHADOW.0 && y >= SHADOW.1 { top_mip[(y - SHADOW.1) * SIDE + x - SHADOW.0][1] } else { 0 };
            let p = &mut top_mip[y * SIDE + x];
            p[2] = shadow;
            p[3] = p[1].max(shadow);
        }
    }
    let mut mips = vec![top_mip];
    let mut side = SIDE;
    while side > 1 {
        let from = &mips[mips.len() - 1];
        let half = side / 2;
        let next = (0..half * half)
            .map(|i| {
                let at = (i / half) * 2 * side + (i % half) * 2;
                let four = [from[at], from[at + 1], from[at + side], from[at + side + 1]];
                std::array::from_fn(|c| (four.iter().map(|p| u32::from(p[c])).sum::<u32>() / 4) as u8)
            })
            .collect();
        mips.push(next);
        side = half;
    }
    let mut offset = texture_header_size(mips.len());
    let list: Vec<TextureMip> = mips
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let side = (SIDE >> i) as u16;
            let at = TextureMip { width: side, height: side, offset: offset as u32, length: (m.len() * 4) as u32 };
            offset = (offset + m.len() * 4 + 15) & !15;
            at
        })
        .collect();
    let mut entry = vec![0u8; offset];
    let header = TextureHeader {
        format: format_code("RGBA8").expect("the texture kind's RGBA8"),
        srgb: true,
        cube: false,
        width: SIDE as u16,
        height: SIDE as u16,
        depth: 1,
        streamed: 0,
        mips: list,
    };
    write_header(&header, &mut entry);
    for (m, at) in mips.iter().zip(&header.mips) {
        entry[at.offset as usize..][..at.length as usize].copy_from_slice(m.as_flattened());
    }
    entry
}
