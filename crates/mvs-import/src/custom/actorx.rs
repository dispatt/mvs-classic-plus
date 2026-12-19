//! ActorX files (`.psk` meshes, `.psa` animations) as FModel / CUE4Parse writes them: a run of chunks, each a 32-byte
//! header (a 20-byte id, flags, the element size, the element count) and its elements.
//!
//! The exporter mirrors UE space on Y: a point or translation is written (x, -y, z), a rotation (x, -y, z, w). The
//! readers undo it, so everything they give is UE space (cm, X forward, Y depth, Z up), as the build's own assets are.
//! Checked on a custom fighter's exports against the UE Skeleton's reference pose (every bone of the mesh and of a sequence's
//! first frame).

use std::path::Path;

/// One chunk: its id and its elements' bytes.
struct Chunk<'a> {
    id: String,
    size: usize,
    count: usize,
    data: &'a [u8],
}

fn chunks<'a>(bytes: &'a [u8], what: &str) -> Result<Vec<Chunk<'a>>, String> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while at + 32 <= bytes.len() {
        let id = String::from_utf8_lossy(bytes[at..at + 20].split(|b| *b == 0).next().unwrap_or(&[])).into_owned();
        let size = u32::from_le_bytes(bytes[at + 24..at + 28].try_into().unwrap()) as usize;
        let count = u32::from_le_bytes(bytes[at + 28..at + 32].try_into().unwrap()) as usize;
        at += 32;
        let len = size.checked_mul(count).ok_or_else(|| format!("{what}: chunk {id} too large"))?;
        let Some(data) = bytes.get(at..at + len) else {
            return Err(format!("{what}: chunk {id} runs past the file ({len} bytes at {at})"));
        };
        out.push(Chunk { id, size, count, data });
        at += len;
    }
    Ok(out)
}

fn f32_at(b: &[u8], at: usize) -> f32 {
    f32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

fn i32_at(b: &[u8], at: usize) -> i32 {
    i32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(b[at..at + 2].try_into().unwrap())
}

fn name_at(b: &[u8], at: usize, len: usize) -> String {
    String::from_utf8_lossy(b[at..at + len].split(|c| *c == 0).next().unwrap_or(&[])).trim().to_owned()
}

/// A point or translation as written, back in UE space.
fn unmirror_v(x: f32, y: f32, z: f32) -> [f32; 3] {
    [x, -y, z]
}

/// A rotation as written, back in UE space.
fn unmirror_q(x: f32, y: f32, z: f32, w: f32) -> [f32; 4] {
    [x, -y, z, w]
}

/// A bone of a mesh's reference skeleton (PSK REFSKELT): its name, parent and bind pose, UE space.
#[derive(Clone, Debug)]
pub struct PskBone {
    pub name: String,
    pub parent: i32,
    pub rot: [f32; 4],
    pub pos: [f32; 3],
}

/// A render vertex (a PSK wedge): its point, UVs and material.
#[derive(Clone, Copy, Debug)]
pub struct Wedge {
    pub point: u32,
    pub uv: [f32; 2],
}

/// A triangle: three wedges and its material.
#[derive(Clone, Copy, Debug)]
pub struct Face {
    pub wedges: [u32; 3],
    pub material: u8,
}

/// A skin weight: weight, point, bone (an index of `bones`).
#[derive(Clone, Copy, Debug)]
pub struct Weight {
    pub weight: f32,
    pub point: u32,
    pub bone: u32,
}

/// A `.psk`: the skinned mesh as written (LOD0); a `.pskx`, a static mesh, has no bones or weights.
#[derive(Clone, Debug, Default)]
pub struct Psk {
    pub points: Vec<[f32; 3]>,
    pub wedges: Vec<Wedge>,
    pub faces: Vec<Face>,
    pub materials: Vec<String>,
    /// Per wedge (VTXNORMS), UE space; empty when the file has none.
    pub normals: Vec<[f32; 3]>,
    pub bones: Vec<PskBone>,
    pub weights: Vec<Weight>,
    /// Per wedge R, G, B, A; empty when the file has none.
    pub colors: Vec<[u8; 4]>,
    /// Further UV channels (EXTRAUVS0..), per wedge.
    pub extra_uvs: Vec<Vec<[f32; 2]>>,
}

/// Reads a `.psk` or a `.pskx`.
pub fn read_psk(path: &Path) -> Result<Psk, String> {
    let what = path.display().to_string();
    let bytes = std::fs::read(path).map_err(|e| format!("{what}: {e}"))?;
    let mut m = Psk::default();
    for c in chunks(&bytes, &what)? {
        let d = c.data;
        match c.id.as_str() {
            "PNTS0000" => {
                m.points = (0..c.count)
                    .map(|i| unmirror_v(f32_at(d, i * 12), f32_at(d, i * 12 + 4), f32_at(d, i * 12 + 8)))
                    .collect();
            }
            "VTXW0000" | "VTXW3200" => {
                let wide = c.id == "VTXW3200" || c.count > 65536;
                m.wedges = (0..c.count)
                    .map(|i| {
                        let o = i * c.size;
                        let point = if wide { i32_at(d, o) as u32 } else { u32::from(u16_at(d, o)) };
                        Wedge { point, uv: [f32_at(d, o + 4), f32_at(d, o + 8)] }
                    })
                    .collect();
            }
            "FACE0000" => {
                m.faces = (0..c.count)
                    .map(|i| {
                        let o = i * c.size;
                        Face {
                            wedges: [u32::from(u16_at(d, o)), u32::from(u16_at(d, o + 2)), u32::from(u16_at(d, o + 4))],
                            material: d[o + 6],
                        }
                    })
                    .collect();
            }
            "FACE3200" => {
                m.faces = (0..c.count)
                    .map(|i| {
                        let o = i * c.size;
                        Face {
                            wedges: [i32_at(d, o) as u32, i32_at(d, o + 4) as u32, i32_at(d, o + 8) as u32],
                            material: d[o + 12],
                        }
                    })
                    .collect();
            }
            "MATT0000" => {
                m.materials = (0..c.count).map(|i| name_at(d, i * c.size, 64)).collect();
            }
            "VTXNORMS" => {
                m.normals = (0..c.count)
                    .map(|i| unmirror_v(f32_at(d, i * 12), f32_at(d, i * 12 + 4), f32_at(d, i * 12 + 8)))
                    .collect();
            }
            "REFSKELT" | "REFSKEL0" => {
                m.bones = (0..c.count)
                    .map(|i| {
                        let o = i * c.size;
                        let q = |k: usize| f32_at(d, o + 76 + k * 4);
                        PskBone {
                            name: name_at(d, o, 64),
                            parent: i32_at(d, o + 72),
                            rot: unmirror_q(q(0), q(1), q(2), q(3)),
                            pos: unmirror_v(q(4), q(5), q(6)),
                        }
                    })
                    .collect();
            }
            "RAWWEIGHTS" | "RAWW0000" => {
                m.weights = (0..c.count)
                    .map(|i| {
                        let o = i * c.size;
                        Weight { weight: f32_at(d, o), point: i32_at(d, o + 4) as u32, bone: i32_at(d, o + 8) as u32 }
                    })
                    .collect();
            }
            "VERTEXCOLOR" => {
                // (FColor as written: R, G, B, A)
                m.colors = (0..c.count).map(|i| [d[i * 4], d[i * 4 + 1], d[i * 4 + 2], d[i * 4 + 3]]).collect();
            }
            id if id.starts_with("EXTRAUVS") => {
                m.extra_uvs.push((0..c.count).map(|i| [f32_at(d, i * 8), f32_at(d, i * 8 + 4)]).collect());
            }
            _ => {}
        }
    }
    if m.points.is_empty() || m.wedges.is_empty() || m.faces.is_empty() {
        return Err(format!("{what}: not a .psk (points, wedges or faces missing)"));
    }
    for w in &m.wedges {
        if w.point as usize >= m.points.len() {
            return Err(format!("{what}: a wedge names point {} of {}", w.point, m.points.len()));
        }
    }
    for f in &m.faces {
        if f.wedges.iter().any(|w| *w as usize >= m.wedges.len()) {
            return Err(format!("{what}: a face names a wedge past {}", m.wedges.len()));
        }
    }
    Ok(m)
}

/// One sequence of a `.psa`: its keys per frame and bone, UE space.
#[derive(Clone, Debug)]
pub struct PsaSequence {
    pub name: String,
    pub frames: usize,
    pub rate: f32,
    /// `frames * bones` keys, frame-major: translation and rotation.
    pub pos: Vec<[f32; 3]>,
    pub rot: Vec<[f32; 4]>,
    /// Same layout; empty when the file has no scale keys.
    pub scale: Vec<[f32; 3]>,
}

/// A `.psa`: its bones' names and its sequences.
#[derive(Clone, Debug)]
pub struct Psa {
    pub bones: Vec<String>,
    pub sequences: Vec<PsaSequence>,
}

/// Reads a `.psa`.
pub fn read_psa(path: &Path) -> Result<Psa, String> {
    let what = path.display().to_string();
    let bytes = std::fs::read(path).map_err(|e| format!("{what}: {e}"))?;
    let cs = chunks(&bytes, &what)?;
    let find = |id: &str| cs.iter().find(|c| c.id == id);
    let Some(names) = find("BONENAMES") else { return Err(format!("{what}: no BONENAMES")) };
    let bones: Vec<String> = (0..names.count).map(|i| name_at(names.data, i * names.size, 64)).collect();
    let Some(info) = find("ANIMINFO") else { return Err(format!("{what}: no ANIMINFO")) };
    let Some(keys) = find("ANIMKEYS") else { return Err(format!("{what}: no ANIMKEYS")) };
    if keys.size != 32 {
        return Err(format!("{what}: ANIMKEYS of {} bytes a key", keys.size));
    }
    let scale = find("SCALEKEYS");
    let nb = bones.len();
    let mut sequences = Vec::new();
    for i in 0..info.count {
        let o = i * info.size;
        let d = info.data;
        let name = name_at(d, o, 64);
        let total_bones = i32_at(d, o + 128) as usize;
        let rate = f32_at(d, o + 152);
        let first = i32_at(d, o + 160) as usize;
        let frames = i32_at(d, o + 164) as usize;
        if total_bones != nb {
            return Err(format!("{what}: {name}: {total_bones} bones, BONENAMES {nb}"));
        }
        let (k0, k1) = (first * nb, (first + frames) * nb);
        if k1 > keys.count {
            return Err(format!("{what}: {name}: keys {k0}..{k1} of {}", keys.count));
        }
        let mut pos = Vec::with_capacity(k1 - k0);
        let mut rot = Vec::with_capacity(k1 - k0);
        for k in k0..k1 {
            let a = k * 32;
            let f = |j: usize| f32_at(keys.data, a + j * 4);
            pos.push(unmirror_v(f(0), f(1), f(2)));
            rot.push(unmirror_q(f(3), f(4), f(5), f(6)));
        }
        let scale = match scale {
            Some(s) if s.count >= k1 && s.size >= 12 => (k0..k1)
                .map(|k| {
                    let a = k * s.size;
                    [f32_at(s.data, a), f32_at(s.data, a + 4), f32_at(s.data, a + 8)]
                })
                .collect(),
            _ => Vec::new(),
        };
        sequences.push(PsaSequence { name, frames, rate, pos, rot, scale });
    }
    Ok(Psa { bones, sequences })
}
