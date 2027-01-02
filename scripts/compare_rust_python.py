"""Compare end-to-end fixed-round games using each implementation's own bots."""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import re
import statistics
import subprocess
import sys
from time import perf_counter

ROOT = Path(__file__).resolve().parents[1]
FACTIONS = ("sol", "jolnar", "letnev")


def timed(command: list[str]) -> tuple[float, str]:
    start = perf_counter()
    result = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, check=True)
    return perf_counter() - start, result.stdout


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rust-exe", type=Path, default=ROOT / "rust/target/release/simulate.exe")
    parser.add_argument("--rounds", type=int, default=1)
    parser.add_argument("--seeds", nargs="+", type=int, default=[7, 23, 42])
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    rows = []
    for seed in args.seeds:
        python_time, python_output = timed([
            sys.executable, str(ROOT / "scripts/ai_benchmark.py"), "--players", "3",
            "--factions", *FACTIONS, "--rounds", str(args.rounds), "--seed", str(seed),
        ])
        match = re.search(r"(?:PASSED|WON): 3 players, seed \d+, .*?, (\d+) decisions", python_output)
        if not match:
            raise RuntimeError(f"Python benchmark did not complete: {python_output}")
        rust_time, rust_output = timed([
            str(args.rust_exe.resolve()), "--map=maps/three_player.json",
            f"--factions={','.join(FACTIONS)}", f"--seeds={seed}",
            f"--benchmark-rounds={args.rounds}",
        ])
        report = json.loads(rust_output)
        rows.append(dict(seed=seed, python_seconds=round(python_time, 3),
                         rust_seconds=round(rust_time, 3), python_steps=int(match[1]),
                         rust_steps=report["steps"], rust_rounds=report["completed_rounds"]))
    print(json.dumps({
        "rounds": args.rounds, "factions": FACTIONS, "trials": rows,
        "median_python_seconds": statistics.median(r["python_seconds"] for r in rows),
        "median_rust_seconds": statistics.median(r["rust_seconds"] for r in rows),
        "scope": "Fresh processes including startup and asset loading. Bot policies and rules differ.",
    }, indent=2))


if __name__ == "__main__":
    main()
