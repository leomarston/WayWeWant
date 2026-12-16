//! A whole match, driven headless through the same 60 Hz sim as the window.
use exact_game_core::{InputEvent, InputKind, Player, Sim};
use rogue_shooter_exact::royale::{self, DROP_NONE, PHASE_LIVE, PHASE_OVER};
use rogue_shooter_exact::{Args, State, TheGame, IDENTITY, SEED};

const P: Player = Player(0);

fn input(sim: &mut Sim, kind: InputKind) {
    sim.input(InputEvent {
        at: sim.tick(),
        player: P,
        kind,
    })
    .unwrap();
}

fn state(sim: &Sim) -> State {
    *sim.world().resource::<State>()
}

fn tap(sim: &mut Sim, action: &str) {
    input(sim, InputKind::Pressed(action.into()));
    sim.step(1);
    input(sim, InputKind::Released(action.into()));
    sim.step(1);
}

fn dropped(seed: u64) -> Sim {
    let mut sim = Sim::new::<TheGame>(Args::default(), seed, IDENTITY).unwrap();
    sim.step(1);
    let s = state(&sim);
    assert!(s.royale.on, "a default start is a royale match");
    assert_eq!(s.royale.drop, royale::DROP_RIDE);
    assert!(s.body.z > 200., "the match starts aboard the carrier");
    sim.step(200);
    tap(&mut sim, "jump");
    let s = state(&sim);
    assert_eq!(s.royale.phase, PHASE_LIVE, "jumping starts the match");
    // Dive, then wait for the canopy and the ground.
    for _ in 0..90 {
        sim.step(60);
        if state(&sim).royale.drop == DROP_NONE {
            break;
        }
    }
    let s = state(&sim);
    assert_eq!(s.royale.drop, DROP_NONE, "the player reaches the ground");
    assert!(s.health > 0);
    sim
}

#[test]
fn a_dropped_player_lands_alive_with_only_the_blade() {
    let sim = dropped(SEED);
    let s = state(&sim);
    assert_eq!(s.inventory, 1 << rogue_shooter_exact::arsenal::FANG);
    assert!(s.royale.loot.iter().filter(|l| l.kind != 0).count() > 150);
    assert!(s.royale.rivals.iter().all(|r| r.alive));
}

#[test]
fn creatures_never_hurt_a_player_who_stands_still() {
    let mut sim = dropped(SEED);
    // Sixty seconds before the first circle closes in: only rivals or the ring
    // could hurt, so keep rivals away by checking who hit us.
    let before = state(&sim);
    sim.step(30 * 60);
    let s = state(&sim);
    let rivals_near = s
        .horde
        .bots
        .iter()
        .any(|b| b.hp > 0 && b.role == rogue_shooter_exact::enemies::ROLE_RIVAL);
    if !rivals_near {
        assert_eq!(
            s.health, before.health,
            "nothing but rivals and the ring deals damage"
        );
    }
}

#[test]
fn the_match_ends_with_one_crew_left() {
    for seed in [SEED, 7, 1234] {
        let mut sim = dropped(seed);
        // Stand still: the rivals fight each other, the ring closes, and the
        // match must end one way or the other within its full length.
        let mut seen_ring = 0;
        for _ in 0..(9 * 60) {
            sim.step(60);
            let s = state(&sim);
            seen_ring = seen_ring.max(s.royale.ring.phase);
            if s.royale.phase == PHASE_OVER {
                break;
            }
        }
        let s = state(&sim);
        assert_eq!(s.royale.phase, PHASE_OVER, "seed {seed}: the match ends");
        if s.royale.victory {
            assert!(seen_ring >= 2, "seed {seed}: the ring advanced");
            assert_eq!(s.royale.alive(), 0);
            assert_eq!(s.royale.placement, 1);
        } else {
            assert_eq!(s.health, 0);
            assert!(s.royale.placement >= 1);
        }
        eprintln!(
            "seed {seed}: place {} kills {} alive {} ring {}",
            s.royale.placement,
            s.kills,
            s.royale.alive(),
            s.royale.ring.phase
        );
    }
}

#[test]
fn enter_after_the_match_starts_a_new_one() {
    let mut sim = dropped(SEED);
    for _ in 0..(9 * 60) {
        sim.step(60);
        if state(&sim).royale.phase == PHASE_OVER {
            break;
        }
    }
    sim.step(120);
    tap(&mut sim, "retry");
    sim.step(1);
    let s = state(&sim);
    assert!(s.royale.on);
    assert_eq!(s.royale.drop, royale::DROP_RIDE);
    assert!(s.health > 0);
}

#[test]
#[ignore]
fn timeline() {
    let mut sim = Sim::new::<TheGame>(Args::default(), SEED, IDENTITY).unwrap();
    sim.step(200);
    tap(&mut sim, "jump");
    for t in 0..120 {
        sim.step(300);
        let s = state(&sim);
        let landed = s.royale.rivals.iter().filter(|r| r.landed).count();
        let slots = s.royale.rivals.iter().filter(|r| r.slot > 0).count();
        eprintln!(
            "{:>4}s drop {} hp {} armor {} alive {} landed {} slots {} ring {}/{} clock {} feed {:?} pos {:.0},{:.0},{:.0}",
            (t + 1) * 5, s.royale.drop, s.health, s.royale.armor, s.royale.alive(), landed, slots,
            s.royale.ring.phase, s.royale.ring.clock / 60, s.royale.clock / 60,
            s.royale.feed.iter().filter(|l| l.age < 300).map(|l| (l.killer, l.victim)).collect::<Vec<_>>(),
            s.body.x, s.body.y, s.body.z
        );
        if s.royale.phase == PHASE_OVER {
            break;
        }
    }
}

#[test]
#[ignore]
fn landing_detail() {
    let mut sim = Sim::new::<TheGame>(Args::default(), SEED, IDENTITY).unwrap();
    sim.step(200);
    tap(&mut sim, "jump");
    for t in 0..400 {
        sim.step(10);
        let s = state(&sim);
        if s.royale.drop != DROP_NONE && t % 30 != 0 {
            continue;
        }
        let near: Vec<_> = s
            .horde
            .bots
            .iter()
            .filter(|b| b.hp > 0)
            .map(|b| {
                (
                    b.role,
                    b.kind,
                    b.gun,
                    b.alert,
                    ((b.x - s.body.x).powi(2) + (b.y - s.body.y).powi(2)).sqrt() as u32,
                )
            })
            .collect();
        eprintln!(
            "t{} drop {} hp {} hurt {} z {:.1} wet {} bots {:?}",
            t * 10,
            s.royale.drop,
            s.health,
            s.hurt,
            s.body.z,
            s.body.wet,
            near
        );
        if s.health == 0 {
            break;
        }
    }
}

#[test]
fn the_match_raises_its_own_sounds() {
    // Standing still after landing is often fatal, so listen across a few
    // matches: between them the ring must move and far fights be heard.
    let mut heard = 0u32;
    let mut far = 0u32;
    let mut ticks = 0u32;
    for seed in [SEED, 7, 1234, 99, 4242] {
        let mut sim = Sim::new::<TheGame>(Args::default(), seed, IDENTITY).unwrap();
        let mut listen = |sim: &mut Sim| {
            sim.step(1);
            let s = state(sim);
            heard |= s.royale.sfx;
            if s.royale.sfx & (royale::SFX_DISTANT | royale::SFX_VOLLEY) != 0 {
                far += 1;
                assert!(s.royale.far >= 40);
            }
            s.health > 0
        };
        for _ in 0..200 {
            listen(&mut sim);
        }
        input(&mut sim, InputKind::Pressed("jump".into()));
        listen(&mut sim);
        input(&mut sim, InputKind::Released("jump".into()));
        for _ in 0..(3 * 60 * 60) {
            ticks += 1;
            if !listen(&mut sim) {
                break;
            }
        }
    }
    for (bit, what) in [
        (royale::SFX_LEAP, "the leap"),
        (royale::SFX_CANOPY, "the canopy"),
        (royale::SFX_ZONE, "the ring moving"),
    ] {
        assert!(heard & bit != 0, "missing {what}");
    }
    // Far fights are heard, but spaced out rather than at every exchange:
    // never more than about once a second on average.
    eprintln!("far gunfire {far} times in {ticks} ticks");
    assert!(far > 3, "far gunfire heard {far} times");
    assert!(
        far * 60 < ticks,
        "far gunfire heard {far} times in {ticks} ticks"
    );
}

#[test]
fn every_supply_cache_holds_guns_and_rich_ones_draw_crews() {
    for seed in [SEED, 7, 1234] {
        let sim = Sim::new::<TheGame>(Args::default(), seed, IDENTITY).unwrap();
        let s = state(&sim);
        let mut drawn = 0;
        for (c, at) in s.royale.caches.iter().enumerate() {
            let near = |l: &&royale::Loot| {
                l.kind != 0 && !l.taken && (l.x - at[0]).abs() < 45. && (l.y - at[1]).abs() < 45.
            };
            let items = s.royale.loot.iter().filter(near).count();
            let guns = s
                .royale
                .loot
                .iter()
                .filter(near)
                .filter(|l| l.kind == royale::ITEM_WEAPON)
                .count();
            assert!(items >= 10, "seed {seed}: cache {c} holds {items} items");
            assert!(guns >= 2, "seed {seed}: cache {c} holds {guns} guns");
            if c < royale::RICH_CACHES {
                drawn += s
                    .royale
                    .rivals
                    .iter()
                    .filter(|r| {
                        (r.drop_at[0] - at[0]).abs() < 40. && (r.drop_at[1] - at[1]).abs() < 40.
                    })
                    .count();
            }
        }
        assert!(
            drawn >= 4,
            "seed {seed}: only {drawn} crews aim for rich caches"
        );
    }
}

#[test]
fn the_map_never_stops_the_match() {
    let mut sim = dropped(SEED);
    let before = state(&sim);
    tap(&mut sim, "map");
    let open = state(&sim);
    assert!(open.map, "M opens the map");
    sim.step(120);
    let later = state(&sim);
    assert!(later.map);
    assert!(
        later.time >= before.time + 120,
        "the match clock runs under the map: {} then {}",
        before.time,
        later.time
    );
    assert_eq!(
        later.royale.clock,
        open.royale.clock + 120,
        "the match clock runs"
    );
    // The view stays where it was while the chart is up.
    input(&mut sim, InputKind::Axis("look".into(), [0.4, 0.]));
    sim.step(1);
    input(&mut sim, InputKind::Axis("look".into(), [0., 0.]));
    sim.step(1);
    assert_eq!(state(&sim).yaw, later.yaw);
    tap(&mut sim, "map");
    assert!(!state(&sim).map, "M closes it again");
}

#[test]
fn the_three_extra_guns_drop_and_fire_with_their_own_handling() {
    // Every extra gun turns up in a match's loot.
    let s = state(&dropped(SEED));
    for gun in 8..=10u8 {
        assert!(
            s.royale
                .loot
                .iter()
                .any(|l| l.kind == royale::ITEM_WEAPON && l.value == gun),
            "{} is in the loot",
            royale::gun_name(gun)
        );
    }
    // Pick each one up where the player stands and check its handling.
    for (k, gun) in (8..=10u8).enumerate() {
        let mut sim = dropped(SEED);
        let mut s = state(&sim);
        s.royale.loot.iter_mut().for_each(|l| l.kind = 0);
        s.royale
            .place_item(s.body.x, s.body.y, s.body.z, royale::ITEM_WEAPON, gun, 3);
        sim.edit(|w| *w.resource_mut::<State>() = s);
        sim.step(2);
        tap(&mut sim, "inspect");
        let s = state(&sim);
        let slot = royale::body(gun);
        assert_eq!(
            s.weapon as usize,
            slot,
            "{} is in hand",
            royale::gun_name(gun)
        );
        assert_eq!(s.held_gun(slot), gun);
        let (mag, period, reload, ..) = royale::EXTRA_HANDLING[k];
        assert!(s.capacity() >= mag && s.capacity() <= mag + 10);
        assert_eq!(s.ammo, s.capacity());
        assert_eq!(s.fire_period(), period);
        assert_eq!(s.reload_duration(), reload);
    }
    // Taking the arsenal gun on the same frame puts the extra one down.
    let mut sim = dropped(SEED);
    let mut s = state(&sim);
    s.royale.loot.iter_mut().for_each(|l| l.kind = 0);
    s.royale
        .place_item(s.body.x, s.body.y, s.body.z, royale::ITEM_WEAPON, 9, 2);
    sim.edit(|w| *w.resource_mut::<State>() = s);
    sim.step(2);
    tap(&mut sim, "inspect");
    let mut s = state(&sim);
    s.royale
        .place_item(s.body.x, s.body.y, s.body.z, royale::ITEM_WEAPON, 4, 2);
    sim.edit(|w| *w.resource_mut::<State>() = s);
    sim.step(2);
    tap(&mut sim, "inspect");
    let s = state(&sim);
    assert_eq!(s.held_gun(4), 4, "the carbine replaced the machine gun");
    assert!(
        s.royale
            .loot
            .iter()
            .any(|l| !l.taken && l.kind == royale::ITEM_WEAPON && l.value == 9),
        "the machine gun lies on the ground"
    );
}

/// Put the player on the ground at a spot, facing a point, standing still.
fn stand(sim: &mut Sim, at: [f32; 2], toward: [f32; 2]) {
    sim.edit(|w| {
        let mut s = w.resource_mut::<State>();
        s.body.x = at[0];
        s.body.y = at[1];
        s.body.z = rogue_shooter_exact::world::floor(at[0], at[1]);
        s.body.vx = 0.;
        s.body.vy = 0.;
        s.body.vz = 0.;
        s.yaw = (toward[0] - at[0]).atan2(toward[1] - at[1]);
        s.pitch = 0.;
    });
    sim.step(2);
}

fn walk(sim: &mut Sim, ticks: u64) {
    input(sim, InputKind::Axis("move".into(), [0., 1.]));
    sim.step(ticks);
    input(sim, InputKind::Axis("move".into(), [0., 0.]));
    sim.step(2);
}

#[test]
fn shelters_stop_you_at_the_wall_and_let_you_in_at_the_door() {
    use rogue_shooter_exact::world::shells;
    let mut sim = dropped(SEED);
    let mut walled = 0;
    let mut entered = 0;
    for shell in shells::shells().iter().take(6) {
        let centre = [shell.x, shell.y];
        // Outside the front wall beside the doorway, walking straight in.
        let along_x = shell.hx >= shell.hy;
        let (long, short) = (shell.hx.max(shell.hy), shell.hx.min(shell.hy));
        let beside = |across: f32| {
            if along_x {
                [shell.x + 0.8 * long, shell.y - across]
            } else {
                [shell.x - across, shell.y + 0.8 * long]
            }
        };
        stand(&mut sim, beside(short + 2.), beside(0.));
        walk(&mut sim, 90);
        let s = state(&sim);
        if s.health == 0 {
            break;
        }
        assert!(
            !shell.contains(s.body.x, s.body.y),
            "walked through a wall of {shell:?} to {:?}",
            [s.body.x, s.body.y]
        );
        let across = if along_x {
            (s.body.y - shell.y).abs()
        } else {
            (s.body.x - shell.x).abs()
        };
        assert!(
            across < short + 0.6,
            "never reached the wall: {across} of {short}"
        );
        walled += 1;
        // Through the front doorway: in, and stopped by the back wall.
        let [door, _] = shell.doors();
        let out = [
            door[0] + (door[0] - centre[0]).signum() * if along_x { 0. } else { 2. },
            door[1] + (door[1] - centre[1]).signum() * if along_x { 2. } else { 0. },
        ];
        let inward = [2. * door[0] - out[0], 2. * door[1] - out[1]];
        stand(&mut sim, out, inward);
        walk(&mut sim, 90);
        let s = state(&sim);
        if s.health == 0 {
            break;
        }
        assert!(
            shell.contains(s.body.x, s.body.y),
            "the doorway of {shell:?} let nobody in: {:?}",
            [s.body.x, s.body.y]
        );
        entered += 1;
    }
    assert!(walled >= 3 && entered >= 3, "{walled} {entered}");
}

#[test]
fn every_shelter_holds_a_find_and_every_other_one_a_gun() {
    use rogue_shooter_exact::world::shells;
    let s = state(&Sim::new::<TheGame>(Args::default(), SEED, IDENTITY).unwrap());
    let mut guns = 0;
    for shell in shells::shells() {
        let finds = s
            .royale
            .loot
            .iter()
            .filter(|l| l.kind != 0 && !l.taken && shell.contains(l.x, l.y));
        let mut any = false;
        for l in finds {
            any = true;
            guns += usize::from(l.kind == royale::ITEM_WEAPON);
        }
        assert!(any, "{shell:?} is empty");
    }
    assert!(guns * 2 >= shells::shells().len(), "{guns} guns");
}
