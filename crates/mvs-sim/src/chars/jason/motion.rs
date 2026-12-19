//! Jason's speed clamps and his swings that keep moving through a hit (his UE5 moves' MvsClampMoveCommandNotify /
//! NotifyState and PreventHitpausePose_NotifyState).
//!
//! Deviation: the beta has neither. AnimNotify_JasonClamp is the clamp: at its start (and, as a window, each tick
//! while it is open) his horizontal speed is held within MaxX and his vertical speed within MaxY, on the axes it
//! names. AnimNotify_JasonNoHitPause is the hit pause pose's prevention: a hit he deals inside it does not pause him
//! (`combat::hit::dealt_hit_pause`); the one hit keeps its own pause.
//! Unverified: the export keeps the UE5 clamps' axes, not their limits (its vectors are empty); the limits are the
//! fork's (`tuning.rs`). The UE5 class's hit pause pose is taken to be the attacker's hit pause.

use crate::Real;
use crate::events::NotifyRef;
use crate::fighter::FighterId;
use crate::fighter::match_side::notify_props;
use crate::math::{max, min};
use crate::registry::props::{flag, num};
use crate::registry::{NotifyHandler, Registry, RegistryError};
use crate::world::World;

use super::state::{jason_mut, jason_of};

/// A limit's value for "this axis is not clamped".
const OPEN: Real = -1.0;

/// `v` held within `lim` either way (`OPEN`: as it is).
fn held(v: Real, lim: Real) -> Real {
    if lim < 0.0 { v } else { min(max(v, -lim), lim) }
}

/// His speed held within the limits now.
fn apply(w: &mut World, f: FighterId, lx: Real, ly: Real) {
    if w.fighter(f).life.dead != 0.0 || crate::fighter::in_hitstun(w, f) {
        return;
    }
    let b = &mut w.fighter_mut(f).body;
    b.vx = held(b.vx, lx);
    b.vy = held(b.vy, ly);
}

/// The notify's limits: each axis's Max when it names the axis, else open.
fn limits(w: &World, f: FighterId, n: NotifyRef) -> (Real, Real) {
    let p = notify_props(w, f, n);
    let lim = |axis: &str, k: &str| if flag(p, axis) { max(num(p, k).unwrap_or(0.0), 0.0) } else { OPEN };
    (lim("X", "MaxX"), lim("Y", "MaxY"))
}

fn clamp_begin(w: &mut World, f: FighterId, n: NotifyRef, _idx: i32) {
    let (lx, ly) = limits(w, f, n);
    apply(w, f, lx, ly);
    if let Some(s) = jason_mut(w, f) {
        s.clamp = true;
        s.clamp_x = lx;
        s.clamp_y = ly;
    }
}

fn clamp_end(w: &mut World, f: FighterId, _n: NotifyRef, _idx: i32) {
    if let Some(s) = jason_mut(w, f) {
        s.clamp = false;
    }
}

fn clamp_instant(w: &mut World, f: FighterId, n: NotifyRef) {
    let (lx, ly) = limits(w, f, n);
    apply(w, f, lx, ly);
}

fn no_pause_begin(w: &mut World, f: FighterId, _n: NotifyRef, _idx: i32) {
    if let Some(s) = jason_mut(w, f) {
        s.no_hit_pause = true;
    }
}

fn no_pause_end(w: &mut World, f: FighterId, _n: NotifyRef, _idx: i32) {
    if let Some(s) = jason_mut(w, f) {
        s.no_hit_pause = false;
    }
}

/// A hit `f` deals now does not pause him.
pub fn no_hit_pause(w: &World, f: FighterId) -> bool {
    jason_of(w, f).is_some_and(|s| s.no_hit_pause)
}

/// With a clamp window open: this tick's hold.
pub fn tick(w: &mut World, f: FighterId) {
    let Some((on, lx, ly)) = jason_of(w, f).map(|s| (s.clamp, s.clamp_x, s.clamp_y)) else { return };
    if on {
        apply(w, f, lx, ly);
    }
}

/// The respawn: no window carries over.
pub fn reset(w: &mut World, f: FighterId) {
    if let Some(s) = jason_mut(w, f) {
        s.clamp = false;
        s.no_hit_pause = false;
    }
}

pub fn register(r: &mut Registry) -> Result<(), RegistryError> {
    r.notifies.enter(
        "AnimNotify_JasonClamp_C",
        NotifyHandler {
            begin: Some(clamp_begin),
            end: Some(clamp_end),
            instant: Some(clamp_instant),
            ..NotifyHandler::default()
        },
    )?;
    r.notifies.enter(
        "AnimNotify_JasonNoHitPause_C",
        NotifyHandler { begin: Some(no_pause_begin), end: Some(no_pause_end), ..NotifyHandler::default() },
    )
}

/// How far inside the blast box Mist Step keeps him (his capsule clear of it).
// Deviation: the fork's guard: UE5's Mist Step has none in the export (its stage bounds are not the beta's).
const MIST_MARGIN: Real = 300.0;

/// Whether (x, actor y) is inside the blast box by Mist Step's margin.
pub fn inside_blast(w: &World, x: Real, y: Real) -> bool {
    let b = w.stage.blast;
    x >= b.left + MIST_MARGIN && x <= b.right - MIST_MARGIN && y >= b.bottom + MIST_MARGIN && y <= b.top - MIST_MARGIN
}

/// Mist Step (Mvs_Jason_Ground / Air_Special_F) never carries him past the margin: there he stops.
pub fn mist_guard(w: &mut World, f: FighterId) {
    let in_mist =
        crate::fighter::active_montage_name(w, f).is_some_and(|m| w.names.str(m).ends_with("_Special_F_Montage"));
    if !in_mist {
        return;
    }
    let (x, y) = (w.fighter(f).body.x, crate::fighter::actor_y(w, f));
    if inside_blast(w, x, y) {
        return;
    }
    let b = w.stage.blast;
    let tx = min(max(x, b.left + MIST_MARGIN), b.right - MIST_MARGIN);
    let ty = min(max(y, b.bottom + MIST_MARGIN), b.top - MIST_MARGIN);
    let body = &mut w.fighter_mut(f).body;
    body.vx = 0.0;
    body.vy = 0.0;
    crate::fighter::moves::teleport_move(w, f, tx, ty);
}
