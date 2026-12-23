//! The Modded Perks whose logic the port already had: each one's effect, in a match with the rule on, against the
//! same match without the perk. Without a store they check nothing.

use mvs_data::modded::ModdedPerks;
use mvs_sim::chars::finn::gem::spawn_gem;
use mvs_sim::combat::buffs::{buff_of, spawn_buff};
use mvs_sim::combat::defense::{ArmorPack, add_armor_pack};
use mvs_sim::combat::hits::apply_hit;
use mvs_sim::combat::packet::HitPacket;
use mvs_sim::fighter::moves::V2;
use mvs_sim::fighter::{FighterId, actor_y};
use mvs_sim::input::NO_INPUT;
use mvs_sim::setup::{MatchPlayer, MatchSetup, TeamStyle};
use mvs_sim::{InputState, Real, World, name};
use mvs_sim_trace::harness::{self, Harness};

/// A landed rule-on match: `owner` (team 0, with `perk` or none), its ally, two enemies.
fn fresh(owner: &str, perk: Option<&str>) -> Option<Harness> {
    let player = |c: &str, team, perk: Option<&str>| MatchPlayer {
        character: Some(c.to_owned()),
        team: Some(team),
        perks: perk.iter().map(|&p| p.to_owned()).collect(),
        ..MatchPlayer::default()
    };
    let setup = MatchSetup {
        players: vec![
            player(owner, 0, perk),
            player("shaggy", 0, None),
            player("shaggy", 1, None),
            player("shaggy", 1, None),
        ],
        team_style: TeamStyle::TwoVsTwo,
        ..MatchSetup::default()
    };
    let package: ModdedPerks = serde_json::from_str(include_str!("../../../packages/modded-perks.json")).unwrap();
    let mut h = harness::fresh_edited(&setup, 1, mvs_sim_trace::TRACE_STAGE, |d| d.modded = Some(package))?;
    for _ in 0..90 {
        h.step(&[NO_INPUT; 4]);
    }
    Some(h)
}

fn put(w: &mut World, f: FighterId, x: Real, y: Real) {
    let b = &mut w.fighter_mut(f).body;
    (b.x, b.prev_x, b.y, b.prev_y) = (x, x, y, y);
}

/// Fighter `n` put `d` in front of the owner.
fn front(h: &mut Harness, n: usize, d: Real) {
    let (a, b) = (h.fighter(0), h.fighter(n));
    let body = &h.w.fighter(a).body;
    let (x, y, side) = (body.x, body.y, body.facing_dir);
    put(&mut h.w, b, x + side * d, y);
}

fn special(h: &Harness, x: Real, y: Real) -> Vec<InputState> {
    let side = h.w.fighter(h.fighter(0)).body.facing_dir;
    let mut i = vec![NO_INPUT; 4];
    i[0] = InputState { x: x * side, y, special: true, ..NO_INPUT };
    i
}

/// Whether `seen` holds on any tick after one of the owner's specials (each direction, tapped and held, the ally at
/// several distances, on the ground and in the air).
fn any_special(owner: &str, perk: Option<&str>, seen: fn(&Harness) -> bool) -> Option<Option<String>> {
    for (x, y) in [(0.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
        for (hold, ally, air) in
            [(3, 150.0, false), (50, 150.0, false), (3, 400.0, false), (3, 700.0, false), (3, 250.0, true)]
        {
            let mut h = fresh(owner, perk)?;
            if air {
                let f = h.fighter(0);
                let (bx, by) = (h.w.fighter(f).body.x, h.w.fighter(f).body.y);
                put(&mut h.w, f, bx, by + 500.0);
            }
            front(&mut h, 1, ally);
            for t in 0..300 {
                let again = (40..43).contains(&t);
                let mut i = if t < hold || again { special(&h, x, y) } else { vec![NO_INPUT; 4] };
                // the ally jumps about, onto whatever was built
                i[1].jump = owner == "jake" && t % 40 < 8;
                h.step(&i);
                if seen(&h) {
                    return Some(Some(format!("special x {x} y {y}, held {hold}, ally {ally}, air {air}, tick {t}")));
                }
            }
        }
    }
    Some(None)
}

fn only_with(owner: &str, perk: &str, seen: fn(&Harness) -> bool) {
    let Some(with) = any_special(owner, Some(perk), seen) else { return };
    println!("{perk}: {with:?}");
    assert!(with.is_some(), "{perk}: its effect never showed");
    assert_eq!(any_special(owner, None, seen).unwrap(), None, "{perk}: the effect shows without it");
}

fn has_actor(h: &Harness, part: &str) -> bool {
    let w = &h.w;
    w.actors.projectiles.iter().any(|(_, p)| w.names.str(p.cls).contains(part))
        || w.actors.actors.iter().any(|(_, a)| w.names.str(a.cls).contains(part))
}

#[test]
fn bubble_takes_the_field_that_follows() {
    only_with("blackadam", "Perk_C021_Bubble", |h| has_actor(h, "ForceField_Perk"));
}

#[test]
fn wrecking_ball_hangs_on_the_pulled_ally() {
    only_with("creature", "Perk_Creature_WreckingBall", |h| has_actor(h, "Creature_WreckingBall_C"));
}

#[test]
fn gem_boost_pulses() {
    let run = |perk: Option<&str>| {
        let mut h = fresh("finn", perk)?;
        let f = h.fighter(0);
        spawn_buff(&mut h.w, f, name!("FinnTreasureBuff_C"), 0.0, Some(20), Some(f), false, None);
        let (x, y) = (h.w.fighter(f).body.x, actor_y(&h.w, f));
        spawn_gem(&mut h.w, f, x + 200.0, y + 200.0, (0.0, 0.0), 0.0, 0.0, false)?;
        let mut pulsed = false;
        for _ in 0..240 {
            h.step(&[NO_INPUT; 4]);
            pulsed |= has_actor(&h, "FinnGemBoostBlast_C");
        }
        Some(pulsed)
    };
    let (Some(on), Some(off)) = (run(Some("Perk_Finn_GemBoost")), run(None)) else { return };
    assert_eq!((on, off), (true, false));
}

#[test]
fn tornado_reflects() {
    only_with("taz", "Perk_C015_TornadoReflect", |h| {
        let f = h.fighter(0);
        buff_of(&h.w, f, name!("Buff_C015Tornado_C")).is_some()
            && h.w.fighter(f).invuln.light_projectile_armor == Some(true)
    });
}

#[test]
fn safety_net_gives_an_ally_air_moves() {
    only_with("jake", "Perk_Jake_SafetyNet", |h| buff_of(&h.w, h.fighter(1), name!("Buff_AirSuperiority_C")).is_some());
}

/// Batman's bomb on an enemy held in the air: with the perk it is thrown down.
#[test]
fn bomb_down_spike_knocks_down() {
    let run = |perk: Option<&str>| {
        let mut h = fresh("batman", perk)?;
        let (bat, foe) = (h.fighter(0), h.fighter(2));
        spawn_buff(&mut h.w, foe, name!("Buff_DelayKnockUp_C"), 3.0, None, Some(bat), false, None);
        let (mut bombed, mut low, mut high, mut after) = (false, 0.0 as Real, 0.0 as Real, 0);
        for _ in 0..400 {
            let now = buff_of(&h.w, foe, name!("Buff_DelayKnockUp_C")).is_some();
            if now {
                bombed = true;
                let x = h.w.fighter(foe).body.x;
                put(&mut h.w, foe, x, 700.0);
                h.w.fighter_mut(foe).body.vy = 0.0;
            }
            h.step(&[NO_INPUT; 4]);
            if bombed && !now {
                let vy = h.w.fighter(foe).body.vy;
                (low, high, after) = (low.min(vy), high.max(vy), after + 1);
                if after == 30 {
                    break;
                }
            }
        }
        println!("{perk:?}: vy {low} .. {high}");
        assert!(bombed, "no bomb");
        Some((low, high))
    };
    let (Some(on), Some(off)) = (run(Some("Perk_Batman_BombDownSpike")), run(None)) else { return };
    assert!(on.0 < -500.0 && off.1 > 500.0, "down with the perk, up without: {on:?} {off:?}");
}

/// Fighter 0's direct hit on fighter 2.
fn hit(h: &mut Harness, damage: Real) {
    let (att, vic) = (h.fighter(0), h.fighter(2));
    let p = HitPacket {
        damage: Some(damage),
        base_knock_back: Some(1000.0),
        knock_back_scaling: Some(10.0),
        hit_stun_mult: Some(1.0),
        hit_pause_time: Some(0.1),
        armor_pierce: Some(false),
        ..HitPacket::default()
    };
    h.w.fighter_mut(att).montages.montage_hit = false;
    let at = V2 { x: h.w.fighter(vic).body.x, y: actor_y(&h.w, vic) };
    apply_hit(&mut h.w, att, vic, &p, 0.0, 1, name!("None"), at, false, None);
}

/// From behind, whichever way both face (the beta's graph reads "behind" wrongly facing right: fixed with the rule).
#[test]
fn backstab_hurts_more_from_behind() {
    let run = |perk: Option<&str>, side: Real, behind: bool| {
        let mut h = fresh("shaggy", perk)?;
        let (att, vic) = (h.fighter(0), h.fighter(2));
        let y = h.w.fighter(att).body.y;
        // far left of the stage's middle, where the beta's own reading fails facing right
        let x = -600.0;
        put(&mut h.w, att, x, y);
        put(&mut h.w, vic, x + if behind { side * 150.0 } else { -side * 150.0 }, y);
        h.w.fighter_mut(att).body.facing_dir = side;
        h.w.fighter_mut(vic).body.facing_dir = side;
        hit(&mut h, 10.0);
        Some(h.w.fighter(vic).stats.damage)
    };
    let perk = Some("Perk_General_BackStab");
    for side in [-1.0, 1.0] {
        let (Some(back), Some(plain), Some(front)) =
            (run(perk, side, true), run(None, side, true), run(perk, side, false))
        else {
            return;
        };
        println!("BackStab facing {side}: behind {back}, without {plain}, in front {front}");
        assert!(back > plain + 0.5, "facing {side}: more from behind");
        assert_eq!(front, plain, "facing {side}: nothing from the front");
    }
}

#[test]
fn inevitable_breaks_armor_from_110() {
    let run = |perk: Option<&str>, damage: Real| {
        let mut h = fresh("shaggy", perk)?;
        front(&mut h, 2, 150.0);
        let vic = h.fighter(2);
        h.w.fighter_mut(vic).stats.damage = damage;
        add_armor_pack(&mut h.w, vic, &ArmorPack { kind: name!("Armor"), amount: 9999.0, ..ArmorPack::default() });
        hit(&mut h, 4.0);
        Some(h.w.fighter(vic).armor.armor_packs.is_empty())
    };
    let perk = Some("Perk_General_Inevitable");
    let (Some(at), Some(under), Some(without)) = (run(perk, 111.0), run(perk, 109.0), run(None, 121.0)) else { return };
    assert_eq!((at, under, without), (true, false, false));
}

/// Batman's neutral attack: the batarang's top speed out, how long until it turns back, and what it does to an enemy.
fn throw(perk: Option<&str>, enemy_at: Option<Real>) -> Option<(Real, usize, Real)> {
    let mut h = fresh("batman", perk)?;
    for n in 1..4 {
        let (f, y) = (h.fighter(n), h.w.fighter(h.fighter(n)).body.y);
        put(&mut h.w, f, -2000.0 - 100.0 * crate_real(n), y + 3000.0);
    }
    if let Some(d) = enemy_at {
        front(&mut h, 2, d);
    }
    let foe = h.fighter(2);
    let (mut fast, mut turned, mut born) = (0.0 as Real, 0, None);
    for t in 0..200 {
        let mut i = vec![NO_INPUT; 4];
        i[0].attack = t < 3;
        h.step(&i);
        let w = &h.w;
        let item = w.actors.items.iter().find(|(_, i)| w.names.str(i.cls) == "Item_BatarangV2_C");
        let Some((_, it)) = item else { continue };
        let start = *born.get_or_insert((t, it.vx.signum()));
        if turned == 0 {
            fast = fast.max(it.vx.abs());
        }
        if turned == 0 && it.vx * start.1 <= 0.0 {
            turned = t - start.0;
        }
    }
    assert!(born.is_some(), "no batarang");
    Some((fast, turned, h.w.fighter(foe).stats.damage))
}

fn crate_real(n: usize) -> Real {
    n as u8 as Real
}

#[test]
fn batarang_control_is_slower_longer_and_stronger() {
    let perk = Some("Perk_Batman_IncreasedBatarangControl");
    let (Some(on), Some(off)) = (throw(perk, None), throw(None, None)) else { return };
    let (hit_on, hit_off) = (throw(perk, Some(400.0)).unwrap().2, throw(None, Some(400.0)).unwrap().2);
    println!(
        "batarang: speed {} / {}, turns after {} / {} ticks, damage {hit_on} / {hit_off}",
        on.0, off.0, on.1, off.1
    );
    assert!((on.0 / off.0 - 0.7).abs() < 0.02, "30% slower: {} {}", on.0, off.0);
    assert!(on.1 > off.1 + 15, "out longer: {} {}", on.1, off.1);
    assert_eq!((hit_on, hit_off), (7.0, 5.0));
}
