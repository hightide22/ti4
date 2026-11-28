"""Tune small faction style weights with paired, balanced self-play matches.

This is bounded heuristic evolution, not neural-network training: each
candidate changes two policy weights, then competes against the same factions
on the same seeds. Only improvements to the focal faction's planet economy
score are kept.

Example:
    .venv/Scripts/python scripts/ai_train_factions.py --rounds 4 --seeds 2
"""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import random
import sys
from time import perf_counter

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

import ai_personality
from scripts.ai_balanced_economy import DEFAULT_FACTIONS, run_balanced_match

FACTION_TUNABLES = {
    'sol': ('expansion', 'ground', 'command'),
    'jolnar': ('technology', 'upgrades', 'economy'),
    'letnev': ('fleet', 'command', 'economy'),
}


def archetypes_valid(profiles):
    """Keep the learned styles aligned with each faction's intended identity."""
    return (
        profiles['sol']['ground'] > profiles['jolnar']['ground']
        and profiles['jolnar']['technology'] > profiles['sol']['technology']
        and profiles['letnev']['fleet'] > profiles['sol']['fleet']
    )


def mutate(profile, faction, rng):
    result = dict(profile)
    traits = FACTION_TUNABLES.get(faction, ai_personality.TRAITS)
    for trait in rng.sample(traits, 2):
        step = rng.choice((-.08, -.04, .04, .08))
        result[trait] = round(max(.9, min(1.1, result[trait] + step)), 4)
    return result


def evaluate(profiles, faction, seeds, rounds, *, progress):
    ai_personality.install_profiles(profiles)
    scores = []
    for seed in seeds:
        report = run_balanced_match(seed=seed, rounds=rounds,
                                    factions=DEFAULT_FACTIONS)
        if report.get('status') not in ('passed', 'won'):
            raise RuntimeError(f"Match failed for seed {seed}: {report.get('error')}")
        score = report['final'][faction]['planet_economy_score']
        scores.append(score)
        progress(f"    seed {seed}: {faction}={score}, "
                 f"{report['wall_seconds']:.1f}s, {report['steps']} decisions")
    return sum(scores) / len(scores), scores


def evaluate_all(profiles, seeds, rounds, *, progress):
    """Held-out paired check across the whole roster, not just early points."""
    ai_personality.install_profiles(profiles)
    totals = {faction: [] for faction in DEFAULT_FACTIONS}
    for seed in seeds:
        report = run_balanced_match(seed=seed, rounds=rounds,
                                    factions=DEFAULT_FACTIONS)
        if report.get('status') not in ('passed', 'won'):
            raise RuntimeError(f"Validation match failed for seed {seed}: "
                               f"{report.get('error')}")
        for faction in DEFAULT_FACTIONS:
            totals[faction].append(report['final'][faction]['planet_economy_score'])
        progress(f"    validation seed {seed}: " + ', '.join(
            f"{faction}={report['final'][faction]['planet_economy_score']}"
            for faction in DEFAULT_FACTIONS))
    means = {faction: round(sum(values) / len(values), 3)
             for faction, values in totals.items()}
    return {'faction_means': means,
            'total_mean': round(sum(means.values()), 3),
            'seed_scores': totals}


def train(*, rounds=4, seed=71, seed_count=2, candidates=2,
          validation_rounds=20, validation_seeds=1,
          report_path=None, profile_path=ai_personality.PROFILE_PATH,
          progress=print):
    if rounds < 1 or seed_count < 1 or candidates < 1 or validation_rounds < 1 or validation_seeds < 1:
        raise ValueError('training and validation rounds, seeds, and candidates must be positive')
    profiles = ai_personality.load_profiles(profile_path)
    profiles = {faction: profiles[faction] for faction in DEFAULT_FACTIONS}
    starting_profiles = {faction: dict(profile) for faction, profile in profiles.items()}
    if not archetypes_valid(starting_profiles):
        raise ValueError('Starting profiles violate faction archetype ordering')
    seeds = [seed + offset for offset in range(seed_count)]
    report = {'rounds_per_match': rounds, 'seeds': seeds, 'factions': {},
              'scoring': 'mean controlled-planet resources plus influence'}
    started = perf_counter()

    for faction_index, faction in enumerate(DEFAULT_FACTIONS):
        base = dict(profiles.get(faction, ai_personality.profile_for(faction)))
        progress(f"Training {faction}: evaluating current profile")
        baseline, baseline_scores = evaluate(
            profiles, faction, seeds, rounds, progress=progress)
        best_profile, best_score, best_scores = base, baseline, baseline_scores
        rng = random.Random(seed * 101 + faction_index)
        candidate_results = []
        for candidate_index in range(candidates):
            candidate = mutate(base, faction, rng)
            trial_profiles = dict(profiles)
            trial_profiles[faction] = candidate
            if not archetypes_valid(trial_profiles):
                candidate_results.append({
                    'profile': candidate,
                    'mean_score': None,
                    'seed_scores': [],
                    'rejected_reason': 'would violate faction archetype ordering',
                })
                progress('  Skipping candidate that violates faction archetype ordering')
                continue
            progress(f"  Candidate {candidate_index + 1}/{candidates}: "
                     f"{', '.join(f'{key}={candidate[key]:.2f}' for key in ai_personality.TRAITS)}")
            score, scores = evaluate(trial_profiles, faction, seeds, rounds,
                                     progress=progress)
            candidate_results.append({'profile': candidate, 'mean_score': score,
                                      'seed_scores': scores})
            if score > best_score + 1e-9:
                best_profile, best_score, best_scores = candidate, score, scores

        profiles[faction] = best_profile
        improvement = best_score - baseline
        report['factions'][faction] = {
            'baseline_mean': round(baseline, 3),
            'baseline_seed_scores': baseline_scores,
            'best_mean': round(best_score, 3),
            'best_seed_scores': best_scores,
            'improvement': round(improvement, 3),
            'accepted': improvement > 1e-9,
            'profile': best_profile,
            'candidates': candidate_results,
        }
        progress(f"  Kept {'candidate' if improvement > 0 else 'baseline'}; "
                 f"mean change {improvement:+.2f}")

    holdout_seeds = [seed + 10000 + offset for offset in range(validation_seeds)]
    baseline_validation = candidate_validation = None
    accepted = False
    if profiles == starting_profiles:
        report['validation'] = {
            'rounds': validation_rounds, 'seeds': holdout_seeds,
            'accepted_candidate_set': False,
            'skipped': 'No candidate changed its focal faction profile after training matches',
        }
        progress('Skipping long holdout: no candidate improved its training score')
    else:
        progress(f"Validating complete profile set for {validation_rounds} rounds")
        baseline_validation = evaluate_all(
            starting_profiles, holdout_seeds, validation_rounds, progress=progress)
        candidate_validation = evaluate_all(
            profiles, holdout_seeds, validation_rounds, progress=progress)
        accepted = candidate_validation['total_mean'] >= baseline_validation['total_mean']
        if not accepted:
            profiles = starting_profiles
        report['validation'] = {
            'rounds': validation_rounds, 'seeds': holdout_seeds,
            'baseline': baseline_validation, 'candidate': candidate_validation,
            'accepted_candidate_set': accepted,
        }
    report['elapsed_seconds'] = round(perf_counter() - started, 3)
    report['training_method'] = 'paired bounded random search on symmetric maps'
    ai_personality.save_profiles(
        profiles, profile_path,
        training={'method': report['training_method'], 'rounds_per_match': rounds,
                  'seeds': seeds, 'candidates_per_faction': candidates,
                  'validation_rounds': validation_rounds,
                  'validation_seeds': holdout_seeds,
                  'candidate_set_accepted': accepted})
    if report_path:
        report_path = Path(report_path)
        report_path.parent.mkdir(parents=True, exist_ok=True)
        report_path.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    ai_personality.install_profiles(profiles)
    progress(f"Training complete in {report['elapsed_seconds']:.1f}s")
    for faction, result in report['factions'].items():
        progress(f"  {faction}: {result['baseline_mean']:.2f} -> "
                 f"{result['best_mean']:.2f} ({result['improvement']:+.2f})")
    if baseline_validation:
        progress(f"  held-out total: {baseline_validation['total_mean']:.2f} -> "
                 f"{candidate_validation['total_mean']:.2f}; "
                 f"{'kept' if accepted else 'reverted'} candidate profiles")
    return report


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--rounds', type=int, default=4,
                        help='Rounds in each fast training match (default: 4)')
    parser.add_argument('--seed', type=int, default=71)
    parser.add_argument('--seeds', type=int, default=2,
                        help='Paired map/dice seeds per profile (default: 2)')
    parser.add_argument('--candidates', type=int, default=2,
                        help='Mutations tried per faction (default: 2)')
    parser.add_argument('--validation-rounds', type=int, default=20,
                        help='Held-out long-game comparison before profiles are saved (default: 20)')
    parser.add_argument('--validation-seeds', type=int, default=1,
                        help='Paired held-out seeds (default: 1)')
    parser.add_argument('--profile-output', type=Path, default=ai_personality.PROFILE_PATH)
    parser.add_argument('--report', type=Path,
                        default=ROOT / 'reports' / 'ai_faction_training.json')
    args = parser.parse_args(argv)
    try:
        train(rounds=args.rounds, seed=args.seed, seed_count=args.seeds,
              candidates=args.candidates, validation_rounds=args.validation_rounds,
              validation_seeds=args.validation_seeds, report_path=args.report,
              profile_path=args.profile_output)
    except (RuntimeError, ValueError) as error:
        parser.exit(1, f'Training failed: {error}\n')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
