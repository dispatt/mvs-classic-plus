//! Jason (a fork-only fighter built from the UE5 project's exports by `mvs-import`'s custom source): his
//! state, his hooks, Unstoppable Rage ([`undying`]), his grabs ([`grabs`]), his perks ([`perks`]), his ground
//! travel windows ([`walk`]), gravity windows ([`gravity`]) and speed clamps ([`motion`]). His attacks themselves
//! are data played by the shared code.

pub mod anim;
pub mod bots;
pub mod flat;
pub mod grabs;
pub mod gravity;
pub mod motion;
pub mod perks;
pub mod slash;
pub mod state;
pub mod undying;
pub mod walk;

pub use state::JasonState;

use crate::chars::CharState;
use crate::fighter::FighterId;
use crate::registry::{CharHooks, Registry, RegistryError};
use crate::world::World;

/// The roster key.
pub const KEY: &str = "jason";

fn new_state(_w: &World, _f: FighterId) -> CharState {
    let mut s = JasonState::default();
    s.slot_mix.slot_blend = Some(crate::fighter::anim::SlotBlend::default());
    CharState::Jason(s)
}

/// His speed in the air over his walk speed (the cap and the acceleration; 1 for everyone else).
/// Deviation: the fork's; the beta's fighters fall with their walk speed's cap.
pub fn air_speed(w: &World, f: FighterId) -> crate::Real {
    if state::jason_of(w, f).is_none() {
        return 1.0;
    }
    undying::def_num(w, f, crate::name!("Buff_Jason_Body_C"), "AirSpeed", 1.0)
}

/// His tick: the bag's drag, the Axe Slam's walk, Down and Out's landing.
fn tick(w: &mut World, f: FighterId) {
    grabs::tick(w, f);
    walk::tick(w, f);
    gravity::tick(w, f);
    motion::tick(w, f);
    motion::mist_guard(w, f);
    undying::tick(w, f);
    slash::land(w, f);
}

/// The respawn: no rage and no walk carry over.
fn reset(w: &mut World, f: FighterId) {
    undying::reset(w, f);
    walk::reset(w, f);
    gravity::reset(w, f);
    motion::reset(w, f);
    if let Some(s) = state::jason_mut(w, f) {
        // a window or a thrown bag cut short by the knock-out (its end notify may never come)
        s.land_slash = crate::names::Name::NONE;
        // Resurrectionist's save is his once a life (`perks`)
        s.resurrect_used = false;
        s.bag_thrown = None;
        s.bag_age = 0.0;
        s.bag_total = 0.0;
        s.bag_hits = 0;
        s.bag_air = false;
        s.bagging = false;
    }
}

/// Whether `f` is out of sight (UE5's `Fighter.State.Status.Invisibility.Unrevealable` tag): Jason through Mist Step's
/// untouchable walk (Mvs_Jason_MistStep_Buff), and a fighter Resurrectionist carries back (Mvs_Jason_Resurrectionist_Actor
/// holds the tag while it moves it). The view leaves such a fighter undrawn.
pub fn hidden(w: &World, f: FighterId) -> bool {
    let fi = w.fighter(f);
    if fi.moves.pull.as_ref().is_some_and(|p| p.end == perks::RESURRECTED) {
        return true;
    }
    state::jason_of(w, f).is_some()
        && crate::fighter::invulnerable(w, f)
        && crate::fighter::active_montage_name(w, f).is_some_and(|m| w.names.str(m).ends_with("_Special_F_Montage"))
}

pub fn register(r: &mut Registry) -> Result<(), RegistryError> {
    let mut h = CharHooks { state: Some(new_state), reset: Some(reset), tick: Some(tick), ..CharHooks::default() };
    anim::hooks(&mut h);
    r.chars.enter(KEY, h)?;
    undying::register(r)?;
    perks::register(r)?;
    grabs::register(r)?;
    slash::register(r)?;
    walk::register(r)?;
    gravity::register(r)?;
    motion::register(r)?;
    Ok(())
}
