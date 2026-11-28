"""Run economy-focused AI matches on a threefold-symmetric galaxy.

This experiment uses the existing headless game controllers and AI policy, but
builds its own balanced map and report. It does not modify ai_benchmark.py or
any gameplay modules.

Example:
    .venv/Scripts/python scripts/ai_balanced_economy.py --rounds 20 --seed 1
"""
from __future__ import annotations

import argparse
from dataclasses import replace
import json
from pathlib import Path
import sys
from time import perf_counter
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from board import Planet, load_board
from movement import MovementError
from scripts import ai_benchmark
from units import Region


DEFAULT_FACTIONS = ("sol", "jolnar", "hacan")
HOME_POSITIONS = ((-3, 3), (0, -3), (3, 0))
CENTER_POSITION = (0, 0)

# Eleven distinct, anomaly-free planetary systems are repeated once in each
# 120-degree sector. Every sector therefore has the same systems and yields.
NEUTRAL_TILE_IDS = (19, 20, 21, 23, 24, 27, 28, 29, 30, 32, 34)


def rotate_120(position: tuple[int, int]) -> tuple[int, int]:
    q, r = position
    return -q - r, q


def _radius_three_positions() -> set[tuple[int, int]]:
    return {(q, r) for q in range(-3, 4) for r in range(-3, 4)
            if max(abs(q), abs(r), abs(-q - r)) <= 3}


def _position_orbits() -> list[tuple[tuple[int, int], ...]]:
    remaining = _radius_three_positions()
    orbits = []
    while remaining:
        first = min(remaining)
        if first == CENTER_POSITION:
            orbits.append((CENTER_POSITION,))
            remaining.remove(CENTER_POSITION)
            continue
        second = rotate_120(first)
        third = rotate_120(second)
        orbit = tuple(sorted((first, second, third)))
        if len(set(orbit)) != 3:
            raise ValueError(f"Unexpected non-threefold orbit: {orbit}")
        orbits.append(orbit)
        remaining.difference_update(orbit)
    return sorted(orbits)


def balanced_map_config(factions=DEFAULT_FACTIONS) -> dict:
    """Create a full 37-system map invariant under 120-degree rotation."""
    factions = tuple(factions)
    if len(factions) != 3 or len(set(factions)) != 3:
        raise ValueError("The balanced economy map needs three unique factions")
    if "ghost" in factions:
        raise ValueError("Creuss uses an off-map home gate and cannot occupy a symmetric seat")

    home_orbit = tuple(sorted(HOME_POSITIONS))
    neutral_orbits = [orbit for orbit in _position_orbits()
                      if len(orbit) == 3 and orbit != home_orbit]
    if len(neutral_orbits) != len(NEUTRAL_TILE_IDS):
        raise ValueError("Balanced map must contain eleven neutral system orbits")

    entries = [{"q": CENTER_POSITION[0], "r": CENTER_POSITION[1], "id": "18"}]
    for position, faction in zip(HOME_POSITIONS, factions):
        entries.append({"q": position[0], "r": position[1], "id": "01",
                        "faction": faction})

    variant_number = 0
    for tile_id, orbit in zip(NEUTRAL_TILE_IDS, neutral_orbits):
        for q, r in orbit:
            entries.append({"q": q, "r": r, "id": str(tile_id),
                            "planet_variant": f"balanced_{variant_number}"})
            variant_number += 1

    config = {
        "name": "Three-player symmetric economy experiment",
        "source": "Generated threefold-symmetric simulation map",
        "player_slots": [list(position) for position in HOME_POSITIONS],
        "setup": "starting_fleets",
        "tiles": entries,
    }
    validate_map_symmetry(config)
    return config


def validate_map_symmetry(config: dict) -> None:
    by_position = {(entry["q"], entry["r"]): entry for entry in config["tiles"]}
    expected = _radius_three_positions()
    if set(by_position) != expected:
        raise ValueError("Balanced map must fill every space in a radius-three hex")
    home_positions = {tuple(position) for position in config["player_slots"]}
    for position, entry in by_position.items():
        orbit = {position, rotate_120(position), rotate_120(rotate_120(position))}
        if position == CENTER_POSITION or orbit == home_positions:
            continue
        ids = {by_position[member]["id"] for member in orbit}
        if len(ids) != 1:
            raise ValueError(f"System orbit is not mirrored: {orbit}")


def _nearest_integer(numerator: int, denominator: int) -> int:
    return (numerator + denominator // 2) // denominator


def _normalize_home_economy(board, factions) -> dict:
    """Give every seat equal planet count and identical home planet yields."""
    homes = [board[position] for position in HOME_POSITIONS]
    original_planets = [tile.planets for tile in homes]
    planet_count = max(len(planets) for planets in original_planets)
    if not planet_count:
        raise ValueError("Each faction home must contain at least one planet")

    resource_total = sum(planet.resources for planets in original_planets
                         for planet in planets)
    influence_total = sum(planet.influence for planets in original_planets
                          for planet in planets)
    planet_slots = len(homes) * planet_count
    resources_each = _nearest_integer(resource_total, planet_slots)
    influence_each = _nearest_integer(influence_total, planet_slots)

    result = {}
    for faction, tile, planets in zip(factions, homes, original_planets):
        normalized = [
            replace(
                planet, resources=resources_each, influence=influence_each,
                planet_type="FACTION", tech_specialties=())
            for planet in planets
        ]
        for index in range(len(normalized), planet_count):
            normalized.append(Planet(
                planet_id=f"balanced_{faction}_home_{index + 1}",
                name=f"Balanced {faction.title()} Home {index + 1}",
                planet_type="FACTION", resources=resources_each,
                influence=influence_each,
            ))
        system_data = dict(tile.definition.system)
        system_data["planets"] = [planet.planet_id for planet in normalized]
        tile.definition = replace(
            tile.definition, planets=tuple(normalized), system=system_data)
        result[faction] = {
            "planets": planet_count,
            "resources": resources_each * planet_count,
            "influence": influence_each * planet_count,
        }
    return result


def balanced_board(factions=DEFAULT_FACTIONS):
    factions = tuple(factions)
    config = balanced_map_config(factions)
    normalized_factions = tuple(factions)
    config, board = load_board(config, normalized_factions)
    home_economy = _normalize_home_economy(board, normalized_factions)

    # load_board appends the remote Mallice nexus to every ordinary map. This
    # experiment has no Gamma wormhole or frontier effects, so omit that
    # disconnected expansion tile to keep the board exactly symmetric.
    for tile in tuple(board.values()):
        if tile.system_id == "82a":
            board.remove(tile.position)
    config["balanced_home_economy"] = home_economy
    return config, board


class BalancedHeadlessGame(ai_benchmark.HeadlessGame):
    """Reuse the actual controllers while substituting only the experiment map."""

    last_infantry_anchor_adjustments = 0

    def __init__(self, count=3, factions=None, seed=1, mode="standard"):
        if count != 3 or mode != "standard":
            raise ValueError("This experiment supports three players on the standard mode")
        chosen_factions = tuple(factions or DEFAULT_FACTIONS)
        config, board = balanced_board(chosen_factions)

        # HeadlessGame's constructor stays untouched; route its normal board
        # load through the experiment map for this instance only.
        with patch.object(ai_benchmark, "load_board", return_value=(config, board)):
            super().__init__(count=count, factions=chosen_factions,
                             seed=seed, mode="standard")
        self.balanced_home_economy = config["balanced_home_economy"]
        self.infantry_anchor_adjustments = 0
        self._install_anchor_aware_confirmation()

    def _install_anchor_aware_confirmation(self):
        """Trim only illegal infantry cargo from AI plans at the supply limit.

        The ordinary AI can plan a legal expansion before accounting for the
        final plastic infantry anchors needed by its chosen cargo. In this
        experiment, keep the rules check intact and drop the fewest selected
        infantry needed to make that movement legal, so one bad plan does not
        discard the remaining 40-round match.
        """
        controller = self.movement
        original_confirm = controller.confirm

        def confirm_with_anchor_limit():
            session = controller.session
            removed = []
            while True:
                try:
                    result = original_confirm()
                    break
                except MovementError as error:
                    if "plastic infantry anchor" not in str(error) or session is None:
                        raise

                    passengers = [unit for source in
                                  (*session.sources.values(), *session.pickup_sources.values())
                                  for unit in source.passengers
                                  if unit.kind == "infantry" and
                                  (unit.unit_id in session.selected or
                                   unit.unit_id in session.cargo_selected)]
                    if passengers:
                        unit = sorted(passengers, key=lambda item: (
                            item.location.region != Region.PLANET,
                            item.unit_id))[0]
                        session.selected.discard(unit.unit_id)
                        session.cargo_selected.discard(unit.unit_id)
                        removed.append(unit.unit_id)
                        continue

                    selected_carriers = [
                        (source, ship)
                        for source in session.sources.values()
                        for ship in session.ships(source)
                        if any(unit.owner == session.player.faction and
                               unit.kind == "infantry" and
                               unit.location.region == Region.TRANSPORT and
                               unit.location.carrier_id == ship.unit_id
                               for unit in source.tile.units)
                    ]
                    if selected_carriers:
                        _, ship = sorted(selected_carriers,
                                         key=lambda pair: pair[1].unit_id)[0]
                        session.selected.discard(ship.unit_id)
                        session.cargo_selected.discard(ship.unit_id)
                        removed.append(f"carrier:{ship.unit_id}")
                        continue
                    raise

            if removed:
                self.infantry_anchor_adjustments += 1
                type(self).last_infantry_anchor_adjustments = \
                    self.infantry_anchor_adjustments
                self.trace.append(dict(
                    step=self.steps,
                    round=self.turn_order.round_number,
                    faction=session.player.faction,
                    message=(f"Trimmed {len(removed)} infantry cargo selection(s) "
                             "to respect plastic infantry anchors."),
                ))
            return result

        controller.confirm = confirm_with_anchor_limit

    def metrics(self):
        result = super().metrics()
        for values in result.values():
            values["planet_economy_score"] = values["resources"] + values["influence"]
        return result


def run_balanced_match(seed=1, rounds=20, factions=DEFAULT_FACTIONS,
                       max_steps=20000, max_seconds=900):
    # Reuse benchmark orchestration without editing the original benchmark.
    BalancedHeadlessGame.last_infantry_anchor_adjustments = 0
    with patch.object(ai_benchmark, "HeadlessGame", BalancedHeadlessGame):
        report = ai_benchmark.run_match(
            count=3, rounds=rounds, seed=seed, factions=tuple(factions),
            max_steps=max_steps, max_seconds=max_seconds, mode="standard")
    report["map"] = "threefold_symmetric_radius_3"
    report["score_definition"] = "sum of resources and influence on controlled planets"
    report["infantry_anchor_adjustments"] = \
        BalancedHeadlessGame.last_infantry_anchor_adjustments
    report["home_economy"] = {
        faction: {key: values[key] for key in ("planets", "resources", "influence")}
        for faction, values in report.get("initial", {}).items()
    }
    return report


def print_report(report: dict) -> None:
    print(f"{report['status'].upper()}: {report['players']} players, seed {report['seed']}, "
          f"{len(report.get('rounds', []))}/{report['requested_rounds']} rounds, "
          f"{report.get('steps', 0)} decisions, {report['wall_seconds']:.2f}s")
    if report.get("infantry_anchor_adjustments"):
        print(f"AI infantry cargo plans trimmed for supply: "
              f"{report['infantry_anchor_adjustments']}")
    print("Final controlled-planet economy (resources + influence):")
    for faction, state in sorted(report.get("final", {}).items()):
        print(f"  {faction}: {state['resources']} resources + "
              f"{state['influence']} influence = {state['planet_economy_score']} "
              f"({state['planets']} planets)")
    if report.get("status") not in ("passed", "won"):
        print(f"  {report.get('error', 'Simulation did not finish')}")
    print("Score by round:")
    for round_result in report.get("rounds", []):
        scores = ", ".join(
            f"{faction} {values['planet_economy_score']}"
            for faction, values in sorted(round_result["players"].items()))
        print(f"  {round_result['round']}: {scores}")


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rounds", type=int, default=20)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--factions", nargs=3, default=DEFAULT_FACTIONS,
                        help="Three faction aliases, default: sol jolnar hacan")
    parser.add_argument("--max-steps", type=int, default=20000)
    parser.add_argument("--max-seconds", type=float, default=900)
    parser.add_argument("--output", type=Path,
                        help="Optional path for the full JSON report")
    args = parser.parse_args(argv)
    if args.rounds < 1 or args.max_steps < 1 or args.max_seconds <= 0:
        parser.error("Round, step, and time limits must be positive")

    started = perf_counter()
    report = run_balanced_match(args.seed, args.rounds, args.factions,
                                args.max_steps, args.max_seconds)
    report["wall_seconds"] = round(perf_counter() - started, 3)
    print_report(report)
    if args.output:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(json.dumps(report, indent=2), encoding="utf-8")
    return 0 if report.get("status") in ("passed", "won") else 1


if __name__ == "__main__":
    raise SystemExit(main())
