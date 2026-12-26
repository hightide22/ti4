//! Strategy-card offers and atomic resolution.
use super::*;

impl Game {
    fn next_actor(&mut self) {
        if self.winner.is_some() {
            self.strategy = None;
            return;
        }
        let Some(s) = self.strategy.as_mut() else {
            return;
        };
        if s.remaining.is_empty() {
            let crisis = s.crisis.is_some();
            self.strategy = None;
            if crisis {
                self.resolutions
                    .push_back(crate::resolution::ResolutionChoice::CrisisComplete {
                        seat: self.speaker,
                    });
            }
        } else {
            s.actor = s.remaining.remove(0);
            s.primary = false;
        }
    }

    pub fn decline(&mut self) -> Result<(), &'static str> {
        if self.has_pending_discards()
            || self.pending_resolution().is_some()
            || self.pending_peace_accords.is_some()
            || self.pending_pillage().is_some()
            || self.pending_trade_agreement().is_some()
            || self.pending_research_agreement().is_some()
        {
            return Err("Resolve card discards first");
        }
        if self.strategy.as_ref().is_none_or(|s| s.primary) {
            return Err("No secondary offer");
        }
        self.next_actor();
        Ok(())
    }

    /// Resolve one primary or secondary. All changes are committed atomically.
    pub fn resolve(
        &mut self,
        state: &mut TacticalState,
        choice: Choice,
        board: &Board,
    ) -> Result<(), &'static str> {
        if state.fleet_violation().is_some() {
            return Err("Return excess fleet ships first");
        }
        if self.has_pending_discards()
            || self.pending_resolution().is_some()
            || self.pending_peace_accords.is_some()
            || self.pending_trade_agreement().is_some()
            || self.pending_research_agreement().is_some()
            || self.pending_pillage().is_some()
        {
            return Err("Resolve card discards first");
        }
        let mut next_game = self.clone();
        let mut next_state = state.clone();
        next_game.refresh_commanders(&next_state);
        next_game.resolve_inner(&mut next_state, choice, board)?;
        next_game.refresh_commanders(&next_state);
        next_game.collect_pillage(&mut next_state);
        *self = next_game;
        *state = next_state;
        Ok(())
    }

    fn resolve_inner(
        &mut self,
        state: &mut TacticalState,
        choice: Choice,
        board: &Board,
    ) -> Result<(), &'static str> {
        let s = self.strategy.clone().ok_or("No strategy is resolving")?;
        let seat = s.actor;
        let free = s.crisis.is_some()
            || s.card == 1
            || (s.card == 5
                && (self.players[seat].faction == "hacan" || s.free_trade.contains(&seat)));
        // Construction and Warfare spend their token at placement/production.
        if !s.primary && !free && !matches!(s.card, 4 | 6) {
            if !self.can_spend_strategy_token(state, seat) {
                return Err("No strategy token");
            }
            self.spend_strategy_token(state, seat)?;
        }
        match (s.card, choice) {
            (
                1,
                Choice::Leadership {
                    extra,
                    payment,
                    allocation,
                },
            ) => {
                let base = if s.primary {
                    self.reinforcements(state, seat).min(3)
                } else {
                    0
                };
                if base + u16::from(extra) > self.reinforcements(state, seat)
                    || allocation.total() != base + u16::from(extra)
                {
                    return Err("Invalid token allocation");
                }
                self.pay(state, seat, &payment, u16::from(extra) * 3, true)?;
                self.allocate(state, seat, allocation)?;
            }
            (2, Choice::Diplomacy { system, ready }) => {
                if ready.len() > 2 || ready.iter().collect::<BTreeSet<_>>().len() != ready.len() {
                    return Err("Choose up to two different planets");
                }
                if s.primary && system.is_some() {
                    let h = system.ok_or("Choose a system")?;
                    if board.get(h).is_none_or(|t| t.id == "18")
                        || !state
                            .planet_owners
                            .iter()
                            .any(|((p, _), &o)| *p == h && o == seat)
                    {
                        return Err("Invalid diplomacy system");
                    }
                    for other in 0..self.players.len() {
                        if other != seat
                            && !state.tokens.get(&h).is_some_and(|t| t.contains(&other))
                            && self.reinforcements(state, other) > 0
                        {
                            state.tokens.entry(h).or_default().insert(other);
                        }
                    }
                } else if !s.primary && system.is_some() {
                    return Err("Secondary cannot select a system");
                }
                for planet in ready {
                    if !state
                        .planet_owners
                        .iter()
                        .any(|((_, p), &o)| o == seat && p == &planet)
                    {
                        return Err("Planet not controlled");
                    }
                    state.production.exhausted.remove(&(seat, planet));
                }
                if self.players[seat].faction == "xxcha"
                    && self.can_use_faction_ability(seat)
                    && !self.peace_accords_targets(state, board, seat).is_empty()
                {
                    self.pending_peace_accords = Some(seat);
                }
            }
            (3, Choice::Politics { speaker }) => {
                if s.primary {
                    let next = speaker.ok_or("Choose the next Speaker")?;
                    if next >= self.players.len() || next == self.speaker {
                        return Err("Invalid Speaker");
                    }
                    self.speaker = next;
                } else if speaker.is_some() {
                    return Err("Secondary cannot choose Speaker");
                }
                self.draw_actions(seat, 2);
            }
            (4, Choice::Construction { placements }) => {
                if placements.len() > if s.primary { 2 } else { 1 } {
                    return Err("Invalid number of structures");
                }
                if placements.len() == 2 && placements[1].0 != Kind::Pds {
                    return Err("Second structure must be a PDS");
                }
                if !s.primary && s.crisis.is_none() && !self.can_spend_strategy_token(state, seat) {
                    return Err("No strategy token");
                }
                let mut placed_dock = None;
                for (kind, h, planet) in placements {
                    if !matches!(kind, Kind::Pds | Kind::SpaceDock)
                        || state.planet_owners.get(&(h, planet.clone())) != Some(&seat)
                        || state
                            .planet_info
                            .get(&(h, planet.clone()))
                            .is_some_and(|p| p.blocked)
                    {
                        return Err("Invalid structure location");
                    }
                    let limit = if kind == Kind::Pds { 6 } else { 3 };
                    if state
                        .units
                        .values()
                        .filter(|u| u.owner == seat && u.kind == kind)
                        .count()
                        >= limit
                    {
                        return Err("Structure supply exceeded");
                    }
                    let p = state
                        .production
                        .profiles
                        .get(&(seat, kind))
                        .ok_or("Missing structure profile")?;
                    let location =
                        if kind == Kind::SpaceDock && self.players[seat].faction == "saar" {
                            Location::Space(h)
                        } else {
                            Location::Planet {
                                system: h,
                                planet: planet.clone(),
                            }
                        };
                    let existing = state
                        .units
                        .values()
                        .filter(|u| u.owner == seat && u.kind == kind && u.location == location)
                        .count();
                    if (kind == Kind::Pds && !state.unlimited_pds && existing >= 2)
                        || (kind == Kind::SpaceDock && existing >= 1)
                    {
                        return Err("Structure already present");
                    }
                    let id = state
                        .units
                        .keys()
                        .next_back()
                        .copied()
                        .unwrap_or(0)
                        .checked_add(1)
                        .ok_or("Unit IDs exhausted")?;
                    state.units.insert(
                        id,
                        Unit {
                            id,
                            owner: seat,
                            kind,
                            location,
                            move_value: p.move_value,
                            capacity: p.capacity,
                            capacity_used: p.capacity_used,
                            combat_hits_on: p.combat_hits_on,
                            combat_dice: p.combat_dice,
                            sustain: p.sustain,
                            damaged: false,
                        },
                    );
                    if kind == Kind::SpaceDock {
                        placed_dock = Some(h);
                    }
                    if !s.primary {
                        if s.crisis.is_some() {
                            self.place_crisis_token(state, seat, h)?;
                        } else {
                            self.spend_strategy_token(state, seat)?;
                            state.tokens.entry(h).or_default().insert(seat);
                        }
                    }
                }
                if let Some(system) = placed_dock {
                    self.queue_industry(state, seat, system);
                }
            }
            (5, Choice::Trade { free: selected }) => {
                if s.primary {
                    if selected
                        .iter()
                        .any(|&p| p >= self.players.len() || p == seat)
                    {
                        return Err("Invalid trade recipient");
                    }
                    self.strategy.as_mut().unwrap().free_trade = selected.into_iter().collect();
                    state.production.gain_trade_goods(seat, 3);
                } else if !selected.is_empty() {
                    return Err("Only primary selects trade recipients");
                }
                self.players[seat].commodities = self.players[seat].commodity_limit;
                self.queue_trade_agreement(seat);
                if self.agenda.owned_by("minister_commerce", seat) {
                    let neighbors = (0..self.players.len())
                        .filter(|&other| self.are_neighbors(state, board, seat, other))
                        .count();
                    state.production.gain_trade_goods(seat, neighbors as u16);
                }
            }
            (6, Choice::Warfare { remove, allocation }) if s.primary => {
                if remove.is_none()
                    && !state.tokens.values().any(|t| t.contains(&seat))
                    && allocation.total() == 0
                {
                    self.next_actor();
                    return Ok(());
                }
                let h = remove.ok_or("Choose a command token")?;
                if !state.tokens.get(&h).is_some_and(|t| t.contains(&seat))
                    || allocation.total() != 1
                {
                    return Err("Invalid command token");
                }
                state.tokens.get_mut(&h).unwrap().remove(&seat);
                self.allocate(state, seat, allocation)?;
            }
            (6, Choice::WarfareProduction { system, order }) if !s.primary => {
                if s.crisis.is_none() && !self.can_spend_strategy_token(state, seat) {
                    return Err("No strategy token");
                }
                if self.players[seat].faction == "arborec" {
                    let count: u16 = order.units.values().map(|&n| u16::from(n)).sum();
                    let mut dock_capacity = 0u16;
                    for unit in state
                        .units
                        .values()
                        .filter(|u| u.owner == seat && u.kind == Kind::SpaceDock)
                    {
                        if let Location::Planet {
                            system: h,
                            ref planet,
                        } = unit.location
                        {
                            if h == system {
                                if let Some(production) = state
                                    .production
                                    .profiles
                                    .get(&(seat, Kind::SpaceDock))
                                    .and_then(|p| p.production)
                                {
                                    let value = match production {
                                        crate::production::Production::Fixed(n) => n,
                                        crate::production::Production::PlanetPlus(n) => state
                                            .production
                                            .resources
                                            .get(&(h, planet.clone()))
                                            .copied()
                                            .unwrap_or(0)
                                            .saturating_add(n),
                                    };
                                    dock_capacity = dock_capacity.saturating_add(value);
                                }
                            }
                        }
                    }
                    if order.units.get(&Kind::Infantry).copied().unwrap_or(0) > 0
                        || count > dock_capacity
                    {
                        return Err("Warfare secondary uses only space dock production");
                    }
                }
                let home = board.tiles().any(|t| {
                    t.position == system
                        && t.faction.as_deref() == Some(&self.players[seat].faction)
                });
                if !home || !state.units.values().any(|u| {
                    u.owner == seat
                        && u.kind == Kind::SpaceDock
                        && matches!(u.location, Location::Planet { system: h, .. } if h == system)
                }) {
                    return Err("No home dock");
                }
                if state.active.is_some() {
                    return Err("Another activation is active");
                }
                state.active = Some((seat, system));
                let units = self.produce_order(state, seat, system, &order)?;
                self.resolve_prophecy_production(state, seat, &order)?;
                state.active = None;
                self.record_production(state, seat, system, &units, true);
                if s.crisis.is_none() {
                    self.spend_strategy_token(state, seat)?;
                }
            }
            (7, Choice::Technology { research }) => {
                let max = if s.primary || self.players[seat].faction == "jolnar" {
                    2
                } else {
                    1
                };
                if research.len() > max || self.players[seat].faction == "nekro" {
                    return Err("Invalid research count");
                }
                for (i, r) in research.into_iter().enumerate() {
                    let cost = if self.agenda.owned_by("minister_sciences", seat) {
                        0
                    } else if !s.primary && i == 0 && self.players[seat].faction != "jolnar" {
                        4
                    } else if i == 1 {
                        6
                    } else {
                        0
                    };
                    self.pay(state, seat, &r.payment, cost, false)?;
                    if let Some(choice) = r.tears {
                        self.request_prophets_tears(seat, Some(choice))?;
                    }
                    self.research_technology(state, seat, &r.technology, &r.specialties, r.aida)?;
                }
            }
            (7, Choice::Propagation { allocation }) if self.players[seat].faction == "nekro" => {
                let n = allocation.total();
                let limit = if s.primary { 6 } else { 3 };
                let available = self.reinforcements(state, seat);
                if (n == 0 && !s.primary)
                    || n > limit
                    || (n % 3 != 0 && n != available)
                    || n > available
                {
                    return Err("Invalid Propagation allocation");
                }
                self.allocate(state, seat, allocation)?;
            }
            (8, Choice::Imperial { public, payment }) if s.primary => {
                if let Some(alias) = public {
                    self.score_public_inner(state, board, seat, &alias, &payment)?;
                } else if !payment.resources.planets.is_empty()
                    || !payment.influence.planets.is_empty()
                    || !payment.discard.is_empty()
                    || payment.resources.goods != 0
                    || payment.resources.xander != 0
                    || payment.influence.goods != 0
                    || payment.influence.xander != 0
                    || payment.goods != 0
                    || payment.xander != 0
                    || payment.tactical != 0
                    || payment.strategic != 0
                {
                    return Err("No objective selected");
                }
                if board.tiles().any(|t| {
                    t.id == "18"
                        && state
                            .planet_owners
                            .iter()
                            .any(|((h, _), &o)| *h == t.position && o == seat)
                }) {
                    self.players[seat].points += 1;
                    for owner in 0..self.players.len() {
                        if owner != seat
                            && state.technology.has(owner, "iihq")
                            && !state
                                .production
                                .exhausted
                                .contains(&(owner, "custodia_ability".into()))
                        {
                            self.resolutions.push_back(
                                crate::resolution::ResolutionChoice::CustodiaVigilia {
                                    seat: owner,
                                },
                            );
                        }
                    }
                    if self.players[seat].points >= 10 {
                        self.winner = Some(seat);
                    }
                } else {
                    self.draw_secret(seat);
                }
            }
            (
                8,
                Choice::Imperial {
                    public: None,
                    payment,
                },
            ) if !s.primary => {
                if !payment.resources.planets.is_empty()
                    || !payment.influence.planets.is_empty()
                    || !payment.discard.is_empty()
                    || payment.resources.goods != 0
                    || payment.resources.xander != 0
                    || payment.influence.goods != 0
                    || payment.influence.xander != 0
                    || payment.goods != 0
                    || payment.xander != 0
                    || payment.tactical != 0
                    || payment.strategic != 0
                {
                    return Err("No objective selected");
                }
                self.draw_secret(seat);
            }
            _ => return Err("Choice does not match the strategy card"),
        }
        self.next_actor();
        Ok(())
    }
}
