//! Jason's ground travel windows: his moves' steps on the floor (the jab's, the stomp's, Mist Step's, No Escape's,
//! Down and Out's slash) and the Axe Slam's walk while it charges.
//!
//! Deviation: the beta has no Jason. UE5 moves him with MVSDistanceOverTimeMoveCommandNotifyState, a distance over a
//! window; the beta's MoveCommand is one impulse that the ground's braking eats (a jab's step covered about a
//! quarter of its distance), and a long one (Mist Step) slowed down while he was visible, which read as a slide. AnimNotify_JasonWalk is
//! that window instead: while it is open his tick sets his speed so that he is at Speed x the window's elapsed time
//! from where it began (the braking made up for), on the floor and out of hitstun; with Stop he halts at its end.
//! The window's time stands while he is in hit pause. A push takes two ticks to reach his speed, so his path runs
//! that far behind the window's (the push already queued is counted: no burst to catch up). Walking off a ledge
//! ends the window, his speed cut to his walk speed.

use crate::Real;
use crate::consts::DT;
use crate::events::NotifyRef;
use crate::fighter::FighterId;
use crate::fighter::match_side::notify_props;
use crate::fighter::moves::net_impulse;
use crate::math::{max, min};
use crate::registry::props::{flag, num};
use crate::registry::{NotifyHandler, Registry, RegistryError};
use crate::world::World;

use super::state::{jason_mut, jason_of};

/// The impulse's kind: a move command's (`add_move_cmd`).
const KIND: Real = 7.0;
const KIND_ID: i32 = 7;
/// The most a tick's speed may exceed the window's own, catching up on the braking (a wall stops the catch-up from
/// growing without end).
const CATCH_UP: Real = 3.0;

fn window_begin(w: &mut World, f: FighterId, n: NotifyRef, _idx: i32) {
    let p = notify_props(w, f, n);
    let speed = num(p, "Speed").unwrap_or(0.0);
    let stop = flag(p, "Stop");
    let (x, face) = (w.fighter(f).body.x, w.fighter(f).body.facing_dir);
    if let Some(s) = jason_mut(w, f) {
        s.walk = speed * face;
        s.walk_from = x;
        s.walk_t = 0.0;
        s.walk_stop = stop;
    }
}

fn window_end(w: &mut World, f: FighterId, _n: NotifyRef, _idx: i32) {
    let Some(stop) = jason_mut(w, f).map(|s| {
        s.walk = 0.0;
        s.walk_stop
    }) else {
        return;
    };
    let fi = w.fighter(f);
    if stop && fi.body.on_floor && !crate::fighter::in_hitstun(w, f) {
        // halt now: the window's last push and its speed both go (the braking would coast him on, a slide)
        let fi = w.fighter_mut(f);
        let ours = |im: &Option<crate::fighter::moves::Impulse>| im.as_ref().is_some_and(|i| i.kind == KIND_ID);
        if ours(&fi.moves.net) {
            fi.moves.net = None;
        }
        if ours(&fi.moves.impulse) {
            fi.moves.impulse = None;
        }
        fi.body.vx = 0.0;
    }
}

/// With a window open: this tick's speed toward where the window puts him.
pub fn tick(w: &mut World, f: FighterId) {
    let Some((v, from, t)) = jason_of(w, f).map(|s| (s.walk, s.walk_from, s.walk_t)) else { return };
    if v == 0.0 {
        return;
    }
    let fi = w.fighter(f);
    if fi.life.dead != 0.0 || crate::fighter::in_hitstun(w, f) {
        if let Some(s) = jason_mut(w, f) {
            s.walk = 0.0;
        }
        return;
    }
    // his hit pause holds the window as it holds his montage, and the push it spends there is forgiven: the path
    // goes on from where he stands (a catch-up after it would throw him past the foe)
    if fi.hit.hitpause > 0.0 {
        let x = fi.body.x;
        if let Some(s) = jason_mut(w, f) {
            s.walk_from = x - v * t;
        }
        return;
    }
    let (on_floor, x) = (fi.body.on_floor, fi.body.x);
    let t = t + DT;
    if let Some(s) = jason_mut(w, f) {
        s.walk_t = t;
    }
    if !on_floor {
        // off a ledge: the window is over, and he leaves at no more than his walk speed (the window's speed would
        // carry him across the stage and past the blast line)
        let top = crate::fighter::max_walk(w, f);
        if let Some(s) = jason_mut(w, f) {
            s.walk = 0.0;
        }
        let fi = w.fighter_mut(f);
        let ours = |im: &Option<crate::fighter::moves::Impulse>| im.as_ref().is_some_and(|i| i.kind == KIND_ID);
        if ours(&fi.moves.net) {
            fi.moves.net = None;
        }
        if ours(&fi.moves.impulse) {
            fi.moves.impulse = None;
        }
        fi.body.vx = min(max(fi.body.vx, -top), top);
        return;
    }
    // the push already on its way (a net impulse reaches his speed a tick later): where it puts him next tick
    let fi = w.fighter(f);
    let queued = fi.moves.impulse.as_ref().filter(|i| i.kind == KIND_ID).map_or(0.0, |i| i.vx);
    let want = (from + v * t - (x + queued * DT)) / DT;
    // forward only, and no faster than the catch-up allows
    let (lo, hi) = if v > 0.0 { (0.0, v * CATCH_UP) } else { (v * CATCH_UP, 0.0) };
    let vx = min(max(want, lo), hi);
    net_impulse(w, f, vx, 0.0, true, false, KIND, false, 0.0);
}

/// The window closed where he stands (a teleport out of it): no more push, the queued one dropped.
pub fn cancel(w: &mut World, f: FighterId) {
    if let Some(s) = jason_mut(w, f) {
        s.walk = 0.0;
    }
    let fi = w.fighter_mut(f);
    let ours = |im: &Option<crate::fighter::moves::Impulse>| im.as_ref().is_some_and(|i| i.kind == KIND_ID);
    if ours(&fi.moves.net) {
        fi.moves.net = None;
    }
    if ours(&fi.moves.impulse) {
        fi.moves.impulse = None;
    }
}

/// The respawn: no window carries over.
pub fn reset(w: &mut World, f: FighterId) {
    if let Some(s) = jason_mut(w, f) {
        s.walk = 0.0;
        s.walk_t = 0.0;
        s.walk_stop = false;
    }
}

pub fn register(r: &mut Registry) -> Result<(), RegistryError> {
    r.notifies.enter(
        "AnimNotify_JasonWalk_C",
        NotifyHandler { begin: Some(window_begin), end: Some(window_end), ..NotifyHandler::default() },
    )
}
