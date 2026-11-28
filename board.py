from __future__ import annotations

import json
from collections.abc import Iterator, Mapping
from dataclasses import dataclass, field, replace
from copy import deepcopy
from typing import ClassVar, TYPE_CHECKING

if TYPE_CHECKING:
    from units import Unit
from pathlib import Path

ROOT = Path(__file__).resolve().parent
RESOURCES = ROOT / "assets/source/asyncti4/src/main/resources"
DIRECTIONS = ((1, 0), (1, -1), (0, -1), (-1, 0), (-1, 1), (0, 1))
Position = tuple[int, int]


@dataclass(frozen=True)
class Planet:
    planet_id: str
    name: str
    planet_type: str | None
    resources: int
    influence: int
    tech_specialties: tuple[str, ...] = ()
    faction_homeworld: str | None = None
    center: tuple[float, float] = (172.5, 149.5)
    radius: float = 60.0

    @classmethod
    def from_data(cls, data: dict) -> Planet:
        return cls(data["id"], data["name"], data.get("planetType"), data.get("resources", 0), data.get("influence", 0), tuple(data.get("techSpecialties") or ()), data.get("factionHomeworld"), (data.get("positionInTile", {}).get("x", 172.5), data.get("positionInTile", {}).get("y", 149.5)), float(data.get("radius") or 60))


@dataclass(frozen=True)
class TileDefinition:
    number: int
    system_id: str
    name: str
    image_path: Path
    planets: tuple[Planet, ...]
    wormholes: tuple[str, ...]
    anomalies: tuple[str, ...]
    is_home_system: bool
    source: str
    system: dict = field(repr=False)


@dataclass(eq=False)
class Tile:
    definition: TileDefinition
    position: Position
    player: str | None = None
    color: tuple[int, int, int] = (100, 207, 224)
    kind: ClassVar[str] = "system"
    units: list[Unit] = field(default_factory=list)
    command_tokens: set[str] = field(default_factory=set)
    planet_owners: dict[str, str] = field(default_factory=dict)
    sleeper_tokens: set[str] = field(default_factory=set)
    custodians_present: bool = False

    def __post_init__(self):
        if self.number == 18:
            self.custodians_present = True

    @property
    def number(self) -> int:
        return self.definition.number

    @property
    def system_id(self) -> str:
        return self.definition.system_id

    @property
    def name(self) -> str:
        return self.definition.name

    @property
    def image_path(self) -> Path:
        return self.definition.image_path

    @property
    def planets(self) -> tuple[Planet, ...]:
        return self.definition.planets

    @property
    def wormholes(self) -> tuple[str, ...]:
        return self.definition.wormholes

    @property
    def anomalies(self) -> tuple[str, ...]:
        return self.definition.anomalies

    @property
    def has_dimensional_tear(self) -> bool:
        return any(unit.owner == 'cabal' and unit.kind == 'spacedock'
                   for unit in self.units)

    @property
    def is_gravity_rift(self) -> bool:
        return 'gravity_rift' in self.anomalies or self.has_dimensional_tear


class PlanetaryTile(Tile):
    kind = "planetary"


class HomeSystemTile(PlanetaryTile):
    kind = "home_system"


class AnomalyTile(Tile):
    kind = "anomaly"


class EmptySpaceTile(Tile):
    kind = "empty_space"


class TileCatalog:
    def __init__(self, by_number: dict[int, TileDefinition], alternates=None):
        self.by_number = by_number
        self.by_system_id = {definition.system_id: definition
                             for definition in by_number.values()}
        self.by_system_id.update(alternates or {})

    def __getitem__(self, number: int | str) -> TileDefinition:
        if isinstance(number, str) and number in self.by_system_id:
            return self.by_system_id[number]
        return self.by_number[int(number)]

    @classmethod
    def from_resources(cls, resources: Path = RESOURCES, sources: set[str] | None = None) -> TileCatalog:
        by_number = {}
        alternates = {}
        anomaly_flags = {"isAsteroidField": "asteroid_field", "isNebula": "nebula", "isSupernova": "supernova", "isGravityRift": "gravity_rift"}
        for path in sorted((resources / "systems").glob("*.json")):
            system = json.loads(path.read_text(encoding="utf-8"))
            system_id = str(system.get("id", ""))
            if sources is not None and system.get("source") not in sources:
                continue
            if system_id.isdecimal():
                number = int(system_id)
            elif system_id in ('82a', '82b'):
                number = 82
            elif system.get('source') == 'codex3' and system_id in ('92new', '93new', '94new'):
                number = int(system_id[:2])
            else:
                continue
            if number in by_number and system_id != '82b':
                raise ValueError(f"Duplicate tile number: {number}")
            image_path = resources / "tiles" / system["imagePath"]
            if not image_path.is_file():
                raise FileNotFoundError(image_path)
            # Both sides represent the same planet and use the same planet card.
            planet_ids = ['mallice'] if system_id == '82a' else system.get('planets', [])
            planets = tuple(Planet.from_data(json.loads((resources / "planets" / f"{planet_id}.json").read_text(encoding="utf-8"))) for planet_id in planet_ids)
            definition = TileDefinition(number, system_id, system["name"], image_path, planets, tuple(system.get("wormholes") or ()), tuple(name for flag, name in anomaly_flags.items() if system.get(flag)), system.get("tileBack") == "green", system.get("source", "unknown"), deepcopy(system))
            if system_id == '82b':
                alternates[system_id] = definition
            else:
                by_number[number] = definition
        return cls(by_number, alternates)

    def create(self, number: int | str | TileDefinition, position: Position,
               player: str | None = None, color=(100, 207, 224)) -> Tile:
        definition = number if isinstance(number, TileDefinition) else self[number]
        if definition.is_home_system:
            tile_class = HomeSystemTile
        elif definition.anomalies:
            tile_class = AnomalyTile
        elif definition.planets:
            tile_class = PlanetaryTile
        else:
            tile_class = EmptySpaceTile
        return tile_class(definition, position, player, tuple(color))

    def from_entry(self, entry: dict) -> Tile:
        definition = self[entry["id"]]
        variant = entry.get('planet_variant')
        if variant is not None:
            suffix = str(variant)
            planets = tuple(replace(
                planet,
                planet_id=f'{planet.planet_id}__frontier_{suffix}',
                name=f'{planet.name} · Fringe {suffix}',
            ) for planet in definition.planets)
            definition = replace(definition,
                                 system_id=f'{definition.system_id}__frontier_{suffix}',
                                 name=f'{definition.name} · Fringe {suffix}',
                                 planets=planets)
        return self.create(definition, (entry["q"], entry["r"]),
                           entry.get("player"), entry.get("color", (100, 207, 224)))


TILES = TileCatalog.from_resources(sources={"base", "pok", "codex3"})


class Board(Mapping[Position, Tile]):
    def __init__(self, tiles=()):
        self._tiles: dict[Position, Tile] = {}
        for tile in tiles:
            self.add(tile)

    def __getitem__(self, position: Position) -> Tile:
        return self._tiles[position]

    def __iter__(self) -> Iterator[Position]:
        return iter(self._tiles)

    def __len__(self) -> int:
        return len(self._tiles)

    def add(self, tile: Tile) -> None:
        if tile.position in self._tiles:
            raise ValueError(f"Position already occupied: {tile.position}")
        self._tiles[tile.position] = tile

    def remove(self, position: Position) -> Tile:
        return self._tiles.pop(position)

    def move(self, position: Position, destination: Position) -> None:
        tile = self._tiles[position]
        if position == destination:
            return
        if destination in self._tiles:
            raise ValueError(f"Position already occupied: {destination}")
        del self._tiles[position]
        tile.position = destination
        self._tiles[destination] = tile

    def neighbors(self, position: Position) -> list[Tile]:
        q, r = position
        return [self._tiles[(q + dq, r + dr)] for dq, dr in DIRECTIONS if (q + dq, r + dr) in self._tiles]

    def flip_wormhole_nexus(self) -> bool:
        """Reveal the other wormholes after first entry or control of Mallice."""
        nexus = next((tile for tile in self.values() if tile.system_id == '82a'), None)
        if nexus is None or not (nexus.units or nexus.planet_owners.get('mallice')):
            return False
        nexus.definition = TILES['82b']
        return True

    @property
    def home_tiles(self) -> list[Tile]:
        return [tile for tile in self.values() if tile.player is not None]


def adjacent_tiles(board, tile: Tile, exploration=None, faction: str | None = None) -> list[Tile]:
    """Return systems adjacent by shared edge or matching wormhole."""
    def wormhole_only(system):
        return system.number == 51 or system.system_id in ('82a', '82b')

    adjacent = [other for other in board.neighbors(tile.position)
                if not (wormhole_only(tile) or wormhole_only(other))]

    def wormholes(system):
        types = {str(kind).upper() for kind in system.wormholes}
        if exploration is not None:
            for token in exploration.space_tokens.get(system.position, ()):
                if token == 'gamma':
                    types.add('GAMMA')
                elif token.startswith('ion_'):
                    types.add(token[4:].upper())
        return types

    tile_holes = wormholes(tile)
    if not tile_holes:
        return adjacent
    for other in board.values():
        if other is tile or other in adjacent:
            continue
        other_holes = wormholes(other)
        matching = bool(tile_holes & other_holes)
        quantum_entanglement = (faction == 'ghost' and
                                bool(tile_holes & {'ALPHA', 'BETA'}) and
                                bool(other_holes & {'ALPHA', 'BETA'}))
        if matching or quantum_entanglement:
            adjacent.append(other)
    return adjacent


def faction_unit_color(faction: dict) -> str:
    """Pick the first faction-preferred component color that has the core sprites."""
    from units import UNIT_TYPES

    sprite_names = {unit['sprite'] for unit in UNIT_TYPES.values()}
    for color in faction.get('preferredColours', ()):
        if all((RESOURCES / 'units' / f'{color}_{sprite}.png').is_file()
               for sprite in sprite_names):
            return color
    raise FileNotFoundError(f"No complete unit color set for {faction['alias']}")


def load_board(map_path: Path | str | Mapping = ROOT / "maps/three_player.json",
               factions: tuple[str, ...] | list[str] | None = None) -> tuple[dict, Board]:
    if isinstance(map_path, Mapping):
        config = deepcopy(dict(map_path))
    else:
        config = json.loads(Path(map_path).read_text(encoding="utf-8"))
    if factions is not None:
        from factions import faction_catalog, validate_faction_selection
        faction_data = faction_catalog()
        slot_positions = config.get('player_slots')
        if slot_positions:
            by_position = {(entry['q'], entry['r']): entry for entry in config['tiles']}
            slots = [by_position[tuple(position)] for position in slot_positions]
        else:
            slots = [entry for entry in config['tiles'] if entry.get('faction')]
        if len(factions) != len(slots):
            raise ValueError(f"This map requires exactly {len(slots)} factions")
        if len(set(factions)) != len(factions):
            raise ValueError('Each player must choose a different faction')
        validate_faction_selection(factions)
        colors = {
            'sol': (106, 183, 255), 'jolnar': (185, 148, 248),
            'letnev': (219, 111, 132), 'hacan': (244, 183, 87),
            'arborec': (106, 190, 131), 'ghost': (63, 202, 177),
            'l1z1x': (178, 116, 132), 'muaat': (231, 121, 75),
            'saar': (208, 188, 91), 'mentak': (240, 196, 78),
            'naalu': (104, 219, 147), 'nekro': (170, 91, 100),
            'sardakk': (218, 86, 86), 'winnu': (194, 132, 255),
            'xxcha': (94, 183, 132), 'yin': (178, 131, 216),
            'yssaril': (115, 207, 144),
            'argent': (220, 160, 78), 'cabal': (173, 82, 158),
            'empyrean': (104, 122, 177), 'mahact': (180, 131, 212),
            'naaz': (148, 204, 122), 'nomad': (117, 171, 226),
            'titans': (187, 166, 107), 'keleresm': (167, 187, 211),
            'keleresx': (167, 187, 211), 'keleresa': (167, 187, 211),
        }
        for entry, alias in zip(slots, factions):
            faction = faction_data.get(alias)
            if faction is None:
                raise ValueError(f'Unknown faction: {alias}')
            entry['id'] = faction['homeSystem']
            entry['faction'] = alias
            entry['player'] = f"Player {slots.index(entry) + 1} · {faction['factionName']}"
            entry['color'] = colors.get(alias, (100, 207, 224))
            # Sol and the Ghosts both prefer the same blue component set in
            # the faction data. Give the Ghosts the available teal set so
            # their ships and command tokens stay distinct on the board.
            entry['unit_color'] = ('eth' if alias == 'ghost'
                                   else faction_unit_color(faction))
            if alias == 'ghost':
                # Tile 17 is the Creuss Gate; their planet-bearing home system
                # (tile 51) is placed beside it at the edge of the galaxy.
                entry['ghost_home_label'] = entry.get('player')
                entry['player'] = None
    board = Board(TILES.from_entry(entry) for entry in config["tiles"])
    if not board:
        raise ValueError("Map must contain at least one tile")
    for entry in config['tiles']:
        if entry.get('faction') != 'ghost':
            continue
        gate = board[(entry['q'], entry['r'])]
        requested_position = entry.get('ghost_home_position')
        if requested_position is not None:
            home_pos = tuple(requested_position)
            if home_pos in board:
                raise ValueError('The requested Creuss home system position is occupied')
        else:
            candidates = [(gate.position[0] + dq, gate.position[1] + dr)
                          for dq, dr in DIRECTIONS
                          if (gate.position[0] + dq, gate.position[1] + dr) not in board]
            if not candidates:
                # Expand the map edge if the home position is fully surrounded.
                candidates = [(gate.position[0] + 2 * dq, gate.position[1] + 2 * dr)
                              for dq, dr in DIRECTIONS
                              if (gate.position[0] + 2 * dq, gate.position[1] + 2 * dr) not in board]
            if not candidates:
                raise ValueError('Could not place the Creuss home system outside the galaxy')

            def extra_passable_neighbors(position):
                return sum(neighbor is not gate and
                           'supernova' not in neighbor.anomalies and
                           'gravity_rift' not in neighbor.anomalies
                           for neighbor in board.neighbors(position))

            home_pos = min(
                candidates,
                key=lambda pos: (
                    extra_passable_neighbors(pos),
                    -(pos[0] * gate.position[0] + pos[1] * gate.position[1]),
                ),
            )
        board.add(TILES.create(51, home_pos, entry.get('ghost_home_label'),
                               entry.get('color', (112, 190, 215))))
        entry['ghost_home_position'] = home_pos
        entry['player'] = None
    if not any(tile.number == 82 for tile in board.values()):
        # The nexus starts outside the galaxy, with no ordinary hex adjacency.
        edge = max(q for q, _ in board)
        board.add(TILES.create('82a', (edge + 2, -1)))
    from units import setup_starting_fleets
    setup_starting_fleets(board, config)
    return config, board
