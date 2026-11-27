import unittest
from dataclasses import replace
from unittest.mock import patch

from board import ROOT, load_board
from movement import (MovementController, MovementError, Session, Snapshot,
                      _capacity_assignment)
from player import (PlanetCard, PlayerState, command_tokens_in_play,
                    create_players)
from technology import research_technology
from units import Region, Unit, UnitLocation


class MovementTests(unittest.TestCase):
    def setUp(self):
        self.config, self.board = load_board()
        self.players = create_players(self.board, self.config)
        self.controller = MovementController(self.board, self.players)
        self.player = next(player for player in self.players if player.faction == 'sol')
        self.home = next(tile for tile in self.board.values() if any(u.owner == 'sol' for u in tile.units))
        self.target = next(tile for tile in self.board.neighbors(self.home.position)
                           if not tile.command_tokens)

    def test_cargo_assignment_backtracks_for_a_constrained_capacity_fit(self):
        assigned = _capacity_assignment(
            {'big-carrier': 6, 'tight-carrier': 4},
            [('four-slot-cargo', 4, ('big-carrier', 'tight-carrier')),
             ('three-slot-a', 3, ('big-carrier', 'tight-carrier')),
             ('three-slot-b', 3, ('big-carrier', 'tight-carrier'))])

        self.assertEqual(assigned, {
            'four-slot-cargo': 'tight-carrier',
            'three-slot-a': 'big-carrier',
            'three-slot-b': 'big-carrier',
        })
        self.assertIsNone(_capacity_assignment(
            {'carrier-a': 2}, [('too-large', 3, ('carrier-a',))]))

    def test_activation_moves_carrier_and_selected_infantry_and_undo_restores(self):
        tactical = self.player.command_pools['tactical']
        original_units = list(self.home.units)
        session = self.controller.activate(self.player, self.target.position)
        self.assertEqual(self.player.command_pools['tactical'], tactical - 1)
        self.assertIn('sol', self.target.command_tokens)

        source = session.sources[self.home.position]
        carrier = next(unit for unit in source.ships if unit.kind == 'carrier')
        infantry = [unit for unit in source.passengers if unit.kind == 'infantry'][:2]
        session.toggle(carrier.unit_id)
        for unit in infantry:
            session.toggle(unit.unit_id)
        self.controller.confirm()

        self.assertIn(carrier, self.target.units)
        self.assertEqual(sum(unit.owner == 'sol' and unit.kind == 'infantry' and
                             unit.location.region == Region.TRANSPORT and
                             unit.location.carrier_id == carrier.unit_id
                             for unit in self.target.units), 2)
        self.assertEqual(session.stage, 'invasion')
        self.controller.establish_control()
        self.assertEqual(session.stage, 'complete')
        self.assertIsNone(self.controller.session)
        self.assertEqual(len(self.controller.history), 1)
        self.assertTrue(self.controller.undo())
        self.assertEqual(self.home.units, original_units)
        self.assertNotIn('sol', self.target.command_tokens)
        self.assertEqual(self.player.command_pools['tactical'], tactical)

    def test_stale_movement_selection_fails_before_moving_any_units(self):
        session = self.controller.activate(self.player, self.target.position)
        source = session.sources[self.home.position]
        carrier = next(unit for unit in source.ships if unit.kind == 'carrier')
        infantry = next(unit for unit in source.passengers if unit.kind == 'infantry')
        session.toggle(carrier.unit_id)
        session.toggle(infantry.unit_id)
        self.home.units.remove(infantry)
        with self.assertRaisesRegex(MovementError, 'no longer available'):
            self.controller.confirm()
        self.assertIn(carrier, self.home.units)
        self.assertNotIn(carrier, self.target.units)
        self.assertEqual(session.stage, 'movement')

    def test_landed_infantry_captures_planet_and_undo_restores_cards_and_control(self):
        target = next(tile for tile in self.board.neighbors(self.home.position)
                      if tile.planets and not tile.command_tokens and
                      any(self.controller.route(self.home, tile, unit, self.player)
                          for unit in self.home.units if unit.owner == 'sol' and unit.kind == 'carrier'))
        original_cards = list(self.player.planets)
        original_units = list(self.home.units)
        session = self.controller.activate(self.player, target.position)
        source = session.sources[self.home.position]
        carrier = next(unit for unit in source.ships if unit.kind == 'carrier')
        infantry = next(unit for unit in source.passengers if unit.kind == 'infantry')
        session.toggle(carrier.unit_id)
        session.toggle(infantry.unit_id)
        self.controller.confirm()

        self.controller.cycle_landing(infantry.unit_id)
        planet = target.planets[0]
        self.assertEqual(session.landings[infantry.unit_id], planet.planet_id)
        self.controller.establish_control()
        self.assertEqual(infantry.location.planet_id, planet.planet_id)
        self.assertEqual(target.planet_owners[planet.planet_id], 'sol')
        captured_card = next(card for card in self.player.planets if card.planet.planet_id == planet.planet_id)
        self.assertTrue(captured_card.exhausted)

        self.assertIsNone(self.controller.session)
        self.assertTrue(self.controller.undo())
        self.assertNotIn(planet.planet_id, target.planet_owners)
        self.assertEqual(self.player.planets, original_cards)
        self.assertEqual(self.home.units, original_units)

    def test_mecatol_custodians_block_landing_when_six_ready_influence_is_unavailable(self):
        mecatol = next(tile for tile in self.board.values() if tile.number == 18)
        infantry = Unit('mecatol-transported-infantry', 'infantry', self.player.faction,
                        self.player.color_code,
                        UnitLocation(Region.TRANSPORT, carrier_id='mecatol-carrier'))
        carrier = Unit('mecatol-carrier', 'carrier', self.player.faction,
                       self.player.color_code, UnitLocation(Region.SPACE))
        mecatol.units.extend((carrier, infantry))
        session = Session(self.player, mecatol, {}, Snapshot.capture(self.board, self.player, self.players),
                          stage='invasion', landings={infantry.unit_id: 'mr'})
        self.controller.session = session

        self.controller.establish_control()

        self.assertEqual(infantry.location,
                         UnitLocation(Region.TRANSPORT, carrier_id=carrier.unit_id))
        self.assertNotIn('mr', mecatol.planet_owners)
        self.assertTrue(mecatol.custodians_present)
        self.assertTrue(session.custodian_payment_failed)
        self.assertIn('needs 6 ready influence', session.outcome)
        self.assertIn('remained aboard their ships', session.outcome)

    def test_demilitarized_zone_rejects_stale_landing_assignment(self):
        from exploration import ExplorationController

        target = next(tile for tile in self.board.values()
                      if any(planet.planet_id not in tile.planet_owners
                             for planet in tile.planets))
        planet = next(planet for planet in target.planets
                      if planet.planet_id not in target.planet_owners)
        exploration = ExplorationController(
            self.board, self.players,
            decks={'cultural': [], 'hazardous': [], 'industrial': [], 'frontier': []},
            relic_deck=[])
        exploration.attachments[planet.planet_id] = ['dmz']
        self.controller.exploration = exploration
        carrier = Unit('dmz-landing-carrier', 'carrier', self.player.faction,
                       self.player.color_code, UnitLocation(Region.SPACE))
        infantry = Unit('dmz-landing-infantry', 'infantry', self.player.faction,
                        self.player.color_code,
                        UnitLocation(Region.TRANSPORT, carrier_id=carrier.unit_id))
        target.units.extend((carrier, infantry))
        session = Session(self.player, target, {},
                          Snapshot.capture(self.board, self.player, self.players),
                          stage='invasion', landings={infantry.unit_id: planet.planet_id})
        self.controller.session = session

        self.controller.establish_control()

        self.assertEqual(infantry.location,
                         UnitLocation(Region.TRANSPORT, carrier_id=carrier.unit_id))
        self.assertNotIn(planet.planet_id, target.planet_owners)
        self.assertNotIn(planet.planet_id,
                         {card.planet.planet_id for card in self.player.planets})

    def test_demilitarized_zone_rejects_sol_orbital_drop_and_arborec_mitosis(self):
        from exploration import ExplorationController

        planet_id = self.player.planets[0].planet.planet_id
        exploration = ExplorationController(self.board, self.players, relic_deck=[])
        exploration.attachments[planet_id] = ['dmz']
        self.controller.exploration = exploration
        strategy_tokens = self.player.command_pools['strategic']
        infantry_before = sum(unit.owner == 'sol' and unit.kind == 'infantry' and
                              unit.location.region == Region.PLANET and
                              unit.location.planet_id == planet_id
                              for unit in self.home.units)

        with self.assertRaisesRegex(MovementError, 'blocked or destroyed'):
            self.controller.orbital_drop(self.player, planet_id)
        self.assertEqual(strategy_tokens, self.player.command_pools['strategic'])
        self.assertEqual(infantry_before,
                         sum(unit.owner == 'sol' and unit.kind == 'infantry' and
                             unit.location.region == Region.PLANET and
                             unit.location.planet_id == planet_id for unit in self.home.units))

        arborec = PlayerState('arborec', 'The Arborec', 'grn', 4,
                              [PlanetCard(self.player.planets[0].planet)])
        self.home.planet_owners[planet_id] = 'arborec'
        with self.assertRaisesRegex(MovementError, 'blocked or destroyed'):
            self.controller.mitosis(arborec, planet_id)

    def test_mecatol_custodians_are_paid_before_ground_forces_land(self):
        mecatol = next(tile for tile in self.board.values() if tile.number == 18)
        owned = {card.planet.planet_id for card in self.player.planets}
        candidates = [(tile, planet) for tile in self.board.values() if tile is not mecatol
                     for planet in tile.planets if planet.planet_id not in owned and
                     planet.planet_id not in tile.planet_owners]
        for tile, planet in candidates:
            tile.planet_owners[planet.planet_id] = self.player.faction
            self.player.planets.append(PlanetCard(planet))
            if sum(card.planet.influence for card in self.player.planets) >= 6:
                break
        infantry = Unit('paid-mecatol-infantry', 'infantry', self.player.faction,
                        self.player.color_code,
                        UnitLocation(Region.TRANSPORT, carrier_id='paid-mecatol-carrier'))
        carrier = Unit('paid-mecatol-carrier', 'carrier', self.player.faction,
                       self.player.color_code, UnitLocation(Region.SPACE))
        mecatol.units.extend((carrier, infantry))
        session = Session(self.player, mecatol, {}, Snapshot.capture(self.board, self.player, self.players),
                          stage='invasion', landings={infantry.unit_id: 'mr'})
        self.controller.session = session

        self.controller.establish_control()

        self.assertFalse(mecatol.custodians_present)
        self.assertEqual(mecatol.planet_owners['mr'], self.player.faction)
        self.assertEqual(infantry.location,
                         UnitLocation(Region.PLANET, planet_id='mr'))
        self.assertIn('spent 6 influence', session.outcome)

    def test_active_system_can_load_infantry_to_move_between_its_planets(self):
        target = next(tile for tile in self.controller.neighbors(self.home)
                      if len(tile.planets) >= 2 and not tile.command_tokens and
                      not any(unit.owner != self.player.faction and
                              unit.location.region == Region.SPACE for unit in tile.units))
        source_planet, destination_planet = target.planets[:2]
        carrier = Unit('local-planet-transfer-carrier', 'carrier', self.player.faction,
                       self.player.color_code, UnitLocation(Region.SPACE))
        infantry = Unit('local-planet-transfer-infantry', 'infantry', self.player.faction,
                        self.player.color_code,
                        UnitLocation(Region.PLANET, planet_id=source_planet.planet_id))
        target.units.extend((carrier, infantry))

        session = self.controller.activate(self.player, target.position)
        self.assertIn(target.position, session.sources)
        source = session.sources[target.position]
        self.assertIn(carrier, source.ships)
        self.assertIn(infantry, source.passengers)
        session.toggle(carrier.unit_id)
        session.toggle(infantry.unit_id)
        self.controller.confirm()

        self.assertEqual(session.stage, 'invasion')
        self.assertEqual(infantry.location.region, Region.TRANSPORT)
        self.controller.cycle_landing(infantry.unit_id)
        self.controller.cycle_landing(infantry.unit_id)
        self.assertEqual(session.landings[infantry.unit_id], destination_planet.planet_id)
        self.controller.establish_control()
        self.assertEqual(infantry.location,
                         UnitLocation(Region.PLANET, planet_id=destination_planet.planet_id))
        self.assertIsNone(self.controller.session)
        self.assertTrue(self.controller.undo())
        self.assertEqual(infantry.location,
                         UnitLocation(Region.PLANET, planet_id=source_planet.planet_id))
        self.assertIn(carrier, target.units)

    def test_carrier_can_pick_up_ground_forces_and_fighters_while_crossing_a_system(self):
        self.player.technologies = frozenset(set(self.player.technologies) | {'cv2'})
        carrier = next(unit for unit in self.home.units
                       if unit.owner == self.player.faction and unit.kind == 'carrier')
        carrier.profile_id = 'carrier2'
        target = next(tile for tile in self.board.values() if tile.name == 'Lodor')
        route = self.controller.route(self.home, target, carrier, self.player)
        self.assertIsNotNone(route)
        transit = self.board[route[1]]
        self.assertTrue(transit.planets)
        fighter = Unit('transit-pickup-fighter', 'fighter', self.player.faction,
                       self.player.color_code, UnitLocation(Region.SPACE))
        infantry = Unit('transit-pickup-infantry', 'infantry', self.player.faction,
                        self.player.color_code,
                        UnitLocation(Region.PLANET, planet_id=transit.planets[0].planet_id))
        transit.units.extend((fighter, infantry))

        session = self.controller.activate(self.player, target.position)
        self.assertIn(transit.position, session.pickup_sources)
        with self.assertRaisesRegex(MovementError, 'Select a ship'):
            session.toggle(fighter.unit_id)
        session.toggle(carrier.unit_id)
        session.toggle(fighter.unit_id)
        session.toggle(infantry.unit_id)
        self.controller.confirm()

        self.assertIn(fighter, target.units)
        self.assertEqual(fighter.location, UnitLocation(Region.SPACE))
        self.assertIn(infantry, target.units)
        self.assertEqual(infantry.location.region, Region.TRANSPORT)
        self.assertEqual(infantry.location.carrier_id, carrier.unit_id)

    def test_cannot_pick_up_cargo_from_an_intermediate_system_with_own_token(self):
        self.player.technologies = frozenset(set(self.player.technologies) | {'cv2'})
        carrier = next(unit for unit in self.home.units
                       if unit.owner == self.player.faction and unit.kind == 'carrier')
        carrier.profile_id = 'carrier2'
        target = next(tile for tile in self.board.values() if tile.name == 'Lodor')
        route = self.controller.route(self.home, target, carrier, self.player)
        transit = self.board[route[1]]
        transit.command_tokens.add(self.player.faction)
        fighter = Unit('token-blocked-pickup-fighter', 'fighter', self.player.faction,
                       self.player.color_code, UnitLocation(Region.SPACE))
        transit.units.append(fighter)

        session = self.controller.activate(self.player, target.position)

        self.assertNotIn(transit.position, session.pickup_sources)
        self.assertNotIn(fighter.unit_id, session.choices)

    def test_upgraded_fighter_can_be_loaded_instead_of_moving_independently(self):
        self.player.technologies = frozenset(set(self.player.technologies) | {'cv2', 'ff2'})
        carrier = next(unit for unit in self.home.units
                       if unit.owner == self.player.faction and unit.kind == 'carrier')
        carrier.profile_id = 'carrier2'
        fighter = Unit('loadable-fighter-ii', 'fighter', self.player.faction,
                       self.player.color_code, UnitLocation(Region.SPACE), profile_id='fighter2')
        self.home.units.append(fighter)

        session = self.controller.activate(self.player, self.target.position)
        source = session.sources[self.home.position]
        self.assertIn(fighter, source.ships)
        self.assertIn(fighter, source.passengers)
        session.toggle(carrier.unit_id)
        session.toggle_cargo(fighter.unit_id)
        self.assertNotIn(fighter, session.ships(source))
        self.assertIn(fighter, session.passengers(source))
        session.toggle(fighter.unit_id)
        self.assertIn(fighter, session.ships(source))
        self.assertNotIn(fighter, session.passengers(source))
        session.toggle_cargo(fighter.unit_id)
        self.assertNotIn(fighter, session.ships(source))
        self.controller.confirm()

        self.assertIn(fighter, self.target.units)
        self.assertEqual(fighter.location, UnitLocation(Region.SPACE))

    def test_cancel_activation_restores_tactical_token(self):
        tactical = self.player.command_pools['tactical']
        self.controller.activate(self.player, self.target.position)
        self.assertTrue(self.controller.undo())
        self.assertIsNone(self.controller.session)
        self.assertNotIn('sol', self.target.command_tokens)
        self.assertEqual(self.player.command_pools['tactical'], tactical)

    def test_activated_system_cannot_be_activated_twice(self):
        self.controller.activate(self.player, self.target.position)
        with self.assertRaises(MovementError):
            self.controller.activate(self.player, self.target.position)

    def test_production_uses_planet_payment_pair_builds_and_checks_fleet_supply(self):
        planet = self.home.planets[0]
        self.home.units.append(Unit('test-production-base', 'spacedock', self.player.faction,
                                    self.player.color_code,
                                    UnitLocation(Region.PLANET, planet_id=planet.planet_id)))
        self.player.command_pools['fleet'] = 3
        session = self.controller.activate(self.player, self.home.position)
        self.controller.confirm()
        self.controller.establish_control()
        self.assertEqual(session.stage, 'production')
        self.assertEqual(session.production_limit,
                         sum(value for _, value in self.controller.production_sites(session)))
        self.controller.adjust_production('mech', 1)
        self.assertEqual(session.production_choices['mech'], 1)
        self.controller.adjust_production('mech', -1)
        production_planet_id = session.production_sites[0][0]
        production_planet = next(planet for planet in self.home.planets
                                 if planet.planet_id == production_planet_id)
        initial_infantry = sum(unit.kind == 'infantry' and unit.location.region == Region.PLANET and
                               unit.location.planet_id == production_planet_id for unit in self.home.units)

        original_limit = session.production_limit
        session.production_limit = 5
        session.production_choices['infantry'] = 1
        self.assertEqual(self.controller.production_cost(session), 1)
        session.production_choices.clear()
        self.controller.adjust_production('infantry', 1)
        self.controller.adjust_production('infantry', 1)
        self.assertEqual(session.production_choices['infantry'], 4)
        self.controller.adjust_production('infantry', -1)
        self.assertEqual(session.production_choices['infantry'], 3)
        self.assertEqual(self.controller.production_cost(session), 2)
        self.controller.adjust_production('infantry', 1)
        self.controller.adjust_production('infantry', 1)
        self.assertEqual(session.production_choices['infantry'], 5)
        session.production_choices.clear()
        session.production_limit = original_limit

        self.controller.adjust_production('dreadnought', 1)
        with self.assertRaises(MovementError):
            self.controller.adjust_production('pds', 1)
        with self.assertRaises(MovementError):
            self.controller.adjust_production('spacedock', 1)
        self.controller.adjust_production('infantry', 1)
        self.assertEqual(self.controller.production_cost(session), 5)
        card = next(card for card in self.player.planets if card.planet.planet_id == production_planet_id)
        self.controller.toggle_production_planet(production_planet_id)
        self.assertTrue(card.exhausted)
        self.player.trade_goods = 5
        self.controller.change_production_trade_goods(5)
        self.assertEqual(self.controller.production_payment(session), production_planet.resources + 5)
        self.assertGreaterEqual(self.controller.production_payment(session), 5)

        self.controller.produce()
        self.assertEqual(session.stage, 'fleet_overflow')
        self.assertEqual(session.overflow_required, 1)
        dreadnought = next(unit for unit in self.home.units if unit.kind == 'dreadnought' and
                           unit.unit_id.startswith('sol-built-'))
        self.controller.toggle_overflow_ship(dreadnought.unit_id)
        self.controller.resolve_fleet_overflow()
        self.assertIsNone(self.controller.session)
        self.assertEqual(sum(unit.kind == 'infantry' and unit.location.region == Region.PLANET and
                             unit.location.planet_id == production_planet_id for unit in self.home.units),
                         initial_infantry + 2)
        self.assertFalse(any(unit.unit_id == dreadnought.unit_id for unit in self.home.units))
        self.assertTrue(card.exhausted)
        self.assertEqual(self.player.trade_goods, 0)
        self.assertTrue(self.controller.undo())
        self.assertEqual(self.home.units.count(dreadnought), 0)
        self.assertEqual(sum(unit.kind == 'infantry' and unit.location.region == Region.PLANET and
                             unit.location.planet_id == production_planet_id for unit in self.home.units),
                         initial_infantry)
        self.assertFalse(card.exhausted)
        self.assertEqual(self.player.trade_goods, 0)

    def test_production_cannot_exceed_finite_ship_reinforcements(self):
        for tile in self.board.values():
            tile.units[:] = [unit for unit in tile.units
                             if not (unit.owner == self.player.faction and
                                     unit.kind == 'dreadnought')]
        self.home.units.extend(Unit(f'supply-limit-dread-{index}', 'dreadnought',
                                    self.player.faction, self.player.color_code,
                                    UnitLocation(Region.SPACE)) for index in range(5))
        self.home.command_tokens.add(self.player.faction)
        planet = next(planet for planet in self.home.planets
                      if self.home.planet_owners.get(planet.planet_id) == self.player.faction)
        session = Session(self.player, self.home, {}, Snapshot.capture(
            self.board, self.player, self.players))
        session.stage = 'production'
        session.production_limit = 20
        session.production_sites = [(planet.planet_id, 20)]
        self.controller.session = session

        with self.assertRaisesRegex(MovementError, 'No dreadnought units remain'):
            self.controller.adjust_production('dreadnought', 1)

        # Validate again at confirmation in case stale UI or an external effect
        # changed the board after production choices were made.
        session.production_choices['dreadnought'] = 1
        with self.assertRaisesRegex(MovementError, 'Not enough dreadnought units'):
            self.controller.produce()

    def test_production_can_reclaim_same_unit_from_a_system_without_own_token(self):
        for tile in self.board.values():
            tile.units[:] = [unit for unit in tile.units
                             if not (unit.owner == self.player.faction and
                                     unit.kind == 'dreadnought')]
        self.target.command_tokens.discard(self.player.faction)
        reclaimed = [Unit(f'reclaim-dread-{index}', 'dreadnought', self.player.faction,
                          self.player.color_code, UnitLocation(Region.SPACE))
                     for index in range(5)]
        self.target.units.extend(reclaimed)
        self.home.command_tokens.add(self.player.faction)
        self.player.command_pools['fleet'] = 10
        planet = next(planet for planet in self.home.planets
                      if self.home.planet_owners.get(planet.planet_id) == self.player.faction)
        session = Session(self.player, self.home, {}, Snapshot.capture(
            self.board, self.player, self.players))
        session.stage = 'production'
        session.production_limit = 5
        session.production_sites = [(planet.planet_id, 5)]
        self.controller.session = session
        self.player.trade_goods = 4
        session.trade_goods_to_spend = 4

        self.controller.adjust_production('dreadnought', 1)
        self.assertEqual(self.controller.production_reclaim_required(session, 'dreadnought'), 1)
        with self.assertRaisesRegex(MovementError, 'Reclaim 1 dreadnought'):
            self.controller.produce()
        self.controller.toggle_production_reclaim('dreadnought', reclaimed[0].unit_id)
        self.controller.produce()

        self.assertNotIn(reclaimed[0], self.target.units)
        self.assertEqual(sum(unit.owner == self.player.faction and unit.kind == 'dreadnought'
                             for tile in self.board.values() for unit in tile.units), 5)
        self.assertEqual(sum(unit.owner == self.player.faction and unit.kind == 'dreadnought'
                             for unit in self.home.units), 1)

    def test_enemy_ships_block_ship_production_but_allow_ground_forces(self):
        planet = self.home.planets[0]
        dock = Unit('blockade-test-dock', 'spacedock', self.player.faction,
                    self.player.color_code,
                    UnitLocation(Region.PLANET, planet_id=planet.planet_id))
        friendly_carrier = Unit('blockade-test-carrier', 'carrier', self.player.faction,
                                self.player.color_code, UnitLocation(Region.SPACE))
        enemy_fighter = Unit('blockade-test-enemy-fighter', 'fighter', 'hacan',
                             next(player for player in self.players if player.faction == 'hacan').color_code,
                             UnitLocation(Region.SPACE))
        self.home.units[:] = [dock, friendly_carrier, enemy_fighter]
        session = self.controller.start_strategy_production(self.player, self.home, dock)

        self.assertTrue(self.controller.ships_blocked_by_opponents(session))
        for kind in ('fighter', 'carrier', 'destroyer'):
            with self.subTest(kind=kind), self.assertRaisesRegex(MovementError, 'Cannot produce ships'):
                self.controller.adjust_production(kind, 1)

        session.production_choices['carrier'] = 1
        with self.assertRaisesRegex(MovementError, 'Cannot produce ships'):
            self.controller.produce()
        session.production_choices.clear()

        infantry_before = sum(unit.owner == self.player.faction and unit.kind == 'infantry'
                              for unit in self.home.units)
        self.controller.adjust_production('infantry', 1)
        self.controller.toggle_production_planet(planet.planet_id)
        self.controller.produce()
        infantry_after = sum(unit.owner == self.player.faction and unit.kind == 'infantry'
                             for unit in self.home.units)
        self.assertEqual(infantry_after, infantry_before + 2)

    def test_fleet_limit_after_movement_requires_destroying_exact_excess(self):
        self.player.command_pools['fleet'] = 1
        original_home_units = list(self.home.units)
        session = self.controller.activate(self.player, self.target.position)
        source = session.sources[self.home.position]
        carrier = next(unit for unit in source.ships if unit.kind == 'carrier')
        destroyer = next(unit for unit in source.ships if unit.kind == 'destroyer')
        infantry = next(unit for unit in source.passengers if unit.kind == 'infantry')
        session.toggle(carrier.unit_id)
        session.toggle(destroyer.unit_id)
        session.toggle(infantry.unit_id)
        self.controller.confirm()
        self.assertEqual(session.stage, 'fleet_overflow')
        self.assertEqual(session.overflow_required, 1)
        with self.assertRaises(MovementError):
            self.controller.resolve_fleet_overflow()
        self.controller.toggle_overflow_ship(carrier.unit_id)
        self.controller.resolve_fleet_overflow()
        self.assertEqual(session.stage, 'invasion')
        self.assertNotIn(carrier, self.target.units)
        self.assertNotIn(infantry, self.target.units)
        self.controller.establish_control()
        self.assertIsNone(self.controller.session)
        self.assertTrue(self.controller.undo())
        self.assertEqual(self.home.units, original_home_units)
        self.assertIn(carrier, self.home.units)
        self.assertIn(infantry, self.home.units)
        self.assertNotIn('sol', self.target.command_tokens)

    def test_unupgraded_fighters_without_capacity_must_be_destroyed_after_movement(self):
        self.target.units.clear()
        fighters = [Unit(f'capacity-fighter-{index}', 'fighter', 'sol', self.player.color_code,
                         UnitLocation(Region.SPACE)) for index in range(2)]
        self.target.units.extend(fighters)
        session = self.controller.activate(self.player, self.target.position)

        self.controller.confirm()

        self.assertEqual(session.stage, 'capacity_overflow')
        self.assertEqual(session.capacity_required, 2)
        self.assertEqual({unit.unit_id for unit in self.controller.capacity_overflow_units(
            self.target, 'sol')}, {unit.unit_id for unit in fighters})
        for unit in fighters:
            self.controller.toggle_capacity_overflow_unit(unit.unit_id)
        self.controller.resolve_capacity_overflow()
        self.assertNotIn(session.stage, ('capacity_overflow', 'fleet_overflow'))
        self.assertFalse(any(unit.kind == 'fighter' and unit.owner == 'sol'
                             for unit in self.target.units))

    def test_transported_infantry_and_fighters_share_capacity_but_planet_forces_do_not(self):
        self.target.units.clear()
        carrier = Unit('capacity-test-carrier', 'carrier', 'sol', self.player.color_code,
                       UnitLocation(Region.SPACE))
        fighters = [Unit(f'capacity-test-fighter-{index}', 'fighter', 'sol', self.player.color_code,
                         UnitLocation(Region.SPACE)) for index in range(7)]
        aboard = Unit('capacity-test-infantry-aboard', 'infantry', 'sol', self.player.color_code,
                      UnitLocation(Region.TRANSPORT, carrier_id=carrier.unit_id))
        planet_force = Unit('capacity-test-infantry-planet', 'infantry', 'sol', self.player.color_code,
                            UnitLocation(Region.PLANET, planet_id=self.home.planets[0].planet_id))
        self.target.units.extend([carrier, *fighters, aboard, planet_force])
        session = self.controller.activate(self.player, self.target.position)

        self.controller.confirm()

        self.assertEqual(session.stage, 'capacity_overflow')
        self.assertEqual(session.capacity_required, 2)
        self.assertNotIn(planet_force, self.controller.capacity_overflow_units(self.target, 'sol'))
        self.controller.toggle_capacity_overflow_unit(aboard.unit_id)
        self.controller.toggle_capacity_overflow_unit(fighters[0].unit_id)
        self.controller.resolve_capacity_overflow()
        self.assertNotIn(aboard, self.target.units)
        self.assertNotIn(fighters[0], self.target.units)
        self.assertIn(planet_force, self.target.units)

    def test_departing_capacity_ship_triggers_check_in_the_origin_system(self):
        self.home.units.clear()
        self.target.units.clear()
        carrier = Unit('departing-capacity-carrier', 'carrier', 'sol', self.player.color_code,
                       UnitLocation(Region.SPACE))
        fighters = [Unit(f'origin-capacity-fighter-{index}', 'fighter', 'sol', self.player.color_code,
                         UnitLocation(Region.SPACE)) for index in range(carrier.capacity)]
        self.home.units.extend([carrier, *fighters])
        session = self.controller.activate(self.player, self.target.position)
        session.toggle(carrier.unit_id)

        self.controller.confirm()

        self.assertEqual(session.stage, 'capacity_overflow')
        self.assertEqual(session.capacity_position, self.home.position)
        self.assertEqual(session.capacity_required, len(fighters))
        self.controller.cancel()

    def test_fighter_ii_over_capacity_uses_fleet_supply_instead_of_capacity_overflow(self):
        self.target.units.clear()
        self.player.technologies = self.player.technologies | {'ff2'}
        self.player.command_pools['fleet'] = 4
        carrier = Unit('fighter-ii-carrier', 'carrier', 'sol', self.player.color_code,
                       UnitLocation(Region.SPACE))
        fighters = [Unit(f'fighter-ii-{index}', 'fighter', 'sol', self.player.color_code,
                         UnitLocation(Region.SPACE)) for index in range(10)]
        self.target.units.extend([carrier, *fighters])
        session = self.controller.activate(self.player, self.target.position)

        self.controller.confirm()

        self.assertEqual(self.controller.capacity_overflow(self.target, 'sol'), 0)
        self.assertEqual(session.stage, 'fleet_overflow')
        self.assertEqual(session.overflow_required, 1)
        self.assertTrue(any(unit.kind == 'fighter' for unit in self.controller.fleet_ships(session)))
        fighter_to_remove = next(unit for unit in self.controller.fleet_ships(session)
                                 if unit.kind == 'fighter')
        self.controller.toggle_overflow_ship(fighter_to_remove.unit_id)
        self.controller.resolve_fleet_overflow()
        self.assertNotIn(fighter_to_remove, self.target.units)
        self.assertNotEqual(session.stage, 'capacity_overflow')

    def test_space_dock_provides_three_fighter_capacity_without_capacity_for_infantry(self):
        self.target.units.clear()
        dock = Unit('fighter-capacity-dock', 'spacedock', 'sol', self.player.color_code,
                    UnitLocation(Region.PLANET, planet_id=self.home.planets[0].planet_id))
        fighters = [Unit(f'dock-fighter-{index}', 'fighter', 'sol', self.player.color_code,
                         UnitLocation(Region.SPACE)) for index in range(4)]
        self.target.units.extend([dock, *fighters])
        session = self.controller.activate(self.player, self.target.position)

        self.controller.confirm()

        self.assertEqual(self.controller.capacity_overflow(self.target, 'sol'), 1)
        self.assertEqual(session.stage, 'capacity_overflow')
        self.assertEqual(session.capacity_required, 1)

    def test_fighter_production_checks_capacity_before_finishing_activation(self):
        self.home.units.clear()
        planet = self.home.planets[0]
        dock = Unit('production-capacity-dock', 'spacedock', 'sol', self.player.color_code,
                    UnitLocation(Region.PLANET, planet_id=planet.planet_id))
        self.home.units.append(dock)
        self.player.trade_goods = 2
        session = self.controller.activate(self.player, self.home.position)
        self.controller.confirm()
        self.controller.establish_control()
        self.assertEqual(session.stage, 'production')
        session.production_choices['fighter'] = 4
        self.controller.change_production_trade_goods(2)

        self.controller.produce()

        self.assertEqual(session.stage, 'capacity_overflow')
        self.assertEqual(session.capacity_required, 1)
        fighter = self.controller.capacity_overflow_units(self.home, 'sol')[0]
        self.controller.toggle_capacity_overflow_unit(fighter.unit_id)
        self.controller.resolve_capacity_overflow()
        self.assertIsNone(self.controller.session)
        self.assertEqual(sum(unit.kind == 'fighter' and unit.owner == 'sol'
                             for unit in self.home.units), 3)

    def test_capacity_is_rechecked_after_space_combat_destroys_capacity_ship(self):
        self.target.units.clear()
        carrier = Unit('combat-capacity-carrier', 'carrier', 'sol', self.player.color_code,
                       UnitLocation(Region.SPACE))
        fighters = [Unit(f'combat-capacity-fighter-{index}', 'fighter', 'sol', self.player.color_code,
                         UnitLocation(Region.SPACE)) for index in range(2)]
        enemy = Unit('combat-capacity-enemy', 'cruiser', 'hacan', 'ylw', UnitLocation(Region.SPACE))
        self.target.units.extend([carrier, *fighters, enemy])
        session = self.controller.activate(self.player, self.target.position)
        session.combat_type = 'space'
        session.combat_factions = ('sol', 'hacan')
        session.stage = 'combat_end'
        self.target.units.remove(carrier)
        self.target.units.remove(enemy)

        self.controller._finish_combat_round(session)

        self.assertEqual(session.stage, 'capacity_overflow')
        self.assertEqual(session.capacity_required, 2)

    def test_space_combat_rolls_hits_sustains_damage_and_destroys_carrier_cargo(self):
        self.player.command_pools['fleet'] = 6
        defender = Unit('hacan-test-dread', 'dreadnought', 'hacan', 'ylw', UnitLocation(Region.SPACE))
        self.target.units.append(defender)
        session = self.controller.activate(self.player, self.target.position)
        source = session.sources[self.home.position]
        carrier = next(unit for unit in source.ships if unit.kind == 'carrier')
        infantry = next(unit for unit in source.passengers if unit.kind == 'infantry')
        session.toggle(carrier.unit_id)
        session.toggle(infantry.unit_id)
        self.controller.confirm()
        self.assertEqual(session.stage, 'space_combat')

        with patch('movement.random.randint', side_effect=(10, 1)):
            self.controller.advance_combat()
        self.assertEqual(session.combat_hits, {'sol': 0, 'hacan': 1})
        self.controller.assign_combat_hit('hacan', 'dreadnought')
        self.assertTrue(self.controller.combat_assignments_complete(session))
        self.controller.advance_combat()
        self.assertTrue(defender.damaged)
        self.assertEqual(session.stage, 'space_combat')

        with patch('movement.random.randint', side_effect=(1, 10)):
            self.controller.advance_combat()
        self.controller.assign_combat_hit('sol', 'carrier')
        self.controller.advance_combat()
        self.assertEqual(session.stage, 'invasion')
        self.assertNotIn(carrier, self.target.units)
        self.assertNotIn(infantry, self.target.units)
        self.controller.establish_control()
        self.assertIsNone(self.controller.session)

        self.assertTrue(self.controller.undo())
        self.assertIs(self.controller.session, session)
        self.assertEqual(session.stage, 'invasion')
        self.assertIn(defender, self.target.units)
        self.assertTrue(defender.damaged)
        self.assertNotIn(carrier, self.home.units)
        self.assertNotIn(carrier, self.target.units)

    def test_two_hits_damage_two_intact_dreadnoughts_before_destroying_either(self):
        dreadnoughts = [Unit(f'hacan-sustain-{index}', 'dreadnought', 'hacan', 'ylw',
                             UnitLocation(Region.SPACE)) for index in range(2)]
        self.target.units.extend(dreadnoughts)
        session = self.controller.activate(self.player, self.target.position)
        carrier = next(unit for unit in session.sources[self.home.position].ships
                       if unit.kind == 'carrier')
        session.toggle(carrier.unit_id)
        self.controller.confirm()
        self.assertEqual(session.stage, 'space_combat')
        session.combat_hits = {'sol': 0, 'hacan': 2}
        session.combat_needs_resolution = True
        self.controller.assign_combat_hit('hacan', 'dreadnought')
        self.controller.assign_combat_hit('hacan', 'dreadnought')
        self.assertEqual(set(session.combat_assignments['hacan']),
                         {unit.unit_id for unit in dreadnoughts})
        self.controller.advance_combat()
        self.assertTrue(all(unit.damaged and unit in self.target.units for unit in dreadnoughts))

    def test_undo_after_combat_and_production_returns_to_production_checkpoint(self):
        planet = self.home.planets[0]
        base = Unit('test-undo-production-base', 'spacedock', self.player.faction,
                    self.player.color_code, UnitLocation(Region.PLANET, planet_id=planet.planet_id))
        self.home.units.append(base)
        session = self.controller.activate(self.player, self.home.position)
        self.controller.confirm()
        session.rolled_any_dice = True  # Represents a combat roll earlier in this activation.
        self.controller.establish_control()
        self.assertEqual(session.stage, 'production')
        self.controller.adjust_production('infantry', 1)
        self.controller.toggle_production_planet(planet.planet_id)
        self.controller.produce()
        self.assertIsNone(self.controller.session)
        self.assertTrue(any(unit.kind == 'infantry' and unit.unit_id.startswith('sol-built-')
                            for unit in self.home.units))

        self.assertTrue(self.controller.undo())
        self.assertIs(self.controller.session, session)
        self.assertEqual(session.stage, 'production')
        self.assertFalse(any(unit.kind == 'infantry' and unit.unit_id.startswith('sol-built-')
                             for unit in self.home.units))
        self.assertEqual(session.production_choices, {})
        self.assertEqual(session.production_planets, set())
        self.assertFalse(self.player.planets[0].exhausted)

    def test_space_cannon_hit_waits_for_player_to_choose_a_casualty(self):
        self.target = next(tile for tile in self.controller.neighbors(self.home)
                           if tile.planets and not tile.command_tokens and
                           any(self.controller.route(self.home, tile, unit, self.player)
                               for unit in self.home.units if unit.owner == 'sol' and unit.kind == 'carrier'))
        pds = Unit('hacan-space-cannon', 'pds', 'hacan', 'ylw',
                   UnitLocation(Region.PLANET, planet_id=self.target.planets[0].planet_id))
        self.target.units.append(pds)
        session = self.controller.activate(self.player, self.target.position)
        source = session.sources[self.home.position]
        carrier = next(unit for unit in source.ships if unit.kind == 'carrier')
        session.toggle(carrier.unit_id)

        with patch('movement.random.randint', return_value=10):
            self.controller.confirm()

        self.assertTrue(session.cannon_checked)
        self.assertEqual(session.stage, 'space_cannon_assign')
        self.assertIn(carrier, self.controller.space_cannon_assignment_candidates(session))
        self.controller.assign_space_cannon_hit(carrier.unit_id)
        self.assertNotIn(carrier, self.target.units)
        self.assertEqual(session.stage, 'invasion')

    def test_player_can_assign_space_cannon_hit_to_fighter_and_save_loaded_carrier(self):
        target = next(tile for tile in self.controller.neighbors(self.home)
                      if tile.planets and not tile.command_tokens and
                      any(self.controller.route(self.home, tile, unit, self.player)
                          for unit in self.home.units if unit.owner == 'sol' and unit.kind == 'carrier'))
        pds = Unit('manual-choice-pds', 'pds', 'hacan', 'ylw',
                   UnitLocation(Region.PLANET, planet_id=target.planets[0].planet_id))
        target.units.append(pds)
        session = self.controller.activate(self.player, target.position)
        source = session.sources[self.home.position]
        carrier = next(unit for unit in source.ships if unit.kind == 'carrier')
        fighter = next(unit for unit in source.passengers if unit.kind == 'fighter')
        infantry = next(unit for unit in source.passengers if unit.kind == 'infantry')
        for unit in (carrier, fighter, infantry):
            session.toggle(unit.unit_id)

        with patch('movement.random.randint', return_value=10):
            self.controller.confirm()

        self.assertEqual(session.stage, 'space_cannon_assign')
        self.assertEqual({unit.kind for unit in
                          self.controller.space_cannon_assignment_candidates(session)},
                         {'carrier', 'fighter'})
        self.controller.assign_space_cannon_hit(fighter.unit_id)

        self.assertNotIn(fighter, target.units)
        self.assertIn(carrier, target.units)
        self.assertIn(infantry, target.units)
        self.assertEqual(infantry.location.carrier_id, carrier.unit_id)
        self.assertEqual(session.stage, 'invasion')

    def test_space_cannon_miss_keeps_the_entering_ship(self):
        target = next(tile for tile in self.controller.neighbors(self.home)
                      if tile.planets and not tile.command_tokens and
                      any(self.controller.route(self.home, tile, unit, self.player)
                          for unit in self.home.units if unit.owner == 'sol' and unit.kind == 'carrier'))
        planet = target.planets[0]
        target.units.append(Unit('miss-test-pds', 'pds', 'hacan', 'ylw',
                                 UnitLocation(Region.PLANET, planet_id=planet.planet_id)))
        session = self.controller.activate(self.player, target.position)
        carrier = next(unit for unit in session.sources[self.home.position].ships
                       if unit.kind == 'carrier')
        session.toggle(carrier.unit_id)
        with patch('movement.random.randint', return_value=1) as roll:
            self.controller.confirm()
        roll.assert_called_once_with(1, 10)
        self.assertIn(carrier, target.units)
        self.assertTrue(any('1-1=0 miss' in entry and '0 hit(s)' in entry
                            for entry in session.cannon_log), session.cannon_log)

    def test_antimass_deflectors_reduce_incoming_space_cannon_offense(self):
        self.target = next(tile for tile in self.controller.neighbors(self.home)
                           if tile.planets and not tile.command_tokens)
        pds = Unit('antimass-offense-pds', 'pds', 'hacan', 'ylw',
                   UnitLocation(Region.PLANET, planet_id=self.target.planets[0].planet_id))
        ship = Unit('antimass-offense-carrier', 'carrier', 'sol', 'blu',
                    UnitLocation(Region.SPACE))
        self.target.units.extend((pds, ship))
        self.player.technologies = self.player.technologies | {'amd'}
        session = Session(self.player, self.target, {},
                          Snapshot.capture(self.board, self.player, self.players),
                          stage='space_cannon')
        self.controller.session = session

        with patch('movement.random.randint', return_value=6) as roll:
            self.controller.resolve_space_cannon(session)

        roll.assert_called_once_with(1, 10)
        self.assertFalse(session.space_cannon_events)
        self.assertIn('6-1=5 miss', session.cannon_log[0])
        self.assertIn('Antimass Deflectors', session.cannon_log[0])

    def test_antimass_deflectors_reduce_outgoing_space_cannon_offense_targeting_them(self):
        self.target = next(tile for tile in self.controller.neighbors(self.home)
                           if tile.planets and not tile.command_tokens)
        enemy = next(player for player in self.players if player.faction != 'sol')
        enemy.technologies = enemy.technologies | {'amd'}
        pds = Unit('antimass-target-pds', 'pds', 'sol', 'blu',
                   UnitLocation(Region.PLANET, planet_id=self.target.planets[0].planet_id))
        ship = Unit('antimass-target-cruiser', 'cruiser', enemy.faction,
                    enemy.color_code, UnitLocation(Region.SPACE))
        self.target.units.extend((pds, ship))
        session = Session(self.player, self.target, {},
                          Snapshot.capture(self.board, self.player, self.players),
                          stage='space_cannon')
        self.controller.session = session

        with patch('movement.random.randint', return_value=6) as roll:
            self.controller.resolve_space_cannon(session)

        roll.assert_called_once_with(1, 10)
        self.assertFalse(session.space_cannon_events)
        self.assertIn('6-1=5 miss', session.cannon_log[0])
        self.assertIn('Antimass Deflectors', session.cannon_log[0])

    def test_graviton_laser_system_applies_to_all_of_the_players_cannon_units(self):
        self.target = next(tile for tile in self.controller.neighbors(self.home)
                           if tile.planets and not tile.command_tokens)
        enemy = next(player for player in self.players if player.faction != 'sol')
        self.player.technologies = self.player.technologies | {'gls'}
        self.target.units.extend((
            Unit('graviton-pds-one', 'pds', 'sol', 'blu',
                 UnitLocation(Region.PLANET, self.target.planets[0].planet_id)),
            Unit('graviton-pds-two', 'pds', 'sol', 'blu',
                 UnitLocation(Region.PLANET, self.target.planets[0].planet_id)),
            Unit('graviton-enemy-fighter', 'fighter', enemy.faction,
                 enemy.color_code, UnitLocation(Region.SPACE)),
            Unit('graviton-enemy-cruiser', 'cruiser', enemy.faction,
                 enemy.color_code, UnitLocation(Region.SPACE)),
        ))
        session = Session(self.player, self.target, {},
                          Snapshot.capture(self.board, self.player, self.players),
                          stage='space_cannon')
        self.controller.session = session

        with patch('movement.random.randint', return_value=10):
            self.controller.resolve_space_cannon(session)

        self.assertEqual(len(session.space_cannon_events), 2)
        self.assertTrue(all(event['graviton'] for event in session.space_cannon_events))
        self.assertIn('gls', self.player.exhausted_technologies)
        self.assertEqual([unit.kind for unit in self.controller.space_cannon_assignment_candidates(session)],
                         ['cruiser'])

    def test_capacity_is_resolved_between_different_players_space_cannon_rolls(self):
        self.target = next(tile for tile in self.controller.neighbors(self.home)
                           if tile.planets and not tile.command_tokens)
        hacan = next(player for player in self.players if player.faction == 'hacan')
        jolnar = next(player for player in self.players if player.faction == 'jolnar')
        carrier = Unit('cannon-capacity-carrier', 'carrier', 'sol', 'blu',
                       UnitLocation(Region.SPACE))
        cruiser = Unit('cannon-capacity-cruiser', 'cruiser', 'sol', 'blu',
                       UnitLocation(Region.SPACE))
        fighters = [Unit(f'cannon-capacity-fighter-{index}', 'fighter', 'sol', 'blu',
                         UnitLocation(Region.SPACE)) for index in range(2)]
        cannons = [
            Unit('hacan-capacity-pds', 'pds', 'hacan', hacan.color_code,
                 UnitLocation(Region.PLANET, self.target.planets[0].planet_id)),
            Unit('jolnar-capacity-pds', 'pds', 'jolnar', jolnar.color_code,
                 UnitLocation(Region.PLANET, self.target.planets[0].planet_id)),
        ]
        self.target.units.extend((carrier, cruiser, *fighters, *cannons))
        session = Session(self.player, self.target, {},
                          Snapshot.capture(self.board, self.player, self.players),
                          stage='space_cannon', space_cannon_next_stage='invasion')
        self.controller.session = session

        with patch('movement.random.randint', side_effect=(10, 1, 10)) as roll:
            self.controller.resolve_space_cannon(session)
            self.controller.assign_space_cannon_hit(carrier.unit_id)
            ordered_owners = [player for player in self.controller._space_cannon_player_order(session)
                              if player.faction in ('hacan', 'jolnar')]
            first_owner = ordered_owners[0]
            self.assertEqual(roll.call_count, 1 + int('ps' in first_owner.technologies))
            self.assertEqual(session.stage, 'capacity_overflow')
            self.assertEqual(session.capacity_required, 2)
            for fighter in fighters:
                self.controller.toggle_capacity_overflow_unit(fighter.unit_id)
            self.controller.resolve_capacity_overflow()
            expected_total = sum(1 + int('ps' in player.technologies)
                                 for player in ordered_owners)
            self.assertEqual(roll.call_count, expected_total)

    def test_researched_pds_ii_fires_into_adjacent_active_system_at_enemy_ships(self):
        pds_planet = self.home.planets[0]
        pds = Unit('upgraded-sol-pds', 'pds', 'sol', self.player.color_code,
                   UnitLocation(Region.PLANET, planet_id=pds_planet.planet_id))
        self.home.units.append(pds)
        research_technology(self.player, 'pds2', self.board)
        self.assertEqual(pds.profile_id, 'pds2')
        enemy = next(player for player in self.players if player.faction != 'sol')
        target = next(tile for tile in self.board.neighbors(self.home.position)
                      if not tile.command_tokens)
        enemy_ship = Unit('enemy-in-pds-range', 'cruiser', enemy.faction,
                          enemy.color_code, UnitLocation(Region.SPACE))
        target.units.append(enemy_ship)
        session = self.controller.activate(self.player, target.position)

        with patch('movement.random.randint', return_value=10) as roll:
            self.controller.confirm()

        roll.assert_called_once_with(1, 10)
        self.assertEqual(session.stage, 'space_cannon_assign')
        self.assertEqual(session.space_cannon_events[0]['target'], enemy.faction)
        self.assertIn(enemy_ship, self.controller.space_cannon_assignment_candidates(session))
        self.controller.assign_space_cannon_hit(enemy_ship.unit_id)
        self.assertNotIn(enemy_ship, target.units)
        self.assertTrue(any(f'targeting {enemy.faction.upper()}' in line
                            for line in session.cannon_log))

    def test_pds_i_cannot_fire_into_an_adjacent_system(self):
        enemy = next(player for player in self.players if player.faction != 'sol')
        target = next(tile for tile in self.board.neighbors(self.home.position)
                      if not tile.command_tokens)
        enemy_ship = Unit('enemy-outside-pds-i-range', 'cruiser', enemy.faction,
                          enemy.color_code, UnitLocation(Region.SPACE))
        target.units.append(enemy_ship)
        self.home.units.append(Unit('base-sol-pds', 'pds', 'sol', self.player.color_code,
                                    UnitLocation(Region.PLANET, self.home.planets[0].planet_id)))
        session = self.controller.activate(self.player, target.position)
        with patch('movement.random.randint') as roll:
            self.controller.confirm()
        roll.assert_not_called()
        self.assertFalse(session.cannon_log)
        self.assertIn(enemy_ship, target.units)

    def test_active_player_must_choose_between_enemy_space_cannon_targets(self):
        pds_planet = self.home.planets[0]
        pds = Unit('target-choice-sol-pds', 'pds', 'sol', self.player.color_code,
                   UnitLocation(Region.PLANET, planet_id=pds_planet.planet_id), profile_id='pds2')
        self.home.units.append(pds)
        first = next(player for player in self.players if player.faction != 'sol')
        second = next(player for player in self.players
                      if player.faction not in ('sol', first.faction))
        target = next(tile for tile in self.board.neighbors(self.home.position)
                      if not tile.command_tokens)
        target.units.extend((
            Unit('first-enemy-ship', 'cruiser', first.faction, first.color_code,
                 UnitLocation(Region.SPACE)),
            Unit('second-enemy-ship', 'carrier', second.faction, second.color_code,
                 UnitLocation(Region.SPACE)),
        ))
        session = self.controller.activate(self.player, target.position)
        with patch('movement.random.randint', return_value=10) as roll:
            self.controller.confirm()
        roll.assert_not_called()
        self.assertEqual(session.stage, 'space_cannon_choose_target')
        self.assertEqual(set(self.controller.space_cannon_target_options(session)),
                         {first.faction, second.faction})

        with patch('movement.random.randint', return_value=10) as roll:
            self.controller.choose_space_cannon_target(second.faction)
        roll.assert_called_once_with(1, 10)
        self.assertEqual(session.stage, 'space_cannon_assign')
        self.assertEqual(session.space_cannon_events[0]['target'], second.faction)

    def test_bombardment_miss_does_not_destroy_ground_force(self):
        planet = self.target.planets[0]
        self.target.planet_owners[planet.planet_id] = 'hacan'
        defender = Unit('miss-test-infantry', 'infantry', 'hacan', 'ylw',
                        UnitLocation(Region.PLANET, planet_id=planet.planet_id))
        bomber = Unit('miss-test-dread', 'dreadnought', 'sol', 'blu', UnitLocation(Region.SPACE))
        self.target.units.extend((defender, bomber))
        session = self.controller.activate(self.player, self.target.position)
        self.controller.confirm()
        self.assertEqual(session.stage, 'bombardment')
        self.controller.cycle_bombardment_target(bomber.unit_id)
        with patch('movement.random.randint', return_value=1) as roll:
            self.controller.resolve_bombardment()
        roll.assert_called_once_with(1, 10)
        self.assertIn(defender, self.target.units)
        self.assertEqual([result['hit'] for result in session.bombard_rolls], [False])
        self.assertIn('1 miss', session.bombard_log[-1])

    def test_anti_fighter_barrage_rolls_once_before_space_combat(self):
        destroyer = next(unit for unit in self.home.units if unit.owner == 'sol' and unit.kind == 'destroyer')
        enemy_carrier = Unit('hacan-afb-carrier', 'carrier', 'hacan', 'ylw', UnitLocation(Region.SPACE))
        enemy_fighters = [Unit(f'hacan-afb-fighter-{index}', 'fighter', 'hacan', 'ylw',
                               UnitLocation(Region.SPACE)) for index in range(2)]
        self.target.units.extend([enemy_carrier, *enemy_fighters])
        session = self.controller.activate(self.player, self.target.position)
        session.toggle(destroyer.unit_id)

        with patch('movement.random.randint', return_value=10):
            self.controller.confirm()

        self.assertEqual(len(session.afb_rolls['sol']), 2)
        self.assertTrue(all(unit not in self.target.units for unit in enemy_fighters))
        self.assertTrue(session.afb_resolved)
        self.assertFalse(session.space_combat_resolved)
        self.assertEqual(session.stage, 'space_combat')

    def test_retreat_can_use_system_with_own_token_without_spending_another(self):
        destroyer = next(unit for unit in self.home.units if unit.owner == 'sol' and unit.kind == 'destroyer')
        defender = Unit('hacan-retreat-cruiser', 'cruiser', 'hacan', 'ylw', UnitLocation(Region.SPACE))
        self.target.units.append(defender)
        tactical = self.player.command_pools['tactical']
        session = self.controller.activate(self.player, self.target.position)
        session.toggle(destroyer.unit_id)
        self.controller.confirm()
        self.assertEqual(session.stage, 'space_combat')
        self.controller.announce_retreat()
        with patch('movement.random.randint', return_value=1):
            self.controller.advance_combat()
        self.controller.advance_combat()
        self.assertEqual(session.stage, 'retreat_selection')

        self.home.command_tokens.add('sol')
        self.assertIn(self.home, self.controller.retreat_options(session, 'sol'))
        self.controller.resolve_retreat(self.home.position)
        self.assertEqual(session.stage, 'invasion')
        self.assertIn('sol', self.home.command_tokens)
        self.assertEqual(self.player.command_pools['tactical'], tactical - 1)
        self.assertTrue(session.space_combat_resolved)

    def test_ghost_can_retreat_through_quantum_entanglement(self):
        config, board = load_board(ROOT / 'maps/four_player.json',
                                   ('ghost', 'sol', 'jolnar', 'hacan'))
        players = create_players(board, config)
        ghost = next(player for player in players if player.faction == 'ghost')
        sol = next(player for player in players if player.faction == 'sol')
        movement = MovementController(board, players)
        target = next(tile for tile in board.values() if tile.number == 26)
        destination = next(tile for tile in board.values() if tile.number == 39)
        destination.definition = replace(destination.definition, wormholes=('BETA',))
        ghost_ship = Unit('ghost-retreat-wormhole-cruiser', 'cruiser', ghost.faction,
                          ghost.color_code, UnitLocation(Region.SPACE))
        sol_ship = Unit('sol-retreat-wormhole-cruiser', 'cruiser', sol.faction,
                        sol.color_code, UnitLocation(Region.SPACE))
        destination_anchor = Unit('ghost-retreat-destination-anchor', 'cruiser', ghost.faction,
                                  ghost.color_code, UnitLocation(Region.SPACE))
        target.units.extend((ghost_ship, sol_ship))
        destination.units.append(destination_anchor)
        session = Session(sol, target, {}, Snapshot.capture(board, sol, players),
                          stage='retreat_selection', combat_factions=('sol', 'ghost'),
                          retreat_announced='ghost')
        movement.session = session

        self.assertNotIn(destination, movement.neighbors(target))
        self.assertIn(destination, movement.retreat_options(session, ghost.faction))

    def test_fighter_i_only_is_removed_on_retreat_without_placing_a_token(self):
        fighter = Unit('sol-retreat-fighter-i', 'fighter', 'sol', self.player.color_code,
                       UnitLocation(Region.SPACE))
        enemy = next(player for player in self.players if player.faction == 'hacan')
        opponent = Unit('hacan-retreat-carrier', 'carrier', enemy.faction,
                        enemy.color_code, UnitLocation(Region.SPACE))
        self.target.units.extend((fighter, opponent))
        session = Session(self.player, self.target, {},
                          Snapshot.capture(self.board, self.player, self.players),
                          stage='retreat_selection', combat_factions=('sol', 'hacan'),
                          retreat_announced='sol')
        self.controller.session = session
        tactical = self.player.command_pools['tactical']

        self.assertIn(self.home, self.controller.retreat_options(session, 'sol'))
        self.controller.resolve_retreat(self.home.position)

        self.assertNotIn(fighter, self.target.units)
        self.assertNotIn(fighter, self.home.units)
        self.assertNotIn('sol', self.home.command_tokens)
        self.assertEqual(self.player.command_pools['tactical'], tactical)
        self.assertTrue(session.space_combat_resolved)

    def test_retreat_from_gravity_rift_can_remove_ships_without_placing_token(self):
        target = next(tile for tile in self.board.values()
                      if tile.is_gravity_rift and 'gravity_rift' in tile.anomalies)
        destination = next(tile for tile in self.controller.neighbors(target)
                           if not any(unit.owner != 'sol' and unit.location.region == Region.SPACE
                                      for unit in tile.units))
        ship = Unit('sol-retreat-rift-cruiser', 'cruiser', 'sol', self.player.color_code,
                    UnitLocation(Region.SPACE))
        enemy = next(player for player in self.players if player.faction == 'hacan')
        opponent = Unit('hacan-retreat-rift-cruiser', 'cruiser', enemy.faction,
                        enemy.color_code, UnitLocation(Region.SPACE))
        refuge = Unit('sol-retreat-rift-refuge', 'cruiser', 'sol', self.player.color_code,
                      UnitLocation(Region.SPACE))
        target.units.extend((ship, opponent))
        destination.units.append(refuge)
        session = Session(self.player, target, {},
                          Snapshot.capture(self.board, self.player, self.players),
                          stage='retreat_selection', combat_factions=('sol', 'hacan'),
                          retreat_announced='sol')
        self.controller.session = session

        with patch('movement.random.randint', return_value=3) as roll:
            self.controller.resolve_retreat(destination.position)

        roll.assert_called_once_with(1, 10)
        self.assertNotIn(ship, target.units)
        self.assertNotIn(ship, destination.units)
        self.assertNotIn('sol', destination.command_tokens)
        self.assertIn('removed', session.retreat_log)

    def test_retreat_moves_command_token_from_sheet_when_reinforcements_are_empty(self):
        enemy = next(player for player in self.players if player.faction == 'hacan')
        ship = Unit('sol-retreat-pool-cruiser', 'cruiser', 'sol', self.player.color_code,
                    UnitLocation(Region.SPACE))
        opponent = Unit('hacan-retreat-pool-cruiser', 'cruiser', enemy.faction,
                        enemy.color_code, UnitLocation(Region.SPACE))
        self.target.units.extend((ship, opponent))
        session = Session(self.player, self.target, {},
                          Snapshot.capture(self.board, self.player, self.players),
                          stage='retreat_selection', combat_factions=('sol', 'hacan'),
                          retreat_announced='sol')
        self.controller.session = session
        token_tiles = [tile for tile in self.board.values()
                       if tile not in (self.target, self.home)]
        for tile in token_tiles[:8]:
            tile.command_tokens.add('sol')
        self.assertEqual(command_tokens_in_play(self.player, self.board), 16)
        self.assertIn(self.home, self.controller.retreat_options(session, 'sol'))
        fleet_before = self.player.command_pools['fleet']

        self.controller.resolve_retreat(self.home.position)

        self.assertEqual(session.stage, 'retreat_token_pool')
        self.assertEqual(session.retreat_destination_pending, self.home.position)
        self.assertIn(ship, self.target.units)
        self.controller.resolve_retreat(self.home.position, 'fleet')

        self.assertIn(ship, self.home.units)
        self.assertIn('sol', self.home.command_tokens)
        self.assertEqual(self.player.command_pools['fleet'], fleet_before - 1)
        self.assertEqual(command_tokens_in_play(self.player, self.board), 16)

    def test_bombardment_assigns_planet_and_removes_enemy_ground_force(self):
        planet = self.target.planets[0]
        planet_owner = 'hacan'
        self.target.planet_owners[planet.planet_id] = planet_owner
        defender = Unit('hacan-bombard-infantry', 'infantry', planet_owner, 'ylw',
                        UnitLocation(Region.PLANET, planet_id=planet.planet_id))
        dreadnought = Unit('sol-bombard-dread', 'dreadnought', 'sol', 'blu', UnitLocation(Region.SPACE))
        self.target.units.extend((defender, dreadnought))
        session = self.controller.activate(self.player, self.target.position)
        self.controller.confirm()
        self.assertEqual(session.stage, 'bombardment')
        self.controller.cycle_bombardment_target(dreadnought.unit_id)
        self.assertEqual(session.bombard_targets[dreadnought.unit_id], planet.planet_id)

        with patch('movement.random.randint', return_value=10):
            self.controller.resolve_bombardment()

        self.assertNotIn(defender, self.target.units)
        self.assertTrue(session.bombard_rolls)
        self.assertEqual(session.stage, 'invasion')

    def test_planetary_shield_cancels_bombardment_and_local_pds_defends_landing_planet(self):
        target = next(tile for tile in self.controller.neighbors(self.home)
                      if tile.planets and any(self.controller.route(self.home, tile, unit, self.player)
                                             for unit in self.home.units if unit.owner == 'sol' and unit.kind == 'carrier'))
        planet = target.planets[0]
        target.planet_owners[planet.planet_id] = 'hacan'
        pds = Unit('hacan-planetary-shield-pds', 'pds', 'hacan', 'ylw',
                   UnitLocation(Region.PLANET, planet_id=planet.planet_id))
        dreadnought = Unit('sol-shield-dread', 'dreadnought', 'sol', 'blu', UnitLocation(Region.SPACE))
        target.units.extend((pds, dreadnought))
        session = self.controller.activate(self.player, target.position)
        source = session.sources[self.home.position]
        carrier = next(unit for unit in source.ships if unit.kind == 'carrier')
        infantry = [unit for unit in source.passengers if unit.kind == 'infantry'][:2]
        session.toggle(carrier.unit_id)
        for unit in infantry:
            session.toggle(unit.unit_id)

        with patch('movement.random.randint', return_value=1):
            self.controller.confirm()
        self.assertEqual(session.stage, 'invasion')
        self.assertTrue(session.bombardment_cancelled)
        for unit in infantry:
            self.controller.cycle_landing(unit.unit_id)
        with patch('movement.random.randint', return_value=10):
            self.controller.establish_control()
        if session.stage == 'space_cannon_assign':
            candidates = self.controller.space_cannon_assignment_candidates(session)
            self.controller.assign_space_cannon_hit(candidates[0].unit_id)

        self.assertTrue(session.defense_log)
        self.assertEqual(sum(unit.owner == 'sol' and unit.kind == 'infantry' and
                             unit.location.region == Region.PLANET and
                             unit.location.planet_id == planet.planet_id for unit in target.units), 1)
        self.assertEqual(target.planet_owners[planet.planet_id], 'sol')

    def test_planetary_space_cannon_miss_leaves_landing_force_alive(self):
        target = next(tile for tile in self.controller.neighbors(self.home)
                      if tile.planets and any(self.controller.route(self.home, tile, unit, self.player)
                                             for unit in self.home.units if unit.kind == 'carrier'))
        planet = target.planets[0]
        target.units.append(Unit('defense-miss-pds', 'pds', 'hacan', 'ylw',
                                 UnitLocation(Region.PLANET, planet.planet_id)))
        session = self.controller.activate(self.player, target.position)
        source = session.sources[self.home.position]
        carrier = next(unit for unit in source.ships if unit.kind == 'carrier')
        infantry = next(unit for unit in source.passengers if unit.kind == 'infantry')
        session.toggle(carrier.unit_id)
        session.toggle(infantry.unit_id)
        with patch('movement.random.randint', return_value=1):
            self.controller.confirm()
        self.controller.cycle_landing(infantry.unit_id)
        with patch('movement.random.randint', return_value=1):
            self.controller.establish_control()
        self.assertIn(infantry, target.units)
        self.assertTrue(any('1-1=0 miss' in entry and '0 hit(s)' in entry
                            for entry in session.defense_log), session.defense_log)

    def test_planetary_space_cannon_hit_waits_for_active_player_to_choose_ground_casualty(self):
        target = next(tile for tile in self.controller.neighbors(self.home)
                      if tile.planets and any(self.controller.route(self.home, tile, unit, self.player)
                                             for unit in self.home.units if unit.kind == 'carrier'))
        planet = target.planets[0]
        hacan = next(player for player in self.players if player.faction == 'hacan')
        pds = Unit('defense-hit-pds', 'pds', 'hacan', hacan.color_code,
                   UnitLocation(Region.PLANET, planet.planet_id))
        sol_mech = Unit('defense-choice-mech', 'mech', 'sol', self.player.color_code,
                        UnitLocation(Region.PLANET, planet.planet_id))
        sol_infantry = Unit('defense-choice-infantry', 'infantry', 'sol', self.player.color_code,
                            UnitLocation(Region.PLANET, planet.planet_id))
        hacan_infantry = Unit('defense-choice-defender', 'infantry', 'hacan', hacan.color_code,
                              UnitLocation(Region.PLANET, planet.planet_id))
        target.units.extend((pds, sol_mech, sol_infantry, hacan_infantry))
        session = Session(self.player, target, {}, Snapshot.capture(self.board, self.player, self.players),
                          stage='invasion', landed_planets=[planet.planet_id])
        self.controller.session = session

        with patch('movement.random.randint', return_value=10):
            resolved = self.controller.resolve_planetary_cannon_defense(session)

        self.assertFalse(resolved)
        self.assertEqual('space_cannon_assign', session.stage)
        self.assertEqual({sol_mech.unit_id, sol_infantry.unit_id},
                         {unit.unit_id for unit in self.controller.space_cannon_assignment_candidates(session)})
        self.controller.assign_space_cannon_hit(sol_infantry.unit_id)

        self.assertNotIn(sol_infantry, target.units)
        self.assertIn(sol_mech, target.units)
        self.assertFalse(sol_mech.damaged)
        self.assertTrue(any('Infantry on' in line and 'destroyed' in line
                            for line in session.defense_log), session.defense_log)

    def test_planetary_space_cannon_resolves_each_planet_after_its_hits_are_assigned(self):
        target = next(tile for tile in self.board.values() if len(tile.planets) >= 2)
        hacan = next(player for player in self.players if player.faction == 'hacan')
        first, second = target.planets[:2]
        first_pds = Unit('defense-queue-pds-1', 'pds', 'hacan', hacan.color_code,
                         UnitLocation(Region.PLANET, first.planet_id))
        second_pds = Unit('defense-queue-pds-2', 'pds', 'hacan', hacan.color_code,
                          UnitLocation(Region.PLANET, second.planet_id))
        first_infantry = Unit('defense-queue-infantry-1', 'infantry', 'sol', self.player.color_code,
                              UnitLocation(Region.PLANET, first.planet_id))
        second_infantry = Unit('defense-queue-infantry-2', 'infantry', 'sol', self.player.color_code,
                               UnitLocation(Region.PLANET, second.planet_id))
        target.units.extend((first_pds, second_pds, first_infantry, second_infantry))
        session = Session(self.player, target, {}, Snapshot.capture(self.board, self.player, self.players),
                          stage='invasion', landed_planets=[first.planet_id, second.planet_id])
        self.controller.session = session

        with patch('movement.random.randint', side_effect=[10, 1]) as roll:
            self.assertFalse(self.controller.resolve_planetary_cannon_defense(session))
            self.assertEqual(1, roll.call_count)
            self.controller.assign_space_cannon_hit(first_infantry.unit_id)

        self.assertEqual(2, roll.call_count)
        self.assertNotIn(first_infantry, target.units)
        self.assertIn(second_infantry, target.units)
        self.assertTrue(any(f'PDS on {second.planet_id}' in line and '0 hit(s)' in line
                            for line in session.defense_log), session.defense_log)

    def test_plasma_scoring_adds_one_space_cannon_die_on_each_invaded_planet(self):
        target = next(tile for tile in self.board.values() if len(tile.planets) >= 2)
        enemy = next(player for player in self.players if player.faction != 'sol')
        enemy.technologies = enemy.technologies | {'ps'}
        planets = target.planets[:2]
        for index, planet in enumerate(planets):
            target.units.extend((
                Unit(f'plasma-defense-pds-{index}', 'pds', enemy.faction,
                     enemy.color_code, UnitLocation(Region.PLANET, planet.planet_id)),
                Unit(f'plasma-defense-infantry-{index}', 'infantry', 'sol', 'blu',
                     UnitLocation(Region.PLANET, planet.planet_id)),
            ))
        session = Session(self.player, target, {},
                          Snapshot.capture(self.board, self.player, self.players),
                          stage='space_cannon_defense',
                          landed_planets=[planet.planet_id for planet in planets])
        self.controller.session = session

        with patch('movement.random.randint', return_value=1) as roll:
            self.controller.resolve_planetary_cannon_defense(session)

        self.assertEqual(roll.call_count, 4)
        self.assertEqual(sum('Plasma Scoring +1 die' in line
                             for line in session.defense_log), 2)

    def test_ground_battles_resolve_landed_planets_in_order_then_capture_them(self):
        target = next(tile for tile in self.board.neighbors(self.home.position)
                      if len(tile.planets) >= 2 and not tile.command_tokens)
        hacan = next(player for player in self.players if player.faction == 'hacan')
        planets = target.planets[:2]
        defenders = []
        for index, planet in enumerate(planets):
            target.planet_owners[planet.planet_id] = 'hacan'
            defender = Unit(f'hacan-defender-{planet.planet_id}', 'infantry', 'hacan', hacan.color_code,
                            UnitLocation(Region.PLANET, planet_id=planet.planet_id))
            target.units.append(defender)
            defenders.append(defender)
            hacan.planets.append(PlanetCard(planet))
        sol_cards = list(self.player.planets)
        hacan_cards = list(hacan.planets)

        session = self.controller.activate(self.player, target.position)
        source = session.sources[self.home.position]
        carrier = next(unit for unit in source.ships if unit.kind == 'carrier')
        infantry = [unit for unit in source.passengers if unit.kind == 'infantry'][:2]
        session.toggle(carrier.unit_id)
        for unit in infantry:
            session.toggle(unit.unit_id)
        self.controller.confirm()
        for unit, planet in zip(infantry, planets):
            cycles = 1 + planets.index(planet)
            for _ in range(cycles):
                self.controller.cycle_landing(unit.unit_id)
        self.controller.establish_control()

        self.assertEqual(session.stage, 'ground_combat')
        self.assertEqual(session.combat_planet_id, planets[0].planet_id)
        with patch('movement.random.randint', side_effect=(10, 1)):
            self.controller.advance_combat()
        self.controller.assign_combat_hit('hacan', 'infantry')
        self.controller.advance_combat()
        self.assertEqual(session.stage, 'ground_combat')
        self.assertEqual(session.combat_planet_id, planets[1].planet_id)
        self.assertEqual(target.planet_owners[planets[0].planet_id], 'sol')

        with patch('movement.random.randint', side_effect=(10, 1)):
            self.controller.advance_combat()
        self.controller.assign_combat_hit('hacan', 'infantry')
        self.controller.advance_combat()
        self.assertEqual(session.stage, 'complete')
        self.assertIsNone(self.controller.session)
        self.assertTrue(all(target.planet_owners[p.planet_id] == 'sol' for p in planets))
        self.assertTrue(all(next(card for card in self.player.planets if card.planet.planet_id == p.planet_id).exhausted
                            for p in planets))

        self.assertTrue(self.controller.undo())
        self.assertEqual(self.player.planets, sol_cards)
        self.assertEqual(hacan.planets, hacan_cards)
        self.assertTrue(all(target.planet_owners[p.planet_id] == 'hacan' for p in planets))
        self.assertTrue(all(defender in target.units for defender in defenders))

    def test_ground_defender_win_keeps_planet_control(self):
        target = next(tile for tile in self.board.neighbors(self.home.position)
                      if tile.planets and not tile.command_tokens)
        planet = target.planets[0]
        hacan = next(player for player in self.players if player.faction == 'hacan')
        defender = Unit('hacan-ground-defender', 'infantry', 'hacan', hacan.color_code,
                        UnitLocation(Region.PLANET, planet_id=planet.planet_id))
        target.units.append(defender)
        target.planet_owners[planet.planet_id] = 'hacan'
        hacan.planets.append(PlanetCard(planet))

        session = self.controller.activate(self.player, target.position)
        source = session.sources[self.home.position]
        carrier = next(unit for unit in source.ships if unit.kind == 'carrier')
        infantry = next(unit for unit in source.passengers if unit.kind == 'infantry')
        session.toggle(carrier.unit_id)
        session.toggle(infantry.unit_id)
        self.controller.confirm()
        self.controller.cycle_landing(infantry.unit_id)
        self.controller.establish_control()
        with patch('movement.random.randint', side_effect=(1, 10)):
            self.controller.advance_combat()
        self.controller.assign_combat_hit('sol', 'infantry')
        self.controller.advance_combat()

        self.assertIsNone(self.controller.session)
        self.assertNotIn(infantry, target.units)
        self.assertIn(defender, target.units)
        self.assertEqual(target.planet_owners[planet.planet_id], 'hacan')
        self.assertNotIn(planet.planet_id, {card.planet.planet_id for card in self.player.planets})

    def test_loaded_infantry_can_capture_one_planet_and_fight_on_another(self):
        target = next(tile for tile in self.board.neighbors(self.home.position)
                      if len(tile.planets) >= 2 and not tile.command_tokens)
        first_planet, contested_planet = target.planets[:2]
        hacan = next(player for player in self.players if player.faction == 'hacan')
        defender = Unit('hacan-second-planet-defender', 'infantry', 'hacan', hacan.color_code,
                        UnitLocation(Region.PLANET, planet_id=contested_planet.planet_id))
        target.units.append(defender)
        target.planet_owners[contested_planet.planet_id] = 'hacan'
        hacan.planets.append(PlanetCard(contested_planet))
        original_sol_cards = list(self.player.planets)

        session = self.controller.activate(self.player, target.position)
        source = session.sources[self.home.position]
        carrier = next(unit for unit in source.ships if unit.kind == 'carrier')
        infantry = [unit for unit in source.passengers if unit.kind == 'infantry'][:2]
        session.toggle(carrier.unit_id)
        for unit in infantry:
            session.toggle(unit.unit_id)
        self.assertEqual(session.cargo_values(source), (2, carrier.capacity))
        self.controller.confirm()
        self.controller.cycle_landing(infantry[0].unit_id)
        self.controller.cycle_landing(infantry[1].unit_id)
        self.controller.cycle_landing(infantry[1].unit_id)
        self.controller.establish_control()

        self.assertEqual(target.planet_owners[first_planet.planet_id], 'sol')
        self.assertEqual(session.stage, 'ground_combat')
        self.assertEqual(session.combat_planet_id, contested_planet.planet_id)
        with patch('movement.random.randint', side_effect=(10, 1)):
            self.controller.advance_combat()
        self.controller.assign_combat_hit('hacan', 'infantry')
        self.controller.advance_combat()

        self.assertIsNone(self.controller.session)
        self.assertEqual(target.planet_owners[first_planet.planet_id], 'sol')
        self.assertEqual(target.planet_owners[contested_planet.planet_id], 'sol')
        self.assertEqual(infantry[0].location.planet_id, first_planet.planet_id)
        self.assertEqual(infantry[1].location.planet_id, contested_planet.planet_id)
        self.assertTrue(next(card for card in self.player.planets
                             if card.planet.planet_id == contested_planet.planet_id).exhausted)

        self.assertTrue(self.controller.undo())
        self.assertEqual(self.player.planets, original_sol_cards)
        self.assertEqual(target.planet_owners[contested_planet.planet_id], 'hacan')
        self.assertIn(defender, target.units)

    def test_debug_command_token_uses_tactical_reserve(self):
        tactical = self.player.command_pools['tactical']
        self.controller.add_command_token(self.player, self.target.position)
        self.assertIn(self.player.faction, self.target.command_tokens)
        self.assertEqual(self.player.command_pools['tactical'], tactical - 1)
        with self.assertRaises(MovementError):
            self.controller.add_command_token(self.player, self.target.position)

    def test_ship_production_goes_to_space_and_skipping_refunds_exhausted_planets(self):
        self.player.command_pools['fleet'] = 4
        planet = self.home.planets[0]
        card = next(card for card in self.player.planets if card.planet.planet_id == planet.planet_id)
        before_ships = sum(unit.kind == 'cruiser' for unit in self.home.units)
        self.player.trade_goods = 2
        session = self.controller.activate(self.player, self.home.position)
        self.controller.confirm()
        self.controller.establish_control()
        self.assertEqual(session.stage, 'production')
        self.controller.adjust_production('cruiser', 1)
        self.controller.change_production_trade_goods(2)
        self.controller.produce()
        produced = [unit for unit in self.home.units if unit.kind == 'cruiser']
        self.assertEqual(len(produced), before_ships + 1)
        self.assertEqual(produced[-1].location.region, Region.SPACE)
        self.assertEqual(self.player.trade_goods, 0)
        self.assertTrue(self.controller.undo())
        self.assertEqual(sum(unit.kind == 'cruiser' for unit in self.home.units), before_ships)
        self.assertEqual(self.player.trade_goods, 2)

        session = self.controller.activate(self.player, self.home.position)
        self.controller.confirm()
        self.controller.establish_control()
        self.controller.toggle_production_planet(planet.planet_id)
        self.assertTrue(card.exhausted)
        self.controller.skip_production()
        self.assertFalse(card.exhausted)
        self.assertIsNone(self.controller.session)


class SaarFloatingFactoryTests(unittest.TestCase):
    def setUp(self):
        config, self.board = load_board(factions=('sol', 'saar', 'hacan'))
        self.players = create_players(self.board, config)
        self.saar = next(player for player in self.players if player.faction == 'saar')
        self.controller = MovementController(self.board, self.players)
        self.home = next(tile for tile in self.board.values()
                         if any(planet.faction_homeworld == 'saar' for planet in tile.planets))
        self.factory = next(unit for unit in self.home.units
                            if unit.owner == 'saar' and unit.kind == 'spacedock')

    def test_saar_can_produce_infantry_into_space_and_move_it_with_factory(self):
        # No Saar-controlled planet in the active system: the Floating Factory
        # can still produce ground forces into space, subject to its capacity.
        self.home.planet_owners.clear()
        self.saar.trade_goods = 1
        session = self.controller.activate(self.saar, self.home.position)
        self.controller.confirm()
        self.controller.establish_control()
        self.assertEqual(session.stage, 'production')

        session.production_choices['infantry'] = 2
        self.controller.change_production_trade_goods(1)
        self.controller.produce()

        infantry = [unit for unit in self.home.units if unit.owner == 'saar' and
                    unit.kind == 'infantry' and unit.location.region == Region.TRANSPORT and
                    unit.location.carrier_id == self.factory.unit_id]
        self.assertEqual(len(infantry), 2)
        self.assertGreaterEqual(self.controller._capacity_value(self.home, 'saar'), self.factory.capacity)
        self.assertEqual(self.controller.capacity_overflow(self.home, 'saar'), 0)

        # The activation token locks the source system until the round ends.
        # Clear it here to model the next round, then verify both factory and
        # cargo are included in the normal movement flow.
        self.home.command_tokens.discard('saar')
        destination = next(tile for tile in self.controller.neighbors(self.home)
                           if 'saar' not in tile.command_tokens and
                           self.controller.route(self.home, tile, self.factory, self.saar))
        movement = self.controller.activate(self.saar, destination.position)
        self.assertIn(self.factory, movement.sources[self.home.position].ships)
        movement.toggle(self.factory.unit_id)
        self.controller.confirm()

        self.assertIn(self.factory, destination.units)
        self.assertTrue(all(unit in destination.units for unit in infantry))
        self.assertTrue(all(unit in self.controller.landing_forces(movement) for unit in infantry))


if __name__ == '__main__':
    unittest.main()
