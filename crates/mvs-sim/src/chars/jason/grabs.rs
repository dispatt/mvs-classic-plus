//! Jason's grabs: Fear the 13th's third hit, No Escape and The Slasher.
//!
//! Deviation: the beta has no Jason; his UE5 grabs are puppets (MvsNotifyPuppetStart / Stop on a SyncJoint), which
//! the beta does not have. They are the beta's holds here: the grab's hit puts a `Buff_HeldByEnemy` copy on the
//! enemy (`Buff_Jason_Held_C` at his left wrist, `Buff_Jason_HeldAxe_C` at the axe head, `Buff_Jason_Bagged_C` in
//! the sleeping bag; the importer makes their defaults from the beta's Buff_HeldByEnemy_C, with CanGetKnockedOut off
//! so his stabs do not free the victim), and the move's section jump follows the hit. Deviation: the held victim is
//! out of his hit boxes' reach (`spares`); the move's later hits are AnimNotify_JasonHeldHit on it, the one at the
//! puppet's stop (the throw) letting it go first (AnimNotify_JasonRelease, a release with no hit). A hit that stuns
//! him still frees the victim (`combat::holds::holder_interrupted`), as does the hold's own time.
//!
//! Sweet Dreams' bag: while it holds someone (JasonBagHoldingCondition) his drag loop branches to the swing (an
//! attack) and the throw (a special); AnimNotify_JasonHeldHit (Mvs_Jason_DamagePuppetsAnimNotify) hits the occupant,
//! the throw's letting it go first. The swing and the throw hold the occupant in (Mvs_Jason_BlockStruggle_AnimNotify:
//! the bag's escape timer and mashing stop; Deviation: UE5 blocks it in the throw alone, the fork in the swing too).
//! Deviation: the UE5 throw spawns the bag (Mvs_Jason_SleepingBag_Projectile) with the victim inside, launched by a
//! knockback command whose strength grows with the victim's damage, and lets the victim out into a tumble when that
//! launch ends or the bag meets terrain. Here the throw's hit launches the victim (its knockback grows with its
//! damage) and the victim stays the bag (drawn so, out of the fight) for a share of that launch's hitstun: from
//! BagOpenMin at no damage to BagOpenMax at BagOpenDamage and above (about four fifths of the arc), or until it lands
//! or meets a wall or a ceiling (its occupant bounces off one). While it flies it is a hitbox (UE5's Hitbox1 /
//! Hitbox2): each other enemy within BagFlightRadius of it takes its FlightHit once. The drag's slow
//! (Mvs_Jason_Buff_DragSlow) is the importer's Buff_Jason_DragSlow_C, a walk speed multiplier.
//! Deviation: UE5's drag loop branches with no input: to Jason_SleepingBag_Drag_Turn when his facing changes
//! (Condition_FacingChanged), to Jason_SleepingBag_Idle_Exit when the bag is empty (NOT IsSleepingBagHolding). The
//! beta's branch windows wait for an input, so his tick plays them.

use crate::combat::BuffClass;
use crate::combat::holds::{HoldHit, end_hold_buff};
use crate::events::NotifyRef;
use crate::fighter::anim::stop_anim_montage;
use crate::fighter::match_side::notify_props;
use crate::fighter::{FighterId, active_montage_name, actor_y};
use crate::name;
use crate::names::Name;
use crate::registry::props::{flag, obj};
use crate::registry::{Condition, NotifyHandler, Registry, RegistryError};
use crate::world::World;

use super::state::{jason_mut, jason_of};

/// The bag's hold.
const BAG: Name = name!("Buff_Jason_Bagged_C");

/// The montages the drag loops in (Sweet Dreams, the turn, the swing).
const DRAG: [Name; 3] = [
    name!("Mvs_Jason_Ground_Special_D_Montage"),
    name!("Jason_SleepingBag_Drag_Turn_Montage"),
    name!("Mvs_Jason_Ground_Special_SB_Swing_Montage"),
];
/// The drag's turn, and the montage he puts the empty bag away in.
const DRAG_TURN: Name = name!("Jason_SleepingBag_Drag_Turn_Montage");
const DRAG_EXIT: Name = name!("Jason_SleepingBag_Idle_Exit_Montage");
/// Where Sweet Dreams' drag loop starts in its montage (its Drag section, where the turn and exit branch window
/// opens): the bag's data's `DragLoopStart`, which his package gives (none: the loop is never reached).
fn drag_loop(w: &World, f: FighterId) -> f64 {
    crate::fighter::common::buff_def(w, crate::actors::ActorRef::Fighter(f), BAG)
        .and_then(|p| p.get("DragLoopStart"))
        .and_then(mvs_data::value::Value::as_f64)
        .unwrap_or(f64::INFINITY)
}

/// His holds' classes.
pub const HOLDS: [Name; 3] = [name!("Buff_Jason_Held_C"), name!("Buff_Jason_HeldAxe_C"), name!("Buff_Jason_Bagged_C")];

/// The fighters `f` holds in one of his holds.
pub fn held_by(w: &World, f: FighterId) -> Vec<FighterId> {
    held_in(w, f, &HOLDS)
}

/// The fighters in his sleeping bag.
pub fn bagged(w: &World, f: FighterId) -> Vec<FighterId> {
    held_in(w, f, &[BAG])
}

/// `v` is in a sleeping bag (its hold is on, or a thrown bag carries it): the view draws the bag's filled mesh, not
/// the fighter.
pub fn in_bag(w: &World, v: FighterId) -> bool {
    crate::combat::buffs::buff_of(w, v, BAG).is_some() || thrown_by(w, v).is_some()
}

/// The Jason whose thrown bag carries `v`.
pub fn thrown_by(w: &World, v: FighterId) -> Option<FighterId> {
    crate::world::pawns::match_fighters(w)
        .into_iter()
        .find(|&j| jason_of(w, j).is_some_and(|s| s.bag_thrown == Some(v)))
}

/// The montages in which the bag holds its occupant in (no escape).
const BLOCK_STRUGGLE: [Name; 2] =
    [name!("Mvs_Jason_Ground_Special_SB_Swing_Montage"), name!("Mvs_Jason_Ground_Special_SB_Throw_Montage")];

fn held_in(w: &World, f: FighterId, holds: &[Name]) -> Vec<FighterId> {
    w.fighter(f)
        .holds
        .hold_victims
        .iter()
        .copied()
        .filter(|&v| {
            w.fighter(v)
                .holds
                .hold
                .as_ref()
                .is_some_and(|h| h.by == f && matches!(h.cls, BuffClass::Data(c) if holds.contains(&c)))
        })
        .collect()
}

/// His one-victim holds: the hand's and the axe's (the bag's takes everyone it covers).
const ONE_VICTIM: [Name; 2] = [name!("Buff_Jason_Held_C"), name!("Buff_Jason_HeldAxe_C")];

/// A grab's hold `cls` that `src` puts on no one more: he holds someone in a hand or axe hold already. The other
/// enemies the grab's hit reaches take its damage, hitstun and small knockback alone.
/// Deviation: the fork's; UE5's puppet starts on each fighter the grab's hitbox reaches.
pub fn spare_hold(w: &World, src: FighterId, cls: Name) -> bool {
    ONE_VICTIM.contains(&cls) && !held_in(w, src, &ONE_VICTIM).is_empty()
}

/// `vic` is in one of `att`'s holds: his hit boxes pass over it (the move's held hits deal to it).
pub fn spares(w: &World, att: FighterId, vic: FighterId) -> bool {
    w.fighter(vic)
        .holds
        .hold
        .as_ref()
        .is_some_and(|h| h.by == att && matches!(h.cls, BuffClass::Data(c) if HOLDS.contains(&c)))
}

/// The lowest an axe's victim is held and let go (its actor's height): standing on the floor he stands on. None for
/// any other hold.
/// Deviation: the fork's; the slam buries the axe's head in the floor, and a victim under it is let go beside him
/// (`combat::holds::release_check`'s sweep stops at the floor on its way).
pub fn axe_floor(w: &World, cls: BuffClass, by: FighterId, vic: FighterId) -> Option<crate::Real> {
    if cls != BuffClass::Data(ONE_VICTIM[1]) {
        return None;
    }
    let feet = actor_y(w, by) - crate::fighter::capsule_half(w, by);
    Some(feet + crate::fighter::capsule_half(w, vic) + FLOOR_GAP)
}

/// The gap under a victim held at the floor.
const FLOOR_GAP: crate::Real = 2.0;

/// AnimNotify_JasonRelease begin: every one of his holds ends.
fn release_begin(w: &mut World, f: FighterId, _n: NotifyRef, _idx: i32) {
    for v in held_by(w, f) {
        let_go(w, f, v);
    }
}

/// The hold on `v` ends, and his open hit boxes count it hit already (a throw's hit is its held hit).
fn let_go(w: &mut World, f: FighterId, v: FighterId) {
    let id = w.fighter(v).id;
    let keys: Vec<i32> = w.fighter(f).montages.active_hits.keys().copied().collect();
    for k in keys {
        crate::combat::phases::hit_set_add(w, f, k, id);
    }
    end_hold_buff(w, v);
}

/// JasonBagHoldingCondition (Mvs_Condition_Jason_IsSleepingBagHolding).
fn bag_holding(w: &mut World, f: FighterId) -> bool {
    !bagged(w, f).is_empty()
}

/// AnimNotify_JasonHeldHit begin: its Hit on each of his held victims (the bag's occupant, the grabbed), dealt after
/// the frame's ticks (`combat::holds`' `hold_hits`), with Release the hold ended first.
fn held_hit_begin(w: &mut World, f: FighterId, n: NotifyRef, _idx: i32) {
    let p = notify_props(w, f, n);
    let (hit, release) = (obj(p, "Hit").cloned().unwrap_or_default(), flag(p, "Release"));
    for v in held_by(w, f) {
        let thrown = release && in_bag(w, v);
        if release {
            let_go(w, f, v);
        }
        let bounce = w.fighter(v).hit.prev_bounce_time;
        if thrown && let Some(s) = jason_mut(w, f) {
            // the bag flies on with the victim inside (`thrown_tick`)
            s.bag_thrown = Some(v);
            s.bag_total = 0.0;
            s.bag_age = 0.0;
            s.bag_hits = 0;
            s.bag_air = false;
            s.bag_bounce = bounce;
        }
        w.fighter_mut(f).holds.hold_hits.push(HoldHit { vic: v, p: hit.clone() });
    }
}

/// The occupant cannot get out in the swing or the throw: the hold's time and the struggle stand still.
fn block_struggle(w: &mut World, f: FighterId) {
    if active_montage_name(w, f).is_none_or(|m| !BLOCK_STRUGGLE.contains(&m)) {
        return;
    }
    for v in bagged(w, f) {
        let x = w.fighter_mut(v);
        if x.buffs.buff_stun_age > 0.0 {
            x.buffs.buff_stun_age -= 1.0;
        }
        if let Some(s) = &mut x.buffs.struggle {
            s.count = 0.0;
        }
        for b in x.buffs.buffs.iter_mut().filter(|b| b.cls == BAG && b.frames > 0.0) {
            b.frames += 1.0;
        }
    }
}

/// The thrown bag: its occupant gets out at its share of the launch's hitstun, on landing, out of the stun.
fn thrown_tick(w: &mut World, f: FighterId) {
    let Some(v) = jason_of(w, f).and_then(|s| s.bag_thrown) else { return };
    let (lo, hi, at) = (
        super::undying::def_num(w, f, BAG, "BagOpenMin", 0.15),
        super::undying::def_num(w, f, BAG, "BagOpenMax", 0.8),
        super::undying::def_num(w, f, BAG, "BagOpenDamage", 110.0),
    );
    let x = w.fighter(v);
    let (stun, dead, floor, dmg) = (x.hit.hitstun, x.life.dead != 0.0, x.body.on_floor, x.stats.damage);
    let bounced = x.hit.prev_bounce_time;
    let Some(s) = jason_mut(w, f) else { return };
    s.bag_age += crate::consts::DT;
    if s.bag_total == 0.0 && stun > 0.0 {
        // the launch has landed: its whole stun (frames), from now
        s.bag_total = stun * crate::consts::DT;
        s.bag_age = 0.0;
    }
    s.bag_air |= !floor;
    let share = lo + (hi - lo) * crate::math::min(crate::math::max(dmg / at, 0.0), 1.0);
    let open = dead
        // the launch's time gone (its hitstun counts down out of the hitpause only)
        || (s.bag_total > 0.0 && (stun <= 0.0 || s.bag_total - stun * crate::consts::DT >= s.bag_total * share))
        || (s.bag_air && floor)
        // a wall or a ceiling (UE5's bag meets terrain): its occupant bounced off it
        || bounced != s.bag_bounce
        || (s.bag_total == 0.0 && s.bag_age > 0.5);
    if open {
        s.bag_thrown = None;
        return;
    }
    bag_hits(w, f, v);
}

/// The flying bag's hits on the other enemies near it.
fn bag_hits(w: &mut World, f: FighterId, v: FighterId) {
    let radius = super::undying::def_num(w, f, BAG, "BagFlightRadius", 150.0);
    let Some(hit) = crate::fighter::common::buff_def(w, crate::actors::ActorRef::Fighter(f), BAG)
        .and_then(|p| obj(p, "FlightHit"))
        .cloned()
    else {
        return;
    };
    let (bx, by, team) = (w.fighter(v).body.x, actor_y(w, v), w.fighter(f).team.team);
    let mask = jason_of(w, f).map_or(0, |s| s.bag_hits);
    for o in crate::world::pawns::match_fighters(w) {
        let x = w.fighter(o);
        let bit = 1_i32 << x.id.clamp(0, 30);
        if o == v || o == f || x.life.dead != 0.0 || x.team.team == team || mask & bit != 0 {
            continue;
        }
        let reach = radius + crate::fighter::cap_radius(w, o);
        if crate::math::ue::size2d([x.body.x - bx, actor_y(w, o) - by]) > reach {
            continue;
        }
        if let Some(s) = jason_mut(w, f) {
            s.bag_hits |= bit;
        }
        w.fighter_mut(f).holds.hold_hits.push(HoldHit { vic: o, p: hit.clone() });
    }
}

/// The montages each hold goes on in: out of them (a cancel on the grab's hit frame, a move after it) the victim is let
/// go.
const HOLD_MONTAGES: [(Name, &[Name]); 3] = [
    (
        name!("Buff_Jason_Held_C"),
        &[name!("Mvs_Jason_Ground_Attack_F3_Montage"), name!("Mvs_Jason_Air_Special_N_Montage")],
    ),
    (name!("Buff_Jason_HeldAxe_C"), &[name!("Mvs_Jason_Ground_Special_U_Montage")]),
    (
        BAG,
        &[
            name!("Mvs_Jason_Ground_Special_D_Montage"),
            DRAG_TURN,
            name!("Mvs_Jason_Ground_Special_SB_Swing_Montage"),
            name!("Mvs_Jason_Ground_Special_SB_Throw_Montage"),
        ],
    ),
];

/// His tick: a hold whose move is no longer playing ends; the bag's occupant got out (struggle, time, a hit on him)
/// during the drag: the drag ends.
pub fn tick(w: &mut World, f: FighterId) {
    let m = active_montage_name(w, f);
    for (cls, montages) in HOLD_MONTAGES {
        if m.is_none_or(|m| !montages.contains(&m)) {
            for v in held_in(w, f, &[cls]) {
                end_hold_buff(w, v);
            }
        }
    }
    block_struggle(w, f);
    thrown_tick(w, f);
    let full = !bagged(w, f).is_empty();
    let Some(s) = jason_mut(w, f) else { return };
    let was = s.bagging;
    s.bagging = full;
    let in_drag = m.is_some_and(|m| DRAG.contains(&m));
    // the catch's hit jumped to the drag loop with no one in the bag (a raged Jason refuses the hold:
    // `undying::refuses_hold`). Deviation: the fork's.
    let start = drag_loop(w, f);
    let empty_loop =
        w.fighter(f).montages.montage.as_ref().is_some_and(|x| x.montage.name == DRAG[0] && x.pos >= start);
    if !full && in_drag && (was || empty_loop) {
        // the occupant got out (struggle, time, a hit on him), or never got in: he puts the empty bag away
        if w.fighter(f).body.on_floor {
            play(w, f, DRAG_EXIT);
        } else {
            stop_anim_montage(w, f);
        }
        return;
    }
    drag_turn(w, f, full);
}

/// The drag's turn: in the drag loop (Sweet Dreams' Drag section, the turn itself) with someone in the bag, his
/// facing changed since the last tick: the turn plays from its start.
fn drag_turn(w: &mut World, f: FighterId, full: bool) {
    let face = w.fighter(f).body.facing_dir;
    let start = drag_loop(w, f);
    let looping = w.fighter(f).montages.montage.as_ref().is_some_and(|x| {
        let n = x.montage.name;
        n == DRAG_TURN || (n == DRAG[0] && x.pos >= start)
    });
    let Some(s) = jason_mut(w, f) else { return };
    let turned = s.drag_face != 0.0 && s.drag_face != face;
    s.drag_face = face;
    if full && looping && turned && w.fighter(f).body.on_floor {
        play(w, f, DRAG_TURN);
    }
}

/// `m` played as a branch's move.
fn play(w: &mut World, f: FighterId, m: Name) {
    crate::fighter::control::attack_begin(w, f, true);
    crate::fighter::anim::start_montage(w, f, m, &mvs_anim::montage::PROXY_BRANCH_ATTACK, None);
}

pub fn register(r: &mut Registry) -> Result<(), RegistryError> {
    r.conditions.enter("JasonBagHoldingCondition_C", Condition::Fn(bag_holding))?;
    r.notifies.enter(
        "AnimNotify_JasonHeldHit_C",
        NotifyHandler {
            begin: Some(held_hit_begin),
            instant: Some(|w, f, n| held_hit_begin(w, f, n, 0)),
            ..NotifyHandler::default()
        },
    )?;
    r.notifies.enter(
        "AnimNotify_JasonRelease_C",
        NotifyHandler {
            begin: Some(release_begin),
            instant: Some(|w, f, n| release_begin(w, f, n, 0)),
            ..NotifyHandler::default()
        },
    )?;
    Ok(())
}
