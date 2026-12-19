//! Jason's own fighter state.

use crate::Real;
use crate::State;
use crate::chars::CharState;
use crate::fighter::FighterId;
use crate::fighter::anim::SlotMix;
use crate::names::Name;
use crate::world::World;

/// `JasonState`: Unstoppable Rage's and the perks' bookkeeping (the buffs themselves are the fighter's buff list).
#[derive(State, Debug, Default)]
pub struct JasonState {
    /// The charge (0 to 1) Unstoppable Rage was released at: the gray health its Undying gives.
    pub undying_charge: Real,
    /// The rage waits for his next attack (granted with Undying, spent by the first rage window that opens).
    pub rage_ready: bool,
    /// The current attack carries the rage (its window opened with the rage ready).
    pub rage_attack: bool,
    /// He has the Resurrectionist perk (its buff began once; the flag outlives his lives, so a save is there for his
    /// ally while he waits to respawn).
    pub resurrectionist: bool,
    /// His team's Resurrectionist save is spent, until his next life.
    pub resurrect_used: bool,
    /// His sleeping bag held someone at his last tick.
    pub bagging: bool,
    /// Down and Out's landing window is open: the montage a landing plays (`Name::NONE`: closed).
    pub land_slash: Name,
    /// A ground travel window is open: its speed (signed; 0: closed).
    pub walk: Real,
    /// Where the travel window began (x), its elapsed time, and whether it halts him at its end.
    pub walk_from: Real,
    pub walk_t: Real,
    pub walk_stop: bool,
    /// A gravity window is open: its share of his normal gravity (0: closed), and whether it holds only as he falls.
    pub gravity: Real,
    pub gravity_falling: bool,
    /// The fastest he falls in it (negative: no limit), whether he hangs still, and which notify of his montage it is.
    pub gravity_sink: Real,
    pub gravity_still: bool,
    pub gravity_window: u32,
    /// His thrown sleeping bag carries this fighter (drawn as the bag), how long it has flown, and the launch's whole
    /// hitstun (0 until the throw's hit lands).
    pub bag_thrown: Option<FighterId>,
    pub bag_age: Real,
    pub bag_total: Real,
    /// The fighters (a bit per id) the flying bag has hit.
    pub bag_hits: i32,
    /// The flying bag has left the floor (landing again opens it).
    pub bag_air: bool,
    /// Its occupant's last bounce time when it was thrown (a new bounce, off a wall or a ceiling, opens it).
    pub bag_bounce: Real,
    /// His facing at the last tick (0: none yet): a change in the drag loop plays the drag's turn.
    pub drag_face: Real,
    /// His slot graph's mix and its Moving list (`anim`).
    pub slot_mix: SlotMix,
    /// Unstoppable Rage's charge hurts him: damage a second (0: not charging).
    pub self_damage: Real,
    /// A clamp window is open (`motion`): his horizontal and vertical speed limits (negative: that axis is free).
    pub clamp: bool,
    pub clamp_x: Real,
    pub clamp_y: Real,
    /// A hit he deals does not pause him (`motion`).
    pub no_hit_pause: bool,
}

/// A fighter's Jason state, `None` when it is not a Jason.
pub fn jason_of(w: &World, f: FighterId) -> Option<&JasonState> {
    match &w.fighter(f).cs {
        CharState::Jason(s) => Some(s),
        _ => None,
    }
}

/// A fighter's Jason state to write, `None` when it is not a Jason.
pub fn jason_mut(w: &mut World, f: FighterId) -> Option<&mut JasonState> {
    match &mut w.fighter_mut(f).cs {
        CharState::Jason(s) => Some(s),
        _ => None,
    }
}
