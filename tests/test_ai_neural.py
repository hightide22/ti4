from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from types import SimpleNamespace
from unittest.mock import patch

import neural_ai
from main_menu import MainMenu
from scripts.ai_neural_train import compare, training_score


class NeuralPolicyTests(unittest.TestCase):
    def test_neutral_policy_has_no_bias(self):
        policy = neural_ai.NeuralPolicy.neutral()
        self.assertEqual(policy.predict([0.0] * neural_ai.INPUT_SIZE),
                         (0.0,) * neural_ai.OUTPUT_SIZE)

    def test_policy_round_trip_and_mutation_are_deterministic(self):
        policy = neural_ai.NeuralPolicy.random(314)
        self.assertEqual(neural_ai.NeuralPolicy.from_dict(policy.to_dict()).weights,
                         policy.weights)
        self.assertEqual(policy.mutate(42).weights, policy.mutate(42).weights)
        self.assertNotEqual(policy.mutate(42).weights, policy.weights)

    def test_checkpoint_save_and_load(self):
        policy = neural_ai.NeuralPolicy.random(2718)
        with TemporaryDirectory() as directory:
            path = Path(directory) / "policy.json"
            neural_ai.save_policy(policy, path, training={"generation": 3})
            self.assertEqual(neural_ai.load_policy(path).weights, policy.weights)
            self.assertFalse(path.with_name(path.name + ".tmp").exists())

    def test_policy_rejects_wrong_architecture_and_input_size(self):
        payload = neural_ai.NeuralPolicy.neutral().to_dict()
        payload['hidden_size'] += 1
        with self.assertRaises(ValueError):
            neural_ai.NeuralPolicy.from_dict(payload)
        with self.assertRaises(ValueError):
            neural_ai.NeuralPolicy.neutral().predict([0.0])

    def test_features_are_bounded_and_include_faction_identity(self):
        planet = SimpleNamespace(planet_id='p1', resources=3, influence=2)
        center = SimpleNamespace(number=18, planets=[], units=[],
                                 planet_owners={'mr': 'sol'})
        home = SimpleNamespace(number=1, planets=[planet], units=[],
                               planet_owners={'p1': 'sol'})
        sol = SimpleNamespace(faction='sol', command_pools={
            'tactical': 2, 'fleet': 1, 'strategic': 1}, conquest_victory_points=0)
        jolnar = SimpleNamespace(faction='jolnar', command_pools={},
                                 conquest_victory_points=0)
        window = SimpleNamespace(
            board=SimpleNamespace(values=lambda: (center, home)),
            turn_order=SimpleNamespace(round_number=12, players=(sol, jolnar)),
            neural_status_points={'sol': 4})
        features = neural_ai.extract_features(window, sol)
        self.assertEqual(len(features), neural_ai.INPUT_SIZE)
        self.assertTrue(all(-1 <= feature <= 1 for feature in features))
        self.assertEqual(features[-3:], (1.0, 0.0, 0.0))
        self.assertEqual(features[3], 1.0)

    def test_neural_adjustment_is_scoped_to_decision_context(self):
        original_policy = neural_ai.active_policy()
        policy = neural_ai.NeuralPolicy([.1] * neural_ai.WEIGHT_COUNT)
        planet = SimpleNamespace(planet_id='p1', resources=3, influence=2)
        center = SimpleNamespace(number=18, planets=[], units=[], planet_owners={})
        home = SimpleNamespace(number=1, planets=[planet], units=[],
                               planet_owners={'p1': 'sol'})
        player = SimpleNamespace(faction='sol', command_pools={},
                                 conquest_victory_points=0)
        window = SimpleNamespace(
            board=SimpleNamespace(values=lambda: (center, home)),
            turn_order=SimpleNamespace(round_number=1, players=(player,)),
            neural_status_points={})
        neural_ai.install_policy(policy)
        token = neural_ai.activate_context(window, player)
        try:
            self.assertNotEqual(neural_ai.neural_adjustment('sol', 'ground', 1), 0)
            self.assertEqual(neural_ai.neural_adjustment('jolnar', 'ground', 1), 0)
        finally:
            neural_ai.reset_context(token)
            neural_ai.install_policy(original_policy)
        self.assertEqual(neural_ai.neural_adjustment('sol', 'ground', 1), 0)

    def test_menu_only_offers_neural_switch_for_trained_supported_roster(self):
        menu = MainMenu()
        self.assertFalse(menu.neural_policy_supported)
        with patch.object(neural_ai, 'policy_ready', return_value=True):
            self.assertFalse(menu.can_toggle_neural_ai)
            menu.select_faction(2, -1)
            self.assertTrue(menu.neural_policy_supported)
            self.assertTrue(menu.can_toggle_neural_ai)
            menu.neural_ai_enabled = True
            menu.select_faction(2, 1)
            self.assertFalse(menu.neural_ai_enabled)
            self.assertFalse(menu.neural_policy_supported)

    def test_reward_prioritizes_mecatol_and_still_values_planets(self):
        score = training_score({"mecatol_status_points": 3, "resources": 4,
                                "influence": 5, "planets": 2})
        self.assertEqual(score, 10 * 3 + 4 + 5 + 2 * 2)

    def test_validation_rejects_a_faction_regression_and_total_regression(self):
        baseline = {"mean_score": 100,
                    "faction_means": {"sol": 100, "jolnar": 100, "letnev": 100}}
        candidate = {"mean_score": 105,
                     "faction_means": {"sol": 90, "jolnar": 110, "letnev": 115}}
        accepted, reasons = compare(candidate, baseline)
        self.assertFalse(accepted)
        self.assertTrue(any(reason.startswith('sol regressed') for reason in reasons))

        candidate = {"mean_score": 99,
                     "faction_means": {"sol": 101, "jolnar": 99, "letnev": 97}}
        accepted, reasons = compare(candidate, baseline)
        self.assertFalse(accepted)
        self.assertTrue(any('did not beat baseline' in reason for reason in reasons))


if __name__ == '__main__':
    unittest.main()
