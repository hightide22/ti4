# Rust game

The Rust application runs local Twilight Imperium IV games using the repository's map and component assets. It supports the base game, Prophecy of Kings and selected Codex replacements. The Python application remains available for comparison.

## Run on Windows

Install Rust and a compatible linker, then run from the repository root.

```powershell
cargo run --release --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --setup
```

Choose three or four players, assign factions and select hotseat or a human seat. To start directly on the default three-player map, omit `--setup`. To play against the computer as seat 1, use `--human=1`. A map path can be supplied before the options.

The viewer reads the assets in `assets/source/asyncti4/src/main/resources`. If they are absent, install the Python requirements and run `scripts/fetch_assets.py` as described in the main README.

## Controls

- Select a system with the mouse. Drag with the right or middle button to pan, use the wheel to zoom and press **F** to fit the map.
- Press **A** to activate a system, select ships and cargo, then press **M** to move. **C** cancels an activation while cancellation is available.
- Use **S** for strategy cards, **P** for production and **G** for eligible faction agents. Follow the forms for payments, targets and optional effects.
- During combat, **R** rolls, **S** sustains and **D** assigns a destruction or declines the current optional choice. **K** opens eligible combat cards and Crown of Thalnos rerolls.
- After activation, **V** opens eligible action cards and **O** uses Dominus Orb when available. Relic actions appear in the component-action form.
- Forms support mouse selection and keyboard navigation. **Enter** confirms, **Escape** goes back and **D** declines where offered.
- **F5** saves and **F9** loads. Finish the current tactical or strategic action before saving. Saves include hidden game information and require the same map.

## Headless matches

The simulator drives the same rules and baseline opponents as the viewer. Each line of output is a JSON match report with the seed, rounds, steps, winner, points and elapsed milliseconds.

```powershell
cargo run --release --locked --manifest-path rust/Cargo.toml --bin simulate -- --map=maps/four_player.json --factions=keleresm,saar,nekro,titans --seeds=7,23,42
```

Use `--help` for limits and asset paths. A stalled match exits with a round and step diagnostic. Timing measures match execution after setup, excluding compilation and asset loading.

The viewer loads `data/ai_neural_policy.json` when present. Use `--policy=PATH` to select another compatible file. The simulator uses the baseline by default and accepts the same option. The version-one network influences draft, production, fleet and technology decisions for Sol, Jol-Nar and Letnev. Faction tendencies are also read from `data/ai_faction_profiles.json` when available. The existing Python training scripts can still produce compatible files. Their training environment and planner differ from the Rust opponent, so their validation scores do not establish Rust playing strength.

To train against the Rust opponents, choose a new output file.

```powershell
cargo run --release --locked --manifest-path rust/Cargo.toml --bin train -- --faction=sol --output=reports/rust-sol-policy.json
```

The trainer rotates the target faction through seats, evaluates candidates on paired seeds and checks the winner against the initial policy on separate validation seeds. The output records whether validation improved. It never overwrites an existing file or installs the candidate automatically. Rust applies a trained candidate only to its target faction. Use `--help` for population, generation, seed and initial-policy options.

## Architecture and technical debt

- `tactical`, `relocation`, `combat`, `fire` and `production` hold tactical state and rules.
- `game` owns the lifecycle and shared state. Its `strategy` and `components` modules resolve card offers and component actions atomically.
- `agenda`, `leaders`, `promissory`, `relics`, `technology`, `exploration` and `objectives` implement their respective effects. `resolution` provides the shared queue for decisions.
- `bot` submits the same validated commands as the viewer. Its economy module searches bounded purchases, its fleet module proposes multi-ship expeditions and its style module ranks research using faction preferences. `simulation` drives complete headless games. `neural` reads the existing preference-network format.
- `catalog` reads the local component data. `save` handles versioned Rust snapshots and migrations. `viewer` and its forms own presentation and input.

The former central controller contained strategy and component resolution alongside lifecycle code. Those sections now have separate modules. Some effect dispatch and viewer prompts still require coordinated changes across modules. Bot planning uses bounded heuristics and remains simpler than the Python planner. Python saves and Rust saves are separate formats.

Thunder's Edge and Twilight's Fall are outside the current ruleset. Adding an expansion requires its own data, timing, state, interface and save-migration tests. The Fracture, breakthroughs, expedition and Galactic Events need dedicated support for Thunder's Edge.

## Verification

```powershell
cargo test --locked --manifest-path rust/Cargo.toml --features viewer
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --game-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --relic-smoke-test
```

GUI smoke tests open the window, capture a frame in `previews/` and exit. The test suite also checks rules, save round trips and complete computer games with different faction combinations. Use equivalent scenarios and account for different opponent policies before comparing Python and Rust performance.
