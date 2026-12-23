//! The perk tables' lookups (`combat::perks`) on the dev store, against the oracle's answers for the trace match
//! m5-combat's perks (two Shaggys, each with two perks): the PerkData entries, their buff classes and SpawnOnAllies,
//! and the classes' defaults found in the general table or a character's part.

use mvs_data::GameData;
use mvs_sim::World;
use mvs_sim::combat::perks::{match_perk_info, perk_buff_classes, perk_buff_def, perk_info, perk_part_actor};
use mvs_sim::setup::{MatchPlayer, MatchSetup};
use std::sync::Arc;

/// Shaggy against Shaggy on the Lab; none (the test says so and passes) without a dev store.
fn world() -> Option<World> {
    let dir = mvs_store::dev_store_dir();
    let Ok(store) = mvs_store::Store::open(&dir) else {
        eprintln!("no store at {}: skipped", dir.display());
        return None;
    };
    let data = Arc::new(GameData::load(&store, &["shaggy"], "trainingroomsmall").expect("the gamedata kind loads"));
    let player = MatchPlayer { character: Some("shaggy".into()), ..MatchPlayer::default() };
    let setup = MatchSetup { players: vec![player.clone(), player], ..MatchSetup::default() };
    Some(World::new(data, 21, &setup).expect("binds"))
}

#[test]
fn m5_combat_perks() {
    let Some(w) = world() else { return };
    let peers = w.players.clone();
    // (player, perk, its one buff class, SpawnOnAllies, the class defaults' key count): the oracle's
    // matchPerkInfo / perkBuffDef for the same set-up.
    let want = [
        (0, "Perk_Shaggy_DyingRage", "Buff_Shaggy_DyingRage_C", false, 36),
        (0, "Perk_General_ArmorBoost_Medium", "Buff_Perk_ArmorBoost_Medium_C", false, 35),
        (1, "Perk_Shaggy_ExtraHungry", "Buff_Shaggy_ExtraHungry_C", false, 35),
        (1, "Perk_General_EvadeSpeed_Small", "Buff_Perk_EvadeSpeed_Small_C", true, 36),
    ];
    for (i, id, cls, allies, keys) in want {
        let f = peers[i];
        let p = match_perk_info(&w, f, &peers, id).unwrap_or_else(|| panic!("{id}: found"));
        assert_eq!(p.buffs, [cls], "{id}");
        assert_eq!(p.spawn_on_allies, allies, "{id}");
        assert!(perk_info(&w, id).is_some(), "{id}");
        let d = perk_buff_def(&w, f, Some(&peers), cls).unwrap_or_else(|| panic!("{cls}: a def"));
        assert_eq!(d.len(), keys, "{cls}");
        assert!(perk_buff_classes(&w, f, Some(&peers)).contains(&cls), "{cls}");
    }
    assert!(perk_part_actor(&w, peers[0], Some(&peers), "FireWallHazard_C").is_none());
}

/// Her perks on the store `MVS_PERK_TEST_STORE` names, one with her package's layer; not run without it.
#[test]
fn marceline_signature_perks() {
    use mvs_sim::actors::projectile::ProjectileExt;
    use mvs_sim::fighter::{actor_y, max_walk};
    use mvs_sim::input::{InputState, NO_INPUT};
    use mvs_sim::setup::TeamStyle;

    let Some(dir) = std::env::var_os("MVS_PERK_TEST_STORE") else { return };
    let store = mvs_store::Store::open(dir).expect("game store");
    let data = Arc::new(GameData::load(&store, &["marceline", "shaggy"], "trainingroomsmall").expect("gamedata"));
    let setup = |perk: &str| MatchSetup {
        team_style: TeamStyle::TwoVsTwo,
        players: [("marceline", 0, Some(perk)), ("shaggy", 0, None), ("shaggy", 1, None)]
            .into_iter()
            .map(|(character, team, perk)| MatchPlayer {
                character: Some(character.into()),
                team: Some(team),
                perks: perk.into_iter().map(str::to_owned).collect(),
                ..MatchPlayer::default()
            })
            .collect(),
        ..MatchSetup::default()
    };
    let ready = |perk| {
        let mut world = World::new(data.clone(), 21, &setup(perk)).unwrap();
        for _ in 0..120 {
            world.step(&[NO_INPUT; 3]);
        }
        let marcy = world.players[0];
        let x = world.fighter(marcy).body.x;
        for (player, offset) in [(world.players[1], -80.0), (world.players[2], 580.0)] {
            world.fighter_mut(player).body.x = x + offset;
        }
        world
    };
    let idle = [NO_INPUT; 3];
    let neutral = [InputState { special: true, ..NO_INPUT }, NO_INPUT, NO_INPUT];
    let side = [InputState { special: true, x: 1.0, ..NO_INPUT }, NO_INPUT, NO_INPUT];

    let mut bard = ready("PERK_C031_PerkData_Bard");
    let f = bard.players[0];
    let ally = bard.players[1];
    let enemy = bard.players[2];
    let base = max_walk(&bard, f);
    let ally_base = max_walk(&bard, ally);
    let enemy_base = max_walk(&bard, enemy);
    let x = bard.fighter(f).body.x;
    bard.fighter_mut(ally).body.x = x + 1100.0;
    use mvs_sim::events::{Event, UiStateOp};
    use mvs_sim::fighter::anim::{MontageSlot, instance_section};

    bard.step(&neutral);
    for _ in 0..15 {
        bard.step(&idle);
    }
    let (_, section) = instance_section(&bard, f, MontageSlot::Main).expect("tap keeps playing neutral special");
    assert_eq!(bard.names.str(section), "Default", "tap plays the opening strum");
    assert_eq!(max_walk(&bard, f), base, "tapping does not give the boost");
    for _ in 0..115 {
        bard.step(&idle);
    }
    let mut timers = std::collections::BTreeSet::new();
    let mut charge_progress = 0.0;
    for tick in 0..96 {
        bard.events.clear();
        bard.step(&neutral);
        if tick < 84 {
            assert_eq!(max_walk(&bard, f), base);
        }
        for event in &bard.events {
            if let Event::UiState { fighter, op: UiStateOp::Add(p) } = event {
                match bard.names.str(p.id) {
                    "MarcelineBardCharge" => {
                        assert_eq!(p.display_type, 4, "charge uses the icon fill");
                        assert!(p.current_value >= charge_progress);
                        charge_progress = p.current_value;
                    }
                    "MarcelineBard" => {
                        assert_eq!(p.timer, 8.0);
                        assert_eq!(p.auto_remove_time, p.timer);
                        timers.insert(*fighter);
                    }
                    _ => {}
                }
            }
        }
    }
    assert!(charge_progress > 80.0);
    assert!(max_walk(&bard, f) > base);
    assert!(max_walk(&bard, ally) > ally_base);
    assert_eq!(timers, [bard.fighter(f).id, bard.fighter(ally).id].into());
    let x = bard.fighter(f).body.x;
    bard.fighter_mut(enemy).body.x = x + 30.0;
    assert_eq!(max_walk(&bard, enemy), enemy_base);
    for _ in 0..490 {
        bard.step(&idle);
    }
    assert_eq!(max_walk(&bard, f), base);
    assert_eq!(max_walk(&bard, ally), ally_base);

    let mut wind = ready("PERK_C031_PerkData_WindTunnels");
    let f = wind.players[0];
    let x = wind.fighter(f).body.x;
    let enemy = wind.players[2];
    wind.fighter_mut(enemy).body.x = x + 1800.0;
    wind.step(&side);
    let mut outbound = false;
    let mut returning = false;
    for _ in 0..155 {
        wind.step(&idle);
        for (_, p) in wind.actors.projectiles.iter() {
            if let ProjectileExt::MarcelineTornado { .. } = p.ext {
                assert!(p.scale > 1.0);
                assert!(p.max_life.unwrap() > 2.4);
                outbound |= p.vx > 100.0;
                returning |= outbound && p.vx < -100.0;
            }
        }
    }
    assert!(outbound && returning);
    let first = wind
        .actors
        .projectiles
        .iter()
        .find_map(|(id, p)| matches!(p.ext, ProjectileExt::MarcelineTornado { .. }).then_some(id))
        .expect("first tornado is still active");
    wind.step(&side);
    for _ in 0..90 {
        wind.step(&idle);
        assert!(
            !wind
                .actors
                .projectiles
                .iter()
                .any(|(id, p)| id != first && matches!(p.ext, ProjectileExt::MarcelineTornado { .. })),
            "a second grounded Side Special during cooldown does not spawn a tornado"
        );
    }
    for _ in 0..80 {
        wind.step(&idle);
    }
    wind.step(&side);
    assert!(
        (0..90).any(|_| {
            wind.step(&idle);
            wind.actors.projectiles.iter().any(|(_, p)| matches!(p.ext, ProjectileExt::MarcelineTornado { .. }))
        }),
        "grounded Side Special spawns another tornado after five seconds"
    );

    let mut wind_air = ready("PERK_C031_PerkData_WindTunnels");
    wind_air.step(&[InputState { jump: true, ..NO_INPUT }, NO_INPUT, NO_INPUT]);
    for _ in 0..5 {
        wind_air.step(&idle);
    }
    wind_air.step(&side);
    for _ in 0..90 {
        wind_air.step(&idle);
        assert!(
            !wind_air.actors.projectiles.iter().any(|(_, p)| matches!(p.ext, ProjectileExt::MarcelineTornado { .. })),
            "aerial Side Special does not activate Zephyrus"
        );
    }

    let mut mash = ready("PERK_C031_PerkData_Empress");
    let f = mash.players[0];
    let side_montage = mash.names.get("Shaggy_Charge_Montage").unwrap();
    mash.step(&side);
    assert!(mvs_sim::fighter::anim::montages::montage_is_active(&mash, f, side_montage));
    let next_side = mash.fighter(f).montages.marceline_ground_side_ready_at.0;
    let dodge = InputState { dodge: true, ..NO_INPUT };
    for _ in 0..62 {
        mash.step(&idle);
    }
    mash.step(&[dodge, NO_INPUT, NO_INPUT]);
    for frame in 0..110 {
        mash.step(if frame % 2 == 0 { &idle } else { &side });
        if mash.flow.tick < next_side {
            assert_eq!(
                mash.fighter(f).montages.marceline_ground_side_ready_at.0,
                next_side,
                "mashing and dodging cannot restart grounded Side Special during its lockout"
            );
        } else if mash.fighter(f).montages.marceline_ground_side_ready_at.0 > next_side {
            break;
        }
    }
    assert!(
        mash.fighter(f).montages.marceline_ground_side_ready_at.0 > next_side,
        "grounded Side Special can start again after the lockout"
    );

    let mut projectile_only = ready("PERK_C031_PerkData_Empress");
    let f = projectile_only.players[0];
    let enemy = projectile_only.players[2];
    let x = projectile_only.fighter(f).body.x;
    projectile_only.fighter_mut(enemy).body.x = x + 525.0;
    projectile_only.step(&side);
    let jump = InputState { jump: true, ..NO_INPUT };
    for frame in 0..110 {
        projectile_only.step(&[if frame == 47 { jump } else { NO_INPUT }, NO_INPUT, NO_INPUT]);
        if frame == 47 {
            let attack = projectile_only.names.get("Shaggy_Charge_Montage").unwrap();
            assert!(
                mvs_sim::fighter::anim::montages::montage_is_active(&projectile_only, f, attack),
                "an early jump input cannot cancel grounded Side Special's extended recovery"
            );
        }
        assert!(projectile_only.fighter(enemy).holds.hold.is_none(), "the grounded projectile must not trigger a bite");
    }
    assert!(projectile_only.fighter(enemy).stats.damage > 0.0, "the projectile still hits");

    let mut vampire = ready("PERK_C031_PerkData_Empress");
    let f = vampire.players[0];
    let enemy = vampire.players[2];
    let x = vampire.fighter(f).body.x;
    let y = actor_y(&vampire, f);
    vampire.fighter_mut(f).stats.damage = 30.0;
    vampire.fighter_mut(enemy).body.x = x + 215.0;
    vampire.step(&side);
    let mut caught = false;
    let mut attached = false;
    let mut thrown = false;
    for _ in 0..110 {
        vampire.step(&idle);
        caught |= vampire.fighter(enemy).holds.hold.as_ref().is_some_and(|h| h.by == f);
        attached |= vampire.fighter(enemy).holds.hold.as_ref().is_some_and(|h| h.attached);
        thrown |= caught
            && vampire.fighter(enemy).holds.hold.is_none()
            && vampire.fighter(enemy).hit.launch.as_ref().is_some_and(|hit| hit.vy > 0.0);
    }
    assert!(
        caught && attached && thrown,
        "side special attaches its victim, slams them and bounces them off the floor at y={y}"
    );
    assert!(vampire.fighter(f).stats.damage < 30.0, "the bite throw starts healing");

    let mut base_air_grab = false;
    for offset in [100.0, 165.0, 230.0, 295.0] {
        let mut air = ready("PERK_C031_PerkData_Bard");
        let f = air.players[0];
        let enemy = air.players[2];
        let x = air.fighter(f).body.x;
        air.fighter_mut(enemy).body.x = x + offset;
        air.step(&[InputState { jump: true, ..NO_INPUT }, NO_INPUT, InputState { jump: true, ..NO_INPUT }]);
        for _ in 0..5 {
            air.step(&idle);
        }
        air.step(&side);
        let mut held = false;
        for _ in 0..60 {
            air.step(&idle);
            held |= air.fighter(enemy).holds.hold.as_ref().is_some_and(|h| h.by == f && h.attached);
            base_air_grab |= held
                && air.fighter(enemy).holds.hold.is_none()
                && air.fighter(enemy).hit.launch.as_ref().is_some_and(|hit| hit.vy > 0.0);
        }
    }
    assert!(base_air_grab, "the base aerial lunge picks up the target and releases with the normal swipe");
}
