//! Transactions during the action phase. Commodities received from another
//! player become trade goods. Both sides are validated before anything moves.
use crate::{
    board::Board,
    game::{Game, TradeOffer},
    hex::Hex,
    tactical::{Location, Seat, TacticalState},
    turns::Phase,
};
use std::collections::BTreeSet;

fn occupied(state: &TacticalState, seat: Seat) -> BTreeSet<Hex> {
    let mut systems: BTreeSet<_> = state
        .planet_owners
        .iter()
        .filter(|(_, &owner)| owner == seat)
        .map(|((h, _), _)| *h)
        .collect();
    for unit in state.units.values().filter(|u| u.owner == seat) {
        match &unit.location {
            Location::Space(h) | Location::Planet { system: h, .. } => {
                systems.insert(*h);
            }
            Location::Cargo { carrier } => {
                if let Some(carrier) = state.units.get(carrier) {
                    if let Location::Space(h) | Location::Planet { system: h, .. } =
                        carrier.location
                    {
                        systems.insert(h);
                    }
                }
            }
        }
    }
    systems
}

impl Game {
    pub fn can_trade(&self, state: &TacticalState, board: &Board, partner: Seat) -> bool {
        self.can_trade_as(state, board, self.turns.active(), partner)
    }

    pub fn can_trade_as(
        &self,
        state: &TacticalState,
        _board: &Board,
        active: Seat,
        partner: Seat,
    ) -> bool {
        if active >= self.players.len()
            || self.pending_peace_accords().is_some()
            || self.pending_resolution().is_some()
            || self.pending_trade_agreement().is_some()
            || self.pending_research_agreement().is_some()
            || self.pending_turn_note().is_some()
            || self.pending_pillage().is_some()
            || self.has_pending_discards()
            || self.winner.is_some()
            || self.strategy.is_some()
            || state.active.is_some()
            || self.custodians.is_some()
            || !self.exploration.pending.is_empty()
            || !self.exploration.trait_choices.is_empty()
            || partner == active
            || partner >= self.players.len()
        {
            return false;
        }
        match self.turns.phase() {
            Phase::Action
                if active == self.turns.active() && !self.traded_with.contains(&partner) => {}
            Phase::Agenda => {
                let Some(session) = self.agenda.session.as_ref() else {
                    return false;
                };
                let pair = (active.min(partner), active.max(partner));
                if session.number == 0
                    || !session.tied.is_empty()
                    || session.pending_outcome.is_some()
                    || session.transactions.contains(&pair)
                    || self.agenda.current(self.speaker).is_none()
                    || self.pending_quash().is_some()
                    || self.pending_keleres_rider().is_some()
                    || self.pending_odlynn().is_some()
                    || self.pending_committee().is_some()
                    || self.pending_action_rider().is_some()
                    || self.pending_galactic_threat().is_some()
                    || self.pending_political_secret().is_some()
                {
                    return false;
                }
                return true;
            }
            _ => return false,
        }
        let a = &self.players[active].faction;
        let b = &self.players[partner].faction;
        if a == "hacan"
            || b == "hacan"
            || self.has_trade_convoys(active)
            || self.has_trade_convoys(partner)
        {
            return true;
        }
        self.neighbors_at(state, active, partner)
    }

    pub fn are_neighbors(&self, state: &TacticalState, _board: &Board, a: Seat, b: Seat) -> bool {
        self.neighbors_at(state, a, b)
    }

    pub(crate) fn neighbors_at(&self, state: &TacticalState, a: Seat, b: Seat) -> bool {
        if a == b || a >= self.players.len() || b >= self.players.len() {
            return false;
        }
        let first = occupied(state, a);
        let second = occupied(state, b);
        let a_keleres = self.players[a].faction.starts_with("keleres");
        let b_keleres = self.players[b].faction.starts_with("keleres");
        if a_keleres || b_keleres {
            if let Some(mecatol) = state
                .planets
                .iter()
                .find_map(|(&h, planets)| planets.contains("mr").then_some(h))
            {
                let near_mecatol = |systems: &BTreeSet<Hex>| {
                    systems.iter().any(|&h| {
                        h == mecatol
                            || h.neighbors().contains(&mecatol)
                            || match (state.terrain.get(&h), state.terrain.get(&mecatol)) {
                                (Some(x), Some(y)) => {
                                    state.wormholes_connected(&x.wormholes, &y.wormholes)
                                }
                                _ => false,
                            }
                    })
                };
                if (a_keleres && near_mecatol(&second)) || (b_keleres && near_mecatol(&first)) {
                    return true;
                }
            }
        }
        let a = &self.players[a].faction;
        let b = &self.players[b].faction;
        let ghost = a == "ghost" || b == "ghost";
        first.iter().any(|h| {
            second.iter().any(|other| {
                if h == other || h.neighbors().contains(other) {
                    return true;
                }
                let holes = state.terrain.get(h).map(|t| &t.wormholes);
                let others = state.terrain.get(other).map(|t| &t.wormholes);
                match (holes, others) {
                    (Some(x), Some(y)) => {
                        !x.is_disjoint(y)
                            || ((state.wormhole_reconstruction || state.effects.lost_star_chart)
                                && (x.contains("ALPHA") || x.contains("BETA"))
                                && (y.contains("ALPHA") || y.contains("BETA")))
                            || (ghost
                                && (x.contains("ALPHA") || x.contains("BETA"))
                                && (y.contains("ALPHA") || y.contains("BETA")))
                    }
                    _ => false,
                }
            })
        })
    }

    /// Consume gain events after a rules operation has completed.
    pub(crate) fn collect_pillage(&mut self, state: &mut TacticalState) {
        let events = std::mem::take(&mut state.production.trade_good_events);
        for victim in events {
            if state
                .production
                .trade_goods
                .get(&victim)
                .copied()
                .unwrap_or(0)
                < 3
            {
                continue;
            }
            for mentak in 0..self.players.len() {
                if self.players[mentak].faction == "mentak"
                    && self.neighbors_at(state, mentak, victim)
                    && !self.pillage_protected(mentak, victim)
                {
                    self.pending_pillage.push((mentak, victim));
                }
            }
        }
    }

    pub fn pending_pillage(&self) -> Option<(Seat, Seat)> {
        if matches!(
            self.pending_resolution(),
            Some(crate::resolution::ResolutionChoice::MentakAgent { .. })
        ) {
            return None;
        }
        self.pending_pillage.first().copied()
    }

    /// Choose a trade good, a commodity, or decline the Pillage window.
    pub fn resolve_pillage(
        &mut self,
        state: &mut TacticalState,
        mentak: Seat,
        victim: Seat,
        choice: Option<bool>,
    ) -> Result<(), &'static str> {
        if self.pending_pillage() != Some((mentak, victim)) {
            return Err("No matching Pillage window");
        }
        if let Some(commodity) = choice {
            if state
                .production
                .trade_goods
                .get(&victim)
                .copied()
                .unwrap_or(0)
                < 3
                || self.pillage_protected(mentak, victim)
            {
                return Err("Pillage unavailable");
            }
            if commodity {
                if self.players[victim].commodities == 0 {
                    return Err("No commodity to take");
                }
                self.players[victim].commodities -= 1;
            } else {
                *state.production.trade_goods.get_mut(&victim).unwrap() -= 1;
            }
            *state.production.trade_goods.entry(mentak).or_default() += 1;
        }
        self.pending_pillage.remove(0);
        self.pending_pillage
            .retain(|&(_, v)| state.production.trade_goods.get(&v).copied().unwrap_or(0) >= 3);
        if choice.is_some() && !self.exhausted_agents.contains(&mentak) {
            self.resolutions
                .push_front(crate::resolution::ResolutionChoice::MentakAgent {
                    seat: mentak,
                    victim,
                });
        }
        Ok(())
    }

    pub fn trade(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        offer: TradeOffer,
    ) -> Result<(), &'static str> {
        let a = offer.initiator.unwrap_or_else(|| self.turns.active());
        if !self.can_trade_as(state, board, a, offer.partner) {
            return Err("Partner is unavailable");
        }
        let b = offer.partner;
        let pa = &self.players[a];
        let pb = &self.players[b];
        let cards = !offer.give_cards.is_empty() || !offer.take_cards.is_empty();
        if cards && pa.faction != "hacan" && pb.faction != "hacan" {
            return Err("Hacan is required to trade action cards");
        }
        if offer.give_cards.iter().any(|&i| i >= pa.actions.len())
            || offer.take_cards.iter().any(|&i| i >= pb.actions.len())
        {
            return Err("An action card is unavailable");
        }
        if offer.give_notes.len() > 1 || offer.take_notes.len() > 1 {
            return Err("Each player may exchange at most one promissory note");
        }
        for (indices, holder) in [(&offer.give_notes, a), (&offer.take_notes, b)] {
            if indices.iter().any(|&i| {
                !self
                    .notes
                    .get(i)
                    .is_some_and(|n| n.holder == holder && !n.in_play && n.kind.available())
            }) {
                return Err("A promissory note is unavailable");
            }
        }
        for (indices, holder) in [(&offer.give_fragments, a), (&offer.take_fragments, b)] {
            let count = self.exploration.fragments.get(&holder).map_or(0, Vec::len);
            if indices.iter().any(|&i| i >= count) {
                return Err("A relic fragment is unavailable");
            }
        }
        let ga = *state.production.trade_goods.get(&a).unwrap_or(&0);
        let gb = *state.production.trade_goods.get(&b).unwrap_or(&0);
        if ga < offer.give_goods
            || gb < offer.take_goods
            || pa.commodities < offer.give_commodities
            || pb.commodities < offer.take_commodities
        {
            return Err("Offer exceeds available items");
        }
        if !cards
            && offer.give_notes.is_empty()
            && offer.take_notes.is_empty()
            && offer.give_fragments.is_empty()
            && offer.take_fragments.is_empty()
            && offer.give_goods == 0
            && offer.take_goods == 0
            && offer.give_commodities == 0
            && offer.take_commodities == 0
        {
            return Err("Empty transaction");
        }
        let new_a = (ga - offer.give_goods)
            .checked_add(offer.take_goods)
            .and_then(|n| n.checked_add(u16::from(offer.take_commodities)))
            .ok_or("Trade goods overflow")?;
        let new_b = (gb - offer.take_goods)
            .checked_add(offer.give_goods)
            .and_then(|n| n.checked_add(u16::from(offer.give_commodities)))
            .ok_or("Trade goods overflow")?;
        self.refresh_commanders(state);
        let mut received_a = Vec::new();
        let mut received_b = Vec::new();
        for (i, card) in std::mem::take(&mut self.players[a].actions)
            .into_iter()
            .enumerate()
        {
            if offer.give_cards.contains(&i) {
                received_b.push(card);
            } else {
                self.players[a].actions.push(card);
            }
        }
        for (i, card) in std::mem::take(&mut self.players[b].actions)
            .into_iter()
            .enumerate()
        {
            if offer.take_cards.contains(&i) {
                received_a.push(card);
            } else {
                self.players[b].actions.push(card);
            }
        }
        self.players[a].actions.extend(received_a);
        self.players[b].actions.extend(received_b);
        let mut fragments_a = Vec::new();
        let mut fragments_b = Vec::new();
        for (holder, selected, received) in [
            (a, &offer.give_fragments, &mut fragments_b),
            (b, &offer.take_fragments, &mut fragments_a),
        ] {
            if let Some(cards) = self.exploration.fragments.get_mut(&holder) {
                let mut kept = Vec::new();
                for (i, card) in std::mem::take(cards).into_iter().enumerate() {
                    if selected.contains(&i) {
                        received.push(card);
                    } else {
                        kept.push(card);
                    }
                }
                *cards = kept;
            }
        }
        self.exploration
            .fragments
            .entry(a)
            .or_default()
            .extend(fragments_a);
        self.exploration
            .fragments
            .entry(b)
            .or_default()
            .extend(fragments_b);
        self.queue_action_limit(a);
        self.queue_action_limit(b);
        for &index in &offer.give_notes {
            self.receive_note(index, b);
        }
        for &index in &offer.take_notes {
            self.receive_note(index, a);
        }
        self.players[a].commodities -= offer.give_commodities;
        self.players[b].commodities -= offer.take_commodities;
        state.production.trade_goods.insert(a, new_a);
        state.production.trade_goods.insert(b, new_b);
        state.production.trade_good_events.extend([a, b]);
        self.collect_pillage(state);
        self.refresh_commanders(state);
        if self.turns.phase() == &Phase::Agenda {
            if let Some(session) = self.agenda.session.as_mut() {
                session.transactions.insert((a.min(b), a.max(b)));
            }
        } else {
            self.traded_with.insert(b);
        }
        Ok(())
    }
}
