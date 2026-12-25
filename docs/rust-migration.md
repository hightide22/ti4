# Rust game

The Rust window runs a local game using the existing map and downloaded component assets. The Python application remains available as the reference implementation. The Rust version is playable through its current rules, but it does not yet have full rules parity.

## Run on Windows

From the repository root, with Rust and a matching C++ linker installed:

```powershell
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer
```

The default is local hotseat play on `maps/three_player.json`. To play against the baseline computer opponents, choose a seat from 1 to 3:

```powershell
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --human=1
```

For the setup screen, use `-- --setup`. Press **3** or **4** to choose the player count, **Tab** to select a seat, and **Space** to assign the highlighted faction. **H** switches between hotseat and computer opponents, **Y** makes the selected seat human, and **Enter** starts the game. Council Keleres setup is still pending.

Pass a map path before the options to use another starting map. The viewer reads assets from `assets/source/asyncti4/src/main/resources`. If those assets are absent, install the Python requirements and run `scripts/fetch_assets.py` as described in the main README.

## Controls

- Click a system to select it. Drag with the right or middle mouse button to pan, use the wheel to zoom, and press **F** to fit the board.
- Follow the draft and strategy forms. Click a row or use **Up**, **Down** and **Space** to select it. **Enter** confirms forms and **D** declines an optional secondary or status choice.
- Press **A** on a selected system to activate it. Select a ship and its cargo, then press **M** to move. **C** cancels the activation before combat resolution begins. Follow the prompts for combat and landing. **R** rolls combat dice, **S** sustains damage, and **D** destroys a selected unit when assigning hits.
- Immediately after activation, press **V** to play supported cards such as Flank Speed, Solar Flare, In the Silence of Space, Rally and Harness Energy. Select a ship origin with **Left/Right** for In the Silence of Space. Playing a card commits the activation.
- Upgrade replaces a cruiser in the active system with a dreadnought from reinforcements. Select the cruiser with **Left/Right** in the activation card form.
- After movement, Space Cannon windows let each player roll with **R** or decline with **D**. Click a target and use **S** or **D** to assign each hit. Anti-Fighter Barrage resolves before the first space combat round. Space Cannon Defense resolves after landing.
- Before each space combat roll, the defender can announce a retreat first. Press **T** to choose a destination, or **D** to decline. Retreats resolve after hits are assigned. Excess ships and cargo are selected automatically when limits require removal.
- During Space Cannon, press **K** to play Maneuvering Jets when eligible. During space combat, **K** opens eligible combat cards, including Intercept and Direct Hit. Press **D** to continue after a sustain reaction.
- At the start of a space combat round, Skilled Retreat lets you choose an adjacent system with **Up/Down** and confirm with **Enter**. The combat ends in a draw.
- After ground combat rolls, press **K** to play Fire Team. Select dice with **Up/Down** and **Space**, then press **Enter** to reroll them before assigning hits.
- After winning a space combat, press **K** to play Salvage. The opponent's commodities become trade goods for the winner.
- After space combat, the bombardment form assigns each ship to a planet. Use **Up/Down** to select a ship, **Left/Right** to change its target, and **Space** to toggle it. **Enter** confirms and **D** declines. Planetary Shield and War Suns are accounted for. Plasma Scoring is assigned automatically to the first eligible roll.
- During production press **P** to open the order form. Select units and payment, then press **Enter** to produce. **Escape** closes the form.
- If War Machine is in hand, press **W** in tactical production to apply it. At the start of an invasion, players may play Blitz, Bunker or Disable when eligible.
- At the start of a new game, each player chooses one of two secret objectives. The other objective returns to the shuffled deck. Select a name to read its requirement and press **Enter** to keep it.
- When drawing a secret objective above the three-objective limit, choose an unscored objective to return to the deck before play continues.
- Action cards are drawn before applying the hand limit. Choose cards to discard when the limit is exceeded. Executive Sanctions changes the limit to three while its law is in play. The Yssaril ignore hand limits and draw an extra card followed by a mandatory discard.
- Yssaril Stall Tactics discards an action card to take a component action. You may also deploy a mech on a controlled planet.
- Naaz-Rokha Fabrication exchanges one fragment for a command token or two matching fragments for a relic. Choose the command pool when exchanging one fragment.
- Arborec Mitosis places an infantry at the start of the status phase. You may deploy a mech instead. Arborec ground units contribute production, and infantry requires ground production.
- Fleet limits apply when movement ends and after command-pool changes. Choose which excess ships to return to reinforcements. Letnev Armada adds two to the fleet limit.
- During space combat, press **U** to spend two trade goods on Letnev Munitions Reserves. Roll normally, then select any dice to reroll.
- Winnu Blood Ties removes the custodians token without spending influence.
- Press **G** during the action phase to exhaust Hacan's agent. Gain two commodities or replenish another player's commodities. The agent readies during the status phase.
- Hacan's commander can spend trade goods for agenda votes after unlocking. Xxcha's commander adds one vote per exhausted planet and prevents effects from blocking its vote.
- Untraded commodities remain on the command sheet across rounds.
- Yin Indoctrination offers a participating enemy infantry at the start of ground combat. Choose an infantry for two influence or a mech for three, then select payment and press **Enter**. Press **D** to decline.
- Focused Research spends four trade goods to research a technology. Select any specialty planets and AI Development Algorithm as needed. Impersonation spends three influence to draw a secret objective.
- Scuttle returns one or two non-fighter ships for trade goods equal to their combined cost. Cargo is reassigned where capacity permits.
- Lucky Shot destroys an eligible ship in a system with a planet you control. Plague rolls for infantry on an opponent's planet. Spy takes a random action card from another player.
- Repeal Law removes an active law and its ongoing effects. One-time effects remain resolved.
- Fleet Regulations limits each fleet pool to four command tokens and enforces the limit during allocation.
- Political Censure awards its elected player one victory point and prevents them from playing action cards. Repealing it removes the point and restores card play.
- Archaeological Expedition reveals three cards from a matching exploration deck and keeps fragments. Exploration Probe explores a reachable frontier token. Seize Artifact takes a chosen fragment from a neighbor.
- Press **S** for a strategy action, **X** for supported component actions, **R** to exchange fragments, and **T** for a transaction. Confirm the agreed transaction with **Enter**.
- Plagiarize is available under component actions. Select a non-faction technology owned by a neighbor and pay 5 influence using ready planets or trade goods. The technology is gained without prerequisites.
- Component actions also support Frontline Deployment, Rise of a Messiah, Industrial Initiative, Mining Initiative, Economic Initiative, Forward Supply Base, Unexpected Action, Ghost Ship, and Cripple Defenses. Select any required target and press **Enter** to resolve the card.
- Further component cards include Ancient Burial Sites, Insubordination, Uprising, Unstable Planet, Tactical Bombardment, and Reactor Meltdown.
- Press **E** to end the turn or pass when eligible. Press **F5** between actions to save and **F9** to load. Loading replaces the current game. The local save is `saves/rust-game.json` and includes hidden decks and random state. Keep it private.
- When an action secret objective becomes eligible, use **Up/Down** to choose one, then **Enter** to score or **D** to decline. Supported events include the last pass and several combat victories.
- After the custodians token is removed, two agendas are resolved after each status phase. Select an outcome and ready planets to exhaust for votes. Press **Enter** to vote or **D** to abstain. The speaker breaks ties.

The old unrestricted tactical viewer is available with `--sandbox`.

## Implemented systems

Combat applies Sardakk Norr's Unrelenting and Jol-Nar's Fragile modifiers. It also handles the combat effects of the Sardakk, Jol-Nar, Mentak, Letnev and Naaz-Rokha flagships in their applicable systems.

The Rust core includes draft and initiative, strategy cards and secondaries, tactical movement and transport, basic space and ground combat, production, technology research and upgrades, planet exploration, fragments and relic draws, public and several secret objectives, status allocation, basic transactions, agenda voting and local saves. The computer opponents use the same game commands and can advance through rounds. The viewer retains the existing asset identifiers and uses a GPU-rendered window.

Rules still requiring work include many faction and leader abilities, most action-card effects, several technology and relic effects, remaining event-based secret objectives, and complete transaction reactions. Bombardment currently offers planets with defending ground forces. The agenda deck contains 23 supported cards from the base game and Prophecy of Kings. Recent additions include planet attachments, Shared Research, Regulated Conscription, and Executive Sanctions. Other agendas and their effects remain to be ported. Agenda-phase transactions and riders are not implemented. Thunder's Edge is still pending. The computer opponents use a simple expansion and scoring policy and do not yet match the Python planner. These limitations affect game outcomes.

The Prophecy of Kings setup excludes the base-game agendas listed in the expansion rulebook. Representative Government uses its expansion version. Older saves containing removed agendas remain readable.

Agenda timing and voting follow the [Fantasy Flight Games rules reference](https://images-cdn.fantasyflightgames.com/filer_public/e3/ae/e3ae7182-66db-4d58-ad20-83a6b87dec25/ti4_living_rules_reference_v1_3_web.pdf). Card text is loaded from the local component data.

## Architecture and expansion work

`game.rs` owns the game lifecycle, decks and scoring. `turns.rs` schedules turns. `tactical.rs`, `combat.rs`, `fire.rs`, `production.rs`, `technology.rs`, `exploration.rs`, `objectives.rs`, `secrets.rs`, `agenda.rs` and `transactions.rs` implement rules without a window. `bot.rs` submits commands to the same controllers as the UI. `save.rs` stores a versioned snapshot and checks the map on load. The viewer and its forms live under `src/bin/`.

For an expansion, add its catalog data and explicit rules to the relevant core modules, then add UI choices and bot decisions. New phases and persistent state also need save-version and regression tests. Thunder's Edge needs additional systems, including breakthroughs, the expedition, the Fracture and Galactic Events. Twilight's Fall needs its own setup and turn rules.

## Checks

```powershell
cargo test --locked --manifest-path rust/Cargo.toml --features viewer
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --game-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --setup-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --agenda-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --fire-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --bombard-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --retreat-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --activation-card-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --invasion-card-smoke-test
```

The smoke tests open the window, capture a frame in `previews/`, and exit. The tests also cover multi-round computer play, payment validation and save round trips. Performance comparisons with Python require equivalent scenarios and measurements.
