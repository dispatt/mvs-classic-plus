//! Jason's signature perks.
//!
//! Deviation: the beta has no Jason, and the UE5 export keeps none of these buffs' graphs (their functions are empty
//! in it), so the perks are built from their descriptions on the beta's own parts, their numbers authored in the
//! importer's `tuning.rs` and read from the classes' data:
//! - Monstrous Sidestep (`Buff_Jason_MonstrousSidestep_C`): Mist Step's Mvs_JasonBehindYou window
//!   (AnimNotify_JasonBehindYou) puts him behind the nearest enemy in front of him within Reach (and Height up or
//!   down), Gap past its capsule, turned to face it; the rest of the step's move (its commands and its ground walk
//!   window) and its strike are dropped. He stands on the enemy's floor, or falls when the enemy is in the air. An enemy whose spot
//!   behind is outside the blast box's margin (`motion::inside_blast`) is passed over.
//! - Resurrectionist (`Buff_Jason_Resurrectionist_C`): the first ring-out of Jason or a teammate (once in each of
//!   Jason's lives: his respawn gives the save back; Deviation: the fork's) is a pull back toward the stage's middle
//!   instead (the rescue pull of Buff_OnExitedArenaTeleportToAlly,
//!   `combat::holds::pull_start`), then `Buff_Jason_ResurrectionistActivated_C` on the saved fighter: when its time
//!   runs out it is rung out where it is (`world::blast::check_blast`). A knock-out in the window ends the buff with
//!   the fighter's other ones. While it lasts the fighter's HUD state (Mvs_Buff_Jason_ResurrectionistActivated's
//!   AddStateForPlayer: 'Resurrectionist', type 1, display 2, the window as its timer, MI_State_SameAtk) drains over
//!   its head, popping the window's PopText. Deviation: UE5's "Pop Text" has no value in the export; the importer
//!   gives the perk's DisplayName.
//!
//!   Mvs_Jason_Resurrectionist_Actor's look: its Activate VFX and his fog's entering sound where the fighter
//!   vanishes (the Unrevealable tag hides it on its way, `super::hidden`), the VFX and his fog's appearing sound
//!   where it comes out. The window's end (Activate, then PlayerDied) is a knock-out where the fighter stands, under the VFX: it vanishes, with no ring-out burst
//!   (`world::blast::check_blast`). Deviation: the VFX's template is not in the export: the window's data names
//!   Mist Step's (its fog going, its burst coming out) and the sounds as the importer resolves them.

use crate::Real;
use crate::combat::BuffClass;
use crate::combat::BuffRef;
use crate::combat::buffs::{buff_of, spawn_buff};
use crate::combat::holds::{pull_launch, pull_start, pull_time};
use crate::events::{NotifyRef, UiStateOp, UiStateParams};
use crate::fighter::anim::montages::{hit_boxes_off_tags, hit_tags_of};
use crate::fighter::common::{buff_def, sound_at_for};
use crate::fighter::moves::{complete_remove_move, teleport_move};
use crate::fighter::{FighterId, actor_y, cap_radius, capsule_half, set_facing, set_grounded};
use crate::math::ue::size2d;
use crate::name;
use crate::names::Name;
use crate::registry::entries::{BuffEntry, BuffHooks};
use crate::registry::props::name_of;
use crate::registry::{NotifyHandler, Registry, RegistryError};
use crate::world::World;
use crate::world::pawns::match_fighters;

use super::state::{jason_mut, jason_of};
use super::undying::def_num;

/// The saved fighter's window buff, and the name its pull ends under (`combat::holds::pull_end`).
pub const RESURRECTED: Name = name!("Buff_Jason_ResurrectionistActivated_C");

fn has_sidestep(w: &World, f: FighterId) -> bool {
    buff_of(w, f, name!("Buff_Jason_MonstrousSidestep_C")).is_some()
}

/// AnimNotify_JasonBehindYou begin: with Monstrous Sidestep, behind the nearest enemy in front.
fn behind_you_begin(w: &mut World, f: FighterId, _n: NotifyRef, _idx: i32) {
    if jason_of(w, f).is_none() || !has_sidestep(w, f) {
        return;
    }
    let cls = name!("Buff_Jason_MonstrousSidestep_C");
    let reach = def_num(w, f, cls, "Reach", 3000.0);
    let height = def_num(w, f, cls, "Height", 900.0);
    let gap = def_num(w, f, cls, "Gap", 60.0);
    // the fork's (the eighth fix list's): the farthest he lands from where he starts
    let max = def_num(w, f, cls, "MaxTravel", reach + 1000.0);
    let (face, x, y, team) = (w.fighter(f).body.facing_dir, w.fighter(f).body.x, actor_y(w, f), w.fighter(f).team.team);
    let mut best: Option<(Real, FighterId, Real, Real)> = None;
    for o in match_fighters(w) {
        let of = w.fighter(o);
        if o == f || of.life.dead != 0.0 || of.team.team == team || of.moves.pull.is_some() {
            continue;
        }
        let ahead = (of.body.x - x) * face;
        let dy = actor_y(w, o) - y;
        if ahead <= 0.0 || ahead > reach || dy.abs() > height {
            continue;
        }
        // behind it, feet level with its feet: a spot past the blast box's margin is no way out
        let tx = of.body.x + face * (cap_radius(w, o) + cap_radius(w, f) + gap);
        let ty = actor_y(w, o) - capsule_half(w, o) + capsule_half(w, f);
        if (tx - x).abs() > max || !super::motion::inside_blast(w, tx, ty) {
            continue;
        }
        let d = size2d([ahead, dy]);
        if best.is_none_or(|(b, ..)| d < b) {
            best = Some((d, o, tx, ty));
        }
    }
    let Some((_, o, tx, ty)) = best else { return };
    let (floor, base) = (w.fighter(o).body.on_floor, w.fighter(o).platforms.base);
    // the step's move ends here: he comes out of the mist behind the enemy
    let cmds: Vec<i32> = w.fighter(f).moves.move_cmds.iter().map(|c| c.idx).collect();
    for idx in cmds {
        complete_remove_move(w, f, idx);
    }
    super::walk::cancel(w, f);
    // Deviation: the fork's; the step's strike ends with it, so nobody is hit where he comes out
    let open: Vec<String> = w.fighter(f).montages.active_hits.values().flat_map(|h| hit_tags_of(w, f, h)).collect();
    let open: Vec<&str> = open.iter().map(String::as_str).collect();
    hit_boxes_off_tags(w, f, &open, None, false);
    let b = &mut w.fighter_mut(f).body;
    b.vx = 0.0;
    b.vy = 0.0;
    teleport_move(w, f, tx, ty);
    // Deviation: the beta has no such teleport; he takes the enemy's footing (a grounded flag kept from his own
    // floor held him standing in the air behind a jumping enemy)
    set_grounded(w, f, floor);
    w.fighter_mut(f).platforms.base = if floor { base } else { None };
    set_facing(w, f, -face);
}

/// Resurrectionist's begin on its owner: the team's save is there from now on.
fn resurrectionist_begin(w: &mut World, f: FighterId, _b: BuffRef, _from: Option<FighterId>, _dur: Option<Real>) {
    if let Some(s) = jason_mut(w, f) {
        s.resurrectionist = true;
    }
}

/// The Jason of `f`'s team whose save is unspent.
fn saver(w: &World, f: FighterId) -> Option<FighterId> {
    let team = w.fighter(f).team.team;
    match_fighters(w).into_iter().find(|&o| {
        w.fighter(o).team.team == team && jason_of(w, o).is_some_and(|s| s.resurrectionist && !s.resurrect_used)
    })
}

/// Where the save pulls to: the blast box's middle across, the respawn points' mean height (above the stage).
fn stage_middle(w: &World) -> (Real, Real) {
    let b = w.stage.blast;
    let x = (b.left + b.right) / 2.0;
    let n = w.stage.respawns.len();
    if n == 0 {
        return (x, (b.bottom + b.top) / 2.0);
    }
    let sum: Real = w.stage.respawns.iter().map(|p| p.y).sum();
    (x, sum / crate::real(i32::try_from(n).unwrap_or(1)))
}

/// `check_blast`'s ring-out of `f`, taken over by a Resurrectionist save when its team has one: true when saved.
/// Whether `resurrect` would save `f` from a ring-out now (its team has an unspent save).
pub fn would_save(w: &World, f: FighterId) -> bool {
    w.mode.is_none() && !w.fighter(f).life.is_minion && buff_of(w, f, RESURRECTED).is_none() && saver(w, f).is_some()
}

pub fn resurrect(w: &mut World, f: FighterId) -> bool {
    if !would_save(w, f) {
        return false;
    }
    let Some(j) = saver(w, f) else { return false };
    if let Some(s) = jason_mut(w, j) {
        s.resurrect_used = true;
    }
    let cap = def_num(w, j, RESURRECTED, "PullTime", 0.6);
    let (dx, dy) = stage_middle(w);
    let (px, py) = (w.fighter(f).body.x, actor_y(w, f));
    let t = pull_time(size2d([dx - px, dy - py]), cap, 1.0);
    w.fighter_mut(f).life.blast_listed = false;
    look(w, f, j, "VanishFx", "VanishSound");
    pull_start(w, f, dx, dy, t, RESURRECTED, -1);
    true
}

/// The Jason of `f`'s team (the window's data is his), else `f`.
fn team_jason(w: &World, f: FighterId) -> FighterId {
    let team = w.fighter(f).team.team;
    match_fighters(w).into_iter().find(|&o| w.fighter(o).team.team == team && jason_of(w, o).is_some()).unwrap_or(f)
}

/// A name of the window's data (Name::NONE when it has none).
fn data_name(w: &World, j: FighterId, k: &str) -> Name {
    buff_def(w, crate::actors::ActorRef::Fighter(j), RESURRECTED).and_then(|p| name_of(w, p, k)).unwrap_or(Name::NONE)
}

/// The data's effect `fx` and sound `sound` where `f` stands (`j`: the Jason whose data it is).
fn look(w: &mut World, f: FighterId, j: FighterId, fx: &str, sound: &str) {
    let (x, y) = (w.fighter(f).body.x, actor_y(w, f));
    let vfx = data_name(w, j, fx);
    if vfx != Name::NONE {
        // (no fighter: the effect stays where it was spawned, drawn whoever is hidden)
        w.events.push(crate::events::Event::ItemFx { cls: RESURRECTED, item: -1, fighter: -1, vfx, x, y, scale: 1.0 });
    }
    let ev = data_name(w, j, sound);
    if ev != Name::NONE {
        sound_at_for(w, Some(f), ev, x, y);
    }
}

/// The window's end, ahead of its knock-out (`world::blast::check_blast`): the fighter vanishes where it stands.
pub fn vanish(w: &mut World, f: FighterId) {
    let j = team_jason(w, f);
    look(w, f, j, "VanishFx", "VanishSound");
}

/// The save's pull is over (`combat::holds::pull_end`): the rescue's end (montage stopped, a small lift), then the
/// window.
pub fn pull_end(w: &mut World, f: FighterId) {
    pull_launch(w, f);
    let owner = team_jason(w, f);
    look(w, f, owner, "AppearFx", "AppearSound");
    let dur = def_num(w, owner, RESURRECTED, "BuffDuration", 4.0);
    spawn_buff(w, f, RESURRECTED, dur, None, Some(owner), false, None);
}

/// The window's HUD state's id.
const UI_ID: Name = name!("Resurrectionist");

/// The window's begin: its HUD state, its time the timer (AddStateForPlayer).
fn resurrected_begin(w: &mut World, f: FighterId, _b: BuffRef, from: Option<FighterId>, dur: Option<Real>) {
    let timer = dur.unwrap_or_else(|| def_num(w, f, RESURRECTED, "BuffDuration", 4.0));
    let pop_text = data_name(w, from.unwrap_or_else(|| team_jason(w, f)), "PopText");
    w.fighter_mut(f).controls.ui_state_ops.push(UiStateOp::Add(UiStateParams {
        id: UI_ID,
        state_type: 1,
        display_type: 2,
        current_value: -1.0,
        max_value: -1.0,
        timer,
        icon_material: name!("MI_State_SameAtk"),
        active: true,
        pop_text,
        auto_remove_time: -1.0,
        subicon: None,
    }));
}

/// The window's end: RemoveStateForPlayer('Resurrectionist').
fn resurrected_end(w: &mut World, f: FighterId, _b: BuffRef) {
    w.fighter_mut(f).controls.ui_state_ops.push(UiStateOp::Remove(UI_ID));
}

/// The window's last frame: `check_blast` rings the fighter out.
pub fn resurrection_due(w: &World, f: FighterId) -> bool {
    w.fighter(f).buffs.buffs.iter().any(|b| b.cls == RESURRECTED && b.frames > 0.0 && b.frames <= 1.0)
}

pub fn register(r: &mut Registry) -> Result<(), RegistryError> {
    r.buffs.enter(
        "Buff_Jason_Resurrectionist_C",
        BuffEntry::new(
            BuffClass::BuffJasonResurrectionist,
            BuffHooks { begin: Some(resurrectionist_begin), ..BuffHooks::default() },
        ),
    )?;
    r.buffs.enter(
        "Buff_Jason_MonstrousSidestep_C",
        BuffEntry::new(BuffClass::BuffJasonMonstrousSidestep, BuffHooks::default()),
    )?;
    r.buffs.enter(
        "Buff_Jason_ResurrectionistActivated_C",
        BuffEntry::new(
            BuffClass::BuffJasonResurrectionistActivated,
            BuffHooks { begin: Some(resurrected_begin), end: Some(resurrected_end), ..BuffHooks::default() },
        ),
    )?;
    r.notifies.enter(
        "AnimNotify_JasonBehindYou_C",
        NotifyHandler { begin: Some(behind_you_begin), ..NotifyHandler::default() },
    )?;
    Ok(())
}
