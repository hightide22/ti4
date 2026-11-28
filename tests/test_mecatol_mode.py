from random import Random
from types import SimpleNamespace

from board import adjacent_tiles, load_board
from ai_planner import _distances
from game_ai import GameAI
from mecatol_mode import (EMPTY_SYSTEMS, HOME_FRONTIERS, HOME_SLOTS, MODE_ID,
                          VICTORY_POINTS_TO_WIN, award_status_point,
                          generate_mecatol_map, hex_distance, hex_ring,
                          player_slice, player_slice_candidates,
                          randomize_bot_home_slots)
from movement import MovementController
from player import create_players
from turn_order import TurnOrder


FACTIONS = ('sol', 'jolnar', 'hacan', 'letnev', 'arborec', 'ghost')


def sectors():
    return [[position for radius in range(1, 6) for position in hex_ring(radius)
             if player_slice(position) == sector]
            for sector in range(6)]


def test_generated_galaxy_has_five_rings_six_homes_and_center():
    config = generate_mecatol_map(factions=FACTIONS, rng=Random(7))
    loaded, board = load_board(config, FACTIONS)

    assert loaded['mode'] == MODE_ID
    assert sum(hex_distance(position) <= 5 for position in board) == 91
    assert len(board.home_tiles) == 6
    assert sum(tile.number == 18 for tile in board.values()) == 1
    assert sum(tile.number == 17 for tile in board.values()) == 1
    assert sum(tile.number == 82 for tile in board.values()) == 1
    assert not any(tile.number in EMPTY_SYSTEMS for tile in board.values())
    assert all(tile.planets or tile.anomalies or tile.wormholes or tile.number == 17
               for tile in board.values())

    ghost_slot = HOME_SLOTS[FACTIONS.index('ghost')]
    gate = board[ghost_slot]
    ghost_home = next(tile for tile in board.values() if tile.number == 51)
    nexus = next(tile for tile in board.values() if tile.number == 82)
    assert gate.number == 17
    assert ghost_home.position != ghost_slot
    assert hex_distance(ghost_home.position) == 7
    assert board.neighbors(ghost_home.position) == []
    assert adjacent_tiles(board, ghost_home) == [gate]
    assert not gate.units
    assert len(ghost_home.units) == 10
    assert hex_distance(nexus.position) == 5
    assert nexus.system_id == '82a'
    assert [planet.planet_id for planet in nexus.planets] == ['mallice']
    assert all(hex_distance((nexus.position[0] - home[0],
                             nexus.position[1] - home[1])) > 1
               for home in HOME_SLOTS)


def test_all_home_positions_have_the_same_distance_to_mecatol():
    assert {hex_distance(position) for position in HOME_SLOTS} == {5}
    assert all(hex_distance((home[0] - frontier[0], home[1] - frontier[1])) == 1
               for home, frontier in zip(HOME_SLOTS, HOME_FRONTIERS))
    assert all(hex_distance(position) == 1 for position in hex_ring(1))


def test_player_slices_are_centered_on_the_six_home_axes():
    for radius in range(1, 6):
        counts = [sum(player_slice(position) == sector for position in hex_ring(radius))
                  for sector in range(6)]
        assert counts == [radius] * 6


def test_mecatol_rim_and_home_frontier_are_value_balanced():
    config = generate_mecatol_map(factions=FACTIONS, rng=Random(11))
    _, board = load_board(config, FACTIONS)

    for position in hex_ring(1):
        assert sum(planet.resources + planet.influence
                   for planet in board[position].planets) == 6
    for position in HOME_FRONTIERS:
        assert sum(planet.resources + planet.influence
                   for planet in board[position].planets) == 4


def test_planet_yields_are_balanced_by_rotational_lane():
    for seed in range(12):
        factions = randomize_bot_home_slots(FACTIONS, human_slot=0, rng=Random(seed))
        _, board = load_board(generate_mecatol_map(factions=factions, rng=Random(seed + 30)),
                              factions)
        ghost_home = next(tile for tile in board.values()
                          if any(planet.faction_homeworld == 'ghost'
                                 for planet in tile.planets))
        gate = next(tile for tile in board.values() if tile.number == 17)
        nexus = next(tile for tile in board.values() if tile.number == 82)
        assert board.neighbors(ghost_home.position) == []
        assert adjacent_tiles(board, ghost_home) == [gate]
        assert nexus.position != ghost_home.position
        assert nexus.system_id == '82a' and any(p.planet_id == 'mallice'
                                                 for p in nexus.planets)
        assert all(hex_distance((nexus.position[0] - home[0],
                                 nexus.position[1] - home[1])) > 1
                   for home in HOME_SLOTS)
        yields = []
        traits = []
        routes = []
        slice_values = [[0] * 9 for _ in range(6)]
        for sector, positions in enumerate(sectors()):
            for position in positions:
                tile = board[position]
                planets = tile.planets
                slice_values[sector][0] += sum(p.resources for p in planets)
                slice_values[sector][1] += sum(p.influence for p in planets)
                slice_values[sector][2] += len(planets)
                slice_values[sector][3] += sum(len(p.tech_specialties) for p in planets)
                slice_values[sector][4] += sum(p.planet_type == 'CULTURAL'
                                                for p in planets)
                slice_values[sector][5] += sum(p.planet_type == 'INDUSTRIAL'
                                                for p in planets)
                slice_values[sector][6] += sum(p.planet_type == 'HAZARDOUS'
                                                for p in planets)
                slice_values[sector][7] += len(tile.wormholes)
                slice_values[sector][8] += bool(tile.anomalies)
        if 'ghost' in factions:
            ghost_home = next(tile for tile in board.values()
                              if any(planet.faction_homeworld == 'ghost'
                                     for planet in tile.planets))
            ghost_sector = factions.index('ghost')
            planets = ghost_home.planets
            slice_values[ghost_sector][0] += sum(p.resources for p in planets)
            slice_values[ghost_sector][1] += sum(p.influence for p in planets)
            slice_values[ghost_sector][2] += len(planets)
            slice_values[ghost_sector][3] += sum(len(p.tech_specialties)
                                                 for p in planets)
            slice_values[ghost_sector][4] += sum(p.planet_type == 'CULTURAL'
                                                 for p in planets)
            slice_values[ghost_sector][5] += sum(p.planet_type == 'INDUSTRIAL'
                                                 for p in planets)
            slice_values[ghost_sector][6] += sum(p.planet_type == 'HAZARDOUS'
                                                 for p in planets)
        yields = [values[:4] for values in slice_values]
        traits = [values[4:7] for values in slice_values]
        routes = [values[7:9] for values in slice_values]
        assert max(value[0] for value in yields) - min(value[0] for value in yields) <= 4, seed
        assert max(value[1] for value in yields) - min(value[1] for value in yields) <= 2, seed
        assert max(value[2] for value in yields) - min(value[2] for value in yields) <= 3, seed
        assert max(value[3] for value in yields) - min(value[3] for value in yields) <= 2, seed
        for trait in range(3):
            assert max(value[trait] for value in traits) - min(
                value[trait] for value in traits) <= 3, seed
        for feature in range(2):
            assert max(value[feature] for value in routes) - min(
                value[feature] for value in routes) <= 2, seed


def test_third_ring_has_three_alpha_and_three_beta_wormhole_routes():
    config = generate_mecatol_map(factions=FACTIONS, rng=Random(23))
    _, board = load_board(config, FACTIONS)
    ring_three_holes = [board[position].wormholes for position in hex_ring(3)[::3]]

    assert ring_three_holes.count(('ALPHA',)) == 3
    assert ring_three_holes.count(('BETA',)) == 3
    assert sum(bool(board[position].planets)
               for position in hex_ring(3)[::3]) == 3
    assert sum(bool(board[position].planets) for position in hex_ring(3)) >= 12


def test_every_anomaly_is_on_a_slice_boundary_and_away_from_home_systems():
    _, board = load_board(generate_mecatol_map(factions=FACTIONS, rng=Random(87)),
                          FACTIONS)
    ring_two, ring_four = hex_ring(2), hex_ring(4)
    safe_corridor_slots = {ring_two[seam * 2 + 1] for seam in range(6)} | {
        ring_four[seam * 4 + 2] for seam in range(6)}
    anomaly_tiles = [tile for tile in board.values() if tile.anomalies]

    assert len(anomaly_tiles) == 9
    assert all(tile.position in safe_corridor_slots for tile in anomaly_tiles)
    assert all(len(player_slice_candidates(tile.position)) == 2
               for tile in anomaly_tiles)
    assert all(min(hex_distance((tile.position[0] - home[0],
                                 tile.position[1] - home[1]))
                   for home in HOME_SLOTS) >= 3 for tile in anomaly_tiles)
    assert sum(hex_distance(tile.position) == 2 for tile in anomaly_tiles) == 6
    assert sum(hex_distance(tile.position) == 4 for tile in anomaly_tiles) == 3


def test_generated_map_fills_five_rings_and_places_mallice_on_the_outer_edge():
    config = generate_mecatol_map(factions=FACTIONS, rng=Random(71))
    _, board = load_board(config, FACTIONS)
    core = [tile for tile in board.values() if hex_distance(tile.position) <= 5]
    nexus = next(tile for tile in board.values() if tile.number == 82)

    assert len(core) == 91
    assert len({tile.position for tile in core}) == 91
    assert all(tile.planets or tile.anomalies or tile.wormholes or tile.number == 17
               for tile in core)
    assert hex_distance(nexus.position) == 5
    assert any(planet.planet_id == 'mallice' for planet in nexus.planets)
    assert all(hex_distance((nexus.position[0] - home[0],
                             nexus.position[1] - home[1])) > 1
               for home in HOME_SLOTS)


def test_sol_and_creuss_use_distinct_component_and_map_colors():
    factions = ('sol', 'jolnar', 'hacan', 'letnev', 'arborec', 'ghost')
    config, board = load_board(
        generate_mecatol_map(factions=factions, rng=Random(74)), factions)
    players = {player.faction: player for player in create_players(board, config)}
    sol_home = next(tile for tile in board.values()
                    if any(planet.faction_homeworld == 'sol' for planet in tile.planets))
    ghost_home = next(tile for tile in board.values()
                      if any(planet.faction_homeworld == 'ghost'
                             for planet in tile.planets))

    assert players['sol'].color_code == 'blu'
    assert players['ghost'].color_code == 'eth'
    assert sol_home.color != ghost_home.color


def test_repeated_planet_systems_use_distinct_planet_ids():
    _, board = load_board(generate_mecatol_map(factions=FACTIONS, rng=Random(91)),
                          FACTIONS)
    planet_ids = [planet.planet_id for tile in board.values() for planet in tile.planets]

    assert len(planet_ids) == len(set(planet_ids))
    assert any('__frontier_' in tile.system_id for tile in board.values())


def test_rival_factions_are_randomized_without_moving_the_human_faction():
    first = randomize_bot_home_slots(FACTIONS, human_slot=2, rng=Random(1))
    second = randomize_bot_home_slots(FACTIONS, human_slot=2, rng=Random(2))

    assert first[2] == second[2] == FACTIONS[2]
    assert set(first) == set(second) == set(FACTIONS)
    assert first != second


def test_each_human_slot_stays_fixed_while_all_rivals_remain_in_their_own_slots():
    for human_slot in range(6):
        result = randomize_bot_home_slots(FACTIONS, human_slot=human_slot,
                                          rng=Random(100 + human_slot))
        assert result[human_slot] == FACTIONS[human_slot]
        assert set(result) == set(FACTIONS)


def test_enemy_home_positions_change_between_games():
    positions_by_game = []
    for seed in (101, 202):
        factions = randomize_bot_home_slots(FACTIONS, human_slot=0, rng=Random(seed))
        config = generate_mecatol_map(factions=factions, rng=Random(seed + 1))
        loaded, _ = load_board(config, factions)
        positions_by_game.append({entry['faction']: (entry['q'], entry['r'])
                                  for entry in loaded['tiles'] if entry.get('faction')})

    assert positions_by_game[0]['sol'] == positions_by_game[1]['sol'] == HOME_SLOTS[0]
    assert any(positions_by_game[0][faction] != positions_by_game[1][faction]
               for faction in set(FACTIONS) - {'sol'})


def test_bot_invasion_plans_reduce_distance_to_mecatol():
    config = generate_mecatol_map(factions=FACTIONS, rng=Random(41))
    config, board = load_board(config, FACTIONS)
    players = create_players(board, config)
    turn = TurnOrder(players)
    movement = MovementController(board, players)
    movement.turn_order = turn
    movement.conquest_mode = True
    window = SimpleNamespace(board=board, turn_order=turn, movement=movement,
                             conquest_mode=True, exploration=None)
    bot_factions = {player.faction for player in players if player.faction != 'sol'}
    ai = GameAI(window, bot_factions)
    center = next(tile for tile in board.values() if tile.number == 18)

    for player in players:
        if player.faction not in bot_factions:
            continue
        plan = ai.best_activation(player)
        assert plan is not None
        distances = _distances(movement, center, player.faction)
        target = board[plan.target]
        source = board[plan.source]
        target_distance = distances[plan.target]
        source_distance = distances[plan.source]
        target_hex_distance = hex_distance((target.position[0] - center.position[0],
                                            target.position[1] - center.position[1]))
        source_hex_distance = hex_distance((source.position[0] - center.position[0],
                                            source.position[1] - center.position[1]))
        assert (target_distance, target_hex_distance) < (source_distance,
                                                         source_hex_distance)
        assert plan.passengers

    jolnar = next(player for player in players if player.faction == 'jolnar')
    plan = ai.best_activation(jolnar)
    carrier = next(unit for tile in board.values() for unit in tile.units
                   if unit.unit_id == plan.ships[0])
    assert carrier.kind == 'carrier'
    session = movement.activate(jolnar, plan.target)
    for unit_id in plan.ships + plan.passengers:
        session.toggle(unit_id)
    movement.confirm()
    assert session.stage == 'invasion'
    assert carrier in session.target.units


def test_status_point_is_awarded_only_to_the_controller_and_ends_at_ten():
    config = generate_mecatol_map(factions=FACTIONS, rng=Random(31))
    _, board = load_board(config, FACTIONS)
    players = [SimpleNamespace(faction=faction, conquest_victory_points=0)
               for faction in FACTIONS]
    mecatol = next(tile for tile in board.values() if tile.number == 18)

    assert award_status_point(board, players) is None
    mecatol.planet_owners['mr'] = 'sol'
    assert award_status_point(board, players) is None
    sol = next(player for player in players if player.faction == 'sol')
    assert sol.conquest_victory_points == 1
    sol.conquest_victory_points = VICTORY_POINTS_TO_WIN - 1

    assert award_status_point(board, players) is sol
    assert sol.conquest_victory_points == VICTORY_POINTS_TO_WIN
