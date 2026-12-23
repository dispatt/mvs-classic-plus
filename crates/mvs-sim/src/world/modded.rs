//! (the port's own) The Modded Perks package's values, written over a copy of the match's data. Without the
//! package, the data is untouched.

use std::sync::Arc;

use mvs_data::GameData;
use mvs_data::fighter::ActorDef;
use mvs_data::modded::ModdedActor;
use mvs_data::value::{Props, Value};

pub(super) fn apply(data: &Arc<GameData>) -> Arc<GameData> {
    let Some(m) = data.modded.clone() else { return data.clone() };
    let mut d = GameData::clone(data);
    for (name, over) in &m.buffs {
        if let Some(b) = d.perks.buffs.get_mut(name) {
            lay(b, over);
        }
        for cd in d.chars.values_mut() {
            if cd.perks.as_ref().is_some_and(|p| p.buffs.contains_key(name))
                && let Some(b) = Arc::make_mut(cd).perks.as_mut().and_then(|p| p.buffs.get_mut(name))
            {
                lay(b, over);
            }
            if cd.fighter.buffs.as_ref().is_some_and(|m| m.contains_key(name))
                && let Some(b) = Arc::make_mut(cd).fighter.buffs.as_mut().and_then(|m| m.get_mut(name))
            {
                lay(b, over);
            }
        }
    }
    for (name, change) in &m.actors {
        actor(&mut d, name, change);
    }
    Arc::new(d)
}

fn actor(d: &mut GameData, name: &str, change: &ModdedActor) {
    if let Some(a) = d.perks.actors.as_mut().and_then(|m| m.get_mut(name)) {
        alter(a, change);
    }
    for cd in d.chars.values_mut() {
        let has = cd.fighter.actors.as_ref().is_some_and(|m| m.contains_key(name))
            || cd.perks.as_ref().and_then(|p| p.actors.as_ref()).is_some_and(|m| m.contains_key(name));
        if !has {
            continue;
        }
        let cd = Arc::make_mut(cd);
        if let Some(a) = cd.fighter.actors.as_mut().and_then(|m| m.get_mut(name)) {
            alter(a, change);
        }
        if let Some(a) = cd.perks.as_mut().and_then(|p| p.actors.as_mut()).and_then(|m| m.get_mut(name)) {
            alter(a, change);
        }
    }
}

fn alter(a: &mut ActorDef, change: &ModdedActor) {
    lay(&mut a.p, &change.props);
    lay(&mut a.components, &change.components);
    if let Some([old, new]) = change.scale {
        for c in a.components.values_mut() {
            let Value::Obj(c) = c else { continue };
            let Some(Value::Obj(s)) = c.get_mut("RelativeScale3D") else { continue };
            if ["X", "Y", "Z"].iter().all(|k| s.get(*k).and_then(Value::as_f64) == Some(old)) {
                for k in ["X", "Y", "Z"] {
                    s.insert(k.to_owned(), Value::Num(new));
                }
            }
        }
    }
}

/// `over`'s values replace `p`'s; an object is laid into an object, and only one `p` has.
fn lay(p: &mut Props, over: &Props) {
    for (k, v) in over {
        match v {
            Value::Obj(o) => {
                if let Some(Value::Obj(inner)) = p.get_mut(k) {
                    lay(inner, o);
                }
            }
            v => {
                p.insert(k.clone(), v.clone());
            }
        }
    }
}
