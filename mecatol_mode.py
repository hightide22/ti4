"""Five-ring, six-player Mecatol conquest game mode."""
from __future__ import annotations

import random
from itertools import combinations

from board import DIRECTIONS, TILES


MODE_ID = 'mecatol_conquest'
VICTORY_POINTS_TO_WIN = 10
DEFAULT_FACTIONS = ('sol', 'jolnar', 'hacan', 'letnev', 'winnu', 'sardakk')

HOME_SLOTS = ((5, 0), (5, -5), (0, -5), (-5, 0), (-5, 5), (0, 5))
HOME_FRONTIERS = ((4, 0), (4, -4), (0, -4), (-4, 0), (-4, 4), (0, 4))

# Each system in these two rings has the same total resource + influence value.
# Their assignment to the six radial lanes is balanced for each new game.
MECATOL_RIM_SYSTEMS = (27, 29, 30, 34, 36, 74)  # all 6
HOME_FRONTIER_SYSTEMS = (20, 23, 24, 31, 32, 59)  # all 4
# Keep the six central wormhole routes, but use the planet-bearing Lodor,
# Quann, and Atlas tiles for three of them so the inner map is not a belt of
# barren hexes. The two basic wormhole types still have three routes each.
WORMHOLE_SYSTEMS = (39, 26, 39, 40, 25, 64)
EMPTY_SYSTEMS = (46, 47, 48, 49, 50, 77, 78)
METRIC_WEIGHTS = (500.0, 500.0, 100.0, .8, 100.0, 100.0, 100.0, 100.0, 2.0, 2.0,
                  2.0, 1.2, 1.0, 1.4, 1.2, 2.0)


def hex_distance(position: tuple[int, int]) -> int:
    q, r = position
    return max(abs(q), abs(r), abs(q + r))


def hex_ring(radius: int) -> list[tuple[int, int]]:
    if radius == 0:
        return [(0, 0)]
    position = (radius, 0)
    ring = []
    side_directions = (DIRECTIONS[2], DIRECTIONS[3], DIRECTIONS[4],
                       DIRECTIONS[5], DIRECTIONS[0], DIRECTIONS[1])
    q, r = position
    for dq, dr in side_directions:
        for _ in range(radius):
            ring.append((q, r))
            q, r = q + dq, r + dr
    return ring


def player_slice_candidates(position: tuple[int, int]) -> tuple[int, ...]:
    """Return the home-direction slice(s) nearest a map position.

    Home systems sit on the six radial axes. Comparing axial coordinates in
    the hex grid's Cartesian metric keeps each player's territory centered on
    their home approach instead of splitting it between neighboring players.
    Boundary positions belong to both adjacent slices.
    """
    q, r = position
    scores = []
    for home_q, home_r in HOME_SLOTS:
        direction_q, direction_r = home_q // 5, home_r // 5
        # Twice the Cartesian dot product, kept integral to make boundary
        # ties exact and deterministic.
        scores.append(2 * q * direction_q + 2 * r * direction_r +
                      q * direction_r + r * direction_q)
    best = max(scores)
    return tuple(index for index, score in enumerate(scores) if score == best)


def player_slice(position: tuple[int, int]) -> int:
    """Assign a map tile to one balanced home-axis slice, including seams."""
    candidates = player_slice_candidates(position)
    if len(candidates) == 1:
        return candidates[0]
    if candidates == (0, 5):
        return 0
    return candidates[-1]


def generate_mecatol_map(*, factions=DEFAULT_FACTIONS, rng=None) -> dict:
    """Generate a balanced five-ring map, shuffling equivalent lanes each game."""
    if len(factions) != 6 or len(set(factions)) != 6:
        raise ValueError('Mecatol Conquest requires six different factions.')
    rng = rng or random.Random()
    positions = [position for radius in range(6) for position in hex_ring(radius)]
    by_position = {position: {'q': position[0], 'r': position[1], 'id': 46}
                   for position in positions}

    by_position[(0, 0)]['id'] = 18
    for index, (position, faction) in enumerate(zip(HOME_SLOTS, factions), start=1):
        entry = by_position[position]
        entry.update(id=1, faction=faction, player=f'Player {index}',
                     color=[100, 207, 224], unit_color='blu')
        if faction == 'ghost':
            radial = (position[0] // 5, position[1] // 5)
            # Keep tile 51 detached from the ordinary hex grid; its Delta
            # connection to the Gate is a wormhole, not a shared map edge.
            entry['ghost_home_position'] = [position[0] + 2 * radial[0],
                                            position[1] + 2 * radial[1]]

    # Place Mallice on a true outer-ring tile so it stays visible as part of
    # the generated five-ring galaxy instead of floating as a sixth ring.
    nexus_candidates = [position for position in hex_ring(5)
                        if position not in HOME_SLOTS and
                        all(hex_distance((position[0] - home[0],
                                          position[1] - home[1])) > 1
                            for home in HOME_SLOTS)]
    nexus_position = rng.choice(nexus_candidates)

    # Put every anomaly on an exact seam between two player slices. Use the
    # inner seam cells first, which keeps most anomalies farther from homes.
    anomaly_slots_by_sector = [[] for _ in range(6)]
    home_and_fixed = {17, 18, 82, *WORMHOLE_SYSTEMS, *MECATOL_RIM_SYSTEMS,
                      *HOME_FRONTIER_SYSTEMS}
    anomaly_count = sum(bool(definition.anomalies) and not definition.is_home_system and
                        definition.number not in home_and_fixed
                        for definition in TILES.by_number.values())
    ring_two_anomalies = min(6, anomaly_count)
    ring_four_anomalies = anomaly_count - ring_two_anomalies
    if ring_four_anomalies > 6:
        raise ValueError('Not enough between-slice positions for all anomaly tiles.')
    ring_two, ring_four = hex_ring(2), hex_ring(4)
    ring_two_seams = rng.sample(range(6), ring_two_anomalies)
    for seam in ring_two_seams:
        position = ring_two[seam * 2 + 1]
        anomaly_slots_by_sector[player_slice(position)].append(position)
    near_seam_choices = rng.sample(range(6), ring_four_anomalies)
    for seam in near_seam_choices:
        position = ring_four[seam * 4 + 2]
        anomaly_slots_by_sector[player_slice(position)].append(position)
    anomaly_positions = {position for group in anomaly_slots_by_sector for position in group}

    wormhole_positions = hex_ring(3)[::3]
    reserved = (set(HOME_SLOTS) | set(HOME_FRONTIERS) | set(hex_ring(1)) |
                anomaly_positions | {nexus_position})
    reserved |= set(wormhole_positions) | {(0, 0)}
    sector_positions = [[] for _ in range(6)]
    for radius in range(1, 6):
        for position in hex_ring(radius):
            if position in reserved:
                continue
            sector_positions[player_slice(position)].append(position)

    from factions import faction_catalog
    faction_data = faction_catalog()

    output_cache = {}

    def output_value(system):
        if system not in output_cache:
            definition = TILES[system]
            planets = definition.planets
            wormholes = definition.wormholes
            anomalies = definition.anomalies
            output_cache[system] = (
                sum(planet.resources for planet in planets),
                sum(planet.influence for planet in planets),
                len(planets),
                int(bool(planets)),
                sum(len(planet.tech_specialties) for planet in planets),
                sum(planet.planet_type == 'CULTURAL' for planet in planets),
                sum(planet.planet_type == 'INDUSTRIAL' for planet in planets),
                sum(planet.planet_type == 'HAZARDOUS' for planet in planets),
                int('ALPHA' in wormholes),
                int('BETA' in wormholes),
                len(wormholes),
                int('asteroid_field' in anomalies),
                int('nebula' in anomalies),
                int('gravity_rift' in anomalies),
                int('supernova' in anomalies),
                int(bool(anomalies)),
            )
        return output_cache[system]

    def add_values(left, right):
        return tuple(a + b for a, b in zip(left, right))

    def sum_values(systems):
        total = (0,) * len(METRIC_WEIGHTS)
        for system in systems:
            total = add_values(total, output_value(system))
        return total

    def value_score(values, target):
        return sum(weight * (value - goal) ** 2
                   for weight, value, goal in zip(METRIC_WEIGHTS, values, target))

    home_values = []
    home_gate_values = []
    for faction in factions:
        home_number = 51 if faction == 'ghost' else faction_data[faction]['homeSystem']
        home_values.append(output_value(home_number))
        home_gate_values.append(output_value(17) if faction == 'ghost' else
                                (0,) * len(METRIC_WEIGHTS))

    def lane_score(rim, frontiers, wormholes):
        values = []
        for index in range(6):
            fixed_nexus = (output_value(82) if index == player_slice(nexus_position)
                           else (0,) * len(METRIC_WEIGHTS))
            values.append(add_values(home_values[index],
                                     add_values(home_gate_values[index],
                                                add_values(fixed_nexus,
                                                           add_values(output_value(rim[index]),
                                                                      add_values(output_value(frontiers[index]),
                                                                                 output_value(wormholes[index])))))))
        target = tuple(sum(value[column] for value in values) / 6
                       for column in range(len(METRIC_WEIGHTS)))
        limits = ((0, 2), (1, 2), (2, 2), (4, 2), (5, 3), (6, 3), (7, 3))
        violations = tuple(max(0, max(value[column] for value in values) -
                               min(value[column] for value in values) - limit)
                           for column, limit in limits)
        return (*violations, sum(value_score(value, target) for value in values))

    best_lane_score = None
    rim_systems, frontiers, wormholes = [], [], []
    for _ in range(512):
        candidate_rim = list(MECATOL_RIM_SYSTEMS)
        candidate_frontiers = list(HOME_FRONTIER_SYSTEMS)
        candidate_wormholes = list(WORMHOLE_SYSTEMS)
        rng.shuffle(candidate_rim)
        rng.shuffle(candidate_frontiers)
        rng.shuffle(candidate_wormholes)
        score = lane_score(candidate_rim, candidate_frontiers, candidate_wormholes)
        if best_lane_score is None or score < best_lane_score:
            best_lane_score = score
            rim_systems, frontiers, wormholes = (candidate_rim, candidate_frontiers,
                                                  candidate_wormholes)

    for position, system in zip(hex_ring(1), rim_systems):
        by_position[position]['id'] = system
    for position, system in zip(HOME_FRONTIERS, frontiers):
        by_position[position]['id'] = system

    for position, system in zip(wormhole_positions, wormholes):
        by_position[position]['id'] = system
    open_positions = [position for position in positions if position not in reserved]

    fixed_systems = {17, 18, 82, *WORMHOLE_SYSTEMS, *MECATOL_RIM_SYSTEMS,
                     *HOME_FRONTIER_SYSTEMS}
    anomaly_systems = [definition.number for definition in TILES.by_number.values()
                       if definition.anomalies and not definition.is_home_system and
                       definition.number not in fixed_systems]
    if len(anomaly_systems) != len(anomaly_positions):
        raise ValueError('The generated map does not reserve a position for every anomaly.')
    remaining_systems = [definition.number for definition in TILES.by_number.values()
                         if not definition.is_home_system and
                         definition.number not in fixed_systems and
                         not definition.anomalies and
                         definition.number not in EMPTY_SYSTEMS]
    if len(remaining_systems) > len(open_positions):
        raise ValueError('Not enough generated-map positions for unique systems.')
    # Split each neutral tile wedge evenly across the six radial lanes. Planet
    # systems are grouped to keep total resources and influence close by lane.
    planet_systems = [system for system in remaining_systems if TILES[system].planets]
    other_systems = [system for system in remaining_systems if not TILES[system].planets]
    fillers_needed = len(open_positions) - len(remaining_systems)
    if fillers_needed < 0:
        raise ValueError('Too many unique systems for the generated-map positions.')
    filler_pool = [system for system in planet_systems
                   if not TILES[system].anomalies and not TILES[system].wormholes]
    if fillers_needed and not filler_pool:
        raise ValueError('No neutral planet systems are available to fill the galaxy.')
    rng.shuffle(filler_pool)
    planet_systems.extend(filler_pool[index % len(filler_pool)]
                          for index in range(fillers_needed))
    base_values = []
    for sector in range(6):
        base_values.append(add_values(home_values[sector],
                                      add_values(home_gate_values[sector],
                                                 add_values(
                                                     output_value(82) if sector == player_slice(nexus_position)
                                                     else (0,) * len(METRIC_WEIGHTS),
                                                     add_values(output_value(rim_systems[sector]),
                                                                add_values(output_value(frontiers[sector]),
                                                                           output_value(wormholes[sector])))))))

    # Balance the ring-four anomalies after the faction homes and fixed
    # approach systems are known. Each anomaly takes a slot that could hold a
    # planet, so choose the seams that best offset any lane advantage.
    planet_average = tuple(sum(output_value(system)[column]
                               for system in planet_systems) / len(planet_systems)
                           for column in range(len(METRIC_WEIGHTS)))
    anomaly_average = tuple(sum(output_value(system)[column]
                                for system in anomaly_systems) / len(anomaly_systems)
                            for column in range(len(METRIC_WEIGHTS)))
    common_capacity = [len(sector_positions[sector]) +
                       len(anomaly_slots_by_sector[sector]) for sector in range(6)]
    ring_two_slot_counts = [sum(player_slice(ring_two[seam * 2 + 1]) == sector
                                for seam in ring_two_seams)
                            for sector in range(6)]

    def projected_corridor_values(extra_seams):
        projected = []
        extra_sectors = {player_slice(ring_four[seam * 4 + 2])
                         for seam in extra_seams}
        for sector in range(6):
            extra = int(sector in extra_sectors)
            planet_tiles = common_capacity[sector] - ring_two_slot_counts[sector] - extra
            anomaly_tiles = ring_two_slot_counts[sector] + extra
            projected.append(tuple(base_values[sector][column] +
                                    planet_average[column] * planet_tiles +
                                    anomaly_average[column] * anomaly_tiles
                                    for column in range(len(METRIC_WEIGHTS))))
        return projected

    def corridor_score(projected):
        limits = ((0, 2), (1, 2), (2, 2), (4, 2), (5, 3), (6, 3), (7, 3))
        violations = tuple(max(0, max(values[column] for values in projected) -
                               min(values[column] for values in projected) - limit)
                           for column, limit in limits)
        target = tuple(sum(values[column] for values in projected) / 6
                       for column in range(len(METRIC_WEIGHTS)))
        variance = sum(value_score(values, target) for values in projected)
        return (*violations, variance)

    subset_scores = [(corridor_score(projected_corridor_values(seams)), seams)
                     for seams in combinations(range(6), ring_four_anomalies)]
    best_subset_score = min(score for score, _ in subset_scores)
    best_subsets = [seams for score, seams in subset_scores
                    if score == best_subset_score]
    near_seam_choices = rng.choice(best_subsets)
    anomaly_slots_by_sector = [[] for _ in range(6)]
    for seam in ring_two_seams:
        position = ring_two[seam * 2 + 1]
        anomaly_slots_by_sector[player_slice(position)].append(position)
    for seam in near_seam_choices:
        position = ring_four[seam * 4 + 2]
        anomaly_slots_by_sector[player_slice(position)].append(position)
    anomaly_positions = {position for group in anomaly_slots_by_sector for position in group}
    reserved = (set(HOME_SLOTS) | set(HOME_FRONTIERS) | set(hex_ring(1)) |
                anomaly_positions | set(wormhole_positions) | {(0, 0), nexus_position})
    sector_positions = [[] for _ in range(6)]
    for radius in range(1, 6):
        for position in hex_ring(radius):
            if position not in reserved:
                sector_positions[player_slice(position)].append(position)
    open_positions = [position for position in positions if position not in reserved]
    if len(open_positions) != len(planet_systems):
        raise ValueError('Anomaly corridor balancing changed the galaxy tile count.')

    total_values = sum_values(planet_systems)
    for value in base_values:
        total_values = add_values(total_values, value)
    target_values = tuple(value / 6 for value in total_values)

    def allocation_score(groups):
        return sum(value_score(add_values(base_values[sector], sum_values(group)),
                               target_values)
                   for sector, group in enumerate(groups))

    def lane_cost(sector, values):
        return value_score(values, target_values)

    best_groups, best_score = None, float('inf')
    sector_capacities = [len(positions_in_sector) for positions_in_sector in sector_positions]
    # Randomized starts plus local moves and swaps improve the balance across
    # all six lanes without putting the same system pattern in every game.
    for _ in range(12):
        order = list(planet_systems)
        rng.shuffle(order)
        order.sort(key=lambda system: sum(output_value(system)), reverse=True)
        groups = [[] for _ in range(6)]
        totals = [value for value in base_values]
        for system in order:
            value = output_value(system)
            choices = [sector for sector in range(6)
                       if len(groups[sector]) < sector_capacities[sector]]
            if not choices:
                raise ValueError('The balanced sectors do not have room for all planet systems.')
            rng.shuffle(choices)
            sector = min(choices, key=lambda candidate: (
                value_score(add_values(totals[candidate], value), target_values) -
                value_score(totals[candidate], target_values)))
            groups[sector].append(system)
            totals[sector] = add_values(totals[sector], value)
        current = allocation_score(groups)
        while True:
            best_swap, improved = None, current
            totals = [add_values(base_values[sector], sum_values(groups[sector]))
                      for sector in range(6)]
            costs = [lane_cost(sector, total)
                     for sector, total in enumerate(totals)]
            for left in range(6):
                left_total = totals[left]
                for right in range(left + 1, 6):
                    right_total = totals[right]
                    # A single planet-system move can correct a lane's
                    # resource or influence imbalance more accurately than
                    # exchanging systems with unrelated yields. Check both
                    # directions; either radial lane may be the richer one.
                    for source, destination in ((left, right), (right, left)):
                        if len(groups[destination]) >= sector_capacities[destination]:
                            continue
                        for system in groups[source]:
                            value = output_value(system)
                            source_after = tuple(a - b for a, b in
                                                 zip(totals[source], value))
                            destination_after = add_values(totals[destination], value)
                            score = (current - costs[source] - costs[destination] +
                                     lane_cost(source, source_after) +
                                     lane_cost(destination, destination_after))
                            if score + 1e-9 < improved:
                                improved = score
                                best_swap = ('move', source, destination, system, None)
                    for left_system in groups[left]:
                        left_value = output_value(left_system)
                        for right_system in groups[right]:
                            right_value = output_value(right_system)
                            left_swap = tuple(a - b + c for a, b, c in
                                              zip(left_total, left_value, right_value))
                            right_swap = tuple(a - b + c for a, b, c in
                                               zip(right_total, right_value, left_value))
                            score = (current - costs[left] - costs[right] +
                                     lane_cost(left, left_swap) +
                                     lane_cost(right, right_swap))
                            if score + 1e-9 < improved:
                                improved = score
                                best_swap = ('swap', left, right, left_system, right_system)
            if best_swap is None:
                break
            operation, left, right, left_system, right_system = best_swap
            groups[left].remove(left_system)
            if operation == 'swap':
                groups[right].remove(right_system)
                groups[left].append(right_system)
            groups[right].append(left_system)
            current = improved
        if current < best_score:
            best_score = current
            best_groups = [list(group) for group in groups]

    # Anomaly systems sit on seams shared by two neighboring player slices.
    # Count their yields equally for both sides when balancing the map.
    nonplanet_systems = list(other_systems)
    rng.shuffle(nonplanet_systems)
    nonplanet_systems.sort(
        key=lambda system: sum(weight * value for weight, value in
                               zip(METRIC_WEIGHTS[8:], output_value(system)[8:])),
        reverse=True)
    anomaly_systems.sort(
        key=lambda system: sum(weight * value for weight, value in
                               zip(METRIC_WEIGHTS[8:], output_value(system)[8:])),
        reverse=True)
    lane_values = []
    lane_capacity = []
    lane_nonplanets = [[] for _ in range(6)]
    lane_anomalies = [[] for _ in range(6)]
    planet_variant_counts = {}
    for sector, positions_in_sector in enumerate(sector_positions):
        lane_values.append(add_values(base_values[sector], sum_values(best_groups[sector])))
        lane_capacity.append(len(positions_in_sector) - len(best_groups[sector]))
    nonplanet_total = sum_values(nonplanet_systems + anomaly_systems)
    lane_total = sum_values(())
    for value in lane_values:
        lane_total = add_values(lane_total, value)
    lane_total = add_values(lane_total, nonplanet_total)
    nonplanet_target = tuple(lane_total[column] / 6
                             for column in range(len(METRIC_WEIGHTS)))

    def with_boundary_system(values_by_lane, boundary, value, sign=1):
        projected = list(values_by_lane)
        projected[boundary] = tuple(current + sign * amount
                                    for current, amount in
                                    zip(projected[boundary], value))
        return projected

    anomaly_capacity = [len(slots) for slots in anomaly_slots_by_sector]
    for system in anomaly_systems:
        value = output_value(system)
        choices = [sector for sector in range(6) if anomaly_capacity[sector] > 0]
        rng.shuffle(choices)
        sector = min(choices, key=lambda candidate: sum(
            value_score(values, nonplanet_target)
            for values in with_boundary_system(lane_values, candidate, value)))
        lane_anomalies[sector].append(system)
        lane_values = with_boundary_system(lane_values, sector, value)
        anomaly_capacity[sector] -= 1

    # Some anomaly tiles also contain planets. Their yields must count toward
    # slice fairness, so improve the initial assignment with safe swaps while
    # keeping each corridor's reserved anomaly-slot count unchanged.
    while True:
        best_swap, current, improved = None, 0.0, 0.0
        lane_costs = [value_score(values, nonplanet_target) for values in lane_values]
        current = sum(lane_costs)
        improved = current
        for left in range(6):
            for right in range(6):
                if left == right:
                    continue
                for left_system in lane_anomalies[left]:
                    left_value = output_value(left_system)
                    for right_system in lane_anomalies[right]:
                        right_value = output_value(right_system)
                        projected = with_boundary_system(lane_values, left,
                                                         left_value, sign=-1)
                        projected = with_boundary_system(projected, right,
                                                         right_value)
                        score = sum(value_score(values, nonplanet_target)
                                    for values in projected)
                        if score + 1e-9 < improved:
                            improved = score
                            best_swap = (left, right, left_system, right_system,
                                         projected)
        if best_swap is None:
            break
        left, right, left_system, right_system, projected = best_swap
        lane_anomalies[left].remove(left_system)
        lane_anomalies[right].remove(right_system)
        lane_anomalies[left].append(right_system)
        lane_anomalies[right].append(left_system)
        lane_values = projected

    # Rebalance the neutral planet systems once the anomaly tiles are known.
    # A few anomalies carry planets themselves, so balancing the planet groups
    # before placing anomalies can give one slice a hidden resource advantage.
    def fairness_key(values_by_lane):
        # Optimize the actual player-to-player gaps first; use weighted
        # variance only to break ties between equally fair layouts.
        fairness_limits = ((0, 2), (1, 2), (2, 2), (4, 2),
                           (5, 3), (6, 3), (7, 3))
        violations = tuple(max(0, max(values[column] for values in values_by_lane) -
                               min(values[column] for values in values_by_lane) - limit)
                           for column, limit in fairness_limits)
        variance = sum(value_score(values, nonplanet_target) for values in values_by_lane)
        return (*violations, round(variance, 7))

    def score_replacement(left, right, left_after, right_after):
        projected = list(lane_values)
        projected[left], projected[right] = left_after, right_after
        return fairness_key(projected)

    while True:
        best_move = None
        current = fairness_key(lane_values)
        improved = current
        for left in range(6):
            for right in range(left + 1, 6):
                for source, destination in ((left, right), (right, left)):
                    if len(best_groups[destination]) >= sector_capacities[destination]:
                        continue
                    for system in best_groups[source]:
                        value = output_value(system)
                        source_after = tuple(a - b for a, b in
                                             zip(lane_values[source], value))
                        destination_after = add_values(lane_values[destination], value)
                        score = score_replacement(source, destination, source_after,
                                                 destination_after)
                        if score < improved:
                            improved = score
                            best_move = ('move', source, destination, system, None,
                                         source_after, destination_after)
                for left_system in best_groups[left]:
                    left_value = output_value(left_system)
                    for right_system in best_groups[right]:
                        right_value = output_value(right_system)
                        left_after = tuple(a - b + c for a, b, c in
                                           zip(lane_values[left], left_value, right_value))
                        right_after = tuple(a - b + c for a, b, c in
                                            zip(lane_values[right], right_value, left_value))
                        score = score_replacement(left, right, left_after, right_after)
                        if score < improved:
                            improved = score
                            best_move = ('swap', left, right, left_system, right_system,
                                         left_after, right_after)
        if best_move is None:
            # Some yield profiles need a two-for-one exchange: a sector can
            # trade two small systems for one larger system while keeping
            # resources, influence, and planet counts balanced. Search these
            # only after all simpler improving moves have reached a local stop.
            for source in range(6):
                if len(best_groups[source]) >= sector_capacities[source]:
                    continue
                for destination in range(6):
                    if source == destination:
                        continue
                    source_total, destination_total = lane_values[source], lane_values[destination]
                    for source_system in best_groups[source]:
                        source_value = output_value(source_system)
                        for first, second in combinations(best_groups[destination], 2):
                            first_value, second_value = output_value(first), output_value(second)
                            source_after = tuple(a - b + c + d for a, b, c, d in
                                                 zip(source_total, source_value,
                                                     first_value, second_value))
                            destination_after = tuple(a - b - c + d for a, b, c, d in
                                                      zip(destination_total, first_value,
                                                          second_value, source_value))
                            score = score_replacement(source, destination, source_after,
                                                     destination_after)
                            if score < improved:
                                improved = score
                                best_move = ('two-for-one', source, destination,
                                             source_system, (first, second),
                                             source_after, destination_after)
            if best_move is None:
                richest = max(range(6), key=lambda sector: lane_values[sector][0])
                poorest = min(range(6), key=lambda sector: lane_values[sector][0])
                if lane_values[richest][0] - lane_values[poorest][0] > 2:
                    rich_total, poor_total = lane_values[richest], lane_values[poorest]
                    for rich_pair in combinations(best_groups[richest], 2):
                        rich_value = sum_values(rich_pair)
                        rich_remaining = tuple(a - b for a, b in
                                               zip(rich_total, rich_value))
                        for poor_pair in combinations(best_groups[poorest], 2):
                            poor_value = sum_values(poor_pair)
                            rich_after = add_values(rich_remaining, poor_value)
                            poor_remaining = tuple(a - b for a, b in
                                                   zip(poor_total, poor_value))
                            poor_after = add_values(poor_remaining, rich_value)
                            score = score_replacement(richest, poorest, rich_after,
                                                     poor_after)
                            if score < improved:
                                improved = score
                                best_move = ('two-for-two', richest, poorest,
                                             rich_pair, poor_pair,
                                             rich_after, poor_after)
            if best_move is None:
                break
        operation, left, right, left_system, right_system, left_after, right_after = best_move
        if operation == 'swap':
            best_groups[left].remove(left_system)
            best_groups[right].remove(right_system)
            best_groups[left].append(right_system)
            best_groups[right].append(left_system)
        elif operation == 'two-for-one':
            best_groups[left].remove(left_system)
            for system in right_system:
                best_groups[right].remove(system)
                best_groups[left].append(system)
            best_groups[right].append(left_system)
        elif operation == 'two-for-two':
            for system in left_system:
                best_groups[left].remove(system)
                best_groups[right].append(system)
            for system in right_system:
                best_groups[right].remove(system)
                best_groups[left].append(system)
        else:
            best_groups[left].remove(left_system)
            best_groups[right].append(left_system)
        lane_values[left], lane_values[right] = left_after, right_after

    lane_capacity = [len(positions_in_sector) - len(best_groups[sector])
                     for sector, positions_in_sector in enumerate(sector_positions)]
    for system in nonplanet_systems:
        value = output_value(system)
        choices = [sector for sector in range(6) if lane_capacity[sector] > 0]
        rng.shuffle(choices)
        sector = min(choices, key=lambda candidate: (
            value_score(add_values(lane_values[candidate], value), nonplanet_target) -
            value_score(lane_values[candidate], nonplanet_target)))
        lane_nonplanets[sector].append(system)
        lane_values[sector] = add_values(lane_values[sector], value)
        lane_capacity[sector] -= 1

    # A final pairwise pass further balances other wormholes and feature tiles;
    # anomalies remain in their protected corridors.
    while True:
        best_swap, current, improved = None, 0.0, 0.0
        lane_costs = [value_score(values, nonplanet_target) for values in lane_values]
        current = sum(lane_costs)
        improved = current
        for left in range(6):
            for right in range(left + 1, 6):
                for left_system in lane_nonplanets[left]:
                    left_value = output_value(left_system)
                    for right_system in lane_nonplanets[right]:
                        right_value = output_value(right_system)
                        left_after = tuple(a - b + c for a, b, c in
                                           zip(lane_values[left], left_value, right_value))
                        right_after = tuple(a - b + c for a, b, c in
                                            zip(lane_values[right], right_value, left_value))
                        score = (current - lane_costs[left] - lane_costs[right] +
                                 value_score(left_after, nonplanet_target) +
                                 value_score(right_after, nonplanet_target))
                        if score + 1e-9 < improved:
                            improved = score
                            best_swap = (left, right, left_system, right_system,
                                         left_after, right_after)
        if best_swap is None:
            break
        left, right, left_system, right_system, left_after, right_after = best_swap
        lane_nonplanets[left].remove(left_system)
        lane_nonplanets[right].remove(right_system)
        lane_nonplanets[left].append(right_system)
        lane_nonplanets[right].append(left_system)
        lane_values[left], lane_values[right] = left_after, right_after

    for sector, positions_in_sector in enumerate(sector_positions):
        planets = list(best_groups[sector])
        rng.shuffle(planets)
        open_for_sector = list(positions_in_sector)
        rng.shuffle(open_for_sector)
        systems = planets + lane_nonplanets[sector]
        empty_count = len(open_for_sector) - len(systems)
        if empty_count:
            raise ValueError('The five-ring galaxy must not contain empty system tiles.')
        rng.shuffle(systems)
        for position, system in zip(open_for_sector, systems):
            entry = by_position[position]
            entry['id'] = system
            variant = planet_variant_counts.get(system, 0)
            if variant:
                entry['planet_variant'] = variant
            planet_variant_counts[system] = variant + 1

        anomaly_slots = list(anomaly_slots_by_sector[sector])
        rng.shuffle(anomaly_slots)
        if len(anomaly_slots) != len(lane_anomalies[sector]):
            raise ValueError('Anomaly corridor capacity did not match placed tiles.')
        for position, system in zip(anomaly_slots, lane_anomalies[sector]):
            by_position[position]['id'] = system

    by_position[nexus_position] = {
        'q': nexus_position[0], 'r': nexus_position[1], 'id': 82,
    }

    return {
        'name': 'Mecatol Conquest · Five Rings',
        'source': ('Generated six-player layout. Homes and the Mecatol approach are '
                   'equidistant; anomalies sit on slice boundaries, and Mallice is '
                   'on the fifth-ring edge.'),
        'mode': MODE_ID,
        'setup': 'starting_fleets',
        'player_slots': [list(position) for position in HOME_SLOTS],
        'tiles': [by_position[position] for position in positions],
    }


def randomize_bot_home_slots(factions, human_slot, rng=None):
    """Keep the chosen human faction in its slot and shuffle all five rivals."""
    factions = list(factions)
    if len(factions) != 6 or not 0 <= human_slot < 6:
        raise ValueError('Mecatol Conquest needs one human and five bots.')
    rng = rng or random.Random()
    bot_slots = [index for index in range(6) if index != human_slot]
    bot_factions = [factions[index] for index in bot_slots]
    rng.shuffle(bot_factions)
    for index, faction in zip(bot_slots, bot_factions):
        factions[index] = faction
    return tuple(factions)


def award_status_point(board, players):
    """Award one conquest point to Mecatol's controller; return a winner if any."""
    mecatol = next((tile for tile in board.values() if tile.number == 18), None)
    owner_faction = mecatol.planet_owners.get('mr') if mecatol else None
    owner = next((player for player in players
                  if player.faction == owner_faction), None)
    if owner is None:
        return None
    owner.conquest_victory_points += 1
    return owner if owner.conquest_victory_points >= VICTORY_POINTS_TO_WIN else None
