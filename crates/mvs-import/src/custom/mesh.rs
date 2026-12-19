//! A `.psk` as the mesh kind's MVM1 entry: one LOD of the streams the build's skeletal meshes have (position,
//! tangents, UVs, colour, joints and weights, u32 indices), the sections by material, the mesh's own reference
//! skeleton. What the build cooks and a `.psk` does not hold is made here: the tangent basis from the normals and the
//! UVs, the 8-bit weights (the four heaviest a vertex, summing to 255).

use crate::custom::actorx::Psk;
use crate::jsonbin::{json_bin, lay_out_body};
use crate::kinds::mesh::{Bounds, Header, IndexRef, Lod, MESH_MAGIC, Section, Slot, Stream, Streams};
use crate::kinds::skeleton::SkeletonEntry;

/// The triangles' order as the exporter writes them, against the build's: a written face (a, b, c) is the cooked
/// (a, c, b). The Y mirror turns the handedness, and the exporter does not turn the faces back.
// Checked against the build: a cooked fighter mesh's (b - a) x (c - a) points against its vertex normals on all but a
// few faces (Shaggy's S02 body), and so can a custom fighter's body once its faces are swapped.
const SWAP_WINDING: bool = true;

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn normalize(a: [f32; 3]) -> [f32; 3] {
    let l = dot(a, a).sqrt();
    if l > 1e-12 { [a[0] / l, a[1] / l, a[2] / l] } else { [0.0, 0.0, 1.0] }
}

fn snorm8(v: f32) -> u8 {
    ((v.clamp(-1.0, 1.0) * 127.0).round() as i8).cast_unsigned()
}

/// The mesh's bones: the `.psk`'s, less those `keep` refuses that no vertex weighs (the sockets the exporter writes as
/// bones), parents remapped. Returns the kept bones' old indices and the old index -> new map.
fn kept_bones(psk: &Psk, keep: &dyn Fn(&str) -> bool) -> (Vec<usize>, Vec<i32>) {
    let mut weighed = vec![false; psk.bones.len()];
    for w in &psk.weights {
        if let Some(x) = weighed.get_mut(w.bone as usize) {
            *x |= w.weight > 0.0;
        }
    }
    let mut kept = Vec::new();
    let mut map = vec![-1i32; psk.bones.len()];
    for (i, b) in psk.bones.iter().enumerate() {
        if i == 0 || keep(&b.name) || weighed[i] {
            map[i] = kept.len() as i32;
            kept.push(i);
        }
    }
    (kept, map)
}

/// The skeleton a `.psk` gives its mesh entry, named `path` (the mesh's object path, as the build names a mesh's own
/// reference skeleton): bone names, parents, the bind pose (translation, rotation, scale a bone).
pub fn psk_skeleton(path: &str, psk: &Psk, keep: &dyn Fn(&str) -> bool) -> SkeletonEntry {
    let (kept, map) = kept_bones(psk, keep);
    let mut bones = Vec::new();
    let mut parents = Vec::new();
    let mut pose = Vec::new();
    for (n, &i) in kept.iter().enumerate() {
        let b = &psk.bones[i];
        bones.push(b.name.clone());
        let p = if n == 0 || b.parent < 0 { -1 } else { map.get(b.parent as usize).copied().unwrap_or(-1) };
        parents.push(p);
        pose.extend(b.pos.iter().map(|v| f64::from(*v)));
        pose.extend(b.rot.iter().map(|v| f64::from(*v)));
        pose.extend([1.0, 1.0, 1.0]);
    }
    SkeletonEntry { path: path.to_owned(), bones, parents, pose, modes: Vec::new() }
}

/// The MVM1 entry of `psk` as the skeletal mesh at `path`: `slots` each material's slot name and material object
/// path, by the `.psk`'s material order (a material past them keeps its `.psk` name and no material), `keep` the bones to keep that no vertex weighs.
pub fn psk_mesh_entry(
    path: &str,
    psk: &Psk,
    slots: &[(String, Option<String>)],
    keep: &dyn Fn(&str) -> bool,
) -> Result<Vec<u8>, String> {
    entry(path, psk, slots, Some(keep))
}

/// The MVM1 entry of a `.pskx` (a mesh without bones) as the static mesh at `path`: [`psk_mesh_entry`] without the
/// skeleton, the joints and the weights.
pub fn static_mesh_entry(path: &str, psk: &Psk, slots: &[(String, Option<String>)]) -> Result<Vec<u8>, String> {
    entry(path, psk, slots, None)
}

/// [`psk_mesh_entry`] with the bones to keep, or [`static_mesh_entry`] with none.
fn entry(
    path: &str,
    psk: &Psk,
    slots: &[(String, Option<String>)],
    keep: Option<&dyn Fn(&str) -> bool>,
) -> Result<Vec<u8>, String> {
    let map = keep.map_or_else(Vec::new, |k| kept_bones(psk, k).1);
    let skeleton = keep.map(|k| psk_skeleton(path, psk, k));
    let nb = skeleton.as_ref().map_or(0, |s| s.bones.len());
    let n = psk.wedges.len();

    // positions, normals
    let pos: Vec<[f32; 3]> = psk.wedges.iter().map(|w| psk.points[w.point as usize]).collect();
    let mut faces: Vec<([u32; 3], u8)> = psk
        .faces
        .iter()
        .map(|f| {
            let [a, b, c] = f.wedges;
            (if SWAP_WINDING { [a, c, b] } else { [a, b, c] }, f.material)
        })
        .collect();
    let normals: Vec<[f32; 3]> = if psk.normals.len() == n {
        psk.normals.iter().map(|v| normalize(*v)).collect()
    } else if psk.normals.len() == psk.points.len() {
        psk.wedges.iter().map(|w| normalize(psk.normals[w.point as usize])).collect()
    } else {
        // face normals summed (the cooked order's cross product points against the normal)
        let mut acc = vec![[0.0f32; 3]; n];
        for (f, _) in &faces {
            let [a, b, c] = f.map(|i| i as usize);
            let fnm = cross(sub(pos[b], pos[a]), sub(pos[c], pos[a]));
            for v in [a, b, c] {
                for k in 0..3 {
                    acc[v][k] -= fnm[k];
                }
            }
        }
        acc.into_iter().map(normalize).collect()
    };

    // tangents: per triangle from the UV gradient, summed a vertex, then Gram-Schmidt against the normal
    let mut tan = vec![[0.0f32; 3]; n];
    let mut bit = vec![[0.0f32; 3]; n];
    for (f, _) in &faces {
        let [a, b, c] = f.map(|i| i as usize);
        let (e1, e2) = (sub(pos[b], pos[a]), sub(pos[c], pos[a]));
        let (ua, ub, uc) = (psk.wedges[a].uv, psk.wedges[b].uv, psk.wedges[c].uv);
        let (du1, dv1, du2, dv2) = (ub[0] - ua[0], ub[1] - ua[1], uc[0] - ua[0], uc[1] - ua[1]);
        let det = du1 * dv2 - du2 * dv1;
        if det.abs() < 1e-12 {
            continue;
        }
        let r = 1.0 / det;
        let t = [(e1[0] * dv2 - e2[0] * dv1) * r, (e1[1] * dv2 - e2[1] * dv1) * r, (e1[2] * dv2 - e2[2] * dv1) * r];
        let s = [(e2[0] * du1 - e1[0] * du2) * r, (e2[1] * du1 - e1[1] * du2) * r, (e2[2] * du1 - e1[2] * du2) * r];
        for v in [a, b, c] {
            for k in 0..3 {
                tan[v][k] += t[k];
                bit[v][k] += s[k];
            }
        }
    }
    let mut tangent_x = Vec::with_capacity(n * 4);
    let mut tangent_z = Vec::with_capacity(n * 4);
    for v in 0..n {
        let nm = normals[v];
        let t = tan[v];
        let mut t = sub(t, [nm[0] * dot(nm, t), nm[1] * dot(nm, t), nm[2] * dot(nm, t)]);
        if dot(t, t) < 1e-12 {
            // any direction across the normal
            let up = if nm[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
            t = cross(up, nm);
        }
        let t = normalize(t);
        // UE's binormal is TangentZ x TangentX scaled by the sign
        let sign = if dot(cross(nm, t), bit[v]) < 0.0 { -1.0 } else { 1.0 };
        tangent_x.extend([snorm8(t[0]), snorm8(t[1]), snorm8(t[2]), 0]);
        tangent_z.extend([snorm8(nm[0]), snorm8(nm[1]), snorm8(nm[2]), snorm8(sign)]);
    }

    // UV channels
    let mut uvs: Vec<Vec<u8>> = Vec::new();
    uvs.push(psk.wedges.iter().flat_map(|w| [w.uv[0].to_le_bytes(), w.uv[1].to_le_bytes()]).flatten().collect());
    for extra in &psk.extra_uvs {
        if extra.len() == n {
            uvs.push(extra.iter().flat_map(|uv| [uv[0].to_le_bytes(), uv[1].to_le_bytes()]).flatten().collect());
        }
    }

    // skin: per point its weights, the four heaviest a vertex, quantised to sum 255
    let mut by_point: Vec<Vec<(f32, u32)>> = vec![Vec::new(); psk.points.len()];
    for w in &psk.weights {
        let b = map.get(w.bone as usize).copied().unwrap_or(-1);
        if w.weight > 0.0 && b >= 0 && (w.point as usize) < by_point.len() {
            by_point[w.point as usize].push((w.weight, b as u32));
        }
    }
    let mut joints = Vec::with_capacity(n * 4);
    let mut weights = Vec::with_capacity(n * 4);
    let mut max_inf = 1;
    for wd in &psk.wedges {
        let mut ws = by_point[wd.point as usize].clone();
        ws.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        ws.truncate(4);
        if ws.is_empty() {
            ws.push((1.0, 0));
        }
        max_inf = max_inf.max(ws.len());
        let sum: f32 = ws.iter().map(|w| w.0).sum();
        let mut q: Vec<u8> = ws.iter().map(|w| ((w.0 / sum) * 255.0).round() as u8).collect();
        let total: i32 = q.iter().map(|x| i32::from(*x)).sum();
        // the rounding's error onto the heaviest
        q[0] = (i32::from(q[0]) + 255 - total).clamp(0, 255) as u8;
        for k in 0..4 {
            joints.push(ws.get(k).map_or(0, |w| w.1 as u8));
            weights.push(q.get(k).copied().unwrap_or(0));
        }
    }
    if nb > 256 {
        return Err(format!("{path}: {nb} bones (the custom mesh writes u8 joints)"));
    }

    // sections: the faces by material, in material order
    faces.sort_by_key(|f| f.1);
    let mut index: Vec<u8> = Vec::with_capacity(faces.len() * 12);
    let mut sections = Vec::new();
    let mut slot_list: Vec<Slot> = Vec::new();
    let mut at = 0usize;
    while at < faces.len() {
        let m = faces[at].1;
        let start = at;
        let (mut lo, mut hi) = (u32::MAX, 0u32);
        while at < faces.len() && faces[at].1 == m {
            for i in faces[at].0 {
                index.extend(i.to_le_bytes());
                lo = lo.min(i);
                hi = hi.max(i);
            }
            at += 1;
        }
        let (name, material) = slots.get(m as usize).cloned().unwrap_or_else(|| {
            (psk.materials.get(m as usize).cloned().unwrap_or_else(|| format!("Material{m}")), None)
        });
        let slot = slot_list.len();
        slot_list.push(Slot { material, name });
        sections.push(Section {
            slot: slot as i32,
            first: (start * 3) as i32,
            count: ((at - start) * 3) as i64,
            min_vertex: lo as i32,
            max_vertex: hi as i32,
            max_influences: if skeleton.is_some() { max_inf as i32 } else { 0 },
            cast_shadow: true,
            disabled: false,
            cloth: false,
        });
    }

    // bounds
    let (mut mn, mut mx) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in &psk.points {
        for k in 0..3 {
            mn[k] = mn[k].min(p[k]);
            mx[k] = mx[k].max(p[k]);
        }
    }
    let origin = [0, 1, 2].map(|k| f64::from((mn[k] + mx[k]) * 0.5));
    let extent = [0, 1, 2].map(|k| f64::from((mx[k] - mn[k]) * 0.5));
    let radius = (extent[0] * extent[0] + extent[1] * extent[1] + extent[2] * extent[2]).sqrt();

    let mut parts: Vec<Vec<u8>> = Vec::new();
    let mut streams: Vec<(String, &'static str, usize)> = Vec::new();
    let mut add = |name: &str, format: &'static str, bytes: Vec<u8>, parts: &mut Vec<Vec<u8>>| {
        parts.push(bytes);
        streams.push((name.to_owned(), format, parts.len() - 1));
    };
    add("position", "f32x3", pos.iter().flat_map(|p| p.map(f32::to_le_bytes)).flatten().collect(), &mut parts);
    add("tangentX", "snorm8x4", tangent_x, &mut parts);
    add("tangentZ", "snorm8x4", tangent_z, &mut parts);
    for (c, uv) in uvs.into_iter().enumerate() {
        add(&format!("uv{c}"), "f32x2", uv, &mut parts);
    }
    if psk.colors.len() == n {
        add("color", "unorm8x4", psk.colors.iter().flatten().copied().collect(), &mut parts);
    }
    if skeleton.is_some() {
        add("joints0", "u8x4", joints, &mut parts);
        add("weights0", "unorm8x4", weights, &mut parts);
    }
    let index_count = index.len() / 4;
    parts.push(index);
    let index_at = parts.len() - 1;

    let (refs, _) = lay_out_body(&parts);
    let lod = Lod {
        screen_size: 1.0,
        vertices: n as i32,
        sections,
        streams: Streams(
            streams
                .into_iter()
                .map(|(name, format, i)| (name, Stream { offset: refs[i].offset, length: refs[i].length, format }))
                .collect(),
        ),
        index: IndexRef {
            offset: refs[index_at].offset,
            length: refs[index_at].length,
            format: "u32",
            count: index_count,
        },
    };
    let header = Header {
        path: path.to_owned(),
        class: if skeleton.is_some() { "SkeletalMesh" } else { "StaticMesh" },
        bounds: Bounds { origin, extent, radius },
        slots: slot_list,
        lightmap_uv: if skeleton.is_some() { None } else { Some(0.0) },
        skeleton,
        lods: vec![lod],
        morphs: None,
    };
    json_bin(MESH_MAGIC, &header, &parts, &refs).map_err(|e| format!("{path}: {e}"))
}

/// The share of faces whose cooked-order cross product points against their vertices' normals (the build's order):
/// near 1 when [`SWAP_WINDING`] is right for the file. A check, not a step of the entry.
pub fn winding_agreement(psk: &Psk) -> f64 {
    if psk.normals.is_empty() {
        return f64::NAN;
    }
    let per_wedge = psk.normals.len() == psk.wedges.len();
    let normal = |w: u32| {
        if per_wedge { psk.normals[w as usize] } else { psk.normals[psk.wedges[w as usize].point as usize] }
    };
    let p = |w: u32| psk.points[psk.wedges[w as usize].point as usize];
    let mut agree = 0usize;
    for f in &psk.faces {
        let [a, b, c] = f.wedges;
        let [a, b, c] = if SWAP_WINDING { [a, c, b] } else { [a, b, c] };
        let fnm = cross(sub(p(b), p(a)), sub(p(c), p(a)));
        let nsum = [0, 1, 2].map(|k| normal(a)[k] + normal(b)[k] + normal(c)[k]);
        if dot(fnm, nsum) < 0.0 {
            agree += 1;
        }
    }
    agree as f64 / psk.faces.len().max(1) as f64
}
