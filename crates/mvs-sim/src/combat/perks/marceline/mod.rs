//! Marceline (a fork-only fighter from a community `.mvschar` file): her signature perks, her grabs and her projectiles'
//! rules. Her attacks themselves are data played by the shared code. Ported from the classic-mod-installer
//! (<https://github.com/sycaustik/classic-mod-installer>, MIT).
//!
//! Every name of hers is written here and nowhere else, so it has an id of the fork's own range
//! (`names::FORK_BASE`). A name the beta's data holds too (Shaggy's montages, which her data reuses) is compared as
//! text instead: a literal of it would shift the beta's ids.

use super::{PerkExt, enter, ext, ext_mut, kind, set_ext};
use crate::Real;
use crate::combat::{BuffClass, BuffRef};
use crate::events::{Event, MoveFxKind, PopKind, UiStateOp, UiStateParams};
use crate::fighter::FighterId;
use crate::fighter::common::peers;
use crate::names::Name;
use crate::registry::entries::BuffHooks;
use crate::registry::{Registry, RegistryError};
use crate::world::World;
use mvs_data::value::{Props, Value};

/// Her roster key.
pub(crate) const KEY: Name = crate::name!("marceline");
/// Her note and her tornado.
pub(crate) const NOTE: Name = crate::name!("Item_MarcelineNote_C");
pub(crate) const TORNADO: Name = crate::name!("CustomProjectileB_C");
/// The montage of her bass, named as Shaggy's.
pub(crate) const BASS_MONTAGE: &str = "Shaggy_RageBuilder_Montage";

const EMPRESS: Name = crate::name!("Perk_C031_Empress_C");
const BITE_HOLD: Name = crate::name!("Buff_HeldByEnemy_C");
const BITE_MONTAGE: &str = "Marceline_VampireBite_Montage";
const THROW_DELAY: i32 = crate::combat::holds::SLAM_END;
const LIFESTEAL_TICKS: i32 = 300;
const BITE_COOLDOWN: i32 = 480;

fn empress_begin(w: &mut World, _f: FighterId, buff: BuffRef, _instigator: Option<FighterId>, _duration: Option<Real>) {
    set_ext(w, buff, PerkExt::Empress { victim: None, throw_at: -1, lifesteal_until: -1, ready_at: -1 });
}

/// Only a direct hit from Marceline's current Side Special can start the grab.
pub(crate) fn side_special_grab(w: &mut World, f: FighterId, vic: FighterId, attack: Name, attack_id: i32) {
    if w.fighter(f).ch != KEY
        || w.fighter(f).decay.attack_count != attack_id
        || !crate::fighter::anim::montages::montage_is_active(w, f, attack)
        || crate::fighter::in_hitstun(w, f)
    {
        return;
    }
    let air = w.names.str(attack) == "Shaggy_Air_Charge_Montage";
    if !air && w.names.str(attack) != "Shaggy_Charge_Montage" {
        return;
    }
    let now = w.flow.tick;
    let empress = crate::combat::buffs::buff_of(w, f, EMPRESS)
        .filter(|&buff| matches!(ext(w, buff), Some(PerkExt::Empress { ready_at, .. }) if now >= *ready_at));
    let bite = empress.zip(w.names.get(BITE_MONTAGE));
    if bite.is_none() && !air {
        return;
    }
    if w.fighter(vic).holds.hold.is_some()
        || !w.fighter(f).holds.hold_victims.is_empty()
        || crate::combat::buffs::spawn_buff(w, vic, BITE_HOLD, 0.8, None, Some(f), true, Some(f)).is_none()
    {
        return;
    }
    let socket = air.then(|| w.names.get("BatVacuumFront")).flatten();
    #[allow(clippy::cast_possible_truncation, reason = "a place in whole units")]
    let from = (w.fighter(vic).body.x as i32, crate::fighter::actor_y(w, vic) as i32);
    let target = w.fighter_mut(vic);
    let Some(hold) = target.holds.hold.as_mut().filter(|hold| hold.by == f) else {
        return;
    };
    hold.socket = socket;
    hold.offset =
        Some(crate::combat::DataVec { x: None, y: Some(if socket.is_some() { 0.0 } else { 85.0 }), z: Some(14.0) });
    target.hit.launch = None;
    target.body.vx = 0.0;
    target.body.vy = 0.0;

    let Some((buff, montage)) = bite else {
        hold.own = crate::combat::holds::HoldOwn::MarcelineAirGrab {
            release_at: now.saturating_add(18),
            since: now,
            x: from.0,
            y: from.1,
        };
        return;
    };
    hold.own = crate::combat::holds::HoldOwn::MarcelineBite { since: now, x: from.0, y: from.1 };
    set_ext(
        w,
        buff,
        PerkExt::Empress {
            victim: Some(vic),
            throw_at: now.saturating_add(THROW_DELAY),
            lifesteal_until: -1,
            ready_at: now.saturating_add(BITE_COOLDOWN),
        },
    );
    crate::fighter::anim::montages::start_montage(w, f, montage, &mvs_anim::montage::PROXY_ATTACK, None);
    crate::fighter::match_side::sfx(w, f, Some(crate::name!("vo_c031_eff_hiss")));
}

fn empress_tick(w: &mut World, f: FighterId, buff: BuffRef) -> bool {
    let Some(&PerkExt::Empress { victim, throw_at, lifesteal_until, ready_at }) = ext(w, buff) else { return false };
    let now = w.flow.tick;
    if w.fighter(f).life.dead != 0.0 {
        if victim.is_some() || lifesteal_until > now {
            set_ext(w, buff, PerkExt::Empress { victim: None, throw_at: -1, lifesteal_until: -1, ready_at });
        }
        return false;
    }
    let Some(vic) = victim else { return false };
    let still_held =
        w.fighter(vic).life.dead == 0.0 && w.fighter(vic).holds.hold.as_ref().is_some_and(|hold| hold.by == f);
    if still_held && now < throw_at {
        return false;
    }
    let mut until = -1;
    if still_held {
        crate::combat::holds::end_hold_buff(w, vic);
        throw_grabbed(w, f, vic, true);
        until = now.saturating_add(LIFESTEAL_TICKS);
        let id = w.fighter(f).id;
        let x = w.fighter(vic).body.x;
        let y = crate::fighter::actor_y(w, vic) - crate::fighter::capsule_half(w, vic);
        w.events.push(Event::MoveFx { fighter: id, kind: MoveFxKind::MarcelineSlam, x, y });
    }
    set_ext(w, buff, PerkExt::Empress { victim: None, throw_at: -1, lifesteal_until: until, ready_at });
    false
}

pub(crate) fn throw_grabbed(w: &mut World, f: FighterId, vic: FighterId, bite: bool) {
    let mut packet = Props::new();
    let (damage, base, scaling, x, y) = if bite && crate::fighter::grounded(w, f) {
        (4.0, 1150.0, 16.0, 0.5, 0.87)
    } else if bite {
        (4.0, 1350.0, 16.0, 0.35, -0.94)
    } else {
        (10.0, 1150.0, 20.0, 0.7, 0.3)
    };
    for (key, value) in [
        ("Damage", damage),
        ("BaseKnockBack", base),
        ("KnockBackScaling", scaling),
        ("HitStunMult", 1.0),
        ("KBI_Multiplier", 1.0),
        ("HitReaction", 2.0),
        ("HitPauseTime", 0.08),
    ] {
        packet.insert(key.into(), Value::Num(value));
    }
    let direction = Props::from_iter([("X".into(), Value::Num(x)), ("Y".into(), Value::Num(y))]);
    packet.insert("KnockBackDirection".into(), Value::Obj(direction));
    packet.insert("PlayOnHitEffects".into(), Value::Bool(true));
    w.fighter_mut(f).holds.hold_hits.push(crate::combat::holds::HoldHit { vic, p: packet });
}

/// Her life steal is running: the view keeps a red aura on her while it is.
pub fn lifesteal_active(w: &World, f: FighterId) -> bool {
    let Some(buff) = crate::combat::buffs::buff_of(w, f, EMPRESS) else { return false };
    matches!(ext(w, buff), Some(PerkExt::Empress { lifesteal_until, .. }) if w.flow.tick < *lifesteal_until)
        && w.fighter(f).life.dead == 0.0
}

pub(crate) fn lifesteal(w: &mut World, f: FighterId, damage: Real) {
    let Some(buff) = crate::combat::buffs::buff_of(w, f, EMPRESS) else { return };
    let Some(&PerkExt::Empress { lifesteal_until, .. }) = ext(w, buff) else { return };
    if w.flow.tick >= lifesteal_until || damage <= 0.0 || w.fighter(f).stats.damage <= 0.0 {
        return;
    }
    crate::combat::buffs::apply_healing(w, f, crate::math::min(damage * 0.25, 3.0));
    let fighter = w.fighter(f).id;
    w.fighter_mut(f).events.push(Event::PopText {
        fighter,
        kind: PopKind::Healing,
        stacks: 0.0,
        gain: None,
        params: None,
    });
}

const WIND: crate::names::Name = crate::name!("Perk_C031_WindTunnels_C");
const CHARGE_TICKS: i32 = 84;
const BOOST_TICKS: i32 = 480;
const WIND_COOLDOWN: i32 = 300;

fn bard_begin(w: &mut World, _f: FighterId, buff: BuffRef, _instigator: Option<FighterId>, _duration: Option<Real>) {
    set_ext(w, buff, PerkExt::Bard { charged_at: -1 });
}

fn playing_bass(w: &World, f: FighterId) -> bool {
    use crate::fighter::anim::{MontageSlot, instance_section, slot_blending_out};
    instance_section(w, f, MontageSlot::Main).is_some_and(|(montage, section)| {
        w.names.str(montage) == BASS_MONTAGE
            && !w.names.str(section).eq_ignore_ascii_case("End")
            && !slot_blending_out(w, f, MontageSlot::Main)
    })
}

const CHARGE_GAUGE: Name = crate::name!("MarcelineBardCharge");
const BOOST_GAUGE: Name = crate::name!("MarcelineBard");

fn charge_gauge(w: &mut World, f: FighterId, elapsed: i32) {
    w.fighter_mut(f).controls.ui_state_ops.push(UiStateOp::Add(UiStateParams {
        id: CHARGE_GAUGE,
        state_type: 1,
        display_type: 4,
        current_value: elapsed as Real,
        max_value: CHARGE_TICKS as Real,
        timer: -1.0,
        icon_material: crate::name!("MI_State_Music"),
        active: true,
        pop_text: Name::NONE,
        auto_remove_time: -1.0,
        subicon: None,
    }));
}

fn grant_bard_speed(w: &mut World, f: FighterId, until: i32) {
    let now = w.flow.tick;
    let ctrl = &mut w.fighter_mut(f).controls;
    ctrl.marceline_bard_speed_until = crate::fighter::anim::ReadyAt(until);
    let seconds = (until - now) as Real / 60.0;
    ctrl.ui_state_ops.push(UiStateOp::Add(UiStateParams {
        id: BOOST_GAUGE,
        state_type: 2,
        display_type: 0,
        current_value: -1.0,
        max_value: -1.0,
        timer: seconds,
        icon_material: crate::name!("MI_State_Music"),
        active: true,
        pop_text: Name::NONE,
        auto_remove_time: seconds,
        subicon: None,
    }));
}

/// Repeats the strum while charging. When the charge stops, the montage follows its normal section links.
fn bass_hold(w: &mut World, f: FighterId) {
    use crate::fighter::anim::MontageSlot;
    crate::fighter::control::with_player(w, f, MontageSlot::Main, |p| {
        if p.m.sections.len() < 3 {
            return;
        }
        let idx = p.s.section_index_at(p.m, p.s.pos);
        if p.m.sections[idx].name.eq_ignore_ascii_case("Loop") && p.s.pos > p.s.section_end(p.m, idx) - 0.04 {
            p.jump_to_section("Loop");
        }
    });
}

fn bard_tick(w: &mut World, f: FighterId, buff: BuffRef) -> bool {
    let now = w.flow.tick;
    let Some(&PerkExt::Bard { charged_at }) = ext(w, buff) else { return false };
    let playing = playing_bass(w, f);
    if w.fighter(f).life.dead != 0.0
        || !w.fighter(f).controls.inp.special
        || !playing
        || crate::fighter::in_hitstun(w, f)
    {
        if charged_at > 0 {
            w.fighter_mut(f).controls.ui_state_ops.push(UiStateOp::Remove(CHARGE_GAUGE));
        }
        set_ext(w, buff, PerkExt::Bard { charged_at: -1 });
        return false;
    }
    if charged_at == 0 {
        return false;
    }
    if charged_at < 0 {
        set_ext(w, buff, PerkExt::Bard { charged_at: now.saturating_add(CHARGE_TICKS) });
        charge_gauge(w, f, 0);
    } else if now < charged_at {
        charge_gauge(w, f, CHARGE_TICKS - (charged_at - now));
        bass_hold(w, f);
    } else {
        w.fighter_mut(f).controls.ui_state_ops.push(UiStateOp::Remove(CHARGE_GAUGE));
        set_ext(w, buff, PerkExt::Bard { charged_at: 0 });
        let until = now.saturating_add(BOOST_TICKS);
        let team = w.fighter(f).team.team;
        let ffa = w.setup.team_style == crate::setup::TeamStyle::FreeForAll;
        let allies: Vec<_> = peers(w)
            .iter()
            .copied()
            .filter(|&ally| {
                let pawn = w.fighter(ally);
                pawn.life.dead == 0.0 && (ally == f || (!ffa && pawn.team.team == team))
            })
            .collect();
        for ally in allies {
            grant_bard_speed(w, ally, until);
        }
        crate::fighter::match_side::sfx(w, f, w.names.get("sfx_shared_combat_speed_buff_start"));
    }
    false
}

pub(crate) fn bard_speed(w: &World, f: FighterId) -> Real {
    if w.flow.tick < w.fighter(f).controls.marceline_bard_speed_until.0 { 1.18 } else { 1.0 }
}

fn wind_begin(w: &mut World, _f: FighterId, buff: BuffRef, _from: Option<FighterId>, _duration: Option<Real>) {
    set_ext(w, buff, PerkExt::WindCooldown { ready_at: -1 });
}

/// Returns false while the equipped perk's grounded tornado is on cooldown.
pub(crate) fn allow_tornado(w: &mut World, f: FighterId) -> bool {
    let Some(buff) = crate::combat::buffs::buff_of(w, f, WIND) else { return true };
    let now = w.flow.tick;
    let Some(PerkExt::WindCooldown { ready_at }) = ext_mut(w, buff) else { return false };
    if now < *ready_at {
        return false;
    }
    *ready_at = now.saturating_add(WIND_COOLDOWN);
    // the meter under her, as other fighters' moves (her data's one ability row)
    if !w.fighter(f).abilities.abilities.is_empty() {
        crate::fighter::control::set_ability_cooldown(w, f, 0, WIND_COOLDOWN as Real / 60.0);
        crate::fighter::control::ability_ui(w, f, 0, true, false);
    }
    true
}

pub(crate) fn tornado_construct(w: &World, projectile: &mut crate::actors::Projectile) {
    let Some(owner) = projectile.owner else { return };
    if w.fighter(owner).ch != KEY || !crate::combat::buffs::has_buff(w, owner, WIND) {
        return;
    }
    let flight = if projectile.vx < 0.0 { -1.0 } else { 1.0 };
    projectile.ext = crate::actors::projectile::ProjectileExt::MarcelineTornado { owner, flight };
    projectile.vx = flight * 1450.0;
    projectile.vy = 0.0;
    projectile.max_speed = 1450.0;
    projectile.scale *= 1.45;
    projectile.spawn_scale = Some(projectile.scale);
    projectile.hit_radius *= 1.45;
    projectile.hit.knock_back_direction = Some(crate::combat::DataVec { x: Some(0.82), y: Some(0.57), z: None });
    projectile.hit.hit_stun_mult = Some(1.3);
    projectile.max_life = Some(3.6);
    crate::actors::projectile::update_max_lifetime(projectile, 3.6, 1);
}

pub(crate) fn tornado_step(w: &mut World, id: crate::actors::ProjectileId) -> bool {
    use crate::actors::projectile::ProjectileExt;
    let Some(p) = w.actors.projectiles.get_mut(id) else { return false };
    let ProjectileExt::MarcelineTornado { owner, flight } = p.ext else { return false };
    if p.owner == Some(owner) && p.reflect.is_none() && p.age >= 54 {
        p.vx += crate::math::max(crate::math::min(-flight * 1450.0 - p.vx, 175.0), -175.0);
        p.vy = 0.0;
    }
    false
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    enter(
        registry,
        &[
            kind(
                BuffClass::MarcelineEmpress,
                BuffHooks { begin: Some(empress_begin), tick: Some(empress_tick), ..BuffHooks::default() },
                None,
            ),
            kind(
                BuffClass::MarcelineBard,
                BuffHooks { begin: Some(bard_begin), tick: Some(bard_tick), ..BuffHooks::default() },
                None,
            ),
            kind(BuffClass::MarcelineWindTunnels, BuffHooks { begin: Some(wind_begin), ..BuffHooks::default() }, None),
        ],
    )
}
