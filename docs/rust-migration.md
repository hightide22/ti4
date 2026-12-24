# Rust migration

## Current structure

The Python implementation remains the playable reference during migration.
`app.py` (4,281 lines at review time) combines the Arcade window, input,
presentation and orchestration of action controllers. `movement.py` (4,606
lines) combines movement, combat and production flows with snapshots and undo.
These are concrete boundaries to improve; file size alone does not prove a
performance problem. The separate panels, catalogs and AI modules already
provide useful boundaries and should be preserved conceptually.

## Target architecture

- **Core:** typed IDs, immutable component definitions, mutable game state,
  hex coordinates and explicit phase state machines. Commands validate against
  state and produce events. Keep random draws explicit and seeded for replay.
- **Rules:** tactical, strategic, combat, exploration, technology and faction
  modules operate on core state without a window or graphics dependency. Use
  explicit choices for human and AI decisions. Apply transactions atomically;
  undo restores state including random state and hidden decks.
- **Presentation:** GPU rendering and a separate UI layer consume read-only
  views. Cache tile textures and unit layouts; batch sprites. Keep camera,
  selection and animation state outside the rules. Target visual improvements
  through consistent typography, spacing, highlights and transitions.
- **AI:** use the same legal commands as human players. Keep planning and
  training outside the render loop. Preserve policy compatibility until a
  versioned replacement is validated.
- **Data:** retain existing map and asset identifiers; validate catalogs at
  load time. Keep downloaded art and training reports out of source control.

## Migration sequence

1. Load existing maps into the independent Rust core (initial implementation
   in `rust/`); validate coordinates and preserve system IDs.
2. Port catalogs, units, player state and deterministic turn phases. Compare
   outputs against the Python implementation with shared fixtures.
3. Port tactical movement, combat, production and undo, then strategy cards,
   faction abilities, objectives, exploration and other expansion rules.
4. Add a GPU window, camera, input and UI; compare interaction flows and run
   a GUI smoke test before switching the default launcher.
5. Port AI and benchmark identical seeded matches. Measure frame time, load
   time and decision latency before claiming a speed improvement.
6. Retire Python only after feature parity and verified save/replay behavior.

## Current Rust scope

The crate loads map geometry, terrain and starting fleets, and contains a basic
draft and turn scheduler. Tactical state supports activation, route validation,
cargo pickup, planetary landing, control and cancellation. Base combat rounds and hit assignment are
available in the viewer. The GPU viewer displays tile and unit art and exposes experimental
movement controls: select a system, choose a seat with 1–6, press A, select a
ship and optional cargo, then press M. C cancels; Enter finishes movement or
opens space combat. After space combat, L opens landing: select a planet and
ground forces, then press M. Ground combat uses the same controls as space
combat: R rolls, clicking a unit then S or D assigns a hit, and Enter applies
the result when combat ends. Enter again finishes the tactical action.

After space combat, P opens tactical production. Left/right click unit rows to
increase/decrease quantities, select planets for payment and a ground destination,
and use Up/Down for trade goods. Enter submits; Escape closes the order. Base
production validates capacity, plastic, fleet supply, payment and transport
capacity before placing units. The GUI smoke test also exercises a purchase
and cancellation using the loaded map.

This is still a development viewer. Most faction and technology modifiers,
combat abilities, bombardment, advanced production effects, strategy
resolution and AI are not yet integrated. The movement controls do not enforce
the turn scheduler or all game rules. Do not use the viewer as a complete game.

The research module loads base, Prophecy of Kings and supported Codex cards.
It validates color prerequisites, controlled specialty planets and AI
Development Algorithm, and updates unit profiles on upgrades. The viewer uses
owned Antimass Deflectors and Light/Wave Deflector for routing. Research is
currently a core API; the strategy-card UI and most individual technology
effects still need integration.

## Adding Thunder's Edge

Keep expansion component definitions separate from the rules that use them.
The existing catalog and research API can be extended with additional sources,
and unit upgrades can reuse the profile application path. New faction abilities,
breakthroughs, the expedition, the Fracture and Galactic Events require
explicit state and rule handlers. Twilight's Fall also requires its own
setup and turn rules. Add these incrementally with expansion-enabled and
base-game regression tests. The expansion is not implemented yet.
The Python launcher remains the playable version. With Rust installed, run
from the repository root:

```powershell
cargo run --manifest-path rust/Cargo.toml -- maps/three_player.json
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer
cargo test --locked --manifest-path rust/Cargo.toml --features viewer
```

The viewer requires the existing downloaded assets. Add `-- --smoke-test` to
the viewer command to capture a frame in `previews/` and exit. On Windows,
install the MSVC C++ build tools for the default Rust target, or configure a
matching GNU toolchain and linker. Keep `Cargo.lock` committed for reproducible
dependency versions.
