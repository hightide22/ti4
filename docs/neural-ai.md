# Experimental Neural AI

The neural policy is an optional layer over the existing legal-action planner.
The planner still creates and validates every game action; the network only
adjusts faction preference scores. The regular AI remains the default.

## Training

Run a short training session from the repository root:

```powershell
.venv\Scripts\python.exe -u scripts\ai_neural_train.py --generations 1
```

The daily runner can use a bounded wall-clock budget:

```powershell
.venv\Scripts\python.exe -u scripts\ai_neural_train.py --hours 10
```

Each episode has three players and exactly 20 rounds on a symmetric map. One
focal faction uses the candidate network; the other two use the existing AI.
The score is 10 points per Mecatol Rex status-phase point, plus controlled
planet resources, influence, and two points per controlled planet. Faction
seat assignments rotate with the seed.

Candidate weights are promoted only after a held-out comparison beats the
current policy overall without lowering the score of any of the three
factions. Accepted weights are stored in `data/ai_neural_policy.json`; each
generation writes a separate JSON report under `reports/neural_training/`.
The network is a small, pure-Python feed-forward model trained by mutation and
self-play, so PyTorch is not required. This is an experiment, not a change to
the game's rules or its scoring.

Within each evaluation, independent faction matches run in separate processes.
The trainer defaults to leaving one logical CPU free and caps parallel workers
at three; override this with `--workers` when running it manually. Reports record
the worker count used for each generation.

## In-game switch

After a checkpoint has been accepted, the three-player setup menu shows
`EXPERIMENTAL NEURAL POLICY`. It is available when the selected factions are
Sol, Jol-Nar, and Letnev. Enabling it also enables AI opponents; the network
controls only bot turns. Leave it unchecked to use the regular AI.

## Daily Windows Task Scheduler runner

`scripts\run_ai_neural_training.ps1` starts the trainer without a visible
console, saves stdout and errors under `reports/neural_training/logs/`, and
runs the Python process below normal priority. Without `-Hours`, it runs for
five hours, then finishes only the active match and discards an incomplete
generation. Failed generations are
saved as separate reports and skipped; three consecutive failures stop the run.
The registered task starts daily every six hours at 00:40, 06:40, 12:40, and
18:40 Moscow time. It allows up to five hours and fifteen minutes for the last
match to finish, starts missed runs when the machine becomes
available, and ignores overlapping runs. The user must be logged in for the
interactive task to start.
