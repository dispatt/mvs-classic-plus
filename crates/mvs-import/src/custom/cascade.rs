//! A custom fighter's Cascade systems: FModel's JSON export of a UE5 ParticleSystem package, its objects given to the
//! particles kind's own converter (`kinds::particles::system`) in the form the beta's take.
//!
//! The form: an object's class is its `/Script/Engine.` path; a reference is the object's path, one to an object of
//! the system's own package `<package>.<name>:<index>.<object name>`, by its place in the file; an enum value has no
//! enum name before it. UE5 kept Cascade's classes and baked tables as 4.26 has them; what a table's export leaves
//! out (a default) the converter reads as 0.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use indexmap::IndexMap;
use serde_json::Value;

use super::{Asset, asset, object_path, read_json};
use crate::json::Json;
use crate::kind::KindError;

/// An object's class and properties.
pub type Object = (String, IndexMap<String, Json>);

/// The object at `path` when it is a custom system or an object in one.
pub fn object(path: &str) -> Result<Option<Object>, KindError> {
    let (system, inner) = path.split_once(':').map_or((path, None), |(s, i)| (s, Some(i)));
    let Some(Asset::System { json }) = asset(system) else { return Ok(None) };
    static FILES: OnceLock<Mutex<HashMap<String, Arc<Value>>>> = OnceLock::new();
    let files = FILES.get_or_init(Default::default);
    let had = files.lock().unwrap_or_else(|e| e.into_inner()).get(system).cloned();
    let file = match had {
        Some(f) => f,
        None => {
            let mut f = read_json(json).map_err(KindError::Failed)?;
            for fighter in super::fighters() {
                fighter.adapt_system(&mut f);
            }
            let f = Arc::new(f);
            files.lock().unwrap_or_else(|e| e.into_inner()).insert(system.to_owned(), f.clone());
            f
        }
    };
    let package = system.split('.').next().unwrap_or(system);
    let list = file.as_array().map_or(&[][..], Vec::as_slice);
    let o = match inner {
        None => list.iter().find(|o| o["Type"] == "ParticleSystem"),
        Some(i) => i.split('.').next().and_then(|n| n.parse::<usize>().ok()).and_then(|n| list.get(n)),
    };
    let o = o.ok_or_else(|| KindError::NotFound(format!("custom: {} holds no object {path}", json.display())))?;
    let class = format!("/Script/Engine.{}", o["Type"].as_str().unwrap_or(""));
    let props = o["Properties"].as_object().into_iter().flatten();
    Ok(Some((class, props.map(|(k, v)| (k.clone(), convert(package, v))).collect())))
}

/// A property value in the converter's form.
fn convert(package: &str, v: &Value) -> Json {
    match v {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Number(n) => Json::Num(n.as_f64().unwrap_or(0.0)),
        Value::String(s) => Json::Str(enum_value(s).to_owned()),
        Value::Array(a) => Json::Arr(a.iter().map(|x| convert(package, x)).collect()),
        Value::Object(o) => match (o.get("ObjectName"), o.get("ObjectPath")) {
            (Some(Value::String(name)), Some(Value::String(path))) => Json::Str(reference(package, name, path)),
            _ => Json::Obj(o.iter().map(|(k, x)| (k.clone(), convert(package, x))).collect()),
        },
    }
}

/// `EParticleScreenAlignment::PSA_Rectangle` as `PSA_Rectangle`.
fn enum_value(s: &str) -> &str {
    match s.split_once("::") {
        Some((e, v)) if e.starts_with('E') && e.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') => v,
        _ => s,
    }
}

/// A reference: `ObjectName` is `<class>'<package name>:<outer>.<name>'`, `ObjectPath` `<package>.<index>`.
fn reference(package: &str, name: &str, path: &str) -> String {
    let (p, index) = path.rsplit_once('.').unwrap_or((path, "0"));
    if p != package {
        return object_path(p);
    }
    let inner = name.trim_end_matches('\'').rsplit(['.', ':', '\'']).next().unwrap_or(name);
    format!("{}:{index}.{inner}", object_path(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references() {
        let p = "/Game/Character/Fighter/VFX/PS_A";
        assert_eq!(
            reference(p, "ParticleLODLevel'PS_A:ParticleSpriteEmitter_0.ParticleLODLevel_0'", &format!("{p}.2")),
            format!("{p}.PS_A:2.ParticleLODLevel_0")
        );
        assert_eq!(reference(p, "StaticMesh'SM_B'", "/Game/B/SM_B.2"), "/Game/B/SM_B.SM_B");
        assert_eq!(enum_value("EParticleScreenAlignment::PSA_Rectangle"), "PSA_Rectangle");
        assert_eq!(enum_value("Trail"), "Trail");
    }
}
