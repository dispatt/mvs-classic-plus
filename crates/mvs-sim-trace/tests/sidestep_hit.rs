//! (the fork's own) Monstrous Sidestep (`chars::jason::perks`): Mist Step's strike is over once he comes out behind an
//! enemy, still lands on one beside his start, and is untouched without the perk. On fresh Worlds of a store that
//! holds Jason (CONTENT_STORE); with another store they check nothing.

use mvs_sim::Real;
use mvs_sim::input::{InputState, NO_INPUT};
use mvs_sim::setup::{MATCH_START_TICKS, MatchPlayer, MatchSetup};
use mvs_sim_trace::harness;

const PERK: &str = "Perk_Jason_MonstrousSidestep";
/// Where Jason starts the step.
const START: Real = -1500.0;

/// What a Mist Step at an enemy `gap` ahead did.
#[derive(Debug)]
struct Step {
    /// The tick he came out behind the enemy at.
    behind: Option<usize>,
    /// The ticks the enemy was hit at.
    hits: Vec<usize>,
    /// Where he stopped, from his start.
    travel: Real,
}

/// Jason's Mist Step (from a jump when `air`) with or without the perk; None without Jason in the store.
fn step(perk: bool, air: bool, gap: Real) -> Option<Step> {
    let store = mvs_store::Store::open(mvs_store::dev_store_dir()).ok()?;
    if mvs_data::GameData::load(&store, &["jason"], "trainingroomsmall").is_err() {
        eprintln!("no Jason in the store: skipped");
        return None;
    }
    let player = |c: &str, t, perks| MatchPlayer {
        character: Some(c.to_owned()),
        team: Some(t),
        perks,
        ..MatchPlayer::default()
    };
    let perks = if perk { vec![PERK.to_owned()] } else { Vec::new() };
    let setup = MatchSetup {
        players: vec![player("jason", 0, perks), player("shaggy", 1, Vec::new())],
        ..MatchSetup::default()
    };
    let mut h = harness::fresh(&setup, 1)?;
    let (f, o) = (h.w.players[0], h.w.players[1]);
    let settle = usize::try_from(MATCH_START_TICKS).expect("a count") + 30;
    for k in 0..settle {
        if k + 20 >= settle {
            for (id, x) in [(f, START), (o, START + gap)] {
                let b = &mut h.w.fighter_mut(id).body;
                (b.x, b.vx) = (x, 0.0);
            }
        }
        h.step(&[NO_INPUT; 2]);
    }
    let from = if air { 12 } else { 0 };
    let mut out = Step { behind: None, hits: Vec::new(), travel: 0.0 };
    for t in 0..from + 60 {
        let press = (from..from + 3).contains(&t);
        let i = InputState {
            x: if press { 1.0 } else { 0.0 },
            special: press,
            jump: air && t < 3,
            ..InputState::default()
        };
        let (d0, face0) = (h.w.fighter(o).stats.damage, h.w.fighter(f).body.facing_dir);
        h.step(&[i, NO_INPUT]);
        if h.w.fighter(o).stats.damage > d0 {
            out.hits.push(t - from);
        }
        if out.behind.is_none() && t > from + 3 && h.w.fighter(f).body.facing_dir != face0 {
            out.behind = Some(t - from);
        }
    }
    out.travel = h.w.fighter(f).body.x - START;
    println!("perk {perk} air {air} gap {gap}: {out:?}");
    Some(out)
}

#[test]
fn the_strike_ends_where_he_comes_out() {
    for air in [false, true] {
        for gap in [700.0, 1000.0, 1500.0, 2000.0] {
            let Some(s) = step(true, air, gap) else { return };
            assert!(s.behind.is_some(), "he comes out behind the enemy, air {air} gap {gap}: {s:?}");
            assert!(s.hits.is_empty(), "nobody is hit there, air {air} gap {gap}: {s:?}");
        }
    }
}

#[test]
fn the_strike_at_his_start_still_lands() {
    for perk in [false, true] {
        let Some(s) = step(perk, false, 150.0) else { return };
        assert_eq!(s.hits.len(), 1, "an enemy beside him is hit once, perk {perk}: {s:?}");
    }
}

#[test]
fn without_the_perk_the_step_is_the_same() {
    let Some(s) = step(false, false, 500.0) else { return };
    assert_eq!((s.behind, s.hits.len()), (None, 1), "the step's first part strikes: {s:?}");
    let Some(s) = step(false, false, 1500.0) else { return };
    assert!(s.hits.is_empty(), "and its end does not: {s:?}");
}
