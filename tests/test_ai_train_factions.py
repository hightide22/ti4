import unittest

import ai_personality
from scripts.ai_train_factions import archetypes_valid


class AITrainingConstraintsTests(unittest.TestCase):
    def test_saved_profiles_keep_distinct_faction_archetypes(self):
        profiles = ai_personality.active_profiles()
        self.assertTrue(archetypes_valid(profiles))

        profiles['letnev']['fleet'] = profiles['sol']['fleet']
        self.assertFalse(archetypes_valid(profiles))


if __name__ == '__main__':
    unittest.main()
