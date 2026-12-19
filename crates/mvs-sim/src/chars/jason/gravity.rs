//! Jason's gravity windows (his UE5 moves' MvsGravityMoveCommandNotifyState).
//!
//! Deviation: the beta's AnimNotify_SetGravity has no conditions; UE5's windows may hold only while he falls
//! (Condition_IsVelocityDownward, retested). AnimNotify_JasonGravity is that window: Scale is a share of his normal
//! gravity, applied each tick while it is open (with Falling, only while he is not rising); its end gives the normal
//! gravity back unless another window holds it. Sink (0 or above) is the fastest he falls in it, and with Still he
//! hangs where he is.

use crate::Real;
use crate::consts::GRAVITY_SCALE;
use crate::events::NotifyRef;
use crate::fighter::FighterId;
use crate::fighter::match_side::notify_props;
use crate::registry::props::{flag, num};
use crate::registry::{NotifyHandler, Registry, RegistryError};
use crate::world::World;

use super::state::{jason_mut, jason_of};

fn window_begin(w: &mut World, f: FighterId, n: NotifyRef, _idx: i32) {
    let p = notify_props(w, f, n);
    let scale = num(p, "Scale").unwrap_or(1.0);
    let falling = flag(p, "Falling");
    let sink = num(p, "Sink").unwrap_or(-1.0);
    let still = flag(p, "Still");
    if let Some(s) = jason_mut(w, f) {
        s.gravity = crate::math::max(scale, 1e-3); // (0 is the closed window)
        s.gravity_falling = falling;
        s.gravity_sink = sink;
        s.gravity_still = still;
        s.gravity_window = n.index;
    }
    tick(w, f);
}

fn window_end(w: &mut World, f: FighterId, n: NotifyRef, _idx: i32) {
    if let Some(s) = jason_mut(w, f) {
        if s.gravity_window != n.index {
            return; // the next window opened as this one closed
        }
        s.gravity = 0.0;
    }
    let m = &mut w.fighter_mut(f).moves;
    if m.gravity_mod_count == 0 {
        m.net_gravity = Some(GRAVITY_SCALE);
    }
}

/// With a window open: this tick's gravity.
pub fn tick(w: &mut World, f: FighterId) {
    let Some((scale, falling, sink, still)) =
        jason_of(w, f).map(|s| (s.gravity, s.gravity_falling, s.gravity_sink, s.gravity_still))
    else {
        return;
    };
    if scale == 0.0 {
        return;
    }
    let fi = w.fighter(f);
    if fi.life.dead != 0.0 || fi.body.on_floor || fi.moves.gravity_mod_count > 0 {
        return;
    }
    let g: Real = if !falling || fi.body.vy <= 0.0 { scale } else { 1.0 };
    let stunned = crate::fighter::in_hitstun(w, f);
    let fi = w.fighter_mut(f);
    fi.moves.net_gravity = Some(GRAVITY_SCALE * g);
    if stunned {
        return;
    }
    if still {
        fi.body.vx = 0.0;
        fi.body.vy = 0.0;
    } else if sink >= 0.0 {
        fi.body.vy = crate::math::max(fi.body.vy, -sink);
    }
}

/// The respawn: no window carries over.
pub fn reset(w: &mut World, f: FighterId) {
    if let Some(s) = jason_mut(w, f) {
        s.gravity = 0.0;
        s.gravity_falling = false;
    }
}

pub fn register(r: &mut Registry) -> Result<(), RegistryError> {
    r.notifies.enter(
        "AnimNotify_JasonGravity_C",
        NotifyHandler { begin: Some(window_begin), end: Some(window_end), ..NotifyHandler::default() },
    )
}
