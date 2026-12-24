//! Base combat round resolution. Dice are supplied by the game RNG so replay
//! and undo do not depend on a global random generator.
use crate::{production::Ability, tactical::UnitId};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct Combatant {
    pub hits_on: u8,
    pub dice: u8,
    pub sustain: bool,
    pub damaged: bool,
}

impl Combatant {
    pub fn from_unit(unit: &crate::tactical::Unit) -> Option<Self> {
        if !(1..=10).contains(&unit.combat_hits_on) || unit.combat_dice == 0 {
            return None;
        }
        Some(Self {
            hits_on: unit.combat_hits_on,
            dice: unit.combat_dice,
            sustain: unit.sustain,
            damaged: unit.damaged,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Ongoing,
    Winner(usize),
    MutualDestruction,
}

#[derive(Debug, Clone)]
pub struct Battle {
    sides: [BTreeMap<UnitId, Combatant>; 2],
    participants: Vec<UnitId>,
    pending: [u32; 2],
    round: u32,
    bonus: [i8; 2],
    fighter_bonus: [i8; 2],
    fighters: std::collections::BTreeSet<UnitId>,
    barrage: [Vec<Ability>; 2],
    barrage_pending: bool,
    space: bool,
}

impl Battle {
    pub fn ground(
        state: &crate::tactical::TacticalState,
        target: crate::hex::Hex,
        planet: &str,
        attacker: usize,
    ) -> Result<Option<Self>, &'static str> {
        use crate::tactical::{Kind, Location};
        let mut sides = [BTreeMap::new(), BTreeMap::new()];
        let mut defender = None;
        for unit in state.units.values().filter(|u| matches!(u.kind, Kind::Infantry | Kind::Mech) &&
            matches!(&u.location, Location::Planet { system, planet: p } if *system == target && p == planet)) {
            let side = if unit.owner == attacker { 0 } else {
                if defender.is_some_and(|owner| owner != unit.owner) { return Err("Multiple defending factions"); }
                defender = Some(unit.owner);
                1
            };
            sides[side].insert(unit.id, Combatant::from_unit(unit).ok_or("Missing combat profile")?);
        }
        if sides[0].is_empty() || sides[1].is_empty() {
            return Ok(None);
        }
        Self::new(sides).map(Some)
    }
    pub fn space(
        state: &crate::tactical::TacticalState,
        target: crate::hex::Hex,
        attacker: usize,
    ) -> Result<Option<Self>, &'static str> {
        use crate::tactical::Location;
        let mut sides = [BTreeMap::new(), BTreeMap::new()];
        let mut defender = None;
        for unit in state
            .units
            .values()
            .filter(|u| u.kind.is_ship() && u.location == Location::Space(target))
        {
            let side = if unit.owner == attacker {
                0
            } else {
                if defender.is_some_and(|owner| owner != unit.owner) {
                    return Err("Multiple defending factions");
                }
                defender = Some(unit.owner);
                1
            };
            let combatant = Combatant::from_unit(unit).ok_or("Missing combat profile")?;
            sides[side].insert(unit.id, combatant);
        }
        if sides[0].is_empty() || sides[1].is_empty() {
            return Ok(None);
        }
        let mut battle = Self::new(sides)?;
        battle.space = true;
        battle.fighters = state
            .units
            .values()
            .filter(|u| {
                u.kind == crate::tactical::Kind::Fighter && u.location == Location::Space(target)
            })
            .map(|u| u.id)
            .collect();
        for side in 0..2 {
            for id in battle.sides[side].keys() {
                let unit = &state.units[id];
                if let Some(ability) = state
                    .production
                    .profiles
                    .get(&(unit.owner, unit.kind))
                    .and_then(|p| p.barrage)
                {
                    battle.barrage[side].push(ability);
                }
            }
        }
        battle.barrage_pending = battle.barrage.iter().any(|a| !a.is_empty());
        Ok(Some(battle))
    }

    pub fn dice_count(&self, side: usize) -> usize {
        self.sides
            .get(side)
            .map(|s| s.values().map(|u| usize::from(u.dice)).sum())
            .unwrap_or(0)
    }
    pub fn new(sides: [BTreeMap<UnitId, Combatant>; 2]) -> Result<Self, &'static str> {
        if sides[0].keys().any(|id| sides[1].contains_key(id))
            || sides
                .iter()
                .flat_map(|s| s.values())
                .any(|u| !(1..=10).contains(&u.hits_on) || u.dice == 0)
        {
            return Err("Invalid combatants");
        }
        let participants = sides.iter().flat_map(|side| side.keys().copied()).collect();
        Ok(Self {
            sides,
            participants,
            pending: [0, 0],
            round: 0,
            bonus: [0; 2],
            fighter_bonus: [0; 2],
            fighters: Default::default(),
            barrage: Default::default(),
            barrage_pending: false,
            space: false,
        })
    }

    pub fn card_effect(&mut self, side: usize, name: &str) -> Result<(), &'static str> {
        if side > 1 || self.barrage_pending || self.outcome() != Outcome::Ongoing {
            return Err("Combat card unavailable");
        }
        match name {
            "Morale Boost" if self.pending == [0, 0] => self.bonus[side] += 1,
            "Fighter Prototype" if self.space && self.round == 0 && self.pending == [0, 0] => {
                self.fighter_bonus[side] += 2
            }
            "Emergency Repairs" if self.pending == [0, 0] => {
                for unit in self.sides[side].values_mut() {
                    unit.damaged = false;
                }
            }
            "Shields Holding" if self.space && self.pending[side] > 0 => {
                self.pending[side] = self.pending[side].saturating_sub(2);
            }
            _ => return Err("Card cannot be played in this combat window"),
        }
        Ok(())
    }

    pub fn outcome(&self) -> Outcome {
        if self.pending != [0, 0] {
            return Outcome::Ongoing;
        }
        match (self.sides[0].is_empty(), self.sides[1].is_empty()) {
            (true, true) => Outcome::MutualDestruction,
            (false, true) => Outcome::Winner(0),
            (true, false) => Outcome::Winner(1),
            _ => Outcome::Ongoing,
        }
    }

    pub fn barrage_pending(&self) -> bool {
        self.barrage_pending
    }

    pub fn barrage_dice(&self, side: usize) -> usize {
        self.barrage
            .get(side)
            .map(|v| v.iter().map(|a| usize::from(a.dice)).sum())
            .unwrap_or(0)
    }

    /// Both sides roll before either side's fighters are removed.
    pub fn roll_barrage(&mut self, dice: [&[u8]; 2]) -> Result<[u32; 2], &'static str> {
        if !self.barrage_pending {
            return Err("Barrage is not available");
        }
        let mut hits = [0u32; 2];
        for side in 0..2 {
            if dice[side].len() != self.barrage_dice(side)
                || dice[side].iter().any(|d| !(1..=10).contains(d))
            {
                return Err("Invalid barrage dice");
            }
            let mut rolls = dice[side].iter();
            for ability in &self.barrage[side] {
                for _ in 0..ability.dice {
                    if *rolls.next().unwrap() >= ability.hits_on {
                        hits[side] += 1;
                    }
                }
            }
        }
        for side in 0..2 {
            let targets: Vec<_> = self.sides[side]
                .keys()
                .filter(|id| self.fighters.contains(id))
                .copied()
                .take(hits[1 - side] as usize)
                .collect();
            for id in targets {
                self.sides[side].remove(&id);
            }
        }
        self.barrage_pending = false;
        Ok(hits)
    }

    pub fn pending(&self, side: usize) -> Option<u32> {
        self.pending.get(side).copied()
    }
    pub fn side(&self, side: usize) -> Option<&BTreeMap<UnitId, Combatant>> {
        self.sides.get(side)
    }
    pub fn round(&self) -> u32 {
        self.round
    }

    /// Commit resolved casualties to the tactical state, including cargo lost
    /// with destroyed carriers. Other units are left untouched.
    pub fn apply(&self, state: &mut crate::tactical::TacticalState) -> Result<(), &'static str> {
        if self.outcome() == Outcome::Ongoing {
            return Err("Battle is not resolved");
        }
        for id in &self.participants {
            let survivor = self.sides.iter().find_map(|side| side.get(id));
            if let Some(unit) = survivor {
                if let Some(target) = state.units.get_mut(id) {
                    target.damaged = unit.damaged;
                }
            } else {
                state.units.remove(id);
                state
                    .units
                    .retain(|_, u| u.location != crate::tactical::Location::Cargo { carrier: *id });
            }
        }
        Ok(())
    }

    /// Dice order is ascending unit ID. Both sides roll before casualties.
    pub fn roll(&mut self, dice: [&[u8]; 2], modifiers: [i8; 2]) -> Result<(), &'static str> {
        if self.barrage_pending || self.pending != [0, 0] || self.outcome() != Outcome::Ongoing {
            return Err("Cannot roll now");
        }
        let mut hits = [0u32; 2];
        for side in 0..2 {
            let expected: usize = self.sides[side].values().map(|u| usize::from(u.dice)).sum();
            if dice[side].len() != expected || dice[side].iter().any(|d| !(1..=10).contains(d)) {
                return Err("Invalid dice");
            }
            let mut rolls = dice[side].iter();
            for (id, unit) in &self.sides[side] {
                for _ in 0..unit.dice {
                    let fighter_bonus = if self.fighters.contains(id) {
                        self.fighter_bonus[side]
                    } else {
                        0
                    };
                    if i16::from(*rolls.next().unwrap())
                        + i16::from(modifiers[side])
                        + i16::from(self.bonus[side])
                        + i16::from(fighter_bonus)
                        >= i16::from(unit.hits_on)
                    {
                        hits[side] += 1;
                    }
                }
            }
        }
        self.bonus = [0; 2];
        self.fighter_bonus = [0; 2];
        // Excess hits cannot be assigned beyond available hit points.
        for side in 0..2 {
            let hp: u32 = self.sides[side]
                .values()
                .map(|u| 1 + u32::from(u.sustain && !u.damaged))
                .sum();
            self.pending[side] = hits[1 - side].min(hp);
        }
        self.round += 1;
        Ok(())
    }

    pub fn assign_hit(
        &mut self,
        side: usize,
        id: UnitId,
        sustain: bool,
    ) -> Result<(), &'static str> {
        if side > 1 || self.pending[side] == 0 {
            return Err("No hit to assign");
        }
        let unit = self.sides[side].get_mut(&id).ok_or("Unknown combatant")?;
        if sustain {
            if !unit.sustain || unit.damaged {
                return Err("Cannot sustain damage");
            }
            unit.damaged = true;
        } else {
            self.sides[side].remove(&id);
        }
        self.pending[side] -= 1;
        Ok(())
    }
}
