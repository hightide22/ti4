//! Component actions, their target selection, and atomic execution.
use super::*;

impl Game {
    pub fn expedition_traits(&self, state: &TacticalState, seat: Seat) -> BTreeSet<String> {
        state
            .planet_owners
            .iter()
            .filter(|(_, &owner)| owner == seat)
            .filter_map(|(key, _)| state.planet_info.get(key)?.trait_name.as_deref())
            .flat_map(|traits| traits.split(',').map(str::trim))
            .filter(|t| matches!(*t, "CULTURAL" | "HAZARDOUS" | "INDUSTRIAL"))
            .map(str::to_owned)
            .collect()
    }

    pub fn probe_targets(&self, state: &TacticalState, board: &Board, seat: Seat) -> BTreeSet<Hex> {
        let mut reachable = BTreeSet::new();
        for unit in state
            .units
            .values()
            .filter(|u| u.owner == seat && u.kind.is_ship())
        {
            if let Location::Space(h) = unit.location {
                reachable.insert(h);
                reachable.extend(state.adjacent(board, h));
            }
        }
        state.frontier.intersection(&reachable).copied().collect()
    }

    pub fn plagiarize_targets(
        &self,
        state: &TacticalState,
        board: &Board,
        seat: Seat,
    ) -> Vec<String> {
        let mut targets = BTreeSet::new();
        for other in 0..self.players.len() {
            if !self.are_neighbors(state, board, seat, other) {
                continue;
            }
            if let Some(owned) = state.technology.owned.get(&other) {
                for alias in owned {
                    if state
                        .technology
                        .catalog
                        .cards
                        .get(alias)
                        .is_some_and(|c| c.faction.is_none())
                        && state.technology.can_gain(seat, alias)
                    {
                        targets.insert(alias.clone());
                    }
                }
            }
        }
        targets.into_iter().collect()
    }

    pub fn signal_jamming_systems(
        &self,
        state: &TacticalState,
        board: &Board,
        seat: Seat,
    ) -> Vec<Hex> {
        let mut systems = BTreeSet::new();
        for unit in state
            .units
            .values()
            .filter(|u| u.owner == seat && u.kind.is_ship())
        {
            if let Location::Space(h) = unit.location {
                systems.insert(h);
                systems.extend(state.adjacent(board, h));
            }
        }
        systems
            .into_iter()
            .filter(|h| !board.is_home_system(*h))
            .collect()
    }

    /// Resolve an action-phase component ability as a single transaction.
    pub fn component(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        choice: Component,
    ) -> Result<(), &'static str> {
        let actor = self.turns.active();
        if choice.action_card().is_some() {
            let responders: Vec<_> = self
                .turns
                .response_order()
                .into_iter()
                .filter(|&seat| {
                    seat != actor
                        && self.can_play_actions(seat)
                        && self.players[seat]
                            .actions
                            .iter()
                            .any(|c| c.name == "Sabotage")
                })
                .collect();
            if let Some((&first, rest)) = responders.split_first() {
                // Validate targets and costs before opening the cancellation window.
                let mut preview = self.clone();
                let mut preview_state = state.clone();
                preview.component_inner(&mut preview_state, board, choice.clone())?;
                self.resolutions
                    .push_back(crate::resolution::ResolutionChoice::Sabotage {
                        seat: first,
                        actor,
                        remaining: rest.to_vec(),
                        component: Box::new(choice),
                    });
                return Ok(());
            }
        }
        self.component_inner(state, board, choice)
    }

    pub(crate) fn component_inner(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        choice: Component,
    ) -> Result<(), &'static str> {
        if !self.can_act(state) || state.active.is_some() {
            return Err("Component action unavailable");
        }
        let mut game = self.clone();
        let mut next = state.clone();
        game.agency_supply_used.clear();
        game.refresh_commanders(&next);
        let seat = game.turns.active();
        let card = choice.action_card().map(str::to_owned);
        if let Some(alias) = &card {
            if !game.can_play_actions(seat) {
                return Err("Political Censure prevents playing action cards");
            }
            let expected = match &choice {
                Component::AncientBurialSites { .. } => "Ancient Burial Sites",
                Component::Insubordination { .. } => "Insubordination",
                Component::Uprising { .. } => "Uprising",
                Component::UnstablePlanet { .. } => "Unstable Planet",
                Component::TacticalBombardment { .. } => "Tactical Bombardment",
                Component::ReactorMeltdown { .. } => "Reactor Meltdown",
                Component::FrontlineDeployment { .. } => "Frontline Deployment",
                Component::RiseOfAMessiah { .. } => "Rise of a Messiah",
                Component::IndustrialInitiative { .. } => "Industrial Initiative",
                Component::MiningInitiative { .. } => "Mining Initiative",
                Component::EconomicInitiative { .. } => "Economic Initiative",
                Component::ForwardSupplyBase { .. } => "Forward Supply Base",
                Component::UnexpectedAction { .. } => "Unexpected Action",
                Component::GhostShip { .. } => "Ghost Ship",
                Component::CrippleDefenses { .. } => "Cripple Defenses",
                Component::WarEffort { .. } => "War Effort",
                Component::Refit { .. } => "Refit Troops",
                Component::Plagiarize { .. } => "Plagiarize",
                Component::FocusedResearch { .. } => "Focused Research",
                Component::DivertFunding { .. } => "Divert Funding",
                Component::Impersonation { .. } => "Impersonation",
                Component::Scuttle { .. } => "Scuttle",
                Component::LuckyShot { .. } => "Lucky Shot",
                Component::Plague { .. } => "Plague",
                Component::Spy { .. } => "Spy",
                Component::RepealLaw { .. } => "Repeal Law",
                Component::ArchaeologicalExpedition { .. } => "Archaeological Expedition",
                Component::ExplorationProbe { .. } => "Exploration Probe",
                Component::SeizeArtifact { .. } => "Seize Artifact",
                Component::SignalJamming { .. } => "Signal Jamming",
                _ => "Fighter Conscription",
            };
            if !game.players[seat]
                .actions
                .iter()
                .any(|c| &c.alias == alias && c.name == expected)
            {
                return Err("Action card unavailable");
            }
        }
        match choice {
            Component::RelicAction { alias } => {
                game.start_relic_action(&mut next, board, seat, &alias)?;
            }
            Component::TitansHero => {
                if !game.can_use_titans_hero(&next, seat) {
                    return Err("Ul the Progenitor unavailable");
                }
                let key = next
                    .planets
                    .iter()
                    .find_map(|(&h, planets)| {
                        planets
                            .contains("elysium")
                            .then(|| (h, "elysium".to_owned()))
                    })
                    .ok_or("Elysium is not on the board")?;
                *next
                    .production
                    .resources
                    .get_mut(&key)
                    .ok_or("Missing Elysium resources")? += 3;
                *next
                    .production
                    .influence
                    .get_mut(&key)
                    .ok_or("Missing Elysium influence")? += 3;
                next.production.exhausted.retain(|(_, p)| p != "elysium");
                let info = next.planet_info.entry(key.clone()).or_default();
                info.attachments = info.attachments.saturating_add(1);
                next.titans_hero_planet = Some(key);
                game.purged_heroes.insert(seat);
            }
            Component::L1z1xHero { destination, moves } => {
                if !game.can_use_relocation_hero(&next, seat, "l1z1x") {
                    return Err("The Helmsman unavailable");
                }
                game.relocate_hero_ships(&mut next, board, seat, Some(destination), &moves)?;
                game.purged_heroes.insert(seat);
            }
            Component::ArgentHero { moves } => {
                if !game.can_use_relocation_hero(&next, seat, "argent") {
                    return Err("Helix Protocol unavailable");
                }
                game.relocate_hero_ships(&mut next, board, seat, None, &moves)?;
                game.purged_heroes.insert(seat);
            }
            Component::ArborecHero => {
                if !game.can_use_arborec_hero(&next, seat) {
                    return Err("Ultrasonic Emitter unavailable");
                }
                for system in game.arborec_hero_systems(&next, seat) {
                    game.resolutions
                        .push_back(crate::resolution::ResolutionChoice::ArborecHero {
                            seat,
                            system,
                        });
                }
                game.purged_heroes.insert(seat);
            }
            Component::MuaatAgent => {
                if !game.can_use_muaat_agent(&next, seat) {
                    return Err("Umbat unavailable");
                }
                game.exhausted_agents.insert(seat);
                game.resolutions
                    .push_back(crate::resolution::ResolutionChoice::MuaatTarget { seat });
            }
            Component::KeleresHarkaHero => {
                if !game.can_use_keleres_harka_hero(&next, seat) {
                    return Err("Erwan's Covenant unavailable");
                }
                let mut revealed = Vec::new();
                let mut gained = Vec::new();
                let mut recycled = false;
                while gained.len() < 3 {
                    if game.action_deck.is_empty() && !recycled {
                        game.action_deck.append(&mut game.action_discard);
                        Self::shuffle(&mut game.rng, &mut game.action_deck);
                        recycled = true;
                    }
                    let Some(card) = game.action_deck.pop() else {
                        break;
                    };
                    if card.is_component_action() {
                        gained.push(card);
                    } else {
                        revealed.push(card);
                    }
                }
                game.action_deck.extend(revealed);
                Self::shuffle(&mut game.rng, &mut game.action_deck);
                game.players[seat].actions.extend(gained);
                game.queue_action_limit(seat);
                game.purged_heroes.insert(seat);
            }
            Component::NaaluHero => {
                if !game.can_use_naalu_hero(&next, seat) {
                    return Err("The Oracle unavailable");
                }
                let n = game.players.len();
                for other in (1..n).map(|offset| (seat + offset) % n) {
                    if game
                        .notes
                        .iter()
                        .any(|n| n.holder == other && !n.in_play && n.kind.available())
                    {
                        game.resolutions.push_back(
                            crate::resolution::ResolutionChoice::NaaluNote {
                                seat: other,
                                hero: seat,
                            },
                        );
                    }
                }
                game.purged_heroes.insert(seat);
            }
            Component::WinnuHero { card, invited } => {
                if !game.can_use_winnu_hero(&next, seat) || !(1..=8).contains(&card) {
                    return Err("Reclamation unavailable");
                }
                let n = game.players.len();
                let selected: BTreeSet<_> = invited.iter().copied().collect();
                if selected.len() != invited.len() || selected.iter().any(|&s| s >= n || s == seat)
                {
                    return Err("Choose distinct other players");
                }
                game.strategy = Some(Strategy {
                    card,
                    owner: seat,
                    actor: seat,
                    primary: true,
                    remaining: (1..n)
                        .map(|offset| (seat + offset) % n)
                        .filter(|s| selected.contains(s))
                        .collect(),
                    free_trade: BTreeSet::new(),
                    crisis: None,
                });
                game.purged_heroes.insert(seat);
            }
            Component::SignalJamming { system, target, .. } => {
                if target == seat
                    || target >= game.players.len()
                    || !game
                        .signal_jamming_systems(&next, board, seat)
                        .contains(&system)
                    || next
                        .tokens
                        .get(&system)
                        .is_some_and(|tokens| tokens.contains(&target))
                {
                    return Err(
                        "Choose an eligible system and another player without a token there",
                    );
                }
                game.place_retreat_token(&mut next, target, system)?;
            }
            Component::AncientBurialSites { target, .. } => {
                if target >= game.players.len() {
                    return Err("Choose a player");
                }
                for (key, &owner) in &next.planet_owners {
                    if owner == target
                        && next
                            .planet_info
                            .get(key)
                            .and_then(|p| p.trait_name.as_deref())
                            .is_some_and(|t| t.split(',').any(|v| v.trim() == "CULTURAL"))
                    {
                        next.production.exhausted.insert((target, key.1.clone()));
                    }
                }
            }
            Component::Insubordination { target, .. } => {
                if target == seat
                    || target >= game.players.len()
                    || next.reserves.get(&target).copied().unwrap_or(0) == 0
                {
                    return Err("Choose another player with a tactic token");
                }
                *next.reserves.get_mut(&target).unwrap() -= 1;
            }
            Component::Uprising { system, planet, .. } => {
                let key = (system, planet.clone());
                let owner = *next
                    .planet_owners
                    .get(&key)
                    .ok_or("Choose a controlled planet")?;
                if owner == seat
                    || board.is_home_system(system)
                    || next.production.exhausted.contains(&(owner, planet.clone()))
                {
                    return Err("Choose a ready non-home planet controlled by another player");
                }
                let resources = *next
                    .production
                    .resources
                    .get(&key)
                    .ok_or("Missing resources")?;
                next.production.exhausted.insert((owner, planet));
                next.production.gain_trade_goods(seat, resources);
            }
            Component::UnstablePlanet {
                system,
                planet,
                infantry,
                ..
            } => {
                if !next
                    .planets
                    .get(&system)
                    .is_some_and(|p| p.contains(&planet))
                    || !next
                        .planet_info
                        .get(&(system, planet.clone()))
                        .and_then(|p| p.trait_name.as_deref())
                        .is_some_and(|t| t.split(',').any(|v| v.trim() == "HAZARDOUS"))
                {
                    return Err("Choose a hazardous planet");
                }
                let owner = *next
                    .planet_owners
                    .get(&(system, planet.clone()))
                    .ok_or("Planet is not controlled")?;
                if infantry.len() > 3
                    || infantry.iter().collect::<BTreeSet<_>>().len() != infantry.len()
                    || infantry.iter().any(|id| {
                        !next.units.get(id).is_some_and(|u| {
                            u.kind == Kind::Infantry
                                && u.location
                                    == (Location::Planet {
                                        system,
                                        planet: planet.clone(),
                                    })
                        })
                    })
                {
                    return Err("Choose up to three infantry on that planet");
                }
                next.production.exhausted.insert((owner, planet));
                for id in infantry {
                    next.units.remove(&id);
                }
            }
            Component::TacticalBombardment { system, .. } => {
                if !next.units.values().any(|u| {
                    u.owner == seat
                        && u.location == Location::Space(system)
                        && next
                            .production
                            .profiles
                            .get(&(seat, u.kind))
                            .is_some_and(|p| p.bombardment.is_some())
                }) {
                    return Err("Choose a system with your bombardment units");
                }
                for ((h, p), &owner) in &next.planet_owners {
                    if *h == system && owner != seat {
                        next.production.exhausted.insert((owner, p.clone()));
                    }
                }
            }
            Component::ReactorMeltdown { dock, .. } => {
                let unit = next
                    .units
                    .get(&dock)
                    .filter(|u| u.kind == Kind::SpaceDock)
                    .ok_or("Choose a space dock")?;
                let system = objectives::system(&next, unit).ok_or("Space dock has no system")?;
                if board.is_home_system(system) {
                    return Err("Choose a space dock in a non-home system");
                }
                next.units.remove(&dock);
            }
            Component::FrontlineDeployment { system, planet, .. } => {
                if next.planet_owners.get(&(system, planet.clone())) != Some(&seat) {
                    return Err("Choose a planet you control");
                }
                for _ in 0..3 {
                    Self::place_unit(
                        &mut next,
                        seat,
                        Kind::Infantry,
                        Location::Planet {
                            system,
                            planet: planet.clone(),
                        },
                    )?;
                }
            }
            Component::RiseOfAMessiah { .. } => {
                let planets: Vec<_> = next
                    .planet_owners
                    .iter()
                    .filter(|(k, &owner)| {
                        owner == seat && !next.planet_info.get(*k).is_some_and(|p| p.blocked)
                    })
                    .map(|((h, p), _)| (*h, p.clone()))
                    .collect();
                for (system, planet) in planets {
                    Self::place_unit(
                        &mut next,
                        seat,
                        Kind::Infantry,
                        Location::Planet { system, planet },
                    )?;
                }
            }
            Component::IndustrialInitiative { .. } | Component::EconomicInitiative { .. } => {
                let industrial = matches!(choice, Component::IndustrialInitiative { .. });
                let trait_name = if industrial { "INDUSTRIAL" } else { "CULTURAL" };
                let planets: Vec<_> = next
                    .planet_owners
                    .iter()
                    .filter(|(k, &owner)| {
                        owner == seat
                            && next
                                .planet_info
                                .get(*k)
                                .and_then(|p| p.trait_name.as_deref())
                                .is_some_and(|t| t.split(',').any(|v| v.trim() == trait_name))
                    })
                    .map(|(k, _)| k.1.clone())
                    .collect();
                if industrial {
                    next.production.gain_trade_goods(seat, planets.len() as u16);
                } else {
                    for planet in planets {
                        next.production.exhausted.remove(&(seat, planet));
                    }
                }
            }
            Component::MiningInitiative { system, planet, .. } => {
                let key = (system, planet);
                if next.planet_owners.get(&key) != Some(&seat) {
                    return Err("Choose a planet you control");
                }
                let value = *next
                    .production
                    .resources
                    .get(&key)
                    .ok_or("Missing resources")?;
                next.production.gain_trade_goods(seat, value);
            }
            Component::ForwardSupplyBase { recipient, .. } => {
                if recipient == seat || recipient >= game.players.len() {
                    return Err("Choose another player");
                }
                next.production.gain_trade_goods(seat, 3);
                next.production.gain_trade_goods(recipient, 1);
            }
            Component::UnexpectedAction { system, .. } => {
                if !next.tokens.get(&system).is_some_and(|s| s.contains(&seat)) {
                    return Err("Choose one of your command tokens");
                }
                next.tokens.get_mut(&system).unwrap().remove(&seat);
            }
            Component::GhostShip { system, .. } => {
                if board.get(system).is_none()
                    || board.is_home_system(system)
                    || !next
                        .terrain
                        .get(&system)
                        .is_some_and(|t| !t.wormholes.is_empty())
                    || next.units.values().any(|u| {
                        u.owner != seat && u.kind.is_ship() && u.location == Location::Space(system)
                    })
                {
                    return Err("Choose a non-home wormhole system without enemy ships");
                }
                Self::place_unit(&mut next, seat, Kind::Destroyer, Location::Space(system))?;
            }
            Component::CrippleDefenses { system, planet, .. } => {
                if !next
                    .planets
                    .get(&system)
                    .is_some_and(|p| p.contains(&planet))
                {
                    return Err("Choose a planet");
                }
                next.units.retain(|_, u| {
                    !(u.kind == Kind::Pds
                        && u.location
                            == (Location::Planet {
                                system,
                                planet: planet.clone(),
                            }))
                });
            }
            Component::WarEffort { system, .. } => {
                if !next.units.values().any(|u| {
                    u.owner == seat && u.kind.is_ship() && u.location == Location::Space(system)
                }) {
                    return Err("Choose a system with your ships");
                }
                Self::place_unit(&mut next, seat, Kind::Cruiser, Location::Space(system))?;
            }
            Component::Refit { infantry, .. } => {
                if infantry.is_empty()
                    || infantry.len() > 2
                    || infantry.iter().collect::<BTreeSet<_>>().len() != infantry.len()
                {
                    return Err("Choose one or two infantry");
                }
                for id in infantry {
                    let unit = next
                        .units
                        .get(&id)
                        .filter(|u| u.owner == seat && u.kind == Kind::Infantry)
                        .ok_or("Invalid infantry")?
                        .clone();
                    next.units.remove(&id);
                    Self::place_unit(&mut next, seat, Kind::Mech, unit.location)?;
                }
            }
            Component::Plagiarize {
                technology,
                payment,
                ..
            } => {
                if !game
                    .plagiarize_targets(&next, board, seat)
                    .contains(&technology)
                {
                    return Err("Choose a non-faction technology owned by a neighbor");
                }
                game.pay(&mut next, seat, &payment, 5, true)?;
                next.gain_technology(seat, &technology)?;
                game.record_technology_gain(&next, seat);
            }
            Component::DivertFunding {
                returned,
                technology,
                specialties,
                aida,
                ..
            } => {
                if returned == technology {
                    return Err("Research a different technology");
                }
                next.return_generic_technology(seat, &returned)?;
                game.research_technology(&mut next, seat, &technology, &specialties, aida)?;
            }
            Component::FocusedResearch {
                technology,
                specialties,
                aida,
                xander,
                ..
            } => {
                if xander > 4 {
                    return Err("Focused Research costs four trade goods");
                }
                let payment = Payment {
                    goods: 4 - xander,
                    xander,
                    ..Default::default()
                };
                game.pay(&mut next, seat, &payment, 4, false)?;
                game.research_technology(&mut next, seat, &technology, &specialties, aida)?;
            }
            Component::Impersonation { payment, .. } => {
                game.pay(&mut next, seat, &payment, 3, true)?;
                game.draw_secret(seat);
            }
            Component::Scuttle { ships, .. } => {
                if !(1..=2).contains(&ships.len())
                    || ships.iter().collect::<BTreeSet<_>>().len() != ships.len()
                {
                    return Err("Choose one or two distinct non-fighter ships");
                }
                let mut cost = 0u32;
                for id in &ships {
                    let unit = next.units.get(id).ok_or("Unknown ship")?;
                    if unit.owner != seat
                        || !unit.kind.is_ship()
                        || unit.kind == Kind::Fighter
                        || !matches!(unit.location, Location::Space(_))
                    {
                        return Err("Choose non-fighter ships you control");
                    }
                    cost += u32::from(
                        next.production
                            .profiles
                            .get(&(seat, unit.kind))
                            .ok_or("Missing ship profile")?
                            .cost_halves,
                    );
                }
                next.return_ships(seat, &ships)?;
                next.production
                    .gain_trade_goods(seat, cost.div_ceil(2) as u16);
            }
            Component::LuckyShot { ship, .. } => {
                let unit = next.units.get(&ship).ok_or("Unknown ship")?;
                let Location::Space(system) = unit.location else {
                    return Err("Choose a ship in space");
                };
                if !matches!(
                    unit.kind,
                    Kind::Dreadnought | Kind::Cruiser | Kind::Destroyer
                ) || !next
                    .planet_owners
                    .iter()
                    .any(|((h, _), &owner)| *h == system && owner == seat)
                {
                    return Err(
                        "Choose a dreadnought, cruiser or destroyer in a system with your planet",
                    );
                }
                next.units.remove(&ship);
                next.units
                    .retain(|_, u| u.location != (Location::Cargo { carrier: ship }));
            }
            Component::Plague { system, planet, .. } => {
                if !next
                    .planet_owners
                    .get(&(system, planet.clone()))
                    .is_some_and(|&owner| owner != seat)
                {
                    return Err("Choose a planet controlled by another player");
                }
                let infantry: Vec<_> = next
                    .units
                    .values()
                    .filter(|u| {
                        u.kind == Kind::Infantry
                            && u.location
                                == (Location::Planet {
                                    system,
                                    planet: planet.clone(),
                                })
                    })
                    .map(|u| u.id)
                    .collect();
                let hits = infantry.iter().filter(|_| game.roll_d10() >= 6).count();
                for id in infantry.into_iter().take(hits) {
                    next.units.remove(&id);
                }
            }
            Component::Spy { target, .. } => {
                if target == seat
                    || game
                        .players
                        .get(target)
                        .is_none_or(|p| p.actions.is_empty())
                {
                    return Err("Choose another player with an action card");
                }
                let mut indices: Vec<_> = (0..game.players[target].actions.len()).collect();
                Self::shuffle(&mut game.rng, &mut indices);
                let card = game.players[target].actions.remove(indices[0]);
                game.players[seat].actions.push(card);
                game.queue_action_limit(seat);
            }
            Component::RepealLaw { law, .. } => game.repeal_law(&mut next, &law)?,
            Component::ArchaeologicalExpedition { trait_name, .. } => {
                if !game.expedition_traits(&next, seat).contains(&trait_name) {
                    return Err("Choose an exploration deck matching a planet you control");
                }
                let mut discarded = Vec::new();
                for _ in 0..3 {
                    let deck = game
                        .exploration
                        .decks
                        .entry(trait_name.clone())
                        .or_default();
                    if deck.is_empty() {
                        deck.append(
                            game.exploration
                                .discards
                                .entry(trait_name.clone())
                                .or_default(),
                        );
                        Self::shuffle(&mut game.rng, deck);
                    }
                    let Some(card) = deck.pop() else {
                        break;
                    };
                    if card.resolution == "Fragment" {
                        game.exploration
                            .fragments
                            .entry(seat)
                            .or_default()
                            .push(card);
                    } else {
                        discarded.push(card);
                    }
                }
                game.exploration
                    .discards
                    .entry(trait_name)
                    .or_default()
                    .extend(discarded);
            }
            Component::ExplorationProbe { system, .. } => {
                if !game.probe_targets(&next, board, seat).contains(&system) {
                    return Err("Choose a reachable frontier token");
                }
                next.frontier.remove(&system);
                game.exploration
                    .draw(seat, system, None, "FRONTIER", &mut game.rng);
            }
            Component::SeizeArtifact {
                target, fragment, ..
            } => {
                if !game.are_neighbors(&next, board, seat, target) {
                    return Err("Choose a neighbor with a relic fragment");
                }
                let fragments = game
                    .exploration
                    .fragments
                    .get_mut(&target)
                    .ok_or("No relic fragments")?;
                if fragment >= fragments.len() {
                    return Err("Choose a relic fragment");
                }
                let card = fragments.remove(fragment);
                game.exploration
                    .fragments
                    .entry(seat)
                    .or_default()
                    .push(card);
            }
            Component::FighterConscription { .. } => {
                let systems: BTreeSet<_> = next
                    .units
                    .values()
                    .filter(|u| {
                        u.owner == seat
                            && (u.kind == Kind::SpaceDock || (u.kind.is_ship() && u.capacity > 0))
                    })
                    .filter_map(|u| match u.location {
                        Location::Space(h) | Location::Planet { system: h, .. } => Some(h),
                        _ => None,
                    })
                    .filter(|h| {
                        !next.units.values().any(|u| {
                            u.owner != seat && u.kind.is_ship() && u.location == Location::Space(*h)
                        })
                    })
                    .collect();
                if systems.is_empty() {
                    return Err("No eligible systems");
                }
                for h in systems {
                    Self::place_unit(&mut next, seat, Kind::Fighter, Location::Space(h))?;
                }
            }
            Component::YssarilHero => {
                if !game.can_use_yssaril_hero(&next, seat) {
                    return Err("Guild of Spies unavailable");
                }
                for (other, player) in game.players.iter().enumerate() {
                    if other != seat && !player.actions.is_empty() {
                        game.resolutions.push_back(
                            crate::resolution::ResolutionChoice::YssarilShow {
                                seat: other,
                                hero: seat,
                            },
                        );
                    }
                }
                game.purged_heroes.insert(seat);
            }
            Component::NekroHero {
                system,
                planet,
                technology,
            } => {
                if !game.can_use_nekro_hero(&next, seat)
                    || !game
                        .nekro_hero_planets(&next, seat)
                        .contains(&(system, planet.clone()))
                {
                    return Err("Choose an eligible technology specialty planet");
                }
                let options = next.technologies_for_specialty(seat, &(system, planet.clone()));
                if technology.as_ref().is_some_and(|t| !options.contains(t))
                    || (technology.is_none() && !options.is_empty())
                {
                    return Err("Choose a matching technology");
                }
                let key = (system, planet.clone());
                let value = next
                    .production
                    .resources
                    .get(&key)
                    .copied()
                    .unwrap_or(0)
                    .saturating_add(next.production.influence.get(&key).copied().unwrap_or(0));
                next.units.retain(|_, unit| {
                    !(unit.owner != seat
                        && matches!(&unit.location,
                    Location::Planet { system: h, planet: p } if *h == system && p == &planet))
                });
                next.production.gain_trade_goods(seat, value);
                if let Some(alias) = technology {
                    next.gain_technology(seat, &alias)?;
                }
                game.purged_heroes.insert(seat);
            }
            Component::JolNarHero { replacements } => {
                if !game.can_use_jolnar_hero(&next, seat) {
                    return Err("Genetic Memory unavailable");
                }
                next.replace_technologies(seat, &replacements)?;
                game.purged_heroes.insert(seat);
            }
            Component::SolHero => {
                if !game.can_use_sol_hero(&next, seat) {
                    return Err("Federation Hero unavailable");
                }
                for tokens in next.tokens.values_mut() {
                    tokens.remove(&seat);
                }
                next.tokens.retain(|_, tokens| !tokens.is_empty());
                game.purged_heroes.insert(seat);
            }
            Component::NomadHero => {
                if !game.can_use_nomad_hero(&next, seat) {
                    return Err("Sole Survivor unavailable");
                }
                next.nomad_hero_active.insert(seat);
            }
            Component::LetnevHero => {
                if !game.can_use_letnev_hero(&next, seat) {
                    return Err("Void Revenant unavailable");
                }
                next.letnev_hero_active.insert(seat);
            }
            Component::EmpyreanHero => {
                if !game.can_use_empyrean_hero(&next, seat) {
                    return Err("One with the Void unavailable");
                }
                for tile in board.tiles() {
                    if next
                        .planets
                        .get(&tile.position)
                        .is_none_or(|p| p.is_empty())
                    {
                        next.frontier.insert(tile.position);
                    }
                }
                let occupied: BTreeSet<_> = next
                    .units
                    .values()
                    .filter(|u| u.owner == seat && u.kind.is_ship())
                    .filter_map(|u| match u.location {
                        Location::Space(h) => Some(h),
                        _ => None,
                    })
                    .collect();
                let explored: Vec<_> = next.frontier.intersection(&occupied).copied().collect();
                for system in explored {
                    next.frontier.remove(&system);
                    game.exploration
                        .draw(seat, system, None, "FRONTIER", &mut game.rng);
                }
                game.purged_heroes.insert(seat);
            }
            Component::SaarHero { system } => {
                if !game.can_use_saar_hero(&next, board, seat)
                    || !game.saar_hero_targets(&next, board, seat).contains(&system)
                {
                    return Err("Captain of the First Fleet unavailable");
                }
                for id in game.saar_hero_units(&next, seat, system) {
                    next.units.remove(&id);
                }
                game.purged_heroes.insert(seat);
            }
            Component::OrbitalDrop { system, planet } => {
                if !game.can_use_faction_ability(seat)
                    || game.players[seat].faction != "sol"
                    || !game.can_spend_strategy_token(&next, seat)
                    || next.planet_owners.get(&(system, planet.clone())) != Some(&seat)
                    || next
                        .planet_info
                        .get(&(system, planet.clone()))
                        .is_some_and(|p| p.blocked)
                {
                    return Err("Orbital Drop unavailable");
                }
                game.spend_strategy_token(&next, seat)?;
                for _ in 0..2 {
                    Self::place_unit(
                        &mut next,
                        seat,
                        Kind::Infantry,
                        Location::Planet {
                            system,
                            planet: planet.clone(),
                        },
                    )?;
                }
            }
            Component::StarForge { system, kind } => {
                if !game.can_use_faction_ability(seat)
                    || game.players[seat].faction != "muaat"
                    || !matches!(kind, Kind::Destroyer | Kind::Fighter)
                    || !game.can_spend_strategy_token(&next, seat)
                    || !next.units.values().any(|u| {
                        u.owner == seat
                            && u.kind == Kind::WarSun
                            && u.location == Location::Space(system)
                    })
                {
                    return Err("Star Forge unavailable");
                }
                game.spend_strategy_token(&next, seat)?;
                for _ in 0..if kind == Kind::Fighter { 2 } else { 1 } {
                    Self::place_unit(&mut next, seat, kind, Location::Space(system))?;
                }
            }
            Component::StallTactics { card, deploy } => {
                if !game.can_use_faction_ability(seat) || game.players[seat].faction != "yssaril" {
                    return Err("Stall Tactics unavailable");
                }
                let index = game.players[seat]
                    .actions
                    .iter()
                    .position(|c| c.alias == card)
                    .ok_or("Choose an action card to discard")?;
                let card = game.players[seat].actions.remove(index);
                game.discard_card(seat, card);
                if let Some((system, planet)) = deploy {
                    if next.planet_owners.get(&(system, planet.clone())) != Some(&seat) {
                        return Err("Choose a controlled planet for the mech");
                    }
                    Self::place_unit(
                        &mut next,
                        seat,
                        Kind::Mech,
                        Location::Planet { system, planet },
                    )?;
                }
            }
            Component::Fabrication {
                mut fragments,
                allocation,
            } => {
                if !game.can_use_faction_ability(seat)
                    || game.players[seat].faction != "naaz"
                    || !(1..=2).contains(&fragments.len())
                    || fragments.iter().collect::<BTreeSet<_>>().len() != fragments.len()
                {
                    return Err("Choose one or two relic fragments for Fabrication");
                }
                let owned = game
                    .exploration
                    .fragments
                    .get(&seat)
                    .ok_or("No relic fragments")?;
                let mut types = BTreeSet::new();
                for &index in &fragments {
                    let fragment = owned.get(index).ok_or("Unknown relic fragment")?;
                    if !fragment.id.starts_with("urf") {
                        types.insert(fragment.trait_name.as_str());
                    }
                }
                let relic = fragments.len() == 2;
                if relic && (types.len() > 1 || game.relic_deck.is_empty()) {
                    return Err("Choose matching fragments and an available relic");
                }
                if !relic && (allocation.total() != 1 || game.reinforcements(&next, seat) == 0) {
                    return Err("Choose a command pool with a token available");
                }
                fragments.sort_unstable_by(|a, b| b.cmp(a));
                let owned = game.exploration.fragments.get_mut(&seat).unwrap();
                for index in fragments {
                    owned.remove(index);
                }
                if relic {
                    game.draw_relic(seat);
                } else {
                    game.allocate(&mut next, seat, allocation)?;
                }
            }
        }
        let played_card = card.is_some();
        if let Some(alias) = card {
            let index = game.players[seat]
                .actions
                .iter()
                .position(|c| c.alias == alias)
                .unwrap();
            let card = game.players[seat].actions.remove(index);
            game.discard_card(seat, card);
        }
        game.turns
            .complete_action(next.technology.has(seat, "fl"))?;
        game.refresh_commanders(&next);
        game.queue_keleres_component(seat, played_card, &next);
        game.collect_pillage(&mut next);
        *self = game;
        *state = next;
        Ok(())
    }

    pub fn prototype_payment(&self, state: &TacticalState, seat: Seat) -> Option<Payment> {
        let mut planets: Vec<_> = state
            .payment_planets(seat)
            .into_iter()
            .filter(|p| !state.production.exhausted.contains(&(seat, p.clone())))
            .map(|p| {
                let value = state.payment_planet_value(seat, &p, false).unwrap_or(0);
                (p, value)
            })
            .collect();
        planets.sort_by_key(|(p, v)| (std::cmp::Reverse(*v), p.clone()));
        let mut payment = Payment::default();
        let mut value = 0u32;
        for (planet, amount) in planets {
            if value >= 4 {
                break;
            }
            if amount > 0 {
                payment.planets.insert(planet);
                value += u32::from(amount);
            }
        }
        let rate = state.trade_good_value(seat).max(1);
        let goods = state
            .production
            .trade_goods
            .get(&seat)
            .copied()
            .unwrap_or(0);
        payment.goods = goods.min((4u32.saturating_sub(value).div_ceil(rate)) as u16);
        value += u32::from(payment.goods) * rate;
        if value < 4 {
            payment.xander = (1..=(4 - value) as u16)
                .filter(|&n| self.xander_owner(seat, n).is_some())
                .max()
                .unwrap_or(0);
        }
        (value + u32::from(payment.xander) >= 4).then_some(payment)
    }

    pub fn prototype_options(
        &self,
        state: &TacticalState,
        seat: Seat,
        kinds: &[Kind],
    ) -> Vec<String> {
        state
            .technology
            .catalog
            .upgrades
            .iter()
            .filter(|u| kinds.contains(&u.kind) && state.technology.available(seat, &u.technology))
            .filter(|u| {
                state
                    .find_research_plan_matching(seat, Some(&u.technology), |next| {
                        self.prototype_payment(next, seat).is_some()
                    })
                    .is_some()
            })
            .map(|u| u.technology.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    pub fn prototype_plan(
        &self,
        state: &TacticalState,
        seat: Seat,
        kinds: &[Kind],
    ) -> Option<(String, Vec<String>, bool, Payment)> {
        let (alias, specialties, aida) = self
            .prototype_options(state, seat, kinds)
            .iter()
            .find_map(|alias| {
                state.find_research_plan_matching(seat, Some(alias), |next| {
                    self.prototype_payment(next, seat).is_some()
                })
            })?;
        let mut next = state.clone();
        next.research(seat, &alias, &specialties, aida).ok()?;
        Some((
            alias,
            specialties,
            aida,
            self.prototype_payment(&next, seat)?,
        ))
    }
}
