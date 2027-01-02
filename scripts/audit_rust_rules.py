"""Check structural coverage of base/PoK card catalogs in the Rust source.

This checks identifiers and deck inclusion. It does not establish timing,
targeting or rules-text correctness.
"""
from __future__ import annotations

import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / "assets/source/asyncti4/src/main/resources/data"
SOURCE = ROOT / "rust/src"


def constant(text: str, name: str) -> set[str]:
    body = text.split(f"const {name}:", 1)[1].split("];", 1)[0]
    return set(re.findall(r'"([^"]+)"', body))


def cards(path: str, sources: tuple[str, ...]) -> list[dict]:
    return [card for card in json.loads((DATA / path).read_text(encoding="utf-8"))
            if card.get("source") in sources]


def main() -> None:
    game = (SOURCE / "game.rs").read_text(encoding="utf-8")
    agenda = (SOURCE / "agenda.rs").read_text(encoding="utf-8")
    all_source = "\n".join(p.read_text(encoding="utf-8") for p in SOURCE.rglob("*.rs"))
    actions = cards("action_cards/action_cards.json", ("base", "pok", "codex1"))
    missing_actions = sorted({c["alias"] for c in actions} - constant(game, "ACTION_DECK"))
    supported = constant(agenda, "SUPPORTED")
    removed = constant(agenda, "POK_REMOVED_BASE")
    base = json.loads((DATA / "agendas/base.json").read_text(encoding="utf-8"))
    pok = json.loads((DATA / "agendas/pok.json").read_text(encoding="utf-8"))
    agendas = [c for c in base if c["alias"] not in removed] + pok
    missing_agendas = sorted({c["alias"] for c in agendas} - supported)
    missing = {"actions": missing_actions, "agendas": missing_agendas}
    counts = {"actions": len(actions), "agendas": len(agendas)}
    for kind in ("public_objectives", "secret_objectives"):
        entries = cards(f"{kind}/{kind}.json", ("base", "pok"))
        counts[kind] = len(entries)
        missing[kind] = sorted(c["alias"] for c in entries if f'"{c["alias"]}"' not in all_source)
    print(json.dumps({"counts": counts, "missing_identifiers": missing,
                      "scope": "Identifier coverage only, not full rules parity"}, indent=2))
    if any(missing.values()):
        raise SystemExit(1)


if __name__ == "__main__":
    main()
