"""Generate fixed base/PoK starter maps from the bundled layout descriptions."""
from __future__ import annotations

import json
from pathlib import Path
import random
import re

ROOT = Path(__file__).resolve().parents[1]
# Side pairs in clockwise order N, NE, SE, S, SW, NW.
# Topology from AsyncTI4's data/hyperlanes.properties at the resource lock revision.
LANES = {
    "83a": [(1, 4)], "84a": [(2, 5)], "85a": [(1, 5)],
    "86a": [(1, 5)], "87a": [(0, 2), (2, 4), (2, 5)],
    "88a": [(0, 3), (1, 4), (2, 4)],
    "83b": [(0, 2), (0, 3), (3, 5)],
    "84b": [(0, 3), (0, 4), (1, 3)],
    "89b": [(0, 3), (0, 4)],
}
FACTIONS = [
    ("sol", "01", "blu", [106, 183, 255]),
    ("jolnar", "12", "ppl", [178, 125, 232]),
    ("letnev", "10", "blk", [219, 111, 132]),
    ("hacan", "16", "gld", [233, 187, 82]),
    ("xxcha", "14", "grn", [101, 193, 130]),
    ("saar", "11", "red", [231, 95, 85]),
    ("sardakk", "13", "org", [238, 145, 69]),
    ("l1z1x", "06", "pnk", [236, 136, 190]),
]


def coordinates(position: str) -> tuple[int, int]:
    ring, index = int(position[0]), int(position[1:])
    if ring == 0:
        return (0, 0)
    q, r = 0, ring
    steps = [(1, -1), (0, -1), (-1, 0), (-1, 1), (0, 1), (1, 0)]
    for dq, dr in steps:
        for _ in range(ring):
            index -= 1
            if index == 0:
                return q, r
            q, r = q + dq, r + dr
    raise ValueError(f"Invalid position {position}")


def generate(count: int, layout: list[dict]) -> dict:
    blue = list(range(19, 39)) + list(range(59, 67)) + list(range(69, 77))
    red = list(range(39, 51)) + list(range(67, 69)) + list(range(77, 81))
    rng = random.Random(4000 + count)
    rng.shuffle(blue)
    rng.shuffle(red)
    tiles = []
    for item in layout:
        q, r = coordinates(item["pos"])
        tile = {"q": q, "r": r}
        static = item.get("staticTileId")
        if item.get("home"):
            seat = item["playerNumber"] - 1
            alias, system, color, rgb = FACTIONS[seat]
            tile.update(id=system, faction=alias, unit_color=color, seat=seat,
                        color=rgb, player=f"Player {seat + 1}")
        elif static == "18":
            tile["id"] = "18"
        elif static:
            match = re.fullmatch(r"(\d+[ab])([0-5])", static)
            if not match:
                raise ValueError(f"Invalid hyperlane {static}")
            base, rotation = match.group(1), int(match.group(2))
            tile["id"] = base + (str(rotation * 60) if rotation else "")
            tile["hyperlanes"] = [
                sorted(((a + rotation + 5) % 6, (b + rotation + 5) % 6))
                for a, b in LANES[base]
            ]
        else:
            index = item["miltyTileIndex"]
            tile["id"] = str((blue if index in (0, 1, 2) else red).pop())
        tiles.append(tile)
    return {
        "name": f"Prophecy of Kings {count}-player galaxy",
        "source": "Fixed systems on the AsyncTI4 standard Milty layout",
        "source_url": "https://github.com/AsyncTI4/TI4_map_generator_bot",
        "setup": "starting_fleets",
        "tiles": sorted(tiles, key=lambda t: (t["q"], t["r"])),
    }


def main() -> None:
    layouts = json.loads((ROOT / "maps/standard_layouts.json").read_text(encoding="utf-8"))
    for count, layout in layouts.items():
        result = generate(int(count), layout)
        path = ROOT / f"maps/{count}_player.json"
        path.write_text(json.dumps(result, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
