//! Rick's Nerd Portals (the Modded Perks' own perk): with it his portals take any number of fighters until their
//! lifetime ends, and he places new ones as without it. On fresh Worlds; without a store they check nothing.

use mvs_data::modded::ModdedPerks;
use mvs_sim::actors::{ActorId, WorldActorState};
use mvs_sim::chars::rick::portal::{PortalActor, portal_id};
use mvs_sim::chars::rick::portal_comp::{get_allied_portals, spawn_object};
use mvs_sim::input::NO_INPUT;
use mvs_sim::name;
use mvs_sim::setup::{MatchPlayer, MatchSetup};
use mvs_sim::{InputState, Real};
use mvs_sim_trace::harness::{self, Harness};

const PERK: &str = "Perk_C020_NerdPortals";

fn world(installed: bool, equipped: bool) -> Option<Harness> {
    let player = |c: &str, perks: &[&str]| MatchPlayer {
        character: Some(c.to_owned()),
        perks: perks.iter().map(|&p| p.to_owned()).collect(),
        ..MatchPlayer::default()
    };
    let perks: &[&str] = if equipped { &[PERK] } else { &[] };
    let setup = MatchSetup { players: vec![player("rick", perks), player("shaggy", &[])], ..MatchSetup::default() };
    let package: ModdedPerks = serde_json::from_str(include_str!("../../../packages/modded-perks.json")).unwrap();
    let mut h =
        harness::fresh_edited(&setup, 1, mvs_sim_trace::TRACE_STAGE, |d| d.modded = installed.then_some(package))?;
    idle(&mut h, 90);
    Some(h)
}

fn idle(h: &mut Harness, ticks: usize) {
    for _ in 0..ticks {
        h.step(&[NO_INPUT, NO_INPUT]);
    }
}

/// Rick's standing portals.
fn standing(h: &mut Harness) -> Vec<ActorId> {
    let r = h.fighter(0);
    let list = get_allied_portals(&mut h.w, r);
    let ids = list.into_iter().filter_map(|p| portal_id(&h.w, p));
    ids.filter(|&id| h.w.actors.actors.get(id).is_some_and(|a| !a.dead)).collect()
}

fn portal(h: &Harness, id: ActorId) -> &PortalActor {
    match &h.w.actors.actors.get(id).expect("a portal").state {
        WorldActorState::PortalActor(p) => p,
        s => panic!("no portal: {s:?}"),
    }
}

/// Two exit portals at the floor, then Rick put in the first and dodging, `rounds` times: how often he went through.
fn trips(h: &mut Harness, rounds: usize) -> usize {
    let r = h.fighter(0);
    let (x, y) = (h.w.fighter(r).body.x, h.w.fighter(r).body.y);
    let side: Real = if x < 0.0 { 1.0 } else { -1.0 };
    let cls = name!("ExitPortalParent_C");
    spawn_object(&mut h.w, r, x + side * 500.0, y, cls);
    spawn_object(&mut h.w, r, x + side * 1100.0, y, cls);
    let enter = standing(h)[0];
    let at = portal(h, enter).x;
    idle(h, 30);
    let mut went = 0;
    for _ in 0..rounds {
        let b = &mut h.w.fighter_mut(r).body;
        (b.x, b.prev_x, b.y, b.prev_y, b.vx, b.vy) = (at, at, y, y, 0.0, 0.0);
        idle(h, 2);
        let mut through = false;
        for t in 0..100 {
            h.step(&[InputState { dodge: t < 3, ..NO_INPUT }, NO_INPUT]);
            through |= mvs_sim::combat::buffs::buff_of(&h.w, r, name!("Buff_Teleporting3_C")).is_some();
        }
        went += usize::from(through);
    }
    went
}

#[test]
fn nerd_portals_take_fighters_until_they_close() {
    let (Some(mut on), Some(mut off), Some(mut bare)) = (world(true, true), world(false, true), world(true, false))
    else {
        return;
    };
    // four trips fit in the 8.25 s
    assert_eq!(trips(&mut on, 4), 4, "through every time, past one use");
    assert!(standing(&mut on).iter().all(|&id| !portal(&on, id).only_visuals), "never shrunk");
    idle(&mut on, 240);
    assert!(standing(&mut on).is_empty(), "the timer still closes them");
    for (h, what) in [(&mut off, "no package"), (&mut bare, "not equipped")] {
        let n = trips(h, 4);
        assert!(n == 1, "{what}: one trip through a portal, got {n}");
    }
}

/// Rick's own casts: the special that places a portal, used until one stands, then again after each close.
#[test]
fn nerd_portals_close_and_can_be_placed_again() {
    let Some(mut h) = world(true, true) else { return };
    let cast = |h: &mut Harness, x: Real, y: Real| {
        for t in 0..150 {
            let press = InputState { x, y, special: t < 3, ..NO_INPUT };
            h.step(&[if t < 4 { press } else { NO_INPUT }, NO_INPUT]);
        }
    };
    let dirs: [(Real, Real); 4] = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (0.0, -1.0)];
    let dir = dirs.into_iter().find(|&(x, y)| {
        cast(&mut h, x, y);
        !standing(&mut h).is_empty()
    });
    let (x, y) = dir.expect("a special places a portal");
    cast(&mut h, x, y);
    for n in 0..3 {
        idle(&mut h, 2400);
        assert!(standing(&mut h).is_empty(), "round {n}: closed");
        cast(&mut h, x, y);
        assert!(!standing(&mut h).is_empty(), "round {n}: placed again");
    }
}
