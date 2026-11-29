"""Small, tunable faction tendencies for the shared bot planner.

These are decision preferences, not faction rules. The real game controllers
still validate every action. A training run may adjust the multipliers in
``data/ai_faction_profiles.json`` using balanced headless matches.
"""
from __future__ import annotations

import json
from pathlib import Path


TRAITS = ('command', 'economy', 'expansion', 'fleet', 'ground', 'technology', 'upgrades')
PROFILE_PATH = Path(__file__).resolve().parent / 'data' / 'ai_faction_profiles.json'
STYLE_BIAS_SCALE = 1.0

# Mild starting biases based on each faction's strengths. Later self-play can
# nudge these within a narrow range instead of replacing the planner wholesale.
DEFAULT_PROFILES = {
    'sol': {'command': 1.01, 'economy': 1.00, 'expansion': 1.03,
            'fleet': 1.00, 'ground': 1.02, 'technology': .99, 'upgrades': 1.00},
    'jolnar': {'command': 1.00, 'economy': 1.01, 'expansion': 1.00,
               'fleet': 1.00, 'ground': 1.00, 'technology': 1.01, 'upgrades': 1.04},
    'letnev': {'command': 1.01, 'economy': 1.01, 'expansion': 1.00,
               'fleet': 1.02, 'ground': .99, 'technology': 1.00, 'upgrades': 1.01},
}
_NEUTRAL = {trait: 1.0 for trait in TRAITS}


def _validated(profiles):
    result = {}
    for faction, values in profiles.items():
        merged = dict(_NEUTRAL)
        for trait in TRAITS:
            if trait in values:
                value = float(values[trait])
                if not .80 <= value <= 1.20:
                    raise ValueError(f'{faction}.{trait} must be between 0.80 and 1.20')
                merged[trait] = round(value, 4)
        result[str(faction)] = merged
    return result


def load_profiles(path=PROFILE_PATH):
    profiles = dict(DEFAULT_PROFILES)
    path = Path(path)
    if path.exists():
        payload = json.loads(path.read_text(encoding='utf-8'))
        profiles.update(payload.get('profiles', payload))
    return _validated(profiles)


_ACTIVE_PROFILES = load_profiles()


def install_profiles(profiles):
    """Replace active tendencies; intended for deterministic training runs."""
    global _ACTIVE_PROFILES
    _ACTIVE_PROFILES = _validated(profiles)


def active_profiles():
    return {faction: dict(values) for faction, values in _ACTIVE_PROFILES.items()}


def profile_for(faction):
    return dict(_ACTIVE_PROFILES.get(faction, _NEUTRAL))


def style_bias(faction, trait, magnitude=1.0):
    """Return the score adjustment for one faction tendency."""
    static_bias = (profile_for(faction)[trait] - 1.0) * STYLE_BIAS_SCALE * magnitude
    from neural_ai import neural_adjustment
    return static_bias + neural_adjustment(faction, trait, magnitude)


def save_profiles(profiles, path=PROFILE_PATH, *, training=None):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    payload = {'version': 1, 'profiles': _validated(profiles)}
    if training:
        payload['training'] = training
    path.write_text(json.dumps(payload, indent=2, sort_keys=True) + '\n',
                    encoding='utf-8')
