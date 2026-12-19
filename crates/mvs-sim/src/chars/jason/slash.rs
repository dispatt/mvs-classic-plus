//! Down and Out's slash on landing.
//!
//! Deviation: the beta has no Jason. His UE5 down special opens a branch to Mvs_Jason_Air_Special_D_Slash with no
//! input; the move's text has the slash come when he lands during the move. AnimNotify_JasonLandSlash is that
//! window, held until the montage lets him land normally (CanLand): on the floor inside it (his tick, or the
//! window's end when the landing stopped the montage) he plays its Montage as a branch's attack.

use crate::events::NotifyRef;
use crate::fighter::FighterId;
use crate::fighter::anim::start_montage;
use crate::fighter::control::attack_begin;
use crate::fighter::match_side::notify_props;
use crate::name;
use crate::names::Name;
use crate::registry::{NotifyHandler, Registry, RegistryError};
use crate::world::World;
use mvs_anim::montage::PROXY_BRANCH_ATTACK;
use mvs_data::value::Value;

use super::state::{jason_mut, jason_of};

fn window_begin(w: &mut World, f: FighterId, n: NotifyRef, _idx: i32) {
    let m = notify_props(w, f, n).get("Montage").and_then(Value::as_str).map(str::to_owned);
    let m = m.and_then(|s| w.names.get(&s)).unwrap_or(name!("Mvs_Jason_Air_Special_D_Slash_Montage"));
    if let Some(s) = jason_mut(w, f) {
        s.land_slash = m;
    }
}

fn window_end(w: &mut World, f: FighterId, _n: NotifyRef, _idx: i32) {
    land(w, f);
    if let Some(s) = jason_mut(w, f) {
        s.land_slash = Name::NONE;
    }
}

/// On the floor with the window open: the slash.
pub fn land(w: &mut World, f: FighterId) {
    let Some(m) = jason_of(w, f).map(|s| s.land_slash) else { return };
    if m == Name::NONE || !w.fighter(f).body.on_floor || w.fighter(f).life.dead != 0.0 {
        return;
    }
    if let Some(s) = jason_mut(w, f) {
        s.land_slash = Name::NONE;
    }
    attack_begin(w, f, true);
    start_montage(w, f, m, &PROXY_BRANCH_ATTACK, None);
}

pub fn register(r: &mut Registry) -> Result<(), RegistryError> {
    r.notifies.enter(
        "AnimNotify_JasonLandSlash_C",
        NotifyHandler { begin: Some(window_begin), end: Some(window_end), ..NotifyHandler::default() },
    )?;
    Ok(())
}
