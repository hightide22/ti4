import json
from pathlib import Path
import tempfile
import unittest

import ai_personality


class AIPersonalityTests(unittest.TestCase):
    def setUp(self):
        self.original = ai_personality.active_profiles()

    def tearDown(self):
        ai_personality.install_profiles(self.original)

    def test_core_factions_have_distinct_bounded_biases(self):
        sol = ai_personality.profile_for('sol')
        jolnar = ai_personality.profile_for('jolnar')
        letnev = ai_personality.profile_for('letnev')
        self.assertGreater(sol['ground'], jolnar['ground'])
        self.assertGreater(jolnar['technology'], sol['technology'])
        self.assertGreater(letnev['fleet'], sol['fleet'])
        for profile in (sol, jolnar, letnev):
            self.assertTrue(all(.8 <= value <= 1.2 for value in profile.values()))

    def test_missing_faction_uses_neutral_preferences(self):
        self.assertEqual(set(ai_personality.profile_for('unknown').values()), {1.0})

    def test_profile_file_overrides_only_declared_values(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'profiles.json'
            path.write_text(json.dumps({'profiles': {
                'sol': {'ground': 1.14},
            }}), encoding='utf-8')
            loaded = ai_personality.load_profiles(path)
        self.assertEqual(loaded['sol']['ground'], 1.14)
        self.assertEqual(loaded['sol']['fleet'], 1.0)
        self.assertIn('jolnar', loaded)

    def test_profiles_reject_extreme_weights(self):
        with self.assertRaises(ValueError):
            ai_personality.install_profiles({'sol': {'fleet': 3.0}})


if __name__ == '__main__':
    unittest.main()
