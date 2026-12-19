//! A custom fighter's effect materials: its UE5 materials drawn with shaders of its own (its module's
//! [`super::CustomFighter::effect_codes`]).
//!
//! Deviation: the beta has no shaders for its materials and a shader cannot be moved between the engines, so each is
//! written anew with the maths of the compiled one. Everything around the pixel shader (the vertex shaders, the
//! blend, the distortion pass) is a beta material's ([`Frame`]); its entry keeps all but the base pass's pixel shader
//! and the Material uniform buffer.

use mvs_material::hash::{city_hash64, hashed_name};
use serde_json::{Value, json};

use crate::jsonbin::{lay_out_body, write_json_bin};
use crate::kind::KindError;
use crate::kinds::material::MATERIAL_MAGIC;
use crate::kinds::material::layout::SHADER_ROW_BYTES;
use crate::kinds::shader::{SHADER_CODE_PREFIX, SHADER_MAGIC};

/// What a shader of the fork's is drawn in: the beta material whose entry the effect material starts from, the
/// particles it draws and what its base pass reads beside the material.
pub struct Frame {
    pub template: &'static str,
    /// The vertex factory whose base pass pixel shader is the effect's.
    pub factory: &'static str,
    pub two_sided: bool,
    /// The uniform buffers by register, Material the last, and the layout hash of each as the beta's shaders carry
    /// it (0: none of its resources is read, or it is the effect's own Material).
    pub buffers: &'static [(&'static str, u32)],
    /// The samplers and textures of those buffers: (buffer, resource), by register from 0.
    pub samplers: &'static [(u32, u32)],
    pub textures: &'static [(u32, u32)],
    /// How many render targets it writes, as bits.
    pub targets: u32,
}

/// A translucent, unlit, two-sided material with a shader for every particle factory.
pub const TRAIL: &str = "/Game/Panda_Main/Characters/HarleyQuinn/VFX/HarleyKickTrail_MAT.HarleyKickTrail_MAT";
pub const MESH_FACTORY: &str = "FMeshParticleVertexFactory";

/// The translucent mesh particles' (the volumetric fog's sampler and texture are View's and TranslucentBasePass's,
/// `mvs_render`'s VIEW_RESOURCES).
pub const MESH: Frame = Frame {
    template: TRAIL,
    factory: MESH_FACTORY,
    two_sided: true,
    buffers: &[("View", 275_254_512), ("TranslucentBasePass", 5_639_893), ("MaterialCollection0", 0), ("Material", 0)],
    samplers: &[(0, 43)],
    textures: &[(1, 28)],
    targets: 1,
};
pub const MESH_ONE_SIDED: Frame = Frame { two_sided: false, ..MESH };
/// The same with two frames of a sheet blended (a material with a ParticleSubUV node).
pub const MESH_FRAMES: Frame =
    Frame { template: "/Game/Panda_Main/Characters/C019/VFX/C019_Muzzle_MAT.C019_Muzzle_MAT", ..MESH };
pub const SPRITE: Frame = Frame { factory: "FParticleSpriteVertexFactory", ..MESH };
pub const SPRITE_ONE_SIDED: Frame = Frame { two_sided: false, ..SPRITE };
/// The same for a material that fades by the scene behind it: SceneDepthTexture and PointClampSampler, the scene
/// textures TranslucentBasePass holds.
pub const SPRITE_DEPTH: Frame = Frame { samplers: &[(0, 43), (1, 47)], textures: &[(1, 28), (1, 36)], ..SPRITE };
pub const SPRITE_DEPTH_ONE_SIDED: Frame = Frame { two_sided: false, ..SPRITE_DEPTH };
/// The opaque, lit mesh particles': the volumetric lightmap's bricks and sky shadowing are View's.
pub const MESH_LIT: Frame = Frame {
    template: "/Game/Panda_Main/Characters/C021/VFX/C021_Pebbles_MAT.C021_Pebbles_MAT",
    factory: MESH_FACTORY,
    two_sided: false,
    buffers: &[("View", 275_254_512), ("Primitive", 0), ("Material", 0)],
    samplers: &[(0, 43)],
    textures: &[(0, 2), (0, 11)],
    targets: 0b11_1111,
};

/// An effect material: its shader by its entry point in the HLSL, its scalars in the order the Material buffer holds
/// them (four a row), its textures in register order after its frame's.
#[derive(Clone, Debug)]
pub struct Effect {
    pub shader: &'static str,
    pub scalars: Vec<(String, f64)>,
    pub textures: Vec<Texture>,
}

/// A texture of an effect material: its parameter's name (empty when the material names the texture itself), its
/// object path, how it is sampled (ESamplerSourceMode).
#[derive(Clone, Debug)]
pub struct Texture {
    pub name: String,
    pub path: String,
    pub sampler: u32,
}

/// A shader of a custom fighter's: its entry point, its frame, how many material textures it reads, its DXBC (its
/// fighter module's [`super::CustomFighter::effect_codes`]).
pub struct Code {
    pub name: &'static str,
    pub frame: Frame,
    pub textures: u32,
    pub dxbc: &'static [u8],
}

/// Every configured custom fighter's shader codes.
fn codes() -> impl Iterator<Item = &'static Code> {
    super::fighters().flat_map(|f| f.effect_codes().iter())
}

/// The beta material whose entry an effect drawn with `shader` starts from.
pub fn template(shader: &str) -> Option<&'static str> {
    codes().find(|c| c.name == shader).map(|c| c.frame.template)
}

fn failed(e: String) -> KindError {
    KindError::Failed(e)
}

/// The name a code takes in the store, where the beta's have their SHA-1: 40 hex digits of its bytes.
pub fn name_of(dxbc: &[u8]) -> String {
    let h = city_hash64(dxbc);
    format!("{h:016X}{:016X}{:08X}", hashed_name("MVSClassicCustomEffect"), dxbc.len())
}

/// Every code's path in the shader kind (none when no custom fighter is configured).
pub fn paths() -> Vec<String> {
    if super::source().is_none() {
        return Vec::new();
    }
    codes().map(|c| format!("{SHADER_CODE_PREFIX}{}", name_of(c.dxbc))).collect()
}

/// The shaders' line of the custom fighters' stamp.
pub fn stamp() -> String {
    let all: Vec<u8> = codes().flat_map(|c| name_of(c.dxbc).into_bytes()).collect();
    format!("{:016x} {} shaders", city_hash64(&all), codes().count())
}

/// A resource table map of `buffers` uniform buffers: a word for each (where its entries start, 0 without any), then the entries
/// (buffer, resource, register), each buffer's together, then the end.
fn table(buffers: usize, entries: &[(u32, u32, u32)]) -> Vec<u32> {
    let head = buffers as u32;
    let mut out: Vec<u32> =
        (0..head).map(|b| entries.iter().position(|e| e.0 == b).map_or(0, |i| head + i as u32)).collect();
    out.extend(entries.iter().map(|(b, r, s)| b << 24 | r << 8 | s));
    out.push(u32::MAX);
    out
}

/// The shader kind's entry of the code named `hash`; `None` when it is none of the fork's.
pub fn shader_entry(hash: &str) -> Option<Vec<u8>> {
    codes().find(|c| name_of(c.dxbc) == hash).map(code_entry)
}

/// The shader kind's entry of the code `c`.
pub fn code_entry(c: &Code) -> Vec<u8> {
    let (refs, _) = lay_out_body(&[c.dxbc]);
    let buffers = c.frame.buffers;
    let material = buffers.len() as u32 - 1;
    // the frame's resources, then the Material's: each texture's, or (`sampler` 1) its sampler's
    let map = |own: &[(u32, u32)], sampler: u32| {
        let at = own.len() as u32;
        let entries: Vec<_> = (0..).zip(own).map(|(register, &(buffer, r))| (buffer, r, register)).collect();
        let all: Vec<_> =
            entries.into_iter().chain((0..c.textures).map(|k| (material, 2 * k + sampler, at + k))).collect();
        table(buffers.len(), &all)
    };
    let none = table(buffers.len(), &[]);
    let bits = c.frame.samplers.iter().chain(c.frame.textures).fold(1 << material, |b, &(k, _)| b | 1u32 << k);
    let header = json!({
        "Frequency": 3,
        "ResourceTable": {
            "ResourceTableBits": bits,
            "ShaderResourceViewMap": none,
            "SamplerMap": map(c.frame.samplers, 1),
            "UnorderedAccessViewMap": none,
            "ResourceTableLayoutHashes": buffers.iter().map(|b| b.1).collect::<Vec<_>>(),
            "TextureMap": map(c.frame.textures, 0),
        },
        "bGlobalUniformBufferUsed": false,
        "OutputMask": c.frame.targets,
        "UniformBufferNames": buffers.iter().map(|b| b.0).collect::<Vec<_>>(),
        "Code": refs[0],
    });
    write_json_bin(SHADER_MAGIC, header.to_string().as_bytes(), &[c.dxbc], &refs)
}

/// The material kind's entry at `path`: `template` (the entry of its shader's [`template`]) with the effect's pixel
/// shader in its particles' base pass and the effect's uniforms; `textures` each texture's JSON as the material kind writes
/// it, in order.
pub fn entry(path: &str, template: &[u8], e: &Effect, textures: &[Vec<u8>]) -> Result<Vec<u8>, KindError> {
    let bad = |why: String| failed(format!("custom effect {path}: {why}"));
    let code = codes().find(|c| c.name == e.shader).ok_or_else(|| bad(format!("no shader {}", e.shader)))?;
    if code.textures as usize != textures.len() {
        return Err(bad(format!("{} textures for {}'s {}", textures.len(), e.shader, code.textures)));
    }
    let len = template.get(4..8).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    let head = template.get(8..8 + len).ok_or_else(|| bad("the template's header is cut short".into()))?;
    let mut h: Value = serde_json::from_slice(head).map_err(|x| bad(format!("the template: {x}")))?;

    // the rows: its particles' base pass pixel shader is the effect's
    let codes = h["codes"].as_array_mut().ok_or_else(|| bad("the template has no codes".into()))?;
    let own = codes.len() as u32;
    codes.push(json!(name_of(code.dxbc)));
    let at = |k: &str| h["shaders"][k].as_u64().unwrap_or(0) as usize;
    let body = (8 + len).next_multiple_of(16) + at("offset");
    let mut rows = template
        .get(body..body + at("length"))
        .ok_or_else(|| bad("the template's rows are cut short".into()))?
        .to_vec();
    let factory = hashed_name(code.frame.factory).to_le_bytes();
    let types = ["TBasePassPSFNoLightMapPolicy", "TBasePassPSFNoLightMapPolicySkylight"].map(hashed_name);
    let mut patched = 0;
    for r in rows.as_chunks_mut::<SHADER_ROW_BYTES>().0 {
        let ty = u64::from_le_bytes(r[8..16].try_into().unwrap());
        if r[..8] == factory && types.contains(&ty) {
            r[32..36].copy_from_slice(&own.to_le_bytes());
            patched += 1;
        }
    }
    if patched == 0 {
        return Err(bad(format!("the template has no base pass of {}", code.frame.factory)));
    }

    // the Material buffer: the scalars, then the texture and sampler pairs and the two shared samplers
    let rows_of_scalars = e.scalars.len().div_ceil(4);
    let mut resources = Vec::new();
    let mut offset = rows_of_scalars * 16;
    for _ in textures {
        resources.extend([json!([offset, 5]), json!([offset + 8, 8])]);
        offset += 16;
    }
    resources.extend([json!([offset, 8]), json!([offset + 8, 8])]);
    let mut preshader = Vec::new();
    let mut values = vec![0.0; rows_of_scalars * 4];
    for (k, (_, v)) in e.scalars.iter().enumerate() {
        // (opcode 3: scalar parameter k)
        preshader.push(3u8);
        preshader.extend((k as u16).to_le_bytes());
        values[k] = *v;
    }
    let textures: Vec<Value> =
        textures.iter().map(|t| serde_json::from_slice(t).map_err(|x| bad(x.to_string()))).collect::<Result<_, _>>()?;
    let scalars: Vec<Value> = e.scalars.iter().map(|(n, v)| json!({ "name": n, "value": v })).collect();
    h["uniforms"] = json!({
        "layoutName": "Material",
        "size": offset + 16,
        "resources": resources,
        "vectorPreshaders": [],
        "scalarPreshaders": (0..e.scalars.len()).map(|k| [3 * k, 3]).collect::<Vec<_>>(),
        "preshaderNames": [],
        "scalars": scalars,
        "vectors": [],
        "textures": textures,
        "values": values,
    });
    for k in ["material", "base"] {
        h[k] = json!(path);
    }
    h["twoSided"] = json!(code.frame.two_sided);
    let sections = [rows, preshader];
    let (refs, _) = lay_out_body(&sections);
    h["shaders"] = json!(refs[0]);
    h["preshader"] = json!(refs[1]);
    Ok(write_json_bin(MATERIAL_MAGIC, h.to_string().as_bytes(), &sections, &refs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_are_read_as_written() {
        let t = table(4, &[(0, 43, 0), (3, 1, 1), (3, 3, 2)]);
        assert_eq!(t, [4, 0, 0, 5, 0x2b00, 0x0300_0101, 0x0300_0302, u32::MAX]);
    }
}
