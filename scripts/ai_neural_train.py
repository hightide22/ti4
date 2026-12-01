"""Train the optional neural preference policy through 20-round self-play.

Each episode has three players on the symmetric map. One focal bot uses the
candidate network while its two opponents use the existing planner. Mecatol
status points are the primary reward, with planet ownership and economy as
secondary reward. Candidate checkpoints are promoted only after a held-out
comparison that improves total score without regressing any faction.

Examples:
    .venv/Scripts/python scripts/ai_neural_train.py --generations 1
    .venv/Scripts/python scripts/ai_neural_train.py --hours 5
"""
from __future__ import annotations

import argparse
from concurrent.futures import ProcessPoolExecutor
from datetime import datetime
import json
import os
from pathlib import Path
import random
import sys
from time import perf_counter
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

import neural_ai
from neural_ai import NeuralPolicy
from scripts import ai_benchmark
from scripts.ai_balanced_economy import BalancedHeadlessGame, DEFAULT_FACTIONS


ROUNDS = 20
MECATOL_POINT_VALUE = 10
PLANET_COUNT_VALUE = 2
MAX_MATCH_SECONDS = 900


class TrainingWindowExpired(Exception):
    """The allotted session ended before the current generation was complete."""


def check_deadline(deadline):
    if deadline is not None and perf_counter() >= deadline:
        raise TrainingWindowExpired("The five-hour training window has ended")


def training_score(metrics):
    """Mecatol status points lead; planets and yields remain valuable."""
    planet_score = (metrics["resources"] + metrics["influence"] +
                    PLANET_COUNT_VALUE * metrics["planets"])
    return MECATOL_POINT_VALUE * metrics["mecatol_status_points"] + planet_score


class NeuralTrainingGame(BalancedHeadlessGame):
    focal_faction = None

    def __init__(self, count=3, factions=None, seed=1, mode="standard"):
        self.neural_status_points = {}
        super().__init__(count=count, factions=factions, seed=seed, mode=mode)
        self.neural_status_points = {player.faction: 0
                                     for player in self.turn_order.players}
        self.ai.neural_factions = ({self.focal_faction}
                                   if self.focal_faction else set())

    def finish_status_phase(self):
        super().finish_status_phase()
        center = next((tile for tile in self.board.values() if tile.number == 18), None)
        owner = center.planet_owners.get("mr") if center else None
        if owner in self.neural_status_points:
            self.neural_status_points[owner] += 1

    def metrics(self):
        result = super().metrics()
        for faction, values in result.items():
            values["mecatol_status_points"] = self.neural_status_points.get(faction, 0)
            values["training_score"] = training_score(values)
        return result


def rotated_factions(seed):
    offset = seed % len(DEFAULT_FACTIONS)
    return DEFAULT_FACTIONS[offset:] + DEFAULT_FACTIONS[:offset]


def run_episode(policy, focal_faction, seed, rounds=ROUNDS, *,
                deadline=None, progress=print, capture_history=False):
    check_deadline(deadline)
    neural_ai.install_policy(policy)
    game_class = type(
        f"NeuralTrainingGame_{focal_faction}", (NeuralTrainingGame,),
        {"focal_faction": focal_faction})
    with patch.object(ai_benchmark, "HeadlessGame", game_class):
        report = ai_benchmark.run_match(
            count=3, rounds=rounds, seed=seed, factions=rotated_factions(seed),
            max_steps=20000, max_seconds=MAX_MATCH_SECONDS, mode="standard")
    check_deadline(deadline)
    if report.get("status") not in ("passed", "won"):
        details = report.get("traceback")
        message = (f"Neural training match failed ({focal_faction}, seed {seed}): "
                   f"{report.get('error')}")
        if details:
            message += f"\n{details}"
        raise RuntimeError(message)
    outcome = dict(report["final"][focal_faction])
    outcome["wall_seconds"] = report["wall_seconds"]
    if capture_history:
        snapshots = [{"round": 0, "players": report["initial"]}]
        snapshots.extend(report.get("rounds", []))
        outcome["round_history"] = [
            {
                "round": snapshot["round"],
                "units": snapshot["players"][focal_faction]["units"],
                "technologies": snapshot["players"][focal_faction]["technologies"],
                "planets": snapshot["players"][focal_faction]["planets"],
                "resources": snapshot["players"][focal_faction]["resources"],
                "influence": snapshot["players"][focal_faction]["influence"],
                "trade_goods": snapshot["players"][focal_faction]["trade_goods"],
                "systems": snapshot["players"][focal_faction]["systems"],
            }
            for snapshot in snapshots
        ]
    if progress is not None:
        progress(f"    seed {seed} · {focal_faction}: "
                 f"{outcome['mecatol_status_points']} Mecatol VP, "
                 f"{outcome['planets']} planets, score {outcome['training_score']} "
                 f"({outcome['wall_seconds']:.1f}s)")
    return outcome


def _run_episode_worker(job):
    policy, faction, seed, rounds, deadline, capture_history = job
    return run_episode(policy, faction, seed, rounds,
                       deadline=deadline, progress=None,
                       capture_history=capture_history)


def default_worker_count():
    """Use up to three match processes while reserving one logical CPU."""
    return max(1, min(3, (os.cpu_count() or 2) - 1))


def evaluate(policy, seeds, rounds=ROUNDS, *, deadline=None, workers=1,
             progress=print, capture_history=False):
    faction_scores = {faction: [] for faction in DEFAULT_FACTIONS}
    episodes = []
    jobs = [(policy, faction, seed, rounds, deadline, capture_history)
            for seed in seeds for faction in DEFAULT_FACTIONS]
    worker_count = max(1, min(int(workers), len(jobs)))
    if worker_count > 1:
        # Keep independent matches reproducible across spawned processes.
        previous_hash_seed = os.environ.get("PYTHONHASHSEED")
        os.environ["PYTHONHASHSEED"] = "0"
        try:
            with ProcessPoolExecutor(max_workers=worker_count) as executor:
                outcomes = executor.map(_run_episode_worker, jobs)
                evaluated = list(zip(jobs, outcomes))
        finally:
            if previous_hash_seed is None:
                os.environ.pop("PYTHONHASHSEED", None)
            else:
                os.environ["PYTHONHASHSEED"] = previous_hash_seed
    else:
        evaluated = [(job, _run_episode_worker(job)) for job in jobs]

    for (_, faction, seed, _, _, _), outcome in evaluated:
        if progress is not None:
            progress(f"    seed {seed} · {faction}: "
                     f"{outcome['mecatol_status_points']} Mecatol VP, "
                     f"{outcome['planets']} planets, score {outcome['training_score']} "
                     f"({outcome['wall_seconds']:.1f}s)")
        faction_scores[faction].append(outcome["training_score"])
        episode = {"seed": seed, "faction": faction,
                   "mecatol_status_points": outcome["mecatol_status_points"],
                   "planets": outcome["planets"],
                   "resources": outcome["resources"],
                   "influence": outcome["influence"],
                   "training_score": outcome["training_score"],
                   "wall_seconds": outcome["wall_seconds"],
                   "units": outcome["units"],
                   "technologies": outcome["technologies"]}
        if capture_history:
            episode["round_history"] = outcome["round_history"]
        episodes.append(episode)
    means = {faction: round(sum(scores) / len(scores), 3)
             for faction, scores in faction_scores.items()}
    return {"faction_means": means,
            "mean_score": round(sum(means.values()) / len(means), 3),
            "episodes": episodes}


def compare(candidate, baseline, changed_factions=DEFAULT_FACTIONS):
    reasons = []
    if candidate["mean_score"] <= baseline["mean_score"]:
        reasons.append("candidate mean did not beat baseline")
    for faction in changed_factions:
        before = baseline["faction_means"][faction]
        after = candidate["faction_means"][faction]
        if after < before:
            reasons.append(f"{faction} regressed: {before:.3f} -> {after:.3f}")
    return not reasons, reasons


def train_generation(*, generation, seed, rounds=ROUNDS, seed_count=1,
                     validation_seed_count=1, candidates=2, report_dir=None,
                     run_id="manual", deadline=None, workers=1, progress=print):
    if rounds != ROUNDS:
        raise ValueError("The neural experiment is configured for exactly 20 rounds")
    if seed_count < 1 or validation_seed_count < 1 or candidates < 1:
        raise ValueError("Seeds and candidate count must be positive")
    started = perf_counter()
    incumbent = neural_ai.load_policy()
    baseline_policy = incumbent
    training_seeds = [seed + index for index in range(seed_count)]
    validation_seeds = [seed + 50000 + index for index in range(validation_seed_count)]
    progress(f"Generation {generation}: baseline, 20 rounds · seeds {training_seeds}")
    baseline_training = evaluate(baseline_policy, training_seeds, rounds,
                                  deadline=deadline, workers=workers,
                                  progress=progress)
    best_policy = baseline_policy
    best_training = baseline_training
    candidate_reports = []

    for index in range(candidates):
        mutation_seed = seed * 101 + generation * 17 + index
        candidate_policy = (NeuralPolicy.random(mutation_seed)
                            if best_policy is None else
                            best_policy.mutate(mutation_seed))
        progress(f"  Candidate {index + 1}/{candidates}: evaluating on training seeds")
        candidate_training = evaluate(
            candidate_policy, training_seeds, rounds,
            deadline=deadline, workers=workers, progress=progress)
        candidate_reports.append({"training": candidate_training,
                                  "policy": candidate_policy.to_dict()})
        if candidate_training["mean_score"] > best_training["mean_score"]:
            best_policy, best_training = candidate_policy, candidate_training

    accepted = False
    validation = {"seeds": validation_seeds, "accepted": False,
                  "skipped": "No candidate beat the baseline on training seeds"}
    if best_policy is not baseline_policy:
        progress(f"  Validating candidate on held-out seeds {validation_seeds}")
        baseline_validation = evaluate(
            baseline_policy, validation_seeds, rounds,
            deadline=deadline, workers=workers, progress=progress,
            capture_history=True)
        candidate_validation = evaluate(
            best_policy, validation_seeds, rounds,
            deadline=deadline, workers=workers, progress=progress,
            capture_history=True)
        check_deadline(deadline)
        accepted, rejection_reasons = compare(candidate_validation, baseline_validation)
        validation = {"seeds": validation_seeds,
                      "baseline": baseline_validation,
                      "candidate": candidate_validation,
                      "accepted": accepted,
                      "rejection_reasons": rejection_reasons}
        if accepted:
            neural_ai.save_policy(best_policy, training={
                "run_id": run_id, "generation": generation,
                "rounds_per_match": rounds,
                "training_seeds": training_seeds,
                "validation_seeds": validation_seeds,
                "candidate_set_accepted": True,
                "validation_baseline_mean": baseline_validation["mean_score"],
                "validation_candidate_mean": candidate_validation["mean_score"],
                "validation_faction_means": candidate_validation["faction_means"],
                "score": "10 * Mecatol status VP + resources + influence + 2 * planets",
            })
            progress(f"  Promoted checkpoint: {baseline_validation['mean_score']:.2f} "
                     f"-> {candidate_validation['mean_score']:.2f}")
        else:
            progress("  Kept previous checkpoint: held-out validation rejected candidate")

    report = {
        "generation": generation, "players": 3, "rounds": rounds,
        "run_id": run_id,
        "workers": workers,
        "factions": list(DEFAULT_FACTIONS), "training_seeds": training_seeds,
        "baseline_training": baseline_training, "best_training": best_training,
        "candidates": candidate_reports, "validation": validation,
        "accepted": accepted, "objective": {
            "mecatol_status_point_value": MECATOL_POINT_VALUE,
            "planet_count_value": PLANET_COUNT_VALUE,
            "score": "10 * Mecatol status VP + resources + influence + 2 * planets",
        },
        "elapsed_seconds": round(perf_counter() - started, 3),
    }
    check_deadline(deadline)
    if report_dir:
        report_dir = Path(report_dir)
        report_dir.mkdir(parents=True, exist_ok=True)
        path = report_dir / f"neural_training_{run_id}_g{generation:05d}.json"
        path.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        progress(f"  Report saved: {path}")
    return report


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--hours", type=float, default=5.0,
                        help="Training window; finish the active match, then discard an incomplete generation")
    parser.add_argument("--generations", type=int,
                        help="Optional generation limit for a short experiment")
    parser.add_argument("--rounds", type=int, default=ROUNDS)
    parser.add_argument("--seeds", type=int, default=1,
                        help="Paired training seeds per generation")
    parser.add_argument("--validation-seeds", type=int, default=1)
    parser.add_argument("--candidates", type=int, default=2)
    parser.add_argument("--workers", type=int, default=None,
                        help="Parallel match processes (default: leave one logical CPU free, max 3)")
    parser.add_argument("--seed", type=int, default=None)
    parser.add_argument("--report-dir", type=Path,
                        default=ROOT / "reports" / "neural_training")
    args = parser.parse_args(argv)
    if args.hours <= 0 or args.rounds != ROUNDS:
        parser.error("--hours must be positive and --rounds is fixed at 20")
    if args.generations is not None and args.generations < 1:
        parser.error("--generations must be positive")
    if args.seeds < 1 or args.validation_seeds < 1 or args.candidates < 1:
        parser.error("seeds and candidates must be positive")
    if args.workers is not None and args.workers < 1:
        parser.error("--workers must be positive")
    workers = args.workers if args.workers is not None else default_worker_count()

    seed = args.seed if args.seed is not None else random.SystemRandom().randrange(1, 2**31)
    run_id = datetime.now().strftime("%Y%m%d_%H%M%S")
    started = perf_counter()
    deadline = started + args.hours * 3600
    generation = 0
    completed_generations = 0
    failed_generations = 0
    consecutive_failures = 0
    fatal_error = None
    neural_ai.install_policy(neural_ai.load_policy())
    print(f"Parallel match workers: {workers}")
    try:
        while perf_counter() < deadline and (
                args.generations is None or generation < args.generations):
            generation += 1
            generation_seed = seed + (generation - 1) * 1000
            try:
                train_generation(
                    generation=generation, seed=generation_seed,
                    rounds=args.rounds, seed_count=args.seeds,
                    validation_seed_count=args.validation_seeds,
                    candidates=args.candidates, report_dir=args.report_dir,
                    run_id=run_id, deadline=deadline, workers=workers)
            except TrainingWindowExpired as error:
                cutoff = {
                    "generation": generation,
                    "run_id": run_id,
                    "rounds": args.rounds,
                    "seed": generation_seed,
                    "status": "stopped_at_training_window",
                    "error": str(error),
                    "elapsed_seconds": round(perf_counter() - started, 3),
                }
                args.report_dir.mkdir(parents=True, exist_ok=True)
                cutoff_path = args.report_dir / (
                    f"neural_training_{run_id}_g{generation:05d}_window_end.json")
                cutoff_path.write_text(json.dumps(cutoff, indent=2) + "\n",
                                       encoding="utf-8")
                print(f"Training window ended; discarded incomplete generation {generation}.")
                print(f"  Window report saved: {cutoff_path}")
                break
            except (RuntimeError, ValueError) as error:
                failed_generations += 1
                consecutive_failures += 1
                failure = {
                    "generation": generation,
                    "run_id": run_id,
                    "rounds": args.rounds,
                    "seed": generation_seed,
                    "status": "skipped_match_failure",
                    "error": f"{type(error).__name__}: {error}",
                    "elapsed_seconds": round(perf_counter() - started, 3),
                }
                args.report_dir.mkdir(parents=True, exist_ok=True)
                failure_path = args.report_dir / (
                    f"neural_training_{run_id}_g{generation:05d}_failed.json")
                failure_path.write_text(json.dumps(failure, indent=2) + "\n",
                                        encoding="utf-8")
                neural_ai.install_policy(neural_ai.load_policy())
                print(f"Generation {generation} skipped after a match failure: {error}")
                print(f"  Failure report saved: {failure_path}")
                if consecutive_failures >= 3:
                    fatal_error = error
                    break
                continue
            completed_generations += 1
            consecutive_failures = 0
    finally:
        neural_ai.install_policy(neural_ai.load_policy())
    print(f"Neural training stopped after {perf_counter() - started:.1f}s: "
          f"{completed_generations} completed, {failed_generations} skipped "
          f"out of {generation} generation attempts")
    if fatal_error is not None:
        parser.exit(1, "Neural training stopped after three consecutive "
                    f"generation failures: {fatal_error}\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
