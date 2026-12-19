//! His anim graph's sim part: the slot graph the importer gives him (Shaggy's DashSlot and DefaultSlot over UE5's
//! GroundMoving / GroundStill pair, as Finn_AnimBP's), its one input and the slot mix it writes. The sleeping bag's
//! montages carry both tracks: the drag clip while he moves, the idle clip while he stands.
// Deviation: UE5's AnimBP is not exported; the pair's blend times are Finn_AnimBP's (0.1, 0.1), and Moving is his
// velocity (Finn_AnimBP's Velocity.Y != 0).

use super::state::{jason_mut, jason_of};
use crate::Real;
use crate::fighter::FighterId;
use crate::fighter::anim::SlotMix;
use crate::fighter::anim::slot_blend::slot_blend_reset;
use crate::name;
use crate::names::Name;
use crate::registry::CharHooks;
use crate::world::World;

/// The graph's input: Moving.
fn slot_input(w: &World, f: FighterId, input: Name) -> Real {
    if input == name!("Moving") { if w.fighter(f).body.vx != 0.0 { 1.0 } else { 0.0 } } else { Real::NAN }
}

fn slot_mix(w: &World, f: FighterId) -> Option<&SlotMix> {
    jason_of(w, f).map(|s| &s.slot_mix)
}

fn slot_mix_mut(w: &mut World, f: FighterId) -> Option<&mut SlotMix> {
    jason_mut(w, f).map(|s| &mut s.slot_mix)
}

/// A new pawn's anim instance: the list at INDEX_NONE.
pub fn match_reset(w: &mut World, f: FighterId) {
    if let Some(b) = jason_mut(w, f).and_then(|s| s.slot_mix.slot_blend.as_mut()) {
        slot_blend_reset(b);
    }
}

/// The port does not update a dead pawn's AnimBP.
fn death(w: &mut World, f: FighterId) {
    if let Some(s) = jason_mut(w, f) {
        s.slot_mix.slot_mix.clear();
    }
}

/// The hooks of this file in his CharHooks.
pub fn hooks(h: &mut CharHooks) {
    h.slot_input = Some(slot_input);
    h.slot_mix = Some(slot_mix);
    h.slot_mix_mut = Some(slot_mix_mut);
    h.match_reset = Some(match_reset);
    h.death = Some(death);
}
