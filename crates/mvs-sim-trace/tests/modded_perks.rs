//! The Modded Perks package: its numbers over the data and the perks whose logic the beta never shipped, each
//! against the same match without it. The package's entry is its source file's. On fresh
//! Worlds; without a store they check nothing.

use mvs_data::modded::ModdedPerks;
use mvs_data::value::{Props, Value};
use mvs_sim::combat::BuffRef;
use mvs_sim::combat::buffs::set_buff_values;
use mvs_sim::fighter::FighterId;
use mvs_sim::input::NO_INPUT;
use mvs_sim::setup::{MatchPlayer, MatchSetup, TeamStyle};
use mvs_sim::snapshot::SnapshotRing;
use mvs_sim::state::hash_of;
use mvs_sim::{InputState, Real, World};
use mvs_sim_trace::harness::{self, Harness};

/// A landed World: (character, team, perks) per player.
fn fresh(players: &[(&str, u8, &[&str])], installed: bool) -> Option<Harness> {
    let style = if players.len() == 2 { TeamStyle::OneVsOne } else { TeamStyle::TwoVsTwo };
    let s = MatchSetup {
        players: players
            .iter()
            .map(|&(c, t, perks)| MatchPlayer {
                character: Some(c.to_owned()),
                team: Some(t),
                bot: false,
                perks: perks.iter().map(|&p| p.to_owned()).collect(),
                ..MatchPlayer::default()
            })
            .collect(),
        team_style: style,
        ..MatchSetup::default()
    };
    let package: ModdedPerks = serde_json::from_str(include_str!("../../../packages/modded-perks.json")).unwrap();
    let mut h = harness::fresh_edited(&s, 1, mvs_sim_trace::TRACE_STAGE, |d| d.modded = installed.then_some(package))?;
    idle(&mut h, 90);
    Some(h)
}

fn idle(h: &mut Harness, ticks: usize) {
    let none = vec![NO_INPUT; h.w.players.len()];
    for _ in 0..ticks {
        h.step(&none);
    }
}

fn put(w: &mut World, f: FighterId, x: Real, y: Real) {
    let b = &mut w.fighter_mut(f).body;
    (b.x, b.prev_x, b.y, b.prev_y) = (x, x, y, y);
}

/// Fighter `n` put `d` in front of fighter `of`.
fn face(h: &mut Harness, of: usize, n: usize, d: Real) {
    let (a, b) = (h.fighter(of), h.fighter(n));
    let body = &h.w.fighter(a).body;
    let (x, y, side) = (body.x, body.y, body.facing_dir);
    put(&mut h.w, b, x + side * d, y);
}

/// Fighter `by` jabs; steps until `victim`'s damage changes (at most 40 ticks).
fn jab(h: &mut Harness, by: usize, victim: usize) {
    let v = h.fighter(victim);
    let before = h.w.fighter(v).stats.damage;
    for t in 0..40 {
        let mut i = vec![NO_INPUT; h.w.players.len()];
        if t < 4 {
            i[by] = InputState { attack: true, ..NO_INPUT };
        }
        h.step(&i);
        if h.w.fighter(v).stats.damage != before {
            return;
        }
    }
    panic!("the attack by {by} missed");
}

fn damage(h: &Harness, n: usize) -> Real {
    h.w.fighter(h.fighter(n)).stats.damage
}

fn hitstun(h: &Harness, n: usize) -> Real {
    h.w.fighter(h.fighter(n)).hit.hitstun
}

fn set_damage(h: &mut Harness, n: usize, d: Real) {
    let f = h.fighter(n);
    h.w.fighter_mut(f).stats.damage = d;
}

fn num(p: &Props, key: &str) -> f64 {
    p.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

#[test]
fn the_package_writes_the_mods_numbers() {
    let players: [(&str, u8, &[&str]); 2] = [("creature", 0, &[]), ("finn", 1, &[])];
    let (Some(on), Some(off)) = (fresh(&players, true), fresh(&players, false)) else { return };
    let need = |h: &Harness| num(&h.w.data.perks.buffs["Buff_Inevitable_C"], "DamageRequired");
    assert_eq!((need(&on), need(&off)), (120.0, 135.0));
    let ball = |h: &Harness| {
        let c = &h.w.data.chars["creature"];
        let own = c.perks.as_ref().and_then(|p| p.actors.as_ref()).and_then(|m| m.get("Creature_WreckingBall_C"));
        let a = own.or_else(|| c.fighter.actors.as_ref()?.get("Creature_WreckingBall_C")).expect("the ball");
        let Some(Value::Obj(hit)) = a.p.get("HitBoxDamage") else { panic!("no hit") };
        let Some(Value::Obj(sphere)) = a.components.get("Hitbox") else { panic!("no sphere") };
        (num(hit, "Damage"), num(sphere, "SphereRadius"))
    };
    assert_eq!((ball(&on), ball(&off)), ((7.0, 300.0), (5.0, 225.0)));
    let gem = |h: &Harness| {
        let a = &h.w.data.chars["finn"].fighter.actors.as_ref().unwrap()["FinnGemBoostBlast_C"];
        let Some(Value::Obj(sphere)) = a.components.get("HitBox") else { panic!("no sphere") };
        num(sphere, "SphereRadius")
    };
    assert_eq!((gem(&on), gem(&off)), (60.0, 400.0));
}

/// The clamp on a jab: its hitstun is under the data's 1 s, so the live buff's clamp is written shorter.
#[test]
fn back_to_reality_cuts_a_long_hitstun() {
    let players: [(&str, u8, &[&str]); 2] = [("shaggy", 0, &[]), ("shaggy", 1, &["Perk_General_BackToReality"])];
    let run = |installed| {
        let mut h = fresh(&players, installed)?;
        let v = h.fighter(1);
        let serial = h.w.fighter(v).buffs.buffs[0].serial;
        let clamp = [("Hitstun Clamp".to_owned(), Value::Num(0.3))].into_iter().collect();
        set_buff_values(&mut h.w, BuffRef { fighter: v, serial }, &clamp);
        face(&mut h, 0, 1, 150.0);
        jab(&mut h, 0, 1);
        Some(hitstun(&h, 1))
    };
    let (Some(on), Some(off)) = (run(true), run(false)) else { return };
    assert!(off > 19.0, "longer than the clamp without the package, got {off}");
    assert!(on <= 19.0, "cut to the clamp, got {on}");
}

#[test]
fn regroup_hastes_a_runner_toward_an_ally() {
    let players: [(&str, u8, &[&str]); 4] =
        [("shaggy", 0, &["Perk_General_Regroup"]), ("shaggy", 0, &[]), ("shaggy", 1, &[]), ("shaggy", 1, &[])];
    let run = |installed, away: bool| {
        let mut h = fresh(&players, installed)?;
        let a = h.fighter(0);
        let x = h.w.fighter(a).body.x;
        let dir: Real = if x < 0.0 { 1.0 } else { -1.0 };
        let y = h.w.fighter(a).body.y;
        let ally = h.fighter(1);
        put(&mut h.w, ally, x + if away { -dir * 500.0 } else { dir * 1600.0 }, y);
        for _ in 0..24 {
            let mut i = vec![NO_INPUT; 4];
            i[0] = InputState { x: dir, ..NO_INPUT };
            h.step(&i);
        }
        Some(h.w.fighter(a).body.vx.abs())
    };
    let (Some(on), Some(off), Some(away)) = (run(true, false), run(false, false), run(true, true)) else { return };
    assert!(on > off * 1.04, "faster toward the ally: {on} {off}");
    assert!(away < off * 1.01, "no haste running away: {away} {off}");
}

#[test]
fn revenge_heals_on_the_next_hit() {
    let players: [(&str, u8, &[&str]); 2] = [("shaggy", 0, &["Perk_General_Revenge"]), ("shaggy", 1, &[])];
    let run = |installed| {
        let mut h = fresh(&players, installed)?;
        set_damage(&mut h, 0, 0.0);
        face(&mut h, 1, 0, 150.0);
        jab(&mut h, 1, 0);
        idle(&mut h, 40);
        let hurt = damage(&h, 0);
        face(&mut h, 0, 1, 150.0);
        jab(&mut h, 0, 1);
        Some(hurt - damage(&h, 0))
    };
    let (Some(on), Some(off)) = (run(true), run(false)) else { return };
    assert_eq!((on, off), (1.0, 0.0));
}

/// The hit back comes 1.5 s after the knock back: past the 1 s alone, inside the 2 s with an ally's copy.
#[test]
fn an_allys_revenge_gives_a_second_more() {
    let perk: &[&str] = &["Perk_General_Revenge"];
    let run = |ally: &'static [&'static str], wait: usize| {
        let players: [(&str, u8, &[&str]); 4] =
            [("shaggy", 0, perk), ("shaggy", 0, ally), ("shaggy", 1, &[]), ("shaggy", 1, &[])];
        let mut h = fresh(&players, true)?;
        set_damage(&mut h, 0, 0.0);
        face(&mut h, 2, 0, 150.0);
        jab(&mut h, 2, 0);
        idle(&mut h, wait);
        let hurt = damage(&h, 0);
        face(&mut h, 0, 2, 150.0);
        jab(&mut h, 0, 2);
        Some(hurt - damage(&h, 0))
    };
    let (Some(alone), Some(both), Some(late)) = (run(&[], 80), run(perk, 80), run(perk, 140)) else { return };
    assert_eq!((alone, both, late), (0.0, 1.0, 0.0));
    let data = fresh(&[("shaggy", 0, perk), ("shaggy", 1, &[])], true).unwrap().w.data;
    println!("revenge window {} s", num(&data.perks.buffs["Buff_Revenge_C"], "DecayRate"));
}

#[test]
fn aggro_starts_low_and_grows() {
    let players: [(&str, u8, &[&str]); 2] = [("shaggy", 0, &["Perk_General_Aggro"]), ("shaggy", 1, &[])];
    let run = |installed| {
        let mut h = fresh(&players, installed)?;
        set_damage(&mut h, 1, 60.0);
        let mut dealt = Vec::new();
        for _ in 0..2 {
            face(&mut h, 0, 1, 150.0);
            let before = damage(&h, 1);
            jab(&mut h, 0, 1);
            dealt.push(damage(&h, 1) - before);
            idle(&mut h, 45);
        }
        Some(dealt)
    };
    let (Some(on), Some(off)) = (run(true), run(false)) else { return };
    assert_eq!(on[0], off[0], "the low end, the data's own 0.8");
    assert!(on[1] > off[1] * 1.05, "up after a hit: {on:?} {off:?}");
}

#[test]
fn elven_reflexes_catches_a_reeling_ally() {
    let players: [(&str, u8, &[&str]); 4] =
        [("shaggy", 0, &["Perk_General_Catch"]), ("shaggy", 0, &[]), ("shaggy", 1, &[]), ("shaggy", 1, &[])];
    let run = |installed| {
        let mut h = fresh(&players, installed)?;
        let owner = h.fighter(0);
        let ally = h.fighter(1);
        set_damage(&mut h, 1, 200.0);
        face(&mut h, 2, 1, 150.0);
        jab(&mut h, 2, 1);
        idle(&mut h, 12);
        let (ax, ay) = (h.w.fighter(ally).body.x, h.w.fighter(ally).body.y);
        put(&mut h.w, owner, ax, ay);
        idle(&mut h, 1);
        Some(hitstun(&h, 1))
    };
    let (Some(on), Some(off)) = (run(true), run(false)) else { return };
    assert!(off > 0.0, "still reeling without the package");
    assert_eq!(on, 0.0, "caught");
}

#[test]
fn without_the_package_nothing_changes() {
    let players: [(&str, u8, &[&str]); 2] = [("finn", 0, &["Perk_General_Revenge"]), ("shaggy", 1, &[])];
    let Some(mut h) = fresh(&players, false) else { return };
    assert_eq!(num(&h.w.data.perks.buffs["Buff_Inevitable_C"], "DamageRequired"), 135.0);
    face(&mut h, 0, 1, 100.0);
    jab(&mut h, 1, 0);
    idle(&mut h, 40);
    set_damage(&mut h, 0, 20.0);
    face(&mut h, 0, 1, 100.0);
    jab(&mut h, 0, 1);
    assert_eq!(damage(&h, 0), 20.0);
}

type Loadout = [(&'static str, u8, &'static [&'static str]); 4];

/// All fourteen perks, the general ones also on an ally.
const MATCHES: [Loadout; 2] = [
    [
        (
            "batman",
            0,
            &["Perk_Batman_BombDownSpike", "Perk_General_BackStab", "Perk_General_Aggro", "Perk_General_Revenge"],
        ),
        (
            "creature",
            0,
            &["Perk_Creature_WreckingBall", "Perk_General_BackStab", "Perk_General_Aggro", "Perk_General_Regroup"],
        ),
        (
            "finn",
            1,
            &["Perk_Finn_GemBoost", "Perk_General_Catch", "Perk_General_Inevitable", "Perk_General_BackToReality"],
        ),
        ("jake", 1, &["Perk_Jake_SafetyNet", "Perk_General_Catch", "Perk_General_Inevitable", "Perk_General_Revenge"]),
    ],
    [
        (
            "blackadam",
            0,
            &["Perk_C021_Bubble", "Perk_General_Regroup", "Perk_General_Catch", "Perk_General_BackToReality"],
        ),
        (
            "taz",
            0,
            &["Perk_C015_TornadoReflect", "Perk_General_Regroup", "Perk_General_Catch", "Perk_General_BackToReality"],
        ),
        ("bugs", 1, &["Perk_General_Aggro", "Perk_General_BackStab"]),
        ("batman", 1, &["Perk_Batman_IncreasedBatarangControl", "Perk_General_Aggro", "Perk_General_Inevitable"]),
    ],
];

const TICKS: usize = 3600;

/// Tick `t`'s inputs: each fighter goes for an enemy and presses at random; the same for the same `t`.
fn brawl(h: &Harness, t: usize) -> Vec<InputState> {
    (0..4)
        .map(|n| {
            let mut r = ((t / 6) as u64 * 4 + n as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            r ^= r >> 29;
            let me = &h.w.fighter(h.fighter(n)).body;
            let foe = &h.w.fighter(h.fighter((n + 2) % 4)).body;
            let toward: Real = if foe.x < me.x { -1.0 } else { 1.0 };
            let press = t % 6 < 3;
            InputState {
                x: if r.is_multiple_of(5) { -toward } else { toward },
                y: if r.is_multiple_of(7) {
                    -1.0
                } else if r % 7 == 1 {
                    1.0
                } else {
                    0.0
                },
                attack: press && (r >> 8).is_multiple_of(2),
                special: press && (r >> 12).is_multiple_of(4),
                jump: press && (r >> 16).is_multiple_of(6),
                dodge: press && (r >> 20).is_multiple_of(12),
                ..NO_INPUT
            }
        })
        .collect()
}

/// Steps ticks `from..to`, throwing one fighter out every 10 s; the state hash after each.
fn run_span(h: &mut Harness, from: usize, to: usize) -> Vec<u64> {
    (from..to)
        .map(|t| {
            if t % 600 == 599 {
                let f = h.fighter((t / 600) % 4);
                put(&mut h.w, f, 100_000.0, 0.0);
            }
            let i = brawl(h, t);
            h.step(&i);
            hash_of(&h.w)
        })
        .collect()
}

#[test]
fn every_perk_replays_and_rolls_back() {
    for players in MATCHES {
        let (Some(mut a), Some(mut b)) = (fresh(&players, true), fresh(&players, true)) else { return };
        let mut ring = SnapshotRing::new(1, &a.w);
        let mut dealt = 0.0;
        let (mut out, mut back) = ([false; 4], [false; 4]);
        for from in (0..TICKS).step_by(120) {
            ring.save(0, &a.w);
            let first = run_span(&mut a, from, from + 120);
            assert!(ring.load(0, &mut a.w));
            assert_eq!(run_span(&mut a, from, from + 120), first, "rollback from tick {from}");
            assert_eq!(run_span(&mut b, from, from + 120), first, "a second World from tick {from}");
            dealt = (0..4).map(|n| damage(&a, n)).fold(dealt, |m: Real, d| m.max(d));
            for n in 0..4 {
                let dead = a.w.fighter(a.fighter(n)).life.dead != 0.0;
                back[n] |= out[n] && !dead;
                out[n] |= dead;
            }
        }
        assert!(dealt > 30.0, "the fighters fought: {dealt}");
        assert!(back.iter().any(|&b| b), "one was rung out and came back: {out:?} {back:?}");
    }
}
