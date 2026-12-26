mod common;

fn action_test_card(alias: &str) -> ti4_core::game::Card {
    ti4_core::game::Card {
        alias: alias.into(),
        name: alias.into(),
        text: String::new(),
        points: 1,
        phase: "Action".into(),
        source: "pok".into(),
    }
}

#[test]
fn master_plan_grants_an_action_and_can_be_sabotaged() {
    use ti4_core::resolution::{ResolutionChoice, ResolutionDecision};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    for p in &mut game.players {
        p.actions.clear();
    }
    let actor = game.turns.active();
    let opponent = (actor + 1) % game.players.len();
    let mut master = action_test_card("master_plan");
    master.name = "Master Plan".into();
    let mut sabotage = action_test_card("sabo1");
    sabotage.name = "Sabotage".into();
    game.players[actor].actions.push(master);
    game.players[opponent].actions.push(sabotage);
    game.turns.complete_action(false).unwrap();
    game.end_turn(&mut state).unwrap();
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::MasterPlan { seat }) if *seat == actor)
    );
    game.resolve_choice(&mut state, &board, actor, ResolutionDecision::Place(true))
        .unwrap();
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::MasterPlanSabotage { seat, .. }) if *seat == opponent)
    );
    let mut canceled = game.clone();
    let mut canceled_state = state.clone();
    canceled
        .resolve_choice(
            &mut canceled_state,
            &board,
            opponent,
            ResolutionDecision::Sabotage(Some("sabo1".into())),
        )
        .unwrap();
    assert!(!canceled.turns.can_act(false));
    game.resolve_choice(
        &mut state,
        &board,
        opponent,
        ResolutionDecision::Sabotage(None),
    )
    .unwrap();
    assert!(game.turns.can_act(false));
    game.turns.complete_action(false).unwrap();
    game.end_turn(&mut state).unwrap();
    assert_ne!(game.turns.active(), actor);
}

#[test]
fn courageous_triggers_on_a_destroyed_ship_and_assigns_enemy_losses() {
    use ti4_core::resolution::{ResolutionChoice, ResolutionDecision};
    use ti4_core::{
        combat::Battle,
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    for p in &mut game.players {
        p.actions.clear();
        p.secrets.clear();
    }
    let mut card = action_test_card("courageous");
    card.name = "Courageous to the End".into();
    game.players[0].actions.push(card);
    let system = *state.planets.keys().next().unwrap();
    let mut unit = state.units.values().next().unwrap().clone();
    state.units.clear();
    for (id, owner) in [(100, 0), (101, 0), (102, 1), (103, 1)] {
        unit.id = id;
        unit.owner = owner;
        unit.kind = Kind::Cruiser;
        unit.location = Location::Space(system);
        unit.combat_hits_on = 1;
        unit.combat_dice = 1;
        unit.sustain = false;
        state.units.insert(id, unit.clone());
    }
    let mut battle = Battle::space(&state, system, 0).unwrap().unwrap();
    game.prepare_battle(&state, &board, &mut battle);
    battle.decline_retreat(1).unwrap();
    battle.decline_retreat(0).unwrap();
    battle.roll([&[1, 1], &[10, 1]], [0, 0]).unwrap();
    battle.assign_hit(0, 100, false).unwrap();
    game.collect_yin_agent(&mut state, &mut battle);
    assert_eq!(battle.courageous_offer(), Some((0, 1)));
    assert!(battle.assign_hit(0, 101, false).is_err());
    let mut sabotage = action_test_card("sabo1");
    sabotage.name = "Sabotage".into();
    game.players[1].actions.push(sabotage);
    let mut canceled = game.clone();
    let mut canceled_state = state.clone();
    let mut canceled_battle = battle.clone();
    canceled
        .resolve_courageous(&mut canceled_state, &mut canceled_battle, true)
        .unwrap();
    assert!(matches!(
        canceled.pending_resolution(),
        Some(ResolutionChoice::ReactionSabotage { .. })
    ));
    canceled
        .resolve_choice(
            &mut canceled_state,
            &board,
            1,
            ResolutionDecision::Sabotage(Some("sabo1".into())),
        )
        .unwrap();
    canceled.collect_yin_agent(&mut canceled_state, &mut canceled_battle);
    assert!(canceled_battle.courageous_target_side().is_none());
    game.players[1].actions.clear();
    game.resolve_courageous(&mut state, &mut battle, true)
        .unwrap();
    game.collect_yin_agent(&mut state, &mut battle);
    assert_eq!(battle.courageous_target_side(), Some(1));
    battle.resolve_courageous_target(102).unwrap();
    battle.resolve_courageous_target(103).unwrap();
    assert!(battle.side(1).unwrap().is_empty());
    assert!(game.players[0].actions.is_empty());
}

#[test]
fn experimental_battlestation_uses_an_adjacent_dock_and_can_be_sabotaged() {
    use ti4_core::{
        board::Board,
        hex::Hex,
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::{Kind, Location},
    };
    let Some((_, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    for p in &mut game.players {
        p.actions.clear();
    }
    let active = game.turns.active();
    let enemy = (active + 1) % game.players.len();
    if let Some(techs) = state.technology.owned.get_mut(&enemy) {
        techs.remove("ps");
    }
    let mut card = action_test_card("experimental");
    card.name = "Experimental Battlestation".into();
    game.players[enemy].actions.push(card);
    let mut sabotage = action_test_card("sabo1");
    sabotage.name = "Sabotage".into();
    game.players[active].actions.push(sabotage);
    let board =
        Board::from_json(r#"{"tiles":[{"q":0,"r":0,"id":"01"},{"q":1,"r":0,"id":"02"}]}"#).unwrap();
    let origin = Hex { q: 0, r: 0 };
    let target = Hex { q: 1, r: 0 };
    let mut unit = state
        .units
        .values()
        .find(|u| u.kind == Kind::Cruiser)
        .unwrap()
        .clone();
    state.units.clear();
    state.tokens.clear();
    state.terrain.clear();
    unit.id = 90000;
    unit.owner = active;
    unit.location = Location::Space(origin);
    state.units.insert(unit.id, unit.clone());
    unit.id = 90001;
    unit.owner = enemy;
    unit.kind = Kind::SpaceDock;
    unit.location = Location::Planet {
        system: origin,
        planet: "test".into(),
    };
    state.units.insert(unit.id, unit);
    let mut activation = game.activate(&mut state, &board, target).unwrap();
    let abilities = state.technology.movement(active);
    state
        .move_ship(&board, &mut activation, 90000, &[], &abilities, false)
        .unwrap();
    assert!(game.open_experimental_battlestation(&state, &board, &mut activation));
    assert!(!game.open_experimental_battlestation(&state, &board, &mut activation));
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::ExperimentalBattlestation { seat, docks, .. })
        if *seat == enemy && docks == &[90001])
    );
    game.resolve_choice(&mut state, &board, enemy, ResolutionDecision::Unit(90001))
        .unwrap();
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::ReactionSabotage { .. })
    ));
    let mut canceled = game.clone();
    let mut canceled_state = state.clone();
    canceled
        .resolve_choice(
            &mut canceled_state,
            &board,
            active,
            ResolutionDecision::Sabotage(Some("sabo1".into())),
        )
        .unwrap();
    assert!(canceled
        .space_cannon_offense(&canceled_state, &board, target, active)
        .is_none());
    game.resolve_choice(
        &mut state,
        &board,
        active,
        ResolutionDecision::Sabotage(None),
    )
    .unwrap();
    let mut fire = game
        .space_cannon_offense(&state, &board, target, active)
        .unwrap();
    assert_eq!(fire.participants(), Some((enemy, Some(active))));
    assert_eq!(fire.dice_count(&state), 3);
    assert_eq!(fire.roll(&mut state, &[6, 6, 6]).unwrap(), 3);
}

#[test]
fn relics_apply_draw_effects_and_shard_changes_control() {
    use ti4_core::{
        exploration,
        game::Decks,
        tactical::{Kind, Location},
    };
    let Some((board, initial, _)) = setup() else {
        return;
    };
    let resources = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("assets/source/asyncti4/src/main/resources");
    for alias in ["dynamiscore", "obsidian", "shard"] {
        let mut decks = Decks::load(&resources).unwrap();
        decks.relics.retain(|c| c.alias == alias);
        assert_eq!(decks.relics.len(), 1);
        let mut state = initial.clone();
        let mut game = Game::new(load_players(&board, &resources).unwrap(), 0, decks, 42).unwrap();
        draft(&mut game);
        let seat = game.turns.active();
        let old_limit = game.players[seat].commodity_limit;
        game.exploration.fragments.insert(
            seat,
            (0..3)
                .map(|i| exploration::Card {
                    id: format!("frag{i}"),
                    name: "Fragment".into(),
                    trait_name: "CULTURAL".into(),
                    resolution: String::new(),
                    text: String::new(),
                })
                .collect(),
        );
        game.purge_fragments(&state, &[0, 1, 2]).unwrap();
        assert!(game.has_relic(seat, alias));
        if alias == "dynamiscore" {
            assert_eq!(game.players[seat].commodity_limit, old_limit + 2);
        } else if alias == "obsidian" {
            assert_eq!(
                game.players[seat].secrets.len() + game.players[seat].scored_secrets.len(),
                2
            );
            assert!(game.pending_secret_discard().is_none());
        } else {
            let enemy = (seat + 1) % game.players.len();
            let shard = game.players[seat].relics.pop().unwrap();
            game.players[seat].points -= 1;
            game.players[enemy].relics.push(shard);
            game.players[enemy].points += 1;
            for p in &mut game.players {
                p.actions.clear();
            }
            game.end_turn(&mut state).unwrap();
            while game.turns.active() != seat {
                game.turns.complete_action(false).unwrap();
                game.end_turn(&mut state).unwrap();
            }
            let (&system, _) = state.home_owners.iter().find(|(_, &s)| s == seat).unwrap();
            let (home, planet) = state
                .planet_owners
                .iter()
                .find(|((h, _), &s)| s == enemy && state.home_owners.get(h) == Some(&enemy))
                .map(|((h, p), _)| (*h, p.clone()))
                .unwrap();
            assert_ne!(system, home);
            let mut infantry = state
                .units
                .values()
                .find(|u| u.kind == Kind::Infantry)
                .unwrap()
                .clone();
            state.units.retain(|_, u| {
                u.location
                    != (Location::Planet {
                        system: home,
                        planet: planet.clone(),
                    })
            });
            infantry.id = 99000;
            infantry.owner = seat;
            infantry.location = Location::Planet {
                system: home,
                planet: planet.clone(),
            };
            state.units.insert(infantry.id, infantry);
            let activation = game.activate(&mut state, &board, home).unwrap();
            game.claim_planet(&mut state, &activation, &planet).unwrap();
            assert!(game.has_relic(seat, "shard"));
            assert!(!game.has_relic(enemy, "shard"));
        }
    }
}

#[test]
fn relic_prototype_places_a_paid_structure_or_grants_a_trade_good() {
    use ti4_core::{
        game::Component,
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::Kind,
    };
    let Some((board, initial, original)) = setup() else {
        return;
    };
    for place in [false, true] {
        let mut state = initial.clone();
        let mut game = original.clone();
        draft(&mut game);
        let seat = game.turns.active();
        game.players[seat]
            .relics
            .push(action_test_card("titanprototype"));
        state.production.trade_goods.insert(seat, 3);
        game.component(
            &mut state,
            &board,
            Component::RelicAction {
                alias: "titanprototype".into(),
            },
        )
        .unwrap();
        assert!(!game.relic_ready(seat, "titanprototype"));
        assert!(matches!(
            game.pending_resolution(),
            Some(ResolutionChoice::RelicPrototypeTarget { .. })
        ));
        game.resolve_choice(&mut state, &board, seat, ResolutionDecision::Player(seat))
            .unwrap();
        if place {
            let (h, p, kind) = game
                .prototype_targets(&state, seat)
                .into_iter()
                .find(|(_, _, k)| *k == Kind::Pds)
                .unwrap();
            let payment = ti4_core::game::Payment {
                goods: 3,
                ..Default::default()
            };
            game.resolve_choice(
                &mut state,
                &board,
                seat,
                ResolutionDecision::RelicStructure(h, p.clone(), kind, payment),
            )
            .unwrap();
            assert_eq!(state.production.trade_goods[&seat], 0);
            assert!(state.units.values().any(|u| u.owner == seat
                && u.kind == kind
                && u.location
                    == ti4_core::tactical::Location::Planet {
                        system: h,
                        planet: p.clone()
                    }));
        } else {
            game.resolve_choice(&mut state, &board, seat, ResolutionDecision::Place(false))
                .unwrap();
            assert_eq!(state.production.trade_goods[&seat], 4);
        }
    }
}

#[test]
fn relics_resolve_at_status_end_and_before_agenda_reveal() {
    use ti4_core::resolution::{ResolutionChoice, ResolutionDecision};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    loop {
        let seat = game.turns.active();
        if let Some(card) = game
            .turns
            .cards(seat)
            .unwrap()
            .iter()
            .copied()
            .find(|&c| !game.turns.used(seat, c))
        {
            game.turns.use_strategy(card, false).unwrap();
        }
        game.end_turn(&mut state).unwrap();
        if game.turns.phase() == &Phase::Status {
            break;
        }
    }
    let seat = 0;
    game.players[seat].relics.push(action_test_card("emphidia"));
    game.players[seat]
        .relics
        .push(action_test_card("mawofworlds"));
    let key = state
        .planet_owners
        .iter()
        .find(|(_, &s)| s == seat)
        .map(|(k, _)| k.clone())
        .unwrap();
    state.planet_info.get_mut(&key).unwrap().tomb_of_emphidia = true;
    game.custodians_removed = true;
    game.finish_status(&mut state).unwrap();
    while let Some((s, count)) = game.pending_allocation() {
        game.allocate_status(
            &mut state,
            s,
            Allocation {
                tactical: count,
                ..Default::default()
            },
        )
        .unwrap();
    }
    game.next_round(&board, &mut state).unwrap();
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::RelicEmphidiaPoint { .. })
    ));
    let points = game.players[seat].points;
    game.resolve_choice(&mut state, &board, seat, ResolutionDecision::Place(true))
        .unwrap();
    assert_eq!(game.players[seat].points, points + 1);
    assert!(!game.has_relic(seat, "emphidia"));
    game.next_round(&board, &mut state).unwrap();
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::RelicMaw { .. })
    ));
    assert!(game.agenda.session.is_none());
    let tech = state
        .technology
        .catalog
        .cards
        .keys()
        .find(|a| state.technology.can_gain(seat, a))
        .unwrap()
        .clone();
    game.resolve_choice(
        &mut state,
        &board,
        seat,
        ResolutionDecision::Grant(tech.clone()),
    )
    .unwrap();
    assert!(state.technology.has(seat, &tech));
    assert!(!game.has_relic(seat, "mawofworlds"));
    assert!(game.agenda.session.is_some());
    assert!(state
        .planet_owners
        .iter()
        .filter(|(_, &s)| s == seat)
        .all(|((_, p), _)| state.production.exhausted.contains(&(seat, p.clone()))));
}

#[test]
fn dominus_orb_allows_departure_from_activated_systems() {
    use ti4_core::tactical::{Abilities, Kind, Location};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    let (ship, origin) = state
        .units
        .values()
        .find_map(|u| match u.location {
            Location::Space(h) if u.owner == seat && u.kind == Kind::Carrier => Some((u.id, h)),
            _ => None,
        })
        .unwrap();
    let target = board
        .tiles()
        .map(|t| t.position)
        .find(|&h| {
            state
                .route(
                    &board,
                    ship,
                    h,
                    &Abilities {
                        exit_activated: true,
                        ..Default::default()
                    },
                    false,
                )
                .is_some()
        })
        .unwrap();
    state.tokens.entry(origin).or_default().insert(seat);
    assert!(state
        .route(&board, ship, target, &Abilities::default(), false)
        .is_none());
    game.players[seat]
        .relics
        .push(action_test_card("dominusorb"));
    let mut activation = game.activate(&mut state, &board, target).unwrap();
    game.use_dominus_orb(&mut state, &mut activation).unwrap();
    assert!(!game.has_relic(seat, "dominusorb"));
    assert!(state
        .route(&board, ship, target, &Abilities::default(), false)
        .is_some());
    game.move_tactical_ship(
        &mut state,
        &board,
        &mut activation,
        ship,
        &[],
        &Abilities::default(),
        false,
    )
    .unwrap();
}

#[test]
fn prophets_tears_can_ignore_a_prerequisite_or_draw_after_research() {
    use ti4_core::{game::Component, relics::ProphetsTearsUse};
    let Some((board, initial, original)) = setup() else {
        return;
    };
    for choice in [
        ProphetsTearsUse::IgnorePrerequisite,
        ProphetsTearsUse::DrawAction,
    ] {
        let mut state = initial.clone();
        let mut game = original.clone();
        draft(&mut game);
        let seat = game.turns.active();
        state.technology.factions.insert(seat, "sol".into());
        state.technology.owned.insert(seat, Default::default());
        game.players[seat]
            .relics
            .push(action_test_card("prophetstears"));
        let tech = state
            .technology
            .catalog
            .cards
            .values()
            .find(|c| {
                c.faction.is_none()
                    && state.technology.available(seat, &c.alias)
                    && c.requirements.as_deref().unwrap_or("").len()
                        == usize::from(choice == ProphetsTearsUse::IgnorePrerequisite)
            })
            .unwrap()
            .alias
            .clone();
        game.players[seat].actions.push(action_test_card("focused"));
        game.players[seat].actions.last_mut().unwrap().name = "Focused Research".into();
        state.production.trade_goods.insert(seat, 4);
        game.request_prophets_tears(seat, Some(choice)).unwrap();
        let before = game.players[seat].actions.len();
        game.component(
            &mut state,
            &board,
            Component::FocusedResearch {
                card: "focused".into(),
                technology: tech.clone(),
                specialties: vec![],
                aida: false,
                xander: 0,
            },
        )
        .unwrap();
        assert!(state.technology.has(seat, &tech));
        assert!(!game.relic_ready(seat, "prophetstears"));
        assert_eq!(
            game.players[seat].actions.len(),
            before - usize::from(choice == ProphetsTearsUse::IgnorePrerequisite)
        );
    }
}

#[test]
fn scepter_spends_reinforcements_only_once() {
    use ti4_core::{
        game::Component,
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    game.players[seat].faction = "muaat".into();
    state.technology.factions.insert(seat, "muaat".into());
    game.players[seat].relics.push(action_test_card("emelpar"));
    let ship = state
        .units
        .values_mut()
        .find(|u| u.owner == seat && u.kind == Kind::Carrier)
        .unwrap();
    ship.kind = Kind::WarSun;
    let Location::Space(system) = ship.location else {
        panic!("Expected ship in space")
    };
    game.players[seat].strategic = 1;
    game.request_scepter(seat, true).unwrap();
    game.component(
        &mut state,
        &board,
        Component::StarForge {
            system,
            kind: Kind::Fighter,
        },
    )
    .unwrap();
    assert_eq!(game.players[seat].strategic, 1);
    assert!(!game.relic_ready(seat, "emelpar"));
    assert!(!game.scepter_requested(seat));
    game.players[seat].strategic = 0;
    assert!(!game.can_spend_strategy_token(&state, seat));
}

#[test]
fn relic_component_actions_validate_targets_and_apply_effects() {
    use ti4_core::{
        game::Component,
        resolution::{ResolutionChoice, ResolutionDecision},
    };
    let Some((board, initial, original)) = setup() else {
        return;
    };
    for alias in ["dynamiscore", "nanoforge", "stellarconverter"] {
        let mut state = initial.clone();
        let mut game = original.clone();
        draft(&mut game);
        let seat = game.turns.active();
        let mut relic = action_test_card(alias);
        relic.name = alias.into();
        game.players[seat].relics.push(relic);
        let target = if alias == "nanoforge" {
            let target = state
                .planet_info
                .iter()
                .find(|((h, _), p)| !state.home_systems.contains(h) && !p.legendary && !p.blocked)
                .map(|(k, _)| k.clone())
                .unwrap();
            state.planet_owners.insert(target.clone(), seat);
            Some(target)
        } else if alias == "stellarconverter" {
            let target = state
                .planet_info
                .iter()
                .find(|((h, p), info)| {
                    !state.home_systems.contains(h) && !info.legendary && !info.blocked && p != "mr"
                })
                .map(|(k, _)| k.clone())
                .unwrap();
            let adjacent = board.neighbors(target.0).next().unwrap().position;
            let mut ship = state
                .units
                .values()
                .find(|u| u.kind == ti4_core::tactical::Kind::Dreadnought)
                .unwrap()
                .clone();
            ship.id = 99000;
            ship.owner = seat;
            ship.location = ti4_core::tactical::Location::Space(adjacent);
            state.units.insert(ship.id, ship);
            Some(target)
        } else {
            None
        };
        let goods = state
            .production
            .trade_goods
            .get(&seat)
            .copied()
            .unwrap_or(0);
        game.component(
            &mut state,
            &board,
            Component::RelicAction {
                alias: alias.into(),
            },
        )
        .unwrap();
        if let Some((system, planet)) = target {
            assert!(matches!(
                game.pending_resolution(),
                Some(ResolutionChoice::RelicPlanet { .. })
            ));
            game.resolve_choice(
                &mut state,
                &board,
                seat,
                ResolutionDecision::Planet(system, planet.clone()),
            )
            .unwrap();
            let info = &state.planet_info[&(system, planet.clone())];
            if alias == "nanoforge" {
                assert!(info.legendary);
            } else {
                assert!(info.blocked);
                assert!(!state.planet_owners.contains_key(&(system, planet)));
            }
        } else {
            assert_eq!(
                state.production.trade_goods[&seat],
                goods + u16::from(game.players[seat].commodity_limit)
            );
        }
        assert!(!game.has_relic(seat, alias));
    }
}

#[test]
fn fire_destruction_opens_the_matching_secret_objectives() {
    use ti4_core::{
        fire::FireWindow,
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    for p in &mut game.players {
        p.actions.clear();
        p.secrets.clear();
    }
    let (system, planet) = state.planet_owners.keys().next().unwrap().clone();
    let mut unit = state.units.values().next().unwrap().clone();
    state.units.clear();
    unit.id = 100;
    unit.owner = 0;
    unit.kind = Kind::Flagship;
    unit.location = Location::Space(system);
    state.units.insert(unit.id, unit.clone());
    unit.id = 101;
    unit.owner = 1;
    unit.kind = Kind::Pds;
    unit.location = Location::Planet {
        system,
        planet: planet.clone(),
    };
    state.units.insert(unit.id, unit.clone());
    game.players[1].secrets = vec![action_test_card("dtgs"), action_test_card("ttfd")];
    let mut fire = FireWindow::offense(&state, &board, system, 0, game.players.len()).unwrap();
    let dice = vec![10; fire.dice_count(&state)];
    game.roll_fire(&mut state, &mut fire, &dice).unwrap();
    game.assign_fire_hit(&mut state, &mut fire, 100, false)
        .unwrap();
    assert_eq!(game.action_secret_window().unwrap().1, &["dtgs"]);
    game.score_action_secret(&mut state, &board, 1, "dtgs")
        .unwrap();
    assert_eq!(game.action_secret_window().unwrap().1, &["ttfd"]);
    game.score_action_secret(&mut state, &board, 1, "ttfd")
        .unwrap();
    state.units.clear();
    unit.id = 102;
    unit.owner = 0;
    unit.kind = Kind::Dreadnought;
    unit.location = Location::Space(system);
    state.units.insert(unit.id, unit.clone());
    unit.id = 103;
    unit.owner = 1;
    unit.kind = Kind::Infantry;
    unit.location = Location::Planet {
        system,
        planet: planet.clone(),
    };
    state.units.insert(unit.id, unit);
    state.planet_owners.insert((system, planet.clone()), 1);
    game.players[0].secrets = vec![action_test_card("mew")];
    let mut fire = FireWindow::bombardment(&state, system, 0, &[(102, planet)].into())
        .unwrap()
        .unwrap();
    let dice = vec![10; fire.dice_count(&state)];
    game.roll_fire(&mut state, &mut fire, &dice).unwrap();
    game.assign_fire_hit(&mut state, &mut fire, 103, false)
        .unwrap();
    assert_eq!(game.action_secret_window().unwrap().1, &["mew"]);
}

#[test]
fn barrage_secret_prevents_a_second_secret_in_the_same_combat() {
    use ti4_core::{
        combat::Battle,
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    for p in &mut game.players {
        p.actions.clear();
        p.secrets.clear();
    }
    let system = *state.planets.keys().next().unwrap();
    let mut unit = state.units.values().next().unwrap().clone();
    state.units.clear();
    for (id, owner, kind) in [
        (100, 0, Kind::Destroyer),
        (101, 1, Kind::Fighter),
        (102, 1, Kind::Flagship),
    ] {
        unit.id = id;
        unit.owner = owner;
        unit.kind = kind;
        unit.location = Location::Space(system);
        state.units.insert(id, unit.clone());
    }
    game.players[0].secrets = vec![action_test_card("fwp"), action_test_card("dtgs")];
    let mut battle = Battle::space(&state, system, 0).unwrap().unwrap();
    game.prepare_battle(&state, &board, &mut battle);
    let dice = [
        vec![10; battle.barrage_dice(0)],
        vec![10; battle.barrage_dice(1)],
    ];
    game.roll_barrage(&mut battle, [&dice[0], &dice[1]])
        .unwrap();
    game.collect_yin_agent(&mut state, &mut battle);
    assert_eq!(game.action_secret_window().unwrap().1, &["fwp"]);
    game.score_action_secret(&mut state, &board, 0, "fwp")
        .unwrap();
    assert!(game.action_secret_window().is_none());
    battle.decline_retreat(1).unwrap();
    battle.decline_retreat(0).unwrap();
    let rolls = [
        vec![10; battle.dice_count(0)],
        vec![1; battle.dice_count(1)],
    ];
    battle.roll([&rolls[0], &rolls[1]], [0, 0]).unwrap();
    battle.assign_hit(1, 102, false).unwrap();
    game.collect_yin_agent(&mut state, &mut battle);
    assert!(game.action_secret_window().is_none());
}

#[test]
fn home_planet_loss_and_starting_promissory_note_trigger_secrets() {
    use ti4_core::{
        combat::Battle,
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    for p in &mut game.players {
        p.actions.clear();
        p.secrets.clear();
    }
    let active = game.turns.active();
    let enemy = (active + 1) % game.players.len();
    let (system, planet) = state
        .planet_owners
        .iter()
        .find(|((h, _), &owner)| {
            owner == enemy
                && state.home_systems.contains(h)
                && !state.tokens.get(h).is_some_and(|t| t.contains(&active))
        })
        .map(|(k, _)| k.clone())
        .unwrap();
    let note = game
        .notes
        .iter_mut()
        .find(|n| n.owner == enemy && n.kind.available())
        .unwrap();
    note.holder = active;
    note.in_play = true;
    let note_index = game
        .notes
        .iter()
        .position(|n| n.owner == enemy && n.holder == active && n.in_play)
        .unwrap();
    game.players[active].secrets = vec![action_test_card("baf")];
    game.players[enemy].secrets = vec![action_test_card("bam")];
    let activation = game.activate(&mut state, &board, system).unwrap();
    game.notes[note_index].in_play = false;
    let mut unit = state.units.values().next().unwrap().clone();
    state.units.retain(|_, u| {
        u.location
            != (Location::Planet {
                system,
                planet: planet.clone(),
            })
    });
    unit.id = 10000;
    unit.owner = active;
    unit.kind = Kind::Infantry;
    unit.location = Location::Planet {
        system,
        planet: planet.clone(),
    };
    state.units.insert(unit.id, unit.clone());
    game.claim_planet(&mut state, &activation, &planet).unwrap();
    assert_eq!(game.action_secret_window().unwrap().1, &["bam"]);
    game.score_action_secret(&mut state, &board, enemy, "bam")
        .unwrap();
    state
        .units
        .retain(|_, u| u.location != Location::Space(system));
    for (id, owner) in [(10001, active), (10002, enemy)] {
        unit.id = id;
        unit.owner = owner;
        unit.kind = Kind::Cruiser;
        unit.location = Location::Space(system);
        unit.combat_dice = 1;
        unit.combat_hits_on = 8;
        unit.sustain = false;
        state.units.insert(id, unit.clone());
    }
    let mut battle = Battle::space(&state, system, active).unwrap().unwrap();
    battle.decline_retreat(1).unwrap();
    battle.decline_retreat(0).unwrap();
    battle.roll([&[10], &[1]], [0, 0]).unwrap();
    battle.assign_hit(1, 10002, false).unwrap();
    battle.finish_space_round(&mut state, &board).unwrap();
    game.record_combat_secrets(&state, &board, &battle);
    assert_eq!(game.action_secret_window().unwrap().1, &["baf"]);
}

#[test]
fn status_secrets_can_purge_fragments_or_use_a_promissory_note() {
    use ti4_core::{exploration, game::Card};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    loop {
        let seat = game.turns.active();
        if let Some(card) = game
            .turns
            .cards(seat)
            .unwrap()
            .iter()
            .copied()
            .find(|&c| !game.turns.used(seat, c))
        {
            game.turns.use_strategy(card, false).unwrap();
        }
        game.end_turn(&mut state).unwrap();
        if game.turns.phase() == &Phase::Status {
            break;
        }
    }
    let seat = 0;
    let card = |alias: &str| Card {
        alias: alias.into(),
        name: alias.into(),
        text: String::new(),
        points: 1,
        phase: "Status".into(),
        source: "pok".into(),
    };
    game.players[seat].secrets = vec![card("dhw"), card("sb")];
    let fragment = |id: &str| exploration::Card {
        id: id.into(),
        name: id.into(),
        trait_name: "CULTURAL".into(),
        resolution: "Fragment".into(),
        text: String::new(),
    };
    game.exploration.fragments.insert(
        seat,
        vec![fragment("cf1"), fragment("cf2"), fragment("cf3")],
    );
    assert!(game
        .score_secret_with_fragments(&state, &board, seat, "dhw", &[], &[1, 1])
        .is_err());
    assert_eq!(game.exploration.fragments[&seat].len(), 3);
    let mut notes_game = game.clone();
    let note = notes_game
        .notes
        .iter_mut()
        .find(|n| n.owner != seat && n.kind.available())
        .unwrap();
    note.holder = seat;
    note.in_play = true;
    notes_game
        .score_secret(&state, &board, seat, "sb", &[])
        .unwrap();
    game.score_secret_with_fragments(&state, &board, seat, "dhw", &[], &[0, 2])
        .unwrap();
    assert_eq!(game.exploration.fragments[&seat][0].id, "cf2");
    assert_eq!(game.players[seat].points, notes_game.players[seat].points);
}

#[test]
fn agenda_secrets_score_before_election_and_after_the_third_law() {
    use ti4_core::{agenda::Law, game::Card};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    for p in &mut game.players {
        p.secrets.clear();
    }
    let agenda = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "minister_peace")
        .unwrap()
        .clone();
    for alias in ["minister_war", "minister_industry"] {
        let card = game
            .agenda
            .deck
            .iter()
            .find(|c| c.alias == alias)
            .unwrap()
            .clone();
        game.agenda.laws.push(Law {
            card,
            target: "player:1".into(),
        });
    }
    game.agenda.deck = vec![agenda.clone(), agenda];
    enter_agenda(&board, &mut state, &mut game);
    let seat = 0;
    let card = |alias: &str| Card {
        alias: alias.into(),
        name: alias.into(),
        text: String::new(),
        points: 1,
        phase: "Agenda".into(),
        source: "pok".into(),
    };
    game.players[seat].secrets = vec![card("dtd"), card("dp")];
    let first = game.agenda.current(game.speaker).unwrap();
    let planet = state
        .planet_owners
        .iter()
        .find(|(k, &s)| s == first && state.production.influence.get(*k).copied().unwrap_or(0) > 0)
        .unwrap()
        .0
         .1
        .clone();
    game.cast_vote(
        &mut state,
        &board,
        first,
        Some("player:0"),
        &[planet].into(),
    )
    .unwrap();
    while game.agenda.current(game.speaker).is_some() {
        let voter = game.agenda.current(game.speaker).unwrap();
        game.cast_vote(&mut state, &board, voter, None, &Default::default())
            .unwrap();
    }
    assert_eq!(game.action_secret_window().unwrap().1, &["dtd"]);
    assert_eq!(game.agenda.laws.len(), 2);
    game.score_action_secret(&mut state, &board, seat, "dtd")
        .unwrap();
    assert!(game.resume_agenda_secrets(&mut state, &board).unwrap());
    assert_eq!(game.agenda.laws.len(), 3);
    assert_eq!(game.action_secret_window().unwrap().1, &["dp"]);
    game.score_action_secret(&mut state, &board, seat, "dp")
        .unwrap();
    assert!(game.resume_agenda_secrets(&mut state, &board).unwrap());
    assert!(game.agenda.session.is_some());
}

#[test]
fn minister_of_peace_interrupts_before_activation_effects() {
    use ti4_core::{
        agenda::Law,
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::Location,
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    for player in &mut game.players {
        player.actions.clear();
    }
    let active = game.turns.active();
    let owner = (active + 1) % game.players.len();
    let card = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "minister_peace")
        .unwrap()
        .clone();
    game.agenda.laws.push(Law {
        card,
        target: format!("player:{owner}"),
    });
    state
        .technology
        .owned
        .entry(active)
        .or_default()
        .insert("fl".into());
    let target = *state
        .planets
        .keys()
        .find(|h| !state.tokens.get(h).is_some_and(|t| t.contains(&active)))
        .unwrap();
    let mut unit = state
        .units
        .values()
        .find(|u| u.kind.is_ship())
        .unwrap()
        .clone();
    unit.id = 10000;
    unit.owner = owner;
    unit.location = Location::Space(target);
    state.units.insert(unit.id, unit);
    let mut kept = game.clone();
    let mut kept_state = state.clone();
    let kept_activation = kept.activate(&mut kept_state, &board, target).unwrap();
    let activation = game.activate(&mut state, &board, target).unwrap();
    assert!(!activation.can_cancel());
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::MinisterPeace { seat }) if *seat == owner)
    );
    kept.resolve_choice(
        &mut kept_state,
        &board,
        owner,
        ResolutionDecision::Place(false),
    )
    .unwrap();
    let kept_activation = kept
        .resume_minister_peace(&mut kept_state, kept_activation)
        .unwrap()
        .unwrap();
    assert!(kept.agenda.owned_by("minister_peace", owner));
    kept.finish_tactical(&mut kept_state, kept_activation)
        .unwrap();
    assert_eq!(kept.turns.active(), active);
    game.resolve_choice(&mut state, &board, owner, ResolutionDecision::Place(true))
        .unwrap();
    assert!(game
        .resume_minister_peace(&mut state, activation)
        .unwrap()
        .is_none());
    assert!(!game.agenda.has_law("minister_peace"));
    assert_ne!(game.turns.active(), active);
    assert!(state
        .tokens
        .get(&target)
        .is_some_and(|tokens| tokens.contains(&active)));
}

#[test]
fn computer_invades_and_claims_a_defended_planet() {
    check_computer_invasion_with_peace(None);
}

#[test]
fn computer_invasion_can_be_interrupted_or_resumed_by_minister() {
    check_computer_invasion_with_peace(Some(false));
    check_computer_invasion_with_peace(Some(true));
}

fn check_computer_invasion_with_peace(peace: Option<bool>) {
    use ti4_core::{
        bot::Bot,
        combat::Outcome,
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    for player in &mut game.players {
        player.actions.clear();
    }
    let seat = game.turns.active();
    let enemy = (seat + 1) % game.players.len();
    if peace.is_some() {
        let card = game
            .agenda
            .deck
            .iter()
            .find(|c| c.alias == "minister_peace")
            .unwrap()
            .clone();
        game.agenda.laws.push(ti4_core::agenda::Law {
            card,
            target: format!("player:{enemy}"),
        });
    }
    let (target, planet) = state
        .planet_owners
        .keys()
        .find(|(h, p)| {
            p != "mr"
                && board.neighbors(*h).next().is_some()
                && !state
                    .planet_info
                    .get(&(*h, p.clone()))
                    .is_some_and(|i| i.blocked)
        })
        .unwrap()
        .clone();
    let origin = board.neighbors(target).next().unwrap().position;
    for (&system, planets) in &state.planets {
        for planet in planets {
            state.planet_owners.insert((system, planet.clone()), seat);
        }
    }
    state.planet_owners.insert((target, planet.clone()), enemy);
    let mut unit = state.units.values().next().unwrap().clone();
    state.units.clear();
    state.tokens.clear();
    unit.id = 1;
    unit.owner = seat;
    unit.kind = Kind::Carrier;
    unit.location = Location::Space(origin);
    unit.move_value = 2;
    unit.capacity = 4;
    unit.combat_hits_on = 9;
    unit.combat_dice = 1;
    unit.sustain = false;
    state.units.insert(1, unit.clone());
    unit.id = 2;
    unit.kind = Kind::Infantry;
    unit.capacity = 0;
    unit.capacity_used = 1;
    unit.combat_hits_on = 4;
    unit.location = Location::Cargo { carrier: 1 };
    state.units.insert(2, unit.clone());
    unit.id = 3;
    unit.owner = enemy;
    unit.combat_hits_on = 10;
    unit.location = Location::Planet {
        system: target,
        planet: planet.clone(),
    };
    state.units.insert(3, unit);
    let mut bot = Bot::default();
    let mut saw_ground = false;
    let mut saw_peace = false;
    for _ in 0..500 {
        bot.step(&mut game, &mut state, &board, usize::MAX).unwrap();
        if matches!(
            game.pending_resolution(),
            Some(ti4_core::resolution::ResolutionChoice::MinisterPeace { .. })
        ) {
            saw_peace = true;
            let play = peace.unwrap();
            assert!(!bot.step(&mut game, &mut state, &board, enemy).unwrap());
            game.resolve_choice(
                &mut state,
                &board,
                enemy,
                ti4_core::resolution::ResolutionDecision::Place(play),
            )
            .unwrap();
            if play {
                bot.step(&mut game, &mut state, &board, usize::MAX).unwrap();
                assert!(!bot.has_pending_attack());
                assert_eq!(state.planet_owners.get(&(target, planet)), Some(&enemy));
                assert_ne!(game.turns.active(), seat);
                return;
            }
        }
        if let Some(mut battle) = bot.take_battle() {
            saw_ground |= !battle.is_space();
            for _ in 0..500 {
                if battle.round_needs_finish() {
                    battle.finish_space_round(&mut state, &board).unwrap();
                } else if battle.outcome() != Outcome::Ongoing {
                    break;
                } else {
                    assert!(Bot::combat_step(
                        &mut game,
                        &mut state,
                        &board,
                        &mut battle,
                        usize::MAX
                    )
                    .unwrap());
                }
            }
            assert_ne!(battle.outcome(), Outcome::Ongoing);
            game.record_combat_end(&state, &board, &battle);
            battle.apply(&mut state).unwrap();
            bot.complete_battle();
        }
        if saw_ground && !bot.has_pending_attack() {
            break;
        }
    }
    assert!(saw_ground);
    assert_eq!(saw_peace, peace.is_some());
    assert_eq!(state.planet_owners.get(&(target, planet)), Some(&seat));
}

#[test]
fn computer_attack_hands_off_combat_and_finishes_the_tactical_action() {
    use ti4_core::{
        bot::Bot,
        combat::Outcome,
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    for player in &mut game.players {
        player.actions.clear();
    }
    let seat = game.turns.active();
    let enemy = (seat + 1) % game.players.len();
    let origin = board
        .tiles()
        .find(|t| board.neighbors(t.position).next().is_some())
        .unwrap()
        .position;
    let target = board.neighbors(origin).next().unwrap().position;
    let mut ship = state.units.values().next().unwrap().clone();
    state.units.clear();
    state.tokens.clear();
    ship.id = 1;
    ship.owner = seat;
    ship.kind = Kind::Dreadnought;
    ship.location = Location::Space(origin);
    ship.move_value = 2;
    ship.capacity = 0;
    ship.combat_hits_on = 5;
    ship.combat_dice = 1;
    ship.sustain = true;
    ship.damaged = false;
    state.units.insert(1, ship.clone());
    ship.id = 2;
    ship.owner = enemy;
    ship.kind = Kind::Cruiser;
    ship.location = Location::Space(target);
    ship.combat_hits_on = 8;
    ship.sustain = false;
    state.units.insert(2, ship);
    let mut bot = Bot::default();
    let mut battle = None;
    for _ in 0..30 {
        bot.step(&mut game, &mut state, &board, usize::MAX).unwrap();
        if let Some(b) = bot.take_battle() {
            battle = Some(b);
            break;
        }
    }
    let mut battle = battle.expect("computer should attack the weaker fleet");
    assert!(bot.has_pending_attack());
    for _ in 0..500 {
        if battle.round_needs_finish() {
            battle.finish_space_round(&mut state, &board).unwrap();
        } else if battle.outcome() != Outcome::Ongoing {
            break;
        } else {
            assert!(
                Bot::combat_step(&mut game, &mut state, &board, &mut battle, usize::MAX).unwrap()
            );
        }
    }
    assert_ne!(battle.outcome(), Outcome::Ongoing);
    game.record_combat_end(&state, &board, &battle);
    battle.apply(&mut state).unwrap();
    bot.complete_battle();
    for _ in 0..10 {
        if !bot.has_pending_attack() {
            break;
        }
        bot.step(&mut game, &mut state, &board, usize::MAX).unwrap();
    }
    assert!(!bot.has_pending_attack());
}

#[test]
fn plowshares_cannot_place_infantry_on_a_demilitarized_planet() {
    use ti4_core::tactical::Location;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let agenda = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "plowshares")
        .unwrap()
        .clone();
    game.agenda.deck = vec![agenda.clone(), agenda];
    enter_agenda(&board, &mut state, &mut game);
    let (system, planet) = state.planet_owners.keys().next().unwrap().clone();
    state
        .planet_info
        .entry((system, planet.clone()))
        .or_default()
        .blocked = true;
    let location = Location::Planet {
        system,
        planet: planet.clone(),
    };
    state.units.retain(|_, u| u.location != location);
    for _ in 0..3 {
        let seat = game.agenda.current(game.speaker).unwrap();
        game.cast_vote(&mut state, &board, seat, None, &Default::default())
            .unwrap();
    }
    game.break_agenda_tie(&mut state, &board, game.speaker, "against")
        .unwrap();
    assert!(!state.units.values().any(|u| u.location == location));
    assert_eq!(game.agenda.session.as_ref().unwrap().number, 2);
}

#[test]
fn deadly_plot_discards_an_agenda_without_resolving_or_awarding_riders() {
    use ti4_core::resolution::{ResolutionChoice, ResolutionDecision};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let agenda = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "revolution")
        .unwrap()
        .clone();
    game.agenda.deck = vec![agenda.clone(), agenda];
    enter_agenda(&board, &mut state, &mut game);
    for p in &mut game.players {
        p.actions.retain(|c| {
            !matches!(
                c.name.as_str(),
                "Sabotage" | "Bribery" | "Distinguished Councilor"
            )
        });
    }
    let mut plot = rider_card("deadly_plot");
    plot.name = "Deadly Plot".into();
    let mut sabotage = rider_card("sabotage_test");
    sabotage.name = "Sabotage".into();
    game.players[0].actions.push(plot);
    game.players[2].actions.push(sabotage);
    for _ in 0..3 {
        let seat = game.agenda.current(game.speaker).unwrap();
        let planets = state
            .planet_owners
            .iter()
            .filter_map(|(key, &owner)| {
                (owner == seat
                    && state.production.influence.get(key).copied().unwrap_or(0) > 0
                    && !state.production.exhausted.contains(&(seat, key.1.clone())))
                .then(|| key.1.clone())
            })
            .collect();
        game.cast_vote(
            &mut state,
            &board,
            seat,
            Some(if seat == 0 { "against" } else { "for" }),
            &planets,
        )
        .unwrap();
    }
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::DeadlyPlot { seat: 0, .. })
    ));
    let mut canceled = game.clone();
    let mut canceled_state = state.clone();
    canceled
        .resolve_choice(
            &mut canceled_state,
            &board,
            0,
            ResolutionDecision::Place(true),
        )
        .unwrap();
    canceled
        .resolve_choice(
            &mut canceled_state,
            &board,
            2,
            ResolutionDecision::Sabotage(Some("sabotage_test".into())),
        )
        .unwrap();
    assert!(canceled.agenda.has_law("revolution"));
    game.resolve_choice(&mut state, &board, 0, ResolutionDecision::Place(true))
        .unwrap();
    game.resolve_choice(&mut state, &board, 2, ResolutionDecision::Sabotage(None))
        .unwrap();
    assert!(!game.agenda.has_law("revolution"));
    assert_eq!(game.agenda.session.as_ref().unwrap().number, 2);
    for ((_, planet), &owner) in &state.planet_owners {
        if owner == 0 {
            assert!(state.production.exhausted.contains(&(0, planet.clone())));
        }
    }
}

#[test]
fn invasion_cards_resolve_before_landing_and_parley_can_be_sabotaged() {
    use ti4_core::{
        game::Card,
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let actor = game.turns.active();
    let defender = (0..game.players.len()).find(|&s| s != actor).unwrap();
    let saboteur = (0..game.players.len())
        .find(|&s| s != actor && s != defender)
        .unwrap();
    let (system, planets) = state
        .planets
        .iter()
        .find(|(h, p)| {
            p.len() >= 2
                && !state.tokens.get(h).is_some_and(|t| t.contains(&actor))
                && !p.iter().any(|p| p == "mr")
        })
        .map(|(&h, p)| (h, p.clone()))
        .unwrap();
    let planet = planets.iter().next().unwrap().clone();
    let source = planets.iter().nth(1).unwrap().clone();
    state
        .planet_owners
        .insert((system, planet.clone()), defender);
    state
        .planet_owners
        .insert((system, source.clone()), defender);
    let mut ship = state
        .units
        .values()
        .find(|u| u.kind == Kind::Carrier)
        .unwrap()
        .clone();
    ship.id = 90001;
    ship.owner = actor;
    ship.location = Location::Space(system);
    state.units.insert(ship.id, ship);
    let mut infantry = state
        .units
        .values()
        .find(|u| u.kind == Kind::Infantry)
        .unwrap()
        .clone();
    infantry.id = 90002;
    infantry.owner = actor;
    infantry.location = Location::Cargo { carrier: 90001 };
    state.units.insert(infantry.id, infantry.clone());
    infantry.id = 90003;
    infantry.owner = defender;
    infantry.damaged = true;
    infantry.location = Location::Planet {
        system,
        planet: source.clone(),
    };
    state.units.insert(infantry.id, infantry);
    let card = |alias: &str, name: &str| Card {
        alias: alias.into(),
        name: name.into(),
        text: String::new(),
        points: 0,
        phase: "Action".into(),
        source: "base".into(),
    };
    for p in &mut game.players {
        p.actions.retain(|c| {
            !matches!(
                c.name.as_str(),
                "Sabotage" | "Counterstroke" | "Decoy Operation"
            )
        });
    }
    game.players[defender]
        .actions
        .push(card("parley", "Parley"));
    game.players[defender]
        .actions
        .push(card("ghost_squad", "Ghost Squad"));
    game.players[saboteur]
        .actions
        .push(card("sabotage_test", "Sabotage"));
    let activation = game.activate(&mut state, &board, system).unwrap();
    assert!(!game
        .land(&mut state, &activation, &planet, &[90002])
        .unwrap());
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::Parley { seat }) if *seat == defender)
    );
    let mut canceled = game.clone();
    let mut canceled_state = state.clone();
    canceled
        .resolve_choice(
            &mut canceled_state,
            &board,
            defender,
            ResolutionDecision::Place(true),
        )
        .unwrap();
    canceled
        .resolve_choice(
            &mut canceled_state,
            &board,
            saboteur,
            ResolutionDecision::Sabotage(Some("sabotage_test".into())),
        )
        .unwrap();
    canceled
        .resolve_choice(
            &mut canceled_state,
            &board,
            defender,
            ResolutionDecision::Place(false),
        )
        .unwrap();
    assert!(canceled
        .resume_invasion_landing(&mut canceled_state)
        .unwrap()
        .is_some());
    assert_eq!(
        canceled_state.units[&90002].location,
        (Location::Planet {
            system,
            planet: planet.clone()
        })
    );
    game.resolve_choice(
        &mut state,
        &board,
        defender,
        ResolutionDecision::Place(true),
    )
    .unwrap();
    game.resolve_choice(
        &mut state,
        &board,
        saboteur,
        ResolutionDecision::Sabotage(None),
    )
    .unwrap();
    game.resolve_choice(
        &mut state,
        &board,
        defender,
        ResolutionDecision::Place(true),
    )
    .unwrap();
    game.resolve_choice(
        &mut state,
        &board,
        saboteur,
        ResolutionDecision::Sabotage(None),
    )
    .unwrap();
    game.resolve_choice(
        &mut state,
        &board,
        defender,
        ResolutionDecision::Planet(system, planet.clone()),
    )
    .unwrap();
    game.resolve_choice(
        &mut state,
        &board,
        defender,
        ResolutionDecision::Unit(90003),
    )
    .unwrap();
    game.resolve_choice(&mut state, &board, defender, ResolutionDecision::Decline)
        .unwrap();
    assert!(game.resume_invasion_landing(&mut state).unwrap().is_none());
    assert_eq!(
        state.units[&90002].location,
        (Location::Cargo { carrier: 90001 })
    );
    assert_eq!(
        state.units[&90003].location,
        (Location::Planet {
            system,
            planet: planet.clone()
        })
    );
    assert!(state.units[&90003].damaged);
    assert!(game
        .land(&mut state, &activation, &planet, &[90002])
        .is_err());
}

#[test]
fn legal_text_changes_the_elected_player_before_the_agenda_resolves() {
    use ti4_core::resolution::{ResolutionChoice, ResolutionDecision};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let minister = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "minister_policy")
        .unwrap()
        .clone();
    game.agenda.deck = vec![minister.clone(), minister];
    enter_agenda(&board, &mut state, &mut game);
    for p in &mut game.players {
        p.actions.retain(|c| {
            !matches!(
                c.name.as_str(),
                "Sabotage" | "Distinguished Councilor" | "Bribery"
            )
        });
    }
    let mut confounding = rider_card("confounding");
    confounding.name = "Confounding Legal Text".into();
    let mut confusing = rider_card("confusing");
    confusing.name = "Confusing Legal Text".into();
    let mut sabotage = rider_card("sabotage_test");
    sabotage.name = "Sabotage".into();
    game.players[2].actions.extend([confounding, confusing]);
    game.players[0].actions.push(sabotage);
    for index in 0..3 {
        let seat = game.agenda.current(game.speaker).unwrap();
        let planets = if index == 0 {
            state
                .planet_owners
                .iter()
                .find_map(|(key, &owner)| {
                    (owner == seat
                        && state.production.influence.get(key).copied().unwrap_or(0) > 0
                        && !state.production.exhausted.contains(&(seat, key.1.clone())))
                    .then(|| [key.1.clone()].into_iter().collect())
                })
                .unwrap()
        } else {
            Default::default()
        };
        game.cast_vote(
            &mut state,
            &board,
            seat,
            (index == 0).then_some("player:1"),
            &planets,
        )
        .unwrap();
    }
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::LegalText {
            seat: 2,
            elected: 1,
            ..
        })
    ));
    let mut canceled = game.clone();
    let mut canceled_state = state.clone();
    canceled
        .resolve_choice(
            &mut canceled_state,
            &board,
            2,
            ResolutionDecision::Place(true),
        )
        .unwrap();
    canceled
        .resolve_choice(
            &mut canceled_state,
            &board,
            0,
            ResolutionDecision::Sabotage(Some("sabotage_test".into())),
        )
        .unwrap();
    assert!(canceled.agenda.owned_by("minister_policy", 1));
    game.resolve_choice(&mut state, &board, 2, ResolutionDecision::Place(true))
        .unwrap();
    game.resolve_choice(&mut state, &board, 0, ResolutionDecision::Sabotage(None))
        .unwrap();
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::LegalText {
            seat: 2,
            elected: 2,
            ..
        })
    ));
    game.resolve_choice(&mut state, &board, 2, ResolutionDecision::Place(true))
        .unwrap();
    game.resolve_choice(&mut state, &board, 0, ResolutionDecision::Sabotage(None))
        .unwrap();
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::LegalTextPlayer { seat: 2 })
    ));
    game.resolve_choice(&mut state, &board, 2, ResolutionDecision::Player(0))
        .unwrap();
    assert!(game.agenda.owned_by("minister_policy", 0));
}

#[test]
fn hel_titans_participate_in_ground_combat_and_block_planet_control() {
    use ti4_core::{
        combat::Battle,
        tactical::{Kind, Location},
    };
    let Some((_board, mut state, _game)) = setup() else {
        return;
    };
    let (system, planet) = state
        .planet_owners
        .iter()
        .find_map(|(key, &owner)| (owner == 1).then(|| key.clone()))
        .unwrap();
    state.technology.factions.insert(1, "titans".into());
    let location = Location::Planet {
        system,
        planet: planet.clone(),
    };
    let mut unit = state
        .units
        .values()
        .find(|u| u.kind == Kind::Infantry)
        .unwrap()
        .clone();
    state.units.retain(|_, u| u.location != location);
    unit.id = 90001;
    unit.owner = 0;
    unit.location = location.clone();
    unit.combat_hits_on = 8;
    unit.combat_dice = 1;
    state.units.insert(unit.id, unit.clone());
    unit.id = 90002;
    unit.owner = 1;
    unit.kind = Kind::Pds;
    unit.combat_hits_on = 7;
    unit.sustain = true;
    state.units.insert(unit.id, unit);
    let battle = Battle::ground(&state, system, &planet, 0).unwrap().unwrap();
    assert_eq!(battle.dice_count(1), 1);
    assert_eq!(battle.hit_threshold(1, 90002), Some(7));
    let board = _board;
    let activation = state.activate(&board, 0, system).unwrap();
    assert_eq!(
        state.claim(&activation, &planet),
        Err("Hostile ground forces remain")
    );
    state.technology.factions.insert(1, "sol".into());
    assert!(Battle::ground(&state, system, &planet, 0)
        .unwrap()
        .is_none());
    state.claim(&activation, &planet).unwrap();
}

#[test]
fn reveal_prototype_researches_a_participating_upgrade_after_sabotage() {
    use ti4_core::{
        combat::Battle,
        game::{Card, Payment},
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    for p in &mut game.players {
        p.actions.clear();
    }
    game.players[0].faction = "sol".into();
    state.technology.factions.insert(0, "sol".into());
    let basic: Vec<_> = state
        .technology
        .catalog
        .cards
        .values()
        .filter(|c| c.faction.is_none() && !c.is_upgrade())
        .map(|c| c.alias.clone())
        .collect();
    state.technology.owned.entry(0).or_default().extend(basic);
    state.production.trade_goods.insert(0, 4);
    let card = |alias: &str, name: &str| Card {
        alias: alias.into(),
        name: name.into(),
        text: String::new(),
        points: 0,
        phase: "Action".into(),
        source: "pok".into(),
    };
    game.players[0]
        .actions
        .push(card("reveal_prototype", "Reveal Prototype"));
    let h = ti4_core::hex::Hex { q: 0, r: 0 };
    let mut ship = state
        .units
        .values()
        .find(|u| u.kind == Kind::Destroyer)
        .unwrap()
        .clone();
    state.units.clear();
    for (id, owner) in [(90000, 0), (90001, 1)] {
        ship.id = id;
        ship.owner = owner;
        ship.location = Location::Space(h);
        state.units.insert(id, ship.clone());
    }
    let mut battle = Battle::space(&state, h, 0).unwrap().unwrap();
    let mut nekro = game.clone();
    let mut nekro_state = state.clone();
    nekro.players[0].faction = "nekro".into();
    nekro_state.technology.factions.insert(0, "nekro".into());
    let mut nekro_battle = battle.clone();
    nekro.prepare_battle(&nekro_state, &board, &mut nekro_battle);
    nekro
        .resolve_choice(&mut nekro_state, &board, 0, ResolutionDecision::Place(true))
        .unwrap();
    nekro
        .resolve_choice(
            &mut nekro_state,
            &board,
            0,
            ResolutionDecision::Prototype {
                alias: None,
                specialties: Vec::new(),
                aida: false,
                payment: Payment {
                    goods: 4,
                    ..Payment::default()
                },
            },
        )
        .unwrap();
    assert!(matches!(
        nekro.pending_resolution(),
        Some(ResolutionChoice::RiderCommands { seat: 0, count: 3 })
    ));
    game.prepare_battle(&state, &board, &mut battle);
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::RevealPrototype { seat: 0, .. })
    ));
    let mut canceled = game.clone();
    let mut canceled_state = state.clone();
    canceled.players[1]
        .actions
        .push(card("sabotage_test", "Sabotage"));
    canceled
        .resolve_choice(
            &mut canceled_state,
            &board,
            0,
            ResolutionDecision::Place(true),
        )
        .unwrap();
    canceled
        .resolve_choice(
            &mut canceled_state,
            &board,
            1,
            ResolutionDecision::Sabotage(Some("sabotage_test".into())),
        )
        .unwrap();
    assert_eq!(canceled_state.production.trade_goods[&0], 4);
    game.resolve_choice(&mut state, &board, 0, ResolutionDecision::Place(true))
        .unwrap();
    let kinds = vec![Kind::Destroyer];
    let (alias, specialties, aida, payment) = game.prototype_plan(&state, 0, &kinds).unwrap();
    assert!(game
        .resolve_choice(
            &mut state,
            &board,
            0,
            ResolutionDecision::Prototype {
                alias: Some(alias.clone()),
                specialties: specialties.clone(),
                aida,
                payment: Payment::default()
            }
        )
        .is_err());
    game.resolve_choice(
        &mut state,
        &board,
        0,
        ResolutionDecision::Prototype {
            alias: Some(alias.clone()),
            specialties,
            aida,
            payment,
        },
    )
    .unwrap();
    assert!(state.technology.has(0, &alias));
    battle.refresh_unit_profiles(&state);
    assert!(game.pending_resolution().is_none());
}

#[test]
fn reverse_engineer_recovers_component_discards_and_can_be_sabotaged() {
    use ti4_core::{
        game::{Card, Component},
        resolution::{ResolutionChoice, ResolutionDecision},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let actor = game.turns.active();
    let owner = (0..game.players.len()).find(|&s| s != actor).unwrap();
    let saboteur = (0..game.players.len())
        .find(|&s| s != actor && s != owner)
        .unwrap();
    let card = |alias: &str, name: &str| Card {
        alias: alias.into(),
        name: name.into(),
        text: String::new(),
        points: 0,
        phase: "Action".into(),
        source: "pok".into(),
    };
    for p in &mut game.players {
        p.actions.clear();
    }
    game.players[actor]
        .actions
        .push(card("economic_initiative", "Economic Initiative"));
    game.players[owner]
        .actions
        .push(card("reverse_engineer", "Reverse Engineer"));
    game.component(
        &mut state,
        &board,
        Component::EconomicInitiative {
            card: "economic_initiative".into(),
        },
    )
    .unwrap();
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::ReverseEngineer { seat, .. }) if *seat == owner)
    );
    let mut canceled = game.clone();
    let mut canceled_state = state.clone();
    canceled.players[saboteur]
        .actions
        .push(card("sabotage_test", "Sabotage"));
    canceled
        .resolve_choice(
            &mut canceled_state,
            &board,
            owner,
            ResolutionDecision::Place(true),
        )
        .unwrap();
    canceled
        .resolve_choice(
            &mut canceled_state,
            &board,
            saboteur,
            ResolutionDecision::Sabotage(Some("sabotage_test".into())),
        )
        .unwrap();
    assert!(!canceled.players[owner]
        .actions
        .iter()
        .any(|c| c.alias == "economic_initiative"));
    game.resolve_choice(&mut state, &board, owner, ResolutionDecision::Place(true))
        .unwrap();
    assert!(game.players[owner]
        .actions
        .iter()
        .any(|c| c.alias == "economic_initiative"));
    assert!(game.pending_resolution().is_none());
}

#[test]
fn coup_ends_the_turn_without_exhausting_the_strategy_card() {
    use ti4_core::{
        game::Card,
        resolution::{ResolutionChoice, ResolutionDecision},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let actor = game.turns.active();
    let owner = (0..game.players.len()).find(|&s| s != actor).unwrap();
    let saboteur = (0..game.players.len())
        .find(|&s| s != actor && s != owner)
        .unwrap();
    let card = |alias: &str, name: &str| Card {
        alias: alias.into(),
        name: name.into(),
        text: String::new(),
        points: 0,
        phase: "Action".into(),
        source: "pok".into(),
    };
    for p in &mut game.players {
        p.actions.retain(|c| c.name != "Sabotage");
    }
    game.players[owner]
        .actions
        .push(card("coup", "Coup d'Etat"));
    game.players[saboteur]
        .actions
        .push(card("sabotage_test", "Sabotage"));
    game.start_strategy(&state, 1).unwrap();
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::Coup { seat, .. }) if *seat == owner)
    );
    assert!(!game.turns.used(actor, 1));
    let mut canceled = game.clone();
    let mut canceled_state = state.clone();
    canceled
        .resolve_choice(
            &mut canceled_state,
            &board,
            owner,
            ResolutionDecision::Place(true),
        )
        .unwrap();
    canceled
        .resolve_choice(
            &mut canceled_state,
            &board,
            saboteur,
            ResolutionDecision::Sabotage(Some("sabotage_test".into())),
        )
        .unwrap();
    assert!(canceled.turns.used(actor, 1));
    assert_eq!(canceled.strategy.as_ref().unwrap().card, 1);
    game.resolve_choice(&mut state, &board, owner, ResolutionDecision::Place(true))
        .unwrap();
    game.resolve_choice(
        &mut state,
        &board,
        saboteur,
        ResolutionDecision::Sabotage(None),
    )
    .unwrap();
    assert!(!game.turns.used(actor, 1));
    assert!(!game.turns.passed(actor));
    assert_ne!(game.turns.active(), actor);
    assert!(game.strategy.is_none());
}

#[test]
fn public_disgrace_interrupts_draft_and_sabotage_preserves_the_pick() {
    use ti4_core::{
        game::Card,
        resolution::{ResolutionChoice, ResolutionDecision},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    common::finish_starting_secrets(&mut game);
    let chooser = game.turns.active();
    let owner = (0..game.players.len()).find(|&s| s != chooser).unwrap();
    let saboteur = (0..game.players.len())
        .find(|&s| s != chooser && s != owner)
        .unwrap();
    let card = |alias: &str, name: &str| Card {
        alias: alias.into(),
        name: name.into(),
        text: String::new(),
        points: 0,
        phase: "Action".into(),
        source: "base".into(),
    };
    for p in &mut game.players {
        p.actions.retain(|c| c.name != "Sabotage");
    }
    game.players[owner]
        .actions
        .push(card("disgrace", "Public Disgrace"));
    game.players[saboteur]
        .actions
        .push(card("sabotage_test", "Sabotage"));
    game.pick(1).unwrap();
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::PublicDisgrace { seat, .. }) if *seat == owner)
    );
    assert!(game.turns.cards(chooser).unwrap().is_empty());
    let mut canceled = game.clone();
    let mut canceled_state = state.clone();
    canceled
        .resolve_choice(
            &mut canceled_state,
            &board,
            owner,
            ResolutionDecision::Place(true),
        )
        .unwrap();
    canceled
        .resolve_choice(
            &mut canceled_state,
            &board,
            saboteur,
            ResolutionDecision::Sabotage(Some("sabotage_test".into())),
        )
        .unwrap();
    assert!(canceled.turns.cards(chooser).unwrap().contains(&1));
    game.resolve_choice(&mut state, &board, owner, ResolutionDecision::Place(true))
        .unwrap();
    game.resolve_choice(
        &mut state,
        &board,
        saboteur,
        ResolutionDecision::Sabotage(None),
    )
    .unwrap();
    assert!(!game.strategy_available(1));
    assert!(game.pick(1).is_err());
    game.pick(2).unwrap();
    assert!(game.turns.cards(chooser).unwrap().contains(&2));
    assert!(game.strategy_available(1));
}

#[test]
fn decoy_operation_moves_up_to_two_ground_forces_after_sabotage_window() {
    use ti4_core::{
        game::Card,
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let actor = game.turns.active();
    let (owner, system, planet) = state
        .units
        .values()
        .find_map(|u| {
            if u.owner == actor || !matches!(u.kind, Kind::Pds | Kind::SpaceDock) {
                return None;
            }
            let Location::Planet { system, planet } = &u.location else {
                return None;
            };
            (state.planet_owners.get(&(*system, planet.clone())) == Some(&u.owner))
                .then(|| (u.owner, *system, planet.clone()))
        })
        .unwrap();
    let source = state
        .planet_owners
        .iter()
        .find_map(|((h, p), &s)| {
            (s == owner && (*h != system || *p != planet)).then(|| (*h, p.clone()))
        })
        .unwrap_or_else(|| {
            state
                .planet_owners
                .keys()
                .find(|(h, p)| *h != system || *p != planet)
                .unwrap()
                .clone()
        });
    state.planet_owners.insert(source.clone(), owner);
    let template = state
        .units
        .values()
        .find(|u| u.owner == owner && u.kind == Kind::Infantry)
        .unwrap()
        .clone();
    for id in 90001..=90003 {
        let mut unit = template.clone();
        unit.id = id;
        if id == 90001 {
            unit.kind = Kind::Mech;
            unit.damaged = true;
        }
        unit.location = Location::Planet {
            system: source.0,
            planet: source.1.clone(),
        };
        state.units.insert(id, unit);
    }
    let card = |alias: &str, name: &str| Card {
        alias: alias.into(),
        name: name.into(),
        text: String::new(),
        points: 0,
        phase: "Action".into(),
        source: "pok".into(),
    };
    for p in &mut game.players {
        p.actions.retain(|c| c.name != "Sabotage");
    }
    let saboteur = actor;
    game.players[owner]
        .actions
        .push(card("decoy", "Decoy Operation"));
    game.players[saboteur]
        .actions
        .push(card("sabotage_test", "Sabotage"));
    let _activation = game.activate(&mut state, &board, system).unwrap();
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::DecoyOperation { seat, .. }) if *seat == owner)
    );
    let mut canceled = game.clone();
    let mut canceled_state = state.clone();
    canceled
        .resolve_choice(
            &mut canceled_state,
            &board,
            owner,
            ResolutionDecision::Place(true),
        )
        .unwrap();
    canceled
        .resolve_choice(
            &mut canceled_state,
            &board,
            saboteur,
            ResolutionDecision::Sabotage(Some("sabotage_test".into())),
        )
        .unwrap();
    assert_ne!(
        canceled_state.units[&90001].location,
        (Location::Planet {
            system,
            planet: planet.clone()
        })
    );
    game.resolve_choice(&mut state, &board, owner, ResolutionDecision::Place(true))
        .unwrap();
    game.resolve_choice(
        &mut state,
        &board,
        saboteur,
        ResolutionDecision::Sabotage(None),
    )
    .unwrap();
    game.resolve_choice(
        &mut state,
        &board,
        owner,
        ResolutionDecision::Planet(system, planet.clone()),
    )
    .unwrap();
    for id in [90001, 90002] {
        game.resolve_choice(&mut state, &board, owner, ResolutionDecision::Unit(id))
            .unwrap();
    }
    assert!(game
        .resolve_choice(&mut state, &board, owner, ResolutionDecision::Unit(90003))
        .is_err());
    assert_eq!(
        state.units[&90001].location,
        (Location::Planet { system, planet })
    );
    assert!(state.units[&90001].damaged);
    assert_eq!(
        state.units[&90003].location,
        (Location::Planet {
            system: source.0,
            planet: source.1
        })
    );
}

#[test]
fn decoy_can_relocate_a_hel_titan_within_the_pds_limit() {
    use ti4_core::tactical::{Kind, Location};
    let Some((_board, mut state, mut game)) = setup() else {
        return;
    };
    let seat = 0;
    game.players[seat].faction = "titans".into();
    state.technology.factions.insert(seat, "titans".into());
    let (system, planet) = state
        .planet_owners
        .iter()
        .find_map(|(key, &owner)| (owner == seat).then(|| key.clone()))
        .unwrap();
    let destination = Location::Planet {
        system,
        planet: planet.clone(),
    };
    let mut pds = state
        .units
        .values()
        .find(|u| u.owner == seat && u.kind == Kind::Infantry)
        .unwrap()
        .clone();
    let source = state
        .planet_owners
        .keys()
        .find(|(h, p)| *h != system || *p != planet)
        .unwrap();
    pds.id = 90001;
    pds.kind = Kind::Pds;
    pds.location = Location::Planet {
        system: source.0,
        planet: source.1.clone(),
    };
    pds.damaged = true;
    state.units.insert(pds.id, pds.clone());
    assert!(game
        .decoy_units(&state, seat, system, &planet)
        .contains(&90001));
    for id in 90002..=90003 {
        pds.id = id;
        pds.location = destination.clone();
        state.units.insert(id, pds.clone());
    }
    assert!(!game
        .decoy_units(&state, seat, system, &planet)
        .contains(&90001));
}

#[test]
fn counterstroke_returns_the_token_to_tactics_unless_sabotaged() {
    use ti4_core::{
        game::Card,
        resolution::{ResolutionChoice, ResolutionDecision},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let actor = game.turns.active();
    let owner = (0..game.players.len()).find(|&s| s != actor).unwrap();
    let saboteur = (0..game.players.len())
        .find(|&s| s != actor && s != owner)
        .unwrap();
    let system = board
        .tiles()
        .map(|t| t.position)
        .find(|h| {
            !state
                .tokens
                .get(h)
                .is_some_and(|tokens| tokens.contains(&actor))
        })
        .unwrap();
    let card = |alias: &str, name: &str| Card {
        alias: alias.into(),
        name: name.into(),
        text: String::new(),
        points: 0,
        phase: "Action".into(),
        source: "codex1".into(),
    };
    for p in &mut game.players {
        p.actions.retain(|c| c.name != "Sabotage");
    }
    game.players[owner]
        .actions
        .push(card("counterstroke", "Counterstroke"));
    game.players[saboteur]
        .actions
        .push(card("sabotage_test", "Sabotage"));
    state.tokens.entry(system).or_default().insert(owner);
    let reserve = state.reserves[&owner];
    let _activation = game.activate(&mut state, &board, system).unwrap();
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::Counterstroke { seat, system: h }) if *seat == owner && *h == system)
    );
    let mut canceled_game = game.clone();
    let mut canceled_state = state.clone();
    canceled_game
        .resolve_choice(
            &mut canceled_state,
            &board,
            owner,
            ResolutionDecision::Place(true),
        )
        .unwrap();
    canceled_game
        .resolve_choice(
            &mut canceled_state,
            &board,
            saboteur,
            ResolutionDecision::Sabotage(Some("sabotage_test".into())),
        )
        .unwrap();
    assert!(canceled_state.tokens[&system].contains(&owner));
    assert_eq!(canceled_state.reserves[&owner], reserve);
    game.resolve_choice(&mut state, &board, owner, ResolutionDecision::Place(true))
        .unwrap();
    game.resolve_choice(
        &mut state,
        &board,
        saboteur,
        ResolutionDecision::Sabotage(None),
    )
    .unwrap();
    assert!(!state.tokens[&system].contains(&owner));
    assert!(state.tokens[&system].contains(&actor));
    assert_eq!(state.reserves[&owner], reserve + 1);
}

#[test]
fn reparations_exhausts_an_opponent_planet_and_readies_a_friendly_one() {
    use ti4_core::{
        game::Card,
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let (system, planet) = state
        .planet_owners
        .iter()
        .find_map(|(key, &owner)| (owner == 1).then(|| key.clone()))
        .unwrap();
    let ready = state
        .planet_owners
        .iter()
        .find_map(|(key, &owner)| (owner == 1 && key.1 != planet).then(|| key.clone()))
        .unwrap();
    let exhaust = state
        .planet_owners
        .iter()
        .find_map(|(key, &owner)| (owner == 0).then(|| key.clone()))
        .unwrap();
    state.production.exhausted.insert((1, planet.clone()));
    state.production.exhausted.insert((1, ready.1.clone()));
    let location = Location::Planet {
        system,
        planet: planet.clone(),
    };
    state.units.retain(|_, u| u.location != location);
    let mut infantry = state
        .units
        .values()
        .find(|u| u.kind == Kind::Infantry)
        .unwrap()
        .clone();
    infantry.id = 90001;
    infantry.owner = 0;
    infantry.location = location;
    state.units.insert(infantry.id, infantry);
    for p in &mut game.players {
        p.actions.retain(|c| c.name != "Sabotage");
    }
    game.players[1].actions.push(Card {
        alias: "reparations".into(),
        name: "Reparations".into(),
        text: String::new(),
        points: 0,
        phase: "Action".into(),
        source: "pok".into(),
    });
    let activation = state.activate(&board, 0, system).unwrap();
    game.claim_planet(&mut state, &activation, &planet).unwrap();
    assert!(state.production.exhausted.contains(&(0, planet.clone())));
    assert!(!state.production.exhausted.contains(&(1, planet)));
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::Reparations {
            seat: 1,
            conqueror: 0
        })
    ));
    game.resolve_choice(&mut state, &board, 1, ResolutionDecision::Place(true))
        .unwrap();
    game.resolve_choice(
        &mut state,
        &board,
        1,
        ResolutionDecision::Planet(exhaust.0, exhaust.1.clone()),
    )
    .unwrap();
    game.resolve_choice(
        &mut state,
        &board,
        1,
        ResolutionDecision::Planet(ready.0, ready.1.clone()),
    )
    .unwrap();
    assert!(state.production.exhausted.contains(&(0, exhaust.1)));
    assert!(!state.production.exhausted.contains(&(1, ready.1)));
}

#[test]
fn infiltrate_replaces_captured_structures_and_can_be_sabotaged() {
    use ti4_core::{
        game::Card,
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let (system, planet) = state
        .planet_owners
        .iter()
        .find_map(|(key, &owner)| (owner == 1).then(|| key.clone()))
        .unwrap();
    let location = Location::Planet {
        system,
        planet: planet.clone(),
    };
    let template = state
        .units
        .values()
        .find(|u| u.kind == Kind::Infantry)
        .unwrap()
        .clone();
    state.units.retain(|_, u| u.location != location);
    for (id, owner, kind) in [
        (90001, 0, Kind::Infantry),
        (90002, 1, Kind::Pds),
        (90003, 1, Kind::SpaceDock),
    ] {
        let mut unit = template.clone();
        unit.id = id;
        unit.owner = owner;
        unit.kind = kind;
        unit.location = location.clone();
        state.units.insert(id, unit);
    }
    let card = |alias: &str, name: &str| Card {
        alias: alias.into(),
        name: name.into(),
        text: String::new(),
        points: 0,
        phase: "Action".into(),
        source: "pok".into(),
    };
    for p in &mut game.players {
        p.actions.retain(|c| c.name != "Sabotage");
    }
    game.players[0]
        .actions
        .push(card("infiltrate", "Infiltrate"));
    game.players[1]
        .actions
        .push(card("sabotage_test", "Sabotage"));
    let activation = state.activate(&board, 0, system).unwrap();
    game.claim_planet(&mut state, &activation, &planet).unwrap();
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::Infiltrate { seat: 0, structures, .. }) if structures.len() == 2)
    );
    let mut canceled = game.clone();
    let mut canceled_state = state.clone();
    canceled
        .resolve_choice(
            &mut canceled_state,
            &board,
            0,
            ResolutionDecision::Place(true),
        )
        .unwrap();
    canceled
        .resolve_choice(
            &mut canceled_state,
            &board,
            1,
            ResolutionDecision::Sabotage(Some("sabotage_test".into())),
        )
        .unwrap();
    assert!(!canceled_state.units.values().any(|u| u.owner == 0
        && u.location == location
        && matches!(u.kind, Kind::Pds | Kind::SpaceDock)));
    game.resolve_choice(&mut state, &board, 0, ResolutionDecision::Place(true))
        .unwrap();
    game.resolve_choice(&mut state, &board, 1, ResolutionDecision::Sabotage(None))
        .unwrap();
    for kind in [Kind::Pds, Kind::SpaceDock] {
        assert_eq!(
            state
                .units
                .values()
                .filter(|u| u.owner == 0 && u.kind == kind && u.location == location)
                .count(),
            1
        );
    }
}

#[test]
fn vote_cards_resolve_before_tally_and_sabotage_preserves_trade_goods() {
    use ti4_core::{
        agenda::VoteCardKind,
        game::Card,
        resolution::{ResolutionChoice, ResolutionDecision},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let agenda = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "mutiny")
        .unwrap()
        .clone();
    game.agenda.deck = vec![agenda.clone(), agenda];
    enter_agenda(&board, &mut state, &mut game);
    for p in &mut game.players {
        p.actions.retain(|c| {
            !matches!(
                c.name.as_str(),
                "Sabotage" | "Bribery" | "Distinguished Councilor"
            )
        });
    }
    let first = game.agenda.current(game.speaker).unwrap();
    let card = |alias: &str, name: &str| Card {
        alias: alias.into(),
        name: name.into(),
        text: String::new(),
        points: 0,
        phase: "Agenda".into(),
        source: "base".into(),
    };
    game.players[first]
        .actions
        .push(card("distinguished", "Distinguished Councilor"));
    game.players[first].actions.push(card("bribery", "Bribery"));
    state.production.trade_goods.insert(first, 3);
    let planet = |seat, state: &ti4_core::tactical::TacticalState| {
        state
            .planet_owners
            .iter()
            .find_map(|(key, &owner)| {
                (owner == seat
                    && state.production.influence.get(key).copied().unwrap_or(0) > 0
                    && !state.production.exhausted.contains(&(seat, key.1.clone())))
                .then(|| key.1.clone())
            })
            .unwrap()
    };
    let p = planet(first, &state);
    game.cast_vote(&mut state, &board, first, Some("for"), &[p].into())
        .unwrap();
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::AgendaVoteCard { seat, kind: VoteCardKind::Distinguished }) if *seat == first)
    );
    let initial = game.agenda.session.as_ref().unwrap().votes[0].votes;
    game.resolve_choice(
        &mut state,
        &board,
        first,
        ResolutionDecision::VoteCard(Some(("distinguished".into(), 5))),
    )
    .unwrap();
    assert_eq!(
        game.agenda.session.as_ref().unwrap().votes[0].votes,
        initial + 5
    );
    while game.agenda.current(game.speaker).is_some() && game.pending_resolution().is_none() {
        let seat = game.agenda.current(game.speaker).unwrap();
        game.cast_vote(&mut state, &board, seat, None, &Default::default())
            .unwrap();
        if game.agenda.session.is_none() {
            break;
        }
    }
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::AgendaVoteCard { seat, kind: VoteCardKind::Bribery }) if *seat == first)
    );
    let other = (first + 1) % game.players.len();
    game.players[other]
        .actions
        .push(card("test_sabotage", "Sabotage"));
    let mut canceled = game.clone();
    let mut canceled_state = state.clone();
    canceled
        .resolve_choice(
            &mut canceled_state,
            &board,
            first,
            ResolutionDecision::VoteCard(Some(("bribery".into(), 3))),
        )
        .unwrap();
    canceled
        .resolve_choice(
            &mut canceled_state,
            &board,
            other,
            ResolutionDecision::Sabotage(Some("test_sabotage".into())),
        )
        .unwrap();
    assert_eq!(canceled_state.production.trade_goods[&first], 3);
    game.resolve_choice(
        &mut state,
        &board,
        first,
        ResolutionDecision::VoteCard(Some(("bribery".into(), 3))),
    )
    .unwrap();
    game.resolve_choice(
        &mut state,
        &board,
        other,
        ResolutionDecision::Sabotage(None),
    )
    .unwrap();
    assert_eq!(state.production.trade_goods[&first], 0);
}
use std::path::PathBuf;
use ti4_core::{
    board::Board,
    catalog::{load_players, load_tactical},
    game::{Allocation, Choice, Decks, Game, ScorePayment},
    objectives,
    turns::Phase,
};

fn setup() -> Option<(Board, ti4_core::tactical::TacticalState, Game)> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let resources = root.join("assets/source/asyncti4/src/main/resources");
    if !resources.exists() {
        return None;
    }
    let board =
        Board::from_json(&std::fs::read_to_string(root.join("maps/three_player.json")).unwrap())
            .unwrap();
    let state = load_tactical(&board, &resources).unwrap();
    let mut decks = Decks::load(&resources).unwrap();
    // Keep unrelated tests independent of optional agenda timing windows.
    let replacement = decks
        .actions
        .iter()
        .find(|c| c.alias == "fs1")
        .unwrap()
        .clone();
    for card in &mut decks.actions {
        if matches!(
            card.alias.as_str(),
            "assassin"
                | "hack"
                | "insider"
                | "veto"
                | "veto3"
                | "veto4"
                | "dp1"
                | "dp2"
                | "dp3"
                | "dp4"
                | "summit"
                | "stability"
                | "investments"
                | "waylay"
                | "rout"
                | "rout2"
                | "bribery"
                | "bribery2"
                | "bribery3"
                | "bribery4"
                | "distinguished"
                | "distinguished2"
                | "infiltrate"
                | "infiltrate2"
                | "reparations"
                | "counterstroke"
                | "counterstroke2"
                | "decoy"
                | "disgrace"
                | "coup"
                | "reflective"
                | "scramble"
                | "reverse_engineer"
                | "reveal_prototype"
                | "confusing"
                | "confounding"
                | "parley"
                | "ghost_squad"
                | "deadly_plot"
        ) || ti4_core::agenda::RiderKind::from_alias(&card.alias).is_some()
        {
            *card = replacement.clone();
        }
    }
    let game = Game::new(load_players(&board, &resources).unwrap(), 0, decks, 42).unwrap();
    Some((board, state, game))
}

#[test]
fn keleres_neighbors_include_players_near_mecatol_in_both_directions() {
    use ti4_core::{hex::Hex, tactical::Location};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let mecatol = state
        .planets
        .iter()
        .find_map(|(&h, p)| p.contains("mr").then_some(h))
        .unwrap();
    let nearby = mecatol.neighbors()[0];
    let far = Hex { q: 30, r: 0 };
    let farther = Hex { q: 50, r: 0 };
    let mut unit = state.units.values().next().unwrap().clone();
    state.units.clear();
    state.planet_owners.clear();
    game.players[0].faction = "keleresm".into();
    for (id, owner, system) in [(1, 0, far), (2, 1, nearby), (3, 2, farther)] {
        unit.id = id;
        unit.owner = owner;
        unit.location = Location::Space(system);
        state.units.insert(id, unit.clone());
    }
    assert!(!game.are_neighbors(&state, &board, 0, 1));
    state
        .technology
        .owned
        .entry(0)
        .or_default()
        .insert("iihq".into());
    assert!(game.are_neighbors(&state, &board, 0, 1));
    assert!(game.are_neighbors(&state, &board, 1, 0));
    assert!(!game.are_neighbors(&state, &board, 0, 2));
    state.units.remove(&2);
    state.planet_owners.insert((mecatol, "mr".into()), 1);
    assert!(game.are_neighbors(&state, &board, 0, 1));
    state.technology.owned.get_mut(&0).unwrap().remove("iihq");
    assert!(!game.are_neighbors(&state, &board, 0, 1));
}

#[test]
fn keleres_mechs_require_separate_influence_payments_before_landing() {
    use ti4_core::{
        game::Payment,
        hex::Hex,
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    let keleres = (seat + 1) % game.players.len();
    game.players[keleres].faction = "keleresm".into();
    let (system, planet) = state
        .planets
        .iter()
        .find_map(|(&h, p)| {
            p.iter()
                .find(|p| p.as_str() != "mr")
                .map(|p| (h, p.clone()))
        })
        .unwrap();
    let mut unit = state.units.values().next().unwrap().clone();
    state.units.clear();
    for (id, owner, kind, location) in [
        (1, seat, Kind::Carrier, Location::Space(system)),
        (2, seat, Kind::Infantry, Location::Cargo { carrier: 1 }),
        (
            3,
            keleres,
            Kind::Mech,
            Location::Planet {
                system,
                planet: planet.clone(),
            },
        ),
        (
            4,
            keleres,
            Kind::Mech,
            Location::Planet {
                system,
                planet: planet.clone(),
            },
        ),
    ] {
        unit.id = id;
        unit.owner = owner;
        unit.kind = kind;
        unit.location = location;
        state.units.insert(id, unit.clone());
    }
    let payment_system = Hex { q: 30, r: 0 };
    for name in ["pay-a", "pay-b"] {
        let key = (payment_system, name.to_owned());
        state.planet_owners.insert(key.clone(), seat);
        state.production.influence.insert(key, 3);
    }
    let activation = game.activate(&mut state, &board, system).unwrap();
    let mut blanked_state = state.clone();
    blanked_state.articles_of_war = true;
    let mut blanked_game = game.clone();
    assert!(blanked_game
        .land(&mut blanked_state, &activation, &planet, &[2])
        .unwrap());
    assert!(!game.land(&mut state, &activation, &planet, &[2]).unwrap());
    assert_eq!(game.keleres_landing.as_ref().unwrap().cost, 2);
    let a = Payment {
        planets: ["pay-a".to_owned()].into(),
        ..Default::default()
    };
    let b = Payment {
        planets: ["pay-b".to_owned()].into(),
        ..Default::default()
    };
    assert!(game
        .resolve_keleres_landing(&mut state, Some(&[a.clone(), a.clone()]))
        .is_err());
    assert!(!state.production.exhausted.contains(&(seat, "pay-a".into())));
    assert_eq!(state.units[&2].location, Location::Cargo { carrier: 1 });
    game.resolve_keleres_landing(&mut state, Some(&[a, b]))
        .unwrap();
    assert_eq!(
        state.units[&2].location,
        Location::Planet { system, planet }
    );
    assert!(state.production.exhausted.contains(&(seat, "pay-a".into())));
    assert!(state.production.exhausted.contains(&(seat, "pay-b".into())));
    assert!(game.take_custodians_landing().is_some());
}

#[test]
fn keleres_flagship_requires_influence_to_activate_its_system() {
    use ti4_core::{
        game::Payment,
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    let keleres = (seat + 1) % game.players.len();
    game.players[keleres].faction = "keleresm".into();
    let system = state
        .planets
        .keys()
        .copied()
        .find(|h| !state.tokens.get(h).is_some_and(|s| s.contains(&seat)))
        .unwrap();
    let mut flagship = state.units.values().next().unwrap().clone();
    flagship.id = 90001;
    flagship.owner = keleres;
    flagship.kind = Kind::Flagship;
    flagship.location = Location::Space(system);
    state.units.insert(flagship.id, flagship);
    let key = (system, "activation-payment".to_owned());
    state.planet_owners.insert(key.clone(), seat);
    state.production.influence.insert(key.clone(), 2);
    let payment = Payment {
        planets: [key.1.clone()].into(),
        ..Default::default()
    };
    assert_eq!(game.activation_cost(&state, system), 2);
    assert!(game.activate(&mut state, &board, system).is_err());
    assert!(game
        .activate_with_payment(&mut state, &board, system, &Payment::default())
        .is_err());
    assert!(!state.production.exhausted.contains(&(seat, key.1.clone())));
    let activation = game
        .activate_with_payment(&mut state, &board, system, &payment)
        .unwrap();
    assert!(!activation.can_cancel());
    assert!(state.production.exhausted.contains(&(seat, key.1)));
    assert_eq!(game.activation_cost(&state, system), 2);
    game.players[keleres].faction = "sol".into();
    assert_eq!(game.activation_cost(&state, system), 0);
    game.players[seat].faction = "keleresx".into();
    state.units.get_mut(&90001).unwrap().owner = seat;
    assert_eq!(game.activation_cost(&state, system), 0);
}

#[test]
fn agency_supply_network_uses_a_different_production_unit_once_per_action() {
    use ti4_core::{
        production::Order,
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    let dock = state
        .units
        .values()
        .find(|u| u.owner == seat && u.kind == Kind::SpaceDock)
        .unwrap()
        .clone();
    let Location::Planet { system: home, .. } = dock.location else {
        panic!("Expected planet dock")
    };
    let (system, planet) = state
        .production
        .resources
        .keys()
        .find(|(h, _)| {
            *h != home
                && !state.units.values().any(|u| {
                    u.owner != seat && u.kind.is_ship() && u.location == Location::Space(*h)
                })
        })
        .unwrap()
        .clone();
    state.planet_owners.insert((system, planet.clone()), seat);
    let mut second = dock.clone();
    second.id = 99991;
    second.location = Location::Planet {
        system,
        planet: planet.clone(),
    };
    state.units.insert(second.id, second);
    state
        .technology
        .owned
        .entry(seat)
        .or_default()
        .insert("asn".into());
    state.production.trade_goods.insert(seat, 20);
    state.production.fleet_supply.insert(seat, 20);
    let activation = game.activate(&mut state, &board, home).unwrap();
    let order = Order {
        units: [(Kind::Destroyer, 1)].into(),
        trade_goods: 1,
        ..Default::default()
    };
    game.produce_tactical(&mut state, &activation, &order, None)
        .unwrap();
    let Some(ResolutionChoice::AgencySupply { sources, .. }) = game.pending_resolution() else {
        panic!("Expected Agency Supply Network");
    };
    assert!(!sources.contains(&dock.id));
    assert!(sources.contains(&99991));
    assert!(game
        .resolve_choice(&mut state, &board, seat, ResolutionDecision::Unit(dock.id))
        .is_err());
    game.resolve_choice(&mut state, &board, seat, ResolutionDecision::Unit(99991))
        .unwrap();
    let mut invalid = order.clone();
    invalid.units.insert(Kind::Destroyer, 100);
    assert!(game
        .resolve_choice(
            &mut state,
            &board,
            seat,
            ResolutionDecision::Produce(invalid)
        )
        .is_err());
    let before = state.units.len();
    game.resolve_choice(&mut state, &board, seat, ResolutionDecision::Produce(order))
        .unwrap();
    assert_eq!(state.units.len(), before + 1);
    assert!(!matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::AgencySupply { .. })
    ));
    game.finish_tactical(&mut state, activation).unwrap();
}

#[test]
fn iihq_grants_a_movable_card_and_mecatol_abilities_without_a_map_planet() {
    use ti4_core::{
        fire::FireWindow,
        game::Payment,
        production::Order,
        tactical::{Kind, Location, TacticalState},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    let other = (seat + 1) % game.players.len();
    game.players[seat].faction = "keleresm".into();
    state.technology.factions.insert(seat, "keleresm".into());
    assert_eq!(
        state.payment_planet_value(seat, TacticalState::CUSTODIA, true),
        None
    );
    state.gain_technology(seat, "iihq").unwrap();
    assert_eq!(
        state.payment_planet_value(seat, TacticalState::CUSTODIA, true),
        Some(3)
    );
    assert_eq!(
        state.payment_planet_value(seat, TacticalState::CUSTODIA, false),
        Some(2)
    );
    assert!(state
        .payment_planets(seat)
        .contains(&TacticalState::CUSTODIA.into()));
    assert!(!state
        .planet_owners
        .keys()
        .any(|(_, p)| p == TacticalState::CUSTODIA));
    let mecatol = state
        .planets
        .iter()
        .find_map(|(&h, p)| p.contains("mr").then_some(h))
        .unwrap();
    state.planet_owners.insert((mecatol, "mr".into()), seat);
    let capacity = state.production_capacity(seat, mecatol);
    state
        .technology
        .owned
        .get_mut(&seat)
        .unwrap()
        .remove("iihq");
    assert_eq!(state.production_capacity(seat, mecatol) + 3, capacity);
    state
        .technology
        .owned
        .get_mut(&seat)
        .unwrap()
        .insert("iihq".into());
    let mut fire_state = state.clone();
    let mut ship = fire_state
        .units
        .values()
        .find(|u| u.kind == Kind::Carrier)
        .unwrap()
        .clone();
    ship.id = 99992;
    ship.owner = other;
    ship.location = Location::Space(mecatol);
    fire_state.units.insert(ship.id, ship);
    let mut infantry = fire_state.units[&99992].clone();
    infantry.id = 99993;
    infantry.kind = Kind::Infantry;
    infantry.location = Location::Planet {
        system: mecatol,
        planet: "mr".into(),
    };
    fire_state.units.insert(infantry.id, infantry);
    assert!(FireWindow::offense(&fire_state, &board, mecatol, other, game.players.len()).is_some());
    assert!(FireWindow::defense(&fire_state, mecatol, "mr", other).is_some());
    assert!(game
        .validate_influence_payments(
            &state,
            seat,
            &[Payment {
                planets: [TacticalState::CUSTODIA.into()].into(),
                ..Default::default()
            }]
        )
        .is_ok());
    state.production.trade_goods.insert(seat, 10);
    state.production.fleet_supply.insert(seat, 20);
    let activation = game.activate(&mut state, &board, mecatol).unwrap();
    let order = Order {
        units: [(Kind::Infantry, 1)].into(),
        planet: Some("mr".into()),
        trade_goods: 1,
        ..Default::default()
    };
    game.produce_tactical(&mut state, &activation, &order, None)
        .unwrap();
    game.finish_tactical(&mut state, activation).unwrap();
}

#[test]
fn custodia_ability_triggers_only_for_imperials_mecatol_point() {
    use ti4_core::resolution::{ResolutionChoice, ResolutionDecision};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    common::finish_starting_secrets(&mut game);
    for card in [8, 2, 3, 1, 4, 5] {
        game.pick(card).unwrap();
    }
    let actor = game.turns.active();
    let keleres = (actor + 1) % game.players.len();
    game.players[keleres].faction = "keleresm".into();
    state.technology.factions.insert(keleres, "keleresm".into());
    state.gain_technology(keleres, "iihq").unwrap();
    let h = state
        .planets
        .iter()
        .find_map(|(&h, p)| p.contains("mr").then_some(h))
        .unwrap();
    state.planet_owners.insert((h, "mr".into()), actor);
    game.start_strategy(&state, 8).unwrap();
    game.resolve(
        &mut state,
        Choice::Imperial {
            public: None,
            payment: ScorePayment::default(),
        },
        &board,
    )
    .unwrap();
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::CustodiaVigilia { seat }) if *seat == keleres)
    );
    game.resolve_choice(
        &mut state,
        &board,
        keleres,
        ResolutionDecision::Allocation(Allocation {
            tactical: 2,
            ..Default::default()
        }),
    )
    .unwrap();
    assert!(state
        .production
        .exhausted
        .contains(&(keleres, "custodia_ability".into())));
    assert!(!state
        .production
        .exhausted
        .contains(&(keleres, "custodia".into())));
}

#[test]
fn imperial_arbiter_swaps_cards_before_action_order_and_can_be_kept() {
    use ti4_core::{
        agenda::Law,
        resolution::{ResolutionChoice, ResolutionDecision},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let card = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "arbiter")
        .unwrap()
        .clone();
    game.agenda.laws.push(Law {
        card,
        target: "player:2".into(),
    });
    draft(&mut game);
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::ImperialArbiter { seat: 2 })
    ));
    let mut bot_game = game.clone();
    let mut bot_state = state.clone();
    assert!(ti4_core::bot::Bot::default()
        .step(&mut bot_game, &mut bot_state, &board, usize::MAX)
        .unwrap());
    assert!(!bot_game.agenda.has_law("arbiter"));
    assert_eq!(bot_game.turns.active(), 2);
    let mut kept = game.clone();
    let mut kept_state = state.clone();
    kept.resolve_choice(&mut kept_state, &board, 2, ResolutionDecision::Decline)
        .unwrap();
    assert!(kept.agenda.owned_by("arbiter", 2));
    assert_eq!(kept.turns.active(), 0);
    assert!(game
        .resolve_choice(&mut state, &board, 1, ResolutionDecision::Decline)
        .is_err());
    assert!(game
        .resolve_choice(
            &mut state,
            &board,
            2,
            ResolutionDecision::StrategySwap {
                own: 3,
                other: 1,
                theirs: 1,
            }
        )
        .is_err());
    assert!(game.agenda.owned_by("arbiter", 2));
    game.resolve_choice(
        &mut state,
        &board,
        2,
        ResolutionDecision::StrategySwap {
            own: 3,
            other: 0,
            theirs: 1,
        },
    )
    .unwrap();
    assert_eq!(game.turns.cards(0).unwrap(), &[3, 4]);
    assert_eq!(game.turns.cards(2).unwrap(), &[1, 6]);
    assert_eq!(game.turns.active(), 2);
    assert!(!game.agenda.has_law("arbiter"));
    assert!(game.agenda.discard.iter().any(|c| c.alias == "arbiter"));
}

#[test]
fn minister_of_war_can_remove_a_token_for_an_extra_action_or_end_the_turn() {
    use ti4_core::{
        agenda::Law,
        resolution::{ResolutionChoice, ResolutionDecision},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    let card = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "minister_war")
        .unwrap()
        .clone();
    game.agenda.laws.push(Law {
        card,
        target: format!("player:{seat}"),
    });
    let system = ti4_core::hex::Hex { q: 20, r: 0 };
    state.tokens.entry(system).or_default().insert(seat);
    game.turns.complete_action(false).unwrap();
    game.end_turn(&mut state).unwrap();
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::MinisterWar { seat: s }) if *s == seat)
    );
    let mut kept = game.clone();
    let mut kept_state = state.clone();
    kept.resolve_choice(&mut kept_state, &board, seat, ResolutionDecision::Decline)
        .unwrap();
    assert!(kept.agenda.owned_by("minister_war", seat));
    assert_ne!(kept.turns.active(), seat);
    assert!(game
        .resolve_choice(
            &mut state,
            &board,
            seat,
            ResolutionDecision::System(ti4_core::hex::Hex { q: 21, r: 0 })
        )
        .is_err());
    game.resolve_choice(&mut state, &board, seat, ResolutionDecision::System(system))
        .unwrap();
    assert!(!state.tokens[&system].contains(&seat));
    assert!(!game.agenda.has_law("minister_war"));
    assert_eq!(game.turns.active(), seat);
    assert!(game.turns.can_act(false));
}

#[test]
fn minister_of_industry_uses_production_after_a_dock_is_placed() {
    use ti4_core::{
        agenda::Law,
        game::Choice,
        production::Order,
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    let card = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "minister_industry")
        .unwrap()
        .clone();
    game.agenda.laws.push(Law {
        card,
        target: format!("player:{seat}"),
    });
    let (system, planet) = state
        .planet_owners
        .iter()
        .find(|(_, &owner)| owner == seat)
        .map(|(key, _)| key.clone())
        .unwrap();
    state.units.retain(|_, u| {
        !(u.owner == seat
            && u.kind == Kind::SpaceDock
            && u.location
                == Location::Planet {
                    system,
                    planet: planet.clone(),
                })
    });
    game.start_strategy(&state, 4).unwrap();
    game.resolve(
        &mut state,
        Choice::Construction {
            placements: vec![(Kind::SpaceDock, system, planet)],
        },
        &board,
    )
    .unwrap();
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::MinisterIndustry { seat: s, system: h }) if *s == seat && *h == system)
    );
    assert!(game.decline().is_err());
    let mut excessive = Order::default();
    excessive.units.insert(Kind::Destroyer, u16::MAX);
    assert!(game
        .resolve_choice(
            &mut state,
            &board,
            seat,
            ResolutionDecision::Produce(excessive)
        )
        .is_err());
    *state.production.trade_goods.entry(seat).or_default() += 5;
    state.production.fleet_supply.insert(seat, 8);
    let mut bot_game = game.clone();
    let mut bot_state = state.clone();
    let bot_before = bot_state.units.len();
    assert!(ti4_core::bot::Bot::default()
        .step(&mut bot_game, &mut bot_state, &board, usize::MAX)
        .unwrap());
    assert!(bot_state.units.len() > bot_before);
    let before = state.units.len();
    let order = Order {
        units: [(Kind::Destroyer, 1)].into(),
        trade_goods: 1,
        ..Default::default()
    };
    game.resolve_choice(&mut state, &board, seat, ResolutionDecision::Produce(order))
        .unwrap();
    assert_eq!(state.units.len(), before + 1);
    assert!(game.pending_resolution().is_none());
}

fn draft(game: &mut Game) {
    common::finish_starting_secrets(game);
    for card in [1, 2, 3, 4, 5, 6] {
        game.pick(card).unwrap();
    }
    assert_eq!(game.turns.phase(), &Phase::Action);
}

#[test]
fn diplomatic_pressure_chooses_a_note_and_can_be_sabotaged() {
    use ti4_core::{
        game::Card,
        resolution::{ResolutionChoice, ResolutionDecision},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let agenda = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "economic_equality")
        .unwrap()
        .clone();
    let next = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "revolution")
        .unwrap()
        .clone();
    game.agenda.deck = vec![next, agenda];
    enter_agenda(&board, &mut state, &mut game);
    let card = |alias: &str, name: &str| Card {
        alias: alias.into(),
        name: name.into(),
        text: String::new(),
        points: 0,
        phase: "Agenda".into(),
        source: "pok".into(),
    };
    for p in &mut game.players {
        p.actions.retain(|c| c.name != "Sabotage");
    }
    game.players[0]
        .actions
        .push(card("dp3", "Diplomatic Pressure"));
    game.players[2]
        .actions
        .push(card("test_sabotage", "Sabotage"));
    assert_eq!(game.pending_pressure(), Some(0));
    assert!(game.resolve_pressure(&mut state, 0, Some(0)).is_err());
    let mut canceled = game.clone();
    let mut canceled_state = state.clone();
    canceled
        .resolve_pressure(&mut canceled_state, 0, Some(1))
        .unwrap();
    canceled
        .resolve_choice(
            &mut canceled_state,
            &board,
            2,
            ResolutionDecision::Sabotage(Some("test_sabotage".into())),
        )
        .unwrap();
    assert!(!matches!(
        canceled.pending_resolution(),
        Some(ResolutionChoice::GiveNote { .. })
    ));
    game.resolve_pressure(&mut state, 0, Some(1)).unwrap();
    game.resolve_choice(&mut state, &board, 2, ResolutionDecision::Sabotage(None))
        .unwrap();
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::GiveNote {
            seat: 1,
            recipient: 0
        })
    ));
    let index = game
        .notes
        .iter()
        .position(|n| n.holder == 1 && !n.in_play && n.kind.available())
        .unwrap();
    assert!(game
        .resolve_choice(&mut state, &board, 2, ResolutionDecision::Note(index))
        .is_err());
    game.resolve_choice(&mut state, &board, 1, ResolutionDecision::Note(index))
        .unwrap();
    assert_eq!(game.notes[index].holder, 0);
    assert!(game.pending_pressure().is_none());
}

#[test]
fn investments_and_unpicked_strategy_cards_accumulate_trade_goods() {
    use ti4_core::{
        game::Card,
        resolution::{ResolutionChoice, ResolutionDecision},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    loop {
        let seat = game.turns.active();
        if let Some(card) = game
            .turns
            .cards(seat)
            .unwrap()
            .iter()
            .copied()
            .find(|&c| !game.turns.used(seat, c))
        {
            game.turns.use_strategy(card, false).unwrap();
        }
        game.end_turn(&mut state).unwrap();
        if game.turns.phase() == &Phase::Status {
            break;
        }
    }
    game.finish_status(&mut state).unwrap();
    while let Some((seat, count)) = game.pending_allocation() {
        game.allocate_status(
            &mut state,
            seat,
            Allocation {
                tactical: count,
                ..Default::default()
            },
        )
        .unwrap();
    }
    for p in &mut game.players {
        p.actions.retain(|c| c.name != "Sabotage");
    }
    game.players[0].actions.push(Card {
        alias: "investments".into(),
        name: "Manipulate Investments".into(),
        text: String::new(),
        points: 0,
        phase: "Strategy".into(),
        source: "pok".into(),
    });
    game.next_round(&board, &mut state).unwrap();
    assert_eq!(game.strategy_trade_goods(7), 1);
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::Investments { seat: 0 })
    ));
    assert!(game.pick(1).is_err());
    assert!(game
        .resolve_choice(
            &mut state,
            &board,
            0,
            ResolutionDecision::StrategyGoods(vec![(1, 3), (7, 2)])
        )
        .is_err());
    game.resolve_choice(
        &mut state,
        &board,
        0,
        ResolutionDecision::StrategyGoods(vec![(1, 2), (7, 2), (8, 1)]),
    )
    .unwrap();
    assert_eq!(game.strategy_trade_goods(1), 2);
    assert_eq!(game.strategy_trade_goods(7), 3);
    let before = state.production.trade_goods.get(&0).copied().unwrap_or(0);
    game.pick(1).unwrap();
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::StrategyTradeGoods { seat: 0, amount: 2 })
    ));
    game.resolve_choice(&mut state, &board, 0, ResolutionDecision::Place(true))
        .unwrap();
    assert_eq!(state.production.trade_goods[&0], before + 2);
    for card in [2, 3, 4, 5, 7] {
        game.pick(card).unwrap();
        if let Some(ResolutionChoice::StrategyTradeGoods { seat, .. }) =
            game.pending_resolution().cloned()
        {
            game.resolve_choice(&mut state, &board, seat, ResolutionDecision::Place(true))
                .unwrap();
        }
    }
    assert_eq!(game.turns.phase(), &Phase::Action);
    assert_eq!(game.strategy_trade_goods(7), 0);
    assert_eq!(game.strategy_trade_goods(8), 3);
}

#[test]
fn political_stability_retains_both_cards_and_skips_the_next_draft() {
    use ti4_core::{
        game::Card,
        resolution::{ResolutionChoice, ResolutionDecision},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    loop {
        let seat = game.turns.active();
        if let Some(card) = game
            .turns
            .cards(seat)
            .unwrap()
            .iter()
            .copied()
            .find(|&c| !game.turns.used(seat, c))
        {
            game.turns.use_strategy(card, false).unwrap();
        }
        game.end_turn(&mut state).unwrap();
        if game.turns.phase() == &Phase::Status {
            break;
        }
    }
    let card = |alias: &str, name: &str| Card {
        alias: alias.into(),
        name: name.into(),
        text: String::new(),
        points: 0,
        phase: "Status".into(),
        source: "base".into(),
    };
    game.players[0]
        .actions
        .push(card("stability", "Political Stability"));
    game.players[1]
        .actions
        .push(card("test_sabotage", "Sabotage"));
    game.finish_status(&mut state).unwrap();
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::PoliticalStability { seat: 0 })
    ));
    let mut canceled = game.clone();
    let mut canceled_state = state.clone();
    canceled
        .resolve_choice(
            &mut canceled_state,
            &board,
            0,
            ResolutionDecision::Place(true),
        )
        .unwrap();
    canceled
        .resolve_choice(
            &mut canceled_state,
            &board,
            1,
            ResolutionDecision::Sabotage(Some("test_sabotage".into())),
        )
        .unwrap();
    game.resolve_choice(&mut state, &board, 0, ResolutionDecision::Place(true))
        .unwrap();
    game.resolve_choice(&mut state, &board, 1, ResolutionDecision::Sabotage(None))
        .unwrap();
    let snapshot = ti4_core::save::encode(&board, &game, &state).unwrap();
    let (mut game, mut state) = ti4_core::save::decode(&board, &snapshot).unwrap();
    while let Some((seat, count)) = game.pending_allocation() {
        let allocation = Allocation {
            tactical: count,
            ..Default::default()
        };
        game.allocate_status(&mut state, seat, allocation).unwrap();
        canceled
            .allocate_status(&mut canceled_state, seat, allocation)
            .unwrap();
    }
    canceled.next_round(&board, &mut canceled_state).unwrap();
    assert_eq!(canceled.turns.active(), 0);
    assert!(canceled.turns.cards(0).unwrap().is_empty());
    game.next_round(&board, &mut state).unwrap();
    assert_eq!(game.turns.cards(0).unwrap(), &[1, 4]);
    for (seat, card) in [(1, 2), (2, 3), (1, 5), (2, 6)] {
        assert_eq!(game.turns.active(), seat);
        game.pick(card).unwrap();
    }
    assert_eq!(game.turns.phase(), &Phase::Action);
    assert!(!game.turns.used(0, 1));
    assert_eq!(game.turns.active(), 0);
}

#[test]
fn summit_is_optional_before_strategy_picks_and_allocates_only_available_tokens() {
    use ti4_core::{
        game::{Allocation, Card},
        resolution::{ResolutionChoice, ResolutionDecision},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    loop {
        let seat = game.turns.active();
        if let Some(card) = game
            .turns
            .cards(seat)
            .unwrap()
            .iter()
            .copied()
            .find(|&c| !game.turns.used(seat, c))
        {
            game.turns.use_strategy(card, false).unwrap();
        }
        game.end_turn(&mut state).unwrap();
        if game.turns.phase() == &Phase::Status {
            break;
        }
    }
    game.finish_status(&mut state).unwrap();
    while let Some((seat, count)) = game.pending_allocation() {
        game.allocate_status(
            &mut state,
            seat,
            Allocation {
                tactical: count,
                ..Default::default()
            },
        )
        .unwrap();
    }
    for player in &mut game.players {
        player.actions.retain(|c| c.alias != "summit");
    }
    game.players[1].actions.push(Card {
        alias: "summit".into(),
        name: "Summit".into(),
        text: String::new(),
        points: 0,
        phase: "Strategy".into(),
        source: "base".into(),
    });
    game.next_round(&board, &mut state).unwrap();
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::Summit { seat: 1 })
    ));
    assert!(game.pick(1).is_err());
    let mut declined = game.clone();
    let mut declined_state = state.clone();
    declined
        .resolve_choice(
            &mut declined_state,
            &board,
            1,
            ResolutionDecision::Place(false),
        )
        .unwrap();
    assert!(declined.players[1]
        .actions
        .iter()
        .any(|c| c.alias == "summit"));
    assert!(declined.pick(1).is_ok());

    let available = game.reinforcements(&state, 1);
    *state.reserves.entry(1).or_default() += available.saturating_sub(1) as u8;
    game.resolve_choice(&mut state, &board, 1, ResolutionDecision::Place(true))
        .unwrap();
    assert!(!game.players[1].actions.iter().any(|c| c.alias == "summit"));
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::RiderCommands { seat: 1, count: 1 })
    ));
    assert!(game
        .resolve_choice(
            &mut state,
            &board,
            1,
            ResolutionDecision::Allocation(Allocation {
                tactical: 2,
                ..Default::default()
            })
        )
        .is_err());
    game.resolve_choice(
        &mut state,
        &board,
        1,
        ResolutionDecision::Allocation(Allocation {
            strategic: 1,
            ..Default::default()
        }),
    )
    .unwrap();
    assert!(game.pick(1).is_ok());
}

#[test]
fn titans_hero_attaches_to_elysium_and_its_cannon_follows_control() {
    use ti4_core::{
        fire::FireWindow,
        game::Component,
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    let enemy = (seat + 1) % game.players.len();
    if let Some(techs) = state.technology.owned.get_mut(&enemy) {
        techs.remove("ps");
    }
    game.players[seat].faction = "titans".into();
    game.players[seat]
        .scored_public
        .extend(["a".into(), "b".into(), "c".into()]);
    let system = board
        .tiles()
        .find(|t| !board.is_home_system(t.position))
        .unwrap()
        .position;
    let key = (system, "elysium".to_owned());
    state
        .planets
        .entry(system)
        .or_default()
        .insert(key.1.clone());
    state.planet_owners.insert(key.clone(), seat);
    state.production.resources.insert(key.clone(), 2);
    state.production.influence.insert(key.clone(), 3);
    state.production.exhausted.insert((seat, key.1.clone()));
    game.component(&mut state, &board, Component::TitansHero)
        .unwrap();
    assert_eq!(state.production.resources[&key], 5);
    assert_eq!(state.production.influence[&key], 6);
    assert!(!state.production.exhausted.contains(&(seat, key.1.clone())));
    assert!(!game.hero_unlocked(seat));
    let mut ship = state
        .units
        .values()
        .find(|u| u.kind == Kind::Cruiser)
        .unwrap()
        .clone();
    ship.id = 99800;
    ship.owner = enemy;
    ship.location = Location::Space(system);
    state.units.insert(ship.id, ship);
    let window = FireWindow::offense(&state, &board, system, enemy, game.players.len()).unwrap();
    assert_eq!(window.participants(), Some((seat, Some(enemy))));
    assert_eq!(window.dice_count(&state), 3);
    state.planet_owners.insert(key.clone(), enemy);
    let mut infantry = state
        .units
        .values()
        .find(|u| u.kind == Kind::Infantry)
        .unwrap()
        .clone();
    infantry.id = 99801;
    infantry.owner = seat;
    infantry.location = Location::Planet {
        system,
        planet: key.1.clone(),
    };
    state.units.insert(infantry.id, infantry);
    let window = FireWindow::defense(&state, system, &key.1, seat).unwrap();
    assert_eq!(window.participants(), Some((enemy, Some(seat))));
    assert_eq!(window.dice_count(&state), 3);
}

#[test]
fn tactical_gravity_rift_removes_ship_and_only_passengers_already_picked_up() {
    use ti4_core::tactical::{Abilities, Kind, Location};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    let (origin, destination, planet) = board
        .tiles()
        .find_map(|t| {
            board.neighbors(t.position).find_map(|n| {
                state
                    .planets
                    .get(&n.position)
                    .and_then(|p| p.iter().next())
                    .map(|p| (t.position, n.position, p.clone()))
            })
        })
        .unwrap();
    state.terrain.remove(&origin);
    state.terrain.remove(&destination);
    state.terrain.entry(origin).or_default().gravity_rift = true;
    let mut ship = state
        .units
        .values()
        .find(|u| u.kind == Kind::Carrier)
        .unwrap()
        .clone();
    ship.id = 99700;
    ship.owner = seat;
    ship.location = Location::Space(origin);
    ship.capacity = 4;
    ship.move_value = 2;
    state.units.insert(ship.id, ship);
    let mut ground = state
        .units
        .values()
        .find(|u| u.kind == Kind::Infantry)
        .unwrap()
        .clone();
    ground.owner = seat;
    ground.id = 99701;
    ground.location = Location::Space(origin);
    state.units.insert(ground.id, ground.clone());
    ground.id = 99702;
    ground.location = Location::Planet {
        system: destination,
        planet: planet.clone(),
    };
    state.units.insert(ground.id, ground);
    // Advance the deterministic generator until the next rift roll removes the ship.
    for _ in 0..100 {
        if game.clone().roll_d10() <= 3 {
            break;
        }
        game.roll_d10();
    }
    let mut activation = game.activate(&mut state, &board, destination).unwrap();
    let moved = game
        .move_tactical_ship(
            &mut state,
            &board,
            &mut activation,
            99700,
            &[99701, 99702],
            &Abilities::default(),
            false,
        )
        .unwrap();
    assert!(moved.removed);
    assert!(!activation.can_cancel());
    assert!(!state.units.contains_key(&99700));
    assert!(!state.units.contains_key(&99701));
    assert_eq!(
        state.units[&99702].location,
        Location::Planet {
            system: destination,
            planet
        }
    );
}

#[test]
fn relocation_heroes_validate_destinations_and_move_transport_atomically() {
    use ti4_core::{
        game::Component,
        relocation::ShipMove,
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    game.players[seat].faction = "l1z1x".into();
    game.players[seat]
        .scored_public
        .extend(["a".into(), "b".into(), "c".into()]);
    let systems: Vec<_> = board
        .tiles()
        .filter(|t| {
            !state
                .terrain
                .get(&t.position)
                .is_some_and(|v| v.supernova || v.asteroid)
                && !state.units.values().any(|u| {
                    u.owner != seat && u.kind.is_ship() && u.location == Location::Space(t.position)
                })
        })
        .map(|t| t.position)
        .take(2)
        .collect();
    let (origin, destination) = (systems[0], systems[1]);
    state.terrain.remove(&origin);
    state.production.fleet_supply.insert(seat, 20);
    let mut ship = state
        .units
        .values()
        .find(|u| u.kind == Kind::Dreadnought)
        .unwrap()
        .clone();
    ship.id = 99500;
    ship.owner = seat;
    ship.location = Location::Space(origin);
    ship.capacity = 2;
    state.units.insert(ship.id, ship);
    let mut infantry = state
        .units
        .values()
        .find(|u| u.kind == Kind::Infantry)
        .unwrap()
        .clone();
    infantry.id = 99501;
    infantry.owner = seat;
    let planet = state
        .planets
        .get(&origin)
        .and_then(|p| p.iter().next())
        .cloned();
    infantry.location = planet.map_or(Location::Space(origin), |planet| Location::Planet {
        system: origin,
        planet,
    });
    state.units.insert(infantry.id, infantry);
    let movement = ShipMove {
        ship: 99500,
        destination,
        passengers: vec![99501, 99501],
    };
    assert!(game
        .component(
            &mut state,
            &board,
            Component::L1z1xHero {
                destination,
                moves: vec![movement.clone()]
            }
        )
        .is_err());
    assert_eq!(state.units[&99500].location, Location::Space(origin));
    game.component(
        &mut state,
        &board,
        Component::L1z1xHero {
            destination,
            moves: vec![ShipMove {
                passengers: vec![99501],
                ..movement
            }],
        },
    )
    .unwrap();
    assert_eq!(state.units[&99500].location, Location::Space(destination));
    assert_eq!(
        state.units[&99501].location,
        Location::Cargo { carrier: 99500 }
    );
    assert!(!game.hero_unlocked(seat));
}

#[test]
fn argent_hero_requires_command_tokens_and_resolves_gravity_rifts() {
    use ti4_core::{
        game::Component,
        relocation::ShipMove,
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    game.players[seat].faction = "argent".into();
    game.players[seat]
        .scored_public
        .extend(["a".into(), "b".into(), "c".into()]);
    let systems: Vec<_> = board
        .tiles()
        .filter(|t| {
            !state
                .terrain
                .get(&t.position)
                .is_some_and(|v| v.supernova || v.asteroid)
                && !state.units.values().any(|u| {
                    u.owner != seat && u.kind.is_ship() && u.location == Location::Space(t.position)
                })
        })
        .map(|t| t.position)
        .take(2)
        .collect();
    let (origin, destination) = (systems[0], systems[1]);
    state.terrain.entry(origin).or_default().gravity_rift = true;
    state.tokens.remove(&destination);
    let mut ship = state
        .units
        .values()
        .find(|u| u.kind == Kind::Cruiser)
        .unwrap()
        .clone();
    ship.id = 99600;
    ship.owner = seat;
    ship.location = Location::Space(origin);
    state.units.insert(ship.id, ship);
    state.production.fleet_supply.insert(seat, 20);
    let movement = ShipMove {
        ship: 99600,
        destination,
        passengers: vec![],
    };
    assert!(game
        .component(
            &mut state,
            &board,
            Component::ArgentHero {
                moves: vec![movement.clone()]
            }
        )
        .is_err());
    state.tokens.entry(destination).or_default().insert(seat);
    let mut preview = game.clone();
    let removed = preview.roll_d10() <= 3;
    game.component(
        &mut state,
        &board,
        Component::ArgentHero {
            moves: vec![movement],
        },
    )
    .unwrap();
    assert_eq!(!state.units.contains_key(&99600), removed);
    if !removed {
        assert_eq!(state.units[&99600].location, Location::Space(destination));
    }
}

#[test]
fn arborec_hero_produces_without_a_site_and_pays_for_all_units() {
    use ti4_core::{
        game::Component,
        production::Order,
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    game.players[seat].faction = "arborec".into();
    state.technology.factions.insert(seat, "arborec".into());
    game.players[seat]
        .scored_public
        .extend(["a".into(), "b".into(), "c".into()]);
    let (system, planets) = state
        .planets
        .iter()
        .find(|(h, p)| !board.is_home_system(**h) && p.len() >= 2)
        .map(|(h, p)| (*h, p.iter().take(2).cloned().collect::<Vec<_>>()))
        .unwrap();
    let mut unit = state
        .units
        .values()
        .find(|u| u.kind == Kind::Infantry)
        .unwrap()
        .clone();
    for planet in &planets {
        state.planet_owners.insert((system, planet.clone()), seat);
    }
    unit.id = 99001;
    unit.owner = seat;
    unit.location = Location::Planet {
        system,
        planet: planets[0].clone(),
    };
    state.units.insert(unit.id, unit);
    state.production.sarween.insert(seat);
    state.production.trade_goods.insert(seat, 1);
    game.component(&mut state, &board, Component::ArborecHero)
        .unwrap();
    assert!(!game.hero_unlocked(seat));
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::ArborecHero { system: h, .. }) if *h == system)
    );
    let order = Order {
        units: [(Kind::Infantry, 3)].into(),
        trade_goods: 1,
        ground_placements: vec![
            (Kind::Infantry, Some(planets[0].clone()), 1),
            (Kind::Infantry, Some(planets[1].clone()), 2),
        ],
        ..Default::default()
    };
    assert!(game
        .resolve_choice(
            &mut state,
            &board,
            seat,
            ResolutionDecision::Produce(order.clone())
        )
        .is_err());
    assert_eq!(state.production.trade_goods[&seat], 1);
    state.production.trade_goods.insert(seat, 2);
    game.resolve_choice(
        &mut state,
        &board,
        seat,
        ResolutionDecision::Produce(Order {
            trade_goods: 2,
            ..order
        }),
    )
    .unwrap();
    assert_eq!(state.production.trade_goods[&seat], 0);
    assert_eq!(
        state
            .units
            .values()
            .filter(|u| u.owner == seat
                && u.location
                    == Location::Planet {
                        system,
                        planet: planets[1].clone()
                    }
                && u.kind == Kind::Infantry)
            .count(),
        2
    );
}

#[test]
fn arborec_commander_triggers_on_another_players_activation() {
    use ti4_core::{
        production::Order,
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let actor = game.turns.active();
    let seat = (actor + 1) % game.players.len();
    game.players[seat].faction = "arborec".into();
    state.technology.factions.insert(seat, "arborec".into());
    let (system, planet) = state
        .planets
        .iter()
        .find(|(h, p)| !board.is_home_system(**h) && !p.is_empty())
        .map(|(h, p)| (*h, p.iter().next().unwrap().clone()))
        .unwrap();
    state.planet_owners.insert((system, planet.clone()), seat);
    let mut unit = state
        .units
        .values()
        .find(|u| u.kind == Kind::SpaceDock)
        .unwrap()
        .clone();
    unit.id = 99100;
    unit.owner = seat;
    unit.location = Location::Planet {
        system,
        planet: planet.clone(),
    };
    state.units.insert(unit.id, unit);
    let mut infantry = state
        .units
        .values()
        .find(|u| u.kind == Kind::Infantry)
        .unwrap()
        .clone();
    infantry.owner = seat;
    infantry.location = Location::Planet {
        system,
        planet: planet.clone(),
    };
    for id in 99101..99113 {
        infantry.id = id;
        state.units.insert(id, infantry.clone());
    }
    state.production.trade_goods.insert(seat, 2);
    assert!(game.commander_unlocked(&state, seat));
    let activation = game.activate(&mut state, &board, system).unwrap();
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::ArborecCommander { seat: s, system: h }) if *s == seat && *h == system)
    );
    let order = Order {
        units: [(Kind::Infantry, 2)].into(),
        planet: Some(planet.clone()),
        trade_goods: 1,
        ..Default::default()
    };
    assert!(game
        .resolve_choice(&mut state, &board, seat, ResolutionDecision::Produce(order))
        .is_err());
    let order = Order {
        units: [(Kind::Infantry, 1)].into(),
        planet: Some(planet),
        trade_goods: 1,
        ..Default::default()
    };
    game.resolve_choice(&mut state, &board, seat, ResolutionDecision::Produce(order))
        .unwrap();
    assert_eq!(state.production.trade_goods[&seat], 1);
    game.finish_tactical(&mut state, activation).unwrap();
}

#[test]
fn winnu_hero_resolves_any_primary_and_only_invited_secondaries() {
    use ti4_core::game::{Component, Payment};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let hero = game.turns.active();
    let others: Vec<_> = (0..game.players.len()).filter(|&s| s != hero).collect();
    game.players[hero].faction = "winnu".into();
    game.players[hero]
        .scored_public
        .extend(["a".into(), "b".into(), "c".into()]);
    let used = game.turns.used(hero, 1);
    assert!(game
        .component(
            &mut state,
            &board,
            Component::WinnuHero {
                card: 1,
                invited: vec![hero],
            }
        )
        .is_err());
    assert!(game.hero_unlocked(hero));
    game.component(
        &mut state,
        &board,
        Component::WinnuHero {
            card: 1,
            invited: vec![others[0]],
        },
    )
    .unwrap();
    assert_eq!(game.turns.used(hero, 1), used);
    assert!(!game.hero_unlocked(hero));
    assert_eq!(game.strategy.as_ref().unwrap().actor, hero);
    let n = game.reinforcements(&state, hero).min(3) as u8;
    game.resolve(
        &mut state,
        Choice::Leadership {
            extra: 0,
            payment: Payment::default(),
            allocation: Allocation {
                tactical: n,
                ..Default::default()
            },
        },
        &board,
    )
    .unwrap();
    assert_eq!(game.strategy.as_ref().unwrap().actor, others[0]);
    assert!(!game.strategy.as_ref().unwrap().primary);
    game.decline().unwrap();
    assert!(game.strategy.is_none());
    assert_eq!(game.turns.actions_taken(), 1);
    game.end_turn(&mut state).unwrap();
}

#[test]
fn naalu_hero_lets_each_player_choose_a_note_and_applies_receipt_effects() {
    use ti4_core::{game::Component, promissory::Kind, resolution::ResolutionDecision};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let hero = game.turns.active();
    game.players[hero].faction = "naalu".into();
    game.players[hero]
        .scored_public
        .extend(["a".into(), "b".into(), "c".into()]);
    let others: Vec<_> = (0..game.players.len()).filter(|&s| s != hero).collect();
    let points = game.players[hero].points;
    game.component(&mut state, &board, Component::NaaluHero)
        .unwrap();
    for &other in &others {
        assert_eq!(game.pending_resolution().unwrap().seat(), other);
        let index = game
            .notes
            .iter()
            .position(|n| n.holder == other && n.kind == Kind::SupportForTheThrone && !n.in_play)
            .unwrap();
        let invalid = game.notes.iter().position(|n| n.holder == hero).unwrap();
        assert!(game
            .resolve_choice(&mut state, &board, other, ResolutionDecision::Note(invalid))
            .is_err());
        game.resolve_choice(&mut state, &board, other, ResolutionDecision::Note(index))
            .unwrap();
        assert_eq!(game.notes[index].holder, hero);
        assert!(game.notes[index].in_play);
    }
    assert_eq!(game.players[hero].points, points + others.len() as u8);
    assert!(game.pending_resolution().is_none());
    assert!(!game.hero_unlocked(hero));
}

#[test]
fn keleres_harka_draws_component_actions_and_enforces_hand_limit() {
    use ti4_core::game::Component;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    game.players[seat].faction = "keleresa".into();
    game.players[seat]
        .scored_public
        .extend(["a".into(), "b".into(), "c".into()]);
    assert!(game
        .component(&mut state, &board, Component::KeleresHarkaHero)
        .is_err());
    game.players[seat].faction = "keleresm".into();
    game.players[seat].actions = (0..7).map(|i| rider_card(&format!("old_{i}"))).collect();
    game.component(&mut state, &board, Component::KeleresHarkaHero)
        .unwrap();
    assert_eq!(game.players[seat].actions.len(), 10);
    assert!(game.players[seat].actions[7..]
        .iter()
        .all(|c| c.is_component_action()));
    assert_eq!(game.pending_action_discard(), Some(seat));
    assert!(!game.hero_unlocked(seat));
}

#[test]
fn keleres_commander_unlocks_after_a_card_and_can_chain_later_actions() {
    use ti4_core::{
        game::Component,
        resolution::{ResolutionChoice, ResolutionDecision},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    game.players[seat].faction = "keleresm".into();
    state
        .technology
        .owned
        .entry(seat)
        .or_default()
        .insert("fl".into());
    state.production.trade_goods.insert(seat, 2);
    game.players[seat].actions = (0..3)
        .map(|i| {
            let mut card = rider_card(&format!("economic_{i}"));
            card.name = "Economic Initiative".into();
            card
        })
        .collect();
    game.component(
        &mut state,
        &board,
        Component::EconomicInitiative {
            card: "economic_0".into(),
        },
    )
    .unwrap();
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::KeleresUnlock { .. })
    ));
    game.resolve_choice(&mut state, &board, seat, ResolutionDecision::Place(true))
        .unwrap();
    assert_eq!(state.production.trade_goods[&seat], 1);
    assert!(game.pending_resolution().is_none());
    game.component(
        &mut state,
        &board,
        Component::EconomicInitiative {
            card: "economic_1".into(),
        },
    )
    .unwrap();
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::KeleresAdditionalAction { .. })
    ));
    game.resolve_choice(&mut state, &board, seat, ResolutionDecision::Place(true))
        .unwrap();
    assert!(game.can_act(&state));
    game.component(
        &mut state,
        &board,
        Component::EconomicInitiative {
            card: "economic_2".into(),
        },
    )
    .unwrap();
    game.resolve_choice(&mut state, &board, seat, ResolutionDecision::Place(false))
        .unwrap();
    assert!(!game.can_act(&state));
    game.end_turn(&mut state).unwrap();
}

#[test]
fn keleres_law_order_suppresses_effects_until_turn_end_and_respects_repeals() {
    use ti4_core::{
        agenda::Law,
        game::Component,
        resolution::{ResolutionChoice, ResolutionDecision},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let first = game.turns.active();
    let keleres = (first + 1) % game.players.len();
    game.players[keleres].faction = "keleresx".into();
    game.players[keleres].commodities = 1;
    let planet = state.planet_owners.keys().next().unwrap().clone();
    let base_resources = state.production.resources[&planet];
    *state.production.resources.get_mut(&planet).unwrap() += 2;
    state.enforced_travel_ban = true;
    for (alias, target) in [
        ("travel_ban", "for".to_string()),
        ("censure", "player:0".to_string()),
        ("core_mining", format!("planet:{}", planet.1)),
    ] {
        let mut card = game
            .agenda
            .deck
            .iter()
            .find(|c| c.alias == alias)
            .unwrap_or(&game.agenda.deck[0])
            .clone();
        card.alias = alias.into();
        game.agenda.laws.push(Law { card, target });
    }
    let points = game.players[0].points;
    game.players[0].points += 1;
    assert!(!game.can_play_actions(0));
    game.turns.complete_action(false).unwrap();
    game.end_turn(&mut state).unwrap();
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::KeleresLawOrder { .. })
    ));
    game.resolve_choice(
        &mut state,
        &board,
        keleres,
        ResolutionDecision::LawPayment(Some(false)),
    )
    .unwrap();
    assert_eq!(game.players[keleres].commodities, 0);
    assert!(!state.enforced_travel_ban);
    assert_eq!(state.production.resources[&planet], base_resources);
    assert!(game.can_play_actions(0));
    let active = game.turns.active();
    let mut card = rider_card("repeal_test");
    card.name = "Repeal Law".into();
    game.players[active].actions.push(card);
    game.component(
        &mut state,
        &board,
        Component::RepealLaw {
            card: "repeal_test".into(),
            law: "censure".into(),
        },
    )
    .unwrap();
    game.end_turn(&mut state).unwrap();
    assert!(state.enforced_travel_ban);
    assert_eq!(state.production.resources[&planet], base_resources + 2);
    assert_eq!(game.players[0].points, points + 1);
    assert!(game.can_play_actions(0));
    assert!(!game.agenda.has_law("censure"));
}

#[test]
fn sabotage_cancels_component_cards_without_spending_the_action() {
    use ti4_core::{
        game::Component,
        resolution::{ResolutionChoice, ResolutionDecision},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let actor = game.turns.active();
    let others: Vec<_> = (0..game.players.len()).filter(|&s| s != actor).collect();
    let mut economic = rider_card("economic_test");
    economic.name = "Economic Initiative".into();
    game.players[actor].actions.push(economic);
    for &other in &others {
        let mut sabotage = rider_card(&format!("sabotage_{other}"));
        sabotage.name = "Sabotage".into();
        game.players[other].actions.push(sabotage);
    }
    game.component(
        &mut state,
        &board,
        Component::EconomicInitiative {
            card: "economic_test".into(),
        },
    )
    .unwrap();
    assert_eq!(game.turns.actions_taken(), 0);
    let first = game.pending_resolution().unwrap().seat();
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::Sabotage { .. })
    ));
    let snapshot = ti4_core::save::encode(&board, &game, &state).unwrap();
    let (mut game, mut state) = ti4_core::save::decode(&board, &snapshot).unwrap();
    assert!(game
        .resolve_choice(
            &mut state,
            &board,
            first,
            ResolutionDecision::Sabotage(Some("missing".into()))
        )
        .is_err());
    game.resolve_choice(
        &mut state,
        &board,
        first,
        ResolutionDecision::Sabotage(None),
    )
    .unwrap();
    let second = game.pending_resolution().unwrap().seat();
    assert_ne!(first, second);
    game.resolve_choice(
        &mut state,
        &board,
        second,
        ResolutionDecision::Sabotage(Some(format!("sabotage_{second}"))),
    )
    .unwrap();
    assert_eq!(game.turns.actions_taken(), 0);
    assert!(!game.players[actor]
        .actions
        .iter()
        .any(|c| c.alias == "economic_test"));
    assert!(!game.players[second]
        .actions
        .iter()
        .any(|c| c.alias == format!("sabotage_{second}")));
    assert!(game.can_act(&state));
    assert!(game.pending_resolution().is_none());
    let mut replay = rider_card("economic_replay");
    replay.name = "Economic Initiative".into();
    game.players[actor].actions.push(replay);
    game.component(
        &mut state,
        &board,
        Component::EconomicInitiative {
            card: "economic_replay".into(),
        },
    )
    .unwrap();
    while let Some(ResolutionChoice::Sabotage { seat, .. }) = game.pending_resolution() {
        let seat = *seat;
        game.resolve_choice(&mut state, &board, seat, ResolutionDecision::Sabotage(None))
            .unwrap();
    }
    assert_eq!(game.turns.actions_taken(), 1);
}

#[test]
fn peace_accords_claims_empty_adjacent_planets_and_explores_only_neutral_ones() {
    use ti4_core::tactical::Location;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    common::finish_starting_secrets(&mut game);
    for card in [2, 1, 3, 4, 5, 6] {
        game.pick(card).unwrap();
    }
    let first = game.turns.active();
    game.turns.use_strategy(1, false).unwrap();
    game.end_turn(&mut state).unwrap();
    let seat = game.turns.active();
    assert_ne!(first, seat);
    game.players[seat].faction = "xxcha".into();
    let target = state
        .planet_info
        .iter()
        .find(|((h, _), info)| {
            board.get(*h).is_some_and(|t| t.id != "18")
                && info.trait_name.as_ref().is_some_and(|t| !t.is_empty())
                && state
                    .planet_info
                    .keys()
                    .any(|(other, _)| h.neighbors().contains(other))
        })
        .unwrap()
        .0
        .clone();
    let origin = state
        .planet_info
        .keys()
        .find(|(h, _)| target.0.neighbors().contains(h))
        .unwrap()
        .clone();
    state.planet_owners.insert(origin, seat);
    state.units.retain(|_, u| {
        !matches!(&u.location,
        Location::Planet { system, planet } if *system == target.0 && *planet == target.1)
    });
    state.planet_owners.remove(&target);
    game.start_strategy(&state, 2).unwrap();
    game.resolve(
        &mut state,
        Choice::Diplomacy {
            system: None,
            ready: vec![],
        },
        &board,
    )
    .unwrap();
    assert_eq!(game.pending_peace_accords(), Some(seat));
    assert!(game
        .peace_accords_targets(&state, &board, seat)
        .contains(&target));
    assert!(game
        .resolve_peace_accords(&mut state, &board, first, Some(target.clone()))
        .is_err());
    assert!(game.decline().is_err());
    let mut enemy_game = game.clone();
    let mut enemy_state = state.clone();
    enemy_state.planet_owners.insert(target.clone(), first);
    enemy_game.players[first]
        .actions
        .push(ti4_core::game::Card {
            alias: "reparations".into(),
            name: "Reparations".into(),
            text: String::new(),
            points: 0,
            phase: "Action".into(),
            source: "pok".into(),
        });
    let count = enemy_game.exploration.pending.len();
    enemy_game
        .resolve_peace_accords(&mut enemy_state, &board, seat, Some(target.clone()))
        .unwrap();
    assert_eq!(enemy_game.exploration.pending.len(), count);
    assert!(enemy_state
        .production
        .exhausted
        .contains(&(seat, target.1.clone())));
    assert!(
        matches!(enemy_game.pending_resolution(), Some(ti4_core::resolution::ResolutionChoice::Reparations { seat: owner, conqueror }) if *owner == first && *conqueror == seat)
    );
    let count = game.exploration.pending.len();
    game.resolve_peace_accords(&mut state, &board, seat, Some(target.clone()))
        .unwrap();
    assert_eq!(state.planet_owners.get(&target), Some(&seat));
    assert_eq!(game.exploration.pending.len(), count + 1);
    assert!(game
        .resolve_peace_accords(&mut state, &board, seat, None)
        .is_err());
}

#[test]
fn planet_catalog_and_legacy_saves_restore_traits_specialties_and_legendaries() {
    let Some((board, mut state, _)) = setup() else {
        return;
    };
    assert!(state.planet_info.values().any(|p| p.trait_name.is_some()));
    assert!(state.planet_info.values().any(|p| p.legendary));
    assert!(!state.technology.specialties.is_empty());
    let original = state.clone();
    for planet in state.planet_info.values_mut() {
        planet.trait_name = None;
        planet.legendary = false;
        planet.attachments = 2;
    }
    state.technology.specialties.clear();
    let resources = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("assets/source/asyncti4/src/main/resources");
    ti4_core::catalog::migrate_planet_metadata(&mut state, &board, &resources).unwrap();
    for (key, planet) in &state.planet_info {
        assert_eq!(planet.trait_name, original.planet_info[key].trait_name);
        assert_eq!(planet.legendary, original.planet_info[key].legendary);
        assert_eq!(planet.attachments, 2);
    }
    assert_eq!(
        state.technology.specialties,
        original.technology.specialties
    );
}

#[test]
fn argent_zeal_votes_first_and_adds_votes_only_when_casting() {
    use std::collections::BTreeSet;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let seat = game.speaker;
    game.players[seat].faction = "argent".into();
    let first = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "economic_equality")
        .unwrap()
        .clone();
    game.agenda.deck = vec![first.clone(), first.clone()];
    enter_agenda(&board, &mut state, &mut game);
    assert_eq!(game.agenda.current(game.speaker), Some(seat));
    let planet = state
        .planet_owners
        .iter()
        .find_map(|(key, &owner)| {
            (owner == seat && state.production.influence.get(key).copied().unwrap_or(0) > 0)
                .then(|| key.1.clone())
        })
        .unwrap();
    let influence = state
        .planet_owners
        .iter()
        .find_map(|(key, &owner)| {
            (owner == seat && key.1 == planet).then(|| state.production.influence[key])
        })
        .unwrap();
    let mut abstaining = game.clone();
    let mut abstaining_state = state.clone();
    assert!(game
        .cast_vote(&mut state, &board, seat, Some("for"), &BTreeSet::new())
        .is_err());
    game.cast_vote(&mut state, &board, seat, Some("for"), &[planet].into())
        .unwrap();
    assert_eq!(
        game.agenda.session.as_ref().unwrap().votes[0].votes,
        u32::from(influence) + game.players.len() as u32
    );
    abstaining
        .cast_vote(&mut abstaining_state, &board, seat, None, &BTreeSet::new())
        .unwrap();
    assert_eq!(
        abstaining.agenda.session.as_ref().unwrap().votes[0].votes,
        0
    );
    let mut law = first;
    law.alias = "rep_govt".into();
    abstaining.agenda.laws.push(ti4_core::agenda::Law {
        card: law,
        target: String::new(),
    });
    while abstaining
        .agenda
        .session
        .as_ref()
        .is_some_and(|s| s.number == 1)
    {
        let voter = abstaining.agenda.current(abstaining.speaker).unwrap();
        if !abstaining.agenda.session.as_ref().unwrap().tied.is_empty() {
            abstaining
                .break_agenda_tie(&mut abstaining_state, &board, voter, "for")
                .unwrap();
        } else {
            abstaining
                .cast_vote(&mut abstaining_state, &board, voter, None, &BTreeSet::new())
                .unwrap();
        }
    }
    assert_eq!(abstaining.agenda.current(abstaining.speaker), Some(seat));
    abstaining
        .cast_vote(
            &mut abstaining_state,
            &board,
            seat,
            Some("for"),
            &BTreeSet::new(),
        )
        .unwrap();
    assert_eq!(
        abstaining.agenda.session.as_ref().unwrap().votes[0].votes,
        1
    );
}

#[test]
fn odlynn_votes_and_rewards_different_outcomes_and_abstentions() {
    use std::collections::BTreeSet;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    for player in &mut game.players {
        player.faction = "sol".into();
    }
    game.players[0].faction = "keleresx".into();
    game.players[0].scored_public = ["a".into(), "b".into(), "c".into()].into();
    let card = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "travel_ban")
        .unwrap()
        .clone();
    game.agenda.deck = vec![card.clone(), card];
    enter_agenda(&board, &mut state, &mut game);
    assert_eq!(game.pending_odlynn(), Some(0));
    assert!(game.predict_odlynn(&state, 0, Some("invalid")).is_err());
    game.predict_odlynn(&state, 0, Some("for")).unwrap();
    assert!(!game.hero_unlocked(0));
    let initial_goods = state.production.trade_goods.get(&0).copied().unwrap_or(0);
    let first = game.agenda.current(game.speaker).unwrap();
    assert!(game
        .cast_vote_with_bonus(
            &mut state,
            &board,
            first,
            Some("against"),
            &BTreeSet::new(),
            0,
            7
        )
        .is_err());
    while let Some(seat) = game.agenda.current(game.speaker) {
        if seat == 0 {
            game.cast_vote_with_bonus(
                &mut state,
                &board,
                seat,
                Some("against"),
                &BTreeSet::new(),
                0,
                6,
            )
            .unwrap();
        } else if seat == 1 {
            let planet = state
                .planet_owners
                .iter()
                .find_map(|(key, &owner)| {
                    (owner == seat && state.production.influence.get(key).copied().unwrap_or(0) > 0)
                        .then(|| key.1.clone())
                })
                .unwrap();
            game.cast_vote(&mut state, &board, seat, Some("for"), &[planet].into())
                .unwrap();
        } else {
            game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
                .unwrap();
        }
        if game.agenda.session.is_none() {
            break;
        }
    }
    assert_eq!(
        state.production.trade_goods.get(&0).copied().unwrap_or(0),
        initial_goods + 2
    );
    assert!(game.pending_resolution().is_some());
}

#[test]
fn agenda_directives_wait_for_each_player_before_advancing() {
    use std::collections::BTreeSet;
    use ti4_core::resolution::{ResolutionChoice, ResolutionDecision, TokenPool};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let card = |alias: &str| {
        game.agenda
            .deck
            .iter()
            .find(|c| c.alias == alias)
            .unwrap()
            .clone()
    };
    game.agenda.deck = vec![card("rearmament"), card("cladenstine")];
    enter_agenda(&board, &mut state, &mut game);
    let vote = |game: &mut Game, state: &mut ti4_core::tactical::TacticalState| {
        let number = game.agenda.session.as_ref().unwrap().number;
        let (first, planet) = loop {
            let first = game.agenda.current(game.speaker).unwrap();
            let planet = state.planet_owners.iter().find_map(|(k, &s)| {
                (s == first
                    && state.production.influence.get(k).copied().unwrap_or(0) > 0
                    && !state.production.exhausted.contains(&(first, k.1.clone())))
                .then(|| k.1.clone())
            });
            if let Some(planet) = planet {
                break (first, planet);
            }
            game.cast_vote(state, &board, first, None, &BTreeSet::new())
                .unwrap();
        };
        game.cast_vote(state, &board, first, Some("for"), &[planet].into())
            .unwrap();
        while game
            .agenda
            .session
            .as_ref()
            .is_some_and(|s| s.number == number)
        {
            let seat = game.agenda.current(game.speaker).unwrap();
            game.cast_vote(state, &board, seat, None, &BTreeSet::new())
                .unwrap();
        }
    };
    vote(&mut game, &mut state);
    assert!(game.agenda.session.is_none());
    assert_eq!(game.agenda.advance_after_resolution, Some(1));
    let snapshot = ti4_core::save::encode(&board, &game, &state).unwrap();
    let (mut game, mut state) = ti4_core::save::decode(&board, &snapshot).unwrap();
    while let Some(choice) = game.pending_resolution().cloned() {
        let ResolutionChoice::RemoveTokens { seat, .. } = choice else {
            panic!("Unexpected directive");
        };
        assert!(game
            .resolve_choice(
                &mut state,
                &board,
                (seat + 1) % game.players.len(),
                ResolutionDecision::Token(TokenPool::Tactical)
            )
            .is_err());
        let pool = if game.players[seat].strategic > 0 {
            TokenPool::Strategic
        } else if state.reserves.get(&seat).copied().unwrap_or(0) > 0 {
            TokenPool::Tactical
        } else {
            TokenPool::Fleet
        };
        game.resolve_choice(&mut state, &board, seat, ResolutionDecision::Token(pool))
            .unwrap();
    }
    assert_eq!(game.agenda.session.as_ref().unwrap().number, 2);
    vote(&mut game, &mut state);
    assert_eq!(game.agenda.advance_after_resolution, Some(2));
    while let Some(choice) = game.pending_resolution().cloned() {
        let ResolutionChoice::PlaceMech { seat } = choice else {
            panic!("Unexpected directive: {choice:?}");
        };
        let (system, planet) = game
            .directive_mech_targets(&state, &board, seat)
            .into_iter()
            .next()
            .unwrap();
        game.resolve_choice(
            &mut state,
            &board,
            seat,
            ResolutionDecision::Planet(system, planet),
        )
        .unwrap();
    }
    assert!(matches!(game.turns.phase(), Phase::Draft { .. }));
}

#[test]
fn arms_reduction_selects_ships_and_exhausts_specialties_after_reading() {
    use std::collections::BTreeSet;
    use ti4_core::{
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::{Kind, Location},
    };
    for outcome in ["for", "against"] {
        let Some((board, mut state, mut game)) = setup() else {
            return;
        };
        let arms = game
            .agenda
            .deck
            .iter()
            .find(|c| c.alias == "arms_reduction")
            .unwrap()
            .clone();
        let other = game
            .agenda
            .deck
            .iter()
            .find(|c| c.alias == "economic_equality")
            .unwrap()
            .clone();
        game.agenda.deck = vec![other, arms];
        enter_agenda(&board, &mut state, &mut game);
        let mut ship = state
            .units
            .values()
            .find(|u| u.owner == 0 && u.kind.is_ship())
            .unwrap()
            .clone();
        ship.location = Location::Space(ti4_core::hex::Hex { q: 0, r: 0 });
        let original_dreads = state
            .units
            .values()
            .filter(|u| u.owner == 0 && u.kind == Kind::Dreadnought)
            .count();
        for i in original_dreads..4 {
            ship.id = 10000 + i as u64;
            ship.kind = Kind::Dreadnought;
            state.units.insert(ship.id, ship.clone());
        }
        let voter = game.agenda.current(game.speaker).unwrap();
        let planet = state
            .planet_owners
            .iter()
            .find_map(|(k, &s)| {
                (s == voter && state.production.influence.get(k).copied().unwrap_or(0) > 0)
                    .then(|| k.1.clone())
            })
            .unwrap();
        game.cast_vote(&mut state, &board, voter, Some(outcome), &[planet].into())
            .unwrap();
        while game.agenda.session.as_ref().is_some_and(|s| s.number == 1) {
            let seat = game.agenda.current(game.speaker).unwrap();
            game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
                .unwrap();
        }
        if outcome == "for" {
            while let Some(ResolutionChoice::DestroyShip { seat, kind }) =
                game.pending_resolution().cloned()
            {
                let id = game.directive_ship_targets(&state, seat, kind)[0];
                game.resolve_choice(&mut state, &board, seat, ResolutionDecision::Unit(id))
                    .unwrap();
            }
            assert_eq!(
                state
                    .units
                    .values()
                    .filter(|u| u.owner == 0 && u.kind == Kind::Dreadnought)
                    .count(),
                2
            );
        } else {
            assert!(game.agenda.exhaust_specialties);
            while game.agenda.session.is_some() {
                let seat = game.agenda.current(game.speaker).unwrap();
                game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
                    .unwrap();
                if game
                    .agenda
                    .session
                    .as_ref()
                    .is_some_and(|s| !s.tied.is_empty())
                {
                    game.break_agenda_tie(&mut state, &board, game.speaker, "for")
                        .unwrap();
                }
            }
            for (key, &owner) in &state.planet_owners {
                if state
                    .technology
                    .specialties
                    .get(key)
                    .is_some_and(|s| !s.is_empty())
                {
                    assert!(state.production.exhausted.contains(&(owner, key.1.clone())));
                }
            }
        }
    }
}

#[test]
fn articles_of_war_enacts_or_rewards_for_voters() {
    use std::collections::BTreeSet;
    for result in ["for", "against"] {
        let Some((board, mut state, mut game)) = setup() else {
            return;
        };
        let card = game
            .agenda
            .deck
            .iter()
            .find(|c| c.alias == "articles_war")
            .unwrap()
            .clone();
        let second = game
            .agenda
            .deck
            .iter()
            .find(|c| c.alias == "economic_equality")
            .unwrap()
            .clone();
        game.agenda.deck = vec![second, card];
        enter_agenda(&board, &mut state, &mut game);
        let first = game.agenda.current(game.speaker).unwrap();
        let planet = state
            .planet_owners
            .iter()
            .find_map(|(k, &s)| {
                (s == first && state.production.influence.get(k).copied().unwrap_or(0) > 0)
                    .then(|| k.1.clone())
            })
            .unwrap();
        if result == "against" {
            let key = state
                .planet_owners
                .keys()
                .find(|k| k.1 == planet)
                .unwrap()
                .clone();
            state.production.influence.insert(key, 1);
        }
        let before = state
            .production
            .trade_goods
            .get(&first)
            .copied()
            .unwrap_or(0);
        game.cast_vote(&mut state, &board, first, Some("for"), &[planet].into())
            .unwrap();
        if result == "against" {
            let second = game.agenda.current(game.speaker).unwrap();
            let planet = state
                .planet_owners
                .iter()
                .find_map(|(k, &s)| {
                    (s == second && state.production.influence.get(k).copied().unwrap_or(0) > 0)
                        .then(|| k.1.clone())
                })
                .unwrap();
            let key = state
                .planet_owners
                .keys()
                .find(|k| k.1 == planet)
                .unwrap()
                .clone();
            state.production.influence.insert(key, 1);
            game.cast_vote(
                &mut state,
                &board,
                second,
                Some("against"),
                &[planet].into(),
            )
            .unwrap();
        }
        while game
            .agenda
            .session
            .as_ref()
            .is_some_and(|s| s.number == 1 && s.tied.is_empty())
        {
            let seat = game.agenda.current(game.speaker).unwrap();
            game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
                .unwrap();
        }
        if game
            .agenda
            .session
            .as_ref()
            .is_some_and(|s| !s.tied.is_empty())
        {
            game.break_agenda_tie(&mut state, &board, game.speaker, result)
                .unwrap();
        }
        assert_eq!(state.articles_of_war, result == "for");
        if result == "against" {
            assert_eq!(state.production.trade_goods[&first], before + 3);
        }
    }
}

#[test]
fn schematics_agenda_counts_owned_technologies() {
    use std::collections::BTreeSet;
    use ti4_core::game::Card;
    for result in ["for", "against"] {
        let Some((board, mut state, mut game)) = setup() else {
            return;
        };
        let card = game
            .agenda
            .deck
            .iter()
            .find(|c| c.alias == "schematics")
            .unwrap()
            .clone();
        let second = game
            .agenda
            .deck
            .iter()
            .find(|c| c.alias == "economic_equality")
            .unwrap()
            .clone();
        game.agenda.deck = vec![second, card.clone()];
        state
            .technology
            .owned
            .entry(0)
            .or_default()
            .insert("pws2".into());
        let action = Card {
            alias: "test".into(),
            name: "Test".into(),
            text: String::new(),
            points: 0,
            phase: String::new(),
            source: "base".into(),
        };
        game.players[0].actions.push(action.clone());
        game.players[1].actions.push(action.clone());
        enter_agenda(&board, &mut state, &mut game);
        let first = game.agenda.current(game.speaker).unwrap();
        let planet = state
            .planet_owners
            .iter()
            .find_map(|(k, &s)| {
                (s == first && state.production.influence.get(k).copied().unwrap_or(0) > 0)
                    .then(|| k.1.clone())
            })
            .unwrap();
        game.cast_vote(&mut state, &board, first, Some(result), &[planet].into())
            .unwrap();
        while game
            .agenda
            .session
            .as_ref()
            .is_some_and(|s| s.number == 1 && s.tied.is_empty())
        {
            let seat = game.agenda.current(game.speaker).unwrap();
            game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
                .unwrap();
        }
        assert_eq!(state.publicized_schematics, result == "for");
        if result == "against" {
            assert!(game.players[0].actions.is_empty());
            assert!(game.players[1].actions.iter().any(|c| c.alias == "test"));
        } else {
            assert!(game.agenda.has_law("schematics"));
            assert!(game.agenda.laws.iter().any(|l| l.card.alias == card.alias));
        }
    }
}

#[test]
fn prophecy_is_discarded_when_its_owner_produces_fewer_than_two_fighters() {
    use ti4_core::{
        agenda::Law,
        production::Order,
        tactical::{Kind, Location},
    };
    for fighters in [1, 2] {
        let Some((board, mut state, mut game)) = setup() else {
            return;
        };
        draft(&mut game);
        let seat = game.turns.active();
        let card = game
            .agenda
            .deck
            .iter()
            .find(|c| c.alias == "prophecy")
            .unwrap()
            .clone();
        game.agenda.laws.push(Law {
            card,
            target: format!("player:{seat}"),
        });
        state.prophecy_owner = Some(seat);
        state.production.trade_goods.insert(seat, 10);
        let system = state
            .units
            .values()
            .find_map(|u| match u.location {
                Location::Planet { system, .. } if u.owner == seat && u.kind == Kind::SpaceDock => {
                    Some(system)
                }
                _ => None,
            })
            .unwrap();
        let activation = game.activate(&mut state, &board, system).unwrap();
        let order = Order {
            hacan_hero: false,
            ground_placements: Vec::new(),
            units: [(Kind::Fighter, fighters)].into(),
            trade_goods: 1,
            ..Order::default()
        };
        game.produce_tactical(&mut state, &activation, &order, None)
            .unwrap();
        assert_eq!(state.prophecy_owner, (fighters == 2).then_some(seat));
        assert_eq!(game.agenda.has_law("prophecy"), fighters == 2);
    }
}

#[test]
fn star_forge_spends_a_strategy_token_without_reducing_fleet_supply() {
    use ti4_core::{
        game::Component,
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    game.players[seat].faction = "muaat".into();
    state.technology.factions.insert(seat, "muaat".into());
    let ship = state
        .units
        .values_mut()
        .find(|u| u.owner == seat && u.kind == Kind::Carrier)
        .unwrap();
    ship.kind = Kind::WarSun;
    let Location::Space(system) = ship.location else {
        panic!("Expected ship in space")
    };
    game.players[seat].strategic = 1;
    let fleet = state.production.fleet_supply[&seat];
    game.component(
        &mut state,
        &board,
        Component::StarForge {
            system,
            kind: Kind::Fighter,
        },
    )
    .unwrap();
    assert_eq!(game.players[seat].strategic, 0);
    assert_eq!(state.production.fleet_supply[&seat], fleet);
    assert!(game
        .component(
            &mut state,
            &board,
            Component::StarForge {
                system,
                kind: Kind::Destroyer
            }
        )
        .is_err());
}

#[test]
fn checks_and_balances_assigns_cards_to_other_players_until_their_limit() {
    use ti4_core::agenda::Law;
    let Some((_, _, mut game)) = setup() else {
        return;
    };
    common::finish_starting_secrets(&mut game);
    let card = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "checks")
        .unwrap()
        .clone();
    game.agenda.laws.push(Law {
        card,
        target: "for".into(),
    });
    let first = game.turns.active();
    assert!(!game.draft_recipients().contains(&first));
    assert!(game.pick_for(1, first).is_err());
    let recipient = (first + 2) % game.players.len();
    game.pick_for(1, recipient).unwrap();
    assert_eq!(game.turns.cards(recipient).unwrap(), &[1]);
    for card in 2..=6 {
        let choices = game.draft_recipients();
        assert!(choices
            .iter()
            .all(|&s| game.turns.cards(s).unwrap().len() < 2));
        game.pick(card).unwrap();
    }
    assert_eq!(game.turns.phase(), &Phase::Action);
    assert!((0..3).all(|s| game.turns.cards(s).unwrap().len() == 2));
}

#[test]
fn checks_and_balances_against_readies_only_selected_exhausted_planets() {
    use std::collections::BTreeSet;
    use ti4_core::resolution::{ResolutionChoice, ResolutionDecision};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let checks = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "checks")
        .unwrap()
        .clone();
    let second = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "economic_equality")
        .unwrap()
        .clone();
    game.agenda.deck = vec![second, checks];
    enter_agenda(&board, &mut state, &mut game);
    let first = game.agenda.current(game.speaker).unwrap();
    let planet = state
        .planet_owners
        .iter()
        .find_map(|(k, &s)| {
            (s == first && state.production.influence.get(k).copied().unwrap_or(0) > 0)
                .then(|| k.1.clone())
        })
        .unwrap();
    game.cast_vote(&mut state, &board, first, Some("against"), &[planet].into())
        .unwrap();
    let keys: Vec<_> = state.planet_owners.keys().take(5).cloned().collect();
    assert_eq!(keys.len(), 5);
    for (i, key) in keys.iter().enumerate() {
        state.planet_owners.insert(key.clone(), 0);
        if i < 4 {
            state.production.exhausted.insert((0, key.1.clone()));
        } else {
            state.production.exhausted.remove(&(0, key.1.clone()));
        }
    }
    while game
        .agenda
        .session
        .as_ref()
        .is_some_and(|s| s.tied.is_empty())
    {
        let seat = game.agenda.current(game.speaker).unwrap();
        game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
            .unwrap();
    }
    if game.agenda.session.is_some() {
        game.break_agenda_tie(&mut state, &board, game.speaker, "for")
            .unwrap();
    }
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::ReadyPlanet {
            seat: 0,
            remaining: 3
        })
    ));
    for key in keys.iter().take(3) {
        game.resolve_choice(
            &mut state,
            &board,
            0,
            ResolutionDecision::Planet(key.0, key.1.clone()),
        )
        .unwrap();
    }
    assert_eq!(game.turns.phase(), &Phase::Draft { cursor: 0 });
    assert!(state.production.exhausted.contains(&(0, keys[3].1.clone())));
    assert!(!state.production.exhausted.contains(&(0, keys[4].1.clone())));
}

#[test]
fn revolution_requires_a_ship_after_research_and_exhausts_planets_against() {
    use std::collections::BTreeSet;
    use ti4_core::{
        agenda::Law,
        game::{Card, Component},
        resolution::{ResolutionChoice, ResolutionDecision},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    let card = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "revolution")
        .unwrap()
        .clone();
    game.agenda.laws.push(Law {
        card: card.clone(),
        target: "for".into(),
    });
    let tech = state
        .technology
        .catalog
        .cards
        .keys()
        .find(|t| {
            state.technology.available(seat, t)
                && !state.technology.catalog.cards[*t].is_upgrade()
                && state.clone().research(seat, t, &[], false).is_ok()
        })
        .cloned();
    // Select on a clone so the real research is performed by the game command.
    let tech = tech.expect("An available technology");
    game.players[seat].actions.push(Card {
        alias: "focused".into(),
        name: "Focused Research".into(),
        text: String::new(),
        points: 0,
        phase: String::new(),
        source: "pok".into(),
    });
    state.production.trade_goods.insert(seat, 4);
    game.component(
        &mut state,
        &board,
        Component::FocusedResearch {
            card: "focused".into(),
            technology: tech,
            specialties: vec![],
            aida: false,
            xander: 0,
        },
    )
    .unwrap();
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::DestroyNonFighter { seat: s }) if *s == seat)
    );
    let ship = game.directive_nonfighter_targets(&state, seat)[0];
    game.resolve_choice(&mut state, &board, seat, ResolutionDecision::Unit(ship))
        .unwrap();
    assert!(!state.units.contains_key(&ship));

    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let second = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "economic_equality")
        .unwrap()
        .clone();
    game.agenda.deck = vec![second, card];
    enter_agenda(&board, &mut state, &mut game);
    let first = game.agenda.current(game.speaker).unwrap();
    let planet = state
        .planet_owners
        .iter()
        .find_map(|(k, &s)| {
            (s == first && state.production.influence.get(k).copied().unwrap_or(0) > 0)
                .then(|| k.1.clone())
        })
        .unwrap();
    game.cast_vote(&mut state, &board, first, Some("against"), &[planet].into())
        .unwrap();
    while game
        .agenda
        .session
        .as_ref()
        .is_some_and(|s| s.tied.is_empty())
    {
        let seat = game.agenda.current(game.speaker).unwrap();
        game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
            .unwrap();
    }
    if game.agenda.session.is_some() {
        game.break_agenda_tie(&mut state, &board, game.speaker, "for")
            .unwrap();
    }
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::ExhaustPlanet { seat: 0, .. })
    ));
    assert!(game.pick(1).is_err());
    while let Some(seat) = game.pending_resolution().map(|d| d.seat()) {
        let (h, p) = game.directive_exhaust_targets(&state, seat)[0].clone();
        game.resolve_choice(&mut state, &board, seat, ResolutionDecision::Planet(h, p))
            .unwrap();
    }
    assert!(game.pick(1).is_ok());
}

#[test]
fn agenda_migration_adds_missing_cards_once_and_preserves_existing_laws() {
    use ti4_core::agenda::Law;
    let Some((_, _, mut game)) = setup() else {
        return;
    };
    let resources = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../assets/source/asyncti4/src/main/resources");
    let index = game
        .agenda
        .deck
        .iter()
        .position(|c| c.alias == "revolution")
        .unwrap();
    game.agenda.deck.remove(index);
    let index = game
        .agenda
        .deck
        .iter()
        .position(|c| c.alias == "schematics")
        .unwrap();
    let card = game.agenda.deck.remove(index);
    game.agenda.laws.push(Law {
        card,
        target: "for".into(),
    });
    game.migrate_agendas(&resources).unwrap();
    assert_eq!(
        game.agenda
            .deck
            .iter()
            .filter(|c| c.alias == "revolution")
            .count(),
        1
    );
    assert!(!game.agenda.deck.iter().any(|c| c.alias == "schematics"));
    let order: Vec<_> = game.agenda.deck.iter().map(|c| c.alias.clone()).collect();
    game.migrate_agendas(&resources).unwrap();
    assert_eq!(
        order,
        game.agenda
            .deck
            .iter()
            .map(|c| c.alias.clone())
            .collect::<Vec<_>>()
    );
}

#[test]
fn homeland_defense_repeal_removes_excess_pds_by_planet() {
    use ti4_core::{
        agenda::Law,
        game::{Card, Component},
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let active = game.turns.active();
    let pds = state
        .units
        .values()
        .find(|u| u.kind == Kind::Pds)
        .unwrap()
        .clone();
    let Location::Planet { system, planet } = pds.location.clone() else {
        panic!("PDS location");
    };
    for id in 10000..10002 {
        let mut extra = pds.clone();
        extra.id = id;
        state.units.insert(id, extra);
    }
    let law = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "defense_act")
        .unwrap()
        .clone();
    game.agenda.laws.push(Law {
        card: law,
        target: "for".into(),
    });
    state.unlimited_pds = true;
    game.players[active].actions.push(Card {
        alias: "repeal".into(),
        name: "Repeal Law".into(),
        text: String::new(),
        points: 0,
        phase: String::new(),
        source: "base".into(),
    });
    game.component(
        &mut state,
        &board,
        Component::RepealLaw {
            card: "repeal".into(),
            law: "defense_act".into(),
        },
    )
    .unwrap();
    assert!(!state.unlimited_pds);
    let Some(ResolutionChoice::DestroyPds {
        seat,
        planet: target,
    }) = game.pending_resolution().cloned()
    else {
        panic!("Expected excess PDS");
    };
    assert_eq!(target, Some((system, planet)));
    assert!(!game.can_act(&state));
    assert!(game
        .resolve_choice(&mut state, &board, seat, ResolutionDecision::Unit(99999))
        .is_err());
    game.resolve_choice(&mut state, &board, seat, ResolutionDecision::Unit(10000))
        .unwrap();
    assert!(game.pending_resolution().is_none());
    assert!(!state.units.contains_key(&10000));
}

fn legacy_agenda(alias: &str) -> ti4_core::agenda::Card {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let base: Vec<ti4_core::agenda::Card> = serde_json::from_str(
        &std::fs::read_to_string(
            root.join("assets/source/asyncti4/src/main/resources/data/agendas/base.json"),
        )
        .unwrap(),
    )
    .unwrap();
    base.into_iter().find(|c| c.alias == alias).unwrap()
}

#[test]
fn starting_secret_choices_are_private_and_return_the_other_card_to_the_deck() {
    let Some((board, state, mut game)) = setup() else {
        return;
    };
    assert!(game.pick(1).is_err());
    let snapshot = ti4_core::save::encode(&board, &game, &state).unwrap();
    let (loaded, _) = ti4_core::save::decode(&board, &snapshot).unwrap();
    assert_eq!(
        loaded.starting_secret_choice().unwrap().1[0].alias,
        game.starting_secret_choice().unwrap().1[0].alias
    );
    let mut offered = std::collections::BTreeSet::new();
    let mut returned = Vec::new();
    while let Some((seat, cards)) = game.starting_secret_choice() {
        assert_eq!(cards.len(), 2);
        for card in cards {
            assert!(offered.insert(card.alias.clone()));
        }
        let chosen = cards[1].alias.clone();
        let rejected = cards[0].alias.clone();
        assert!(game
            .choose_starting_secret((seat + 1) % game.players.len(), &chosen)
            .is_err());
        assert!(game.choose_starting_secret(seat, "invalid").is_err());
        game.choose_starting_secret(seat, &chosen).unwrap();
        assert_eq!(game.players[seat].secrets[0].alias, chosen);
        returned.push(rejected);
    }
    let saved = serde_json::to_value(&game).unwrap();
    let deck = saved["secret_deck"].as_array().unwrap();
    for alias in returned {
        assert!(deck.iter().any(|card| card["alias"] == alias));
    }
    let snapshot = ti4_core::save::encode(&board, &game, &state).unwrap();
    let (mut loaded, _) = ti4_core::save::decode(&board, &snapshot).unwrap();
    assert!(loaded.starting_secret_choice().is_none());
    loaded.pick(1).unwrap();
}

#[test]
fn drawing_a_fourth_secret_requires_returning_an_unscored_objective() {
    use std::collections::BTreeSet;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let first = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "secret")
        .unwrap()
        .clone();
    let second = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "economic_equality")
        .unwrap()
        .clone();
    game.agenda.deck = vec![second, first];
    enter_agenda(&board, &mut state, &mut game);
    let mut extra = game.players[0].secrets[0].clone();
    for alias in ["test_one", "test_two"] {
        extra.alias = alias.into();
        game.players[0].secrets.push(extra.clone());
    }
    for _ in 0..game.players.len() {
        let seat = game.agenda.current(game.speaker).unwrap();
        game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
            .unwrap();
    }
    game.break_agenda_tie(&mut state, &board, game.speaker, "player:0")
        .unwrap();
    assert_eq!(game.pending_secret_discard(), Some(0));
    assert_eq!(game.players[0].secrets.len(), 4);
    let seat = game.agenda.current(game.speaker).unwrap();
    assert!(game
        .cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
        .is_err());
    assert!(game.discard_secret(1, "test_one").is_err());
    assert!(game.discard_secret(0, "invalid").is_err());
    let snapshot = ti4_core::save::encode(&board, &game, &state).unwrap();
    let (mut game, mut state) = ti4_core::save::decode(&board, &snapshot).unwrap();
    game.discard_secret(0, "test_one").unwrap();
    assert_eq!(game.players[0].secrets.len(), 3);
    assert!(game.pending_secret_discard().is_none());
    game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
        .unwrap();
}

#[test]
fn action_cards_are_drawn_before_the_hand_limit_discard() {
    use std::collections::BTreeSet;
    use ti4_core::game::Card;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let first = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "unconventional")
        .unwrap()
        .clone();
    let second = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "economic_equality")
        .unwrap()
        .clone();
    game.agenda.deck = vec![second, first];
    enter_agenda(&board, &mut state, &mut game);
    let voter = game.agenda.current(game.speaker).unwrap();
    game.players[voter].actions = (0..7)
        .map(|i| Card {
            alias: format!("test{i}"),
            name: format!("Test {i}"),
            text: String::new(),
            points: 0,
            phase: "Action".into(),
            source: "base".into(),
        })
        .collect();
    let planet = state
        .planet_owners
        .iter()
        .find(|(k, &s)| s == voter && state.production.influence.get(*k).copied().unwrap_or(0) > 0)
        .unwrap()
        .0
         .1
        .clone();
    game.cast_vote(&mut state, &board, voter, Some("for"), &[planet].into())
        .unwrap();
    for _ in 1..game.players.len() {
        let seat = game.agenda.current(game.speaker).unwrap();
        game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
            .unwrap();
    }
    assert_eq!(game.players[voter].actions.len(), 9);
    assert_eq!(game.pending_action_discard(), Some(voter));
    assert!(game
        .discard_action_card((voter + 1) % game.players.len(), 0)
        .is_err());
    assert!(game.discard_action_card(voter, 99).is_err());
    game.discard_action_card(voter, 0).unwrap();
    game.discard_action_card(voter, 0).unwrap();
    assert_eq!(game.players[voter].actions.len(), 7);
    assert!(game.pending_action_discard().is_none());
}

#[test]
fn yssaril_schemes_on_draw_and_ignores_sanctions_hand_limit() {
    use std::collections::BTreeSet;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let agenda = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "unconventional")
        .unwrap()
        .clone();
    let sanctions = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "sanctions")
        .unwrap()
        .clone();
    game.agenda.deck = vec![sanctions, agenda];
    enter_agenda(&board, &mut state, &mut game);
    let voter = game.agenda.current(game.speaker).unwrap();
    game.players[voter].faction = "yssaril".into();
    let before = game.players[voter].actions.len();
    let planet = state
        .planet_owners
        .iter()
        .find(|(k, &s)| s == voter && state.production.influence.get(*k).copied().unwrap_or(0) > 0)
        .unwrap()
        .0
         .1
        .clone();
    game.cast_vote(&mut state, &board, voter, Some("for"), &[planet].into())
        .unwrap();
    for _ in 1..game.players.len() {
        let seat = game.agenda.current(game.speaker).unwrap();
        game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
            .unwrap();
    }
    assert_eq!(game.players[voter].actions.len(), before + 3);
    assert_eq!(game.pending_action_discard(), Some(voter));
    game.discard_action_card(voter, 0).unwrap();
    assert_eq!(game.players[voter].actions.len(), before + 2);
    assert_eq!(game.pending_action_discard(), None);
    let first_seat = game.agenda.current(game.speaker).unwrap();
    game.cast_vote(&mut state, &board, first_seat, None, &BTreeSet::new())
        .unwrap();
    let seat = game.agenda.current(game.speaker).unwrap();
    let planet = state
        .planet_owners
        .iter()
        .find(|(k, &s)| s == seat && state.production.influence.get(*k).copied().unwrap_or(0) > 0)
        .unwrap()
        .0
         .1
        .clone();
    game.cast_vote(&mut state, &board, seat, Some("for"), &[planet].into())
        .unwrap();
    for _ in 2..game.players.len() {
        let seat = game.agenda.current(game.speaker).unwrap();
        game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
            .unwrap();
    }
    assert!(game.agenda.has_law("sanctions"));
    assert_eq!(game.action_hand_limit(voter), usize::MAX);
    assert_eq!(game.pending_action_discard(), None);
}

#[test]
fn stall_tactics_discards_a_card_and_can_deploy_a_mech() {
    use ti4_core::{
        game::{Card, Component},
        tactical::Kind,
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    game.players[seat].actions.push(Card {
        alias: "test".into(),
        name: "Test".into(),
        text: String::new(),
        points: 0,
        phase: "Action".into(),
        source: "base".into(),
    });
    game.players[seat].faction = "sol".into();
    let stall = || Component::StallTactics {
        card: "test".into(),
        deploy: None,
    };
    assert!(game.component(&mut state, &board, stall()).is_err());
    game.players[seat].faction = "yssaril".into();
    let ((system, planet), _) = state
        .planet_owners
        .iter()
        .find(|(_, &s)| s == seat)
        .unwrap();
    let target = (*system, planet.clone());
    assert!(game
        .component(
            &mut state,
            &board,
            Component::StallTactics {
                card: "test".into(),
                deploy: Some((target.0, "invalid".into())),
            }
        )
        .is_err());
    assert_eq!(game.players[seat].actions.len(), 1);
    let before = state
        .units
        .values()
        .filter(|u| u.owner == seat && u.kind == Kind::Mech)
        .count();
    game.component(
        &mut state,
        &board,
        Component::StallTactics {
            card: "test".into(),
            deploy: Some(target),
        },
    )
    .unwrap();
    assert!(game.players[seat].actions.is_empty());
    assert_eq!(
        state
            .units
            .values()
            .filter(|u| u.owner == seat && u.kind == Kind::Mech)
            .count(),
        before + 1
    );
    assert_eq!(game.turns.actions_taken(), 1);
}

#[test]
fn naaz_fabrication_exchanges_fragments_for_a_relic_or_command() {
    use ti4_core::{exploration::Card, game::Component};
    let Some((board, state, game)) = setup() else {
        return;
    };
    let mut game = game;
    draft(&mut game);
    let seat = game.turns.active();
    game.players[seat].faction = "naaz".into();
    let fragment = |id: &str, kind: &str| Card {
        id: id.into(),
        name: id.into(),
        trait_name: kind.into(),
        resolution: "Fragment".into(),
        text: String::new(),
    };
    game.exploration.fragments.insert(
        seat,
        vec![
            fragment("cf1", "CULTURAL"),
            fragment("cf2", "CULTURAL"),
            fragment("hf1", "HAZARDOUS"),
        ],
    );
    let mut token_game = game.clone();
    let mut token_state = state.clone();
    let before = token_game.players[seat].strategic;
    token_game
        .component(
            &mut token_state,
            &board,
            Component::Fabrication {
                fragments: vec![2],
                allocation: Allocation {
                    strategic: 1,
                    ..Allocation::default()
                },
            },
        )
        .unwrap();
    assert_eq!(token_game.players[seat].strategic, before + 1);
    assert_eq!(token_game.exploration.fragments[&seat].len(), 2);
    let mut state = state;
    assert!(game
        .component(
            &mut state,
            &board,
            Component::Fabrication {
                fragments: vec![0, 2],
                allocation: Allocation::default(),
            }
        )
        .is_err());
    assert_eq!(game.exploration.fragments[&seat].len(), 3);
    let before = game.players[seat].relics.len();
    game.component(
        &mut state,
        &board,
        Component::Fabrication {
            fragments: vec![0, 1],
            allocation: Allocation::default(),
        },
    )
    .unwrap();
    assert_eq!(game.players[seat].relics.len(), before + 1);
    assert_eq!(game.exploration.fragments[&seat].len(), 1);
}

#[test]
fn arborec_mitosis_precedes_status_scoring_and_can_deploy_a_mech() {
    use ti4_core::tactical::Kind;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    game.players[0].faction = "arborec".into();
    draft(&mut game);
    loop {
        let seat = game.turns.active();
        if let Some(card) = game
            .turns
            .cards(seat)
            .unwrap()
            .iter()
            .copied()
            .find(|&c| !game.turns.used(seat, c))
        {
            game.turns.use_strategy(card, false).unwrap();
        }
        game.end_turn(&mut state).unwrap();
        if game.turns.phase() == &Phase::Status {
            break;
        }
    }
    while game.action_secret_window().is_some() {
        game.decline_action_secret().unwrap();
    }
    assert_eq!(game.pending_mitosis(), Some(0));
    assert!(game.finish_status(&mut state).is_err());
    let (system, planet) = state
        .planet_owners
        .iter()
        .find(|(_, &s)| s == 0)
        .map(|(k, _)| k.clone())
        .unwrap();
    assert!(game
        .resolve_mitosis(&mut state, 1, system, &planet, Kind::Infantry)
        .is_err());
    let snapshot = ti4_core::save::encode(&board, &game, &state).unwrap();
    let (loaded, _) = ti4_core::save::decode(&board, &snapshot).unwrap();
    assert_eq!(loaded.pending_mitosis(), Some(0));
    let mut articles = state.clone();
    let mut restricted = game.clone();
    articles.articles_of_war = true;
    assert!(restricted
        .resolve_mitosis(&mut articles, 0, system, &planet, Kind::Mech)
        .is_err());
    restricted
        .resolve_mitosis(&mut articles, 0, system, &planet, Kind::Infantry)
        .unwrap();
    game.resolve_mitosis(&mut state, 0, system, &planet, Kind::Mech)
        .unwrap();
    assert_eq!(game.pending_mitosis(), None);
    assert!(state.units.values().any(|u| u.owner == 0
        && u.kind == Kind::Mech
        && u.location
            == ti4_core::tactical::Location::Planet {
                system,
                planet: planet.clone()
            }));
    game.finish_status(&mut state).unwrap();
}

#[test]
fn executive_sanctions_reduces_the_hand_limit_and_discards_randomly_against() {
    use std::collections::BTreeSet;
    use ti4_core::game::Card;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let first = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "sanctions")
        .unwrap()
        .clone();
    let second = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "economic_equality")
        .unwrap()
        .clone();
    game.agenda.deck = vec![second, first];
    enter_agenda(&board, &mut state, &mut game);
    for player in &mut game.players {
        player.actions = (0..5)
            .map(|i| Card {
                alias: format!("test{i}"),
                name: format!("Test {i}"),
                text: String::new(),
                points: 0,
                phase: "Action".into(),
                source: "base".into(),
            })
            .collect();
    }
    for outcome in ["for", "against"] {
        let mut game = game.clone();
        let mut state = state.clone();
        let voter = game.agenda.current(game.speaker).unwrap();
        let planet = state
            .planet_owners
            .iter()
            .find(|(k, &s)| {
                s == voter && state.production.influence.get(*k).copied().unwrap_or(0) > 0
            })
            .unwrap()
            .0
             .1
            .clone();
        game.cast_vote(&mut state, &board, voter, Some(outcome), &[planet].into())
            .unwrap();
        for _ in 1..game.players.len() {
            let seat = game.agenda.current(game.speaker).unwrap();
            game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
                .unwrap();
        }
        if outcome == "for" {
            assert!(game.agenda.has_law("sanctions"));
            for seat in 0..game.players.len() {
                assert_eq!(game.action_hand_limit(seat), 3);
                assert_eq!(game.pending_action_discard(), Some(seat));
                game.discard_action_card(seat, 0).unwrap();
                game.discard_action_card(seat, 0).unwrap();
                assert_eq!(game.players[seat].actions.len(), 3);
            }
        } else {
            assert!(!game.agenda.has_law("sanctions"));
            assert!(game.players.iter().all(|p| p.actions.len() == 4));
        }
        assert!(game.pending_action_discard().is_none());
    }
}

#[test]
fn last_player_to_pass_can_score_prove_endurance() {
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    for player in &mut game.players {
        player.secrets.push(ti4_core::game::Card {
            alias: "pe".into(),
            name: "Prove Endurance".into(),
            text: String::new(),
            points: 1,
            phase: "Action".into(),
            source: "pok".into(),
        });
    }
    let last = loop {
        let seat = game.turns.active();
        let unused = game
            .turns
            .cards(seat)
            .unwrap()
            .iter()
            .copied()
            .find(|&c| !game.turns.used(seat, c));
        if let Some(card) = unused {
            game.turns.use_strategy(card, false).unwrap();
        }
        game.end_turn(&mut state).unwrap();
        if game.turns.phase() == &Phase::Status {
            break seat;
        }
    };
    let (owner, aliases) = game.action_secret_window().unwrap();
    assert_eq!(owner, last);
    assert_eq!(aliases, &["pe".to_string()]);
    assert!(game
        .score_action_secret(&mut state, &board, (last + 1) % 3, "pe")
        .is_err());
    game.score_action_secret(&mut state, &board, last, "pe")
        .unwrap();
    assert_eq!(game.players[last].points, 1);
    assert!(game.action_secret_window().is_none());
}

#[test]
fn strategy_resolution_is_atomic_and_rotates_secondary_offers() {
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    game.start_strategy(&state, 1).unwrap();
    let bad = Choice::Leadership {
        extra: 0,
        payment: Default::default(),
        allocation: Allocation::default(),
    };
    assert!(game.resolve(&mut state, bad, &board).is_err());
    assert_eq!(game.strategy.as_ref().unwrap().actor, 0);
    let good = Choice::Leadership {
        extra: 0,
        payment: Default::default(),
        allocation: Allocation {
            tactical: 3,
            ..Default::default()
        },
    };
    game.resolve(&mut state, good, &board).unwrap();
    assert_eq!(state.reserves[&0], 6);
    assert_eq!(game.strategy.as_ref().unwrap().actor, 1);
    game.decline().unwrap();
    game.decline().unwrap();
    game.end_turn(&mut state).unwrap();
    assert_eq!(game.turns.active(), 1);
}

#[test]
fn status_and_public_scoring_validate_payments() {
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    // Exercise the scheduler through a complete round.
    loop {
        let seat = game.turns.active();
        let unused = game
            .turns
            .cards(seat)
            .unwrap()
            .iter()
            .copied()
            .find(|&c| !game.turns.used(seat, c));
        if let Some(card) = unused {
            game.turns.use_strategy(card, false).unwrap();
        }
        game.end_turn(&mut state).unwrap();
        if game.turns.phase() == &Phase::Status {
            break;
        }
    }
    game.public.push(ti4_core::game::Card {
        alias: "trade_routes".into(),
        name: "Trade Routes".into(),
        text: String::new(),
        points: 1,
        phase: "Status".into(),
        source: "base".into(),
    });
    assert!(game
        .score_public(
            &mut state,
            &board,
            0,
            "trade_routes",
            &ScorePayment::default()
        )
        .is_err());
    state.production.trade_goods.insert(0, 5);
    let payment = ScorePayment {
        goods: 5,
        ..Default::default()
    };
    game.score_public(&mut state, &board, 0, "trade_routes", &payment)
        .unwrap();
    assert_eq!(game.players[0].points, 1);
    assert_eq!(state.production.trade_goods[&0], 0);
    assert!(game
        .score_public(&mut state, &board, 0, "trade_routes", &payment)
        .is_err());
    game.finish_status(&mut state).unwrap();
    while let Some((seat, count)) = game.pending_allocation() {
        game.allocate_status(
            &mut state,
            seat,
            Allocation {
                tactical: count,
                ..Default::default()
            },
        )
        .unwrap();
    }
    game.next_round(&board, &mut state).unwrap();
    assert!(matches!(game.turns.phase(), Phase::Draft { .. }));
    assert_eq!(game.turns.round(), 2);
}

#[test]
fn objective_requirements_use_board_state() {
    let Some((board, mut state, _)) = setup() else {
        return;
    };
    let mut flagship = state.units.values().find(|u| u.owner == 0).unwrap().clone();
    flagship.kind = ti4_core::tactical::Kind::Flagship;
    state.units.insert(9999, flagship);
    assert!(objectives::requirement("engineer_marvel", &state, &board, 0).is_some());
    assert!(objectives::requirement("subdue", &state, &board, 0).is_none());
    assert_eq!(
        objectives::requirement("monument", &state, &board, 0)
            .unwrap()
            .resources,
        8
    );
}

#[test]
fn four_player_faction_combinations_complete_full_matches() {
    use ti4_core::{
        catalog::{load_faction_setup, load_tactical},
        simulation::run_match,
    };
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_owned();
    let resources = root.join("assets/source/asyncti4/src/main/resources");
    if !resources.exists() {
        return;
    }
    let map = std::fs::read_to_string(root.join("maps/four_player.json")).unwrap();
    let factions = load_faction_setup(&resources).unwrap();
    for (aliases, seed) in [
        (["hacan", "sol", "jolnar", "letnev"], 7),
        (["keleresm", "saar", "nekro", "titans"], 23),
    ] {
        let picks: Vec<_> = aliases
            .iter()
            .map(|a| factions.iter().find(|f| f.alias == *a).unwrap().clone())
            .collect();
        let board = Board::from_json(&map)
            .unwrap()
            .with_factions(&picks)
            .unwrap();
        let mut state = load_tactical(&board, &resources).unwrap();
        let mut game = Game::new(
            load_players(&board, &resources).unwrap(),
            0,
            Decks::load(&resources).unwrap(),
            seed,
        )
        .unwrap();
        let report = run_match(&board, &mut state, &mut game, seed, 15000, 50).unwrap();
        assert!(report.points[report.winner] >= 10);
    }
}

#[test]
fn computer_players_complete_a_game() {
    let Some((board, initial_state, _)) = setup() else {
        return;
    };
    let resources = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("assets/source/asyncti4/src/main/resources");
    for seed in [42, 99, 2026] {
        let mut state = initial_state.clone();
        let mut game = Game::new(
            load_players(&board, &resources).unwrap(),
            0,
            Decks::load(&resources).unwrap(),
            seed,
        )
        .unwrap();
        let mut bot = ti4_core::bot::Bot::default();
        for _ in 0..15000 {
            if game.winner.is_some() {
                break;
            }
            assert!(
                game.turns.round() < 50,
                "No winner by round 50 for seed {seed}"
            );
            if !bot.step(&mut game, &mut state, &board, usize::MAX).unwrap() {
                if game.winner.is_some() {
                    break;
                }
                assert_eq!(game.turns.phase(), &Phase::Status);
                if !game.status_started() {
                    game.finish_status(&mut state).unwrap();
                } else if game.pending_allocation().is_none() {
                    game.next_round(&board, &mut state).unwrap();
                } else {
                    panic!("Bot failed to allocate commands");
                }
            }
        }
        assert!(
            game.winner.is_some(),
            "Computer players stalled for seed {seed} in round {}",
            game.turns.round()
        );
    }
}

#[test]
fn production_technologies_place_units_and_exhaust_only_when_used() {
    use ti4_core::{
        production::Order,
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    let system = state
        .units
        .values()
        .find_map(|u| match u.location {
            Location::Planet { system, .. } if u.owner == seat && u.kind == Kind::SpaceDock => {
                Some(system)
            }
            _ => None,
        })
        .unwrap();
    state
        .technology
        .owned
        .entry(seat)
        .or_default()
        .extend(["sar".into(), "yso".into()]);
    state.production.trade_goods.insert(seat, 5);
    let activation = game.activate(&mut state, &board, system).unwrap();
    let order = Order {
        units: [(Kind::Fighter, 2)].into(),
        trade_goods: 1,
        ..Default::default()
    };
    game.produce_tactical(&mut state, &activation, &order, None)
        .unwrap();
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::SelfAssembly { .. })
    ));
    let (planet, source) = game
        .self_assembly_targets(&state, seat, system)
        .into_iter()
        .next()
        .unwrap();
    game.resolve_choice(
        &mut state,
        &board,
        seat,
        ResolutionDecision::SelfAssembly(system, planet, source),
    )
    .unwrap();
    assert!(state.technology.exhausted.contains(&(seat, "sar".into())));
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::YinSpinner { remaining: 2, .. })
    ));
    let (h, p) = state
        .planet_owners
        .iter()
        .find_map(|((h, p), &s)| (s == seat).then(|| (*h, p.clone())))
        .unwrap();
    game.resolve_choice(
        &mut state,
        &board,
        seat,
        ResolutionDecision::Planet(h, p.clone()),
    )
    .unwrap();
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::YinSpinner { remaining: 1, .. })
    ));
    game.resolve_choice(&mut state, &board, seat, ResolutionDecision::Planet(h, p))
        .unwrap();
    game.finish_tactical(&mut state, activation).unwrap();
}

#[test]
fn self_assembly_rewards_destroyed_mechs_once() {
    use ti4_core::{
        combat::Battle,
        tactical::{Kind, Location},
    };
    let Some((_board, mut state, mut game)) = setup() else {
        return;
    };
    let h = state.planet_owners.keys().next().unwrap().0;
    let mut infantry = state
        .units
        .values()
        .find(|u| u.kind == Kind::Infantry)
        .unwrap()
        .clone();
    let mut mech = infantry.clone();
    mech.kind = Kind::Mech;
    mech.id = 99000;
    mech.owner = 0;
    mech.location = Location::Planet {
        system: h,
        planet: "test".into(),
    };
    infantry.id = 99001;
    infantry.owner = 1;
    infantry.location = mech.location.clone();
    state.units.insert(mech.id, mech);
    state.units.insert(infantry.id, infantry);
    state
        .technology
        .owned
        .entry(0)
        .or_default()
        .insert("sar".into());
    for p in &mut game.players {
        p.faction = "sol".into();
    }
    let mut battle = Battle::ground(&state, h, "test", 1).unwrap().unwrap();
    battle.roll([&[10], &[1]], [0, 0]).unwrap();
    battle.assign_hit(1, 99000, false).unwrap();
    let before = state.production.trade_goods.get(&0).copied().unwrap_or(0);
    game.collect_yin_agent(&mut state, &mut battle);
    game.collect_yin_agent(&mut state, &mut battle);
    assert_eq!(state.production.trade_goods[&0], before + 1);
}

#[test]
fn psychoarchaeology_exhausts_specialties_without_consuming_an_action() {
    let Some((_board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    let key = state
        .planet_owners
        .iter()
        .find_map(|(key, &owner)| (owner == seat).then(|| key.clone()))
        .unwrap();
    state
        .technology
        .specialties
        .insert(key.clone(), vec!["B".into()]);
    state
        .technology
        .owned
        .entry(seat)
        .or_default()
        .insert("pa".into());
    let goods = state
        .production
        .trade_goods
        .get(&seat)
        .copied()
        .unwrap_or(0);
    game.use_psychoarchaeology(&mut state, seat, key.clone())
        .unwrap();
    assert_eq!(state.production.trade_goods[&seat], goods + 1);
    assert_eq!(game.turns.actions_taken(), 0);
    assert!(game.use_psychoarchaeology(&mut state, seat, key).is_err());
}

#[test]
fn bio_stims_readies_another_technology_or_a_specialty_planet() {
    use ti4_core::resolution::{ResolutionChoice, ResolutionDecision};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    let key = state
        .planet_owners
        .iter()
        .find_map(|(key, &owner)| (owner == seat).then(|| key.clone()))
        .unwrap();
    state
        .technology
        .specialties
        .insert(key.clone(), vec!["B".into()]);
    state
        .technology
        .owned
        .entry(seat)
        .or_default()
        .extend(["bs".into(), "aida".into()]);
    state.technology.exhausted.insert((seat, "aida".into()));
    state.production.exhausted.insert((seat, key.1.clone()));
    game.turns.complete_action(false).unwrap();
    game.end_turn(&mut state).unwrap();
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::BioStims { .. })
    ));
    let (mut other_game, mut other_state) = (game.clone(), state.clone());
    assert!(game
        .resolve_choice(
            &mut state,
            &board,
            seat,
            ResolutionDecision::Grant("bs".into())
        )
        .is_err());
    game.resolve_choice(
        &mut state,
        &board,
        seat,
        ResolutionDecision::Planet(key.0, key.1.clone()),
    )
    .unwrap();
    assert!(!state.production.exhausted.contains(&(seat, key.1)));
    assert!(state.technology.exhausted.contains(&(seat, "bs".into())));
    other_game
        .resolve_choice(
            &mut other_state,
            &board,
            seat,
            ResolutionDecision::Grant("aida".into()),
        )
        .unwrap();
    assert!(!other_state
        .technology
        .exhausted
        .contains(&(seat, "aida".into())));
}

#[test]
fn scanlink_uses_units_present_before_movement() {
    use ti4_core::{
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    let (system, planet) = state
        .planet_info
        .iter()
        .find_map(|((h, p), info)| info.trait_name.as_ref().map(|_| (*h, p.clone())))
        .unwrap();
    let mut infantry = state
        .units
        .values()
        .find(|u| u.kind == Kind::Infantry)
        .unwrap()
        .clone();
    infantry.id = 99000;
    infantry.owner = seat;
    infantry.location = Location::Planet {
        system,
        planet: planet.clone(),
    };
    state.units.insert(infantry.id, infantry);
    state
        .technology
        .owned
        .entry(seat)
        .or_default()
        .insert("sdn".into());
    let activation = game.activate(&mut state, &board, system).unwrap();
    assert!(!activation.can_cancel());
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::Scanlink { .. })
    ));
    assert!(game
        .resolve_choice(
            &mut state,
            &board,
            seat,
            ResolutionDecision::Planet(system, "invalid".into())
        )
        .is_err());
    game.resolve_choice(
        &mut state,
        &board,
        seat,
        ResolutionDecision::Planet(system, planet),
    )
    .unwrap();
    assert!(!game.exploration.pending.is_empty() || !game.exploration.trait_choices.is_empty());
}

#[test]
fn pre_fab_readies_only_the_explored_planet() {
    use ti4_core::exploration::{Card, Offer};
    let Some((_board, mut state, mut game)) = setup() else {
        return;
    };
    let (&(system, ref planet), &seat) = state.planet_owners.iter().next().unwrap();
    let planet = planet.clone();
    state
        .technology
        .owned
        .entry(seat)
        .or_default()
        .insert("pfa".into());
    state.production.exhausted.insert((seat, planet.clone()));
    state.production.exhausted.insert((seat, "other".into()));
    game.exploration.pending.push_back(Offer {
        seat,
        system,
        planet: Some(planet.clone()),
        card: Card {
            id: "test".into(),
            name: "Test".into(),
            trait_name: "Cultural".into(),
            resolution: "Discard".into(),
            text: String::new(),
        },
    });
    game.resolve_exploration(&mut state, None).unwrap();
    assert!(!state.production.exhausted.contains(&(seat, planet)));
    assert!(state.production.exhausted.contains(&(seat, "other".into())));
}

#[test]
fn exploration_choices_are_atomic_and_attachments_update_values() {
    use ti4_core::exploration::{Card, Offer};
    let Some((_board, mut state, mut game)) = setup() else {
        return;
    };
    let (&(system, ref planet), &seat) = state.planet_owners.iter().next().unwrap();
    let key = (system, planet.clone());
    let before = state.production.resources[&key];
    game.exploration.pending.push_back(Offer {
        seat,
        system,
        planet: Some(planet.clone()),
        card: Card {
            id: "ds".into(),
            name: "Dyson Sphere".into(),
            trait_name: "Cultural".into(),
            resolution: "Attach".into(),
            text: String::new(),
        },
    });
    assert!(game
        .resolve_exploration(&mut state, Some("invalid"))
        .is_err());
    assert_eq!(state.production.resources[&key], before);
    assert_eq!(game.exploration.pending.len(), 1);
    game.resolve_exploration(&mut state, None).unwrap();
    assert_eq!(state.production.resources[&key], before + 2);
    assert_eq!(state.planet_info[&key].attachments, 1);
    assert!(game.exploration.pending.is_empty());
}

#[test]
fn transactions_convert_commodities_and_validate_before_transfer() {
    use ti4_core::game::TradeOffer;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let active = game.turns.active();
    let partner = (active + 1) % game.players.len();
    game.players[partner].faction = "hacan".into();
    game.players[partner].commodities = 2;
    state.production.trade_goods.insert(active, 3);
    let invalid = TradeOffer {
        partner,
        give_goods: 4,
        take_commodities: 2,
        ..Default::default()
    };
    assert!(game.trade(&mut state, &board, invalid).is_err());
    assert_eq!(state.production.trade_goods[&active], 3);
    assert_eq!(game.players[partner].commodities, 2);
    let offer = TradeOffer {
        partner,
        give_goods: 1,
        take_commodities: 2,
        ..Default::default()
    };
    game.trade(&mut state, &board, offer.clone()).unwrap();
    assert_eq!(state.production.trade_goods[&active], 4);
    assert_eq!(state.production.trade_goods[&partner], 1);
    assert_eq!(game.players[partner].commodities, 0);
    assert!(!game.can_trade(&state, &board, partner));
    assert!(game.trade(&mut state, &board, offer).is_err());
}

#[test]
fn agenda_transactions_allow_non_neighbors_once_per_pair_and_agenda() {
    use ti4_core::game::TradeOffer;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    enter_agenda(&board, &mut state, &mut game);
    for player in &mut game.players {
        player.faction = "sol".into();
        player.actions.clear();
    }
    let (a, b) = (0, 1);
    state.production.trade_goods.insert(a, 3);
    let offer = TradeOffer {
        initiator: Some(a),
        partner: b,
        give_goods: 1,
        ..Default::default()
    };
    assert!(game.can_trade_as(&state, &board, a, b));
    game.trade(&mut state, &board, offer).unwrap();
    assert!(!game.can_trade_as(&state, &board, b, a));
    let snapshot = ti4_core::save::encode(&board, &game, &state).unwrap();
    let (game, state) = ti4_core::save::decode(&board, &snapshot).unwrap();
    assert!(!game.can_trade_as(&state, &board, a, b));
    assert!(game.can_trade_as(&state, &board, a, 2));
}

#[test]
fn transactions_exchange_relic_fragments_atomically() {
    use ti4_core::{exploration::Card, game::TradeOffer};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let active = game.turns.active();
    let partner = (active + 1) % game.players.len();
    game.players[partner].faction = "hacan".into();
    let fragment = |name: &str| Card {
        id: name.into(),
        name: name.into(),
        trait_name: name.into(),
        resolution: "fragment".into(),
        text: String::new(),
    };
    game.exploration
        .fragments
        .insert(active, vec![fragment("cultural"), fragment("industrial")]);
    game.exploration
        .fragments
        .insert(partner, vec![fragment("hazardous")]);
    let mut offer = TradeOffer {
        partner,
        give_fragments: [1].into(),
        take_fragments: [0].into(),
        ..Default::default()
    };
    offer.give_fragments.insert(2);
    assert!(game.trade(&mut state, &board, offer.clone()).is_err());
    assert_eq!(game.exploration.fragments[&active].len(), 2);
    offer.give_fragments.remove(&2);
    game.trade(&mut state, &board, offer).unwrap();
    assert_eq!(game.exploration.fragments[&active][0].name, "cultural");
    assert_eq!(game.exploration.fragments[&active][1].name, "hazardous");
    assert_eq!(game.exploration.fragments[&partner][0].name, "industrial");
}

#[test]
fn support_for_the_throne_enters_play_and_returns_on_activation() {
    use ti4_core::{game::TradeOffer, tactical::Location};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let active = game.turns.active();
    let owner = (active + 1) % game.players.len();
    game.players[active].faction = "hacan".into();
    let index = game.notes.iter().position(|n| n.owner == owner).unwrap();
    let offer = TradeOffer {
        partner: owner,
        take_notes: [index].into(),
        ..Default::default()
    };
    let mut invalid = offer.clone();
    invalid.give_notes.insert(index);
    assert!(game.trade(&mut state, &board, invalid).is_err());
    assert_eq!(game.players[active].points, 0);
    game.trade(&mut state, &board, offer).unwrap();
    assert!(game.notes[index].in_play);
    assert_eq!(game.notes[index].holder, active);
    assert_eq!(game.players[active].points, 1);
    let snapshot = ti4_core::save::encode(&board, &game, &state).unwrap();
    let (mut game, mut state) = ti4_core::save::decode(&board, &snapshot).unwrap();
    let system = state
        .units
        .values()
        .find_map(|u| match u.location {
            Location::Space(h) | Location::Planet { system: h, .. } if u.owner == owner => Some(h),
            _ => None,
        })
        .unwrap();
    let activation = game.activate(&mut state, &board, system).unwrap();
    game.finish_tactical(&mut state, activation).unwrap();
    assert!(!game.notes[index].in_play);
    assert_eq!(game.notes[index].holder, owner);
    assert_eq!(game.players[active].points, 0);
}

#[test]
fn support_can_win_the_game_on_receipt() {
    use ti4_core::game::TradeOffer;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let active = game.turns.active();
    let owner = (active + 1) % game.players.len();
    game.players[active].faction = "hacan".into();
    game.players[active].points = 9;
    let index = game.notes.iter().position(|n| n.owner == owner).unwrap();
    game.trade(
        &mut state,
        &board,
        TradeOffer {
            partner: owner,
            take_notes: [index].into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(game.winner, Some(active));
}

#[test]
fn alliance_grants_only_an_unlocked_commander_and_returns_on_activation() {
    use ti4_core::{game::TradeOffer, promissory::Kind, tactical::Location};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let active = game.turns.active();
    let owner = (active + 1) % game.players.len();
    game.players[active].faction = "sol".into();
    game.players[owner].faction = "hacan".into();
    let index = game
        .notes
        .iter()
        .position(|n| n.owner == owner && n.kind == Kind::Alliance)
        .unwrap();
    game.trade(
        &mut state,
        &board,
        TradeOffer {
            partner: owner,
            take_notes: [index].into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(game.notes[index].in_play);
    assert!(!game.can_use_commander(&state, active, "hacan"));
    state.production.trade_goods.insert(owner, 10);
    assert!(game.can_use_commander(&state, active, "hacan"));
    let system = state
        .units
        .values()
        .find_map(|u| match u.location {
            Location::Space(h) | Location::Planet { system: h, .. } if u.owner == owner => Some(h),
            _ => None,
        })
        .unwrap();
    let activation = game.activate(&mut state, &board, system).unwrap();
    game.finish_tactical(&mut state, activation).unwrap();
    assert_eq!(game.notes[index].holder, owner);
    assert!(!game.notes[index].in_play);
    assert!(!game.can_use_commander(&state, active, "hacan"));
}

#[test]
fn trade_agreement_triggers_on_replenishment_and_can_be_declined() {
    use ti4_core::{game::TradeOffer, promissory::Kind};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let holder = game.turns.active();
    let owner = (holder + 1) % game.players.len();
    game.players[holder].faction = "hacan".into();
    let index = game
        .notes
        .iter()
        .position(|n| n.owner == owner && n.kind == Kind::TradeAgreement)
        .unwrap();
    game.trade(
        &mut state,
        &board,
        TradeOffer {
            partner: owner,
            take_notes: [index].into(),
            ..Default::default()
        },
    )
    .unwrap();
    game.use_hacan_agent(&state, holder, Some(owner)).unwrap();
    assert_eq!(game.pending_trade_agreement(), Some((index, holder, owner)));
    assert!(!game.can_act(&state));
    assert!(game
        .resolve_trade_agreement(&mut state, owner, true)
        .is_err());
    let mut declined = game.clone();
    declined
        .resolve_trade_agreement(&mut state.clone(), holder, false)
        .unwrap();
    assert_eq!(declined.notes[index].holder, holder);
    let before = state
        .production
        .trade_goods
        .get(&holder)
        .copied()
        .unwrap_or(0);
    let commodities = game.players[owner].commodity_limit;
    game.resolve_trade_agreement(&mut state, holder, true)
        .unwrap();
    assert_eq!(game.players[owner].commodities, 0);
    assert_eq!(
        state.production.trade_goods[&holder],
        before + u16::from(commodities)
    );
    assert_eq!(game.notes[index].holder, owner);
    assert!(game.pending_trade_agreement().is_none());
}

#[test]
fn ceasefire_blocks_movement_and_returns_to_its_owner() {
    use ti4_core::{game::TradeOffer, promissory::Kind, tactical::Location};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let owner = game.turns.active();
    let holder = (owner + 1) % game.players.len();
    game.players[owner].faction = "hacan".into();
    let index = game
        .notes
        .iter()
        .position(|n| n.owner == owner && n.kind == Kind::Ceasefire)
        .unwrap();
    game.trade(
        &mut state,
        &board,
        TradeOffer {
            partner: holder,
            give_notes: [index].into(),
            ..Default::default()
        },
    )
    .unwrap();
    let system = state
        .units
        .values()
        .find_map(|u| match u.location {
            Location::Space(h) | Location::Planet { system: h, .. } if u.owner == holder => Some(h),
            _ => None,
        })
        .unwrap();
    let ship = state
        .units
        .values()
        .find(|u| u.owner == owner && u.kind.is_ship())
        .unwrap()
        .id;
    let mut activation = game.activate(&mut state, &board, system).unwrap();
    assert_eq!(game.ceasefire_window(&activation), Some((index, holder)));
    assert!(game.play_ceasefire(&mut activation, owner).is_err());
    game.play_ceasefire(&mut activation, holder).unwrap();
    assert!(game.ceasefire_window(&activation).is_none());
    let abilities = state.technology.movement(owner);
    assert!(state
        .move_ship(&board, &mut activation, ship, &[], &abilities, false)
        .is_err());
    game.finish_tactical(&mut state, activation).unwrap();
    assert_eq!(game.notes[index].holder, owner);
}

#[test]
fn political_secret_blocks_the_owner_until_the_agenda_resolves() {
    use std::collections::BTreeSet;
    use ti4_core::promissory::Kind;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let owner = 0;
    let holder = 1;
    let index = game
        .notes
        .iter()
        .position(|n| n.owner == owner && n.kind == Kind::PoliticalSecret)
        .unwrap();
    game.notes[index].holder = holder;
    let card = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "economic_equality")
        .unwrap()
        .clone();
    game.agenda.deck.push(card);
    enter_agenda(&board, &mut state, &mut game);
    assert_eq!(
        game.pending_political_secret(),
        Some((index, holder, owner))
    );
    let voter = game.agenda.current(game.speaker).unwrap();
    assert!(game
        .cast_vote(&mut state, &board, voter, None, &BTreeSet::new())
        .is_err());
    assert!(game.resolve_political_secret(owner, true).is_err());
    game.resolve_political_secret(holder, true).unwrap();
    assert!(!game.can_play_actions(owner));
    assert!(!game.can_use_faction_ability(owner));
    assert!(game.can_play_actions(holder));
    for _ in 0..game.players.len() {
        let seat = game.agenda.current(game.speaker).unwrap();
        if seat == owner {
            assert!(game
                .cast_vote(&mut state, &board, seat, Some("for"), &BTreeSet::new())
                .is_err());
        }
        game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
            .unwrap();
    }
    game.break_agenda_tie(&mut state, &board, game.speaker, "for")
        .unwrap();
    assert!(game.can_play_actions(owner));
    assert!(!game.notes[index].in_play);
    assert_eq!(game.notes[index].holder, owner);
}

#[test]
fn trade_convoys_is_a_component_action_and_allows_non_neighbor_transactions() {
    use ti4_core::{game::TradeOffer, promissory::Kind, tactical::Location};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let holder = game.turns.active();
    let owner = (holder + 1) % game.players.len();
    let other = (holder + 2) % game.players.len();
    game.players[owner].faction = "hacan".into();
    game.players[holder].faction = "sol".into();
    game.players[other].faction = "jolnar".into();
    let index = game.notes.len();
    game.notes.push(ti4_core::promissory::Note {
        kind: Kind::TradeConvoys,
        owner,
        holder: owner,
        in_play: false,
        attached_planet: None,
    });
    assert!(!game.can_play_trade_convoys(&state, index));
    game.trade(
        &mut state,
        &board,
        TradeOffer {
            partner: owner,
            take_notes: [index].into(),
            ..Default::default()
        },
    )
    .unwrap();
    game.play_trade_convoys(&state, index).unwrap();
    assert!(game.has_trade_convoys(holder));
    assert!(game.can_trade(&state, &board, other));
    state
        .technology
        .owned
        .entry(holder)
        .or_default()
        .insert("fl".into());
    let target = state
        .units
        .values()
        .find_map(|u| match u.location {
            Location::Space(h) | Location::Planet { system: h, .. } if u.owner == owner => Some(h),
            _ => None,
        })
        .unwrap();
    let a = game.activate(&mut state, &board, target).unwrap();
    game.finish_tactical(&mut state, a).unwrap();
    assert!(!game.has_trade_convoys(holder));
    assert_eq!(game.notes[index].holder, owner);
}

#[test]
fn terraform_attaches_to_a_non_home_planet_and_stays_in_play() {
    use ti4_core::promissory::Kind;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let holder = game.turns.active();
    let owner = (holder + 1) % game.players.len();
    let index = game.notes.len();
    game.notes.push(ti4_core::promissory::Note {
        kind: Kind::Terraform,
        owner,
        holder: owner,
        in_play: false,
        attached_planet: None,
    });
    game.notes[index].holder = holder;
    let target = state
        .planets
        .iter()
        .find_map(|(&h, planets)| {
            if board.get(h).is_none_or(|t| t.faction.is_some()) {
                return None;
            }
            planets
                .iter()
                .find(|p| p.as_str() != "mr")
                .map(|p| (h, p.clone()))
        })
        .unwrap();
    state.planet_owners.insert(target.clone(), holder);
    let resources = state.production.resources[&target];
    let influence = state.production.influence[&target];
    assert!(game
        .terraform_targets(&state, &board, index)
        .contains(&target));
    let home = state
        .planet_owners
        .iter()
        .find(|(key, &seat)| {
            seat == holder && board.get(key.0).is_some_and(|t| t.faction.is_some())
        })
        .unwrap()
        .0
        .clone();
    assert!(game
        .play_terraform(&mut state, &board, index, home)
        .is_err());
    game.play_terraform(&mut state, &board, index, target.clone())
        .unwrap();
    assert_eq!(state.production.resources[&target], resources + 1);
    assert_eq!(state.production.influence[&target], influence + 1);
    assert_eq!(
        state.planet_info[&target].trait_name.as_deref(),
        Some("CULTURAL, HAZARDOUS, INDUSTRIAL")
    );
    assert_eq!(game.notes[index].attached_planet, Some(target));
    assert!(game.notes[index].in_play);
    let snapshot = ti4_core::save::encode(&board, &game, &state).unwrap();
    let (loaded, _) = ti4_core::save::decode(&board, &snapshot).unwrap();
    assert_eq!(
        loaded.notes[index].attached_planet,
        game.notes[index].attached_planet
    );
}

#[test]
fn saar_scavenge_triggers_on_enemy_control_without_exploring() {
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    let enemy = (seat + 1) % game.players.len();
    game.players[seat].faction = "saar".into();
    let key = state
        .planets
        .iter()
        .filter(|(h, _)| board.get(**h).is_some_and(|t| t.faction.is_none()))
        .flat_map(|(&h, ps)| ps.iter().map(move |p| (h, p.clone())))
        .find(|k| !state.planet_owners.contains_key(k) && k.1 != "mr")
        .unwrap();
    state.planet_owners.insert(key.clone(), enemy);
    let before = state
        .production
        .trade_goods
        .get(&seat)
        .copied()
        .unwrap_or(0);
    let activation = game.activate(&mut state, &board, key.0).unwrap();
    state.planet_owners.insert(key, seat);
    game.finish_tactical(&mut state, activation).unwrap();
    assert_eq!(state.production.trade_goods[&seat], before + 1);
    assert!(game.exploration.pending.is_empty());
}

#[test]
fn pillage_reacts_to_transactions_and_respects_promise_of_protection() {
    use ti4_core::{
        game::TradeOffer,
        promissory::{Kind, Note},
        tactical::Location,
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let victim = game.turns.active();
    let mentak = (victim + 1) % game.players.len();
    let partner = (victim + 2) % game.players.len();
    game.players[victim].faction = "hacan".into();
    game.players[mentak].faction = "mentak".into();
    let system = state
        .planet_owners
        .iter()
        .find(|(_, &s)| s == victim)
        .unwrap()
        .0
         .0;
    let ship = state
        .units
        .values_mut()
        .find(|u| u.owner == mentak && u.kind.is_ship() && matches!(u.location, Location::Space(_)))
        .unwrap();
    ship.location = Location::Space(system);
    state.production.trade_goods.insert(victim, 3);
    state.production.trade_goods.insert(partner, 3);
    game.players[victim].commodities = 1;
    let offer = TradeOffer {
        partner,
        give_goods: 1,
        take_goods: 1,
        ..Default::default()
    };
    let mut protected_game = game.clone();
    let mut protected_state = state.clone();
    let index = protected_game.notes.len();
    protected_game.notes.push(Note {
        kind: Kind::PromiseOfProtection,
        owner: mentak,
        holder: victim,
        in_play: false,
        attached_planet: None,
    });
    protected_game
        .play_promise_of_protection(&protected_state, index)
        .unwrap();
    protected_game
        .trade(&mut protected_state, &board, offer.clone())
        .unwrap();
    assert_ne!(protected_game.pending_pillage(), Some((mentak, victim)));
    game.trade(&mut state, &board, offer).unwrap();
    assert_eq!(game.pending_pillage(), Some((mentak, victim)));
    assert!(!game.can_act(&state));
    assert!(game
        .resolve_pillage(&mut state, victim, victim, Some(true))
        .is_err());
    let before = state
        .production
        .trade_goods
        .get(&mentak)
        .copied()
        .unwrap_or(0);
    game.resolve_pillage(&mut state, mentak, victim, Some(true))
        .unwrap();
    assert_eq!(game.players[victim].commodities, 0);
    assert_eq!(state.production.trade_goods[&mentak], before + 1);
    assert_eq!(state.production.trade_goods[&victim], 3);
    assert!(
        matches!(game.pending_resolution(), Some(ti4_core::resolution::ResolutionChoice::MentakAgent { seat, victim: v }) if *seat == mentak && *v == victim)
    );
    let cards = (
        game.players[mentak].actions.len(),
        game.players[victim].actions.len(),
    );
    game.resolve_choice(
        &mut state,
        &board,
        mentak,
        ti4_core::resolution::ResolutionDecision::Place(true),
    )
    .unwrap();
    assert_eq!(game.players[mentak].actions.len(), cards.0 + 1);
    assert_eq!(game.players[victim].actions.len(), cards.1 + 1);
}

#[test]
fn start_turn_notes_resolve_before_actions_and_return_to_their_owners() {
    use ti4_core::{
        game::Card,
        promissory::{Kind, Note},
        tactical::{Kind as UnitKind, Location},
    };
    let Some((_board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let current = game.turns.active();
    let next = (current + 1) % game.players.len();
    let other = (next + 1) % game.players.len();
    let index = game.notes.len();
    game.notes.push(Note {
        kind: Kind::MilitarySupport,
        owner: next,
        holder: other,
        in_play: false,
        attached_planet: None,
    });
    game.notes.push(Note {
        kind: Kind::SpyNet,
        owner: current,
        holder: next,
        in_play: false,
        attached_planet: None,
    });
    game.players[current].actions.push(Card {
        alias: "spy-test".into(),
        name: "Test card".into(),
        text: String::new(),
        points: 0,
        phase: String::new(),
        source: "base".into(),
    });
    let card_index = game.players[current].actions.len() - 1;
    let strategic = game.players[next].strategic;
    let card = game.turns.cards(current).unwrap()[0];
    game.turns.use_strategy(card, false).unwrap();
    game.end_turn(&mut state).unwrap();
    assert_eq!(game.turns.active(), next);
    assert_eq!(
        game.pending_turn_note(),
        Some((Kind::MilitarySupport, other, next))
    );
    assert!(!game.can_act(&state));
    assert!(game.end_turn(&mut state).is_err());
    let planet = game.military_support_planets(&state, other)[0].clone();
    let before = state
        .units
        .values()
        .filter(|u| {
            u.owner == other
                && u.kind == UnitKind::Infantry
                && u.location
                    == Location::Planet {
                        system: planet.0,
                        planet: planet.1.clone(),
                    }
        })
        .count();
    assert!(game
        .resolve_turn_note(&mut state, next, true, Some(planet.clone()), None)
        .is_err());
    game.resolve_turn_note(&mut state, other, true, Some(planet.clone()), None)
        .unwrap();
    assert_eq!(game.players[next].strategic, strategic.saturating_sub(1));
    assert_eq!(
        state
            .units
            .values()
            .filter(|u| u.owner == other
                && u.kind == UnitKind::Infantry
                && u.location
                    == Location::Planet {
                        system: planet.0,
                        planet: planet.1.clone()
                    })
            .count(),
        before + 2
    );
    assert_eq!(game.notes[index].holder, next);
    assert_eq!(
        game.pending_turn_note(),
        Some((Kind::SpyNet, next, current))
    );
    assert!(game
        .resolve_turn_note(&mut state, next, true, None, Some(usize::MAX))
        .is_err());
    game.resolve_turn_note(&mut state, next, true, None, Some(card_index))
        .unwrap();
    assert!(game.players[next]
        .actions
        .iter()
        .any(|c| c.alias == "spy-test"));
    assert_eq!(game.notes[index + 1].holder, current);
    assert!(game.can_act(&state));
}

#[test]
fn cybernetic_enhancements_adds_one_status_token_before_allocation() {
    use ti4_core::promissory::{Kind, Note};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let holder = game.turns.active();
    let owner = (holder + 1) % game.players.len();
    let index = game.notes.len();
    game.notes.push(Note {
        kind: Kind::CyberneticEnhancements,
        owner,
        holder,
        in_play: false,
        attached_planet: None,
    });
    loop {
        let seat = game.turns.active();
        if let Some(card) = game
            .turns
            .cards(seat)
            .unwrap()
            .iter()
            .copied()
            .find(|&c| !game.turns.used(seat, c))
        {
            game.turns.use_strategy(card, false).unwrap();
        }
        game.end_turn(&mut state).unwrap();
        if game.turns.phase() == &Phase::Status {
            break;
        }
    }
    while game.action_secret_window().is_some() {
        game.decline_action_secret().unwrap();
    }
    game.finish_status(&mut state).unwrap();
    assert_eq!(
        game.pending_cybernetic_enhancements(),
        Some((holder, owner))
    );
    let snapshot = ti4_core::save::encode(&board, &game, &state).unwrap();
    assert_eq!(
        ti4_core::save::decode(&board, &snapshot)
            .unwrap()
            .0
            .pending_cybernetic_enhancements(),
        Some((holder, owner))
    );
    assert!(game
        .allocate_status(
            &mut state,
            holder,
            Allocation {
                tactical: 2,
                ..Default::default()
            }
        )
        .is_err());
    assert!(game.resolve_cybernetic_enhancements(owner, true).is_err());
    game.resolve_cybernetic_enhancements(holder, true).unwrap();
    assert_eq!(game.notes[index].holder, owner);
    while let Some((seat, count)) = game.pending_allocation() {
        if seat == holder {
            assert_eq!(
                count,
                3 + u8::from(game.players[holder].faction == "sol")
                    + u8::from(state.technology.has(holder, "hm"))
            );
        }
        game.allocate_status(
            &mut state,
            seat,
            Allocation {
                tactical: count,
                ..Default::default()
            },
        )
        .unwrap();
    }
    game.next_round(&board, &mut state).unwrap();
}

#[test]
fn faction_notes_belong_only_to_their_faction() {
    use ti4_core::promissory::Kind;
    let Some((_, _, mut game)) = setup() else {
        return;
    };
    for note in &game.notes {
        let faction = game.players[note.owner].faction.as_str();
        match note.kind {
            Kind::TradeConvoys => assert_eq!(faction, "hacan"),
            Kind::Terraform => assert_eq!(faction, "titans"),
            Kind::ResearchAgreement => assert_eq!(faction, "jolnar"),
            _ => (),
        }
    }
    let original = game.notes.len();
    let index = game
        .notes
        .iter()
        .position(|n| n.kind == Kind::TradeConvoys)
        .unwrap();
    game.notes[index].owner = game
        .players
        .iter()
        .position(|p| p.faction == "sol")
        .unwrap();
    game.migrate_agendas(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../assets/source/asyncti4/src/main/resources"),
    )
    .unwrap();
    assert_eq!(game.notes[index].kind, Kind::Unavailable);
    assert!(game.notes.len() >= original);
}

#[test]
fn research_agreement_only_triggers_on_research_and_returns_to_owner() {
    use ti4_core::{
        game::{Card, Component},
        promissory::{Kind, Note},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let owner = game.turns.active();
    let holder = (owner + 1) % game.players.len();
    let index = game.notes.len();
    game.notes.push(Note {
        kind: Kind::ResearchAgreement,
        owner,
        holder,
        in_play: false,
        attached_planet: None,
    });
    let technology = state
        .technology
        .catalog
        .cards
        .keys()
        .find(|t| {
            let mut candidate = state.clone();
            candidate.technology.catalog.cards[*t].faction.is_none()
                && candidate.technology.can_gain(holder, t)
                && candidate.research(owner, t, &[], false).is_ok()
        })
        .unwrap()
        .clone();
    game.players[owner].actions.push(Card {
        alias: "focused".into(),
        name: "Focused Research".into(),
        text: String::new(),
        points: 0,
        phase: String::new(),
        source: "base".into(),
    });
    state.production.trade_goods.insert(owner, 4);
    game.component(
        &mut state,
        &board,
        Component::FocusedResearch {
            card: "focused".into(),
            technology: technology.clone(),
            specialties: vec![],
            aida: false,
            xander: 0,
        },
    )
    .unwrap();
    assert_eq!(
        game.pending_research_agreement(),
        Some((holder, owner, technology.as_str()))
    );
    assert!(!game.can_act(&state));
    assert!(game
        .resolve_research_agreement(&mut state, owner, true)
        .is_err());
    game.resolve_research_agreement(&mut state, holder, true)
        .unwrap();
    assert!(state.technology.has(holder, &technology));
    assert_eq!(game.notes[index].holder, owner);
    assert!(game.pending_research_agreement().is_none());
}

#[test]
fn multi_trait_planets_choose_one_exploration_deck() {
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    let system = *state.planets.keys().next().unwrap();
    let mut rng = 42;
    game.exploration.explore_planet(
        seat,
        system,
        "test".into(),
        "CULTURAL, HAZARDOUS, INDUSTRIAL",
        &mut rng,
    );
    assert!(game.exploration.pending.is_empty());
    assert!(!game.can_act(&state));
    assert!(game
        .choose_exploration_trait((seat + 1) % game.players.len(), "CULTURAL")
        .is_err());
    assert!(game.choose_exploration_trait(seat, "FRONTIER").is_err());
    game.choose_exploration_trait(seat, "HAZARDOUS").unwrap();
    assert!(game
        .exploration
        .pending
        .front()
        .unwrap()
        .card
        .trait_name
        .eq_ignore_ascii_case("HAZARDOUS"));
    assert!(game.exploration.trait_choices.is_empty());
    assert!(game.end_turn(&mut state).is_err());
    let _ = (&board, &mut state);
}

#[test]
fn custodians_are_paid_before_ground_forces_land() {
    use ti4_core::{
        game::Payment,
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    let system = *state
        .planets
        .iter()
        .find(|(_, p)| p.contains("mr"))
        .unwrap()
        .0;
    let mut ship = state
        .units
        .values()
        .find(|u| u.kind.is_ship())
        .unwrap()
        .clone();
    ship.id = 99999;
    ship.owner = seat;
    ship.location = Location::Space(system);
    let mut infantry = state
        .units
        .values()
        .find(|u| u.kind == Kind::Infantry)
        .unwrap()
        .clone();
    infantry.id = 99998;
    infantry.owner = seat;
    infantry.location = Location::Cargo { carrier: ship.id };
    state.units.insert(ship.id, ship);
    state.units.insert(infantry.id, infantry);
    state.production.trade_goods.insert(seat, 6);
    let activation = game.activate(&mut state, &board, system).unwrap();
    assert!(state.land(&activation, "mr", &[99998]).is_err());
    assert!(!game.land(&mut state, &activation, "mr", &[99998]).unwrap());
    assert_eq!(
        state.units[&99998].location,
        Location::Cargo { carrier: 99999 }
    );
    assert!(game
        .resolve_custodians(&mut state, Some(&Payment::default()))
        .is_err());
    assert!(!game.custodians_removed);
    game.resolve_custodians(
        &mut state,
        Some(&Payment {
            goods: 6,
            ..Default::default()
        }),
    )
    .unwrap();
    assert!(game.custodians_removed);
    assert_eq!(state.production.trade_goods[&seat], 0);
    assert_eq!(
        state.units[&99998].location,
        Location::Planet {
            system,
            planet: "mr".into()
        }
    );
    assert!(!state.planet_owners.contains_key(&(system, "mr".into())));
    assert_eq!(
        game.take_custodians_landing(),
        Some((seat, system, "mr".into()))
    );
    assert!(game.take_custodians_landing().is_none());
    state.claim(&activation, "mr").unwrap();
    game.finish_tactical(&mut state, activation).unwrap();
    assert_eq!(state.planet_owners[&(system, "mr".into())], seat);
    assert_eq!(game.players[seat].points, 1);
}

#[test]
fn custodians_payment_is_atomic() {
    use ti4_core::game::Payment;
    let Some((_board, mut state, mut game)) = setup() else {
        return;
    };
    let (&(system, ref planet), _) = state.planet_owners.iter().next().unwrap();
    let planet = planet.clone();
    game.custodians = Some((0, system, "mr".into()));
    assert!(game
        .resolve_custodians(&mut state, Some(&Payment::default()))
        .is_err());
    assert!(game.custodians.is_some());
    state
        .production
        .influence
        .insert((system, planet.clone()), 6);
    let pay = Payment {
        planets: [planet].into(),
        goods: 0,
        xander: 0,
    };
    game.resolve_custodians(&mut state, Some(&pay)).unwrap();
    assert!(game.custodians_removed);
    assert_eq!(game.players[0].points, 1);
    assert_eq!(state.planet_owners[&(system, "mr".into())], 0);
}

#[test]
fn winnu_blood_ties_removes_custodians_without_payment() {
    use ti4_core::game::Payment;
    let Some((_board, mut state, mut game)) = setup() else {
        return;
    };
    let system = state.planet_owners.keys().next().unwrap().0;
    game.players[0].faction = "winnu".into();
    game.custodians = Some((0, system, "mr".into()));
    assert_eq!(game.custodians_cost(0), 0);
    let before = state.production.exhausted.clone();
    let invalid = Payment {
        goods: 1,
        ..Default::default()
    };
    assert!(game.resolve_custodians(&mut state, Some(&invalid)).is_err());
    assert!(game.custodians.is_some());
    game.resolve_custodians(&mut state, Some(&Payment::default()))
        .unwrap();
    assert!(game.custodians_removed);
    assert_eq!(state.planet_owners[&(system, "mr".into())], 0);
    assert_eq!(state.production.exhausted, before);
    assert_eq!(game.players[0].points, 1);
}

#[test]
fn yin_indoctrination_replaces_only_participating_infantry_atomically() {
    use ti4_core::{
        combat::{Battle, Outcome},
        game::Payment,
        tactical::{Kind, Location},
    };
    let Some((_board, mut state, mut game)) = setup() else {
        return;
    };
    let mut infantry = state
        .units
        .values()
        .find(|u| u.kind == Kind::Infantry)
        .unwrap()
        .clone();
    let h = state.planet_owners.keys().next().unwrap().0;
    state.units.clear();
    infantry.location = Location::Planet {
        system: h,
        planet: "test".into(),
    };
    infantry.id = 1;
    infantry.owner = 0;
    state.units.insert(1, infantry.clone());
    infantry.id = 2;
    infantry.owner = 1;
    state.units.insert(2, infantry);
    game.players[0].faction = "yin".into();
    state.production.trade_goods.insert(0, 3);
    let mut battle = Battle::ground(&state, h, "test", 0).unwrap().unwrap();
    let (side, targets, kinds) = game.indoctrination_options(&state, &battle).unwrap();
    assert_eq!(side, 0);
    assert_eq!(targets, vec![2]);
    assert!(kinds.contains(&Kind::Mech));
    assert!(game
        .resolve_indoctrination(
            &mut state,
            &mut battle,
            Some((2, Kind::Mech, Payment::default()))
        )
        .is_err());
    assert!(state.units.contains_key(&2));
    assert_eq!(state.production.trade_goods[&0], 3);
    game.resolve_indoctrination(
        &mut state,
        &mut battle,
        Some((
            2,
            Kind::Mech,
            Payment {
                goods: 3,
                ..Default::default()
            },
        )),
    )
    .unwrap();
    assert!(!state.units.contains_key(&2));
    assert!(state
        .units
        .values()
        .any(|u| u.owner == 0 && u.kind == Kind::Mech));
    assert_eq!(state.production.trade_goods[&0], 0);
    assert_eq!(battle.outcome(), Outcome::Winner(0));
    assert!(game.indoctrination_options(&state, &battle).is_none());
    battle.apply(&mut state).unwrap();
    assert!(state
        .units
        .values()
        .any(|u| u.owner == 0 && u.kind == Kind::Mech));
}

#[test]
fn divert_funding_returns_only_a_generic_technology_and_researches_atomically() {
    use ti4_core::game::{Card, Component};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    if !state.technology.has(seat, "st") {
        state.gain_technology(seat, "st").unwrap();
    }
    let technology = state
        .technology
        .catalog
        .cards
        .keys()
        .find(|t| {
            if t.as_str() == "st" {
                return false;
            }
            let mut candidate = state.clone();
            candidate
                .technology
                .owned
                .get_mut(&seat)
                .unwrap()
                .remove("st");
            candidate.research(seat, t, &[], false).is_ok()
        })
        .unwrap()
        .clone();
    game.players[seat].actions.push(Card {
        alias: "divert_funding".into(),
        name: "Divert Funding".into(),
        text: String::new(),
        points: 0,
        phase: String::new(),
        source: "pok".into(),
    });
    let action = |returned: &str, technology: &str| Component::DivertFunding {
        card: "divert_funding".into(),
        returned: returned.into(),
        technology: technology.into(),
        specialties: vec![],
        aida: false,
    };
    assert!(game
        .component(&mut state, &board, action("st", "st"))
        .is_err());
    assert!(game
        .component(&mut state, &board, action("missing", &technology))
        .is_err());
    assert!(game
        .component(&mut state, &board, action("st", "missing"))
        .is_err());
    assert!(state.technology.has(seat, "st"));
    assert!(game.players[seat]
        .actions
        .iter()
        .any(|c| c.alias == "divert_funding"));
    game.component(&mut state, &board, action("st", &technology))
        .unwrap();
    assert!(!state.technology.has(seat, "st"));
    assert!(!state.production.sarween.contains(&seat));
    assert!(state.technology.has(seat, &technology));
    assert!(!game.players[seat]
        .actions
        .iter()
        .any(|c| c.alias == "divert_funding"));
}

#[test]
fn focused_research_and_impersonation_use_their_required_payments() {
    use ti4_core::game::{Card, Component, Payment};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    let card = |name: &str| Card {
        alias: name.into(),
        name: name.into(),
        text: String::new(),
        points: 0,
        phase: String::new(),
        source: "base".into(),
    };
    game.players[seat].actions.push(card("Focused Research"));
    let technology = state
        .technology
        .catalog
        .cards
        .keys()
        .find(|t| {
            let mut candidate = state.clone();
            candidate.research(seat, t, &[], false).is_ok()
        })
        .unwrap()
        .clone();
    state.production.trade_goods.insert(seat, 3);
    let research = Component::FocusedResearch {
        card: "Focused Research".into(),
        technology: technology.clone(),
        specialties: vec![],
        aida: false,
        xander: 0,
    };
    assert!(game
        .component(&mut state, &board, research.clone())
        .is_err());
    assert!(!state.technology.has(seat, &technology));
    state.production.trade_goods.insert(seat, 4);
    game.component(&mut state, &board, research).unwrap();
    assert!(state.technology.has(seat, &technology));
    assert_eq!(state.production.trade_goods[&seat], 0);

    game.end_turn(&mut state).unwrap();
    let seat = game.turns.active();
    game.players[seat].actions.push(card("Impersonation"));
    state.production.trade_goods.insert(seat, 3);
    let before = game.players[seat].secrets.len();
    game.component(
        &mut state,
        &board,
        Component::Impersonation {
            card: "Impersonation".into(),
            payment: Payment {
                goods: 3,
                ..Default::default()
            },
        },
    )
    .unwrap();
    assert_eq!(game.players[seat].secrets.len(), before + 1);
    assert_eq!(state.production.trade_goods[&seat], 0);
}

#[test]
fn xander_authorizes_one_commodity_payment_without_creating_trade_goods() {
    use ti4_core::game::{Card, Component};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    let owner = (seat + 1) % game.players.len();
    game.players[owner].faction = "keleresx".into();
    game.players[seat].commodities = 4;
    state.production.trade_goods.insert(seat, 0);
    game.players[seat].actions.push(Card {
        alias: "focused".into(),
        name: "Focused Research".into(),
        text: String::new(),
        points: 0,
        phase: String::new(),
        source: "base".into(),
    });
    let technology = state
        .technology
        .catalog
        .cards
        .keys()
        .find(|t| {
            let mut candidate = state.clone();
            candidate.research(seat, t, &[], false).is_ok()
        })
        .unwrap()
        .clone();
    assert_eq!(game.xander_owner(seat, 4), Some(owner));
    game.component(
        &mut state,
        &board,
        Component::FocusedResearch {
            card: "focused".into(),
            technology: technology.clone(),
            specialties: vec![],
            aida: false,
            xander: 4,
        },
    )
    .unwrap();
    assert!(state.technology.has(seat, &technology));
    assert_eq!(game.players[seat].commodities, 0);
    assert_eq!(state.production.trade_goods[&seat], 0);
    game.players[seat].commodities = 1;
    assert_eq!(game.xander_owner(seat, 1), None);
}

#[test]
fn umbat_allows_a_chosen_player_to_produce_two_eligible_units() {
    use ti4_core::{
        game::Component,
        production::Order,
        resolution::ResolutionDecision,
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let owner = game.turns.active();
    let target = (owner + 1) % game.players.len();
    game.players[owner].faction = "muaat".into();
    let system = board
        .tiles()
        .find(|t| !board.is_home_system(t.position))
        .unwrap()
        .position;
    let mut flagship = state
        .units
        .values()
        .find(|u| u.owner == target && u.kind.is_ship())
        .unwrap()
        .clone();
    flagship.id = 10000;
    flagship.kind = Kind::Flagship;
    flagship.location = Location::Space(system);
    state.units.insert(flagship.id, flagship);
    state.production.trade_goods.insert(target, 5);
    game.component(&mut state, &board, Component::MuaatAgent)
        .unwrap();
    game.resolve_choice(
        &mut state,
        &board,
        owner,
        ResolutionDecision::Player(target),
    )
    .unwrap();
    game.resolve_choice(
        &mut state,
        &board,
        target,
        ResolutionDecision::System(system),
    )
    .unwrap();
    let order = |n| Order {
        units: [(Kind::Destroyer, n)].into(),
        trade_goods: 2,
        ..Default::default()
    };
    assert!(game
        .resolve_choice(
            &mut state,
            &board,
            target,
            ResolutionDecision::Produce(order(3))
        )
        .is_err());
    let before = state.units.len();
    game.resolve_choice(
        &mut state,
        &board,
        target,
        ResolutionDecision::Produce(order(2)),
    )
    .unwrap();
    assert_eq!(state.units.len(), before + 2);
    assert_eq!(state.production.trade_goods[&target], 3);
    assert!(game.pending_resolution().is_none());
}

#[test]
fn scuttle_returns_ships_together_and_preserves_available_cargo() {
    use ti4_core::{
        game::{Card, Component},
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    let h = state.planet_owners.keys().next().unwrap().0;
    let mut ship = state
        .units
        .values()
        .find(|u| u.kind == Kind::Carrier)
        .unwrap()
        .clone();
    let mut infantry = state
        .units
        .values()
        .find(|u| u.kind == Kind::Infantry)
        .unwrap()
        .clone();
    state.units.clear();
    ship.owner = seat;
    ship.location = Location::Space(h);
    ship.capacity = 4;
    for id in [100, 101, 102] {
        ship.id = id;
        state.units.insert(id, ship.clone());
    }
    infantry.id = 103;
    infantry.owner = seat;
    infantry.capacity_used = 1;
    infantry.location = Location::Cargo { carrier: 100 };
    state.units.insert(103, infantry);
    game.players[seat].actions.push(Card {
        alias: "scuttle".into(),
        name: "Scuttle".into(),
        text: String::new(),
        points: 0,
        phase: String::new(),
        source: "pok".into(),
    });
    let choice = |ships| Component::Scuttle {
        card: "scuttle".into(),
        ships,
    };
    assert!(game
        .component(&mut state, &board, choice(vec![100, 100]))
        .is_err());
    let goods = *state.production.trade_goods.get(&seat).unwrap_or(&0);
    let cost = state.production.profiles[&(seat, Kind::Carrier)].cost_halves;
    game.component(&mut state, &board, choice(vec![100, 101]))
        .unwrap();
    assert!(!state.units.contains_key(&100) && !state.units.contains_key(&101));
    assert_eq!(state.units[&103].location, Location::Cargo { carrier: 102 });
    assert_eq!(state.production.trade_goods[&seat], goods + cost);
}

#[test]
fn lucky_shot_plague_and_spy_validate_targets_and_resolve() {
    use ti4_core::{
        game::{Card, Component},
        tactical::{Kind, Location},
    };
    for name in ["Lucky Shot", "Plague", "Spy"] {
        let Some((board, mut state, mut game)) = setup() else {
            return;
        };
        draft(&mut game);
        let seat = game.turns.active();
        let other = (seat + 1) % game.players.len();
        let card = |name: &str| Card {
            alias: name.into(),
            name: name.into(),
            text: String::new(),
            points: 0,
            phase: String::new(),
            source: "base".into(),
        };
        game.players[seat].actions.push(card(name));
        match name {
            "Lucky Shot" => {
                let h = state
                    .planet_owners
                    .iter()
                    .find(|(_, &s)| s == seat)
                    .unwrap()
                    .0
                     .0;
                let mut unit = state
                    .units
                    .values()
                    .find(|u| u.kind == Kind::Cruiser)
                    .unwrap()
                    .clone();
                unit.id = 10000;
                unit.owner = other;
                unit.location = Location::Space(h);
                state.units.insert(unit.id, unit);
                assert!(game
                    .component(
                        &mut state,
                        &board,
                        Component::LuckyShot {
                            card: name.into(),
                            ship: 99999
                        }
                    )
                    .is_err());
                game.component(
                    &mut state,
                    &board,
                    Component::LuckyShot {
                        card: name.into(),
                        ship: 10000,
                    },
                )
                .unwrap();
                assert!(!state.units.contains_key(&10000));
            }
            "Plague" => {
                let (key, _) = state
                    .planet_owners
                    .iter()
                    .find(|(_, &s)| s == other)
                    .unwrap();
                let (h, planet) = key.clone();
                let mut unit = state
                    .units
                    .values()
                    .find(|u| u.kind == Kind::Infantry)
                    .unwrap()
                    .clone();
                unit.owner = other;
                unit.location = Location::Planet {
                    system: h,
                    planet: planet.clone(),
                };
                for id in 10000..10005 {
                    unit.id = id;
                    state.units.insert(id, unit.clone());
                }
                let mut preview = game.clone();
                let total = state
                    .units
                    .values()
                    .filter(|u| u.kind == Kind::Infantry && u.location == unit.location)
                    .count();
                let hits = (0..total).filter(|_| preview.roll_d10() >= 6).count();
                game.component(
                    &mut state,
                    &board,
                    Component::Plague {
                        card: name.into(),
                        system: h,
                        planet: planet.clone(),
                    },
                )
                .unwrap();
                assert_eq!(
                    state
                        .units
                        .values()
                        .filter(|u| u.kind == Kind::Infantry && u.location == unit.location)
                        .count(),
                    total - hits
                );
            }
            _ => {
                game.players[other].actions = vec![card("Other")];
                assert!(game
                    .component(
                        &mut state,
                        &board,
                        Component::Spy {
                            card: name.into(),
                            target: seat
                        }
                    )
                    .is_err());
                game.component(
                    &mut state,
                    &board,
                    Component::Spy {
                        card: name.into(),
                        target: other,
                    },
                )
                .unwrap();
                assert!(game.players[other].actions.is_empty());
                assert!(game.players[seat].actions.iter().any(|c| c.name == "Other"));
            }
        }
    }
}

#[test]
fn repeal_law_removes_ongoing_effects_and_preserves_other_attachments() {
    use ti4_core::{
        agenda::Law,
        game::{Card, Component},
    };
    for alias in [
        "conventions",
        "travel_ban",
        "wormhole_recon",
        "nexus",
        "shared_research",
        "articles_war",
        "schematics",
        "conscription",
        "core_mining",
        "demilitarized_zone",
    ] {
        let Some((board, mut state, mut game)) = setup() else {
            return;
        };
        draft(&mut game);
        let seat = game.turns.active();
        let card = game
            .agenda
            .deck
            .iter()
            .find(|c| c.alias == alias)
            .cloned()
            .unwrap_or_else(|| legacy_agenda(alias));
        let key = state.planet_owners.keys().next().unwrap().clone();
        let target = format!("planet:{}", key.1);
        game.agenda.laws.push(Law { card, target });
        state.conventions_of_war = true;
        state.enforced_travel_ban = true;
        state.wormhole_reconstruction = true;
        state.nexus_sovereignty = true;
        state.shared_research = true;
        state.regulated_conscription = true;
        state.articles_of_war = true;
        state.publicized_schematics = true;
        let info = state.planet_info.get_mut(&key).unwrap();
        info.attachments = 2;
        info.blocked = true;
        info.blocked_by_exploration = true;
        if alias == "core_mining" {
            *state.production.resources.get_mut(&key).unwrap() += 2;
        }
        let resources = state.production.resources[&key];
        game.players[seat].actions.push(Card {
            alias: "repeal".into(),
            name: "Repeal Law".into(),
            text: String::new(),
            points: 0,
            phase: String::new(),
            source: "base".into(),
        });
        assert!(game
            .component(
                &mut state,
                &board,
                Component::RepealLaw {
                    card: "repeal".into(),
                    law: "missing".into()
                }
            )
            .is_err());
        game.component(
            &mut state,
            &board,
            Component::RepealLaw {
                card: "repeal".into(),
                law: alias.into(),
            },
        )
        .unwrap();
        assert!(!game.agenda.has_law(alias));
        match alias {
            "conventions" => assert!(!state.conventions_of_war),
            "travel_ban" => assert!(!state.enforced_travel_ban),
            "wormhole_recon" => assert!(!state.wormhole_reconstruction),
            "nexus" => assert!(!state.nexus_sovereignty),
            "shared_research" => assert!(!state.shared_research),
            "conscription" => assert!(!state.regulated_conscription),
            "articles_war" => assert!(!state.articles_of_war),
            "schematics" => assert!(!state.publicized_schematics),
            "core_mining" => {
                assert_eq!(state.production.resources[&key], resources - 2);
                assert_eq!(state.planet_info[&key].attachments, 1);
            }
            _ => {
                assert!(state.planet_info[&key].blocked);
                assert_eq!(state.planet_info[&key].attachments, 1);
            }
        }
    }
}

#[test]
fn exploration_action_cards_validate_targets_and_move_fragments() {
    use ti4_core::{
        exploration::Card as Fragment,
        game::{Card, Component},
        tactical::Location,
    };
    for name in [
        "Archaeological Expedition",
        "Exploration Probe",
        "Seize Artifact",
    ] {
        let Some((board, mut state, mut game)) = setup() else {
            return;
        };
        draft(&mut game);
        let seat = game.turns.active();
        let other = (seat + 1) % game.players.len();
        game.players[seat].actions.push(Card {
            alias: name.into(),
            name: name.into(),
            text: String::new(),
            points: 0,
            phase: String::new(),
            source: "pok".into(),
        });
        let fragment = |id: &str, resolution: &str| Fragment {
            id: id.into(),
            name: id.into(),
            trait_name: "CULTURAL".into(),
            resolution: resolution.into(),
            text: String::new(),
        };
        if name == "Archaeological Expedition" {
            let key = state
                .planet_owners
                .iter()
                .find(|(_, &owner)| owner == seat)
                .unwrap()
                .0
                .clone();
            state.planet_info.get_mut(&key).unwrap().trait_name = Some("CULTURAL".into());
            let trait_name = game
                .expedition_traits(&state, seat)
                .into_iter()
                .next()
                .unwrap();
            game.exploration.decks.insert(
                trait_name.clone(),
                vec![
                    fragment("a", "Fragment"),
                    fragment("b", "Other"),
                    fragment("c", "Fragment"),
                ],
            );
            let before = game.exploration.fragments.get(&seat).map_or(0, Vec::len);
            game.component(
                &mut state,
                &board,
                Component::ArchaeologicalExpedition {
                    card: name.into(),
                    trait_name: trait_name.clone(),
                },
            )
            .unwrap();
            assert_eq!(game.exploration.fragments[&seat].len(), before + 2);
            assert!(game.exploration.discards[&trait_name]
                .iter()
                .any(|c| c.id == "b"));
        } else {
            let h = state
                .planet_owners
                .iter()
                .find(|(_, &s)| s == seat)
                .unwrap()
                .0
                 .0;
            let mut ship = state
                .units
                .values()
                .find(|u| u.kind == ti4_core::tactical::Kind::Fighter)
                .unwrap()
                .clone();
            ship.id = 10000;
            ship.owner = seat;
            ship.location = Location::Space(h);
            state.units.insert(ship.id, ship.clone());
            if name == "Exploration Probe" {
                state.frontier.insert(h);
                game.component(
                    &mut state,
                    &board,
                    Component::ExplorationProbe {
                        card: name.into(),
                        system: h,
                    },
                )
                .unwrap();
                assert!(!state.frontier.contains(&h));
                assert_eq!(game.exploration.pending.front().unwrap().system, h);
            } else {
                ship.id = 10001;
                ship.owner = other;
                state.units.insert(ship.id, ship);
                game.exploration
                    .fragments
                    .insert(other, vec![fragment("frag", "Fragment")]);
                let before = game.exploration.fragments.get(&seat).map_or(0, Vec::len);
                game.component(
                    &mut state,
                    &board,
                    Component::SeizeArtifact {
                        card: name.into(),
                        target: other,
                        fragment: 0,
                    },
                )
                .unwrap();
                assert_eq!(game.exploration.fragments[&seat].len(), before + 1);
                assert!(game.exploration.fragments[&other].is_empty());
            }
        }
    }
}

#[test]
fn fleet_regulations_caps_pools_and_rejects_excess_allocations() {
    use ti4_core::game::{Choice, Payment};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let law = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "regulations")
        .unwrap()
        .clone();
    let second = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "economic_equality")
        .unwrap()
        .clone();
    game.agenda.deck = vec![second, law];
    enter_agenda(&board, &mut state, &mut game);
    state.production.fleet_supply.insert(0, 6);
    for _ in 0..game.players.len() {
        let seat = game.agenda.current(game.speaker).unwrap();
        let planet = state
            .planet_owners
            .iter()
            .find(|(k, &s)| {
                s == seat && state.production.influence.get(*k).copied().unwrap_or(0) > 0
            })
            .unwrap()
            .0
             .1
            .clone();
        game.cast_vote(&mut state, &board, seat, Some("for"), &[planet].into())
            .unwrap();
    }
    assert_eq!(state.production.fleet_supply[&0], 4);
    assert!(game.agenda.has_law("regulations"));

    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let card = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "regulations")
        .unwrap()
        .clone();
    game.agenda.laws.push(ti4_core::agenda::Law {
        card,
        target: "for".into(),
    });
    let seat = game.turns.active();
    state.production.fleet_supply.insert(seat, 4);
    game.start_strategy(&state, 1).unwrap();
    let choice = |allocation| Choice::Leadership {
        extra: 0,
        payment: Payment::default(),
        allocation,
    };
    assert!(game
        .resolve(
            &mut state,
            choice(Allocation {
                fleet: 3,
                ..Default::default()
            }),
            &board
        )
        .is_err());
    assert_eq!(state.production.fleet_supply[&seat], 4);
    game.resolve(
        &mut state,
        choice(Allocation {
            tactical: 3,
            ..Default::default()
        }),
        &board,
    )
    .unwrap();
}

#[test]
fn political_censure_awards_a_point_blocks_cards_and_loses_point_on_repeal() {
    use ti4_core::game::{Card, Component};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let law = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "censure")
        .unwrap()
        .clone();
    let second = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "economic_equality")
        .unwrap()
        .clone();
    game.agenda.deck = vec![second, law];
    enter_agenda(&board, &mut state, &mut game);
    let before = game.players[0].points;
    for _ in 0..game.players.len() {
        let seat = game.agenda.current(game.speaker).unwrap();
        let planet = state
            .planet_owners
            .iter()
            .find(|(k, &s)| {
                s == seat && state.production.influence.get(*k).copied().unwrap_or(0) > 0
            })
            .unwrap()
            .0
             .1
            .clone();
        game.cast_vote(&mut state, &board, seat, Some("player:0"), &[planet].into())
            .unwrap();
    }
    assert_eq!(game.players[0].points, before + 1);
    assert!(!game.can_play_actions(0));
    assert!(game.can_play_actions(1));

    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    let law = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "censure")
        .unwrap()
        .clone();
    game.agenda.laws.push(ti4_core::agenda::Law {
        card: law,
        target: format!("player:{seat}"),
    });
    game.players[seat].points += 1;
    let card = |name: &str| Card {
        alias: name.into(),
        name: name.into(),
        text: String::new(),
        points: 0,
        phase: String::new(),
        source: "base".into(),
    };
    game.players[seat].actions.push(card("Spy"));
    assert!(game
        .component(
            &mut state,
            &board,
            Component::Spy {
                card: "Spy".into(),
                target: (seat + 1) % game.players.len()
            }
        )
        .is_err());
    let strategy = game.turns.cards(seat).unwrap()[0];
    game.turns.use_strategy(strategy, false).unwrap();
    game.end_turn(&mut state).unwrap();
    let next = game.turns.active();
    game.players[next].actions.push(card("Repeal Law"));
    let points = game.players[seat].points;
    game.component(
        &mut state,
        &board,
        Component::RepealLaw {
            card: "Repeal Law".into(),
            law: "censure".into(),
        },
    )
    .unwrap();
    assert_eq!(game.players[seat].points, points - 1);
    assert!(game.can_play_actions(seat));
}

#[test]
fn save_round_trip_preserves_hidden_decks_and_board_state() {
    let Some((board, state, game)) = setup() else {
        return;
    };
    let encoded = ti4_core::save::encode(&board, &game, &state).unwrap();
    let (mut restored_game, restored_state) = ti4_core::save::decode(&board, &encoded).unwrap();
    assert_eq!(
        ti4_core::save::encode(&board, &restored_game, &restored_state).unwrap(),
        encoded
    );
    let mut original = game.clone();
    for _ in 0..20 {
        assert_eq!(original.roll_d10(), restored_game.roll_d10());
    }
    assert!(ti4_core::save::decode(&board, "invalid json").is_err());
    let mut version: serde_json::Value = serde_json::from_str(&encoded).unwrap();
    version["version"] = 999.into();
    assert!(ti4_core::save::decode(&board, &version.to_string()).is_err());
}

#[test]
fn starter_setup_loads_each_supported_faction() {
    let Some((board, _, _)) = setup() else {
        return;
    };
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let resources = root.join("assets/source/asyncti4/src/main/resources");
    let factions = ti4_core::catalog::load_faction_setup(&resources).unwrap();
    assert!(factions.len() >= 20);
    for faction in &factions {
        let configured = factions
            .iter()
            .filter(|f| f.alias != faction.alias)
            .find_map(|second| {
                factions
                    .iter()
                    .filter(|f| f.alias != faction.alias && f.alias != second.alias)
                    .find_map(|third| {
                        board
                            .with_factions(&[faction.clone(), second.clone(), third.clone()])
                            .ok()
                    })
            })
            .unwrap_or_else(|| panic!("No valid setup for {}", faction.alias));
        let state = load_tactical(&configured, &resources)
            .unwrap_or_else(|e| panic!("{}: {e}", faction.alias));
        assert_eq!(state.technology.factions[&0], faction.alias);
        assert!(state.units.values().any(|u| u.owner == 0));
    }
    assert!(board
        .with_factions(&[
            factions[0].clone(),
            factions[0].clone(),
            factions[1].clone()
        ])
        .is_err());
}

#[test]
fn council_setup_waits_for_other_starting_technologies() {
    let Some((board, _, _)) = setup() else { return };
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let resources = root.join("assets/source/asyncti4/src/main/resources");
    let factions = ti4_core::catalog::load_faction_setup(&resources).unwrap();
    let faction = |alias: &str| factions.iter().find(|f| f.alias == alias).unwrap().clone();
    assert!(board
        .with_factions(&[faction("keleresm"), faction("mentak"), faction("sol")])
        .is_err());
    assert!(board
        .with_factions(&[faction("keleresm"), faction("keleresx"), faction("sol")])
        .is_err());
    let board = board
        .with_factions(&[faction("keleresm"), faction("argent"), faction("winnu")])
        .unwrap();
    let mut state = load_tactical(&board, &resources).unwrap();
    let mut game = Game::new(
        load_players(&board, &resources).unwrap(),
        0,
        Decks::load(&resources).unwrap(),
        42,
    )
    .unwrap();
    common::finish_starting_secrets(&mut game);
    assert!(game.pick(1).is_err());
    assert_eq!(game.players[0].commodities, 2);
    assert_eq!(state.production.trade_goods[&0], 1);
    let (seat, _) = game.starting_technology_choice(&state).unwrap();
    assert_eq!(seat, 1);
    assert!(game
        .choose_starting_technology(&mut state, 0, Some("nm"))
        .is_err());
    game.choose_starting_technology(&mut state, 1, Some("nm"))
        .unwrap();
    game.choose_starting_technology(&mut state, 1, Some("st"))
        .unwrap();
    game.choose_starting_technology(&mut state, 2, Some("amd"))
        .unwrap();
    let (seat, options) = game.starting_technology_choice(&state).unwrap();
    assert_eq!(seat, 0);
    assert_eq!(options, vec!["amd", "nm", "st"]);
    assert!(game
        .choose_starting_technology(&mut state, 0, Some("iihq"))
        .is_err());
    game.choose_starting_technology(&mut state, 0, Some("st"))
        .unwrap();
    game.choose_starting_technology(&mut state, 0, Some("amd"))
        .unwrap();
    assert!(game.starting_technology_choice(&state).is_none());
    assert!(state.technology.has(0, "st"));
    assert!(state.production.sarween.contains(&0));
    assert!(game.pick(1).is_ok());
}

fn enter_agenda(board: &Board, state: &mut ti4_core::tactical::TacticalState, game: &mut Game) {
    draft(game);
    loop {
        let seat = game.turns.active();
        if let Some(card) = game
            .turns
            .cards(seat)
            .unwrap()
            .iter()
            .copied()
            .find(|&c| !game.turns.used(seat, c))
        {
            game.turns.use_strategy(card, false).unwrap();
        }
        game.end_turn(state).unwrap();
        if game.turns.phase() == &Phase::Status {
            break;
        }
    }
    game.custodians_removed = true;
    game.finish_status(state).unwrap();
    while let Some((seat, count)) = game.pending_allocation() {
        game.allocate_status(
            state,
            seat,
            Allocation {
                tactical: count,
                ..Default::default()
            },
        )
        .unwrap();
    }
    game.next_round(board, state).unwrap();
    assert_eq!(game.turns.phase(), &Phase::Agenda);
}

fn rider_card(alias: &str) -> ti4_core::game::Card {
    ti4_core::game::Card {
        alias: alias.into(),
        name: alias.into(),
        text: String::new(),
        points: 0,
        phase: String::new(),
        source: "test".into(),
    }
}

#[test]
fn assassinate_representative_prevents_only_the_current_agenda_vote() {
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    enter_agenda(&board, &mut state, &mut game);
    for player in &mut game.players {
        player.faction = "sol".into();
        player.actions.clear();
    }
    game.players[0].actions.push(rider_card("assassin"));
    assert_eq!(game.pending_action_rider(), Some(0));
    assert!(game
        .play_action_rider(&state, 0, Some(("assassin", "for")))
        .is_err());
    game.play_action_rider(&state, 0, Some(("assassin", "player:1")))
        .unwrap();
    let session = game.agenda.session.as_ref().unwrap();
    assert!(!session.order.contains(&1));
    assert!(session.order.contains(&0));
    assert!(game.players[0].actions.is_empty());
    assert!(game.agenda.cannot_vote.is_empty());
}

#[test]
fn hack_election_moves_its_owner_to_the_end_without_restoring_a_vote() {
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    enter_agenda(&board, &mut state, &mut game);
    for player in &mut game.players {
        player.faction = "sol".into();
        player.actions.clear();
    }
    let first = game.agenda.session.as_ref().unwrap().order[0];
    game.players[first].actions.push(rider_card("hack"));
    assert_eq!(game.pending_action_rider(), Some(first));
    game.play_action_rider(&state, first, Some(("hack", "")))
        .unwrap();
    assert_eq!(
        game.agenda.session.as_ref().unwrap().order.last(),
        Some(&first)
    );
    assert!(game.players[first].actions.is_empty());
}

#[test]
fn insider_information_reveals_the_next_three_agendas_without_changing_the_deck() {
    use ti4_core::resolution::{ResolutionChoice, ResolutionDecision};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    enter_agenda(&board, &mut state, &mut game);
    for player in &mut game.players {
        player.faction = "sol".into();
        player.actions.clear();
    }
    game.players[0].actions.push(rider_card("insider"));
    let expected: Vec<_> = game
        .agenda
        .deck
        .iter()
        .rev()
        .take(3)
        .map(|c| c.alias.clone())
        .collect();
    assert_eq!(expected.len(), 3);
    game.play_action_rider(&state, 0, Some(("insider", "")))
        .unwrap();
    let Some(ResolutionChoice::InsiderInformation { seat, cards }) = game.pending_resolution()
    else {
        panic!("Expected private agenda view");
    };
    assert_eq!(*seat, 0);
    assert_eq!(
        cards.iter().map(|c| c.alias.clone()).collect::<Vec<_>>(),
        expected
    );
    assert_eq!(
        game.agenda
            .deck
            .iter()
            .rev()
            .take(3)
            .map(|c| c.alias.clone())
            .collect::<Vec<_>>(),
        expected
    );
    assert!(game.pending_action_rider().is_none());
    assert!(game
        .cast_vote(&mut state, &board, 0, None, &Default::default())
        .is_err());
    assert!(game
        .resolve_choice(&mut state, &board, 1, ResolutionDecision::Place(true))
        .is_err());
    game.resolve_choice(&mut state, &board, 0, ResolutionDecision::Place(true))
        .unwrap();
    assert!(game.pending_resolution().is_none());
    assert!(game.players[0].actions.is_empty());
    assert!(game.agenda.session.as_ref().unwrap().order.contains(&0));
}

#[test]
fn veto_replaces_the_agenda_and_returns_political_secrets() {
    use ti4_core::promissory::Kind;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    game.players[0].faction = "xxcha".into();
    game.players[1].faction = "sol".into();
    game.players[2].faction = "sol".into();
    let index = game
        .notes
        .iter()
        .position(|n| n.owner == 0 && n.kind == Kind::PoliticalSecret)
        .unwrap();
    game.notes[index].holder = 1;
    let first = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "economic_equality")
        .unwrap()
        .clone();
    let second = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "revolution")
        .unwrap()
        .clone();
    game.agenda.deck = vec![second.clone(), first.clone()];
    enter_agenda(&board, &mut state, &mut game);
    let mut veto = rider_card("veto4");
    veto.name = "Veto".into();
    game.players[2].actions.push(veto);
    let session = game.agenda.session.as_mut().unwrap();
    session.reveal_order = vec![0, 1, 2];
    session.when_cursor = 0;
    game.players[0].strategic = 2;
    assert_eq!(game.pending_quash(), Some(0));
    assert!(game.resolve_veto(&board, &mut state, 2, true).is_err());
    game.resolve_quash(&board, &mut state, 0, false).unwrap();
    assert_eq!(game.pending_political_secret(), Some((index, 1, 0)));
    game.resolve_political_secret(1, true).unwrap();
    assert_eq!(game.pending_veto(), Some(2));
    assert!(game.political_secret_blocks(0));
    game.resolve_veto(&board, &mut state, 2, true).unwrap();
    assert_eq!(
        game.agenda.session.as_ref().unwrap().card.alias,
        second.alias
    );
    assert!(game.agenda.discard.iter().any(|c| c.alias == first.alias));
    assert_eq!(game.notes[index].holder, 0);
    assert!(!game.notes[index].in_play);
    assert!(!game.political_secret_blocks(0));
    assert!(!game.players[2].actions.iter().any(|c| c.alias == "veto4"));
    assert_eq!(game.pending_quash(), Some(0));
}

#[test]
fn wormhole_research_resolves_research_before_destroying_only_alpha_and_beta_ships() {
    use ti4_core::{
        hex::Hex,
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::{Kind, Location, Terrain},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let card = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "wormhole_research")
        .unwrap()
        .clone();
    game.agenda.deck.push(card);
    enter_agenda(&board, &mut state, &mut game);
    let alpha = Hex { q: 10, r: 0 };
    let gamma = Hex { q: 11, r: 0 };
    let mut ship = state
        .units
        .values()
        .find(|u| u.kind == Kind::Cruiser)
        .unwrap()
        .clone();
    state.units.clear();
    state.terrain.insert(
        alpha,
        Terrain {
            wormholes: ["ALPHA".into()].into(),
            ..Default::default()
        },
    );
    state.terrain.insert(
        gamma,
        Terrain {
            wormholes: ["GAMMA".into()].into(),
            ..Default::default()
        },
    );
    ship.id = 90000;
    ship.owner = 0;
    ship.location = Location::Space(alpha);
    state.units.insert(ship.id, ship.clone());
    ship.id = 90001;
    ship.owner = 1;
    ship.location = Location::Space(gamma);
    state.units.insert(ship.id, ship.clone());
    ship.id = 90002;
    ship.kind = Kind::Infantry;
    ship.location = Location::Cargo { carrier: 90000 };
    state.units.insert(ship.id, ship);
    for _ in 0..game.players.len() {
        let seat = game.agenda.current(game.speaker).unwrap();
        let planet = state
            .planet_owners
            .iter()
            .find(|(key, owner)| {
                **owner == seat && state.production.influence.get(*key).copied().unwrap_or(0) > 0
            })
            .unwrap()
            .0
             .1
            .clone();
        game.cast_vote(&mut state, &board, seat, Some("for"), &[planet].into())
            .unwrap();
    }
    let mut researchers = Vec::new();
    while let Some(ResolutionChoice::FreeResearch { seat, .. }) = game.pending_resolution() {
        let seat = *seat;
        researchers.push(seat);
        game.resolve_choice(&mut state, &board, seat, ResolutionDecision::Decline)
            .unwrap();
    }
    researchers.sort();
    assert_eq!(researchers, vec![0, 1]);
    assert!(state.units.contains_key(&90000));
    let Some(ResolutionChoice::WormholeCleanup { seat }) = game.pending_resolution() else {
        panic!("Expected cleanup")
    };
    let seat = *seat;
    game.resolve_choice(&mut state, &board, seat, ResolutionDecision::Place(true))
        .unwrap();
    assert!(!state.units.contains_key(&90000));
    assert!(!state.units.contains_key(&90002));
    assert!(state.units.contains_key(&90001));
}

#[test]
fn hacan_hero_waives_only_cost_and_is_purged_after_valid_production() {
    use ti4_core::{production::Order, tactical::Kind};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    game.players[seat].faction = "hacan".into();
    let (home, planet) = state
        .planet_owners
        .iter()
        .find_map(|((h, p), &owner)| {
            (owner == seat && state.production_capacity(seat, *h) >= 2).then_some((*h, p.clone()))
        })
        .unwrap();
    let activation = game.activate(&mut state, &board, home).unwrap();
    let order = Order {
        units: [(Kind::Infantry, 2)].into(),
        planet: Some(planet.clone()),
        hacan_hero: true,
        ground_placements: Vec::new(),
        ..Default::default()
    };
    assert!(game
        .produce_tactical(&mut state, &activation, &order, None)
        .is_err());
    game.players[seat]
        .scored_public
        .extend(["a".into(), "b".into(), "c".into()]);
    let mut invalid = order.clone();
    invalid.units.insert(Kind::Infantry, u16::MAX);
    assert!(game
        .produce_tactical(&mut state, &activation, &invalid, None)
        .is_err());
    assert!(game.can_use_hacan_hero(seat));
    assert!(state.quote_production(seat, home, &order).is_err());
    assert_eq!(
        game.produce_tactical(&mut state, &activation, &order, None)
            .unwrap()
            .len(),
        2
    );
    assert!(!game.can_use_hacan_hero(seat));
    assert!(!state.production.exhausted.contains(&(seat, planet)));
    assert!(game
        .produce_tactical(&mut state, &activation, &order, None)
        .is_err());
    game.finish_tactical(&mut state, activation).unwrap();
}

#[test]
fn old_agenda_directives_migrate_to_the_shared_resolution_queue() {
    use ti4_core::resolution::ResolutionChoice;
    let Some((board, state, mut game)) = setup() else {
        return;
    };
    game.resolutions
        .push_back(ResolutionChoice::CommanderActionCard { seat: 0 });
    game.resolutions
        .push_back(ResolutionChoice::PlaceMech { seat: 1 });
    let mut snapshot: serde_json::Value =
        serde_json::from_str(&ti4_core::save::encode(&board, &game, &state).unwrap()).unwrap();
    let game_json = snapshot["game"].as_object_mut().unwrap();
    let queue = game_json.remove("resolutions").unwrap();
    game_json["agenda"]
        .as_object_mut()
        .unwrap()
        .insert("directives".into(), queue);
    let (restored, restored_state) = ti4_core::save::decode(&board, &snapshot.to_string()).unwrap();
    assert_eq!(
        restored
            .resolutions
            .iter()
            .map(ResolutionChoice::seat)
            .collect::<Vec<_>>(),
        vec![0, 1]
    );
    let new_save: serde_json::Value =
        serde_json::from_str(&ti4_core::save::encode(&board, &restored, &restored_state).unwrap())
            .unwrap();
    assert!(new_save["game"]["agenda"].get("directives").is_none());
    assert_eq!(new_save["game"]["resolutions"].as_array().unwrap().len(), 2);
}

#[test]
fn sardakk_agent_triggers_at_tactical_end_and_the_active_player_places_infantry() {
    use ti4_core::{
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::Kind,
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let active = game.turns.active();
    let owner = (active + 1) % game.players.len();
    game.players[owner].faction = "sardakk".into();
    let (system, planet) = state
        .planet_owners
        .iter()
        .find_map(|((h, p), &s)| {
            (s == active && state.production_capacity(active, *h) > 0).then_some((*h, p.clone()))
        })
        .unwrap();
    let before = state
        .units
        .values()
        .filter(|u| u.owner == active && u.kind == Kind::Infantry)
        .count();
    let activation = game.activate(&mut state, &board, system).unwrap();
    game.finish_tactical(&mut state, activation).unwrap();
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::SardakkAgent { seat, target, .. }) if *seat == owner && *target == active)
    );
    assert!(game
        .resolve_choice(&mut state, &board, active, ResolutionDecision::Place(true))
        .is_err());
    game.resolve_choice(&mut state, &board, owner, ResolutionDecision::Place(true))
        .unwrap();
    assert!(game.pending_resolution().is_some());
    assert!(game
        .resolve_choice(
            &mut state,
            &board,
            active,
            ResolutionDecision::Planet(system, "invalid".into())
        )
        .is_err());
    game.resolve_choice(
        &mut state,
        &board,
        active,
        ResolutionDecision::Planet(system, planet),
    )
    .unwrap();
    assert_eq!(
        state
            .units
            .values()
            .filter(|u| u.owner == active && u.kind == Kind::Infantry)
            .count(),
        before + 2
    );
    assert!(game.pending_resolution().is_none());
}

#[test]
fn jolnar_hero_replaces_technologies_simultaneously_and_removes_old_effects() {
    use ti4_core::game::Component;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    game.players[seat].faction = "jolnar".into();
    state.technology.factions.insert(seat, "jolnar".into());
    game.players[seat]
        .scored_public
        .extend(["a".into(), "b".into(), "c".into()]);
    if !state.technology.has(seat, "st") {
        state.gain_technology(seat, "st").unwrap();
    }
    let to = state
        .technology_swap_targets(seat, "st")
        .into_iter()
        .next()
        .unwrap();
    let swap = ("st".to_string(), to.clone());
    assert!(game
        .component(
            &mut state,
            &board,
            Component::JolNarHero {
                replacements: vec![swap.clone(), swap.clone()]
            }
        )
        .is_err());
    assert!(game.can_use_jolnar_hero(&state, seat));
    assert!(state.technology.has(seat, "st"));
    game.component(
        &mut state,
        &board,
        Component::JolNarHero {
            replacements: vec![swap],
        },
    )
    .unwrap();
    assert!(!state.technology.has(seat, "st"));
    assert!(!state.production.sarween.contains(&seat));
    assert!(state.technology.has(seat, &to));
    assert!(!game.can_use_jolnar_hero(&state, seat));
}

#[test]
fn nekro_hero_destroys_only_other_players_units_on_the_chosen_planet() {
    use ti4_core::{
        game::Component,
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    game.players[seat].faction = "nekro".into();
    state.technology.factions.insert(seat, "nekro".into());
    game.players[seat]
        .scored_public
        .extend(["a".into(), "b".into(), "c".into()]);
    let key = state
        .technology
        .specialties
        .keys()
        .find(|key| !state.technologies_for_specialty(seat, key).is_empty())
        .unwrap()
        .clone();
    let ship = state
        .units
        .values_mut()
        .find(|u| u.owner == seat && u.kind.is_ship())
        .unwrap();
    ship.location = Location::Space(key.0);
    let enemy = state
        .units
        .values_mut()
        .find(|u| u.owner != seat && u.kind == Kind::Infantry)
        .unwrap();
    let enemy_id = enemy.id;
    enemy.location = Location::Planet {
        system: key.0,
        planet: key.1.clone(),
    };
    let tech = state.technologies_for_specialty(seat, &key)[0].clone();
    let before = state
        .production
        .trade_goods
        .get(&seat)
        .copied()
        .unwrap_or(0);
    let value = state.production.resources[&key] + state.production.influence[&key];
    assert!(game
        .component(
            &mut state,
            &board,
            Component::NekroHero {
                system: key.0,
                planet: key.1.clone(),
                technology: Some("invalid".into())
            }
        )
        .is_err());
    assert!(state.units.contains_key(&enemy_id));
    game.component(
        &mut state,
        &board,
        Component::NekroHero {
            system: key.0,
            planet: key.1,
            technology: Some(tech.clone()),
        },
    )
    .unwrap();
    assert!(!state.units.contains_key(&enemy_id));
    assert!(state.technology.has(seat, &tech));
    assert_eq!(state.production.trade_goods[&seat], before + value);
    assert!(!game.hero_unlocked(seat));
}

#[test]
fn yssaril_hero_reveals_one_card_per_player_then_takes_or_discards() {
    use ti4_core::{
        game::Component,
        resolution::{ResolutionChoice, ResolutionDecision},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let hero = game.turns.active();
    let others: Vec<_> = (0..game.players.len()).filter(|&s| s != hero).collect();
    assert!(others.len() >= 2);
    game.players[hero].faction = "yssaril".into();
    game.players[hero]
        .scored_public
        .extend(["a".into(), "b".into(), "c".into()]);
    for (i, &seat) in others.iter().enumerate() {
        game.players[seat].actions = (0..4)
            .map(|n| rider_card(&format!("test_{i}_{n}")))
            .collect();
    }
    game.component(&mut state, &board, Component::YssarilHero)
        .unwrap();
    for &seat in &others {
        assert!(
            matches!(game.pending_resolution(), Some(ResolutionChoice::YssarilShow { seat: s, .. }) if *s == seat)
        );
        game.resolve_choice(&mut state, &board, seat, ResolutionDecision::ShowAction(1))
            .unwrap();
    }
    game.resolve_choice(&mut state, &board, hero, ResolutionDecision::Place(true))
        .unwrap();
    assert!(game.players[hero]
        .actions
        .iter()
        .any(|c| c.alias == "test_0_1"));
    game.resolve_choice(&mut state, &board, hero, ResolutionDecision::Place(false))
        .unwrap();
    assert_eq!(game.players[others[1]].actions.len(), 1);
    assert!(game.pending_resolution().is_none());
    assert!(!game.hero_unlocked(hero));
}

#[test]
fn empyrean_hero_places_frontiers_and_explores_only_with_its_ships() {
    use ti4_core::game::Component;
    use ti4_core::tactical::{Kind, Location};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    game.players[seat].faction = "empyrean".into();
    game.players[seat]
        .scored_public
        .extend(["a".into(), "b".into(), "c".into()]);
    let mut empty = state.frontier.iter().copied();
    let occupied = empty.next().unwrap();
    let unoccupied = empty.next().unwrap();
    state.frontier.clear();
    let ship = state
        .units
        .values_mut()
        .find(|u| u.owner == seat && u.kind == Kind::Carrier)
        .unwrap();
    ship.location = Location::Space(occupied);
    let count = game.exploration.pending.len();
    game.component(&mut state, &board, Component::EmpyreanHero)
        .unwrap();
    assert!(!state.frontier.contains(&occupied));
    assert!(state.frontier.contains(&unoccupied));
    assert!(state
        .frontier
        .iter()
        .all(|h| state.planets.get(h).is_none_or(|p| p.is_empty())));
    assert_eq!(game.exploration.pending.len(), count + 1);
    assert_eq!(game.exploration.pending.back().unwrap().system, occupied);
    assert!(!game.hero_unlocked(seat));
}

#[test]
fn letnev_hero_ignores_fleet_limits_only_for_the_current_round() {
    use ti4_core::game::Component;
    use ti4_core::tactical::{Kind, Location};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    game.players[seat].faction = "letnev".into();
    game.players[seat]
        .scored_public
        .extend(["a".into(), "b".into(), "c".into()]);
    let carrier = state
        .units
        .values()
        .find(|u| u.owner == seat && u.kind == Kind::Carrier)
        .unwrap()
        .clone();
    let Location::Space(system) = carrier.location else {
        panic!()
    };
    game.component(&mut state, &board, Component::LetnevHero)
        .unwrap();
    for id in 91000..91008 {
        let mut ship = carrier.clone();
        ship.id = id;
        ship.location = Location::Space(system);
        state.units.insert(id, ship);
    }
    assert_eq!(state.fleet_limit(seat), u16::MAX);
    assert!(state.fleet_violation().is_none());
    loop {
        let active = game.turns.active();
        if game.turns.actions_taken() == 0 {
            if let Some(card) = game
                .turns
                .cards(active)
                .unwrap()
                .iter()
                .copied()
                .find(|&c| !game.turns.used(active, c))
            {
                game.turns.use_strategy(card, false).unwrap();
            }
        }
        // Other players' turns cannot finish with a fleet violation, which is still ignored for Letnev.
        game.end_turn(&mut state).unwrap();
        if game.turns.phase() == &Phase::Status {
            break;
        }
    }
    game.finish_status(&mut state).unwrap();
    assert!(!game.hero_unlocked(seat));
    assert!(state.fleet_violation().is_some());
}

#[test]
fn nomad_hero_allows_only_flagship_to_leave_activated_systems_until_status() {
    use ti4_core::game::Component;
    use ti4_core::tactical::{Kind, Location};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    game.players[seat].faction = "nomad".into();
    game.players[seat]
        .scored_public
        .extend(["a".into(), "b".into(), "c".into()]);
    let carrier = state
        .units
        .values()
        .find(|u| u.owner == seat && u.kind == Kind::Carrier)
        .unwrap()
        .clone();
    let Location::Space(origin) = carrier.location else {
        panic!()
    };
    let target = board.neighbors(origin).next().unwrap().position;
    let mut flagship = carrier.clone();
    flagship.id = 90000;
    flagship.kind = Kind::Flagship;
    state.units.insert(flagship.id, flagship);
    state.production.fleet_supply.insert(seat, 6);
    state.tokens.entry(origin).or_default().insert(seat);
    let abilities = state.technology.movement(seat);
    assert!(state
        .route(&board, 90000, target, &abilities, false)
        .is_none());
    game.component(&mut state, &board, Component::NomadHero)
        .unwrap();
    assert!(state
        .route(&board, 90000, target, &abilities, false)
        .is_some());
    assert!(state
        .route(&board, carrier.id, target, &abilities, false)
        .is_none());
    let infantry = state
        .units
        .values()
        .find(|u| {
            u.owner == seat
                && u.kind == Kind::Infantry
                && matches!(u.location, Location::Planet { system, .. } if system == origin)
        })
        .unwrap()
        .id;
    let mut activation = state.activate(&board, seat, target).unwrap();
    state
        .move_ship(
            &board,
            &mut activation,
            90000,
            &[infantry],
            &abilities,
            false,
        )
        .unwrap();
    assert_eq!(
        state.units[&infantry].location,
        Location::Cargo { carrier: 90000 }
    );
    activation.cancel(&mut state);
    assert!(!game.can_use_nomad_hero(&state, seat));
    loop {
        let active = game.turns.active();
        if game.turns.actions_taken() == 0 {
            if let Some(card) = game
                .turns
                .cards(active)
                .unwrap()
                .iter()
                .copied()
                .find(|&c| !game.turns.used(active, c))
            {
                game.turns.use_strategy(card, false).unwrap();
            }
        }
        game.end_turn(&mut state).unwrap();
        if game.turns.phase() == &Phase::Status {
            break;
        }
    }
    game.finish_status(&mut state).unwrap();
    assert!(state.nomad_hero_active.is_empty());
    assert!(!game.hero_unlocked(seat));
}

#[test]
fn saar_hero_destroys_only_enemy_infantry_and_fighters_adjacent_to_a_dock() {
    use ti4_core::game::Component;
    use ti4_core::tactical::{Kind, Location};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    let other = (seat + 1) % game.players.len();
    game.players[seat].faction = "saar".into();
    game.players[seat]
        .scored_public
        .extend(["a".into(), "b".into(), "c".into()]);
    let dock = state
        .units
        .values()
        .find(|u| u.owner == seat && u.kind == Kind::SpaceDock)
        .unwrap();
    let system = match dock.location {
        Location::Space(h) | Location::Planet { system: h, .. } => h,
        _ => panic!(),
    };
    let target = board.neighbors(system).next().unwrap().position;
    let mut unit = state
        .units
        .values()
        .find(|u| u.owner == other && u.kind == Kind::Infantry)
        .unwrap()
        .clone();
    unit.id = 90001;
    unit.location = Location::Space(target);
    state.units.insert(unit.id, unit.clone());
    unit.id = 90002;
    unit.kind = Kind::Fighter;
    state.units.insert(unit.id, unit.clone());
    unit.id = 90003;
    unit.kind = Kind::Mech;
    state.units.insert(unit.id, unit.clone());
    unit.id = 90004;
    unit.kind = Kind::Infantry;
    unit.owner = seat;
    state.units.insert(unit.id, unit);
    assert!(game
        .saar_hero_targets(&state, &board, seat)
        .contains(&target));
    game.component(&mut state, &board, Component::SaarHero { system: target })
        .unwrap();
    assert!(!state.units.contains_key(&90001) && !state.units.contains_key(&90002));
    assert!(state.units.contains_key(&90003) && state.units.contains_key(&90004));
    assert!(!game.hero_unlocked(seat));
}

#[test]
fn sol_hero_removes_only_its_tokens_and_stays_purged_after_loading() {
    use ti4_core::game::Component;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    let other = (seat + 1) % game.players.len();
    game.players[seat].faction = "sol".into();
    let system = board.tiles().next().unwrap().position;
    state
        .tokens
        .entry(system)
        .or_default()
        .extend([seat, other]);
    assert!(!game.can_use_sol_hero(&state, seat));
    assert!(game
        .component(&mut state, &board, Component::SolHero)
        .is_err());
    game.players[seat]
        .scored_public
        .extend(["a".into(), "b".into(), "c".into()]);
    assert!(game.can_use_sol_hero(&state, seat));
    game.component(&mut state, &board, Component::SolHero)
        .unwrap();
    assert!(!state.tokens.values().any(|tokens| tokens.contains(&seat)));
    assert!(state.tokens[&system].contains(&other));
    let save = ti4_core::save::encode(&board, &game, &state).unwrap();
    let (loaded, mut loaded_state) = ti4_core::save::decode(&board, &save).unwrap();
    loaded_state.tokens.entry(system).or_default().insert(seat);
    assert!(!loaded.hero_unlocked(seat));
    assert!(!loaded.can_use_sol_hero(&loaded_state, seat));
}

#[test]
fn naaz_agent_explores_the_ending_players_planet_and_exhausts_only_when_used() {
    use ti4_core::resolution::{ResolutionChoice, ResolutionDecision};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let active = game.turns.active();
    let naaz = (active + 1) % game.players.len();
    game.players[naaz].faction = "naaz".into();
    let planet = state
        .planet_info
        .iter()
        .find_map(|(key, info)| {
            (!board.is_home_system(key.0)
                && info.trait_name.as_ref().is_some_and(|t| !t.is_empty())
                && !info.blocked)
                .then(|| key.clone())
        })
        .unwrap();
    state.planet_owners.insert(planet.clone(), active);
    let card = game.turns.cards(active).unwrap()[0];
    game.turns.use_strategy(card, false).unwrap();
    game.end_turn(&mut state).unwrap();
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::NaazAgent { seat, target }) if *seat == naaz && *target == active)
    );
    let mut declined = game.clone();
    let mut declined_state = state.clone();
    declined
        .resolve_choice(
            &mut declined_state,
            &board,
            naaz,
            ResolutionDecision::Decline,
        )
        .unwrap();
    let next_active = declined.turns.active();
    declined_state
        .planet_owners
        .insert(planet.clone(), next_active);
    let card = declined.turns.cards(next_active).unwrap()[0];
    declined.turns.use_strategy(card, false).unwrap();
    declined.end_turn(&mut declined_state).unwrap();
    assert!(
        matches!(declined.pending_resolution(), Some(ResolutionChoice::NaazAgent { seat, target }) if *seat == naaz && *target == next_active)
    );
    assert!(game
        .resolve_choice(
            &mut state,
            &board,
            naaz,
            ResolutionDecision::Planet(planet.0, "invalid".into())
        )
        .is_err());
    let count = game.exploration.pending.len();
    game.resolve_choice(
        &mut state,
        &board,
        naaz,
        ResolutionDecision::Planet(planet.0, planet.1),
    )
    .unwrap();
    assert!(game.exploration.pending.len() > count || !game.exploration.trait_choices.is_empty());
    assert!(game.pending_resolution().is_none());
}

#[test]
fn arborec_agent_allows_the_ship_owner_to_replace_with_an_eligible_ship() {
    use ti4_core::resolution::ResolutionDecision;
    use ti4_core::tactical::Kind;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let owner = game.turns.active();
    let target = (owner + 1) % game.players.len();
    game.players[owner].faction = "arborec".into();
    let ship = state
        .units
        .values()
        .find(|u| u.owner == target && u.kind == Kind::Carrier)
        .unwrap()
        .id;
    let location = state.units[&ship].location.clone();
    assert!(game
        .arborec_replacements(&state, ship)
        .contains(&Kind::Dreadnought));
    let actions = game.turns.actions_taken();
    assert!(game.use_arborec_agent(&state, owner, u64::MAX).is_err());
    game.use_arborec_agent(&state, owner, ship).unwrap();
    assert_eq!(game.turns.actions_taken(), actions + 1);
    let mut declined = game.clone();
    let mut declined_state = state.clone();
    declined
        .resolve_choice(
            &mut declined_state,
            &board,
            target,
            ResolutionDecision::Decline,
        )
        .unwrap();
    assert!(declined_state.units.contains_key(&ship));
    assert!(game
        .resolve_choice(
            &mut state,
            &board,
            owner,
            ResolutionDecision::ReplaceShip(Kind::Dreadnought)
        )
        .is_err());
    assert!(game
        .resolve_choice(
            &mut state,
            &board,
            target,
            ResolutionDecision::ReplaceShip(Kind::WarSun)
        )
        .is_err());
    game.resolve_choice(
        &mut state,
        &board,
        target,
        ResolutionDecision::ReplaceShip(Kind::Dreadnought),
    )
    .unwrap();
    assert!(!state.units.contains_key(&ship));
    assert!(state
        .units
        .values()
        .any(|u| u.owner == target && u.kind == Kind::Dreadnought && u.location == location));
    assert!(!game.can_use_arborec_agent(&state, owner));
}

#[test]
fn nekro_agent_offers_an_optional_exchange_without_consuming_an_action() {
    use ti4_core::resolution::{ResolutionDecision, TokenPool};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let owner = game.turns.active();
    let target = (owner + 1) % game.players.len();
    game.players[owner].faction = "nekro".into();
    game.players[target].actions.push(rider_card("test_card"));
    let card_index = game.players[target].actions.len() - 1;
    assert!(game.can_use_nekro_agent(&state, owner));
    assert!(game.use_nekro_agent(&state, owner, usize::MAX).is_err());
    let actions = game.turns.actions_taken();
    game.use_nekro_agent(&state, owner, target).unwrap();
    assert!(!game.can_act(&state));
    let mut token_game = game.clone();
    let mut token_state = state.clone();
    let strategic = token_game.players[target].strategic;
    let goods = state
        .production
        .trade_goods
        .get(&target)
        .copied()
        .unwrap_or(0);
    assert!(game
        .resolve_choice(
            &mut state,
            &board,
            target,
            ResolutionDecision::DiscardAction(usize::MAX)
        )
        .is_err());
    game.resolve_choice(
        &mut state,
        &board,
        target,
        ResolutionDecision::DiscardAction(card_index),
    )
    .unwrap();
    assert_eq!(state.production.trade_goods[&target], goods + 2);
    assert_eq!(game.turns.actions_taken(), actions);
    assert!(!game.can_use_nekro_agent(&state, owner));
    token_game
        .resolve_choice(
            &mut token_state,
            &board,
            target,
            ResolutionDecision::Token(TokenPool::Strategic),
        )
        .unwrap();
    assert_eq!(token_game.players[target].strategic, strategic - 1);
    assert_eq!(token_state.production.trade_goods[&target], goods + 2);
}

#[test]
fn action_riders_predict_in_order_and_sanction_allows_voting() {
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    enter_agenda(&board, &mut state, &mut game);
    let card = game
        .agenda
        .session
        .iter()
        .map(|s| &s.card)
        .chain(game.agenda.deck.iter())
        .find(|c| c.alias == "travel_ban")
        .unwrap()
        .clone();
    game.agenda.session.as_mut().unwrap().card = card;
    let rider = game.speaker;
    let voter = (rider + 1) % game.players.len();
    game.players[rider]
        .actions
        .extend([rider_card("sanction"), rider_card("trade_rider")]);
    assert_eq!(game.pending_action_rider(), Some(rider));
    assert!(game
        .cast_vote(&mut state, &board, voter, None, &Default::default())
        .is_err());
    assert!(game
        .play_action_rider(&state, rider, Some(("trade_rider", "invalid")))
        .is_err());
    game.play_action_rider(&state, rider, Some(("sanction", "for")))
        .unwrap();
    assert!(game.agenda.session.as_ref().unwrap().order.contains(&rider));
    game.play_action_rider(&state, rider, Some(("trade_rider", "for")))
        .unwrap();
    assert!(!game.agenda.session.as_ref().unwrap().order.contains(&rider));
    assert_eq!(game.pending_action_rider(), None);
    let goods = state
        .production
        .trade_goods
        .get(&rider)
        .copied()
        .unwrap_or(0);
    let fleet = state.production.fleet_supply[&voter];
    let planet = state
        .planet_owners
        .iter()
        .find_map(|(key, &owner)| {
            (owner == voter && state.production.influence.get(key).copied().unwrap_or(0) > 0)
                .then(|| key.1.clone())
        })
        .unwrap();
    while game.agenda.session.as_ref().is_some_and(|s| s.number == 1) {
        let seat = game.agenda.current(game.speaker).unwrap();
        let vote = if seat == voter { Some("for") } else { None };
        let planets = if seat == voter {
            [planet.clone()].into()
        } else {
            Default::default()
        };
        game.cast_vote(&mut state, &board, seat, vote, &planets)
            .unwrap();
    }
    assert_eq!(state.production.trade_goods[&rider], goods + 5);
    assert_eq!(
        state.production.fleet_supply[&voter],
        fleet.saturating_sub(1)
    );
}

#[test]
fn action_rider_rewards_require_valid_placement_and_command_allocation() {
    use ti4_core::resolution::{ResolutionChoice, ResolutionDecision};
    use ti4_core::tactical::Kind;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    enter_agenda(&board, &mut state, &mut game);
    game.agenda.session.as_mut().unwrap().card = game
        .agenda
        .session
        .iter()
        .map(|s| &s.card)
        .chain(game.agenda.deck.iter())
        .find(|c| c.alias == "travel_ban")
        .unwrap()
        .clone();
    let rider = game.speaker;
    let extra_planet = state
        .planet_info
        .keys()
        .find(|(h, p)| !board.is_home_system(*h) && p != "mr")
        .unwrap()
        .clone();
    state.planet_owners.insert(extra_planet, rider);
    game.players[rider]
        .actions
        .extend([rider_card("const_rider"), rider_card("lead_rider")]);
    for alias in ["const_rider", "lead_rider"] {
        assert_eq!(game.pending_action_rider(), Some(rider));
        game.play_action_rider(&state, rider, Some((alias, "for")))
            .unwrap();
    }
    let voter = game.agenda.current(game.speaker).unwrap();
    let planet = state
        .planet_owners
        .iter()
        .find_map(|(key, &owner)| {
            (owner == voter && state.production.influence.get(key).copied().unwrap_or(0) > 0)
                .then(|| key.1.clone())
        })
        .unwrap();
    while game.agenda.session.as_ref().is_some_and(|s| s.number == 1) {
        let seat = game.agenda.current(game.speaker).unwrap();
        game.cast_vote(
            &mut state,
            &board,
            seat,
            (seat == voter).then_some("for"),
            &if seat == voter {
                [planet.clone()].into()
            } else {
                Default::default()
            },
        )
        .unwrap();
    }
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::RiderUnit { seat, kind: Kind::SpaceDock }) if *seat == rider)
    );
    let target = game
        .rider_unit_targets(&state, rider, Kind::SpaceDock)
        .into_iter()
        .next()
        .unwrap();
    let ti4_core::tactical::Location::Planet { system, planet } = target else {
        panic!()
    };
    assert!(game
        .resolve_choice(
            &mut state,
            &board,
            rider,
            ResolutionDecision::Allocation(Default::default())
        )
        .is_err());
    game.resolve_choice(
        &mut state,
        &board,
        rider,
        ResolutionDecision::Planet(system, planet),
    )
    .unwrap();
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::RiderCommands { seat, count: 3 }) if *seat == rider)
    );
    assert!(game
        .resolve_choice(
            &mut state,
            &board,
            rider,
            ResolutionDecision::Allocation(Default::default())
        )
        .is_err());
    game.resolve_choice(
        &mut state,
        &board,
        rider,
        ResolutionDecision::Allocation(Allocation {
            tactical: 3,
            ..Default::default()
        }),
    )
    .unwrap();
    assert!(game.pending_resolution().is_none());
}

#[test]
fn keleres_rider_prevents_voting_and_returns_after_resolution() {
    use std::collections::BTreeSet;
    use ti4_core::promissory::{Kind, Note};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    game.notes.push(Note {
        kind: Kind::KeleresRider,
        owner: 0,
        holder: 1,
        in_play: false,
        attached_planet: None,
    });
    let card = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "revolution")
        .unwrap()
        .clone();
    game.agenda.deck = vec![card.clone(), card];
    enter_agenda(&board, &mut state, &mut game);
    let (index, holder) = game.pending_keleres_rider().unwrap();
    assert_eq!(holder, 1);
    assert!(game.predict_keleres_rider(&state, 0, Some("for")).is_err());
    assert!(game
        .predict_keleres_rider(&state, 1, Some("invalid"))
        .is_err());
    let current = game.agenda.current(game.speaker).unwrap();
    assert!(game
        .cast_vote(&mut state, &board, current, None, &BTreeSet::new())
        .is_err());
    game.predict_keleres_rider(&state, 1, Some("for")).unwrap();
    assert!(!game.agenda.session.as_ref().unwrap().order.contains(&1));
    let goods = state.production.trade_goods.get(&1).copied().unwrap_or(0);
    let actions = game.players[1].actions.len();
    while let Some(seat) = game.agenda.current(game.speaker) {
        let planet = state
            .planet_owners
            .iter()
            .find(|(_, &owner)| owner == seat)
            .unwrap()
            .0
            .clone();
        state.production.influence.insert(planet.clone(), 1);
        let planets = if seat == 0 {
            [planet.1].into()
        } else {
            BTreeSet::new()
        };
        game.cast_vote(
            &mut state,
            &board,
            seat,
            (seat == 0).then_some("for"),
            &planets,
        )
        .unwrap();
        if game.agenda.session.as_ref().is_some_and(|s| s.number == 2) {
            break;
        }
    }
    assert_eq!(game.notes[index].holder, 0);
    assert_eq!(state.production.trade_goods[&1], goods + 2);
    assert_eq!(game.players[1].actions.len(), actions + 1);
}

#[test]
fn xxcha_agent_readies_an_exhausted_planet_and_can_remove_infantry() {
    use ti4_core::tactical::{Kind, Location};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    game.players[seat].faction = "xxcha".into();
    let infantry = state
        .units
        .values()
        .find(|u| u.owner == seat && u.kind == Kind::Infantry)
        .unwrap()
        .clone();
    let Location::Planet { system, planet } = infantry.location else {
        panic!("Infantry must be on a planet")
    };
    let target = (system, planet.clone());
    assert!(!game.can_use_xxcha_agent(&state, seat));
    state.production.exhausted.insert((seat, planet.clone()));
    assert!(game.can_use_xxcha_agent(&state, seat));
    assert!(game
        .xxcha_agent_infantry(&state, &board, seat, &target)
        .contains(&infantry.id));
    assert!(game
        .use_xxcha_agent(&mut state, &board, seat, target.clone(), Some(u64::MAX))
        .is_err());
    assert!(state.production.exhausted.contains(&(seat, planet.clone())));
    game.use_xxcha_agent(&mut state, &board, seat, target, Some(infantry.id))
        .unwrap();
    assert!(!state.production.exhausted.contains(&(seat, planet)));
    assert!(!state.units.contains_key(&infantry.id));
    assert_eq!(game.turns.actions_taken(), 1);
    assert!(!game.can_use_xxcha_agent(&state, seat));
}

#[test]
fn xxcha_hero_combines_spending_after_status_scoring() {
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let seat = 0;
    game.players[seat].faction = "xxcha".into();
    game.players[seat].scored_public = ["a".into(), "b".into(), "c".into()].into();
    let planet = state
        .planet_owners
        .iter()
        .find(|(_, &owner)| owner == seat)
        .unwrap()
        .0
        .clone();
    state.production.resources.insert(planet.clone(), 2);
    state.production.influence.insert(planet.clone(), 3);
    assert_eq!(state.production.planet_value(seat, &planet, false), Some(2));
    assert_eq!(state.production.planet_value(seat, &planet, true), Some(3));
    enter_agenda(&board, &mut state, &mut game);
    assert_eq!(state.production.planet_value(seat, &planet, false), Some(5));
    assert_eq!(state.production.planet_value(seat, &planet, true), Some(5));
    assert_eq!(
        state
            .production
            .planet_value((seat + 1) % 3, &planet, false),
        Some(2)
    );
    assert_eq!(state.production.resources[&planet], 2);
    assert_eq!(state.production.influence[&planet], 3);
    let encoded = ti4_core::save::encode(&board, &game, &state).unwrap();
    let (_, restored) = ti4_core::save::decode(&board, &encoded).unwrap();
    assert_eq!(
        restored.production.planet_value(seat, &planet, true),
        Some(5)
    );
}

#[test]
fn committee_formation_can_elect_a_player_without_voting() {
    use ti4_core::agenda::Law;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let committee = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "committee")
        .unwrap()
        .clone();
    let minister = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "minister_policy")
        .unwrap()
        .clone();
    game.agenda.laws.push(Law {
        card: committee,
        target: "player:1".into(),
    });
    game.agenda.deck = vec![minister.clone(), minister];
    enter_agenda(&board, &mut state, &mut game);
    assert_eq!(game.pending_committee(), Some(1));
    let current = game.agenda.current(game.speaker).unwrap();
    assert!(game
        .cast_vote(&mut state, &board, current, None, &Default::default())
        .is_err());
    let mut declined = game.clone();
    let mut declined_state = state.clone();
    declined
        .resolve_committee(&mut declined_state, &board, 1, None)
        .unwrap();
    assert!(declined.pending_committee().is_none());
    assert!(declined.agenda.has_law("committee"));
    assert!(game
        .resolve_committee(&mut state, &board, 0, Some(2))
        .is_err());
    game.resolve_committee(&mut state, &board, 1, Some(2))
        .unwrap();
    assert!(!game.agenda.has_law("committee"));
    assert!(game.agenda.owned_by("minister_policy", 2));
    assert_eq!(game.agenda.session.as_ref().unwrap().number, 2);
}

#[test]
fn ixthian_artifact_resolves_both_rolls_and_research_prerequisites() {
    use ti4_core::{
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::Location,
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let artifact = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "artifact")
        .unwrap()
        .clone();
    let next = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "revolution")
        .unwrap()
        .clone();
    game.agenda.deck = vec![next, artifact];
    enter_agenda(&board, &mut state, &mut game);
    for success in [false, true] {
        let mut g = game.clone();
        let mut s = state.clone();
        loop {
            let mut probe = g.clone();
            if (probe.roll_d10() >= 6) == success {
                break;
            }
            g.roll_d10();
        }
        let mecatol = s
            .planets
            .iter()
            .find_map(|(&h, p)| p.contains("mr").then_some(h))
            .unwrap();
        let adjacent = mecatol
            .neighbors()
            .into_iter()
            .find(|&h| board.get(h).is_some())
            .unwrap();
        let mut unit = s.units.values().next().unwrap().clone();
        unit.owner = 0;
        unit.location = Location::Space(mecatol);
        unit.id = 9000;
        s.units.insert(unit.id, unit.clone());
        for id in 9001..=9004 {
            unit.id = id;
            unit.location = Location::Space(adjacent);
            s.units.insert(id, unit.clone());
        }
        while let Some(seat) = g.agenda.current(g.speaker) {
            let planet = s
                .planet_owners
                .iter()
                .find(|(_, &owner)| owner == seat)
                .unwrap()
                .0
                .clone();
            s.production.influence.insert(planet.clone(), 1);
            let first = g.agenda.session.as_ref().unwrap().votes.is_empty();
            g.cast_vote(
                &mut s,
                &board,
                seat,
                first.then_some("for"),
                &if first {
                    [planet.1].into()
                } else {
                    Default::default()
                },
            )
            .unwrap();
            if g.agenda.artifact_roll.is_some() {
                break;
            }
        }
        assert_eq!(g.agenda.artifact_roll.unwrap() >= 6, success);
        if success {
            assert!(matches!(
                g.pending_resolution(),
                Some(ResolutionChoice::FreeResearch { remaining: 2, .. })
            ));
            let seat = g.pending_resolution().unwrap().seat();
            assert!(g
                .resolve_choice(
                    &mut s,
                    &board,
                    seat,
                    ResolutionDecision::Research {
                        alias: "not-a-tech".into(),
                        specialties: vec![],
                        aida: false,
                    }
                )
                .is_err());
            let (alias, specialties, aida) = s.find_research_plan(seat).unwrap();
            g.resolve_choice(
                &mut s,
                &board,
                seat,
                ResolutionDecision::Research {
                    alias: alias.clone(),
                    specialties,
                    aida,
                },
            )
            .unwrap();
            assert!(s.technology.has(seat, &alias));
            assert!(matches!(
                g.pending_resolution(),
                Some(ResolutionChoice::FreeResearch { remaining: 1, .. })
            ));
            g.resolve_choice(&mut s, &board, seat, ResolutionDecision::Decline)
                .unwrap();
        } else {
            assert!(!s.units.contains_key(&9000));
            assert!(matches!(
                g.pending_resolution(),
                Some(ResolutionChoice::DestroyInSystem { remaining: 3, .. })
            ));
            for _ in 0..3 {
                let Some(ResolutionChoice::DestroyInSystem { seat, system, .. }) =
                    g.pending_resolution().cloned()
                else {
                    panic!("Missing destruction")
                };
                let id = g
                    .directive_system_units(&s, seat, system)
                    .into_iter()
                    .find(|id| *id >= 9001)
                    .unwrap();
                g.resolve_choice(&mut s, &board, seat, ResolutionDecision::Unit(id))
                    .unwrap();
            }
            assert_eq!(
                (9001..=9004).filter(|id| s.units.contains_key(id)).count(),
                1
            );
        }
    }
}

#[test]
fn colonial_redistribution_elects_only_controlled_nonhome_planets() {
    use ti4_core::{
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let card = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "redistribution")
        .unwrap()
        .clone();
    let next = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "revolution")
        .unwrap()
        .clone();
    game.agenda.deck = vec![next, card];
    let key = state
        .planets
        .iter()
        .filter(|(h, _)| !board.is_home_system(**h))
        .flat_map(|(h, planets)| {
            planets
                .iter()
                .filter(|p| p.as_str() != "mr")
                .map(move |p| (*h, p.clone()))
        })
        .next()
        .unwrap();
    state.planet_owners.insert(key.clone(), 0);
    let mut unit = state
        .units
        .values()
        .find(|u| u.kind == Kind::Infantry)
        .unwrap()
        .clone();
    unit.id = 9000;
    unit.owner = 0;
    unit.location = Location::Planet {
        system: key.0,
        planet: key.1.clone(),
    };
    state.units.insert(unit.id, unit);
    game.players[0].points = 3;
    game.players[1].points = 1;
    game.players[2].points = 1;
    enter_agenda(&board, &mut state, &mut game);
    let options = game.agenda_options(&state);
    assert!(options
        .iter()
        .any(|(id, _)| *id == format!("planet:{}", key.1)));
    assert!(options.iter().all(|(id, _)| {
        let p = id.strip_prefix("planet:").unwrap();
        p != "mr"
            && state
                .planet_owners
                .keys()
                .any(|(h, name)| name == p && !board.is_home_system(*h))
    }));
    while let Some(seat) = game.agenda.current(game.speaker) {
        let planet = state
            .planet_owners
            .iter()
            .find(|(_, &owner)| owner == seat)
            .unwrap()
            .0
            .clone();
        state.production.influence.insert(planet.clone(), 1);
        let first = game.agenda.session.as_ref().unwrap().votes.is_empty();
        game.cast_vote(
            &mut state,
            &board,
            seat,
            first.then_some(format!("planet:{}", key.1)).as_deref(),
            &if first {
                [planet.1].into()
            } else {
                Default::default()
            },
        )
        .unwrap();
        if game.pending_resolution().is_some() {
            break;
        }
    }
    assert!(!state.units.contains_key(&9000));
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::RedistributionChoose { seat: 0, .. })
    ));
    assert_eq!(game.redistribution_candidates(), vec![1, 2]);
    assert!(game
        .resolve_choice(&mut state, &board, 0, ResolutionDecision::Player(0))
        .is_err());
    game.resolve_choice(&mut state, &board, 0, ResolutionDecision::Player(1))
        .unwrap();
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::RedistributionPlace { seat: 1, .. })
    ));
    let (mut declined_game, mut declined_state) = (game.clone(), state.clone());
    declined_game
        .resolve_choice(
            &mut declined_state,
            &board,
            1,
            ResolutionDecision::Place(false),
        )
        .unwrap();
    assert_eq!(declined_state.planet_owners[&key], 0);
    game.resolve_choice(&mut state, &board, 1, ResolutionDecision::Place(true))
        .unwrap();
    assert_eq!(state.planet_owners[&key], 1);
    assert!(state.production.exhausted.contains(&(1, key.1.clone())));
    assert!(state.units.values().any(|u| u.owner == 1
        && u.kind == Kind::Infantry
        && u.location
            == (Location::Planet {
                system: key.0,
                planet: key.1.clone()
            })));
}

#[test]
fn redistribution_without_an_eligible_planet_is_discarded_on_reveal() {
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let redistribution = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "redistribution")
        .unwrap()
        .clone();
    let next = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "revolution")
        .unwrap()
        .clone();
    game.agenda.deck = vec![next, redistribution];
    enter_agenda(&board, &mut state, &mut game);
    assert_eq!(
        game.agenda.session.as_ref().unwrap().card.alias,
        "revolution"
    );
    assert!(game
        .agenda
        .discard
        .iter()
        .any(|c| c.alias == "redistribution"));
}

#[test]
fn classified_document_leaks_converts_a_scored_secret_and_preserves_scoring() {
    use ti4_core::game::Card;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let classified = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "classified")
        .unwrap()
        .clone();
    let next = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "revolution")
        .unwrap()
        .clone();
    game.agenda.deck = vec![next, classified];
    game.players[0].scored_secrets.push(Card {
        alias: "fsn".into(),
        name: "Form a Spy Network".into(),
        text: String::new(),
        points: 1,
        phase: "Status".into(),
        source: "base".into(),
    });
    game.players[0].points = 1;
    enter_agenda(&board, &mut state, &mut game);
    assert_eq!(
        game.agenda_options(&state),
        vec![("secret:fsn".into(), "Form a Spy Network".into())]
    );
    while let Some(seat) = game.agenda.current(game.speaker) {
        let planet = state
            .planet_owners
            .iter()
            .find(|(_, &o)| o == seat)
            .unwrap()
            .0
            .clone();
        state.production.influence.insert(planet.clone(), 1);
        let first = game.agenda.session.as_ref().unwrap().votes.is_empty();
        game.cast_vote(
            &mut state,
            &board,
            seat,
            first.then_some("secret:fsn"),
            &if first {
                [planet.1].into()
            } else {
                Default::default()
            },
        )
        .unwrap();
        if game.agenda.has_law("classified") {
            break;
        }
    }
    assert!(game.players[0].scored_secrets.is_empty());
    assert!(game.players[0].scored_public.contains("leak:fsn"));
    assert_eq!(game.players[0].points, 1);
    assert!(game.public.iter().any(|c| c.alias == "leak:fsn"));
    state.production.exhausted.clear();
    while game.agenda.session.is_some() {
        let seat = game.agenda.current(game.speaker).unwrap();
        if game.agenda.session.as_ref().unwrap().tied.is_empty() {
            let planet = state
                .planet_owners
                .iter()
                .find(|(_, &o)| o == seat)
                .unwrap()
                .0
                .clone();
            state.production.influence.insert(planet.clone(), 1);
            let first = game.agenda.session.as_ref().unwrap().votes.is_empty();
            game.cast_vote(
                &mut state,
                &board,
                seat,
                first.then_some("for"),
                &if first {
                    [planet.1].into()
                } else {
                    Default::default()
                },
            )
            .unwrap();
        } else {
            game.break_agenda_tie(&mut state, &board, seat, "for")
                .unwrap();
        }
    }
    for card in [1, 2, 3, 4, 5, 6] {
        game.pick(card).unwrap();
    }
    loop {
        let seat = game.turns.active();
        if let Some(card) = game
            .turns
            .cards(seat)
            .unwrap()
            .iter()
            .copied()
            .find(|&c| !game.turns.used(seat, c))
        {
            game.turns.use_strategy(card, false).unwrap();
        }
        game.end_turn(&mut state).unwrap();
        if game.turns.phase() == &Phase::Status {
            break;
        }
    }
    for i in 0..5 {
        game.players[1].actions.push(Card {
            alias: format!("test{i}"),
            name: format!("Card {i}"),
            text: String::new(),
            points: 0,
            phase: String::new(),
            source: "base".into(),
        });
    }
    let payment = ScorePayment {
        discard: (0..5).map(|i| format!("test{i}")).collect(),
        ..Default::default()
    };
    assert!(game
        .score_public(&mut state, &board, 0, "leak:fsn", &payment)
        .is_err());
    assert!(game
        .score_public(&mut state, &board, 1, "leak:fsn", &ScorePayment::default())
        .is_err());
    game.score_public(&mut state, &board, 1, "leak:fsn", &payment)
        .unwrap();
    assert_eq!(game.players[1].points, 1);
    assert!(game.players[1]
        .actions
        .iter()
        .all(|c| !c.alias.starts_with("test")));
    assert!(game.players[1].scored_public.contains("leak:fsn"));
}

#[test]
fn classified_document_leaks_repeal_retires_the_objective() {
    use ti4_core::game::Card;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let find = |alias: &str| {
        game.agenda
            .deck
            .iter()
            .find(|c| c.alias == alias)
            .unwrap()
            .clone()
    };
    game.agenda.deck = vec![find("abolishment"), find("classified")];
    game.players[0].scored_secrets.push(Card {
        alias: "ctr".into(),
        name: "Control the Region".into(),
        text: String::new(),
        points: 1,
        phase: "Status".into(),
        source: "base".into(),
    });
    enter_agenda(&board, &mut state, &mut game);
    for outcome in ["secret:ctr", "law:classified"] {
        state.production.exhausted.clear();
        while let Some(seat) = game.agenda.current(game.speaker) {
            let planet = state
                .planet_owners
                .iter()
                .find(|(_, &o)| o == seat)
                .unwrap()
                .0
                .clone();
            state.production.influence.insert(planet.clone(), 1);
            let first = game.agenda.session.as_ref().unwrap().votes.is_empty();
            game.cast_vote(
                &mut state,
                &board,
                seat,
                first.then_some(outcome),
                &if first {
                    [planet.1].into()
                } else {
                    Default::default()
                },
            )
            .unwrap();
            if game
                .agenda
                .session
                .as_ref()
                .is_none_or(|s| s.card.alias != "classified" && s.card.alias != "abolishment")
                || (outcome == "secret:ctr" && game.agenda.has_law("classified"))
            {
                break;
            }
        }
    }
    assert!(!game.agenda.has_law("classified"));
    assert!(game.public.iter().all(|c| c.alias != "leak:ctr"));
    assert!(game
        .agenda
        .retired_secrets
        .iter()
        .any(|c| c.alias == "leak:ctr"));
    assert!(game.players[0].scored_secrets.is_empty());
    assert!(game.players[0].scored_public.contains("leak:ctr"));
}

#[test]
fn leaked_action_objective_uses_its_event_window_and_home_control() {
    use ti4_core::game::Card;
    let Some((_, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    for p in &mut game.players {
        p.secrets.clear();
    }
    let last = loop {
        let seat = game.turns.active();
        if let Some(card) = game
            .turns
            .cards(seat)
            .unwrap()
            .iter()
            .copied()
            .find(|&c| !game.turns.used(seat, c))
        {
            game.turns.use_strategy(card, false).unwrap();
        }
        game.end_turn(&mut state).unwrap();
        if game.turns.phase() == &Phase::Status {
            break seat;
        }
    };
    let original = (last + 1) % game.players.len();
    // Recreate the end-of-action trigger after revealing the public objective.
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    for p in &mut game.players {
        p.secrets.clear();
    }
    game.public.push(Card {
        alias: "leak:pe".into(),
        name: "Prove Endurance".into(),
        text: String::new(),
        points: 1,
        phase: "Action".into(),
        source: "pok".into(),
    });
    game.players[original]
        .scored_public
        .insert("leak:pe".into());
    loop {
        let seat = game.turns.active();
        if let Some(card) = game
            .turns
            .cards(seat)
            .unwrap()
            .iter()
            .copied()
            .find(|&c| !game.turns.used(seat, c))
        {
            game.turns.use_strategy(card, false).unwrap();
        }
        game.end_turn(&mut state).unwrap();
        if game.turns.phase() == &Phase::Status {
            assert_eq!(seat, last);
            break;
        }
    }
    assert_eq!(game.action_secret_window().unwrap().0, last);
    let home = state
        .planet_owners
        .iter()
        .find(|(_, &s)| s == last)
        .unwrap()
        .0
        .clone();
    let mut lost_home = state.clone();
    lost_home.planet_owners.remove(&home);
    assert!(game
        .score_action_secret(&mut lost_home, &board, last, "leak:pe")
        .is_err());
    game.score_action_secret(&mut state, &board, last, "leak:pe")
        .unwrap();
    assert!(game.players[last].scored_public.contains("leak:pe"));
    assert_eq!(game.players[last].points, 1);
}

#[test]
fn incentive_program_reveals_an_unused_objective_of_the_voted_stage() {
    use std::collections::BTreeSet;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let incentive = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "incentive")
        .unwrap()
        .clone();
    let next = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "economic_equality")
        .unwrap()
        .clone();
    game.agenda.deck = vec![next, incentive];
    enter_agenda(&board, &mut state, &mut game);
    for (outcome, stage) in [("for", 1), ("against", 2)] {
        let mut game = game.clone();
        let mut state = state.clone();
        let before = game.public.len();
        for i in 0..game.players.len() {
            let seat = game.agenda.current(game.speaker).unwrap();
            if i == 0 {
                let planet = state
                    .planet_owners
                    .iter()
                    .find(|(k, &s)| {
                        s == seat && state.production.influence.get(*k).copied().unwrap_or(0) > 0
                    })
                    .unwrap()
                    .0
                     .1
                    .clone();
                game.cast_vote(
                    &mut state,
                    &board,
                    seat,
                    Some(outcome),
                    &BTreeSet::from([planet]),
                )
                .unwrap();
            } else {
                game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
                    .unwrap();
            }
        }
        assert_eq!(game.public.len(), before + 1);
        assert_eq!(game.public.last().unwrap().points, stage);
    }
}

#[test]
fn conventions_and_travel_ban_apply_both_outcomes() {
    use std::collections::BTreeSet;
    use ti4_core::tactical::{Kind, Location, Terrain};
    for alias in ["conventions", "travel_ban"] {
        let Some((board, mut state, mut game)) = setup() else {
            return;
        };
        let first = game
            .agenda
            .deck
            .iter()
            .find(|c| c.alias == alias)
            .unwrap()
            .clone();
        let second = game
            .agenda
            .deck
            .iter()
            .find(|c| c.alias == "economic_equality")
            .unwrap()
            .clone();
        game.agenda.deck = vec![second, first];
        enter_agenda(&board, &mut state, &mut game);
        for outcome in ["for", "against"] {
            let mut game = game.clone();
            let mut state = state.clone();
            let voter = game.agenda.current(game.speaker).unwrap();
            let planet = state
                .planet_owners
                .iter()
                .find(|(k, &s)| {
                    s == voter && state.production.influence.get(*k).copied().unwrap_or(0) > 0
                })
                .unwrap()
                .0
                 .1
                .clone();
            let hands: Vec<_> = game.players.iter().map(|p| p.actions.len()).collect();
            let positions: Vec<_> = board.tiles().map(|t| t.position).collect();
            let wormhole = positions[0];
            let neighbor = board.neighbors(wormhole).next().unwrap().position;
            let far = *positions
                .iter()
                .find(|&&h| h != wormhole && !board.neighbors(wormhole).any(|t| t.position == h))
                .unwrap();
            for t in state.terrain.values_mut() {
                t.wormholes.clear();
            }
            state.terrain.insert(
                wormhole,
                Terrain {
                    wormholes: ["ALPHA".into()].into(),
                    ..Default::default()
                },
            );
            let template = state.units.values().next().unwrap().clone();
            for (id, system) in [(10000, wormhole), (10001, neighbor), (10002, far)] {
                let mut unit = template.clone();
                unit.id = id;
                unit.kind = Kind::Pds;
                unit.location = Location::Planet {
                    system,
                    planet: format!("test{id}"),
                };
                state.units.insert(id, unit);
            }
            game.cast_vote(&mut state, &board, voter, Some(outcome), &[planet].into())
                .unwrap();
            for _ in 1..game.players.len() {
                let seat = game.agenda.current(game.speaker).unwrap();
                game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
                    .unwrap();
            }
            if alias == "conventions" {
                assert_eq!(state.conventions_of_war, outcome == "for");
                if outcome == "against" {
                    assert!(game.players[voter].actions.is_empty());
                    for (seat, player) in
                        game.players.iter().enumerate().filter(|(s, _)| *s != voter)
                    {
                        assert_eq!(player.actions.len(), hands[seat]);
                    }
                }
            } else {
                assert_eq!(state.enforced_travel_ban, outcome == "for");
                assert_eq!(state.units.contains_key(&10000), outcome == "for");
                assert_eq!(state.units.contains_key(&10001), outcome == "for");
                assert!(state.units.contains_key(&10002));
            }
        }
    }
}

#[test]
fn elected_planet_agendas_apply_to_units_and_values() {
    use std::collections::BTreeSet;
    use ti4_core::tactical::{Kind, Location};
    for alias in ["disarmament", "core_mining", "demilitarized_zone"] {
        let Some((board, mut state, mut game)) = setup() else {
            return;
        };
        let first = game
            .agenda
            .deck
            .iter()
            .find(|c| c.alias == alias)
            .cloned()
            .unwrap_or_else(|| legacy_agenda(alias));
        let second = game
            .agenda
            .deck
            .iter()
            .find(|c| c.alias == "economic_equality")
            .unwrap()
            .clone();
        game.agenda.deck = vec![second, first];
        enter_agenda(&board, &mut state, &mut game);
        let (key, owner) = state
            .planet_owners
            .iter()
            .next()
            .map(|(k, &s)| (k.clone(), s))
            .unwrap();
        let location = Location::Planet {
            system: key.0,
            planet: key.1.clone(),
        };
        state.units.retain(|_, u| u.location != location);
        let template = state.units.values().next().unwrap().clone();
        for (id, kind) in [
            (10000, Kind::Infantry),
            (10001, Kind::Infantry),
            (10002, Kind::Mech),
            (10003, Kind::Pds),
        ] {
            let mut unit = template.clone();
            unit.id = id;
            unit.owner = owner;
            unit.kind = kind;
            unit.location = location.clone();
            state.units.insert(id, unit);
        }
        let resources = state.production.resources[&key];
        let goods = *state.production.trade_goods.get(&owner).unwrap_or(&0);
        for _ in 0..game.players.len() {
            let seat = game.agenda.current(game.speaker).unwrap();
            game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
                .unwrap();
        }
        game.break_agenda_tie(
            &mut state,
            &board,
            game.speaker,
            &format!("planet:{}", key.1),
        )
        .unwrap();
        match alias {
            "disarmament" => {
                assert!(
                    !state.units.contains_key(&10000)
                        && !state.units.contains_key(&10001)
                        && !state.units.contains_key(&10002)
                );
                assert!(state.units.contains_key(&10003));
                assert_eq!(state.production.trade_goods[&owner], goods + 3);
            }
            "core_mining" => {
                assert_eq!(state.production.resources[&key], resources + 2);
                assert!(!state.units.contains_key(&10000));
                assert!(state.units.contains_key(&10001));
                assert_eq!(state.planet_info[&key].attachments, 1);
            }
            _ => {
                assert!(state.planet_info[&key].blocked);
                assert!((10000..=10003).all(|id| !state.units.contains_key(&id)));
            }
        }
    }
}

#[test]
fn component_cards_resolve_atomically_and_consume_their_cards() {
    use ti4_core::{
        game::{Card, Component},
        tactical::{Kind, Location},
    };
    let Some((board, state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    let (system, planet) = state
        .planet_owners
        .iter()
        .find(|(_, &s)| s == seat)
        .unwrap()
        .0
        .clone();
    let card = |name: &str| Card {
        alias: "test".into(),
        name: name.into(),
        text: String::new(),
        points: 0,
        phase: "Action".into(),
        source: "base".into(),
    };
    for (name, choice) in [
        (
            "Frontline Deployment",
            Component::FrontlineDeployment {
                card: "test".into(),
                system,
                planet: planet.clone(),
            },
        ),
        (
            "Rise of a Messiah",
            Component::RiseOfAMessiah {
                card: "test".into(),
            },
        ),
        (
            "Industrial Initiative",
            Component::IndustrialInitiative {
                card: "test".into(),
            },
        ),
        (
            "Mining Initiative",
            Component::MiningInitiative {
                card: "test".into(),
                system,
                planet: planet.clone(),
            },
        ),
        (
            "Economic Initiative",
            Component::EconomicInitiative {
                card: "test".into(),
            },
        ),
        (
            "Forward Supply Base",
            Component::ForwardSupplyBase {
                card: "test".into(),
                recipient: (seat + 1) % game.players.len(),
            },
        ),
        (
            "Unexpected Action",
            Component::UnexpectedAction {
                card: "test".into(),
                system,
            },
        ),
        (
            "Ghost Ship",
            Component::GhostShip {
                card: "test".into(),
                system,
            },
        ),
        (
            "Cripple Defenses",
            Component::CrippleDefenses {
                card: "test".into(),
                system,
                planet: planet.clone(),
            },
        ),
    ] {
        let mut game = game.clone();
        let mut state = state.clone();
        game.players[seat].actions = vec![card(name)];
        state.tokens.entry(system).or_default().insert(seat);
        let template = state.units.values().next().unwrap().clone();
        let mut pds = template.clone();
        pds.id = 10000;
        pds.kind = Kind::Pds;
        pds.location = Location::Planet {
            system,
            planet: planet.clone(),
        };
        state.units.insert(pds.id, pds);
        let before = state.units.len();
        let goods = state
            .production
            .trade_goods
            .get(&seat)
            .copied()
            .unwrap_or(0);
        let resources = state.production.resources[&(system, planet.clone())];
        if name == "Industrial Initiative" {
            state
                .planet_info
                .entry((system, planet.clone()))
                .or_default()
                .trait_name = Some("INDUSTRIAL".into());
        }
        if name == "Economic Initiative" {
            state
                .planet_info
                .entry((system, planet.clone()))
                .or_default()
                .trait_name = Some("CULTURAL".into());
            state.production.exhausted.insert((seat, planet.clone()));
        }
        if name == "Ghost Ship" {
            assert!(game.component(&mut state, &board, choice.clone()).is_err());
            assert_eq!(state.units.len(), before);
            assert_eq!(game.players[seat].actions.len(), 1);
            let target = board
                .tiles()
                .find(|t| {
                    !board.is_home_system(t.position)
                        && !state.units.values().any(|u| {
                            u.owner != seat
                                && u.kind.is_ship()
                                && u.location == Location::Space(t.position)
                        })
                })
                .unwrap()
                .position;
            state
                .terrain
                .entry(target)
                .or_default()
                .wormholes
                .insert("ALPHA".into());
            game.component(
                &mut state,
                &board,
                Component::GhostShip {
                    card: "test".into(),
                    system: target,
                },
            )
            .unwrap();
            assert_eq!(state.units.len(), before + 1);
            continue;
        }
        game.component(&mut state, &board, choice).unwrap();
        assert!(game.players[seat].actions.is_empty());
        match name {
            "Frontline Deployment" => assert_eq!(state.units.len(), before + 3),
            "Rise of a Messiah" => assert!(state.units.len() > before),
            "Mining Initiative" => {
                assert_eq!(state.production.trade_goods[&seat], goods + resources)
            }
            "Forward Supply Base" => assert_eq!(state.production.trade_goods[&seat], goods + 3),
            "Industrial Initiative" => assert!(state.production.trade_goods[&seat] > goods),
            "Economic Initiative" => {
                assert!(!state.production.exhausted.contains(&(seat, planet.clone())))
            }
            "Unexpected Action" => assert!(!state.tokens[&system].contains(&seat)),
            "Cripple Defenses" => assert!(!state.units.contains_key(&10000)),
            _ => (),
        }
    }
}

#[test]
fn targeted_component_cards_apply_to_the_selected_player_planet_or_unit() {
    use ti4_core::{
        game::{Card, Component},
        production::Ability,
        tactical::{Kind, Location},
    };
    let Some((board, state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    let other = (seat + 1) % game.players.len();
    let system = board
        .tiles()
        .find(|t| !board.is_home_system(t.position))
        .unwrap()
        .position;
    let planet = "test planet".to_owned();
    let location = Location::Planet {
        system,
        planet: planet.clone(),
    };
    for (name, choice) in [
        (
            "Ancient Burial Sites",
            Component::AncientBurialSites {
                card: "test".into(),
                target: other,
            },
        ),
        (
            "Insubordination",
            Component::Insubordination {
                card: "test".into(),
                target: other,
            },
        ),
        (
            "Uprising",
            Component::Uprising {
                card: "test".into(),
                system,
                planet: planet.clone(),
            },
        ),
        (
            "Unstable Planet",
            Component::UnstablePlanet {
                card: "test".into(),
                system,
                planet: planet.clone(),
                infantry: vec![10000],
            },
        ),
        (
            "Tactical Bombardment",
            Component::TacticalBombardment {
                card: "test".into(),
                system,
            },
        ),
        (
            "Reactor Meltdown",
            Component::ReactorMeltdown {
                card: "test".into(),
                dock: 10001,
            },
        ),
    ] {
        let mut game = game.clone();
        let mut state = state.clone();
        game.players[seat].actions = vec![Card {
            alias: "test".into(),
            name: name.into(),
            text: String::new(),
            points: 0,
            phase: "Action".into(),
            source: "base".into(),
        }];
        state
            .planets
            .entry(system)
            .or_default()
            .insert(planet.clone());
        state.planet_owners.insert((system, planet.clone()), other);
        state
            .planet_info
            .entry((system, planet.clone()))
            .or_default()
            .trait_name = Some(
            if name == "Unstable Planet" {
                "HAZARDOUS"
            } else {
                "CULTURAL"
            }
            .into(),
        );
        state
            .production
            .resources
            .insert((system, planet.clone()), 2);
        let template = state.units.values().next().unwrap().clone();
        for (id, kind, owner, loc) in [
            (10000, Kind::Infantry, other, location.clone()),
            (10001, Kind::SpaceDock, other, location.clone()),
            (10002, Kind::Dreadnought, seat, Location::Space(system)),
        ] {
            let mut unit = template.clone();
            unit.id = id;
            unit.kind = kind;
            unit.owner = owner;
            unit.location = loc;
            state.units.insert(id, unit);
        }
        state
            .production
            .profiles
            .entry((seat, Kind::Dreadnought))
            .or_default()
            .bombardment = Some(Ability {
            hits_on: 5,
            dice: 1,
        });
        let tactics = state.reserves[&other];
        let goods = state
            .production
            .trade_goods
            .get(&seat)
            .copied()
            .unwrap_or(0);
        game.component(&mut state, &board, choice).unwrap();
        assert!(game.players[seat].actions.is_empty());
        match name {
            "Ancient Burial Sites" | "Tactical Bombardment" | "Unstable Planet" => assert!(state
                .production
                .exhausted
                .contains(&(other, planet.clone()))),
            "Insubordination" => assert_eq!(state.reserves[&other], tactics - 1),
            "Uprising" => {
                assert!(state
                    .production
                    .exhausted
                    .contains(&(other, planet.clone())));
                assert_eq!(state.production.trade_goods[&seat], goods + 2);
            }
            "Reactor Meltdown" => assert!(!state.units.contains_key(&10001)),
            _ => (),
        }
        if name == "Unstable Planet" {
            assert!(!state.units.contains_key(&10000));
        }
    }
}

#[test]
fn agendas_exhaust_planets_resolve_laws_and_ready_after_second_vote() {
    use std::collections::BTreeSet;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let card = |alias: &str| {
        game.agenda
            .deck
            .iter()
            .find(|c| c.alias == alias)
            .unwrap()
            .clone()
    };
    game.agenda.deck = vec![card("minister_policy"), card("economic_equality")];
    enter_agenda(&board, &mut state, &mut game);
    let first = game.agenda.current(game.speaker).unwrap();
    assert!(game
        .cast_vote(&mut state, &board, first, Some("invalid"), &BTreeSet::new())
        .is_err());
    assert_eq!(game.agenda.current(game.speaker), Some(first));
    let mut spent = Vec::new();
    for _ in 0..game.players.len() {
        let seat = game.agenda.current(game.speaker).unwrap();
        let planet = state
            .planet_owners
            .iter()
            .find(|(k, &s)| {
                s == seat && state.production.influence.get(*k).copied().unwrap_or(0) > 0
            })
            .unwrap()
            .0
             .1
            .clone();
        game.cast_vote(
            &mut state,
            &board,
            seat,
            Some("for"),
            &[planet.clone()].into(),
        )
        .unwrap();
        spent.push((seat, planet));
    }
    assert_eq!(game.agenda.session.as_ref().unwrap().number, 2);
    assert!(spent.iter().all(|p| state.production.exhausted.contains(p)));
    assert!(state.production.trade_goods.values().all(|&n| n == 5));
    let seat = game.agenda.current(game.speaker).unwrap();
    let invalid: BTreeSet<_> = [spent.iter().find(|(s, _)| *s == seat).unwrap().1.clone()].into();
    assert!(game
        .cast_vote(&mut state, &board, seat, Some("player:0"), &invalid)
        .is_err());
    for _ in 0..game.players.len() {
        let seat = game.agenda.current(game.speaker).unwrap();
        game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
            .unwrap();
    }
    assert!(!game.agenda.session.as_ref().unwrap().tied.is_empty());
    game.break_agenda_tie(&mut state, &board, game.speaker, "player:0")
        .unwrap();
    assert!(game.agenda.owned_by("minister_policy", 0));
    assert!(state.production.exhausted.is_empty());
    assert!(matches!(game.turns.phase(), Phase::Draft { .. }));
}

#[test]
fn winnu_commander_unlocks_in_mecatol_combat_and_boosts_legendary_systems() {
    use ti4_core::{
        combat::Battle,
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    game.players[0].faction = "winnu".into();
    state.technology.factions.insert(0, "winnu".into());
    let mr = *state
        .planets
        .iter()
        .find(|(_, p)| p.contains("mr"))
        .unwrap()
        .0;
    let legendary = state
        .planet_info
        .keys()
        .find(|(h, _)| *h != mr)
        .unwrap()
        .clone();
    state.planet_info.get_mut(&legendary).unwrap().legendary = true;
    let ordinary = state
        .planet_info
        .iter()
        .find(|((h, _), p)| {
            !p.legendary
                && *h != mr
                && *h != legendary.0
                && board.get(*h).and_then(|t| t.faction.as_deref()) != Some("winnu")
        })
        .map(|((h, p), _)| (*h, p.clone()))
        .unwrap();
    let mut unit = state
        .units
        .values()
        .find(|u| u.kind == Kind::Infantry)
        .unwrap()
        .clone();
    unit.combat_hits_on = 8;
    unit.combat_dice = 1;
    state.units.clear();
    assert!(!game.commander_unlocked(&state, 0));
    for (index, (system, planet)) in [(mr, "mr".to_owned()), legendary, ordinary]
        .into_iter()
        .enumerate()
    {
        for (id, owner) in [(1, 0), (2, 1)] {
            unit.id = id;
            unit.owner = owner;
            unit.location = Location::Planet {
                system,
                planet: planet.clone(),
            };
            state.units.insert(id, unit.clone());
        }
        let mut battle = Battle::ground(&state, system, &planet, 0).unwrap().unwrap();
        game.prepare_battle(&state, &board, &mut battle);
        assert!(game.commander_unlocked(&state, 0));
        battle.roll([&[6], &[1]], [0, 0]).unwrap();
        assert_eq!(battle.pending(1), Some(u32::from(index < 2)));
    }
}

#[test]
fn hacan_agent_exhausts_without_spending_an_action_and_readies_at_status() {
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    assert!(!game.can_use_hacan_agent(&state, 0));
    draft(&mut game);
    game.players[0].faction = "hacan".into();
    game.players[0].commodities = 5;
    assert!(game.use_hacan_agent(&state, 0, Some(0)).is_err());
    assert!(game.can_use_hacan_agent(&state, 0));
    let actions = game.turns.actions_taken();
    game.use_hacan_agent(&state, 0, None).unwrap();
    assert_eq!(game.players[0].commodities, game.players[0].commodity_limit);
    assert_eq!(game.turns.actions_taken(), actions);
    assert!(game.use_hacan_agent(&state, 0, None).is_err());
    let snapshot = ti4_core::save::encode(&board, &game, &state).unwrap();
    let (loaded, loaded_state) = ti4_core::save::decode(&board, &snapshot).unwrap();
    assert!(!loaded.can_use_hacan_agent(&loaded_state, 0));
    loop {
        let seat = game.turns.active();
        if let Some(card) = game
            .turns
            .cards(seat)
            .unwrap()
            .iter()
            .copied()
            .find(|&c| !game.turns.used(seat, c))
        {
            game.turns.use_strategy(card, false).unwrap();
        }
        game.end_turn(&mut state).unwrap();
        if game.turns.phase() == &Phase::Status {
            break;
        }
    }
    game.finish_status(&mut state).unwrap();
    let saved = serde_json::to_value(&game).unwrap();
    assert!(saved["exhausted_agents"].as_array().unwrap().is_empty());
}

#[test]
fn hacan_agent_can_replenish_another_player() {
    let Some((_, state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    game.players[0].faction = "hacan".into();
    game.players[1].commodities = 0;
    game.use_hacan_agent(&state, 0, Some(1)).unwrap();
    assert_eq!(game.players[1].commodities, game.players[1].commodity_limit);
    assert_eq!(game.players[0].commodities, 0);
}

#[test]
fn status_phase_preserves_untraded_commodities() {
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    game.players[0].commodities = 3;
    state.production.trade_goods.insert(0, 2);
    enter_agenda(&board, &mut state, &mut game);
    assert_eq!(game.players[0].commodities, 3);
    assert_eq!(state.production.trade_goods[&0], 2);
}

#[test]
fn commanders_unlock_and_modify_agenda_votes() {
    use std::collections::BTreeSet;
    for faction in ["hacan", "xxcha"] {
        let Some((board, mut state, mut game)) = setup() else {
            return;
        };
        let get = |name: &str| {
            game.agenda
                .deck
                .iter()
                .find(|c| c.alias == name)
                .unwrap()
                .clone()
        };
        game.agenda.deck = vec![get("mutiny"), get("economic_equality")];
        enter_agenda(&board, &mut state, &mut game);
        let seat = game.agenda.current(game.speaker).unwrap();
        game.players[seat].faction = faction.into();
        if game.pending_quash() == Some(seat) {
            game.resolve_quash(&board, &mut state, seat, false).unwrap();
        }
        let key = state
            .planet_owners
            .iter()
            .find(|(_, &s)| s == seat)
            .unwrap()
            .0
            .clone();
        if faction == "hacan" {
            state.production.trade_goods.insert(seat, 10);
            assert!(game.commander_unlocked(&state, seat));
            assert!(game
                .cast_vote_with_goods(&mut state, &board, seat, Some("for"), &BTreeSet::new(), 11)
                .is_err());
            game.cast_vote_with_goods(&mut state, &board, seat, Some("for"), &BTreeSet::new(), 3)
                .unwrap();
            assert_eq!(game.agenda.session.as_ref().unwrap().votes[0].votes, 6);
            assert_eq!(state.production.trade_goods[&seat], 7);
        } else {
            state.production.influence.insert(key.clone(), 12);
            assert!(game.commander_unlocked(&state, seat));
            state.production.influence.insert(key.clone(), 0);
            // Complete a game command while the condition is true to latch the unlock.
            state.production.influence.insert(key.clone(), 12);
            game.cast_vote(
                &mut state,
                &board,
                seat,
                Some("for"),
                &[key.1.clone()].into(),
            )
            .unwrap();
            assert_eq!(game.agenda.session.as_ref().unwrap().votes[0].votes, 13);
            state.production.influence.insert(key.clone(), 0);
            assert!(game.commander_unlocked(&state, seat));
        }
        assert!(game.commander_unlocked(&state, seat));
        let snapshot = ti4_core::save::encode(&board, &game, &state).unwrap();
        let (loaded, state) = ti4_core::save::decode(&board, &snapshot).unwrap();
        assert!(loaded.commander_unlocked(&state, seat));
    }
}

#[test]
fn xxcha_commander_can_vote_after_public_execution() {
    use std::collections::BTreeSet;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let get = |name: &str| {
        game.agenda
            .deck
            .iter()
            .find(|c| c.alias == name)
            .unwrap()
            .clone()
    };
    game.agenda.deck = vec![get("economic_equality"), get("execution")];
    enter_agenda(&board, &mut state, &mut game);
    let target = game.agenda.current(game.speaker).unwrap();
    game.players[target].faction = "xxcha".into();
    if game.pending_quash() == Some(target) {
        game.resolve_quash(&board, &mut state, target, false)
            .unwrap();
    }
    let key = state
        .planet_owners
        .iter()
        .find(|(_, &s)| s == target)
        .unwrap()
        .0
        .clone();
    state.production.influence.insert(key, 12);
    for _ in 0..game.players.len() {
        let seat = game.agenda.current(game.speaker).unwrap();
        game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
            .unwrap();
    }
    game.break_agenda_tie(
        &mut state,
        &board,
        game.speaker,
        &format!("player:{target}"),
    )
    .unwrap();
    assert!(game
        .agenda
        .session
        .as_ref()
        .unwrap()
        .order
        .contains(&target));
    assert!(!game.agenda.cannot_vote.contains(&target));
}

#[test]
fn public_execution_changes_speaker_and_skips_the_elected_vote() {
    use std::collections::BTreeSet;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let get = |g: &Game, alias: &str| {
        g.agenda
            .deck
            .iter()
            .find(|c| c.alias == alias)
            .unwrap()
            .clone()
    };
    game.agenda.deck = vec![get(&game, "economic_equality"), get(&game, "execution")];
    enter_agenda(&board, &mut state, &mut game);
    let old_speaker = game.speaker;
    for _ in 0..game.players.len() {
        let seat = game.agenda.current(game.speaker).unwrap();
        game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
            .unwrap();
    }
    game.break_agenda_tie(
        &mut state,
        &board,
        old_speaker,
        &format!("player:{old_speaker}"),
    )
    .unwrap();
    assert_ne!(game.speaker, old_speaker);
    assert!(game.players[old_speaker].actions.is_empty());
    assert!(!game
        .agenda
        .session
        .as_ref()
        .unwrap()
        .order
        .contains(&old_speaker));
    for _ in 0..game.players.len() - 1 {
        let seat = game.agenda.current(game.speaker).unwrap();
        game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
            .unwrap();
    }
    game.break_agenda_tie(&mut state, &board, game.speaker, "for")
        .unwrap();
    assert!(game.agenda.cannot_vote.is_empty());
}

#[test]
fn constitution_and_abolishment_skip_without_laws_and_remove_active_laws() {
    use std::collections::BTreeSet;
    use ti4_core::agenda::Law;
    for alias in ["constitution", "abolishment"] {
        let Some((board, mut state, mut game)) = setup() else {
            return;
        };
        let get = |g: &Game, name: &str| {
            g.agenda
                .deck
                .iter()
                .find(|c| c.alias == name)
                .unwrap()
                .clone()
        };
        let directive = get(&game, alias);
        let second = get(&game, "economic_equality");
        let law = get(&game, "travel_ban");
        game.agenda.deck = vec![second.clone(), directive.clone()];
        game.agenda.laws.push(Law {
            card: law,
            target: "for".into(),
        });
        state.enforced_travel_ban = true;
        enter_agenda(&board, &mut state, &mut game);
        for _ in 0..game.players.len() {
            let seat = game.agenda.current(game.speaker).unwrap();
            game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
                .unwrap();
        }
        if alias == "constitution" {
            game.break_agenda_tie(&mut state, &board, game.speaker, "for")
                .unwrap();
        }
        assert!(!state.enforced_travel_ban);
        assert!(game.agenda.laws.is_empty());
        for _ in 0..game.players.len() {
            let seat = game.agenda.current(game.speaker).unwrap();
            game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
                .unwrap();
        }
        game.break_agenda_tie(&mut state, &board, game.speaker, "for")
            .unwrap();
        for (key, &seat) in &state.planet_owners {
            let home = board.get(key.0).and_then(|t| t.faction.as_deref())
                == Some(game.players[seat].faction.as_str());
            assert_eq!(
                state.production.exhausted.contains(&(seat, key.1.clone())),
                alias == "constitution" && home
            );
        }
    }
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let get = |name: &str| {
        game.agenda
            .deck
            .iter()
            .find(|c| c.alias == name)
            .unwrap()
            .clone()
    };
    game.agenda.deck = vec![get("secret"), get("constitution"), get("abolishment")];
    enter_agenda(&board, &mut state, &mut game);
    assert_eq!(game.agenda.session.as_ref().unwrap().card.alias, "secret");
    assert_eq!(game.agenda.discard.len(), 2);
}

#[test]
fn galactic_crisis_pact_offers_every_secondary_without_strategy_tokens() {
    use ti4_core::{
        game::Choice,
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::Kind,
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let card = |alias: &str| {
        game.agenda
            .deck
            .iter()
            .find(|c| c.alias == alias)
            .unwrap()
            .clone()
    };
    game.agenda.deck = vec![card("economic_equality"), card("crisis")];
    enter_agenda(&board, &mut state, &mut game);
    let first = game.agenda.current(game.speaker).unwrap();
    let planet = state
        .planet_owners
        .iter()
        .find(|(k, &s)| s == first && state.production.influence.get(*k).copied().unwrap_or(0) > 0)
        .unwrap()
        .0
         .1
        .clone();
    game.cast_vote(
        &mut state,
        &board,
        first,
        Some("strategy:4"),
        &[planet].into(),
    )
    .unwrap();
    for _ in 1..game.players.len() {
        let seat = game.agenda.current(game.speaker).unwrap();
        game.cast_vote(&mut state, &board, seat, None, &Default::default())
            .unwrap();
    }
    for p in &mut game.players {
        p.strategic = 0;
    }
    let actor = game.strategy.as_ref().unwrap().actor;
    assert_eq!(actor, game.speaker);
    let (system, planet) = state
        .planet_owners
        .iter()
        .find(|((h, p), &owner)| {
            owner == actor
                && state
                    .units
                    .values()
                    .filter(|u| {
                        u.owner == actor
                            && u.kind == Kind::Pds
                            && u.location
                                == (ti4_core::tactical::Location::Planet {
                                    system: *h,
                                    planet: p.clone(),
                                })
                    })
                    .count()
                    < 2
        })
        .map(|(key, _)| key.clone())
        .unwrap();
    game.resolve(
        &mut state,
        Choice::Construction {
            placements: vec![(Kind::Pds, system, planet)],
        },
        &board,
    )
    .unwrap();
    assert!(state
        .tokens
        .get(&system)
        .is_some_and(|t| t.contains(&actor)));
    assert_eq!(game.players[actor].strategic, 0);
    for _ in 1..game.players.len() {
        assert!(game.strategy.is_some());
        game.decline().unwrap();
    }
    assert!(game.strategy.is_none());
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::CrisisComplete { .. })
    ));
    game.resolve_choice(
        &mut state,
        &board,
        game.speaker,
        ResolutionDecision::Place(true),
    )
    .unwrap();
    assert_eq!(game.agenda.session.as_ref().unwrap().number, 2);
}

#[test]
fn covert_legislation_hides_the_card_and_resolves_its_actual_effect() {
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let card = |alias: &str| {
        game.agenda
            .deck
            .iter()
            .find(|c| c.alias == alias)
            .unwrap()
            .clone()
    };
    game.agenda.deck = vec![
        card("economic_equality"),
        card("travel_ban"),
        card("covert"),
    ];
    enter_agenda(&board, &mut state, &mut game);
    let session = game.agenda.session.as_ref().unwrap();
    assert_eq!(
        session.visible_card(Some(game.speaker), game.speaker).alias,
        "travel_ban"
    );
    assert_eq!(
        session
            .visible_card(Some((game.speaker + 1) % game.players.len()), game.speaker)
            .alias,
        "covert"
    );
    assert_eq!(game.agenda_options(&state).len(), 2);
    for _ in 0..game.players.len() {
        let seat = game.agenda.current(game.speaker).unwrap();
        game.cast_vote(&mut state, &board, seat, None, &Default::default())
            .unwrap();
    }
    game.break_agenda_tie(&mut state, &board, game.speaker, "for")
        .unwrap();
    assert!(state.enforced_travel_ban);
    assert!(game.agenda.has_law("travel_ban"));
    assert!(game.agenda.discard.iter().any(|c| c.alias == "covert"));
}

#[test]
fn miscount_revotes_a_law_while_its_effects_remain_in_play() {
    use ti4_core::agenda::Law;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let card = |alias: &str| {
        game.agenda
            .deck
            .iter()
            .find(|c| c.alias == alias)
            .unwrap()
            .clone()
    };
    let law = card("travel_ban");
    game.agenda.deck = vec![card("economic_equality"), card("miscount")];
    game.agenda.laws.push(Law {
        card: law,
        target: "for".into(),
    });
    state.enforced_travel_ban = true;
    enter_agenda(&board, &mut state, &mut game);
    assert_eq!(game.agenda_options(&state)[0].0, "law:travel_ban");
    let mut spent = None;
    for i in 0..game.players.len() {
        let seat = game.agenda.current(game.speaker).unwrap();
        let planet = state
            .planet_owners
            .iter()
            .find(|(k, &s)| {
                s == seat && state.production.influence.get(*k).copied().unwrap_or(0) > 0
            })
            .map(|(k, _)| k.1.clone())
            .unwrap();
        if i == 0 {
            game.cast_vote(
                &mut state,
                &board,
                seat,
                Some("law:travel_ban"),
                &[planet.clone()].into(),
            )
            .unwrap();
            spent = Some((seat, planet));
        } else {
            game.cast_vote(&mut state, &board, seat, None, &Default::default())
                .unwrap();
        }
    }
    let session = game.agenda.session.as_ref().unwrap();
    assert!(session.revote);
    assert_eq!(session.card.alias, "travel_ban");
    assert_eq!(session.number, 1);
    assert!(state.enforced_travel_ban);
    let (seat, planet) = spent.unwrap();
    assert!(state.production.exhausted.contains(&(seat, planet)));
    for _ in 0..game.players.len() {
        let seat = game.agenda.current(game.speaker).unwrap();
        game.cast_vote(&mut state, &board, seat, None, &Default::default())
            .unwrap();
    }
    game.break_agenda_tie(&mut state, &board, game.speaker, "against")
        .unwrap();
    assert!(!state.enforced_travel_ban);
    assert!(!game.agenda.has_law("travel_ban"));
    assert_eq!(game.agenda.session.as_ref().unwrap().number, 2);
}

#[test]
fn nexus_sovereignty_resolves_and_repeals_without_removing_gamma() {
    use std::collections::BTreeSet;
    for outcome in ["for", "against"] {
        let Some((board, mut state, mut game)) = setup() else {
            return;
        };
        let card = |alias: &str| {
            game.agenda
                .deck
                .iter()
                .find(|c| c.alias == alias)
                .unwrap()
                .clone()
        };
        game.agenda.deck = vec![card("economic_equality"), card("nexus")];
        enter_agenda(&board, &mut state, &mut game);
        for _ in 0..game.players.len() {
            let seat = game.agenda.current(game.speaker).unwrap();
            game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
                .unwrap();
        }
        game.break_agenda_tie(&mut state, &board, game.speaker, outcome)
            .unwrap();
        let mecatol = *state
            .planets
            .iter()
            .find(|(_, p)| p.contains("mr"))
            .unwrap()
            .0;
        assert_eq!(state.nexus_sovereignty, outcome == "for");
        assert_eq!(
            state
                .terrain
                .get(&mecatol)
                .is_some_and(|t| t.wormholes.contains("GAMMA")),
            outcome == "against"
        );
    }
}

#[test]
fn wormhole_reconstruction_resolves_both_outcomes() {
    use std::collections::BTreeSet;
    use ti4_core::tactical::Location;
    for outcome in ["for", "against"] {
        let Some((board, mut state, mut game)) = setup() else {
            return;
        };
        let first = game
            .agenda
            .deck
            .iter()
            .find(|c| c.alias == "wormhole_recon")
            .unwrap()
            .clone();
        let second = game
            .agenda
            .deck
            .iter()
            .find(|c| c.alias == "economic_equality")
            .unwrap()
            .clone();
        game.agenda.deck = vec![second, first];
        let ship = state
            .units
            .values()
            .find(|u| u.kind.is_ship() && matches!(u.location, Location::Space(_)))
            .unwrap()
            .clone();
        let Location::Space(hex) = ship.location else {
            unreachable!()
        };
        state
            .terrain
            .entry(hex)
            .or_default()
            .wormholes
            .insert("ALPHA".into());
        if let Some(tokens) = state.tokens.get_mut(&hex) {
            tokens.remove(&ship.owner);
        }
        enter_agenda(&board, &mut state, &mut game);
        for _ in 0..game.players.len() {
            let seat = game.agenda.current(game.speaker).unwrap();
            game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
                .unwrap();
        }
        game.break_agenda_tie(&mut state, &board, game.speaker, outcome)
            .unwrap();
        assert_eq!(state.wormhole_reconstruction, outcome == "for");
        assert_eq!(game.agenda.has_law("wormhole_recon"), outcome == "for");
        if outcome == "against" {
            assert!(state.tokens[&hex].contains(&ship.owner));
        }
        let snapshot = ti4_core::save::encode(&board, &game, &state).unwrap();
        let (_, loaded) = ti4_core::save::decode(&board, &snapshot).unwrap();
        assert_eq!(loaded.wormhole_reconstruction, outcome == "for");
    }
}

#[test]
fn prophecy_deck_excludes_removed_base_agendas() {
    let Some((_, _, game)) = setup() else {
        return;
    };
    let aliases: std::collections::BTreeSet<_> =
        game.agenda.deck.iter().map(|c| c.alias.as_str()).collect();
    assert!(aliases.contains("rep_govt"));
    for removed in [
        "core_mining",
        "demilitarized_zone",
        "representative_government",
        "senate_sanctuary",
        "terraforming_initiative",
    ] {
        assert!(!aliases.contains(removed), "removed agenda {removed}");
    }
    assert_eq!(aliases.len(), game.agenda.deck.len());
}

#[test]
fn agenda_planet_law_updates_values() {
    use std::collections::BTreeSet;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    // Older saves may still contain this base-game law.
    let first = legacy_agenda("terraforming_initiative");
    let second = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "secret")
        .unwrap()
        .clone();
    game.agenda.deck = vec![second, first];
    enter_agenda(&board, &mut state, &mut game);
    let key = state.planet_owners.keys().next().unwrap().clone();
    let old = (
        state.production.resources[&key],
        state.production.influence[&key],
    );
    for _ in 0..game.players.len() {
        let seat = game.agenda.current(game.speaker).unwrap();
        game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
            .unwrap();
    }
    game.break_agenda_tie(
        &mut state,
        &board,
        game.speaker,
        &format!("planet:{}", key.1),
    )
    .unwrap();
    assert_eq!(state.production.resources[&key], old.0 + 1);
    assert_eq!(state.production.influence[&key], old.1 + 1);
    assert_eq!(state.planet_info[&key].attachments, 1);
}

#[test]
fn representative_government_changes_the_second_vote() {
    use std::collections::BTreeSet;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let first = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "rep_govt")
        .unwrap()
        .clone();
    let second = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "economic_equality")
        .unwrap()
        .clone();
    game.agenda.deck = vec![second, first];
    enter_agenda(&board, &mut state, &mut game);
    for _ in 0..game.players.len() {
        let seat = game.agenda.current(game.speaker).unwrap();
        game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
            .unwrap();
    }
    game.break_agenda_tie(&mut state, &board, game.speaker, "for")
        .unwrap();
    assert!(game.agenda.has_law("rep_govt"));
    let seat = game.agenda.current(game.speaker).unwrap();
    let planet = state
        .planet_owners
        .iter()
        .find(|(_, &owner)| owner == seat)
        .unwrap()
        .0
         .1
        .clone();
    assert!(game
        .cast_vote(&mut state, &board, seat, Some("for"), &[planet].into())
        .is_err());
    for _ in 0..game.players.len() {
        let seat = game.agenda.current(game.speaker).unwrap();
        game.cast_vote(&mut state, &board, seat, Some("for"), &BTreeSet::new())
            .unwrap();
    }
    assert!(matches!(game.turns.phase(), Phase::Draft { .. }));
    assert!(state.production.exhausted.is_empty());
}

#[test]
fn seed_empire_requires_speaker_to_choose_tied_players() {
    use std::collections::BTreeSet;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let first = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "seed_empire")
        .unwrap()
        .clone();
    let second = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "secret")
        .unwrap()
        .clone();
    game.agenda.deck = vec![second, first];
    enter_agenda(&board, &mut state, &mut game);
    for _ in 0..game.players.len() {
        let seat = game.agenda.current(game.speaker).unwrap();
        game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
            .unwrap();
    }
    game.break_agenda_tie(&mut state, &board, game.speaker, "for")
        .unwrap();
    assert!(game
        .agenda
        .session
        .as_ref()
        .unwrap()
        .pending_outcome
        .is_some());
    game.break_agenda_tie(&mut state, &board, game.speaker, "player:1")
        .unwrap();
    assert_eq!(game.players[1].points, 1);
    assert_eq!(game.agenda.session.as_ref().unwrap().number, 2);
}

#[test]
fn galactic_threat_predicts_once_and_gains_only_from_matching_voters() {
    use std::collections::BTreeSet;
    use ti4_core::resolution::{ResolutionChoice, ResolutionDecision};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let nekro = 0;
    game.players[nekro].faction = "nekro".into();
    state.technology.factions.insert(nekro, "nekro".into());
    state.technology.owned.insert(nekro, BTreeSet::new());
    state.technology.owned.insert(1, ["amd".into()].into());
    state.technology.owned.insert(2, ["gd".into()].into());
    let card = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "rep_govt")
        .unwrap()
        .clone();
    game.agenda.deck = vec![card.clone(), card];
    enter_agenda(&board, &mut state, &mut game);
    assert_eq!(game.pending_galactic_threat(), Some(nekro));
    let current = game.agenda.current(game.speaker).unwrap();
    assert_ne!(current, nekro);
    assert!(game
        .cast_vote(&mut state, &board, current, None, &BTreeSet::new())
        .is_err());
    game.predict_galactic_threat(&state, nekro, Some("for"))
        .unwrap();
    assert!(game
        .predict_galactic_threat(&state, nekro, Some("against"))
        .is_err());
    while let Some(seat) = game.agenda.current(game.speaker) {
        let key = state
            .planet_owners
            .iter()
            .find(|(_, &s)| s == seat)
            .unwrap()
            .0
            .clone();
        state
            .production
            .influence
            .insert(key.clone(), if seat == 1 { 2 } else { 1 });
        let outcome = if seat == 1 { "for" } else { "against" };
        game.cast_vote(&mut state, &board, seat, Some(outcome), &[key.1].into())
            .unwrap();
        if game.pending_resolution().is_some() {
            break;
        }
    }
    let Some(ResolutionChoice::GainTechnology { seat, options, .. }) =
        game.pending_resolution().cloned()
    else {
        panic!("Missing technology choice");
    };
    assert_eq!(seat, nekro);
    assert!(options.iter().all(|g| g.source == 1 && g.alias == "amd"));
    game.resolve_choice(
        &mut state,
        &board,
        nekro,
        ResolutionDecision::Technology(options[0].clone()),
    )
    .unwrap();
    assert!(state.technology.has(nekro, "amd"));
    assert_eq!(game.agenda.session.as_ref().unwrap().number, 2);
    assert_eq!(game.pending_galactic_threat(), None);
}

#[test]
fn technological_singularity_can_be_declined_and_used_once_per_combat() {
    use std::collections::BTreeSet;
    use ti4_core::{
        combat::Battle,
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    game.players[0].faction = "nekro".into();
    state.technology.factions.insert(0, "nekro".into());
    state.technology.owned.insert(0, BTreeSet::new());
    state
        .technology
        .owned
        .insert(1, ["amd".into(), "gd".into()].into());
    let h = board.tiles().next().unwrap().position;
    let mut ship = state
        .units
        .values()
        .find(|u| u.kind == Kind::Cruiser)
        .unwrap()
        .clone();
    state.units.retain(|_, u| u.location != Location::Space(h));
    for (id, owner) in [(10000, 0), (10001, 1), (10002, 1), (10003, 1), (10004, 1)] {
        ship.id = id;
        ship.owner = owner;
        ship.location = Location::Space(h);
        ship.combat_dice = 1;
        state.units.insert(id, ship.clone());
    }
    let mut battle = Battle::space(&state, h, 0).unwrap().unwrap();
    game.prepare_battle(&state, &board, &mut battle);
    for (round, target) in [10001, 10002, 10003].into_iter().enumerate() {
        battle.decline_retreat(1).unwrap();
        battle.decline_retreat(0).unwrap();
        let enemy_dice = vec![1; battle.dice_count(1)];
        battle.roll([&[10], &enemy_dice], [0, 0]).unwrap();
        battle.assign_hit(1, target, false).unwrap();
        game.collect_technological_singularity(&state, &mut battle);
        if round == 0 {
            assert!(matches!(
                game.pending_resolution(),
                Some(ResolutionChoice::GainTechnology { combat: true, .. })
            ));
            game.resolve_choice(&mut state, &board, 0, ResolutionDecision::Decline)
                .unwrap();
        } else if round == 1 {
            let Some(ResolutionChoice::GainTechnology { options, .. }) =
                game.pending_resolution().cloned()
            else {
                panic!("Missing choice");
            };
            game.resolve_choice(
                &mut state,
                &board,
                0,
                ResolutionDecision::Technology(options[0].clone()),
            )
            .unwrap();
            assert!(state.technology.has(0, &options[0].alias));
        } else {
            assert!(game.pending_resolution().is_none());
        }
        battle.finish_space_round(&mut state, &board).unwrap();
    }
}

#[test]
fn antivirus_blocks_singularity_for_its_holder() {
    use ti4_core::{
        combat::Battle,
        promissory::{Kind as NoteKind, Note},
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    game.players[0].faction = "nekro".into();
    state.technology.factions.insert(0, "nekro".into());
    state.technology.owned.insert(0, Default::default());
    state.technology.owned.insert(1, ["amd".into()].into());
    game.notes.push(Note {
        kind: NoteKind::Antivirus,
        owner: 0,
        holder: 1,
        in_play: false,
        attached_planet: None,
    });
    let h = board.tiles().next().unwrap().position;
    let mut ship = state
        .units
        .values()
        .find(|u| u.kind == Kind::Cruiser)
        .unwrap()
        .clone();
    state.units.retain(|_, u| u.location != Location::Space(h));
    for (id, owner) in [(10000, 0), (10001, 1)] {
        ship.id = id;
        ship.owner = owner;
        ship.location = Location::Space(h);
        ship.combat_dice = 1;
        state.units.insert(id, ship.clone());
    }
    let mut battle = Battle::space(&state, h, 0).unwrap().unwrap();
    game.prepare_battle(&state, &board, &mut battle);
    assert_eq!(game.pending_antivirus(), Some((1, 0)));
    assert!(game.resolve_antivirus(0, true).is_err());
    game.resolve_antivirus(1, true).unwrap();
    assert!(game.antivirus_blocks(0, 1));
    assert!(!game.antivirus_blocks(0, 2));
    battle.decline_retreat(1).unwrap();
    battle.decline_retreat(0).unwrap();
    battle.roll([&[10], &[1]], [0, 0]).unwrap();
    battle.assign_hit(1, 10001, false).unwrap();
    game.collect_technological_singularity(&state, &mut battle);
    assert!(game.pending_resolution().is_none());
}

#[test]
fn winnu_reclamation_offers_each_structure_after_taking_mecatol() {
    use ti4_core::{
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    game.players[seat].faction = "winnu".into();
    state.technology.factions.insert(seat, "winnu".into());
    game.custodians_removed = true;
    let system = *state
        .planets
        .iter()
        .find(|(_, p)| p.contains("mr"))
        .unwrap()
        .0;
    let mut infantry = state
        .units
        .values()
        .find(|u| u.kind == Kind::Infantry)
        .unwrap()
        .clone();
    infantry.id = 99999;
    infantry.owner = seat;
    infantry.location = Location::Planet {
        system,
        planet: "mr".into(),
    };
    state.units.insert(infantry.id, infantry);
    let activation = game.activate(&mut state, &board, system).unwrap();
    state.claim(&activation, "mr").unwrap();
    game.finish_tactical(&mut state, activation).unwrap();
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::Reclamation {
            kind: Kind::Pds,
            ..
        })
    ));
    game.resolve_choice(&mut state, &board, seat, ResolutionDecision::Place(true))
        .unwrap();
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::Reclamation {
            kind: Kind::SpaceDock,
            ..
        })
    ));
    game.resolve_choice(&mut state, &board, seat, ResolutionDecision::Place(false))
        .unwrap();
    assert!(game.pending_resolution().is_none());
    assert!(state.units.values().any(|u| u.owner == seat
        && u.kind == Kind::Pds
        && u.location
            == (Location::Planet {
                system,
                planet: "mr".into()
            })));
}

#[test]
fn quash_replaces_the_revealed_agenda_before_predictions_and_votes() {
    use std::collections::BTreeSet;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    game.players[0].faction = "xxcha".into();
    game.players[1].faction = "nekro".into();
    let first = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "rep_govt")
        .unwrap()
        .clone();
    let second = game
        .agenda
        .deck
        .iter()
        .find(|c| c.alias == "revolution")
        .unwrap()
        .clone();
    game.agenda.deck = vec![second.clone(), first.clone()];
    enter_agenda(&board, &mut state, &mut game);
    game.players[0].strategic = 2;
    assert_eq!(game.pending_quash(), Some(0));
    assert_eq!(game.pending_galactic_threat(), None);
    let voter = game.agenda.current(game.speaker).unwrap();
    assert!(game
        .cast_vote(&mut state, &board, voter, None, &BTreeSet::new())
        .is_err());
    let tokens = game.players[0].strategic;
    game.resolve_quash(&board, &mut state, 0, true).unwrap();
    assert_eq!(game.players[0].strategic, tokens - 1);
    assert_eq!(
        game.agenda.session.as_ref().unwrap().card.alias,
        second.alias
    );
    assert!(game.agenda.discard.iter().any(|c| c.alias == first.alias));
    if game.pending_quash().is_some() {
        game.resolve_quash(&board, &mut state, 0, false).unwrap();
    }
    assert_eq!(game.pending_galactic_threat(), Some(1));
}

#[test]
fn naalu_foresight_moves_ships_and_cargo_before_combat() {
    use ti4_core::tactical::{Kind, Location};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let active = game.turns.active();
    let naalu = (active + 1) % game.players.len();
    game.players[naalu].faction = "naalu".into();
    state.technology.factions.insert(naalu, "naalu".into());
    game.players[naalu].strategic = 2;
    let target = *state
        .planets
        .iter()
        .find(|(_, p)| p.contains("mr"))
        .unwrap()
        .0;
    let source = board
        .neighbors(target)
        .find(|t| !board.is_home_system(t.position))
        .unwrap()
        .position;
    let mut ship = state
        .units
        .values()
        .find(|u| u.kind == Kind::Carrier)
        .unwrap()
        .clone();
    state
        .units
        .retain(|_, u| !matches!(u.location, Location::Space(h) if h == target || h == source));
    ship.id = 90000;
    ship.owner = active;
    ship.move_value = 3;
    ship.location = Location::Space(source);
    state.units.insert(ship.id, ship.clone());
    ship.id = 90001;
    ship.owner = naalu;
    ship.location = Location::Space(target);
    state.units.insert(ship.id, ship);
    let mut infantry = state
        .units
        .values()
        .find(|u| u.kind == Kind::Infantry)
        .unwrap()
        .clone();
    infantry.id = 90002;
    infantry.owner = naalu;
    infantry.location = Location::Cargo { carrier: 90001 };
    state.units.insert(infantry.id, infantry);
    let mut activation = game.activate(&mut state, &board, target).unwrap();
    let abilities = state.technology.movement(active);
    state
        .move_ship(&board, &mut activation, 90000, &[], &abilities, false)
        .unwrap();
    assert!(game.open_foresight(&state, &board, &mut activation));
    assert_eq!(game.pending_foresight(), Some((naalu, target)));
    assert!(game
        .resolve_foresight(&mut state, &board, naalu, Some(target))
        .is_err());
    let dest = game.foresight_destinations(&state, &board, naalu, target)[0];
    game.resolve_foresight(&mut state, &board, naalu, Some(dest))
        .unwrap();
    assert_eq!(state.units[&90001].location, Location::Space(dest));
    assert_eq!(
        state.units[&90002].location,
        Location::Cargo { carrier: 90001 }
    );
    assert!(state.tokens[&dest].contains(&naalu));
    assert_eq!(game.players[naalu].strategic, 1);
    assert!(!game.open_foresight(&state, &board, &mut activation));
}

#[test]
fn acamar_triggers_once_after_movement_into_a_system_without_planets() {
    use ti4_core::{
        hex::Hex,
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::{Kind, Location},
    };
    let Some((_, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let active = game.turns.active();
    let agent = (active + 1) % game.players.len();
    game.players[agent].faction = "empyrean".into();
    let board =
        Board::from_json(r#"{"tiles":[{"q":0,"r":0,"id":"01"},{"q":1,"r":0,"id":"02"}]}"#).unwrap();
    let origin = Hex { q: 0, r: 0 };
    let target = Hex { q: 1, r: 0 };
    let mut ship = state
        .units
        .values()
        .find(|u| u.kind == Kind::Cruiser)
        .unwrap()
        .clone();
    ship.id = 90000;
    ship.owner = active;
    ship.location = Location::Space(origin);
    state.units.clear();
    state.units.insert(ship.id, ship);
    state.tokens.clear();
    state.terrain.clear();
    state.planets.remove(&target);
    let mut activation = game.activate(&mut state, &board, target).unwrap();
    let abilities = state.technology.movement(active);
    state
        .move_ship(&board, &mut activation, 90000, &[], &abilities, false)
        .unwrap();
    assert!(game.open_empyrean_agent(&state, &mut activation));
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::EmpyreanAgent { seat, target }) if *seat == agent && *target == active)
    );
    game.resolve_choice(&mut state, &board, agent, ResolutionDecision::Place(true))
        .unwrap();
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::RiderCommands { seat, count: 1 }) if *seat == active)
    );
    game.resolve_choice(
        &mut state,
        &board,
        active,
        ResolutionDecision::Allocation(ti4_core::game::Allocation {
            tactical: 1,
            ..Default::default()
        }),
    )
    .unwrap();
    assert!(!game.open_empyrean_agent(&state, &mut activation));
    game.finish_tactical(&mut state, activation).unwrap();
    assert!(game.pending_resolution().is_none());
}

#[test]
fn yin_devotion_sacrifices_a_ship_and_allows_sustain() {
    use ti4_core::{
        combat::{Battle, Outcome},
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    game.players[0].faction = "yin".into();
    state.technology.factions.insert(0, "yin".into());
    let h = board.tiles().next().unwrap().position;
    let mut ship = state
        .units
        .values()
        .find(|u| u.kind == Kind::Cruiser)
        .unwrap()
        .clone();
    state.units.retain(|_, u| u.location != Location::Space(h));
    for (id, owner) in [(10000, 0), (10001, 0), (10002, 1)] {
        ship.id = id;
        ship.owner = owner;
        ship.location = Location::Space(h);
        ship.combat_dice = 1;
        ship.sustain = owner == 1;
        state.units.insert(id, ship.clone());
    }
    let mut battle = Battle::space(&state, h, 0).unwrap().unwrap();
    game.prepare_battle(&state, &board, &mut battle);
    battle.decline_retreat(1).unwrap();
    battle.decline_retreat(0).unwrap();
    battle.roll([&[1, 1], &[1]], [0, 0]).unwrap();
    battle.finish_space_round(&mut state, &board).unwrap();
    assert_eq!(battle.devotion_side(), Some(0));
    assert!(battle.use_devotion(&state, Some((10002, 10000))).is_err());
    battle.use_devotion(&state, Some((10000, 10002))).unwrap();
    assert!(battle.devotion_can_sustain());
    battle.resolve_devotion_hit(true).unwrap();
    assert_eq!(battle.sustain_reaction(), Some((1, 10002)));
    battle.close_sustain_reaction();
    assert_eq!(battle.outcome(), Outcome::Ongoing);
    assert_eq!(battle.retreat_stage(), Some(1));
    battle.decline_retreat(1).unwrap();
    battle.decline_retreat(0).unwrap();
    battle.roll([&[1], &[1]], [0, 0]).unwrap();
    battle.finish_space_round(&mut state, &board).unwrap();
    battle.use_devotion(&state, None).unwrap();
    assert_eq!(battle.retreat_stage(), Some(1));
}

#[test]
fn signal_jamming_places_an_opponents_token_without_accepting_invalid_targets() {
    use ti4_core::{
        game::{Card, Component},
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    let target = (seat + 1) % game.players.len();
    game.players[seat].actions.push(Card {
        alias: "jamming".into(),
        name: "Signal Jamming".into(),
        text: String::new(),
        points: 0,
        phase: "Action".into(),
        source: "pok".into(),
    });
    let h = board
        .tiles()
        .find(|t| !board.is_home_system(t.position))
        .unwrap()
        .position;
    let mut ship = state
        .units
        .values()
        .find(|u| u.kind == Kind::Cruiser)
        .unwrap()
        .clone();
    ship.id = 99000;
    ship.owner = seat;
    ship.location = Location::Space(h);
    state.units.insert(ship.id, ship);
    state.tokens.entry(h).or_default().remove(&target);
    assert!(game
        .signal_jamming_systems(&state, &board, seat)
        .contains(&h));
    assert!(game
        .component(
            &mut state,
            &board,
            Component::SignalJamming {
                card: "jamming".into(),
                system: h,
                target: seat
            }
        )
        .is_err());
    assert_eq!(game.players[seat].actions.len(), 1);
    game.component(
        &mut state,
        &board,
        Component::SignalJamming {
            card: "jamming".into(),
            system: h,
            target,
        },
    )
    .unwrap();
    assert!(state.tokens[&h].contains(&target));
    assert!(game.players[seat].actions.is_empty());
}

#[test]
fn search_warrant_draws_two_and_reveals_only_the_elected_players_objectives() {
    use std::collections::BTreeSet;
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let get = |alias: &str| {
        game.agenda
            .deck
            .iter()
            .find(|c| c.alias == alias)
            .unwrap()
            .clone()
    };
    game.agenda.deck = vec![get("economic_equality"), get("warrant")];
    enter_agenda(&board, &mut state, &mut game);
    let voter = game.agenda.current(game.speaker).unwrap();
    let target = (voter + 1) % game.players.len();
    let before = game.players[target].secrets.len();
    let planet = state
        .planet_owners
        .iter()
        .find(|(k, &s)| s == voter && state.production.influence.get(*k).copied().unwrap_or(0) > 0)
        .unwrap()
        .0
         .1
        .clone();
    game.cast_vote(
        &mut state,
        &board,
        voter,
        Some(&format!("player:{target}")),
        &[planet].into(),
    )
    .unwrap();
    while game.agenda.session.as_ref().is_some_and(|s| s.number == 1) {
        let seat = game.agenda.current(game.speaker).unwrap();
        game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
            .unwrap();
    }
    assert_eq!(game.players[target].secrets.len(), before + 2);
    assert!(game.agenda.owned_by("warrant", target));
    assert!(!game.agenda.owned_by("warrant", voter));
    assert_eq!(game.pending_secret_discard(), None);
}

#[test]
fn research_grant_ignores_prerequisites_and_removes_available_fleet_tokens() {
    use std::collections::BTreeSet;
    use ti4_core::resolution::{ResolutionChoice, ResolutionDecision};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let get = |alias: &str| {
        game.agenda
            .deck
            .iter()
            .find(|c| c.alias == alias)
            .unwrap()
            .clone()
    };
    game.agenda.deck = vec![get("economic_equality"), get("grant_reallocation")];
    enter_agenda(&board, &mut state, &mut game);
    let voter = game.agenda.current(game.speaker).unwrap();
    let target = (voter + 1) % game.players.len();
    let planet = state
        .planet_owners
        .iter()
        .find(|(k, &s)| s == voter && state.production.influence.get(*k).copied().unwrap_or(0) > 0)
        .unwrap()
        .0
         .1
        .clone();
    game.cast_vote(
        &mut state,
        &board,
        voter,
        Some(&format!("player:{target}")),
        &[planet].into(),
    )
    .unwrap();
    while game.agenda.session.as_ref().is_some_and(|s| s.number == 1) {
        let seat = game.agenda.current(game.speaker).unwrap();
        game.cast_vote(&mut state, &board, seat, None, &BTreeSet::new())
            .unwrap();
    }
    let Some(ResolutionChoice::ResearchGrant { options, .. }) = game.pending_resolution() else {
        panic!("Missing grant")
    };
    let alias = options
        .iter()
        .find(|a| {
            state.technology.catalog.cards[*a]
                .requirements
                .as_deref()
                .unwrap_or("")
                .len()
                >= 2
        })
        .unwrap()
        .clone();
    state.production.fleet_supply.insert(target, 1);
    assert!(game
        .resolve_choice(
            &mut state,
            &board,
            target,
            ResolutionDecision::Grant("invalid".into())
        )
        .is_err());
    game.resolve_choice(
        &mut state,
        &board,
        target,
        ResolutionDecision::Grant(alias.clone()),
    )
    .unwrap();
    assert!(state.technology.has(target, &alias));
    assert_eq!(state.production.fleet_supply[&target], 0);
}

#[test]
fn muaat_commander_unlocks_on_production_and_rewards_spending_strategy_tokens() {
    use ti4_core::{
        game::Component,
        production::Order,
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    game.players[seat].faction = "muaat".into();
    state.technology.factions.insert(seat, "muaat".into());
    let profile = state.production.profiles[&(seat, Kind::Cruiser)].clone();
    state
        .production
        .profiles
        .insert((seat, Kind::WarSun), profile);
    state.production.war_sun.insert(seat);
    state.production.fleet_supply.insert(seat, 10);
    state.production.trade_goods.insert(seat, 20);
    let system = state
        .units
        .values()
        .find_map(|u| match u.location {
            Location::Planet { system, .. } if u.owner == seat && u.kind == Kind::SpaceDock => {
                Some(system)
            }
            _ => None,
        })
        .unwrap();
    assert!(!game.commander_unlocked(&state, seat));
    let activation = game.activate(&mut state, &board, system).unwrap();
    let order = Order {
        hacan_hero: false,
        ground_placements: Vec::new(),
        units: [(Kind::WarSun, 1)].into(),
        trade_goods: 10,
        ..Order::default()
    };
    game.produce_tactical(&mut state, &activation, &order, None)
        .unwrap();
    assert!(game.commander_unlocked(&state, seat));
    game.finish_tactical(&mut state, activation).unwrap();
    game.end_turn(&mut state).unwrap();
    while game.turns.active() != seat {
        game.turns.complete_action(false).unwrap();
        game.end_turn(&mut state).unwrap();
    }
    game.players[seat].strategic = 1;
    let before = state.production.trade_goods[&seat];
    game.component(
        &mut state,
        &board,
        Component::StarForge {
            system,
            kind: Kind::Fighter,
        },
    )
    .unwrap();
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::CommanderTradeGood { seat: s, .. }) if *s == seat)
    );
    game.resolve_choice(&mut state, &board, seat, ResolutionDecision::Place(true))
        .unwrap();
    assert_eq!(state.production.trade_goods[&seat], before + 1);
}

#[test]
fn titans_commander_rewards_production_after_five_structures() {
    use ti4_core::{
        production::Order,
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    game.players[seat].faction = "titans".into();
    state.technology.factions.insert(seat, "titans".into());
    let dock = state
        .units
        .values()
        .find(|u| u.owner == seat && u.kind == Kind::SpaceDock)
        .unwrap()
        .clone();
    let Location::Planet { system, .. } = dock.location else {
        panic!("Expected dock")
    };
    for id in 99000..99005 {
        let mut copy = dock.clone();
        copy.id = id;
        state.units.insert(id, copy);
    }
    state.production.trade_goods.insert(seat, 10);
    let activation = game.activate(&mut state, &board, system).unwrap();
    let order = Order {
        hacan_hero: false,
        ground_placements: Vec::new(),
        units: [(Kind::Fighter, 2)].into(),
        trade_goods: 1,
        ..Order::default()
    };
    game.produce_tactical(&mut state, &activation, &order, None)
        .unwrap();
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::CommanderTradeGood { faction, .. }) if faction == "titans")
    );
    let before = state.production.trade_goods[&seat];
    game.resolve_choice(&mut state, &board, seat, ResolutionDecision::Place(false))
        .unwrap();
    assert_eq!(state.production.trade_goods[&seat], before);
    game.finish_tactical(&mut state, activation).unwrap();
}

#[test]
fn l1z1x_commander_ignores_planetary_shields_after_unlocking() {
    use ti4_core::{
        fire::FireWindow,
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let seat = game.turns.active();
    let enemy = (seat + 1) % game.players.len();
    game.players[seat].faction = "l1z1x".into();
    state.technology.factions.insert(seat, "l1z1x".into());
    let (system, planet) = state
        .planets
        .iter()
        .find_map(|(&h, p)| {
            (!board.is_home_system(h))
                .then(|| p.iter().next().map(|p| (h, p.clone())))
                .flatten()
        })
        .unwrap();
    let template = state
        .units
        .values()
        .find(|u| u.kind == Kind::Cruiser)
        .unwrap()
        .clone();
    state.units.retain(|_, u| !matches!(&u.location, Location::Space(h) if *h == system)
        && !matches!(&u.location, Location::Planet { system: h, planet: p } if *h == system && p == &planet));
    for id in 99000..99004 {
        let mut unit = template.clone();
        unit.id = id;
        unit.owner = seat;
        unit.kind = Kind::Dreadnought;
        unit.location = Location::Space(system);
        state.units.insert(id, unit);
    }
    for (id, kind) in [(99004, Kind::Pds), (99005, Kind::Infantry)] {
        let mut unit = template.clone();
        unit.id = id;
        unit.owner = enemy;
        unit.kind = kind;
        unit.location = Location::Planet {
            system,
            planet: planet.clone(),
        };
        state.units.insert(id, unit);
    }
    state
        .production
        .profiles
        .get_mut(&(enemy, Kind::Pds))
        .unwrap()
        .planetary_shield = true;
    state.production.fleet_supply.insert(seat, 10);
    assert!(game.commander_unlocked(&state, seat));
    assert!(!FireWindow::bombard_targets(&state, system, seat).contains(&planet));
    let activation = game.activate(&mut state, &board, system).unwrap();
    assert!(FireWindow::bombard_targets(&state, system, seat).contains(&planet));
    game.finish_tactical(&mut state, activation).unwrap();
    for id in 99000..99004 {
        state.units.remove(&id);
    }
    assert!(game.commander_unlocked(&state, seat));
}

#[test]
fn sol_commander_places_infantry_at_the_start_of_a_controlled_ground_combat() {
    use ti4_core::{
        combat::Battle,
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let attacker = 0;
    let defender = 1;
    game.players[defender].faction = "sol".into();
    state.technology.factions.insert(defender, "sol".into());
    let (system, planet) = state
        .planets
        .iter()
        .find_map(|(&h, p)| p.iter().next().map(|p| (h, p.clone())))
        .unwrap();
    state
        .planet_owners
        .insert((system, planet.clone()), defender);
    state
        .production
        .resources
        .insert((system, planet.clone()), 12);
    let mut infantry = state
        .units
        .values()
        .find(|u| u.kind == Kind::Infantry)
        .unwrap()
        .clone();
    state.units.retain(|_, u| {
        u.location
            != (Location::Planet {
                system,
                planet: planet.clone(),
            })
    });
    for (id, owner) in [(99000, attacker), (99001, defender)] {
        infantry.id = id;
        infantry.owner = owner;
        infantry.location = Location::Planet {
            system,
            planet: planet.clone(),
        };
        infantry.combat_dice = 1;
        state.units.insert(id, infantry.clone());
    }
    let mut battle = Battle::ground(&state, system, &planet, attacker)
        .unwrap()
        .unwrap();
    game.prepare_battle(&state, &board, &mut battle);
    assert!(battle.sol_reinforcement().is_some());
    assert!(battle.roll([&[1], &[1]], [0, 0]).is_err());
    let before = state.units.len();
    game.resolve_sol_reinforcement(&mut state, &mut battle, true)
        .unwrap();
    assert_eq!(state.units.len(), before + 1);
    assert_eq!(battle.dice_count(1), 2);
    assert!(battle.sol_reinforcement().is_none());
    assert!(game
        .resolve_sol_reinforcement(&mut state, &mut battle, true)
        .is_err());
}

#[test]
fn kuuasi_reinforces_combat_and_returns_excess_fleet() {
    use ti4_core::{
        combat::Battle,
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    game.players[0].faction = "keleresa".into();
    game.players[0].scored_public = ["a".into(), "b".into(), "c".into()].into();
    state.technology.factions.insert(0, "keleresa".into());
    let system = board.tiles().next().unwrap().position;
    let mut cruiser = state
        .units
        .values()
        .find(|u| u.kind == Kind::Cruiser)
        .unwrap()
        .clone();
    state
        .units
        .retain(|_, u| u.location != Location::Space(system));
    for (id, owner) in [(10000, 0), (10001, 1)] {
        cruiser.id = id;
        cruiser.owner = owner;
        cruiser.location = Location::Space(system);
        state.units.insert(id, cruiser.clone());
    }
    state.production.fleet_supply.insert(0, 2);
    let mut battle = Battle::space(&state, system, 0).unwrap().unwrap();
    game.prepare_battle(&state, &board, &mut battle);
    assert_eq!(battle.kuuasi_pending(), Some(0));
    assert!(battle.decline_retreat(1).is_err());
    let options = game.kuuasi_options(&state, &battle);
    let picks: Vec<_> = options
        .iter()
        .enumerate()
        .filter_map(|(i, (k, s))| (*k == Kind::Cruiser && s.is_none()).then_some(i))
        .take(2)
        .collect();
    assert_eq!(picks.len(), 2);
    let (ships, excess) = game.kuuasi_fleet_choices(&state, &battle, &picks).unwrap();
    assert_eq!(excess, 1);
    assert!(game
        .resolve_kuuasi(&mut state, &mut battle, &picks, &[])
        .is_err());
    game.resolve_kuuasi(&mut state, &mut battle, &picks, &ships[..excess])
        .unwrap();
    assert_eq!(battle.side(0).unwrap().len(), 2);
    assert!(!game.hero_unlocked(0));
    assert!(battle.kuuasi_pending().is_none());
    battle.decline_retreat(1).unwrap();
    battle.decline_retreat(0).unwrap();
}

#[test]
fn kuuasi_can_replace_a_flagship_destroyed_in_an_earlier_round() {
    use ti4_core::{
        combat::Battle,
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    game.players[0].faction = "keleresa".into();
    game.players[0].scored_public = ["a".into(), "b".into(), "c".into()].into();
    state.technology.factions.insert(0, "keleresa".into());
    let system = board.tiles().next().unwrap().position;
    let mut ship = state
        .units
        .values()
        .find(|u| u.kind == Kind::Cruiser)
        .unwrap()
        .clone();
    state.units.retain(|_, u| {
        u.location != Location::Space(system) && !(u.owner == 0 && u.kind == Kind::Flagship)
    });
    for (id, owner, kind) in [
        (10000, 0, Kind::Cruiser),
        (10001, 1, Kind::Cruiser),
        (10002, 0, Kind::Flagship),
    ] {
        ship.id = id;
        ship.owner = owner;
        ship.kind = kind;
        ship.location = Location::Space(system);
        ship.combat_dice = 1;
        state.units.insert(id, ship.clone());
    }
    let mut battle = Battle::space(&state, system, 0).unwrap().unwrap();
    game.prepare_battle(&state, &board, &mut battle);
    game.resolve_kuuasi(&mut state, &mut battle, &[], &[])
        .unwrap();
    battle.decline_retreat(1).unwrap();
    battle.decline_retreat(0).unwrap();
    battle.roll([&[1, 1], &[10]], [0, 0]).unwrap();
    battle.assign_hit(0, 10002, false).unwrap();
    battle.finish_space_round(&mut state, &board).unwrap();
    assert_eq!(battle.kuuasi_pending(), Some(0));
    let pick = game
        .kuuasi_options(&state, &battle)
        .iter()
        .position(|(k, s)| *k == Kind::Flagship && s.is_none())
        .unwrap();
    game.resolve_kuuasi(&mut state, &mut battle, &[pick], &[])
        .unwrap();
    assert!(battle
        .side(0)
        .unwrap()
        .keys()
        .any(|id| state.units[id].kind == Kind::Flagship));
    assert_eq!(
        state
            .units
            .values()
            .filter(|u| u.owner == 0 && u.kind == Kind::Flagship)
            .count(),
        1
    );
}

#[test]
fn yin_agent_can_replace_the_last_ship_during_combat() {
    use ti4_core::{
        combat::{Battle, Outcome},
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    game.players[2].faction = "yin".into();
    state.technology.factions.insert(2, "yin".into());
    let system = board.tiles().next().unwrap().position;
    let mut ship = state
        .units
        .values()
        .find(|u| u.kind == Kind::Cruiser)
        .unwrap()
        .clone();
    state
        .units
        .retain(|_, u| u.location != Location::Space(system));
    for (id, owner) in [(10000, 0), (10001, 1)] {
        ship.id = id;
        ship.owner = owner;
        ship.location = Location::Space(system);
        ship.combat_dice = 1;
        ship.combat_hits_on = 8;
        ship.sustain = false;
        state.units.insert(id, ship.clone());
    }
    let mut battle = Battle::space(&state, system, 0).unwrap().unwrap();
    game.prepare_battle(&state, &board, &mut battle);
    battle.decline_retreat(1).unwrap();
    battle.decline_retreat(0).unwrap();
    battle.roll([&[1], &[10]], [0, 0]).unwrap();
    battle.assign_hit(0, 10000, false).unwrap();
    game.collect_yin_agent(&mut state, &mut battle);
    assert_eq!(
        battle.yin_agent().map(|o| (o.0, o.1, o.2)),
        Some((2, 0, Kind::Fighter))
    );
    assert_eq!(battle.outcome(), Outcome::Ongoing);
    assert!(game.resolve_yin_agent(&mut state, &mut battle, 3).is_err());
    game.resolve_yin_agent(&mut state, &mut battle, 2).unwrap();
    assert_eq!(battle.side(0).unwrap().len(), 2);
    assert!(!state.units.contains_key(&10000));
    assert!(game.resolve_yin_agent(&mut state, &mut battle, 2).is_err());
    assert!(battle.yin_agent().is_none());
}

#[test]
fn yin_agent_places_infantry_on_the_battle_planet() {
    use ti4_core::{
        combat::Battle,
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    game.players[2].faction = "yin".into();
    state.technology.factions.insert(2, "yin".into());
    let mut infantry = state
        .units
        .values()
        .find(|u| u.kind == Kind::Infantry)
        .unwrap()
        .clone();
    let Location::Planet { system, planet } = infantry.location.clone() else {
        panic!("Expected planet")
    };
    state.units.retain(|_, u| u.location != infantry.location);
    for (id, owner) in [(10000, 0), (10001, 1)] {
        infantry.id = id;
        infantry.owner = owner;
        infantry.combat_dice = 1;
        infantry.combat_hits_on = 8;
        state.units.insert(id, infantry.clone());
    }
    let mut battle = Battle::ground(&state, system, &planet, 0).unwrap().unwrap();
    game.prepare_battle(&state, &board, &mut battle);
    battle.roll([&[1], &[10]], [0, 0]).unwrap();
    battle.assign_hit(0, 10000, false).unwrap();
    game.collect_yin_agent(&mut state, &mut battle);
    assert_eq!(battle.yin_agent().map(|o| o.2), Some(Kind::Infantry));
    game.resolve_yin_agent(&mut state, &mut battle, 2).unwrap();
    assert_eq!(battle.side(0).unwrap().len(), 2);
    assert!(battle
        .side(0)
        .unwrap()
        .keys()
        .all(|id| state.units[id].location
            == Location::Planet {
                system,
                planet: planet.clone()
            }));
}

#[test]
fn mentak_commander_requires_a_space_victory_and_opponent_chooses_the_note() {
    use ti4_core::{
        combat::Battle,
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    game.players[0].faction = "mentak".into();
    state.technology.factions.insert(0, "mentak".into());
    let system = board.tiles().next().unwrap().position;
    let other_system = board
        .tiles()
        .find(|t| t.position != system)
        .unwrap()
        .position;
    let mut ship = state
        .units
        .values()
        .find(|u| u.kind == Kind::Cruiser)
        .unwrap()
        .clone();
    state.units.retain(|_, u| {
        u.location != Location::Space(system) && !(u.owner == 0 && u.kind == Kind::Cruiser)
    });
    assert!(!game.commander_unlocked(&state, 0));
    for (id, owner, location) in [
        (10000, 0, Location::Space(system)),
        (10001, 1, Location::Space(system)),
        (10002, 0, Location::Space(other_system)),
        (10003, 0, Location::Space(other_system)),
        (10004, 0, Location::Space(other_system)),
    ] {
        ship.id = id;
        ship.owner = owner;
        ship.location = location;
        ship.combat_dice = 1;
        ship.combat_hits_on = 8;
        ship.sustain = false;
        state.units.insert(id, ship.clone());
    }
    let mut battle = Battle::space(&state, system, 0).unwrap().unwrap();
    game.prepare_battle(&state, &board, &mut battle);
    assert!(game.commander_unlocked(&state, 0));
    if battle.ambush_side().is_some() {
        battle.roll_ambush(&[], &[]).unwrap();
    }
    battle.decline_retreat(1).unwrap();
    battle.decline_retreat(0).unwrap();
    battle.roll([&[10], &[1]], [0, 0]).unwrap();
    battle.assign_hit(1, 10001, false).unwrap();
    game.record_combat_end(&state, &board, &battle);
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::MentakCommander {
            seat: 0,
            opponent: 1
        })
    ));
    game.resolve_choice(&mut state, &board, 0, ResolutionDecision::Place(true))
        .unwrap();
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::MentakNote {
            seat: 1,
            recipient: 0
        })
    ));
    let index = game
        .notes
        .iter()
        .position(|n| n.holder == 1 && !n.in_play && n.kind.available())
        .unwrap();
    assert!(game
        .resolve_choice(&mut state, &board, 0, ResolutionDecision::Note(index))
        .is_err());
    game.resolve_choice(&mut state, &board, 1, ResolutionDecision::Note(index))
        .unwrap();
    assert_eq!(game.notes[index].holder, 0);
    assert!(game.pending_resolution().is_none());
}

#[test]
fn activation_triggers_eres_siphons_and_neuroglaive_before_movement() {
    use ti4_core::tactical::{Abilities, Kind, Location};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let active = game.turns.active();
    let enemy = (active + 1) % game.players.len();
    let target = board
        .tiles()
        .find(|t| {
            !state
                .tokens
                .get(&t.position)
                .is_some_and(|s| s.contains(&active))
        })
        .unwrap()
        .position;
    let other = board
        .tiles()
        .find(|t| t.position != target)
        .unwrap()
        .position;
    let mut ship = state
        .units
        .values()
        .find(|u| u.kind == Kind::Cruiser)
        .unwrap()
        .clone();
    state.units.retain(|_, u| {
        u.location != Location::Space(target)
            && !(u.owner == active && u.kind.is_ship() && u.location == Location::Space(other))
    });
    for (id, owner, system) in [
        (10000, enemy, target),
        (10001, active, other),
        (10002, active, other),
        (10003, active, other),
    ] {
        ship.id = id;
        ship.owner = owner;
        ship.location = Location::Space(system);
        state.units.insert(id, ship.clone());
    }
    state
        .technology
        .owned
        .entry(enemy)
        .or_default()
        .extend(["ers".into(), "ng".into()]);
    state.production.fleet_supply.insert(active, 3);
    let goods = state
        .production
        .trade_goods
        .get(&enemy)
        .copied()
        .unwrap_or(0);
    let mut activation = game.activate(&mut state, &board, target).unwrap();
    assert!(!activation.can_cancel());
    assert_eq!(state.production.trade_goods[&enemy], goods + 4);
    assert_eq!(state.production.fleet_supply[&active], 2);
    assert!(state.fleet_violation().is_some());
    assert!(game
        .move_tactical_ship(
            &mut state,
            &board,
            &mut activation,
            10001,
            &[],
            &Abilities::default(),
            false
        )
        .is_err());
    state.return_fleet_ship(active, other, 10001).unwrap();
    assert!(state.fleet_violation().is_none());
}

#[test]
fn dacxive_animators_places_infantry_after_a_ground_victory() {
    use ti4_core::{
        combat::Battle,
        resolution::{ResolutionChoice, ResolutionDecision},
        tactical::{Kind, Location},
    };
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    state
        .technology
        .owned
        .entry(0)
        .or_default()
        .insert("dxa".into());
    let mut unit = state
        .units
        .values()
        .find(|u| u.kind == Kind::Infantry)
        .unwrap()
        .clone();
    let Location::Planet { system, planet } = unit.location.clone() else {
        panic!("Expected planet")
    };
    state.units.retain(|_, u| u.location != unit.location);
    for (id, owner) in [(10000, 0), (10001, 1)] {
        unit.id = id;
        unit.owner = owner;
        unit.combat_dice = 1;
        unit.combat_hits_on = 8;
        state.units.insert(id, unit.clone());
    }
    let mut battle = Battle::ground(&state, system, &planet, 0).unwrap().unwrap();
    game.prepare_battle(&state, &board, &mut battle);
    battle.roll([&[10], &[1]], [0, 0]).unwrap();
    battle.assign_hit(1, 10001, false).unwrap();
    game.record_combat_end(&state, &board, &battle);
    assert!(matches!(
        game.pending_resolution(),
        Some(ResolutionChoice::Dacxive { seat: 0, .. })
    ));
    battle.apply(&mut state).unwrap();
    let before = state.units.len();
    game.resolve_choice(&mut state, &board, 0, ResolutionDecision::Place(true))
        .unwrap();
    assert_eq!(state.units.len(), before + 1);
    assert_eq!(
        state
            .units
            .values()
            .filter(|u| u.owner == 0
                && u.kind == Kind::Infantry
                && u.location
                    == (Location::Planet {
                        system,
                        planet: planet.clone()
                    }))
            .count(),
        2
    );
}

#[test]
fn shielding_cancels_two_hits_and_duranium_repairs_only_in_a_later_round() {
    use ti4_core::{
        combat::Battle,
        tactical::{Kind, Location},
    };
    let Some((board, mut state, _)) = setup() else {
        return;
    };
    let system = board.tiles().next().unwrap().position;
    state.technology.factions.insert(0, "sol".into());
    state.technology.factions.insert(1, "sol".into());
    state
        .technology
        .owned
        .entry(1)
        .or_default()
        .extend(["nes".into(), "da".into()]);
    let mut ship = state
        .units
        .values()
        .find(|u| u.kind == Kind::Cruiser)
        .unwrap()
        .clone();
    state
        .units
        .retain(|_, u| u.location != Location::Space(system));
    for (id, owner, kind, dice, sustain) in [
        (10000, 0, Kind::Cruiser, 2, false),
        (10001, 1, Kind::Dreadnought, 1, true),
    ] {
        ship.id = id;
        ship.owner = owner;
        ship.kind = kind;
        ship.location = Location::Space(system);
        ship.combat_dice = dice;
        ship.combat_hits_on = 8;
        ship.sustain = sustain;
        ship.damaged = false;
        state.units.insert(id, ship.clone());
    }
    let mut battle = Battle::space(&state, system, 0).unwrap().unwrap();
    battle.decline_retreat(1).unwrap();
    battle.decline_retreat(0).unwrap();
    battle.roll([&[10, 10], &[1]], [0, 0]).unwrap();
    assert_eq!(battle.pending(1), Some(2));
    battle.assign_hit(1, 10001, true).unwrap();
    assert_eq!(battle.pending(1), Some(0));
    battle.close_sustain_reaction();
    assert!(battle.duranium_pending().is_none());
    battle.finish_space_round(&mut state, &board).unwrap();
    battle.decline_retreat(1).unwrap();
    battle.decline_retreat(0).unwrap();
    battle.roll([&[1, 1], &[1]], [0, 0]).unwrap();
    assert_eq!(battle.duranium_pending(), Some((1, vec![10001])));
    assert!(battle.finish_space_round(&mut state, &board).is_err());
    battle.resolve_duranium(1, 10001).unwrap();
    assert!(!battle.side(1).unwrap()[&10001].damaged);
    battle.finish_space_round(&mut state, &board).unwrap();
}

#[test]
fn magen_places_infantry_with_each_structure_on_activation() {
    use ti4_core::tactical::{Kind, Location};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    draft(&mut game);
    let active = game.turns.active();
    let owner = (active + 1) % game.players.len();
    let target = board
        .tiles()
        .find(|t| {
            !state
                .tokens
                .get(&t.position)
                .is_some_and(|s| s.contains(&active))
        })
        .unwrap()
        .position;
    state
        .technology
        .owned
        .entry(owner)
        .or_default()
        .insert("md".into());
    let mut structure = state
        .units
        .values()
        .find(|u| u.kind == Kind::Pds)
        .unwrap()
        .clone();
    let location = Location::Planet {
        system: target,
        planet: "test-planet".into(),
    };
    for id in [10000, 10001] {
        structure.id = id;
        structure.owner = owner;
        structure.location = location.clone();
        state.units.insert(id, structure.clone());
    }
    let before = state
        .units
        .values()
        .filter(|u| u.owner == owner && u.kind == Kind::Infantry && u.location == location)
        .count();
    let activation = game.activate(&mut state, &board, target).unwrap();
    assert!(!activation.can_cancel());
    assert_eq!(
        state
            .units
            .values()
            .filter(|u| u.owner == owner && u.kind == Kind::Infantry && u.location == location)
            .count(),
        before + 2
    );
}

#[test]
fn magen_targets_a_specific_ground_force_before_combat_rolls() {
    use ti4_core::{
        combat::{Battle, Outcome},
        tactical::{Kind, Location},
    };
    let Some((_, mut state, _)) = setup() else {
        return;
    };
    state.technology.factions.insert(0, "sol".into());
    state.technology.factions.insert(1, "sol".into());
    state
        .technology
        .owned
        .entry(1)
        .or_default()
        .insert("md".into());
    let mut unit = state
        .units
        .values()
        .find(|u| u.kind == Kind::Infantry)
        .unwrap()
        .clone();
    let Location::Planet { system, planet } = unit.location.clone() else {
        panic!("Expected planet")
    };
    state.units.retain(|_, u| u.location != unit.location);
    for (id, owner, kind, sustain) in [
        (10000, 0, Kind::Mech, true),
        (10001, 0, Kind::Infantry, false),
        (10002, 1, Kind::Infantry, false),
        (10003, 1, Kind::Pds, false),
    ] {
        unit.id = id;
        unit.owner = owner;
        unit.kind = kind;
        unit.sustain = sustain;
        state.units.insert(id, unit.clone());
    }
    let mut battle = Battle::ground(&state, system, &planet, 0).unwrap().unwrap();
    assert_eq!(battle.magen_pending(), Some(1));
    assert!(battle.roll([&[], &[]], [0, 0]).is_err());
    assert!(battle.select_magen_target(10002).is_err());
    battle.select_magen_target(10000).unwrap();
    assert!(battle.magen_can_sustain());
    battle.resolve_magen_hit(true).unwrap();
    assert!(battle.side(0).unwrap()[&10000].damaged);
    assert_eq!(battle.outcome(), Outcome::Ongoing);
}

#[test]
fn nekro_commander_can_draw_after_gaining_a_third_technology() {
    use ti4_core::resolution::{ResolutionChoice, ResolutionDecision};
    let Some((board, mut state, mut game)) = setup() else {
        return;
    };
    let seat = 0;
    game.players[seat].faction = "nekro".into();
    state.technology.factions.insert(seat, "nekro".into());
    state
        .technology
        .owned
        .insert(seat, ["amd".into(), "gd".into()].into());
    assert!(!game.commander_unlocked(&state, seat));
    game.resolutions.push_back(ResolutionChoice::ResearchGrant {
        seat,
        options: vec!["st".into()],
    });
    game.resolve_choice(
        &mut state,
        &board,
        seat,
        ResolutionDecision::Grant("st".into()),
    )
    .unwrap();
    assert!(game.commander_unlocked(&state, seat));
    assert!(
        matches!(game.pending_resolution(), Some(ResolutionChoice::CommanderActionCard { seat: s }) if *s == seat)
    );
    let before = game.players[seat].actions.len();
    game.resolve_choice(&mut state, &board, seat, ResolutionDecision::Place(true))
        .unwrap();
    assert_eq!(game.players[seat].actions.len(), before + 1);
}
