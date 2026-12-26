//! Unit ability rolls. Each shooter resolves its roll and the target player
//! assigns the resulting hits before the next shooter acts.
use crate::{
    board::Board,
    hex::Hex,
    production::Ability,
    tactical::{Kind, Location, Seat, TacticalState, UnitId},
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Debug, Clone)]
enum Target {
    Ships {
        system: Hex,
        seat: Seat,
    },
    Ground {
        system: Hex,
        planet: String,
        seat: Option<Seat>,
    },
}

impl Target {
    fn seat(&self) -> Option<Seat> {
        match self {
            Self::Ships { seat, .. } => Some(*seat),
            Self::Ground { seat, .. } => *seat,
        }
    }
    fn contains(&self, state: &TacticalState, unit: &crate::tactical::Unit) -> bool {
        if Some(unit.owner) != self.seat() {
            return false;
        }
        match self {
            Self::Ships { system, .. } => {
                unit.kind.is_ship() && unit.location == Location::Space(*system)
            }
            Self::Ground { system, planet, .. } => {
                state.is_ground_force(unit)
                    && unit.location
                        == (Location::Planet {
                            system: *system,
                            planet: planet.clone(),
                        })
            }
        }
    }
}

#[derive(Debug, Clone)]
enum WeaponSource {
    Unit(UnitId),
    Planet(Hex, String),
}

impl WeaponSource {
    fn exists(&self, state: &TacticalState, shooter: Seat) -> bool {
        match self {
            Self::Unit(id) => state.units.contains_key(id),
            Self::Planet(h, p) => {
                state.planet_owners.get(&(*h, p.clone())) == Some(&shooter)
                    && (state.titans_hero_planet.as_ref() == Some(&(*h, p.clone()))
                        || (p == "mr" && state.custodia_mecatol(shooter) == Some(*h)))
            }
        }
    }
}

#[derive(Debug, Clone)]
struct Group {
    shooter: Seat,
    target: Target,
    weapons: Vec<(WeaponSource, Ability)>,
}

#[derive(Debug, Clone, Default)]
pub struct FireWindow {
    groups: VecDeque<Group>,
    pending: u32,
    rolled: bool,
    plasma_used: BTreeSet<Seat>,
    bombardment: bool,
    offense: bool,
    jets_used: bool,
    scramble: Option<Seat>,
}

impl FireWindow {
    /// Ships and planets eligible for a standard bombardment.
    pub fn bombard_ships(state: &TacticalState, system: Hex, active: Seat) -> Vec<UnitId> {
        if state
            .units
            .values()
            .any(|u| u.owner != active && u.kind.is_ship() && u.location == Location::Space(system))
        {
            return Vec::new();
        }
        state
            .units
            .values()
            .filter(|u| {
                u.owner == active
                    && u.kind.is_ship()
                    && u.location == Location::Space(system)
                    && state
                        .production
                        .profiles
                        .get(&(u.owner, u.kind))
                        .is_some_and(|p| {
                            p.bombardment.is_some()
                                || (state.effects.blitz && u.kind != Kind::Fighter)
                        })
            })
            .map(|u| u.id)
            .collect()
    }

    pub fn bombard_targets(state: &TacticalState, system: Hex, active: Seat) -> Vec<String> {
        let disables_shields = state.effects.ignore_planetary_shield == Some(active)
            || state.units.values().any(|u| {
                u.owner == active
                    && u.kind.is_ship()
                    && u.location == Location::Space(system)
                    && state
                        .production
                        .profiles
                        .get(&(u.owner, u.kind))
                        .is_some_and(|p| p.disables_planetary_shield)
            });
        let mut candidates = state.planets.get(&system).cloned().unwrap_or_default();
        for u in state.units.values() {
            if let Location::Planet { system: h, planet } = &u.location {
                if *h == system && state.is_ground_force(u) {
                    candidates.insert(planet.clone());
                }
            }
        }
        let mut planets = BTreeSet::new();
        for planet in candidates {
            if state.planet_owners.get(&(system, planet.clone())) == Some(&active) {
                continue;
            }
            if state.conventions_of_war
                && state
                    .planet_info
                    .get(&(system, planet.clone()))
                    .and_then(|p| p.trait_name.as_deref())
                    .is_some_and(|t| t.split(',').any(|v| v.trim() == "CULTURAL"))
            {
                continue;
            }
            let shielded = !disables_shields
                && state.units.values().any(|v| {
                    v.location
                        == (Location::Planet {
                            system,
                            planet: planet.clone(),
                        })
                        && !(v.kind == Kind::Pds && state.effects.disabled_pds.contains(&v.owner))
                        && state
                            .production
                            .profiles
                            .get(&(v.owner, v.kind))
                            .is_some_and(|p| p.planetary_shield)
                });
            if !shielded {
                planets.insert(planet.clone());
            }
        }
        planets.into_iter().collect()
    }

    /// Each ship may bombard one declared planet. All declarations precede rolls.
    pub fn bombardment(
        state: &TacticalState,
        system: Hex,
        active: Seat,
        assignments: &BTreeMap<UnitId, String>,
    ) -> Result<Option<Self>, &'static str> {
        let ships = Self::bombard_ships(state, system, active);
        let planets = Self::bombard_targets(state, system, active);
        let mut groups: BTreeMap<(String, Option<Seat>), Vec<(WeaponSource, Ability)>> =
            BTreeMap::new();
        for (&id, planet) in assignments {
            if !ships.contains(&id) || !planets.contains(planet) {
                return Err("Invalid bombardment target");
            }
            let defender = state
                .planet_owners
                .get(&(system, planet.clone()))
                .copied()
                .or_else(|| {
                    state
                        .units
                        .values()
                        .find(|u| {
                            u.owner != active
                                && state.is_ground_force(u)
                                && u.location
                                    == (Location::Planet {
                                        system,
                                        planet: planet.clone(),
                                    })
                        })
                        .map(|u| u.owner)
                });
            let unit = &state.units[&id];
            let ability = state.production.profiles[&(active, unit.kind)]
                .bombardment
                .or_else(|| {
                    (state.effects.blitz && unit.kind != Kind::Fighter).then_some(Ability {
                        hits_on: 6,
                        dice: 1,
                    })
                })
                .ok_or("No bombardment ability")?;
            groups
                .entry((planet.clone(), defender))
                .or_default()
                .push((WeaponSource::Unit(id), ability));
        }
        let groups = groups
            .into_iter()
            .map(|((planet, seat), weapons)| Group {
                shooter: active,
                target: Target::Ground {
                    system,
                    planet,
                    seat,
                },
                weapons,
            })
            .collect();
        let mut window = Self {
            groups,
            bombardment: true,
            ..Self::default()
        };
        window.advance(state);
        Ok((!window.finished()).then_some(window))
    }

    /// Collect local and deep-space cannon abilities in player order.
    pub fn offense(
        state: &TacticalState,
        board: &Board,
        system: Hex,
        active: Seat,
        seats: usize,
    ) -> Option<Self> {
        Self::offense_with_stations(state, board, system, active, seats, &[])
    }

    pub(crate) fn offense_with_stations(
        state: &TacticalState,
        board: &Board,
        system: Hex,
        active: Seat,
        seats: usize,
        stations: &[(Seat, UnitId)],
    ) -> Option<Self> {
        let enemy = state
            .units
            .values()
            .find(|u| {
                u.owner != active && u.kind.is_ship() && u.location == Location::Space(system)
            })
            .map(|u| u.owner);
        let has_active = state.units.values().any(|u| {
            u.owner == active && u.kind.is_ship() && u.location == Location::Space(system)
        });
        let adjacent = state.adjacent(board, system);
        let mut weapons: BTreeMap<Seat, Vec<(WeaponSource, Ability)>> = BTreeMap::new();
        for &(seat, dock) in stations {
            if seat != active
                && has_active
                && state
                    .units
                    .get(&dock)
                    .is_some_and(|u| u.owner == seat && u.kind == Kind::SpaceDock)
            {
                weapons.entry(seat).or_default().push((
                    WeaponSource::Unit(dock),
                    Ability {
                        hits_on: 5,
                        dice: 3,
                    },
                ));
            }
        }
        for unit in state.units.values() {
            if state.effects.solar_flare && unit.owner != active {
                continue;
            }
            if (unit.owner == active && enemy.is_none()) || (unit.owner != active && !has_active) {
                continue;
            }
            let Some(profile) = state.production.profiles.get(&(unit.owner, unit.kind)) else {
                continue;
            };
            let Some(ability) = profile.space_cannon else {
                continue;
            };
            let source = match &unit.location {
                Location::Space(h) | Location::Planet { system: h, .. } => *h,
                _ => continue,
            };
            if source == system || (profile.deep_space_cannon && adjacent.contains(&source)) {
                weapons
                    .entry(unit.owner)
                    .or_default()
                    .push((WeaponSource::Unit(unit.id), ability));
            }
        }
        for owner in 0..seats {
            if state.custodia_mecatol(owner) == Some(system)
                && !(state.effects.solar_flare && owner != active)
                && !((owner == active && enemy.is_none()) || (owner != active && !has_active))
            {
                weapons.entry(owner).or_default().push((
                    WeaponSource::Planet(system, "mr".into()),
                    Ability {
                        hits_on: 5,
                        dice: 1,
                    },
                ));
            }
        }
        if let Some((h, planet)) = &state.titans_hero_planet {
            if *h == system {
                if let Some(&owner) = state.planet_owners.get(&(*h, planet.clone())) {
                    if !((state.effects.solar_flare && owner != active)
                        || (owner == active && enemy.is_none())
                        || (owner != active && !has_active))
                    {
                        weapons.entry(owner).or_default().push((
                            WeaponSource::Planet(*h, planet.clone()),
                            Ability {
                                hits_on: 5,
                                dice: 3,
                            },
                        ));
                    }
                }
            }
        }
        let mut homes: Vec<_> = board.tiles().filter(|t| t.faction.is_some()).collect();
        homes.sort_by_key(|t| t.position);
        let mut order: Vec<_> = (0..seats).collect();
        order.sort_by(|&a, &b| {
            let angle = |i: usize| {
                homes
                    .get(i)
                    .map(|h| {
                        let (x, y) = h.position.world();
                        y.atan2(x)
                    })
                    .unwrap_or(0.0)
            };
            angle(b).total_cmp(&angle(a))
        });
        if let Some(i) = order.iter().position(|&s| s == active) {
            order.rotate_left(i);
        }
        let groups = order
            .into_iter()
            .filter_map(|shooter| {
                let target = if shooter == active { enemy? } else { active };
                Some(Group {
                    shooter,
                    target: Target::Ships {
                        system,
                        seat: target,
                    },
                    weapons: weapons.remove(&shooter)?,
                })
            })
            .collect();
        Self::from_groups(groups, state).map(|mut window| {
            window.offense = true;
            window
        })
    }

    /// Defense targets only the invading ground forces on this planet.
    pub fn defense(state: &TacticalState, system: Hex, planet: &str, active: Seat) -> Option<Self> {
        if state.technology.has(active, "l4") {
            return None;
        }
        let mut groups: BTreeMap<Seat, Vec<(WeaponSource, Ability)>> = BTreeMap::new();
        for unit in state.units.values().filter(|u| {
            u.owner != active
                && !(u.kind == Kind::Pds && state.effects.disabled_pds.contains(&u.owner))
                && u.location
                    == (Location::Planet {
                        system,
                        planet: planet.into(),
                    })
        }) {
            if let Some(a) = state
                .production
                .profiles
                .get(&(unit.owner, unit.kind))
                .and_then(|p| p.space_cannon)
            {
                groups
                    .entry(unit.owner)
                    .or_default()
                    .push((WeaponSource::Unit(unit.id), a));
            }
        }
        if planet == "mr" {
            if let Some(owner) = state
                .planet_owners
                .get(&(system, planet.into()))
                .copied()
                .filter(|&owner| owner != active && state.custodia_mecatol(owner) == Some(system))
            {
                groups.entry(owner).or_default().push((
                    WeaponSource::Planet(system, planet.into()),
                    Ability {
                        hits_on: 5,
                        dice: 1,
                    },
                ));
            }
        }
        if state.titans_hero_planet.as_ref() == Some(&(system, planet.to_owned())) {
            if let Some(&owner) = state.planet_owners.get(&(system, planet.to_owned())) {
                if owner != active {
                    groups.entry(owner).or_default().push((
                        WeaponSource::Planet(system, planet.to_owned()),
                        Ability {
                            hits_on: 5,
                            dice: 3,
                        },
                    ));
                }
            }
        }
        let groups = groups
            .into_iter()
            .map(|(shooter, weapons)| Group {
                shooter,
                target: Target::Ground {
                    system,
                    planet: planet.into(),
                    seat: Some(active),
                },
                weapons,
            })
            .collect();
        Self::from_groups(groups, state)
    }

    fn from_groups(groups: VecDeque<Group>, state: &TacticalState) -> Option<Self> {
        let mut window = Self {
            groups,
            ..Self::default()
        };
        window.advance(state);
        (!window.finished()).then_some(window)
    }

    fn advance(&mut self, state: &TacticalState) {
        while self.pending == 0 {
            let Some(g) = self.groups.front() else {
                break;
            };
            let target_exists =
                self.bombardment || state.units.values().any(|u| g.target.contains(state, u));
            let weapon_exists = g
                .weapons
                .iter()
                .any(|(source, _)| source.exists(state, g.shooter));
            if self.rolled || !target_exists || !weapon_exists {
                self.groups.pop_front();
                self.rolled = false;
                self.jets_used = false;
            } else {
                break;
            }
        }
    }

    pub fn finished(&self) -> bool {
        self.groups.is_empty()
    }
    pub(crate) fn is_offense(&self) -> bool {
        self.offense
    }
    pub(crate) fn is_bombardment(&self) -> bool {
        self.bombardment
    }
    pub fn participants(&self) -> Option<(Seat, Option<Seat>)> {
        self.groups.front().map(|g| (g.shooter, g.target.seat()))
    }
    pub fn pending(&self) -> u32 {
        self.pending
    }
    pub fn space_cannon_target(&self) -> Option<Seat> {
        if self.scramble.is_some() || self.pending == 0 || self.bombardment || self.jets_used {
            return None;
        }
        self.groups.front().and_then(|g| g.target.seat())
    }
    pub fn cancel_space_cannon_hit(
        &mut self,
        state: &TacticalState,
        seat: Seat,
    ) -> Result<(), &'static str> {
        if self.space_cannon_target() != Some(seat) {
            return Err("No Space Cannon hit to cancel");
        }
        self.pending -= 1;
        self.jets_used = true;
        self.advance(state);
        Ok(())
    }
    pub fn targets(&self, state: &TacticalState) -> Vec<UnitId> {
        self.groups
            .front()
            .map(|g| {
                state
                    .units
                    .values()
                    .filter(|u| g.target.contains(state, u))
                    .map(|u| u.id)
                    .collect()
            })
            .unwrap_or_default()
    }

    fn weapons(&self, state: &TacticalState) -> Vec<Ability> {
        let Some(g) = self.groups.front() else {
            return Vec::new();
        };
        let mut weapons: Vec<_> = g
            .weapons
            .iter()
            .filter(|(source, _)| source.exists(state, g.shooter))
            .map(|(_, a)| *a)
            .collect();
        if state.technology.has(g.shooter, "ps") && !self.plasma_used.contains(&g.shooter) {
            if let Some(best) = weapons.iter_mut().min_by_key(|a| a.hits_on) {
                best.dice = best.dice.saturating_add(1);
            }
        }
        weapons
    }

    pub fn dice_count(&self, state: &TacticalState) -> usize {
        self.weapons(state)
            .iter()
            .map(|a| usize::from(a.dice))
            .sum()
    }

    pub fn scramble_shooter(&self) -> Option<Seat> {
        self.scramble
    }

    pub fn close_scramble(&mut self, state: &TacticalState) {
        if let Some(shooter) = self.scramble.take() {
            if state.technology.has(shooter, "ps") {
                self.plasma_used.insert(shooter);
            }
            self.advance(state);
        }
    }

    pub fn reroll_scramble(
        &mut self,
        state: &mut TacticalState,
        dice: &[u8],
    ) -> Result<u32, &'static str> {
        if self.scramble.is_none()
            || dice.len() != self.dice_count(state)
            || dice.iter().any(|d| !(1..=10).contains(d))
        {
            return Err("Invalid Scramble Frequency reroll");
        }
        self.scramble = None;
        self.rolled = false;
        self.pending = 0;
        self.roll(state, dice)
    }

    pub fn roll_with_scramble(
        &mut self,
        state: &mut TacticalState,
        dice: &[u8],
        hold: bool,
    ) -> Result<u32, &'static str> {
        if self.rolled || self.pending > 0 {
            return Err("Resolve current hits first");
        }
        let g = self.groups.front().ok_or("No cannon roll")?;
        let shooter = g.shooter;
        let weapons = self.weapons(state);
        if dice.len() != self.dice_count(state) || dice.iter().any(|d| !(1..=10).contains(d)) {
            return Err("Invalid cannon dice");
        }
        let penalty = if self.bombardment
            && g.target
                .seat()
                .is_some_and(|s| state.effects.bunker.contains(&s))
        {
            4
        } else {
            u8::from(
                matches!(g.target, Target::Ships { .. })
                    && g.target
                        .seat()
                        .is_some_and(|s| state.technology.has(s, "amd")),
            )
        };
        let mut rolls = dice.iter();
        let mut hits = 0;
        for a in weapons {
            for _ in 0..a.dice {
                if rolls.next().unwrap().saturating_sub(penalty) >= a.hits_on {
                    hits += 1;
                }
            }
        }
        if self.bombardment && state.technology.has(shooter, "x89c4") {
            hits *= 2;
            if let Target::Ground { system, planet, .. } = &g.target {
                if let Some(&owner) = state.planet_owners.get(&(*system, planet.clone())) {
                    state.production.exhausted.insert((owner, planet.clone()));
                }
            }
        }
        let hp: u32 = self
            .targets(state)
            .iter()
            .filter_map(|id| state.units.get(id))
            .map(|u| {
                1 + if state.can_sustain(u) {
                    state.sustain_hits(u.owner)
                } else {
                    0
                }
            })
            .sum();
        self.pending = hits.min(hp);
        self.rolled = true;
        if hold {
            self.scramble = Some(shooter);
        } else {
            if state.technology.has(shooter, "ps") {
                self.plasma_used.insert(shooter);
            }
            self.advance(state);
        }
        Ok(hits)
    }

    pub fn roll(&mut self, state: &mut TacticalState, dice: &[u8]) -> Result<u32, &'static str> {
        self.roll_with_scramble(state, dice, false)
    }

    pub fn skip(&mut self, state: &TacticalState) -> Result<(), &'static str> {
        if self.rolled || self.pending > 0 || self.finished() || self.scramble.is_some() {
            return Err("Cannot skip this roll");
        }
        self.rolled = true;
        self.advance(state);
        Ok(())
    }

    pub fn assign(
        &mut self,
        state: &mut TacticalState,
        id: UnitId,
        sustain: bool,
    ) -> Result<(), &'static str> {
        if self.scramble.is_some() || self.pending == 0 || !self.targets(state).contains(&id) {
            return Err("Invalid cannon target");
        }
        if sustain {
            if !state
                .units
                .get(&id)
                .is_some_and(|unit| state.can_sustain(unit))
            {
                return Err("Cannot sustain damage");
            }
            let unit = state.units.get_mut(&id).ok_or("Unknown unit")?;
            unit.damaged = true;
        } else {
            state.units.remove(&id);
            state
                .units
                .retain(|_, u| u.location != (Location::Cargo { carrier: id }));
        }
        let canceled = if sustain {
            state
                .units
                .get(&id)
                .map_or(1, |u| state.sustain_hits(u.owner))
        } else {
            1
        };
        self.pending = self.pending.saturating_sub(canceled);
        self.advance(state);
        Ok(())
    }
}
