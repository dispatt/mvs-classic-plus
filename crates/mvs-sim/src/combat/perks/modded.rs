//! (the port's own rule, the beta's graphs) The perks the Modded Perks package brings back whose graphs the beta
//! shipped hidden: Buff_Perk_Regroup, Buff_Revenge, Buff_Perk_Aggro, Buff_Catch and Buff_BackToReality. Without the
//! package each does nothing, as before.

use super::{PerkExt, def, enter, ext, ext_mut, kind, set_ext, stacks};
use crate::Real;
use crate::combat::buffs::apply_healing;
use crate::combat::buffs::{buff_of, set_buff_values, update_states};
use crate::combat::hit::remove_hitstun_from_knock_back;
use crate::combat::pop_text::GraphPopText;
use crate::combat::{BuffClass, BuffRef};
use crate::events::{Event, PopKind, PopParams, UiStateOp, UiStateParams};
use crate::fighter::common::timer_frames;
use crate::fighter::{FighterId, actor_y, cap_radius, capsule_half, facing, in_hitstun};
use crate::math::{max, min};
use crate::name;
use crate::names::Name;
use crate::registry::entries::BuffHooks;
use crate::registry::signals::{BuffSignal, BuffSignalArg};
use crate::registry::{Registry, RegistryError};
use crate::world::World;
use mvs_data::value::Value;

pub(crate) fn on(w: &World) -> bool {
    w.data.modded.is_some()
}

/// Whether `f` has the perk `id` equipped, with the package.
pub(crate) fn equipped(w: &World, f: FighterId, id: &str) -> bool {
    let player = usize::try_from(w.fighter(f).id).ok();
    on(w) && player.and_then(|i| w.fixed.perks.get(i)).is_some_and(|l| l.iter().any(|&n| w.names.str(n) == id))
}

/// Whether the package makes the perk `id` itself: it is in no perk table, its rule is all code.
pub(crate) fn made(w: &World, id: &str) -> bool {
    w.data.modded.as_ref().and_then(|m| m.perk(id)).is_some_and(|p| p.name.is_some())
}

/// The package's number `key` of the perk `id`, where `f` has it equipped with the package.
pub(crate) fn value(w: &World, f: FighterId, id: &str, key: &str) -> Option<Real> {
    if !equipped(w, f, id) {
        return None;
    }
    w.data.modded.as_ref()?.perk(id)?.values.get(key).map(|&v| crate::real(v))
}

/// The team mates in the match's order.
fn mates(w: &World, f: FighterId) -> impl Iterator<Item = (usize, FighterId)> + '_ {
    let team = w.fighter(f).team.team;
    w.players.iter().copied().enumerate().filter(move |&(_, o)| o != f && w.fighter(o).team.team == team)
}

fn num(w: &World, b: BuffRef, key: &str) -> Real {
    def(w, b).num(key).unwrap_or(0.0)
}

fn tick(w: &World, f: FighterId) -> Real {
    crate::real(w.fighter(f).clock.tick)
}

fn pop(w: &mut World, f: FighterId, text: Name, color: [Real; 4], n: Option<Real>) {
    let id = w.fighter(f).id;
    let g = GraphPopText {
        text_key: text,
        source_string: Some(text),
        localized_string: None,
        lifetime: 1.0,
        color,
        location: [0.0, 0.0, 200.0],
        space: 3,
        scale: 1.0,
        justification: 1,
        delay: 0.0,
        audio: None,
        queued: true,
        local_only: false,
        args: n.map(|n| (name!("N"), n)).into_iter().collect(),
    };
    w.fighter_mut(f).events.push(Event::PopText {
        fighter: id,
        kind: PopKind::NotifyText,
        stacks: 0.0,
        gain: None,
        params: Some(PopParams::Graph(Box::new(g))),
    });
}

fn ui(w: &mut World, f: FighterId, id: Name, icon: Name, state_type: i32, current: Real, maxv: Real) {
    w.fighter_mut(f).controls.ui_state_ops.push(UiStateOp::Add(UiStateParams {
        id,
        state_type,
        display_type: 0,
        current_value: current,
        max_value: maxv,
        timer: -1.0,
        icon_material: icon,
        active: true,
        pop_text: Name::NONE,
        auto_remove_time: -1.0,
        subicon: None,
    }));
}

// ---------------------------------------------------------------- Buff_Perk_Regroup
// ReceiveTick (tick interval 0.1 s): moving across the stage and facing the first of GetAllies (the loop returns on
// it) -> SpeedMod = ActiveSpeedMultiplier + CurrentStackAmount x SpeedModifierPerStack, else 1; UpdatePlayerStatus.
fn regroup_tick(w: &mut World, f: FighterId, b: BuffRef) -> bool {
    if !on(w) || w.fighter(f).clock.tick % 6 != 0 {
        return false;
    }
    let toward = w.fighter(f).body.vx != 0.0
        && mates(w, f).next().is_some_and(|(_, o)| (w.fighter(o).body.x < w.fighter(f).body.x) == (facing(w, f) < 0.0));
    let want = if toward {
        num(w, b, "ActiveSpeedMultiplier") + stacks(w, b) * num(w, b, "SpeedModifierPerStack")
    } else {
        1.0
    };
    if def(w, b).num("SpeedMod").unwrap_or(1.0) != want {
        set_buff_values(w, b, &[("SpeedMod".to_owned(), Value::Num(f64::from(want)))].into_iter().collect());
        update_states(w, f);
    }
    false
}

// ---------------------------------------------------------------- Buff_Revenge
// KnockedBack -> UpdateRevengeHealCount(n + 1); HitEnemyPlayer with n > 0 -> ApplyDamage(owner, -n), "Revenge Heal:
// n", count 0. The count is clamped 0..MaxRevengeHeal, shown as the RevengeHeal state, and loses one every DecayRate
// (the timer restarts at each change).
// (the port's own) Where an ally also selected the perk, each loss takes the package's AllySeconds longer.
fn revenge_begin(w: &mut World, _f: FighterId, b: BuffRef, _from: Option<FighterId>, _d: Option<Real>) {
    if on(w) {
        set_ext(w, b, PerkExt::Revenge { heal: 0.0, at: -1.0 });
    }
}

fn revenge_window(w: &World, f: FighterId, b: BuffRef) -> Real {
    const PERK: &str = "Perk_General_Revenge";
    let shared = mates(w, f).any(|(_, o)| value(w, o, PERK, "AllySeconds").is_some());
    let extra = value(w, f, PERK, "AllySeconds").filter(|_| shared).unwrap_or(0.0);
    num(w, b, "DecayRate") + extra
}

fn revenge_count(w: &mut World, f: FighterId, b: BuffRef, v: Real) {
    let v = max(0.0, min(v, num(w, b, "MaxRevengeHeal")));
    let next = if v > 0.0 { tick(w, f) + timer_frames(Some(revenge_window(w, f, b))) } else { -1.0 };
    let Some(PerkExt::Revenge { heal, at }) = ext_mut(w, b) else { return };
    *heal = v;
    *at = next;
    if v > 0.0 {
        ui(w, f, name!("RevengeHeal"), name!("ModdedPerk_StateRevenge"), 1, v, num(w, b, "MaxRevengeHeal"));
    } else {
        w.fighter_mut(f).controls.ui_state_ops.push(UiStateOp::Remove(name!("RevengeHeal")));
    }
}

fn revenge_on(w: &mut World, f: FighterId, b: BuffRef, s: BuffSignal, _a: &BuffSignalArg) -> bool {
    let Some(&PerkExt::Revenge { heal, .. }) = ext(w, b) else { return false };
    if s == BuffSignal::KnockedBack {
        revenge_count(w, f, b, heal + 1.0);
    } else if s == BuffSignal::HitEnemy && heal > 0.0 {
        apply_healing(w, f, heal);
        pop(w, f, name!("Revenge Heal: {N}"), [0.0, 1.0, 0.308_609, 1.0], Some(heal));
        revenge_count(w, f, b, 0.0);
    }
    false
}

fn revenge_timer(w: &mut World, f: FighterId, b: BuffRef) -> bool {
    if let Some(&PerkExt::Revenge { heal, at }) = ext(w, b)
        && at >= 0.0
        && tick(w, f) >= at
    {
        revenge_count(w, f, b, heal - 1.0);
    }
    false
}

// ---------------------------------------------------------------- Buff_Perk_Aggro
// BeginPlay: the multipliers at their low ends. HitEnemyPlayer on a fighter in hitstun: DealtDamageMods DamageMod
// and KnockBackMod up one increment, clamped, and a looping DecayRate timer (re)set that takes one back. HitByEnemy
// with the owner in hitstun: back to the low ends. The Aggro state shows the average fraction in 9 segments.
fn aggro_mods(w: &mut World, f: FighterId, b: BuffRef, step: Option<Real>) {
    let range = |w: &World, what: &str| {
        (num(w, b, &format!("Low{what}Multiplier")), num(w, b, &format!("High{what}Multiplier")))
    };
    let (dl, dh) = range(w, "Damage");
    let (kl, kh) = range(w, "KnockBack");
    let (di, ki) = (num(w, b, "DamageMultiplierIncrement"), num(w, b, "KnockBackMultiplierIncrement"));
    let Some(mut mods) = def(w, b).obj("DealtDamageMods").cloned() else { return };
    let get = |k: &str| mods.get(k).and_then(Value::as_f64).map_or(1.0, crate::real);
    let next = |old: Real, inc: Real, lo: Real, hi: Real| match step {
        Some(s) => max(lo, min(old + s * inc, hi)),
        None => lo,
    };
    let d = next(get("DamageMod"), di, dl, dh);
    let k = next(get("KnockBackMod"), ki, kl, kh);
    mods.insert("DamageMod".to_owned(), Value::Num(f64::from(d)));
    mods.insert("KnockBackMod".to_owned(), Value::Num(f64::from(k)));
    set_buff_values(w, b, &[("DealtDamageMods".to_owned(), Value::Obj(mods))].into_iter().collect());
    let part = |v: Real, lo: Real, hi: Real| if hi > lo { (v - lo) / (hi - lo) } else { 0.0 };
    let p = max(0.0, min((part(d, dl, dh) + part(k, kl, kh)) / 2.0, 1.0));
    ui(w, f, name!("Aggro"), name!("ModdedPerk_StatePlus"), 1, (9.0 * p).trunc(), 9.0);
}

fn aggro_begin(w: &mut World, f: FighterId, b: BuffRef, _from: Option<FighterId>, _d: Option<Real>) {
    if on(w) {
        set_ext(w, b, PerkExt::Aggro { at: -1.0 });
        aggro_mods(w, f, b, None);
    }
}

fn aggro_on(w: &mut World, f: FighterId, b: BuffRef, s: BuffSignal, a: &BuffSignalArg) -> bool {
    if ext(w, b).is_none() {
        return false;
    }
    if s == BuffSignal::HitEnemy && a.victim.is_some_and(|v| in_hitstun(w, v)) {
        aggro_mods(w, f, b, Some(1.0));
        let next = tick(w, f) + timer_frames(Some(num(w, b, "DecayRate")));
        if let Some(PerkExt::Aggro { at }) = ext_mut(w, b) {
            *at = next;
        }
    } else if s == BuffSignal::HitByEnemy && in_hitstun(w, f) {
        aggro_mods(w, f, b, None);
    }
    false
}

fn aggro_timer(w: &mut World, f: FighterId, b: BuffRef) -> bool {
    if let Some(&PerkExt::Aggro { at }) = ext(w, b)
        && at >= 0.0
        && tick(w, f) >= at
    {
        aggro_mods(w, f, b, Some(-1.0));
        let next = at + timer_frames(Some(num(w, b, "DecayRate")));
        if let Some(PerkExt::Aggro { at }) = ext_mut(w, b) {
            *at = next;
        }
    }
    false
}

// ---------------------------------------------------------------- Buff_Catch (Elven Reflexes)
// A capsule of the owner's size on its capsule; on its BeginOverlap with a team mate in hitstun, the owner not in
// hitstun: the mate's RemoveHitstunFromKnockBack and "Catch!" over both.
// Unverified: the PS_DoubleJump_VI burst at the mate is not drawn.
fn catch_begin(w: &mut World, _f: FighterId, b: BuffRef, _from: Option<FighterId>, _d: Option<Real>) {
    if on(w) {
        set_ext(w, b, PerkExt::Catch { touching: 0 });
    }
}

fn overlapping(w: &World, a: FighterId, b: FighterId) -> bool {
    let (ra, rb) = (cap_radius(w, a), cap_radius(w, b));
    let dx = w.fighter(a).body.x - w.fighter(b).body.x;
    let axis = (capsule_half(w, a) - ra) + (capsule_half(w, b) - rb);
    let dy = max((actor_y(w, a) - actor_y(w, b)).abs() - axis, 0.0);
    dx * dx + dy * dy <= (ra + rb) * (ra + rb)
}

fn catch_tick(w: &mut World, f: FighterId, b: BuffRef) -> bool {
    let Some(&PerkExt::Catch { touching }) = ext(w, b) else { return false };
    if w.fighter(f).life.dead != 0.0 {
        return false;
    }
    let mut now = 0u32;
    let mut caught = [None; 4];
    for (n, (i, o)) in mates(w, f).filter(|&(_, o)| w.fighter(o).life.dead == 0.0).enumerate() {
        if overlapping(w, f, o) {
            now |= 1 << i;
            if touching & (1 << i) == 0
                && let Some(c) = caught.get_mut(n)
            {
                *c = Some(o);
            }
        }
    }
    if let Some(PerkExt::Catch { touching }) = ext_mut(w, b) {
        *touching = now;
    }
    for o in caught.into_iter().flatten() {
        if in_hitstun(w, f) || !in_hitstun(w, o) {
            continue;
        }
        remove_hitstun_from_knock_back(w, o);
        // Unverified: the port's hitstun is its timer, so it is ended here too (as `bomb_movement_clense`).
        let x = w.fighter_mut(o);
        if !x.buffs.buff_stunned {
            x.hit.hitstun = 0.0;
            x.hit.hitstun_paused = false;
            x.hit.hitstun_pending = false;
        }
        pop(w, f, name!("Catch!"), [0.0, 0.294_829, 1.0, 1.0], None);
        pop(w, o, name!("Catch!"), [0.0, 0.294_118, 1.0, 1.0], None);
    }
    false
}

// ---------------------------------------------------------------- Buff_BackToReality
/// BeginPlay: HitstunHandler SetOutsideHitstunClamp("Hitstun Clamp"), 0 at EndPlay. ApplyOutsideHitstunClamp: a
/// hitstun above a clamp that is above 0 is cut to it (seconds).
pub(crate) fn hitstun_clamp(w: &World, f: FighterId) -> Option<Real> {
    if !on(w) {
        return None;
    }
    let b = buff_of(w, f, name!("Buff_BackToReality_C"))?;
    let c = num(w, b, "Hitstun Clamp");
    (c > 0.0).then_some(c)
}

pub(super) fn register(r: &mut Registry) -> Result<(), RegistryError> {
    use BuffClass as C;
    let none = BuffHooks::default();
    enter(
        r,
        &[
            kind(C::BuffPerkRegroup, BuffHooks { tick: Some(regroup_tick), ..none }, None),
            kind(
                C::BuffRevenge,
                BuffHooks { begin: Some(revenge_begin), on: Some(revenge_on), timer: Some(revenge_timer), ..none },
                None,
            ),
            kind(
                C::BuffPerkAggro,
                BuffHooks { begin: Some(aggro_begin), on: Some(aggro_on), timer: Some(aggro_timer), ..none },
                None,
            ),
            kind(C::BuffCatch, BuffHooks { begin: Some(catch_begin), tick: Some(catch_tick), ..none }, None),
        ],
    )
}
