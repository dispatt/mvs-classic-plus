//! The fork's Jason: his melee hits meet the enemy on the play plane, depth left out.
//!
//! The game's overlap test is 3D (the hit shapes and the hurt shapes keep their depth). His UE5 swings carry the axe
//! and the machete in front of and behind his body, so a hit shape the Lab's shape view (flat) shows over the enemy
//! often passed 50 to 190 in depth from every hurt shape, and nothing landed.
// Deviation: the fork's (the eighth fix list's); the beta's fighters keep the 3D test. Only his melee shapes against
// fighters are flattened; his projectiles, items and the other actors keep theirs.

use crate::combat::boxes::WorldSphere;
use crate::fighter::FighterId;
use crate::world::World;

/// Whether `att`'s melee hits are tested flat: Jason's.
pub fn flat_hits(w: &World, att: FighterId) -> bool {
    super::state::jason_of(w, att).is_some()
}

/// The victim's hurt shapes in its pose `vp`, moved onto the play plane (depth 0). A pose given as points (its
/// hitboxes off) keeps its depth.
pub fn flatten_victim(w: &World, vic: FighterId, vp: &mut [f32]) {
    if w.fighter(vic).hooks.char.normal_hitboxes_off.is_some_and(|h| h(w, vic)) {
        return;
    }
    let ch = w.fighter(vic).ch;
    let (Some(s), Some(d)) = (w.fixed.samplers.get(&ch), w.data.chars.get(w.names.str(ch))) else { return };
    for &k in &s.hurt {
        let o = s.offsets[k as usize] as usize;
        let capsule = d.boxes.shapes.get(k as usize).is_some_and(|sh| sh.capsule);
        // (a point's depth; a capsule's two ends)
        for end in 0..if capsule { 2 } else { 1 } {
            if let Some(v) = vp.get_mut(o + 2 + 3 * end) {
                *v = 0.0;
            }
        }
    }
}

/// Hit shapes moved onto the play plane (a shape extruded along the depth stays as it is).
pub fn flatten_spheres(sp: &mut [WorldSphere]) {
    for s in sp {
        if s.z.is_some() {
            s.z = Some(0.0);
        }
        if let Some(g) = s.seg.as_mut() {
            g[2] = 0.0;
        }
    }
}
