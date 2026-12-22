//! Unstoppable Rage (his neutral special) and his passive, Relentless.
//!
//! Deviation: the beta has no Jason. His UE5 buffs (Mvs_Jason_Undying_Buff, Mvs_Jason_UndyingRage_Buff,
//! Mvs_Jason_Undying_Ally_Buff) are rebuilt on the beta's own parts, their numbers authored in the importer's
//! `tuning.rs` and read from the classes' data:
//! - `Buff_Jason_Undying_C` (the special's grant, AnimNotify_JasonUndying): gray health (a temp health pack) from
//!   GrayHealthMin to GrayHealthMax by the charge, and the class's ArmorStruct, which the shared buff code adds as an
//!   armor pack: no knockback, no hitstun and no hit pause while it holds (Relentless), and an armor-breaking hit does
//!   not break it. It ends when the gray health is gone, its pack breaks or its time runs out; then the special's
//!   cooldown (ability slot 0) starts.
//! - `Buff_Jason_UndyingAlly_C`: the allies within AllyRange get GrayHealth of gray health for its time.
//! - `Buff_Jason_UndyingRage_C`: the class's DealtDamageMods (damage and knockback multipliers) on his next attack:
//!   the grant readies it, the attack's rage window (AnimNotify_JasonRage) spends it and ends it at the window's end,
//!   and Undying with it.
//! - The charge's self-inflicted damage ("trading self-inflicted damage for GRAY HEALTH", his moves' text):
//!   AnimNotify_JasonSelfDamage's PerSecond while it is open. Unverified: UE5 keeps no amount; the fork's is authored.

use crate::Real;
use crate::actors::ActorRef;
use crate::combat::buffs::{buff_of, end_buff, spawn_buff};
use crate::combat::defense::{add_temp_health_pack, remove_temp_health_pack};
use crate::combat::{BuffClass, BuffRef};
use crate::events::NotifyRef;
use crate::fighter::common::buff_def;
use crate::fighter::control::trigger_ability;
use crate::fighter::{FighterId, actor_y};
use crate::name;
use crate::names::Name;
use crate::registry::entries::{BuffEntry, BuffHooks};
use crate::registry::props::{num, text};
use crate::registry::signals::{BuffSignal, BuffSignalArg};
use crate::registry::{Condition, NotifyHandler, Registry, RegistryError};
use crate::world::World;
use crate::world::pawns::match_fighters;

use super::state::{jason_mut, jason_of};

pub const UNDYING: &str = "Buff_Jason_Undying_C";
pub const UNDYING_ALLY: &str = "Buff_Jason_UndyingAlly_C";
pub const RAGE: &str = "Buff_Jason_UndyingRage_C";

/// Unstoppable Rage's ability slot (its cooldown).
pub const RAGE_SLOT: i32 = 0;

/// The temp health packs' types.
const PACK: Name = name!("JasonUndying");
const ALLY_PACK: Name = name!("JasonUndyingAlly");

pub(super) fn def_num(w: &World, f: FighterId, cls: Name, k: &str, d: Real) -> Real {
    buff_def(w, ActorRef::Fighter(f), cls).and_then(|p| num(p, k)).unwrap_or(d)
}

/// He has Undying (Mvs_Condition_Jason_HasUndying).
pub fn has_undying(w: &World, f: FighterId) -> bool {
    buff_of(w, f, name!("Buff_Jason_Undying_C")).is_some()
}

/// Armor pack `kind` is his rage armor, which holds against an armor-breaking hit as against any other and gives its
/// hits no hit pause (`combat::defense::calculate_armor`). Deviation: the fork's Jason.
pub fn is_rage_armor(kind: Name) -> bool {
    kind == PACK
}

/// The held group (StateGroups::NewEnumerator12): every grab's hold buff (Buff_HeldByEnemy and its children, the eats,
/// the electric chain, Taz's dogpile).
const HELD_GROUP: &str = "StateGroups::NewEnumerator12";

/// Undying refuses a buff of the held group (`group`, the new buff's StateInfo Group), as a blocker buff would block
/// it: his rage armor resists grabs. The grab's hit lands all the same. Deviation: the fork's (the seventh fix list's);
/// UE5's Undying has no StateInfo.
pub fn refuses_hold(w: &World, f: FighterId, group: Option<&str>) -> bool {
    group == Some(HELD_GROUP) && has_undying(w, f)
}

/// The rage is on the attack he plays (Mvs_Jason_UndyingRage_Buff).
pub fn has_rage(w: &World, f: FighterId) -> bool {
    buff_of(w, f, name!("Buff_Jason_UndyingRage_C")).is_some()
}

/// The look of Unstoppable Rage's states as his data gives it, for the renderer: Undying's (`rage` false) or the
/// rage's (`rage` true) names under `k` (`ShadowFx`; `AuraFx`, `EyesFx`, `EyesSockets`): a text is one name, a list
/// its names; none when the data has no such key.
pub fn look(w: &World, f: FighterId, rage: bool, k: &str) -> Vec<String> {
    let cls = if rage { name!("Buff_Jason_UndyingRage_C") } else { name!("Buff_Jason_Undying_C") };
    let Some(p) = buff_def(w, ActorRef::Fighter(f), cls) else { return Vec::new() };
    match text(p, k) {
        Some(s) => vec![s.to_owned()],
        None => p
            .get(k)
            .and_then(|v| v.as_arr())
            .map(|a| a.iter().filter_map(|v| v.as_str()).map(str::to_owned).collect())
            .unwrap_or_default(),
    }
}

fn has_undying_cond(w: &mut World, f: FighterId) -> bool {
    has_undying(w, f)
}

fn no_undying_cond(w: &mut World, f: FighterId) -> bool {
    !has_undying(w, f)
}

/// AnimNotify_JasonUndying (Unstoppable Rage's MvsAddBuffNotifyState, BuffSelf and BuffAllies): Undying on him at
/// the charge he released, the rage readied, and the ally buff on each living teammate within AllyRange.
fn grant_begin(w: &mut World, f: FighterId, _n: NotifyRef, _idx: i32) {
    if jason_of(w, f).is_none() || has_undying(w, f) {
        return;
    }
    let cls = name!("Buff_Jason_Undying_C");
    let charge = crate::math::min(crate::math::max(w.fighter(f).charge.charge_pct, 0.0), 1.0);
    if let Some(s) = jason_mut(w, f) {
        s.undying_charge = charge;
        s.rage_ready = true;
    }
    let dur = def_num(w, f, cls, "BuffDuration", 8.0);
    spawn_buff(w, f, cls, dur, None, Some(f), false, None);
    let ally = name!("Buff_Jason_UndyingAlly_C");
    let range = def_num(w, f, cls, "AllyRange", 0.0);
    let ally_dur = def_num(w, f, ally, "BuffDuration", 6.0);
    for o in match_fighters(w) {
        let (of, ff) = (w.fighter(o), w.fighter(f));
        if o == f || of.life.dead != 0.0 || of.team.team != ff.team.team {
            continue;
        }
        let dx = of.body.x - ff.body.x;
        let dy = actor_y(w, o) - actor_y(w, f);
        if (dx * dx + dy * dy).sqrt() > range {
            continue;
        }
        spawn_buff(w, o, ally, ally_dur, None, Some(f), false, None);
    }
}

/// AnimNotify_JasonRage begin (an attack's MvsAddBuffNotifyState of the rage, under HasUndying): a readied rage
/// goes on this attack.
fn rage_begin(w: &mut World, f: FighterId, _n: NotifyRef, _idx: i32) {
    let Some(s) = jason_mut(w, f) else { return };
    if !s.rage_ready {
        return;
    }
    s.rage_ready = false;
    s.rage_attack = true;
    let cls = name!("Buff_Jason_UndyingRage_C");
    let dur = def_num(w, f, cls, "BuffDuration", 10.0);
    spawn_buff(w, f, cls, dur, None, Some(f), false, None);
}

/// AnimNotify_JasonRage end (DestroyBuffsOnNotifyEnd): the attack's rage is spent, and Undying with it (its gray
/// health and armor gone, the special's cooldown started).
/// Deviation: UE5's Undying outlives the empowered attack; the fork's empowered attack uses up the whole rage.
fn rage_end(w: &mut World, f: FighterId, _n: NotifyRef, _idx: i32) {
    let Some(s) = jason_mut(w, f) else { return };
    if !s.rage_attack {
        return;
    }
    s.rage_attack = false;
    if let Some(b) = buff_of(w, f, name!("Buff_Jason_UndyingRage_C")) {
        end_buff(w, f, b);
    }
    if let Some(b) = buff_of(w, f, name!("Buff_Jason_Undying_C")) {
        end_buff(w, f, b);
    }
}

/// AnimNotify_JasonScream end (the scream's Undying window, DestroyBuffsOnNotifyEnd): the scream consumes the rage,
/// so Undying ends and the special's cooldown starts.
fn scream_end(w: &mut World, f: FighterId, _n: NotifyRef, _idx: i32) {
    if let Some(b) = buff_of(w, f, name!("Buff_Jason_Undying_C")) {
        end_buff(w, f, b);
    }
}

/// The respawn: no rage carries over.
pub fn reset(w: &mut World, f: FighterId) {
    if let Some(s) = jason_mut(w, f) {
        s.rage_ready = false;
        s.rage_attack = false;
        s.self_damage = 0.0;
    }
}

fn self_damage_begin(w: &mut World, f: FighterId, n: NotifyRef, _idx: i32) {
    let rate = num(crate::fighter::match_side::notify_props(w, f, n), "PerSecond").unwrap_or(0.0);
    if let Some(s) = jason_mut(w, f) {
        s.self_damage = rate;
    }
}

fn self_damage_end(w: &mut World, f: FighterId, _n: NotifyRef, _idx: i32) {
    if let Some(s) = jason_mut(w, f) {
        s.self_damage = 0.0;
    }
}

/// With the charge's window open: this tick's self-inflicted damage.
pub fn tick(w: &mut World, f: FighterId) {
    let Some(rate) = jason_of(w, f).map(|s| s.self_damage) else { return };
    if rate == 0.0 || w.fighter(f).life.dead != 0.0 {
        return;
    }
    crate::combat::hit::apply_direct_damage(w, f, rate * crate::consts::DT, None);
}

fn undying_begin(w: &mut World, f: FighterId, _b: BuffRef, _from: Option<FighterId>, dur: Option<Real>) {
    let cls = name!("Buff_Jason_Undying_C");
    let lo = def_num(w, f, cls, "GrayHealthMin", 0.0);
    let hi = def_num(w, f, cls, "GrayHealthMax", lo);
    let c = jason_of(w, f).map_or(1.0, |s| s.undying_charge);
    add_temp_health_pack(w, f, PACK, lo + (hi - lo) * c, true, dur.unwrap_or(0.0));
}

/// The gray health gone or the armor broken ends Undying.
fn undying_on(_w: &mut World, _f: FighterId, _b: BuffRef, s: BuffSignal, a: &BuffSignalArg) -> bool {
    match s {
        BuffSignal::TempHealthPackRemoved => a.pack == Some(PACK),
        BuffSignal::ArmorBreak => a.pack == Some(PACK),
        _ => false,
    }
}

/// Undying's end: the gray health left goes with it, an unspent rage too, and the special's cooldown starts.
fn undying_end(w: &mut World, f: FighterId, _b: BuffRef) {
    if w.fighter(f).stats.temp_health.iter().any(|p| p.kind == PACK) {
        remove_temp_health_pack(w, f, PACK);
    }
    if let Some(s) = jason_mut(w, f) {
        s.rage_ready = false;
    }
    trigger_ability(w, f, RAGE_SLOT);
}

fn ally_begin(w: &mut World, f: FighterId, _b: BuffRef, _from: Option<FighterId>, dur: Option<Real>) {
    let amount = def_num(w, f, name!("Buff_Jason_UndyingAlly_C"), "GrayHealth", 0.0);
    add_temp_health_pack(w, f, ALLY_PACK, amount, true, dur.unwrap_or(0.0));
}

fn ally_on(_w: &mut World, _f: FighterId, _b: BuffRef, s: BuffSignal, a: &BuffSignalArg) -> bool {
    s == BuffSignal::TempHealthPackRemoved && a.pack == Some(ALLY_PACK)
}

fn ally_end(w: &mut World, f: FighterId, _b: BuffRef) {
    if w.fighter(f).stats.temp_health.iter().any(|p| p.kind == ALLY_PACK) {
        remove_temp_health_pack(w, f, ALLY_PACK);
    }
}

pub fn register(r: &mut Registry) -> Result<(), RegistryError> {
    r.conditions.enter("JasonHasUndyingCondition_C", Condition::Fn(has_undying_cond))?;
    r.conditions.enter("JasonNoUndyingCondition_C", Condition::Fn(no_undying_cond))?;
    r.notifies
        .enter("AnimNotify_JasonUndying_C", NotifyHandler { begin: Some(grant_begin), ..NotifyHandler::default() })?;
    r.notifies.enter(
        "AnimNotify_JasonRage_C",
        NotifyHandler { begin: Some(rage_begin), end: Some(rage_end), ..NotifyHandler::default() },
    )?;
    r.notifies.enter(
        "AnimNotify_JasonSelfDamage_C",
        NotifyHandler { begin: Some(self_damage_begin), end: Some(self_damage_end), ..NotifyHandler::default() },
    )?;
    r.notifies
        .enter("AnimNotify_JasonScream_C", NotifyHandler { end: Some(scream_end), ..NotifyHandler::default() })?;
    let undying =
        BuffHooks { begin: Some(undying_begin), on: Some(undying_on), end: Some(undying_end), ..BuffHooks::default() };
    r.buffs.enter(UNDYING, BuffEntry::new(BuffClass::BuffJasonUndying, undying))?;
    let ally = BuffHooks { begin: Some(ally_begin), on: Some(ally_on), end: Some(ally_end), ..BuffHooks::default() };
    r.buffs.enter(UNDYING_ALLY, BuffEntry::new(BuffClass::BuffJasonUndyingAlly, ally))?;
    r.buffs.enter(RAGE, BuffEntry::new(BuffClass::BuffJasonUndyingRage, BuffHooks::default()))?;
    Ok(())
}
