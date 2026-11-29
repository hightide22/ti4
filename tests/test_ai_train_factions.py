import unittest
import random

import ai_personality
from ai_personality import style_bias
from scripts.ai_train_factions import (
    archetypes_valid, economy_fitness, mutate, validate_candidate_set,
)


class AITrainingConstraintsTests(unittest.TestCase):
    def test_saved_profiles_keep_distinct_faction_archetypes(self):
        profiles = ai_personality.active_profiles()
        self.assertTrue(archetypes_valid(profiles))

        profiles['letnev']['fleet'] = profiles['sol']['fleet']
        self.assertFalse(archetypes_valid(profiles))

    def test_mutations_are_sampled_within_archetype_constraints(self):
        profiles = ai_personality.active_profiles()
        for faction in ('sol', 'jolnar', 'letnev'):
            for seed in range(32):
                candidate = mutate(profiles[faction], faction, random.Random(seed), profiles)
                self.assertIsNotNone(candidate)
                trial = dict(profiles)
                trial[faction] = candidate
                self.assertTrue(archetypes_valid(trial))

    def test_final_score_precedes_trajectory_tiebreak(self):
        report = {
            'final': {'sol': {'planet_economy_score': 12}},
            'rounds': [
                {'players': {'sol': {'planet_economy_score': 4}}},
                {'players': {'sol': {'planet_economy_score': 8}}},
            ],
        }
        self.assertEqual(economy_fitness(report, 'sol'), (12, 6.0))

    def test_faction_style_bias_is_large_enough_to_affect_close_scores(self):
        self.assertGreater(style_bias('sol', 'ground', 6),
                           style_bias('jolnar', 'ground', 6))
        self.assertEqual(style_bias('unknown', 'ground', 4), 0.0)
        self.assertGreater(ai_personality.STYLE_BIAS_SCALE, 0.05)

    def test_validation_rejects_total_gain_that_hides_tuned_faction_loss(self):
        baseline = {
            'total_mean': 168.5,
            'faction_means': {'sol': 62.0, 'jolnar': 51.5, 'letnev': 55.0},
        }
        candidate = {
            'total_mean': 170.5,
            'faction_means': {'sol': 47.0, 'jolnar': 58.0, 'letnev': 65.5},
        }
        accepted, reasons = validate_candidate_set(baseline, candidate, ['sol'])
        self.assertFalse(accepted)
        self.assertIn('sol held-out score fell 62.000 -> 47.000', reasons)

    def test_validation_accepts_nonregressing_faction_and_total_scores(self):
        baseline = {
            'total_mean': 168.5,
            'faction_means': {'sol': 62.0, 'jolnar': 51.5, 'letnev': 55.0},
        }
        candidate = {
            'total_mean': 170.5,
            'faction_means': {'sol': 62.0, 'jolnar': 53.0, 'letnev': 55.5},
        }
        self.assertEqual(validate_candidate_set(baseline, candidate, ['sol']),
                         (True, []))

    def test_validation_rejects_lower_total_even_if_tuned_faction_improves(self):
        baseline = {
            'total_mean': 168.5,
            'faction_means': {'sol': 62.0, 'jolnar': 51.5, 'letnev': 55.0},
        }
        candidate = {
            'total_mean': 167.5,
            'faction_means': {'sol': 64.0, 'jolnar': 50.0, 'letnev': 53.5},
        }
        accepted, reasons = validate_candidate_set(baseline, candidate, ['sol'])
        self.assertFalse(accepted)
        self.assertTrue(any(reason.startswith('total held-out score fell')
                            for reason in reasons))


if __name__ == '__main__':
    unittest.main()
