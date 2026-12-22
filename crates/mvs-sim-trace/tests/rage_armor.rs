//! (the fork's own) Jason's rage armor (`chars::jason::undying`): an armor-breaking hit does not break it, and a hit it
//! absorbs pauses neither fighter but still lands. On fresh Worlds of a store that holds Jason (CONTENT_STORE); with
//! another store they check nothing.

use mvs_sim::actors::ActorRef;
use mvs_sim::chars::jason::state::jason_mut;
use mvs_sim::chars::jason::undying::{has_undying, is_rage_armor};
use mvs_sim::combat::buffs::{buff_of, end_buff, spawn_buff};
use mvs_sim::combat::defense::{ArmorPack, add_armor_pack};
use mvs_sim::combat::hits::{apply_hit, apply_level_hit, apply_projectile_hit, dealer};
use mvs_sim::combat::packet::HitPacket;
use mvs_sim::fighter::moves::V2;
use mvs_sim::fighter::{FighterId, actor_y};
use mvs_sim::input::NO_INPUT;
use mvs_sim::setup::{MatchPlayer, MatchSetup};
use mvs_sim::world::World;
use mvs_sim::{Real, name};
use mvs_sim_trace::harness::{self, Harness};

/// `attacker` of team `att_team` and Jason of team 1 in his Undying, ten ticks in; None without Jason in the store.
fn raging_by(attacker: &str, att_team: u8) -> Option<(Harness, FighterId, FighterId)> {
    let store = mvs_store::Store::open(mvs_store::dev_store_dir()).ok()?;
    if mvs_data::GameData::load(&store, &["jason"], "trainingroomsmall").is_err() {
        eprintln!("no Jason in the store: skipped");
        return None;
    }
    let player = |c: &str, t| MatchPlayer { character: Some(c.to_owned()), team: Some(t), ..MatchPlayer::default() };
    let setup = MatchSetup { players: vec![player(attacker, att_team), player("jason", 1)], ..MatchSetup::default() };
    let mut h = harness::fresh(&setup, 1)?;
    for _ in 0..10 {
        h.step(&[NO_INPUT; 2]);
    }
    let (att, vic) = (h.w.players[0], h.w.players[1]);
    jason_mut(&mut h.w, vic).expect("Jason").undying_charge = 1.0;
    spawn_buff(&mut h.w, vic, name!("Buff_Jason_Undying_C"), 8.0, None, Some(vic), false, None);
    let start = (has_undying(&h.w, vic), rage(&h.w, vic), gray(&h.w, vic));
    assert!(start.0 && start.1 && start.2 > 10.0, "he starts in the rage: {start:?}");
    Some((h, att, vic))
}

fn raging(att_team: u8) -> Option<(Harness, FighterId, FighterId)> {
    raging_by("shaggy", att_team)
}

fn rage(w: &World, f: FighterId) -> bool {
    w.fighter(f).armor.armor_packs.iter().any(|p| is_rage_armor(p.kind))
}

fn gray(w: &World, f: FighterId) -> Real {
    w.fighter(f).stats.temp_health.iter().map(|p| p.amount).sum()
}

fn packet(damage: Real, pierce: bool) -> HitPacket {
    HitPacket {
        damage: Some(damage),
        base_knock_back: Some(1000.0),
        knock_back_scaling: Some(10.0),
        hit_stun_mult: Some(1.0),
        hit_pause_time: Some(0.2),
        armor_pierce: Some(pierce),
        ..HitPacket::default()
    }
}

fn hit(w: &mut World, att: FighterId, vic: FighterId, p: &HitPacket) {
    w.fighter_mut(att).montages.montage_hit = false;
    let at = V2 { x: w.fighter(vic).body.x, y: actor_y(w, vic) };
    apply_hit(w, att, vic, p, 0.0, 1, name!("None"), at, false, None);
}

fn pauses(w: &World, a: FighterId, b: FighterId) -> [Real; 2] {
    [a, b].map(|f| w.fighter(f).hit.hitpause.max(w.fighter(f).hit.queued_hit_pause))
}

#[test]
fn an_absorbed_hit_pauses_no_one_and_lands() {
    for pierce in [false, true] {
        let Some((mut h, att, vic)) = raging(0) else { return };
        let before = gray(&h.w, vic);
        let w = &mut h.w;
        hit(w, att, vic, &packet(4.0, pierce));
        assert!(rage(w, vic) && has_undying(w, vic), "pierce {pierce}: the rage holds");
        assert!(gray(w, vic) < before, "pierce {pierce}: the gray health takes it");
        assert_eq!(pauses(w, att, vic), [0.0, 0.0], "pierce {pierce}");
        assert!(w.fighter(att).montages.montage_hit, "pierce {pierce}: the attacker can cancel on it");
    }
}

#[test]
fn the_hit_that_empties_the_gray_health_pauses_no_one_and_ends_the_rage() {
    let Some((mut h, att, vic)) = raging(0) else { return };
    let damage = gray(&h.w, vic) * 3.0;
    hit(&mut h.w, att, vic, &packet(damage, true));
    assert!(!rage(&h.w, vic) && !has_undying(&h.w, vic));
    assert_eq!(pauses(&h.w, att, vic), [0.0, 0.0]);
    // the next one is an ordinary hit
    hit(&mut h.w, att, vic, &packet(4.0, false));
    assert!(pauses(&h.w, att, vic).iter().all(|p| *p > 0.0));
}

#[test]
fn another_armor_still_breaks_and_pauses() {
    let Some((mut h, att, vic)) = raging(0) else { return };
    let w = &mut h.w;
    let kind = name!("Armor");
    let pack = ArmorPack { kind, amount: 9999.0, ..ArmorPack::default() };
    // on the Shaggy alone: held by an ordinary hit, which pauses both; broken by a piercing one
    add_armor_pack(w, att, &pack);
    hit(w, vic, att, &packet(4.0, false));
    assert!(!w.fighter(att).armor.armor_packs.is_empty());
    assert!(pauses(w, att, vic)[0] > 0.0);
    hit(w, vic, att, &packet(4.0, true));
    assert!(w.fighter(att).armor.armor_packs.is_empty());
    // beside the rage: the other pack breaks, the rage stays
    add_armor_pack(w, vic, &pack);
    hit(w, att, vic, &packet(4.0, true));
    let kinds: Vec<_> = w.fighter(vic).armor.armor_packs.iter().map(|p| p.kind).collect();
    assert!(kinds.len() == 1 && is_rage_armor(kinds[0]));
}

#[test]
fn a_projectile_and_a_stage_hit_pause_no_one() {
    let Some((mut h, att, vic)) = raging_by("morty", 0) else { return };
    let w = &mut h.w;
    let (x, y) = (w.fighter(vic).body.x, actor_y(w, vic));
    let cls = w.lit("C019_CookGrenade_C");
    let dir = [Some(1.0), Some(0.0), Some(0.0)];
    let shot = mvs_sim::world::spawning::comp_spawn_projectile(w, att, cls, x, y, dir, 0.0, 0.0, None).expect("a shot");
    let before = gray(w, vic);
    let at = V2 { x, y };
    let d = dealer(w, ActorRef::Projectile(shot));
    apply_projectile_hit(w, &d, vic, &packet(2.0, true), &[], at, None, &[], 0.0);
    let after = gray(w, vic);
    assert!(rage(w, vic) && after < before);
    assert_eq!(pauses(w, att, vic), [0.0, 0.0]);
    assert!(w.actors.projectiles.get(shot).is_none_or(|p| p.hit_pause.is_none()));
    let dir = V2 { x: 1.0, y: 0.0 };
    apply_level_hit(w, ActorRef::Projectile(shot), cls, vic, &packet(2.0, true), at, dir, &[]);
    assert!(rage(w, vic) && gray(w, vic) < after);
    assert_eq!(pauses(w, att, vic), [0.0, 0.0]);
    // without the rage the same shot pauses him
    let undying = buff_of(w, vic, name!("Buff_Jason_Undying_C")).expect("his Undying");
    end_buff(w, vic, undying);
    assert!(!rage(w, vic));
    apply_projectile_hit(w, &d, vic, &packet(2.0, false), &[], at, None, &[], 0.0);
    assert!(pauses(w, att, vic)[1] > 0.0);
}

#[test]
fn a_team_mates_hit_goes_past_it() {
    let Some((mut h, att, vic)) = raging(1) else { return };
    hit(&mut h.w, att, vic, &packet(4.0, false));
    assert!(rage(&h.w, vic));
    assert!(pauses(&h.w, att, vic).iter().all(|p| *p > 0.0), "his armor passes it: the pause is the hit's own");
}
