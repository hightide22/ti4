//! Deterministic baseline opponent. Every decision is submitted through the
//! same game commands used by the window.
use crate::{
    board::Board,
    combat::Battle,
    fire::FireWindow,
    game::{Allocation, Choice, Component, Game, Payment, ResearchOrder, ScorePayment},
    hex::Hex,
    objectives,
    resolution::{ResolutionChoice, ResolutionDecision},
    tactical::{Kind, Location, Seat, TacticalState},
    turns::Phase,
};
use std::collections::{BTreeSet, VecDeque};

mod combat_odds;
mod economy;
mod fleet;
mod style;

fn expansion_value(
    game: &Game,
    state: &TacticalState,
    seat: Seat,
    target: Hex,
    planet: &str,
    bias: [f64; 7],
) -> f64 {
    let key = (target, planet.to_owned());
    let resources = f64::from(*state.production.resources.get(&key).unwrap_or(&0));
    let influence = f64::from(*state.production.influence.get(&key).unwrap_or(&0));
    let info = state.planet_info.get(&key);
    let objectives: BTreeSet<_> = game
        .public
        .iter()
        .chain(game.players[seat].secrets.iter())
        .map(|card| card.alias.as_str())
        .collect();
    let trait_bonus = info
        .and_then(|i| i.trait_name.as_deref())
        .map_or(0.0, |name| {
            if objectives.contains("corner")
                || objectives.contains("unify_colonies")
                || (name == "CULTURAL" && objectives.contains("faa"))
                || (name == "HAZARDOUS" && objectives.contains("mrm"))
                || (name == "INDUSTRIAL" && objectives.contains("mp"))
            {
                1.5
            } else {
                0.0
            }
        });
    let specialty = if state.technology.specialties.contains_key(&key)
        && (objectives.contains("research_outposts") || objectives.contains("brain_trust"))
    {
        3.0
    } else {
        0.0
    };
    resources * (1.0 + bias[1])
        + influence * (0.8 + bias[0] * 0.5)
        + trait_bonus
        + specialty
        + if info.is_some_and(|i| i.legendary) {
            2.0
        } else {
            0.0
        }
}

fn claim_for_bot(
    game: &mut Game,
    state: &mut TacticalState,
    board: &Board,
    activation: &crate::tactical::Activation,
    planet: &str,
) -> Result<(), &'static str> {
    game.claim_planet(state, activation, planet)?;
    if let Some(ResolutionChoice::Infiltrate { seat, .. }) = game.pending_resolution() {
        let seat = *seat;
        // The baseline bot avoids spending the card into a visible cancellation threat.
        let play = !game.players.iter().enumerate().any(|(other, p)| {
            other != seat
                && game.can_play_actions(other)
                && p.actions.iter().any(|c| c.name == "Sabotage")
        });
        game.resolve_choice(state, board, seat, ResolutionDecision::Place(play))?;
    }
    Ok(())
}

#[derive(Default)]
pub struct Bot {
    policy: Option<crate::neural::NeuralPolicy>,
    policy_seat: Option<Seat>,
    profiles: style::Profiles,
    scored_round: Option<u32>,
    attack: Option<BotAttack>,
    offered_battle: Option<Battle>,
    waiting_for_battle: bool,
}

struct BotAttack {
    activation: crate::tactical::Activation,
    pending_moves: VecDeque<(u64, Vec<u64>)>,
    space_started: bool,
    planet: Option<String>,
    landing_started: bool,
    ground_planet: Option<String>,
}

fn resolve_cannon(
    game: &mut Game,
    state: &mut TacticalState,
    mut window: FireWindow,
) -> Result<(), &'static str> {
    while !window.finished() {
        if window.scramble_shooter().is_some() {
            let dice: Vec<_> = (0..window.dice_count(state))
                .map(|_| game.roll_d10())
                .collect();
            game.play_scramble_fire(state, &mut window, &dice)?;
        } else if window.pending() == 0 {
            let dice: Vec<_> = (0..window.dice_count(state))
                .map(|_| game.roll_d10())
                .collect();
            game.roll_fire(state, &mut window, &dice)?;
        } else {
            let target = window
                .targets(state)
                .into_iter()
                .min_by_key(|id| {
                    let u = &state.units[id];
                    (
                        if state.can_sustain(u) {
                            0
                        } else if matches!(u.kind, Kind::Fighter | Kind::Infantry) {
                            1
                        } else {
                            2
                        },
                        *id,
                    )
                })
                .ok_or("No cannon target")?;
            let u = &state.units[&target];
            let sustain = state.can_sustain(u);
            game.assign_fire_hit(state, &mut window, target, sustain)?;
        }
    }
    Ok(())
}

fn payment(
    state: &TacticalState,
    seat: Seat,
    cost: u16,
    influence: bool,
    excluded: &BTreeSet<String>,
) -> Payment {
    let mut planets: Vec<_> = state
        .payment_planets(seat)
        .into_iter()
        .filter(|p| {
            !excluded.contains(p) && !state.production.exhausted.contains(&(seat, p.clone()))
        })
        .map(|p| {
            let value = state.payment_planet_value(seat, &p, influence).unwrap_or(0);
            (p, value)
        })
        .collect();
    planets.sort_by_key(|(name, value)| (std::cmp::Reverse(*value), name.clone()));
    let mut p = Payment::default();
    let mut value = 0;
    for (name, n) in planets {
        if value >= cost {
            break;
        }
        if n > 0 {
            p.planets.insert(name);
            value += n;
        }
    }
    p.goods = cost.saturating_sub(value);
    p
}

fn activate_system(
    game: &mut Game,
    state: &mut TacticalState,
    board: &Board,
    target: Hex,
) -> Result<crate::tactical::Activation, &'static str> {
    let cost = game.activation_cost(state, target);
    let pay = payment(state, game.turns.active(), cost, true, &BTreeSet::new());
    game.activate_with_payment(state, board, target, &pay)
}

fn score_payment(
    state: &TacticalState,
    seat: Seat,
    cost: objectives::Cost,
    strategic: u8,
) -> ScorePayment {
    let resources = payment(state, seat, cost.resources, false, &BTreeSet::new());
    let influence = payment(state, seat, cost.influence, true, &resources.planets);
    ScorePayment {
        resources,
        influence,
        goods: cost.goods,
        xander: 0,
        strategic: strategic.min(cost.commands),
        tactical: cost.commands.saturating_sub(strategic),
        discard: Vec::new(),
    }
}

fn fabrication(game: &Game, state: &TacticalState, seat: Seat) -> Option<Component> {
    if game.players[seat].faction != "naaz" {
        return None;
    }
    let fragments = game.exploration.fragments.get(&seat)?;
    if game.relic_available() {
        for (i, first) in fragments.iter().enumerate() {
            for (j, second) in fragments.iter().enumerate().skip(i + 1) {
                if first.id.starts_with("urf")
                    || second.id.starts_with("urf")
                    || first.trait_name == second.trait_name
                {
                    return Some(Component::Fabrication {
                        fragments: vec![i, j],
                        allocation: Allocation::default(),
                    });
                }
            }
        }
    }
    if !fragments.is_empty() && game.reinforcements(state, seat) > 0 {
        Some(Component::Fabrication {
            fragments: vec![0],
            allocation: Allocation {
                strategic: 1,
                ..Allocation::default()
            },
        })
    } else {
        None
    }
}

impl Bot {
    fn biases(&self, game: &Game, state: &TacticalState, seat: Seat) -> [f64; 7] {
        let policy = if self.policy_seat.is_none() || self.policy_seat == Some(seat) {
            self.policy.as_ref()
        } else {
            None
        };
        self.profiles.biases(game, state, seat, policy)
    }

    pub fn resolve_thalnos(
        game: &mut Game,
        battle: &mut Battle,
        side: usize,
    ) -> Result<(), &'static str> {
        let selected: BTreeSet<_> = battle
            .thalnos_dice(side)
            .unwrap_or(&[])
            .iter()
            .enumerate()
            .filter_map(|(i, die)| (!die.hit() && die.threshold <= 5).then_some(i))
            .collect();
        if selected.is_empty() {
            battle.decline_thalnos(side);
        } else {
            game.play_thalnos(battle, side, &selected)?;
        }
        Ok(())
    }
    pub fn with_policy(policy: Option<crate::neural::NeuralPolicy>) -> Self {
        Self {
            policy,
            ..Self::default()
        }
    }
    pub fn with_policy_for_seat(policy: Option<crate::neural::NeuralPolicy>, seat: Seat) -> Self {
        Self {
            policy_seat: Some(seat),
            ..Self::with_policy(policy)
        }
    }
    /// The viewer owns the interactive battle until it has been applied.
    pub fn take_battle(&mut self) -> Option<Battle> {
        let battle = self.offered_battle.take()?;
        self.waiting_for_battle = true;
        Some(battle)
    }

    pub fn complete_battle(&mut self) {
        self.waiting_for_battle = false;
    }

    pub fn has_pending_attack(&self) -> bool {
        self.attack.is_some()
    }

    /// Resolve one combat decision belonging to a computer player.
    pub fn combat_step(
        game: &mut Game,
        state: &mut TacticalState,
        board: &Board,
        battle: &mut Battle,
        human: Seat,
    ) -> Result<bool, &'static str> {
        if game.pending_resolution().is_some() || game.action_secret_window().is_some() {
            return Ok(false);
        }
        if battle.has_barrage_scramble() {
            let sides = game.barrage_scramble_sides(battle);
            if let Some(side) = sides.into_iter().find(|&s| {
                battle
                    .owner(s)
                    .and_then(|shooter| game.scramble_card(shooter))
                    .is_some_and(|(owner, _)| owner != human)
            }) {
                let dice: Vec<_> = (0..battle.barrage_dice(side))
                    .map(|_| game.roll_d10())
                    .collect();
                game.play_scramble_barrage(battle, side, &dice)?;
                return Ok(true);
            }
            if game.barrage_scramble_sides(battle).is_empty() {
                battle.close_barrage_scramble(None)?;
                return Ok(true);
            }
            return Ok(false);
        }
        let computer = |side| battle.owner(side).is_some_and(|s| s != human);
        let cheapest = |ids: Vec<u64>| {
            ids.into_iter().min_by_key(|id| {
                let cost = state
                    .units
                    .get(id)
                    .and_then(|u| state.production.profiles.get(&(u.owner, u.kind)))
                    .map_or(0, |p| p.cost_halves);
                (cost, *id)
            })
        };
        if let Some((owner, _, _, _)) = battle.yin_agent() {
            if *owner != human {
                game.resolve_yin_agent(state, battle, game.yin_agent_capacity(state, battle))?;
                return Ok(true);
            }
            return Ok(false);
        }
        if let Some(side) = battle.courageous_target_side() {
            if computer(side) {
                let target = cheapest(battle.side(side).unwrap().keys().copied().collect())
                    .ok_or("No Courageous target")?;
                battle.resolve_courageous_target(target)?;
                return Ok(true);
            }
            return Ok(false);
        }
        if let Some((side, _)) = battle.courageous_offer() {
            if computer(side) {
                game.resolve_courageous(state, battle, true)?;
                return Ok(true);
            }
            return Ok(false);
        }
        if let Some(side) = battle.kuuasi_pending() {
            if computer(side) {
                game.resolve_kuuasi(state, battle, &[], &[])?;
                return Ok(true);
            }
            return Ok(false);
        }
        if let Some(side) = battle.assault_side() {
            if computer(side) {
                let target = cheapest(battle.assault_targets()).ok_or("No assault target")?;
                battle.resolve_assault(target)?;
                return Ok(true);
            }
            return Ok(false);
        }
        if let Some(side) = battle.magen_pending() {
            if computer(1 - side) {
                if battle.magen_target().is_none() {
                    let target = cheapest(battle.magen_targets()).ok_or("No Magen target")?;
                    battle.select_magen_target(target)?;
                }
                battle.resolve_magen_hit(battle.magen_can_sustain())?;
                return Ok(true);
            }
            return Ok(false);
        }
        if let Some((side, units)) = battle.duranium_pending() {
            if computer(side) {
                battle.resolve_duranium(side, units[0])?;
                return Ok(true);
            }
            return Ok(false);
        }
        if let Some((side, _, _)) = game.indoctrination_options(state, battle) {
            if computer(side) {
                game.resolve_indoctrination(state, battle, None)?;
                return Ok(true);
            }
            return Ok(false);
        }
        if let Some((side, _, _)) = battle.sol_reinforcement() {
            if computer(*side) {
                game.resolve_sol_reinforcement(state, battle, true)?;
                return Ok(true);
            }
            return Ok(false);
        }
        if let Some(side) = battle.devotion_side() {
            if computer(side) {
                battle.use_devotion(state, None)?;
                return Ok(true);
            }
            return Ok(false);
        }
        if let Some((side, id)) = battle.devotion_target() {
            if computer(side) {
                let sustain = state.units.get(&id).is_some_and(|u| state.can_sustain(u));
                battle.resolve_devotion_hit(sustain)?;
                return Ok(true);
            }
            return Ok(false);
        }
        if let Some((side, _)) = battle.sustain_reaction() {
            let human_can_react = game.can_play_actions(human)
                && (0..2).any(|s| {
                    battle.owner(s) == Some(human)
                        && game.players[human]
                            .actions
                            .iter()
                            .any(|c| battle.clone().card_effect(s, &c.name).is_ok())
                });
            if computer(side) && human_can_react {
                return Ok(false);
            }
            battle.close_sustain_reaction();
            return Ok(true);
        }
        if let Some(side) = battle.ambush_side() {
            if computer(side) {
                let ships: Vec<_> = battle.ambush_candidates().into_iter().take(2).collect();
                let dice: Vec<_> = ships.iter().map(|_| game.roll_d10()).collect();
                battle.roll_ambush(&ships, &dice)?;
                return Ok(true);
            }
            return Ok(false);
        }
        if let Some(side) = battle.retreat_stage() {
            if computer(side) {
                if battle.retreat_is_forced() {
                    let destination = battle
                        .retreat_destinations(state, board, side)
                        .into_iter()
                        .next()
                        .ok_or("No forced retreat destination")?;
                    battle.announce_retreat(state, board, side, destination)?;
                } else {
                    battle.decline_retreat(side)?;
                }
                return Ok(true);
            }
            return Ok(false);
        }
        for side in 0..2 {
            if computer(side)
                && battle
                    .owner(side)
                    .is_some_and(|s| game.has_relic(s, "thalnos"))
                && battle.thalnos_dice(side).is_some_and(|d| !d.is_empty())
            {
                Self::resolve_thalnos(game, battle, side)?;
                return Ok(true);
            }
        }
        for side in 0..2 {
            if computer(side) && battle.pending(side).unwrap_or(0) > 0 {
                let ids: Vec<_> = battle
                    .side(side)
                    .into_iter()
                    .flat_map(|s| s.keys().copied())
                    .collect();
                let id = cheapest(ids).ok_or("No combat casualty")?;
                let sustain = battle.clone().assign_hit(side, id, true).is_ok();
                battle.assign_hit(side, id, sustain)?;
                return Ok(true);
            }
        }
        if battle.harrow_ready() && computer(0) {
            let ships: Vec<_> = battle.harrow_weapons().keys().copied().collect();
            let dice: Vec<_> = (0..battle.harrow_dice(&ships))
                .map(|_| game.roll_d10())
                .collect();
            battle.roll_harrow(state, &ships, &dice)?;
            return Ok(true);
        }
        if (0..2).all(computer)
            && battle.outcome() == crate::combat::Outcome::Ongoing
            && !battle.round_needs_finish()
            && !battle.has_barrage_scramble()
            && !battle.harrow_ready()
        {
            let counts = if battle.barrage_pending() {
                [battle.barrage_dice(0), battle.barrage_dice(1)]
            } else {
                [battle.dice_count(0), battle.dice_count(1)]
            };
            let rolls = counts.map(|n| (0..n).map(|_| game.roll_d10()).collect::<Vec<_>>());
            if battle.barrage_pending() {
                game.roll_barrage(battle, [&rolls[0], &rolls[1]])?;
            } else {
                battle.roll([&rolls[0], &rolls[1]], [0, 0])?;
            }
            return Ok(true);
        }
        Ok(false)
    }

    fn advance_attack(
        &mut self,
        game: &mut Game,
        state: &mut TacticalState,
        board: &Board,
    ) -> Result<bool, &'static str> {
        if self.waiting_for_battle || self.offered_battle.is_some() {
            return Ok(false);
        }
        let Some(mut attack) = self.attack.take() else {
            return Ok(false);
        };
        let seat = attack.activation.owner();
        if game.minister_peace_decided() {
            if let Some(activation) = game.resume_minister_peace(state, attack.activation)? {
                attack.activation = activation;
                self.attack = Some(attack);
            }
            return Ok(true);
        }
        if let Some((ship, pickup)) = attack.pending_moves.pop_front() {
            let abilities = state.technology.movement(seat);
            if game
                .move_tactical_ship(
                    state,
                    board,
                    &mut attack.activation,
                    ship,
                    &pickup,
                    &abilities,
                    false,
                )
                .is_err()
            {
                game.finish_tactical(state, attack.activation)?;
                return Ok(true);
            }
            self.attack = Some(attack);
            return Ok(true);
        }
        if !attack.space_started {
            if game.open_empyrean_agent(state, &mut attack.activation)
                || game.open_foresight(state, board, &mut attack.activation)
                || game.open_experimental_battlestation(state, board, &mut attack.activation)
            {
                self.attack = Some(attack);
                return Ok(true);
            }
            attack.activation.begin_resolution();
            let target = attack.activation.target();
            if let Some(window) = game.space_cannon_offense(state, board, target, seat) {
                resolve_cannon(game, state, window)?;
            }
            if let Some(mut battle) = Battle::space(state, target, seat)? {
                game.prepare_battle(state, board, &mut battle);
                self.offered_battle = Some(battle);
            }
            attack.space_started = true;
            self.attack = Some(attack);
            return Ok(true);
        }
        let target = attack.activation.target();
        if let Some(planet) = attack.ground_planet.take() {
            let forces: Vec<_> = state
                .units
                .values()
                .filter(|u| {
                    state.is_ground_force(u)
                        && u.location
                            == (Location::Planet {
                                system: target,
                                planet: planet.clone(),
                            })
                })
                .map(|u| u.owner)
                .collect();
            if forces.contains(&seat) && forces.iter().all(|&owner| owner == seat) {
                claim_for_bot(game, state, board, &attack.activation, &planet)?;
            }
            self.attack = Some(attack);
            return Ok(true);
        }
        if let Some(planet) = attack.planet.clone() {
            if !attack.landing_started {
                let cargo: Vec<_> = state.units.values().filter(|u| {
                    u.owner == seat && matches!(u.kind, Kind::Infantry | Kind::Mech)
                        && matches!(u.location, Location::Cargo { carrier }
                            if state.units.get(&carrier).is_some_and(|s| s.location == Location::Space(target)))
                }).map(|u| u.id).collect();
                let space_clear = !state.units.values().any(|u| {
                    u.owner != seat && u.kind.is_ship() && u.location == Location::Space(target)
                });
                if cargo.is_empty() || !space_clear {
                    attack.planet = None;
                    self.attack = Some(attack);
                    return Ok(true);
                }
                let assignments = FireWindow::bombard_ships(state, target, seat)
                    .into_iter()
                    .filter(|_| FireWindow::bombard_targets(state, target, seat).contains(&planet))
                    .map(|id| (id, planet.clone()))
                    .collect();
                if let Some(window) = FireWindow::bombardment(state, target, seat, &assignments)? {
                    resolve_cannon(game, state, window)?;
                }
                match game.land(state, &attack.activation, &planet, &cargo) {
                    Ok(true) => (),
                    Ok(false) if game.custodians.is_some() => {
                        let pay = payment(
                            state,
                            seat,
                            game.custodians_cost(seat),
                            true,
                            &BTreeSet::new(),
                        );
                        if game.resolve_custodians(state, Some(&pay)).is_ok() {
                            game.take_custodians_landing();
                        } else {
                            game.resolve_custodians(state, None)?;
                            attack.planet = None;
                        }
                    }
                    Ok(false) if game.keleres_landing.is_some() => {
                        game.resolve_keleres_landing(state, None)?;
                        attack.planet = None;
                    }
                    Ok(false) => (),
                    Err(_) => attack.planet = None,
                }
                attack.landing_started = true;
                self.attack = Some(attack);
                return Ok(true);
            }
            game.resume_invasion_landing(state)?;
            let landed = state.units.values().any(|u| {
                u.owner == seat
                    && state.is_ground_force(u)
                    && u.location
                        == (Location::Planet {
                            system: target,
                            planet: planet.clone(),
                        })
            });
            if landed {
                if let Some(window) = FireWindow::defense(state, target, &planet, seat) {
                    resolve_cannon(game, state, window)?;
                }
                if let Some(mut battle) = Battle::ground(state, target, &planet, seat)? {
                    game.prepare_battle(state, board, &mut battle);
                    self.offered_battle = Some(battle);
                }
                attack.ground_planet = Some(planet);
            }
            attack.planet = None;
            self.attack = Some(attack);
            return Ok(true);
        }
        game.finish_tactical(state, attack.activation)?;
        Ok(true)
    }

    fn start_fleet_attack(
        &mut self,
        game: &mut Game,
        state: &mut TacticalState,
        board: &Board,
        seat: Seat,
    ) -> Result<bool, &'static str> {
        let abilities = state.technology.movement(seat);
        for plan in fleet::plans(state, board, seat, self.biases(game, state, seat)) {
            let mut next = state.clone();
            let mut next_game = game.clone();
            let Ok(mut activation) = activate_system(&mut next_game, &mut next, board, plan.target)
            else {
                continue;
            };
            if matches!(
                next_game.pending_resolution(),
                Some(ResolutionChoice::MinisterPeace { .. })
            ) {
                *state = next;
                *game = next_game;
                self.attack = Some(BotAttack {
                    activation,
                    pending_moves: plan.moves.into(),
                    space_started: false,
                    planet: plan.planet,
                    landing_started: false,
                    ground_planet: None,
                });
                return Ok(true);
            }
            if activation.movement_blocked() || next_game.pending_resolution().is_some() {
                continue;
            }
            let mut valid = true;
            for (ship, pickup) in &plan.moves {
                if next_game
                    .move_tactical_ship(
                        &mut next,
                        board,
                        &mut activation,
                        *ship,
                        pickup,
                        &abilities,
                        false,
                    )
                    .is_err()
                    || next_game.pending_resolution().is_some()
                {
                    valid = false;
                    break;
                }
            }
            if !valid
                || next.fleet_violation().is_some()
                || next_game.check_movement_capacity(&next, seat)
            {
                continue;
            }
            *state = next;
            *game = next_game;
            self.attack = Some(BotAttack {
                activation,
                pending_moves: VecDeque::new(),
                space_started: false,
                planet: plan.planet,
                landing_started: false,
                ground_planet: None,
            });
            return Ok(true);
        }
        Ok(false)
    }

    fn start_attack(
        &mut self,
        game: &mut Game,
        state: &mut TacticalState,
        board: &Board,
        seat: Seat,
    ) -> Result<bool, &'static str> {
        let abilities = state.technology.movement(seat);
        let bias = self.biases(game, state, seat);
        let mut targets = Vec::new();
        let systems: BTreeSet<_> = state
            .units
            .values()
            .filter_map(|u| match u.location {
                Location::Space(h) if u.owner != seat && u.kind.is_ship() => Some(h),
                _ => None,
            })
            .chain(
                state
                    .planet_owners
                    .iter()
                    .filter_map(|(&(h, _), &owner)| (owner != seat).then_some(h)),
            )
            .collect();
        for ship in state
            .units
            .values()
            .filter(|u| u.owner == seat && u.kind.is_ship() && u.kind != Kind::Fighter)
        {
            let strength = |u: &crate::tactical::Unit| {
                i32::from(11u8.saturating_sub(u.combat_hits_on)) * i32::from(u.combat_dice)
                    + if state.can_sustain(u) { 4 } else { 0 }
            };
            for &target in &systems {
                let defenders: Vec<_> = state
                    .units
                    .values()
                    .filter(|u| {
                        u.owner != seat && u.kind.is_ship() && u.location == Location::Space(target)
                    })
                    .collect();
                let defense: i32 = defenders.iter().map(|u| strength(u)).sum();
                let Some(path) = state.route(board, ship.id, target, &abilities, false) else {
                    continue;
                };
                let space_odds = combat_odds::estimate(state, &[ship], &defenders, true);
                if path.len() < 2 || space_odds < 0.72 {
                    continue;
                }
                if defense > 0 {
                    targets.push((
                        f64::from(strength(ship) - defense) * (1.0 + bias[3]),
                        target,
                        ship.id,
                        None,
                        Vec::new(),
                    ));
                }
                let occupied: u16 = state
                    .units
                    .values()
                    .filter(|u| u.location == (Location::Cargo { carrier: ship.id }))
                    .map(|u| u16::from(u.capacity_used))
                    .sum();
                let mut free = u16::from(ship.capacity).saturating_sub(occupied);
                let mut pickup = Vec::new();
                for unit in state
                    .units
                    .values()
                    .filter(|u| u.owner == seat && matches!(u.kind, Kind::Infantry | Kind::Mech))
                {
                    if let Location::Planet { system, .. } = unit.location {
                        if path.contains(&system)
                            && !state.tokens.get(&system).is_some_and(|t| t.contains(&seat))
                            && u16::from(unit.capacity_used) <= free
                        {
                            free -= u16::from(unit.capacity_used);
                            pickup.push(unit.id);
                        }
                    }
                }
                let ground_strength: i32 = state
                    .units
                    .values()
                    .filter(|u| {
                        u.owner == seat
                            && (pickup.contains(&u.id)
                                || u.location == (Location::Cargo { carrier: ship.id }))
                    })
                    .map(|u| strength(u))
                    .sum();
                if ground_strength == 0 {
                    continue;
                }
                for ((_, planet), _) in state
                    .planet_owners
                    .iter()
                    .filter(|((h, _), owner)| *h == target && **owner != seat)
                {
                    if state
                        .planet_info
                        .get(&(target, planet.clone()))
                        .is_some_and(|p| p.blocked)
                    {
                        continue;
                    }
                    let defense: i32 = state
                        .units
                        .values()
                        .filter(|u| {
                            u.owner != seat
                                && state.is_ground_force(u)
                                && u.location
                                    == (Location::Planet {
                                        system: target,
                                        planet: planet.clone(),
                                    })
                        })
                        .map(|u| strength(u))
                        .sum();
                    let ground_attackers: Vec<_> = state
                        .units
                        .values()
                        .filter(|u| {
                            u.owner == seat
                                && (pickup.contains(&u.id)
                                    || u.location == (Location::Cargo { carrier: ship.id }))
                        })
                        .collect();
                    let ground_defenders: Vec<_> = state
                        .units
                        .values()
                        .filter(|u| {
                            u.owner != seat
                                && state.is_ground_force(u)
                                && u.location
                                    == (Location::Planet {
                                        system: target,
                                        planet: planet.clone(),
                                    })
                        })
                        .collect();
                    if combat_odds::estimate(state, &ground_attackers, &ground_defenders, false)
                        >= 0.72
                    {
                        targets.push((
                            f64::from(ground_strength - defense) * (1.0 + bias[4])
                                + 20.0 * (1.0 + bias[2]),
                            target,
                            ship.id,
                            Some(planet.clone()),
                            pickup.clone(),
                        ));
                    }
                }
            }
        }
        targets.sort_by(|a, b| {
            b.0.total_cmp(&a.0)
                .then_with(|| (a.1, a.2, &a.3).cmp(&(b.1, b.2, &b.3)))
        });
        for (_, target, ship, planet, pickup) in targets {
            let mut next = state.clone();
            let mut next_game = game.clone();
            let Ok(mut activation) = activate_system(&mut next_game, &mut next, board, target)
            else {
                continue;
            };
            if matches!(
                next_game.pending_resolution(),
                Some(ResolutionChoice::MinisterPeace { .. })
            ) {
                *state = next;
                *game = next_game;
                self.attack = Some(BotAttack {
                    activation,
                    pending_moves: [(ship, pickup)].into(),
                    space_started: false,
                    planet,
                    landing_started: false,
                    ground_planet: None,
                });
                return Ok(true);
            }
            if activation.movement_blocked() || next_game.pending_resolution().is_some() {
                continue;
            }
            if next_game
                .move_tactical_ship(
                    &mut next,
                    board,
                    &mut activation,
                    ship,
                    &pickup,
                    &abilities,
                    false,
                )
                .is_err()
                || next.fleet_violation().is_some()
                || next_game.check_movement_capacity(&next, seat)
            {
                continue;
            }
            *state = next;
            *game = next_game;
            self.attack = Some(BotAttack {
                activation,
                pending_moves: VecDeque::new(),
                space_started: false,
                planet,
                landing_started: false,
                ground_planet: None,
            });
            return Ok(true);
        }
        Ok(false)
    }

    /// Advance a single computer decision. Returns false when the human must act.
    pub fn step(
        &mut self,
        game: &mut Game,
        state: &mut TacticalState,
        board: &Board,
        human: Seat,
    ) -> Result<bool, &'static str> {
        if game.winner.is_some() {
            return Ok(false);
        }
        if let Some((seat, origin)) = game.pending_foresight() {
            if seat == human {
                return Ok(false);
            }
            let destination = game
                .foresight_destinations(state, board, seat, origin)
                .into_iter()
                .next();
            game.resolve_foresight(state, board, seat, destination)?;
            return Ok(true);
        }
        if let Some((holder, _)) = game.pending_antivirus() {
            if holder == human {
                return Ok(false);
            }
            game.resolve_antivirus(holder, true)?;
            return Ok(true);
        }
        if let Some(choice) = game.pending_resolution() {
            use crate::resolution::{ResolutionChoice, ResolutionDecision, TokenPool};
            let seat = choice.seat();
            if seat == human {
                return Ok(false);
            }
            let decision = match choice {
                ResolutionChoice::RelicPrototypeTarget { .. } => ResolutionDecision::Player(seat),
                ResolutionChoice::RelicPrototypePlace { .. } => ResolutionDecision::Place(false),
                ResolutionChoice::RelicExplore { .. } => game
                    .emphidia_planets(state, seat)
                    .into_iter()
                    .next()
                    .map_or(ResolutionDecision::Decline, |(h, p)| {
                        ResolutionDecision::Planet(h, p)
                    }),
                ResolutionChoice::RelicEmphidiaPoint { .. } => ResolutionDecision::Place(true),
                ResolutionChoice::RelicMaw { .. } => state
                    .technology
                    .catalog
                    .cards
                    .keys()
                    .filter(|a| state.technology.can_gain(seat, a))
                    .max_by_key(|a| {
                        state.technology.catalog.cards[*a]
                            .requirements
                            .as_deref()
                            .unwrap_or("")
                            .len()
                    })
                    .map_or(ResolutionDecision::Decline, |a| {
                        ResolutionDecision::Grant(a.clone())
                    }),
                ResolutionChoice::RelicPlanet { alias, .. } => game
                    .relic_planets(state, board, seat, alias)
                    .into_iter()
                    .next()
                    .map_or(ResolutionDecision::Decline, |(h, p)| {
                        ResolutionDecision::Planet(h, p)
                    }),
                ResolutionChoice::RelicCodex { .. } => game
                    .codex_cards()
                    .first()
                    .map_or(ResolutionDecision::Decline, |c| {
                        ResolutionDecision::Grant(c.alias.clone())
                    }),
                ResolutionChoice::ExperimentalBattlestation { docks, .. } => docks
                    .first()
                    .copied()
                    .map_or(ResolutionDecision::Decline, ResolutionDecision::Unit),
                ResolutionChoice::MinisterPeace { .. } => {
                    ResolutionDecision::Place(seat != game.turns.active())
                }
                ResolutionChoice::MasterPlan { .. }
                | ResolutionChoice::CrisisComplete { .. }
                | ResolutionChoice::DeadlyPlot { .. } => ResolutionDecision::Place(true),
                ResolutionChoice::Parley { .. } | ResolutionChoice::GhostSquad { .. } => {
                    ResolutionDecision::Place(true)
                }
                ResolutionChoice::GhostSquadPlanet { system, .. } => game
                    .decoy_planets(state, seat, *system)
                    .into_iter()
                    .min_by_key(|p| {
                        !game
                            .invasion_landing
                            .as_ref()
                            .is_some_and(|l| l.planet == *p)
                    })
                    .map_or(ResolutionDecision::Decline, |p| {
                        ResolutionDecision::Planet(*system, p)
                    }),
                ResolutionChoice::GhostSquadUnit { system, planet, .. } => game
                    .ghost_squad_units(state, seat, *system, Some(planet))
                    .into_iter()
                    .next()
                    .map_or(ResolutionDecision::Decline, ResolutionDecision::Unit),
                ResolutionChoice::LegalText { .. } => ResolutionDecision::Place(true),
                ResolutionChoice::LegalTextPlayer { .. } => ResolutionDecision::Player(seat),
                ResolutionChoice::PublicDisgrace { .. } => ResolutionDecision::Place(true),
                ResolutionChoice::Coup { .. } => ResolutionDecision::Place(true),
                ResolutionChoice::RevealPrototype { .. } => ResolutionDecision::Place(true),
                ResolutionChoice::PrototypeResearch { kinds, .. } => {
                    if game.players[seat].faction == "nekro" {
                        game.prototype_payment(state, seat).map_or(
                            ResolutionDecision::Decline,
                            |payment| ResolutionDecision::Prototype {
                                alias: None,
                                specialties: Vec::new(),
                                aida: false,
                                payment,
                            },
                        )
                    } else {
                        game.prototype_plan(state, seat, kinds).map_or(
                            ResolutionDecision::Decline,
                            |(alias, specialties, aida, payment)| ResolutionDecision::Prototype {
                                alias: Some(alias),
                                specialties,
                                aida,
                                payment,
                            },
                        )
                    }
                }
                ResolutionChoice::ReverseEngineer { alias, .. } => {
                    ResolutionDecision::Place(game.can_reverse_action(seat, alias))
                }
                ResolutionChoice::DecoyOperation { .. } => ResolutionDecision::Place(true),
                ResolutionChoice::DecoyPlanet { system, .. } => game
                    .decoy_planets(state, seat, *system)
                    .into_iter()
                    .next()
                    .map_or(ResolutionDecision::Decline, |planet| {
                        ResolutionDecision::Planet(*system, planet)
                    }),
                ResolutionChoice::DecoyUnit { system, planet, .. } => game
                    .decoy_units(state, seat, *system, planet)
                    .into_iter()
                    .next()
                    .map_or(ResolutionDecision::Decline, ResolutionDecision::Unit),
                ResolutionChoice::AgendaVoteCard { kind, .. } => {
                    let amount = if *kind == crate::agenda::VoteCardKind::Bribery {
                        state
                            .production
                            .trade_goods
                            .get(&seat)
                            .copied()
                            .unwrap_or(0)
                            .min(3)
                    } else {
                        5
                    };
                    ResolutionDecision::VoteCard(
                        game.players[seat]
                            .actions
                            .iter()
                            .find(|c| c.name == kind.name() && amount > 0)
                            .map(|c| (c.alias.clone(), amount)),
                    )
                }
                ResolutionChoice::Counterstroke { .. } | ResolutionChoice::Reparations { .. } => {
                    ResolutionDecision::Place(true)
                }
                ResolutionChoice::ReparationsExhaust { conqueror, .. } => {
                    let (system, planet) = game
                        .directive_exhaust_targets(state, *conqueror)
                        .into_iter()
                        .next()
                        .ok_or("No ready planet for Reparations")?;
                    ResolutionDecision::Planet(system, planet)
                }
                ResolutionChoice::ImperialArbiter { .. } => {
                    let own = game.turns.cards(seat).unwrap_or_default();
                    let current = own.iter().copied().min().unwrap_or(0);
                    let mut candidates = Vec::new();
                    for other in (0..game.players.len()).filter(|&other| other != seat) {
                        for &theirs in game.turns.cards(other).unwrap_or_default() {
                            for &card in own {
                                if theirs < current {
                                    candidates.push((card, other, theirs));
                                }
                            }
                        }
                    }
                    let best = candidates
                        .into_iter()
                        .min_by_key(|&(card, _, theirs)| (theirs, std::cmp::Reverse(card)));
                    best.map_or(ResolutionDecision::Decline, |(own, other, theirs)| {
                        ResolutionDecision::StrategySwap { own, other, theirs }
                    })
                }
                ResolutionChoice::AgencySupply { sources, .. } => sources
                    .iter()
                    .filter_map(|&source| {
                        game.agency_source(state, seat, source)
                            .map(|(_, _, value)| (value, source))
                    })
                    .max()
                    .map_or(ResolutionDecision::Decline, |(_, source)| {
                        ResolutionDecision::Unit(source)
                    }),
                ResolutionChoice::MinisterIndustry { system, .. }
                | ResolutionChoice::AgencyProduction { system, .. } => {
                    let mut result = ResolutionDecision::Decline;
                    for kind in [Kind::Carrier, Kind::Destroyer, Kind::Infantry] {
                        let Some(profile) = state.production.profiles.get(&(seat, kind)) else {
                            continue;
                        };
                        let cost = ((profile.cost_halves + 1) / 2)
                            .saturating_sub(u16::from(state.production.sarween.contains(&seat)));
                        let pay = payment(state, seat, cost, false, &BTreeSet::new());
                        let planet = if kind == Kind::Infantry {
                            if let ResolutionChoice::AgencyProduction { source, .. } = choice {
                                game.agency_source(state, seat, *source)
                                    .and_then(|(_, p, _)| p)
                            } else {
                                state.units.values().find_map(|u| match &u.location {
                                    Location::Planet { system: h, planet }
                                        if u.owner == seat
                                            && h == system
                                            && state
                                                .production
                                                .profiles
                                                .get(&(seat, u.kind))
                                                .is_some_and(|p| p.production.is_some()) =>
                                    {
                                        Some(planet.clone())
                                    }
                                    _ => None,
                                })
                            }
                        } else {
                            None
                        };
                        if kind == Kind::Infantry && planet.is_none() {
                            continue;
                        }
                        let order = crate::production::Order {
                            units: [(kind, 1)].into(),
                            planet,
                            pay_planets: pay.planets,
                            trade_goods: pay.goods,
                            ..Default::default()
                        };
                        let mut trial_game = game.clone();
                        let mut trial_state = state.clone();
                        if trial_game
                            .resolve_choice(
                                &mut trial_state,
                                board,
                                seat,
                                ResolutionDecision::Produce(order.clone()),
                            )
                            .is_ok()
                        {
                            result = ResolutionDecision::Produce(order);
                            break;
                        }
                    }
                    result
                }
                ResolutionChoice::MinisterWar { .. } => state
                    .tokens
                    .iter()
                    .find(|(_, tokens)| tokens.contains(&seat))
                    .map_or(ResolutionDecision::Decline, |(&system, _)| {
                        ResolutionDecision::System(system)
                    }),
                ResolutionChoice::ArborecCommander { .. }
                | ResolutionChoice::ArborecHero { .. } => ResolutionDecision::Decline,
                ResolutionChoice::MuaatProduction { system, .. } => {
                    let mut result = ResolutionDecision::Decline;
                    for kind in [Kind::Destroyer, Kind::Cruiser, Kind::Infantry] {
                        let Some(profile) = state.production.profiles.get(&(seat, kind)) else {
                            continue;
                        };
                        let cost = (profile.cost_halves + 1) / 2;
                        let pay = payment(state, seat, cost, false, &BTreeSet::new());
                        let planet = if kind == Kind::Infantry {
                            state.planet_owners.iter().find_map(|((h, p), &owner)| {
                                (*h == *system && owner == seat).then(|| p.clone())
                            })
                        } else {
                            None
                        };
                        if kind == Kind::Infantry && planet.is_none() {
                            continue;
                        }
                        let order = crate::production::Order {
                            units: [(kind, 1)].into(),
                            planet,
                            pay_planets: pay.planets,
                            trade_goods: pay.goods,
                            ..Default::default()
                        };
                        let mut trial_game = game.clone();
                        let mut trial_state = state.clone();
                        if trial_game
                            .resolve_choice(
                                &mut trial_state,
                                board,
                                seat,
                                ResolutionDecision::Produce(order.clone()),
                            )
                            .is_ok()
                        {
                            result = ResolutionDecision::Produce(order);
                            break;
                        }
                    }
                    result
                }
                ResolutionChoice::MuaatTarget { .. } => {
                    match std::iter::once(seat)
                        .chain(0..game.players.len())
                        .find(|&s| !game.muaat_agent_systems(state, s).is_empty())
                    {
                        Some(target) => ResolutionDecision::Player(target),
                        None => ResolutionDecision::Decline,
                    }
                }
                ResolutionChoice::MuaatSystem { .. } => {
                    match game.muaat_agent_systems(state, seat).into_iter().next() {
                        Some(system) => ResolutionDecision::System(system),
                        None => ResolutionDecision::Decline,
                    }
                }
                ResolutionChoice::RemoveExcessCargo { .. } => {
                    let id = state
                        .capacity_violation(seat)
                        .and_then(|(_, ids)| ids.into_iter().next())
                        .ok_or("No cargo to remove")?;
                    ResolutionDecision::Unit(id)
                }
                ResolutionChoice::Sabotage { .. }
                | ResolutionChoice::ReactionSabotage { .. }
                | ResolutionChoice::MasterPlanSabotage { .. } => ResolutionDecision::Sabotage(
                    game.players[seat]
                        .actions
                        .iter()
                        .find(|c| c.name == "Sabotage")
                        .map(|c| c.alias.clone()),
                ),
                ResolutionChoice::KeleresLawOrder { .. } => {
                    let goods = state
                        .production
                        .trade_goods
                        .get(&seat)
                        .copied()
                        .unwrap_or(0);
                    ResolutionDecision::LawPayment(if goods > 0 {
                        Some(true)
                    } else if game.players[seat].commodities > 0 {
                        Some(false)
                    } else {
                        None
                    })
                }
                ResolutionChoice::KeleresUnlock { .. }
                | ResolutionChoice::MentakAgent { .. }
                | ResolutionChoice::MentakCommander { .. }
                | ResolutionChoice::Dacxive { .. }
                | ResolutionChoice::KeleresAdditionalAction { .. } => {
                    ResolutionDecision::Place(true)
                }
                ResolutionChoice::Scanlink { system, .. } => game
                    .scanlink_planets(state, seat, *system)
                    .into_iter()
                    .next()
                    .map_or(ResolutionDecision::Decline, |planet| {
                        ResolutionDecision::Planet(*system, planet)
                    }),
                ResolutionChoice::BioStims { .. } => {
                    let (planets, technologies) = game.bio_stims_targets(state, seat);
                    if let Some((system, planet)) = planets.into_iter().next() {
                        ResolutionDecision::Planet(system, planet)
                    } else if let Some(alias) = technologies.into_iter().next() {
                        ResolutionDecision::Grant(alias)
                    } else {
                        ResolutionDecision::Decline
                    }
                }
                ResolutionChoice::SelfAssembly { system, .. } => game
                    .self_assembly_targets(state, seat, *system)
                    .into_iter()
                    .next()
                    .map_or(ResolutionDecision::Decline, |(planet, source)| {
                        ResolutionDecision::SelfAssembly(*system, planet, source)
                    }),
                ResolutionChoice::YinSpinner { .. } => game
                    .yin_spinner_targets(state, seat)
                    .into_iter()
                    .next()
                    .map_or(ResolutionDecision::Decline, |location| match location {
                        Location::Planet { system, planet } => {
                            ResolutionDecision::Planet(system, planet)
                        }
                        Location::Space(system) => ResolutionDecision::System(system),
                        _ => ResolutionDecision::Decline,
                    }),
                ResolutionChoice::NaaluNote { .. }
                | ResolutionChoice::MentakNote { .. }
                | ResolutionChoice::GiveNote { .. } => {
                    let index = game
                        .notes
                        .iter()
                        .position(|n| n.holder == seat && !n.in_play && n.kind.available())
                        .ok_or("No note to give")?;
                    ResolutionDecision::Note(index)
                }
                ResolutionChoice::YssarilShow { .. } => ResolutionDecision::ShowAction(0),
                ResolutionChoice::YssarilChoice { .. } => ResolutionDecision::Place(true),
                ResolutionChoice::SardakkAgent { target, .. } => {
                    ResolutionDecision::Place(*target == seat)
                }
                ResolutionChoice::SardakkInfantry { system, .. } => game
                    .sardakk_agent_planets(state, seat, *system)
                    .into_iter()
                    .next()
                    .map_or(ResolutionDecision::Decline, |(h, p)| {
                        ResolutionDecision::Planet(h, p)
                    }),
                ResolutionChoice::NaazAgent { target, .. } => {
                    if *target == seat {
                        game.naaz_agent_planets(state, *target)
                            .into_iter()
                            .next()
                            .map_or(ResolutionDecision::Decline, |(h, p)| {
                                ResolutionDecision::Planet(h, p)
                            })
                    } else {
                        ResolutionDecision::Decline
                    }
                }
                ResolutionChoice::ArborecAgent { ship, .. } => {
                    let current = state
                        .units
                        .get(ship)
                        .and_then(|u| state.production.profiles.get(&(seat, u.kind)))
                        .map_or(0, |p| p.cost_halves);
                    game.arborec_replacements(state, *ship)
                        .into_iter()
                        .filter(|kind| {
                            state
                                .production
                                .profiles
                                .get(&(seat, *kind))
                                .is_some_and(|p| p.cost_halves > current)
                        })
                        .max_by_key(|kind| state.production.profiles[&(seat, *kind)].cost_halves)
                        .map_or(ResolutionDecision::Decline, ResolutionDecision::ReplaceShip)
                }
                ResolutionChoice::NekroAgent { .. } => {
                    if let Some(index) = game.players[seat].actions.len().checked_sub(1) {
                        ResolutionDecision::DiscardAction(index)
                    } else {
                        ResolutionDecision::Decline
                    }
                }
                ResolutionChoice::RemoveTokens { .. } => {
                    let pool = if game.players[seat].strategic > 0 {
                        TokenPool::Strategic
                    } else if state.reserves.get(&seat).copied().unwrap_or(0) > 0 {
                        TokenPool::Tactical
                    } else {
                        TokenPool::Fleet
                    };
                    ResolutionDecision::Token(pool)
                }
                ResolutionChoice::PlaceMech { .. } => {
                    let (h, p) = game
                        .directive_mech_targets(state, board, seat)
                        .into_iter()
                        .next()
                        .ok_or("No mech destination")?;
                    ResolutionDecision::Planet(h, p)
                }
                ResolutionChoice::DestroyShip { kind, .. } => {
                    let id = game
                        .directive_ship_targets(state, seat, *kind)
                        .into_iter()
                        .next()
                        .ok_or("No ship for directive")?;
                    ResolutionDecision::Unit(id)
                }
                ResolutionChoice::DestroyPds { planet, .. } => {
                    let id = game
                        .directive_pds_targets(state, seat, planet)
                        .into_iter()
                        .next()
                        .ok_or("No PDS for directive")?;
                    ResolutionDecision::Unit(id)
                }
                ResolutionChoice::ReadyPlanet { .. } => {
                    let (h, p) = game
                        .directive_ready_targets(state, seat)
                        .into_iter()
                        .max_by_key(|(h, p)| {
                            state
                                .production
                                .resources
                                .get(&(*h, p.clone()))
                                .copied()
                                .unwrap_or(0)
                        })
                        .ok_or("No exhausted planet for directive")?;
                    ResolutionDecision::Planet(h, p)
                }
                ResolutionChoice::ExhaustPlanet { .. } => {
                    let (h, p) = game
                        .directive_exhaust_targets(state, seat)
                        .into_iter()
                        .next()
                        .ok_or("No ready planet for directive")?;
                    ResolutionDecision::Planet(h, p)
                }
                ResolutionChoice::DestroyNonFighter { .. } => {
                    let id = game
                        .directive_nonfighter_targets(state, seat)
                        .into_iter()
                        .min_by_key(|id| state.units[id].capacity)
                        .ok_or("No ship for directive")?;
                    ResolutionDecision::Unit(id)
                }
                ResolutionChoice::GainTechnology { options, .. } => ResolutionDecision::Technology(
                    options
                        .first()
                        .ok_or("No technology for directive")?
                        .clone(),
                ),
                ResolutionChoice::Reclamation { .. } => ResolutionDecision::Place(true),
                ResolutionChoice::CommanderTradeGood { .. } => ResolutionDecision::Place(true),
                ResolutionChoice::CommanderActionCard { .. } => ResolutionDecision::Place(true),
                ResolutionChoice::Summit { .. } => ResolutionDecision::Place(true),
                ResolutionChoice::PoliticalStability { .. }
                | ResolutionChoice::Infiltrate { .. } => ResolutionDecision::Place(true),
                ResolutionChoice::StrategyTradeGoods { .. } => ResolutionDecision::Place(true),
                ResolutionChoice::Investments { .. } => {
                    ResolutionDecision::StrategyGoods(vec![(1, 2), (2, 2), (3, 1)])
                }
                ResolutionChoice::EmpyreanAgent { .. } => ResolutionDecision::Place(true),
                ResolutionChoice::WormholeCleanup { .. } => ResolutionDecision::Place(true),
                ResolutionChoice::InsiderInformation { .. } => ResolutionDecision::Place(true),
                ResolutionChoice::CustodiaVigilia { .. } => {
                    ResolutionDecision::Allocation(crate::game::Allocation {
                        tactical: 2.min(game.reinforcements(state, seat) as u8),
                        ..Default::default()
                    })
                }
                ResolutionChoice::RiderCommands { count, .. } => {
                    ResolutionDecision::Allocation(crate::game::Allocation {
                        tactical: (*count).min(game.reinforcements(state, seat) as u8),
                        ..Default::default()
                    })
                }
                ResolutionChoice::RiderDiplomacy { .. } => ResolutionDecision::System(
                    game.rider_diplomacy_targets(state, seat)
                        .into_iter()
                        .next()
                        .ok_or("No rider system")?,
                ),
                ResolutionChoice::RiderUnit { kind, .. } => match game
                    .rider_unit_targets(state, seat, *kind)
                    .into_iter()
                    .next()
                {
                    Some(crate::tactical::Location::Planet { system, planet }) => {
                        ResolutionDecision::Planet(system, planet)
                    }
                    Some(crate::tactical::Location::Space(system)) => {
                        ResolutionDecision::System(system)
                    }
                    _ => ResolutionDecision::Decline,
                },
                ResolutionChoice::RedistributionChoose { .. } => ResolutionDecision::Player(
                    *game
                        .redistribution_candidates()
                        .iter()
                        .min_by_key(|&&s| (s != seat, s))
                        .ok_or("No eligible player")?,
                ),
                ResolutionChoice::RedistributionPlace { .. } => ResolutionDecision::Place(true),
                ResolutionChoice::FreeResearch { .. } => state.find_research_plan(seat).map_or(
                    ResolutionDecision::Decline,
                    |(alias, specialties, aida)| ResolutionDecision::Research {
                        alias,
                        specialties,
                        aida,
                    },
                ),
                ResolutionChoice::DestroyInSystem { system, .. } => {
                    let id = game
                        .directive_system_units(state, seat, *system)
                        .into_iter()
                        .min_by_key(|id| {
                            (
                                state.units[id].kind.is_ship()
                                    && state.units[id].kind != Kind::Fighter,
                                state.units[id].kind == Kind::SpaceDock,
                                *id,
                            )
                        })
                        .ok_or("No unit for directive")?;
                    ResolutionDecision::Unit(id)
                }
                ResolutionChoice::ResearchGrant { options, .. } => {
                    let alias = options
                        .iter()
                        .min_by_key(|alias| {
                            state
                                .technology
                                .catalog
                                .cards
                                .get(*alias)
                                .and_then(|c| c.requirements.as_deref())
                                .unwrap_or("")
                                .len()
                        })
                        .ok_or("No technology for grant")?;
                    ResolutionDecision::Grant(alias.clone())
                }
            };
            game.resolve_choice(state, board, seat, decision)?;
            return Ok(true);
        }
        if let Some(seat) = game.pending_peace_accords() {
            if seat == human {
                return Ok(false);
            }
            let target = game
                .peace_accords_targets(state, board, seat)
                .into_iter()
                .next();
            game.resolve_peace_accords(state, board, seat, target)?;
            return Ok(true);
        }
        if let Some((mentak, victim)) = game.pending_pillage() {
            if mentak == human {
                return Ok(false);
            }
            game.resolve_pillage(
                state,
                mentak,
                victim,
                Some(game.players[victim].commodities > 0),
            )?;
            return Ok(true);
        }
        if let Some((_, holder, _)) = game.pending_trade_agreement() {
            if holder == human {
                return Ok(false);
            }
            game.resolve_trade_agreement(state, holder, true)?;
            return Ok(true);
        }
        if let Some((holder, _, _)) = game.pending_research_agreement() {
            if holder == human {
                return Ok(false);
            }
            game.resolve_research_agreement(state, holder, true)?;
            return Ok(true);
        }
        if let Some((holder, _)) = game.pending_cybernetic_enhancements() {
            if holder == human {
                return Ok(false);
            }
            game.resolve_cybernetic_enhancements(holder, true)?;
            return Ok(true);
        }
        if let Some((kind, holder, owner)) = game.pending_turn_note() {
            if holder == human {
                return Ok(false);
            }
            let (planet, card, play) = match kind {
                crate::promissory::Kind::MilitarySupport => (
                    game.military_support_planets(state, holder)
                        .into_iter()
                        .next(),
                    None,
                    true,
                ),
                crate::promissory::Kind::SpyNet if !game.players[owner].actions.is_empty() => {
                    (None, Some(0), true)
                }
                _ => (None, None, false),
            };
            game.resolve_turn_note(state, holder, play, planet, card)?;
            return Ok(true);
        }
        if let Some(seat) = game.pending_veto() {
            if seat == human {
                return Ok(false);
            }
            let play =
                game.agenda.session.as_ref().is_some_and(|s| {
                    matches!(s.card.alias.as_str(), "fleet_regulations" | "mutiny")
                });
            game.resolve_veto(board, state, seat, play)?;
            return Ok(true);
        }
        if let Some(seat) = game.pending_pressure() {
            if seat == human {
                return Ok(false);
            }
            let target = game.pressure_targets(seat).into_iter().next();
            game.resolve_pressure(state, seat, target)?;
            return Ok(true);
        }
        if let Some(seat) = game.pending_quash() {
            if seat == human {
                return Ok(false);
            }
            let play =
                game.agenda.session.as_ref().is_some_and(|s| {
                    matches!(s.card.alias.as_str(), "fleet_regulations" | "mutiny")
                });
            game.resolve_quash(board, state, seat, play)?;
            return Ok(true);
        }
        if let Some((_, holder, _)) = game.pending_political_secret() {
            if holder == human {
                return Ok(false);
            }
            game.resolve_political_secret(holder, true)?;
            return Ok(true);
        }
        if let Some(choice) = game.exploration.trait_choices.front() {
            if choice.seat == human {
                return Ok(false);
            }
            let seat = choice.seat;
            let trait_name = choice.traits[0].clone();
            game.choose_exploration_trait(seat, &trait_name)?;
            return Ok(true);
        }
        if let Some((seat, options)) = game.starting_technology_choice(state) {
            if seat == human {
                return Ok(false);
            }
            game.choose_starting_technology(state, seat, options.first().map(String::as_str))?;
            return Ok(true);
        }
        if let Some((seat, cards)) = game.starting_secret_choice() {
            if seat == human {
                return Ok(false);
            }
            let alias = cards[0].alias.clone();
            game.choose_starting_secret(seat, &alias)?;
            return Ok(true);
        }
        if let Some(seat) = game.pending_secret_discard() {
            if seat == human {
                return Ok(false);
            }
            let alias = game.players[seat]
                .secrets
                .first()
                .ok_or("No secret objective to discard")?
                .alias
                .clone();
            game.discard_secret(seat, &alias)?;
            return Ok(true);
        }
        if let Some(seat) = game.pending_action_discard() {
            if seat == human {
                return Ok(false);
            }
            game.discard_action_card(seat, 0)?;
            return Ok(true);
        }
        if let Some((seat, aliases)) = game.action_secret_window() {
            if seat == human {
                return Ok(false);
            }
            let alias = aliases[0].clone();
            if game
                .score_action_secret(state, board, seat, &alias)
                .is_err()
            {
                game.decline_action_secret()?;
            }
            return Ok(true);
        }
        if game.resume_agenda_secrets(state, board)? {
            return Ok(true);
        }
        if let Some((seat, system, ships)) = state.fleet_violation() {
            if seat == human {
                return Ok(false);
            }
            let ship = ships
                .into_iter()
                .min_by_key(|id| {
                    let unit = &state.units[id];
                    (
                        unit.capacity,
                        state
                            .production
                            .profiles
                            .get(&(seat, unit.kind))
                            .map_or(0, |p| p.cost_halves),
                        *id,
                    )
                })
                .ok_or("No ship to return")?;
            state.return_fleet_ship(seat, system, ship)?;
            return Ok(true);
        }
        if let Some(seat) = game.pending_mitosis() {
            if seat == human {
                return Ok(false);
            }
            let (system, planet) = state
                .planet_owners
                .iter()
                .filter(|(key, &owner)| {
                    owner == seat && !state.planet_info.get(*key).is_some_and(|p| p.blocked)
                })
                .map(|(key, _)| key.clone())
                .next()
                .ok_or("No planet for Mitosis")?;
            let mech_count = state
                .units
                .values()
                .filter(|u| u.owner == seat && u.kind == Kind::Mech)
                .count();
            let kind = if !state.articles_of_war
                && mech_count < 4
                && state.production.profiles.contains_key(&(seat, Kind::Mech))
            {
                Kind::Mech
            } else {
                Kind::Infantry
            };
            game.resolve_mitosis(state, seat, system, &planet, kind)?;
            return Ok(true);
        }
        if let Some((seat, _, _)) = game.custodians {
            if seat == human {
                return Ok(false);
            }
            let pay = payment(
                state,
                seat,
                game.custodians_cost(seat),
                true,
                &BTreeSet::new(),
            );
            if game.resolve_custodians(state, Some(&pay)).is_err() {
                game.resolve_custodians(state, None)?;
            }
            return Ok(true);
        }
        if let Some(offer) = game.exploration.pending.front() {
            if offer.seat == human {
                return Ok(false);
            }
            if offer.card.id.starts_with("frln") {
                let seat = offer.seat;
                let planet = state
                    .planet_owners
                    .iter()
                    .find(|((h, p), &owner)| {
                        *h == offer.system
                            && owner == seat
                            && !state
                                .planet_info
                                .get(&(*h, p.clone()))
                                .is_some_and(|i| i.blocked)
                    })
                    .map(|((_, p), _)| p.clone());
                if let Some(planet) = planet {
                    for influence in [false, true] {
                        let pay = payment(state, seat, 1, influence, &BTreeSet::new());
                        if game
                            .resolve_freelancers(
                                state,
                                Kind::Infantry,
                                Some(planet.clone()),
                                &pay,
                                influence,
                            )
                            .is_ok()
                        {
                            return Ok(true);
                        }
                    }
                }
                game.resolve_exploration(state, Some("decline"))?;
                return Ok(true);
            }
            let choices = crate::exploration::choices(offer, state, &game.players[offer.seat]);
            let choice = choices
                .iter()
                .find(|c| c.as_str() != "produce" && c.as_str() != "decline")
                .or_else(|| choices.first())
                .map(String::as_str);
            game.resolve_exploration(state, choice)?;
            return Ok(true);
        }
        if self.attack.is_some() {
            if human == usize::MAX && self.offered_battle.is_some() {
                let battle = self.offered_battle.as_mut().unwrap();
                game.collect_technological_singularity(state, battle);
                game.collect_yin_agent(state, battle);
                if game.pending_resolution().is_some() {
                    return Ok(true);
                }
                battle.refresh_unit_profiles(state);
                if (0..2).any(|side| {
                    battle
                        .owner(side)
                        .is_some_and(|s| game.has_relic(s, "thalnos"))
                        && battle.thalnos_dice(side).is_some_and(|d| !d.is_empty())
                }) {
                    Self::combat_step(game, state, board, battle, human)?;
                } else if battle.round_needs_finish() {
                    if let Some((owner, destination)) = battle.finish_space_round(state, board)? {
                        game.place_retreat_token(state, owner, destination)?;
                    }
                } else if battle.outcome() != crate::combat::Outcome::Ongoing {
                    game.record_combat_end(state, board, battle);
                    battle.apply(state)?;
                    self.offered_battle = None;
                } else if !Self::combat_step(game, state, board, battle, human)? {
                    return Err("Computer combat stalled");
                }
                return Ok(true);
            }
            return self.advance_attack(game, state, board);
        }
        if let Some(s) = &game.strategy {
            if s.actor == human {
                return Ok(false);
            }
            self.strategy(game, state, board)?;
            return Ok(true);
        }
        if let Some(seat) = (0..game.players.len()).find(|&seat| {
            seat != human
                && game.can_use_nekro_agent(state, seat)
                && !game.players[seat].actions.is_empty()
        }) {
            game.use_nekro_agent(state, seat, seat)?;
            return Ok(true);
        }
        match game.turns.phase() {
            Phase::Draft { .. } => {
                if game.turns.active() == human {
                    return Ok(false);
                }
                let preferences = self.biases(game, state, game.turns.active());
                let priorities = [
                    (1, 0),
                    (7, 5),
                    (5, 1),
                    (4, 4),
                    (8, 2),
                    (6, 3),
                    (3, 1),
                    (2, 3),
                ];
                let card = priorities
                    .into_iter()
                    .enumerate()
                    .filter(|(_, (card, _))| game.strategy_available(*card))
                    .max_by(|(a, (_, ta)), (b, (_, tb))| {
                        let score_a = (8 - *a) as f64 * 0.12 + preferences[*ta];
                        let score_b = (8 - *b) as f64 * 0.12 + preferences[*tb];
                        score_a.total_cmp(&score_b)
                    })
                    .map(|(_, (card, _))| card)
                    .ok_or("No strategy cards")?;
                game.pick(card)?;
                Ok(true)
            }
            Phase::Action => {
                let seat = game.turns.active();
                if seat == human {
                    return Ok(false);
                }
                if let Some(planet) = game
                    .psychoarchaeology_planets(state, seat)
                    .into_iter()
                    .next()
                {
                    game.use_psychoarchaeology(state, seat, planet)?;
                    return Ok(true);
                }
                if game.can_use_hacan_agent(state, seat)
                    && game.players[seat].commodities < game.players[seat].commodity_limit
                {
                    game.use_hacan_agent(state, seat, None)?;
                    return Ok(true);
                }
                if game.can_use_muaat_agent(state, seat)
                    && !game.muaat_agent_systems(state, seat).is_empty()
                {
                    game.component(state, board, Component::MuaatAgent)?;
                    return Ok(true);
                }
                if game.turns.actions_taken() == 0 && game.can_use_arborec_agent(state, seat) {
                    let ship = game.arborec_agent_ships(state).into_iter().find(|id| {
                        let u = &state.units[id];
                        u.owner == seat
                            && game.arborec_replacements(state, *id).iter().any(|kind| {
                                state.production.profiles[&(seat, *kind)].cost_halves
                                    > state.production.profiles[&(seat, u.kind)].cost_halves
                            })
                    });
                    if let Some(ship) = ship {
                        game.use_arborec_agent(state, seat, ship)?;
                        return Ok(true);
                    }
                }
                if game.turns.actions_taken() == 0
                    && game.can_use_sol_hero(state, seat)
                    && state
                        .tokens
                        .values()
                        .filter(|tokens| tokens.contains(&seat))
                        .count()
                        >= 3
                {
                    game.component(state, board, Component::SolHero)?;
                    return Ok(true);
                }
                if game.turns.actions_taken() == 0 && game.can_use_saar_hero(state, board, seat) {
                    if let Some(system) = game
                        .saar_hero_targets(state, board, seat)
                        .into_iter()
                        .max_by_key(|&h| game.saar_hero_units(state, seat, h).len())
                    {
                        if game.saar_hero_units(state, seat, system).len() >= 2 {
                            game.component(state, board, Component::SaarHero { system })?;
                            return Ok(true);
                        }
                    }
                }
                if game.turns.actions_taken() == 0 && game.can_use_nomad_hero(state, seat)
                    && state.units.values().any(|u| u.owner == seat && u.kind == Kind::Flagship
                        && matches!(u.location, Location::Space(h) if state.tokens.get(&h).is_some_and(|t| t.contains(&seat))))
                {
                    game.component(state, board, Component::NomadHero)?;
                    return Ok(true);
                }
                if game.turns.actions_taken() == 0 && game.can_use_letnev_hero(state, seat) {
                    let limit = usize::from(state.fleet_limit(seat));
                    let mut fleets = std::collections::BTreeMap::new();
                    for unit in state
                        .units
                        .values()
                        .filter(|u| u.owner == seat && u.kind.is_ship() && u.kind != Kind::Fighter)
                    {
                        if let Location::Space(h) = unit.location {
                            *fleets.entry(h).or_insert(0usize) += 1;
                        }
                    }
                    if limit > 0 && fleets.values().any(|&count| count >= limit) {
                        game.component(state, board, Component::LetnevHero)?;
                        return Ok(true);
                    }
                }
                if game.turns.actions_taken() == 0 && game.can_use_empyrean_hero(state, seat) {
                    game.component(state, board, Component::EmpyreanHero)?;
                    return Ok(true);
                }
                if game.turns.actions_taken() == 0 && game.can_use_jolnar_hero(state, seat) {
                    let preferred = ["lwd", "gd", "st", "amd", "aida"];
                    let swap = state
                        .technology
                        .owned
                        .get(&seat)
                        .into_iter()
                        .flatten()
                        .filter(|from| !preferred.contains(&from.as_str()))
                        .find_map(|from| {
                            let options = state.technology_swap_targets(seat, from);
                            preferred
                                .iter()
                                .find(|to| options.iter().any(|o| o == **to))
                                .map(|to| (from.clone(), (*to).to_string()))
                        });
                    if let Some(swap) = swap {
                        game.component(
                            state,
                            board,
                            Component::JolNarHero {
                                replacements: vec![swap],
                            },
                        )?;
                        return Ok(true);
                    }
                }
                if game.turns.actions_taken() == 0 && game.can_use_nekro_hero(state, seat) {
                    if let Some((system, planet)) = game
                        .nekro_hero_planets(state, seat)
                        .into_iter()
                        .max_by_key(|key| {
                            (
                                state.technologies_for_specialty(seat, key).len() > 0,
                                state.production.resources.get(key).copied().unwrap_or(0) as u32
                                    + state.production.influence.get(key).copied().unwrap_or(0)
                                        as u32,
                            )
                        })
                    {
                        let technology = state
                            .technologies_for_specialty(seat, &(system, planet.clone()))
                            .into_iter()
                            .next();
                        game.component(
                            state,
                            board,
                            Component::NekroHero {
                                system,
                                planet,
                                technology,
                            },
                        )?;
                        return Ok(true);
                    }
                }
                if game.turns.actions_taken() == 0 && game.can_use_yssaril_hero(state, seat) {
                    game.component(state, board, Component::YssarilHero)?;
                    return Ok(true);
                }
                if game.turns.actions_taken() > 0 && !game.can_act(state) {
                    game.end_turn(state)?;
                    return Ok(true);
                }
                if self.expand(game, state, board, seat)? {
                    return Ok(true);
                }
                if self.start_attack(game, state, board, seat)? {
                    return Ok(true);
                }
                if self.start_fleet_attack(game, state, board, seat)? {
                    return Ok(true);
                }
                if game.can_use_keleres_harka_hero(state, seat) {
                    game.component(state, board, Component::KeleresHarkaHero)?;
                    return Ok(true);
                }
                if game.can_use_naalu_hero(state, seat) {
                    game.component(state, board, Component::NaaluHero)?;
                    return Ok(true);
                }
                if game.can_use_winnu_hero(state, seat)
                    && state.planet_owners.iter().any(|((h, _), &owner)| {
                        owner == seat && board.get(*h).is_some_and(|tile| tile.id == "18")
                    })
                {
                    game.component(
                        state,
                        board,
                        Component::WinnuHero {
                            card: 8,
                            invited: vec![],
                        },
                    )?;
                    return Ok(true);
                }
                if game.can_use_xxcha_agent(state, seat) {
                    let target = game
                        .xxcha_agent_planets(state)
                        .into_iter()
                        .filter(|p| state.planet_owners.get(p) == Some(&seat))
                        .max_by_key(|p| {
                            state.production.resources.get(p).copied().unwrap_or(0)
                                + state.production.influence.get(p).copied().unwrap_or(0)
                        });
                    if let Some(planet) = target {
                        game.use_xxcha_agent(state, board, seat, planet, None)?;
                        return Ok(true);
                    }
                }
                let card = game
                    .turns
                    .cards(seat)
                    .unwrap_or(&[])
                    .iter()
                    .copied()
                    .find(|&c| !game.turns.used(seat, c));
                if let Some(card) = card {
                    game.start_strategy(state, card)?;
                } else if let Some(alias) =
                    game.relic_actions(state, board, seat).into_iter().next()
                {
                    game.component(state, board, Component::RelicAction { alias })?;
                    return Ok(true);
                } else if let Some(choice) = fabrication(game, state, seat) {
                    game.component(state, board, choice)?;
                } else if !self.produce(game, state, board, seat)? {
                    let stall = game.players[seat].faction == "yssaril"
                        && game.players[seat].actions.len() > 2
                        && (0..game.players.len()).any(|s| s != seat && !game.turns.passed(s));
                    if stall {
                        let card = game.players[seat].actions[0].alias.clone();
                        game.component(
                            state,
                            board,
                            Component::StallTactics { card, deploy: None },
                        )?;
                    } else {
                        game.end_turn(state)?;
                    }
                }
                Ok(true)
            }
            Phase::Status => {
                if !game.status_started() && self.scored_round != Some(game.turns.round()) {
                    for seat in 0..game.players.len() {
                        if seat != human {
                            self.score(game, state, board, seat);
                        }
                    }
                    self.scored_round = Some(game.turns.round());
                }
                if let Some((seat, count)) = game.pending_allocation() {
                    if seat != human {
                        let fleet =
                            u8::from(*state.production.fleet_supply.get(&seat).unwrap_or(&0) < 3)
                                .min(count);
                        game.allocate_status(
                            state,
                            seat,
                            Allocation {
                                tactical: count - fleet,
                                fleet,
                                strategic: 0,
                            },
                        )?;
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            Phase::Agenda => {
                if let Some(seat) = game.pending_action_rider() {
                    if seat == human {
                        return Ok(false);
                    }
                    let options = game.agenda_options(state);
                    let outcome = options
                        .iter()
                        .find(|(id, _)| id == &format!("player:{seat}"))
                        .or_else(|| {
                            options.iter().find(|(id, _)| {
                                id.strip_prefix("planet:").is_some_and(|p| {
                                    state
                                        .planet_owners
                                        .iter()
                                        .any(|((_, name), &owner)| owner == seat && name == p)
                                })
                            })
                        })
                        .or_else(|| options.first())
                        .map(|(id, _)| id.clone());
                    let cards = game.action_rider_cards(seat);
                    let card = cards
                        .iter()
                        .filter(|alias| alias.as_str() != "sanction")
                        .min_by_key(|alias| match alias.as_str() {
                            "imp_rider" => 0,
                            "tech_rider" => 1,
                            "lead_rider" => 2,
                            "trade_rider" => 3,
                            "politic_rider" => 4,
                            _ => 5,
                        });
                    let target = (0..game.players.len())
                        .filter(|&s| s != seat)
                        .max_by_key(|&s| game.players[s].points)
                        .map(|s| format!("player:{s}"));
                    let prediction = card.and_then(|c| {
                        let choice = if c == "hack" || c == "insider" {
                            Some("")
                        } else if c == "assassin" {
                            target.as_deref()
                        } else {
                            outcome.as_deref()
                        };
                        choice.map(|o| (c.as_str(), o))
                    });
                    game.play_action_rider(state, seat, prediction)?;
                    return Ok(true);
                }
                if let Some(seat) = game.pending_galactic_threat() {
                    if seat == human {
                        return Ok(false);
                    }
                    let outcome = game
                        .agenda_options(state)
                        .into_iter()
                        .next()
                        .map(|(id, _)| id);
                    game.predict_galactic_threat(state, seat, outcome.as_deref())?;
                    return Ok(true);
                }
                if let Some((_, seat)) = game.pending_keleres_rider() {
                    if seat == human {
                        return Ok(false);
                    }
                    let outcome = game
                        .agenda_options(state)
                        .into_iter()
                        .next()
                        .map(|(id, _)| id);
                    game.predict_keleres_rider(state, seat, outcome.as_deref())?;
                    return Ok(true);
                }
                if let Some(seat) = game.pending_odlynn() {
                    if seat == human {
                        return Ok(false);
                    }
                    let outcome = game
                        .agenda_options(state)
                        .into_iter()
                        .next()
                        .map(|(id, _)| id);
                    game.predict_odlynn(state, seat, outcome.as_deref())?;
                    return Ok(true);
                }
                if let Some(seat) = game.pending_committee() {
                    if seat == human {
                        return Ok(false);
                    }
                    game.resolve_committee(state, board, seat, Some(seat))?;
                    return Ok(true);
                }
                let seat = game.agenda.current(game.speaker).ok_or("No agenda vote")?;
                if seat == human {
                    return Ok(false);
                }
                if game.political_secret_blocks(seat)
                    && !game.can_use_commander(state, seat, "xxcha")
                    && game
                        .agenda
                        .session
                        .as_ref()
                        .is_some_and(|s| s.tied.is_empty())
                {
                    game.cast_vote(state, board, seat, None, &BTreeSet::new())?;
                    return Ok(true);
                }
                let session = game.agenda.session.as_ref().ok_or("No agenda")?;
                let options = game.agenda_options(state);
                if !session.tied.is_empty() {
                    let choice = session.tied[0].clone();
                    game.break_agenda_tie(state, board, seat, &choice)?;
                } else {
                    let choice = options
                        .iter()
                        .find(|(id, _)| id == &format!("player:{seat}"))
                        .or_else(|| {
                            options.iter().find(|(id, _)| {
                                id.strip_prefix("planet:").is_some_and(|p| {
                                    state
                                        .planet_owners
                                        .iter()
                                        .any(|((_, name), &owner)| owner == seat && name == p)
                                })
                            })
                        })
                        .or_else(|| options.first());
                    let xxcha = game.can_use_commander(state, seat, "xxcha");
                    let hacan = game.can_use_commander(state, seat, "hacan");
                    let planets: BTreeSet<_> = state
                        .planet_owners
                        .iter()
                        .filter(|(key, &owner)| {
                            owner == seat
                                && !state.production.exhausted.contains(&(seat, key.1.clone()))
                                && (state.production.planet_value(seat, key, true).unwrap_or(0) > 0
                                    || xxcha)
                        })
                        .map(|(key, _)| key.1.clone())
                        .collect();
                    let single = game.agenda.single_vote();
                    let goods = if hacan && !single {
                        state
                            .production
                            .trade_goods
                            .get(&seat)
                            .copied()
                            .unwrap_or(0)
                            .min(2)
                    } else {
                        0
                    };
                    let bonus = if !single
                        && game.agenda.session.as_ref().is_some_and(|s| {
                            s.odlynn.as_ref().is_some_and(|(owner, _)| *owner == seat)
                        }) {
                        6
                    } else {
                        0
                    };
                    if let Some((id, _)) =
                        choice.filter(|_| single || !planets.is_empty() || goods > 0 || bonus > 0)
                    {
                        let votes = if single { BTreeSet::new() } else { planets };
                        game.cast_vote_with_bonus(
                            state,
                            board,
                            seat,
                            Some(id),
                            &votes,
                            goods,
                            bonus,
                        )?;
                    } else {
                        game.cast_vote(state, board, seat, None, &BTreeSet::new())?;
                    }
                }
                Ok(true)
            }
        }
    }

    fn produce(
        &self,
        game: &mut Game,
        state: &mut TacticalState,
        board: &Board,
        seat: Seat,
    ) -> Result<bool, &'static str> {
        let sites: Vec<_> = state
            .units
            .values()
            .filter(|u| u.owner == seat && u.kind == Kind::SpaceDock)
            .filter_map(|u| match &u.location {
                Location::Planet { system, planet } => Some((*system, planet.clone())),
                Location::Space(system) => Some((
                    *system,
                    state
                        .planet_owners
                        .iter()
                        .find(|((h, _), owner)| h == system && **owner == seat)
                        .map(|((_, p), _)| p.clone())
                        .unwrap_or_default(),
                )),
                _ => None,
            })
            .collect();
        let mut plans = Vec::new();
        for (site, planet) in sites {
            let mut next = state.clone();
            let mut next_game = game.clone();
            let Ok(activation) = activate_system(&mut next_game, &mut next, board, site) else {
                continue;
            };
            let Some((order, value)) = economy::plan(
                &next,
                seat,
                site,
                &planet,
                false,
                self.biases(&next_game, &next, seat),
            ) else {
                continue;
            };
            if next_game
                .produce_order(&mut next, seat, site, &order)
                .is_ok()
                && next_game.finish_tactical(&mut next, activation).is_ok()
            {
                plans.push((value, next, next_game));
            }
        }
        if let Some((_, next, next_game)) = plans.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)) {
            *state = next;
            *game = next_game;
            return Ok(true);
        }
        Ok(false)
    }

    fn score(&self, game: &mut Game, state: &mut TacticalState, board: &Board, seat: Seat) {
        let mut cards = game.public.clone();
        cards.sort_by_key(|c| std::cmp::Reverse(c.points));
        for card in cards {
            if let Some((cost, count)) = game.public_objective_cost(&card.alias, state, board, seat)
            {
                let mut p = score_payment(state, seat, cost, game.players[seat].strategic);
                p.discard = game.players[seat]
                    .actions
                    .iter()
                    .take(count)
                    .map(|c| c.alias.clone())
                    .collect();
                if game
                    .score_public(state, board, seat, &card.alias, &p)
                    .is_ok()
                {
                    break;
                }
            }
        }
        for card in game.players[seat].secrets.clone() {
            if card.phase != "Status" {
                continue;
            }
            if let Some(n) = game.secret_status_cost(state, board, seat, &card.alias) {
                let discard: Vec<_> = game.players[seat]
                    .actions
                    .iter()
                    .take(n)
                    .map(|c| c.alias.clone())
                    .collect();
                if game
                    .score_secret(state, board, seat, &card.alias, &discard)
                    .is_ok()
                {
                    break;
                }
            }
        }
    }

    fn strategy(
        &self,
        game: &mut Game,
        state: &mut TacticalState,
        board: &Board,
    ) -> Result<(), &'static str> {
        let s = game.strategy.clone().ok_or("No strategy")?;
        let seat = s.actor;
        let mut candidates = Vec::new();
        match s.card {
            1 => {
                if !s.primary {
                    return game.decline();
                }
                let n = game.reinforcements(state, seat).min(3) as u8;
                candidates.push(Choice::Leadership {
                    extra: 0,
                    payment: Payment::default(),
                    allocation: Allocation {
                        tactical: n,
                        ..Default::default()
                    },
                });
            }
            2 => {
                let system = if s.primary {
                    board
                        .tiles()
                        .find(|t| {
                            t.id != "18"
                                && state
                                    .planet_owners
                                    .iter()
                                    .any(|((h, _), &o)| *h == t.position && o == seat)
                        })
                        .map(|t| t.position)
                } else {
                    None
                };
                let ready = state
                    .planet_owners
                    .iter()
                    .filter(|((_, p), &o)| {
                        o == seat && state.production.exhausted.contains(&(seat, p.clone()))
                    })
                    .take(2)
                    .map(|((_, p), _)| p.clone())
                    .collect();
                candidates.push(Choice::Diplomacy { system, ready });
            }
            3 => candidates.push(Choice::Politics {
                speaker: s.primary.then_some(
                    (0..game.players.len())
                        .find(|&p| p != game.speaker)
                        .unwrap(),
                ),
            }),
            4 => {
                for ((h, p), &owner) in &state.planet_owners {
                    if owner == seat {
                        for kind in [Kind::SpaceDock, Kind::Pds] {
                            candidates.push(Choice::Construction {
                                placements: vec![(kind, *h, p.clone())],
                            });
                        }
                    }
                }
                candidates.push(Choice::Construction { placements: vec![] });
            }
            5 => candidates.push(Choice::Trade {
                free: if s.primary {
                    (0..game.players.len()).filter(|&p| p != seat).collect()
                } else {
                    vec![]
                },
            }),
            6 if s.primary => {
                let remove = state
                    .tokens
                    .iter()
                    .find(|(_, t)| t.contains(&seat))
                    .map(|(h, _)| *h);
                candidates.push(Choice::Warfare {
                    remove,
                    allocation: Allocation {
                        tactical: u8::from(remove.is_some()),
                        ..Default::default()
                    },
                });
            }
            6 => {
                for tile in board
                    .tiles()
                    .filter(|t| t.faction.as_ref() == Some(&game.players[seat].faction))
                {
                    for ((h, p), &o) in &state.planet_owners {
                        if *h == tile.position && o == seat {
                            let mut preview = state.clone();
                            preview.active = Some((seat, *h));
                            if let Some((order, _)) = economy::plan(
                                &preview,
                                seat,
                                *h,
                                p,
                                true,
                                self.biases(game, &preview, seat),
                            ) {
                                candidates.push(Choice::WarfareProduction { system: *h, order });
                            }
                        }
                    }
                }
            }
            7 if game.players[seat].faction == "nekro" => {
                let limit = if s.primary { 6 } else { 3 };
                let n = game.reinforcements(state, seat).min(limit) as u8;
                if n > 0 || s.primary {
                    candidates.push(Choice::Propagation {
                        allocation: Allocation {
                            tactical: n,
                            ..Default::default()
                        },
                    });
                }
            }
            7 => {
                let cost = if s.primary
                    || game.players[seat].faction == "jolnar"
                    || game.agenda.owned_by("minister_sciences", seat)
                {
                    0
                } else {
                    4
                };
                let bias = self.biases(game, state, seat);
                let mut technologies: Vec<_> = state
                    .technology
                    .catalog
                    .cards
                    .keys()
                    .filter(|alias| state.technology.available(seat, alias))
                    .map(|alias| (style::technology_value(state, seat, alias, bias), alias))
                    .collect();
                technologies.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(b.1)));
                for (_, alias) in technologies {
                    candidates.push(Choice::Technology {
                        research: vec![ResearchOrder {
                            technology: alias.into(),
                            specialties: vec![],
                            aida: false,
                            tears: None,
                            payment: payment(state, seat, cost, false, &BTreeSet::new()),
                        }],
                    });
                }
                candidates.push(Choice::Technology { research: vec![] });
            }
            8 => {
                if s.primary {
                    for card in &game.public {
                        if let Some((cost, count)) =
                            game.public_objective_cost(&card.alias, state, board, seat)
                        {
                            let mut payment =
                                score_payment(state, seat, cost, game.players[seat].strategic);
                            payment.discard = game.players[seat]
                                .actions
                                .iter()
                                .take(count)
                                .map(|c| c.alias.clone())
                                .collect();
                            candidates.push(Choice::Imperial {
                                public: Some(card.alias.clone()),
                                payment,
                            });
                        }
                    }
                }
                candidates.push(Choice::Imperial {
                    public: None,
                    payment: ScorePayment::default(),
                });
            }
            _ => return Err("Unknown strategy"),
        }
        let mut last_error = None;
        for choice in candidates {
            match game.resolve(state, choice, board) {
                Ok(()) => return Ok(()),
                Err(error) => last_error = Some(error),
            }
        }
        if !s.primary {
            return game.decline();
        }
        Err(last_error.unwrap_or("No legal primary strategy choice"))
    }

    fn expand(
        &self,
        game: &mut Game,
        state: &mut TacticalState,
        board: &Board,
        seat: Seat,
    ) -> Result<bool, &'static str> {
        let abilities = state.technology.movement(seat);
        let mut targets: Vec<Hex> = state
            .planets
            .iter()
            .filter(|(h, planets)| {
                planets
                    .iter()
                    .any(|p| !state.planet_owners.contains_key(&(**h, p.clone())))
                    && !state
                        .units
                        .values()
                        .any(|u| u.owner != seat && u.location == Location::Space(**h))
            })
            .map(|(&h, _)| h)
            .collect();
        let bias = self.biases(game, state, seat);
        let target_value = |h: Hex| {
            let value = state.planets[&h]
                .iter()
                .filter(|p| {
                    !state.planet_owners.contains_key(&(h, (*p).clone()))
                        && !state
                            .planet_info
                            .get(&(h, (*p).clone()))
                            .is_some_and(|i| i.blocked)
                })
                .map(|p| expansion_value(game, state, seat, h, p, bias))
                .sum::<f64>();
            let threats = state.units.values().filter(|u| u.owner != seat && u.kind.is_ship()
                && matches!(u.location, Location::Space(n) if state.geometrically_adjacent(h, n))).count();
            value - (threats as f64 * 0.6).min(4.0)
        };
        targets.sort_by(|a, b| {
            target_value(*b)
                .total_cmp(&target_value(*a))
                .then_with(|| a.cmp(b))
        });
        'targets: for target in targets {
            for ship in state
                .units
                .values()
                .filter(|u| u.owner == seat && u.kind.is_ship() && u.capacity > 0)
            {
                let Some(path) = state.route(board, ship.id, target, &abilities, false) else {
                    continue;
                };
                let occupied: u16 = state
                    .units
                    .values()
                    .filter(|u| u.location == (Location::Cargo { carrier: ship.id }))
                    .map(|u| u16::from(u.capacity_used))
                    .sum();
                let mut capacity = u16::from(ship.capacity).saturating_sub(occupied);
                let mut cargo: Vec<_> = state.units.values().filter(|u| u.owner == seat &&
                    matches!(u.kind, Kind::Infantry | Kind::Mech) &&
                    matches!(u.location, Location::Cargo { carrier } if carrier == ship.id)).map(|u| u.id).collect();
                for u in state
                    .units
                    .values()
                    .filter(|u| u.owner == seat && matches!(u.kind, Kind::Infantry | Kind::Mech))
                {
                    if let Location::Planet { system, .. } = u.location {
                        if capacity >= u16::from(u.capacity_used)
                            && path.contains(&system)
                            && !state.tokens.get(&system).is_some_and(|t| t.contains(&seat))
                        {
                            cargo.push(u.id);
                            capacity = capacity.saturating_sub(u16::from(u.capacity_used));
                        }
                    }
                }
                if cargo.is_empty() {
                    continue;
                }
                let mut next = state.clone();
                let mut next_game = game.clone();
                let Ok(mut activation) = activate_system(&mut next_game, &mut next, board, target)
                else {
                    continue;
                };
                // Speculative movement cannot proceed through another player's decision.
                if next_game.resolutions.iter().any(|choice| {
                    matches!(
                        choice,
                        ResolutionChoice::Counterstroke { .. }
                            | ResolutionChoice::DecoyOperation { .. }
                    )
                }) {
                    continue;
                }
                while let Some(ResolutionChoice::ArborecCommander { seat, .. }) =
                    next_game.pending_resolution()
                {
                    let seat = *seat;
                    next_game.resolve_choice(
                        &mut next,
                        board,
                        seat,
                        ResolutionDecision::Decline,
                    )?;
                }
                // The baseline bot avoids entering systems with foreign units.
                if (0..next_game.players.len())
                    .any(|other| other != seat && next.has_units_in(other, target))
                {
                    continue;
                }
                let pickup: Vec<_> = cargo
                    .iter()
                    .copied()
                    .filter(|id| next.units[id].location != (Location::Cargo { carrier: ship.id }))
                    .collect();
                if next_game
                    .move_tactical_ship(
                        &mut next,
                        board,
                        &mut activation,
                        ship.id,
                        &pickup,
                        &abilities,
                        false,
                    )
                    .is_err()
                {
                    continue;
                }
                if next.fleet_violation().is_some() {
                    continue;
                }
                if next_game.check_movement_capacity(&next, seat) {
                    while let Some(ResolutionChoice::RemoveExcessCargo { seat, .. }) =
                        next_game.pending_resolution()
                    {
                        let seat = *seat;
                        let id = next
                            .capacity_violation(seat)
                            .and_then(|(_, ids)| ids.into_iter().next())
                            .ok_or("No excess cargo")?;
                        next_game.resolve_choice(
                            &mut next,
                            board,
                            seat,
                            ResolutionDecision::Unit(id),
                        )?;
                    }
                }
                if let Some(window) =
                    FireWindow::offense(&next, board, target, seat, next_game.players.len())
                {
                    if resolve_cannon(&mut next_game, &mut next, window).is_err() {
                        continue;
                    }
                }
                let mut planets: Vec<_> = next.planets[&target]
                    .iter()
                    .filter(|p| {
                        !next.planet_owners.contains_key(&(target, (*p).clone()))
                            && !next
                                .planet_info
                                .get(&(target, (*p).clone()))
                                .is_some_and(|i| i.blocked)
                    })
                    .cloned()
                    .collect();
                planets.sort_by(|a, b| {
                    expansion_value(&next_game, &next, seat, target, b, bias)
                        .total_cmp(&expansion_value(&next_game, &next, seat, target, a, bias))
                        .then_with(|| a.cmp(b))
                });
                for (planet, unit) in planets.iter().zip(cargo.iter()) {
                    let landed = match next_game.land(&mut next, &activation, planet, &[*unit]) {
                        Ok(true) => true,
                        Ok(false) => {
                            if let Some(landing) = next_game.keleres_landing.clone() {
                                let mut trial = next.clone();
                                let mut payments = Vec::new();
                                for _ in 0..landing.cost {
                                    let pay = payment(&trial, seat, 1, true, &BTreeSet::new());
                                    for p in &pay.planets {
                                        trial.production.exhausted.insert((seat, p.clone()));
                                    }
                                    if let Some(goods) = trial.production.trade_goods.get_mut(&seat)
                                    {
                                        *goods = goods.saturating_sub(pay.goods);
                                    }
                                    payments.push(pay);
                                }
                                if next_game
                                    .resolve_keleres_landing(&mut next, Some(&payments))
                                    .is_err()
                                {
                                    next_game.resolve_keleres_landing(&mut next, None)?;
                                    continue;
                                }
                                if next_game.invasion_landing.is_some() {
                                    continue 'targets;
                                }
                                if next_game.custodians.is_none() {
                                    next_game.take_custodians_landing();
                                    if let Some(window) =
                                        FireWindow::defense(&next, target, planet, seat)
                                    {
                                        resolve_cannon(&mut next_game, &mut next, window)?;
                                    }
                                    claim_for_bot(
                                        &mut next_game,
                                        &mut next,
                                        board,
                                        &activation,
                                        planet,
                                    )?;
                                    continue;
                                }
                            }
                            let pay = payment(
                                &next,
                                seat,
                                next_game.custodians_cost(seat),
                                true,
                                &BTreeSet::new(),
                            );
                            if next_game.resolve_custodians(&mut next, Some(&pay)).is_ok() {
                                next_game.take_custodians_landing();
                                true
                            } else {
                                next_game.resolve_custodians(&mut next, None)?;
                                false
                            }
                        }
                        Err(_) => false,
                    };
                    if next_game.invasion_landing.is_some() {
                        continue 'targets;
                    }
                    if landed {
                        if let Some(window) = FireWindow::defense(&next, target, planet, seat) {
                            resolve_cannon(&mut next_game, &mut next, window)?;
                        }
                        claim_for_bot(&mut next_game, &mut next, board, &activation, planet)?;
                    }
                }
                if next_game.finish_tactical(&mut next, activation).is_ok() {
                    *state = next;
                    *game = next_game;
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
}
