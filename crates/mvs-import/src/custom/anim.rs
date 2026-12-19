//! A `.psa` sequence as the animation kind's MVA3 entry, beside the sequence's JSON export (its length, rate scale,
//! interpolation and float curves, which a `.psa` does not hold).
//!
//! Every track is written in the AKF_PerTrackCompression block form the sampler reads (`mvs_anim::clip`): format
//! Float96NoW (1) for rotation and translation, a key a frame (no frame table: the keys are the frames), one key where
//! the track never moves; a rotation key's W kept positive (the sampler rebuilds W as the positive root). Scale is
//! written only where a key differs from 1.

use crate::custom::actorx::PsaSequence;
use crate::jsonbin::{json_bin, lay_out_body};
use crate::kinds::animation::{ANIM_FORMAT_VERSION, ANIM_MAGIC, AnimHeader, Curve, CurveKey};

const FMT_FLOAT96: u32 = 1;
const NO_SCALE_STREAM: i32 = -2;

/// What the sequence's JSON export gives (`AnimSequence` Properties and CompressedCurveData).
#[derive(Clone, Debug)]
pub struct SequenceMeta {
    pub length: f64,
    pub rate_scale: f64,
    /// `EAnimInterpolationType::Step`.
    pub step: bool,
    pub root_motion: bool,
    pub force_root_lock: bool,
    /// ERootMotionRootLock's index: RefPose 0, AnimFirstFrame 1, Zero 2.
    pub root_lock: usize,
    pub curves: Vec<MetaCurve>,
}

#[derive(Clone, Debug)]
pub struct MetaCurve {
    pub name: String,
    /// time, value, arrive, leave, interp (0 linear, 1 constant, 2 cubic)
    pub keys: Vec<(f32, f32, f32, f32, u8)>,
}

/// Reads the AnimSequence export of a JSON export file (FModel's array of exports).
pub fn read_meta(json: &serde_json::Value, what: &str) -> Result<SequenceMeta, String> {
    let arr = json.as_array().ok_or_else(|| format!("{what}: not an export array"))?;
    let seq = arr
        .iter()
        .find(|o| o.get("Type").and_then(|t| t.as_str()) == Some("AnimSequence"))
        .ok_or_else(|| format!("{what}: no AnimSequence export"))?;
    let p = seq.get("Properties").cloned().unwrap_or(serde_json::Value::Null);
    let num = |k: &str, d: f64| p.get(k).and_then(serde_json::Value::as_f64).unwrap_or(d);
    let s = |k: &str| p.get(k).and_then(|v| v.as_str()).unwrap_or("");
    let flag = |k: &str| p.get(k).and_then(serde_json::Value::as_bool).unwrap_or(false);
    let root_lock = match s("RootMotionRootLock").rsplit("::").next().unwrap_or("") {
        "AnimFirstFrame" => 1,
        "Zero" => 2,
        _ => 0,
    };
    let mut curves = Vec::new();
    let list = seq
        .get("CompressedCurveData")
        .and_then(|c| c.get("FloatCurves"))
        .and_then(|c| c.as_array())
        .cloned()
        .unwrap_or_default();
    for c in list {
        let name = c.get("CurveName").and_then(|n| n.as_str()).unwrap_or("").to_owned();
        let keys = c
            .get("FloatCurve")
            .and_then(|f| f.get("Keys"))
            .and_then(|k| k.as_array())
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|k| {
                let f = |n: &str| k.get(n).and_then(serde_json::Value::as_f64).unwrap_or(0.0) as f32;
                let interp = match k.get("InterpMode").and_then(|m| m.as_str()).unwrap_or("") {
                    "RCIM_Constant" => 1,
                    "RCIM_Cubic" => 2,
                    _ => 0,
                };
                (f("Time"), f("Value"), f("ArriveTangent"), f("LeaveTangent"), interp)
            })
            .collect();
        if !name.is_empty() {
            curves.push(MetaCurve { name, keys });
        }
    }
    Ok(SequenceMeta {
        length: num("SequenceLength", 0.0),
        rate_scale: num("RateScale", 1.0),
        step: s("Interpolation").ends_with("Step"),
        root_motion: flag("bEnableRootMotion"),
        force_root_lock: flag("bForceRootLock"),
        root_lock,
        curves,
    })
}

fn push_block(data: &mut Vec<u8>, keys: &[[f32; 3]]) -> i32 {
    let at = data.len() as i32;
    let header = (FMT_FLOAT96 << 28) | (keys.len() as u32 & 0xff_ffff);
    data.extend(header.to_le_bytes());
    for k in keys {
        for v in k {
            data.extend(v.to_le_bytes());
        }
    }
    at
}

/// The keys of a track, one when they are all the same.
fn squeeze<T: PartialEq + Copy>(v: Vec<T>) -> Vec<T> {
    if v.iter().all(|x| *x == v[0]) { vec![v[0]] } else { v }
}

/// The MVA3 entry of `seq` as the sequence at `path` on the Skeleton `skeleton` (its bones in order: `bones`; a track
/// of a bone the Skeleton lacks is left out), `psa_bones` the `.psa`'s bone names.
pub fn psa_anim_entry(
    path: &str,
    skeleton: &str,
    bones: &[String],
    psa_bones: &[String],
    seq: &PsaSequence,
    meta: &SequenceMeta,
) -> Result<Vec<u8>, String> {
    let nb = psa_bones.len();
    let frames = seq.frames;
    if frames == 0 {
        return Err(format!("{path}: no frames"));
    }
    let lower: Vec<String> = bones.iter().map(|b| b.to_lowercase()).collect();
    let mut tracks: Vec<u8> = Vec::new();
    let mut data: Vec<u8> = Vec::new();
    for (pb, name) in psa_bones.iter().enumerate() {
        let Some(bone) = lower.iter().position(|b| *b == name.to_lowercase()) else { continue };
        let rot: Vec<[f32; 3]> = (0..frames)
            .map(|f| {
                let q = seq.rot[f * nb + pb];
                let l = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt().max(1e-12);
                let s = if q[3] < 0.0 { -1.0 / l } else { 1.0 / l };
                [q[0] * s, q[1] * s, q[2] * s]
            })
            .collect();
        let pos: Vec<[f32; 3]> = (0..frames).map(|f| seq.pos[f * nb + pb]).collect();
        let r = push_block(&mut data, &squeeze(rot));
        let t = push_block(&mut data, &squeeze(pos));
        let s = if seq.scale.len() == frames * nb
            && (0..frames).any(|f| seq.scale[f * nb + pb].iter().any(|v| (v - 1.0).abs() > 1e-6))
        {
            let sc: Vec<[f32; 3]> = (0..frames).map(|f| seq.scale[f * nb + pb]).collect();
            push_block(&mut data, &squeeze(sc))
        } else {
            NO_SCALE_STREAM
        };
        for v in [bone as i32, r, t, s] {
            tracks.extend(v.to_le_bytes());
        }
    }
    let sections = [tracks, data];
    let (refs, _) = lay_out_body(&sections);
    let curves = meta
        .curves
        .iter()
        .map(|c| Curve {
            name: c.name.clone(),
            keys: c
                .keys
                .iter()
                .map(|&(time, value, arrive, leave, interp)| CurveKey { time, value, arrive, leave, interp })
                .collect(),
        })
        .collect();
    let length = if meta.length > 0.0 { meta.length } else { (frames.saturating_sub(1)) as f64 / 60.0 };
    let header = AnimHeader {
        version: ANIM_FORMAT_VERSION,
        path: path.to_owned(),
        skeleton: skeleton.to_owned(),
        frames: frames as i32,
        num_frames: frames as f64,
        length,
        rate_scale: meta.rate_scale,
        interpolation: usize::from(meta.step),
        root_motion: meta.root_motion,
        force_root_lock: meta.force_root_lock,
        root_lock: meta.root_lock,
        normalized_root_motion_scale: true,
        additive: None,
        tracks: refs[0],
        curves,
        data: refs[1],
    };
    json_bin(ANIM_MAGIC, &header, &sections, &refs).map_err(|e| format!("{path}: {e}"))
}
