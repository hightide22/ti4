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

For the setup screen, use `-- --setup`. Press **3** or **4** to choose the player count, **Tab** to select a seat, and **Space** to assign the highlighted faction. **H** switches between hotseat and computer opponents, **Y** makes the selected seat human, and **Enter** starts the game. Council Keleres must choose an unplayed Mentak, Xxcha, or Argent home system.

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
- Before rolling Anti-Fighter Barrage, press **K** to play Waylay. The opposing player assigns its hits to any ship.
- At the start of the retreat step, the defender can play Rout with **K**. If the attacker has a legal destination, they must select one before combat continues.
- During agenda voting, Distinguished Councilor offers five additional votes after its owner's vote. After the speaker's voting window, Bribery lets voters spend trade goods for additional votes. Resolve any Sabotage opportunities before the agenda is tallied.
- When a captured planet contained enemy structures, Infiltrate offers matching structures from your reinforcements. Resolve Sabotage before placing them.
- Newly controlled planets enter play exhausted. After losing a planet, its former controller can play Reparations to exhaust an opposing planet and ready one of their own.
- After ground forces are committed to a planet, resolve Parley and Ghost Squad before landing. Parley prevents another landing on that planet during the tactical action.
- At the start of a space combat round, Skilled Retreat lets you choose an adjacent system with **Up/Down** and confirm with **Enter**. The combat ends in a draw.
- After ground combat rolls, press **K** to play Fire Team. Select dice with **Up/Down** and **Space**, then press **Enter** to reroll them before assigning hits.
- After winning a space combat, press **K** to play Salvage. The opponent's commodities become trade goods for the winner.
- After space combat, the bombardment form assigns each ship to a planet. Use **Up/Down** to select a ship, **Left/Right** to change its target, and **Space** to toggle it. **Enter** confirms and **D** declines. Planetary Shield and War Suns are accounted for. Plasma Scoring is assigned automatically to the first eligible roll.
- During production press **P** to open the order form. Select units and payment, then press **Enter** to produce. **Escape** closes the form.
- Tactical movement rolls for each gravity rift a ship exits or passes through. Transported units follow their ship, and units scheduled for pickup after a failed roll remain at their original location. Resolve excess cargo after movement before continuing.
- Hacan can press **H** during tactical production to use Harrugh Gefhara after unlocking the hero. The Warfare secondary form also offers this option. Successful use makes the units free and purges the hero.
- If War Machine is in hand, press **W** in tactical production to apply it. At the start of an invasion, players may play Blitz, Bunker or Disable when eligible.
- At the start of a new game, resolve Argent and Winnu starting technology choices before the Council Keleres chooses up to two non-faction technologies owned by other players. Select a technology and press **Enter** to keep it.
- Each player chooses one of two secret objectives. The other objective returns to the shuffled deck. Select a name to read its requirement and press **Enter** to keep it.
- When drawing a secret objective above the three-objective limit, choose an unscored objective to return to the deck before play continues.
- Action cards are drawn before applying the hand limit. Choose cards to discard when the limit is exceeded. Executive Sanctions changes the limit to three while its law is in play. The Yssaril ignore hand limits and draw an extra card followed by a mandatory discard.
- Political Stability can retain all of a player's strategy cards during the status phase. The next draft skips that player, and the retained cards become available again for the action phase. Other players may play Sabotage.
- Unchosen strategy cards accumulate one trade good per strategy phase. Choosing a card collects its accumulated goods. At the start of the strategy phase, Manipulate Investments can place five goods on at least three strategy cards.
- When an agenda is revealed, Diplomatic Pressure lets a player request a promissory note from another player. The requested player chooses the note. Sabotage can cancel the request. All base-game copies of Veto are available.
- Yssaril Stall Tactics discards an action card to take a component action. You may also deploy a mech on a controlled planet.
- Naaz-Rokha Fabrication exchanges one fragment for a command token or two matching fragments for a relic. Choose the command pool when exchanging one fragment.
- Arborec Mitosis places an infantry at the start of the status phase. You may deploy a mech instead. Arborec ground units contribute production, and infantry requires ground production.
- After another player activates a system containing an Arborec production unit, Dirzuga Rophal offers one paid unit there. The unlocked Ultrasonic Emitter offers paid production in each system containing Arborec ground forces. Ground forces can be assigned to different controlled planets or to space with sufficient capacity. These abilities do not use a unit's PRODUCTION ability.
- Fleet limits apply when movement ends and after command-pool changes. Choose which excess ships to return to reinforcements. Letnev Armada adds two to the fleet limit.
- During space combat, press **U** to spend two trade goods on Letnev Munitions Reserves. Roll normally, then select any dice to reroll.
- Winnu Blood Ties removes the custodians token without spending influence.
- Press **G** during the action phase to exhaust Hacan's agent. Gain two commodities or replenish another player's commodities. The agent readies during the status phase.
- On the Xxcha player's turn, press **G** to use Ggrocuto Rinn as a component action. Select an exhausted planet to ready it. If it is adjacent to a controlled planet, an infantry can also be returned to reinforcements.
- After Xxcha scores three objectives, Political Data Nexus combines each planet's resources and influence when paying costs or casting votes. Production capacity and printed planet values remain unchanged.
- Hacan's commander can spend trade goods for agenda votes after unlocking. Xxcha's commander adds one vote per exhausted planet and prevents effects from blocking its vote.
- Untraded commodities remain on the command sheet across rounds.
- Yin Indoctrination offers a participating enemy infantry at the start of ground combat. Choose an infantry for two influence or a mech for three, then select payment and press **Enter**. Press **D** to decline.
- Focused Research spends four trade goods to research a technology. Divert Funding returns an owned generic non-unit technology and researches a different technology. Select specialty planets and AI Development Algorithm as needed. Impersonation spends three influence to draw a secret objective.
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
- A holder of Keleres Rider may predict an agenda outcome after reveal. The holder cannot vote on that agenda and receives one action card and two trade goods if correct. The note then returns to the Council player.
- At agenda reveal, action riders and Sanction offer predictions in speaker order. Choose a card and an outcome or pass. Riders prohibit voting, while Sanction permits it. Correct predictions resolve their rewards after the agenda result.
- The owner of Committee Formation may discard the law to elect a player before voting on an eligible agenda.
- Press **I** between actions to view secret objectives revealed by Search Warrant. Press **Escape** to close the view.
- Sardakk's agent can be exhausted at the end of a tactical action to let the active player place two infantry on a controlled planet in the active system.
- Press **G** during the action phase to use the supported Arborec, Hacan, Xxcha or Nekro agent. Nekro offers a player the choice to discard an action card or spend a command token for two trade goods.
- The Federation Hero becomes available under component actions after Sol scores three objectives. Using it removes Sol's command tokens from the board and purges the hero.
- Saar's Captain of the First Fleet can target a system adjacent to a Saar space dock and destroy other players' infantry and fighters there.
- The Nomad's Sole Survivor allows the flagship and its transported units to leave activated systems for the current round. The hero is purged during status.
- The L1Z1X Helmsman and Argent Helix Protocol support direct fleet relocation, including transport from activated systems and gravity-rift rolls. Select a destination, add each ship and its passengers, then resolve the movement. Excess cargo is removed through a separate choice.
- Titans' Ul the Progenitor readies and permanently attaches to Elysium, increasing both planet values by 3. Its Space Cannon 5 (x3) follows control of the planet and participates in offense and defense.
- Letnev's Void Revenant removes fleet limits for the current round. Normal limits resume when the hero is purged during status.
- Yssaril's Guild of Spies lets each other player show a card. The hero then takes each shown card or makes that player discard up to three random cards.
- Nekro's Polymorphic Algorithm destroys opposing units on a specialty planet in a system containing Nekro units, then grants trade goods and a matching technology.
- Jol-Nar's Genetic Memory replaces any number of non-unit-upgrade technologies with unowned technologies of the same color. Select all replacements before confirming.
- Empyrean's One with the Void places frontier tokens in empty systems and explores the tokens in systems containing Empyrean ships.
- Yin may select a ship and an opposing target for Devotion after a space combat round. Click both ships and press **Enter**, or press **D** to decline.
- After a unit is destroyed in combat, Yin's Brother Milor may place two fighters in space or two infantry on the battle planet. Press **Enter** to exhaust the agent or **D** to decline.
- Mentak's S'ula Mentarion unlocks with four cruisers on the board. After a space victory, the winner may demand a promissory note and the opponent chooses which note to give.
- E-Res Siphons grants trade goods when another player activates a system containing your ships. Neuroglaive removes a token from the activating player's fleet pool and checks fleet limits before movement.
- Dacxive Animators offers an infantry after a ground victory. Non-Euclidean Shielding cancels two hits per sustain, and Duranium Armor repairs an eligible damaged combatant after each round. Use **Up/Down** and **Enter** to choose the repair.
- Magen Defense Grid places an infantry with each structure in an activated system. At the start of ground combat, choose the opposing unit that receives the opening hit and resolve sustain if available.
- X-89 Bacterial Weapon ΩΩ doubles bombardment and ground combat hits and exhausts each bombarded planet, including on a miss. L1Z1X Harrow applies the same bombardment effect.
- Assault Cannon resolves at the start of space combat when its owner has at least three non-fighter ships. The opponent selects a non-fighter to destroy. Sustain Damage cannot prevent this destruction.
- Valkyrie Particle Weave adds a ground combat hit when the opponent produces a hit. Pre-Fab Arcologies readies a planet after exploration. Scanlink Drone Network offers exploration of a planet containing your units when you activate its system, before movement.
- Bio-Stims can ready a specialty planet or another exhausted technology at the end of your turn. Press **J** between effects to exhaust a specialty planet with Psychoarchaeology for a trade good.
- Mirror Computing doubles the resource and influence value of trade goods. L4 Disruptors prevents enemy Space Cannon Defense during an invasion.
- Self-Assembly Routines can place a mech after using PRODUCTION and rewards mech destruction in combat and unit-ability fire. Yin Spinner Ω places up to two infantry after production.
- At the start of an eligible ground combat, press **S** to place an infantry with Sol's commander or **D** to decline.

The old unrestricted tactical viewer is available with `--sandbox`.

## Implemented systems

Assassinate Representative lets its owner prevent one player from voting on the current agenda. The selected player may still play riders and use other eligible abilities.

Hack Election moves its owner's vote to the end of the current agenda's voting order.

Nav Suite ignores anomaly effects during the active player's movement, including gravity-rift rolls and movement bonuses. It does not affect retreats.

Lost Star Chart connects alpha and beta wormhole systems for all players until the tactical action ends, including when Enforced Travel Ban is in play.

Summit can be played at the start of the strategy phase before strategy cards are chosen. Its owner allocates up to two available command tokens.

Insider Information lets its owner inspect the next three agenda cards after an agenda is revealed. The deck remains in its original order.

Veto replaces the revealed agenda. Quash, Veto and Political Secret are offered in speaker order, and played Political Secrets return to their owners when the agenda is replaced.

The Empyrean agent Acamar may grant a command token after ships enter a system without planets. The receiving player chooses its pool.

Wormhole Research offers eligible players a technology before removing ships in alpha and beta wormhole systems. Its against outcome lets each opposing voter choose a command token to return.

Imperial Arbiter can be discarded after the strategy draft to exchange strategy cards. The action initiative is recalculated before start-of-turn effects are queued.

Minister of War offers an additional action when ending a turn after an action. Choose one of your command tokens on the board to remove it and discard the law.

Minister of Industry offers paid production in a system after its owner places a space dock. Production capacity and Sarween Tools apply.

Baseline bots can use Imperial Arbiter to improve their initiative and attempt a legal paid unit when Minister of Industry triggers.

I.I.H.Q. Modernization makes its owner neighbors with players with units or controlled planets in or adjacent to Mecatol Rex.

The technology grants the off-map Custodia Vigilia planet card. It can be spent for resources or influence and used for voting. While its owner controls Mecatol Rex, the system gains production and space cannon. Its legendary ability can grant command tokens after another player scores the Imperial Mecatol point.

Landing ground forces on a planet with Keleres mechs requires a separate influence payment for each mech. Payments are validated together before the landing is committed.

Activating a system containing an opposing Keleres flagship requires 2 influence. The activation form and bots use the same payment validation.

Agency Supply Network can resolve a different unit's production after a production step. The shared resolution validates the selected unit, its capacity and ground placement, and prevents a second use in the same action.

Transactions can exchange relic fragments alongside trade goods, commodities and promissory notes. Select fragments in the trade form before confirming the offer.

Combat applies Sardakk Norr's Unrelenting and Jol-Nar's Fragile modifiers. It also handles the combat effects of the Sardakk, Jol-Nar, Mentak, Letnev and Naaz-Rokha flagships in their applicable systems.

The Rust core includes draft and initiative, strategy cards and secondaries, tactical movement and transport, basic space and ground combat, production, technology research and upgrades, planet exploration, fragments and relic draws, public and several secret objectives, status allocation, basic transactions, agenda voting and local saves. The computer opponents use the same game commands and can advance through rounds. The viewer retains the existing asset identifiers and uses a GPU-rendered window.

Rules still requiring work include most agents and heroes, several commanders and faction abilities, action cards with interrupt timing, technology and relic effects, event-based secret objectives, and transaction reactions. Council Keleres setup, Council Patronage and Keleres Rider are supported, with other Council abilities still pending. Bombardment can target eligible enemy and uncontrolled planets, including planets without ground forces. The agenda deck contains a supported subset of the base game and Prophecy of Kings, including Committee Formation, Ixthian Artifact, Colonial Redistribution and Classified Document Leaks. Agenda transactions are available during voting, with one transaction per player pair per agenda. The computer opponents use a simple expansion and scoring policy and do not yet match the Python planner. These limitations affect game outcomes.

Implemented leader effects include the agents of Arborec, Hacan, Xxcha, Nekro, Sardakk and Naaz-Rokha, Xxcha's Codex III hero, the commanders of Hacan, Xxcha, Winnu, L1Z1X, Muaat, Titans, Sol and Nekro, and Alliance access to supported commanders. Recent faction abilities include Mentak Ambush, L1Z1X Harrow, Yin Devotion, Naalu Foresight, Xxcha Quash, Winnu Reclamation, and Nekro's technology gains. Search Warrant and Research Grant Reallocation are supported. The action deck includes Signal Jamming. The catalogs deliberately exclude unsupported cards from draws.

The Prophecy of Kings setup excludes the base-game agendas listed in the expansion rulebook. Representative Government uses its expansion version. Older saves containing removed agendas remain readable.

Agenda timing and voting follow the [Fantasy Flight Games rules reference](https://images-cdn.fantasyflightgames.com/filer_public/e3/ae/e3ae7182-66db-4d58-ad20-83a6b87dec25/ti4_living_rules_reference_v1_3_web.pdf). Card text is loaded from the local component data.

## Architecture and expansion work

`game.rs` owns the game lifecycle, decks and scoring. `turns.rs` schedules turns. `tactical.rs`, `combat.rs`, `fire.rs`, `production.rs`, `technology.rs`, `exploration.rs`, `objectives.rs`, `secrets.rs`, `agenda.rs`, `leaders.rs`, `resolution.rs` and `transactions.rs` implement rules without a window. `bot.rs` submits commands to the same controllers as the UI. `save.rs` stores a versioned snapshot and checks the map on load. The viewer and its forms live under `src/bin/`.

### Technical debt and the migration design

The Rust port separates board state, rule validation and rendering. The shared resolution queue handles decisions from agendas, leaders and other effects. Older saves with agenda-owned decisions are migrated on load. Movement, payment, production and combat choices go through core methods shared by the viewer and bots. Complex commands often validate changes on a cloned state before committing them. This keeps rejected choices from partially changing the game. Saves contain the game state and random state, and loading checks the map identity.

Some shortcuts remain. Supported cards are explicitly filtered in `game.rs` and `agenda.rs`, so a playable deck is smaller than the physical deck. Timing windows are distributed across the relevant controllers and the viewer. Resolution handling still shares a large dispatcher across effects, and some timing windows remain specific to individual controllers. The viewer also contains feature-specific prompts and smoke-test setup. Adding a new effect can therefore require edits in several places. These are maintenance costs to remove as the rules coverage grows.

For the next expansion, add catalog entries and rules with their timing, eligibility, choices and save defaults together. Keep choices in the core so humans and bots use the same validation. Consolidating the pending-choice queue and timing dispatch outside the agenda controller would reduce cross-module changes. New phases and map mechanics also need explicit turn and movement support. Thunder's Edge is not implemented and will require its own rules for breakthroughs, the expedition, the Fracture and Galactic Events. Twilight's Fall would need separate setup and turn rules.

### Remaining parity work

Coup d'Etat interrupts a strategic action before its card is exhausted. Sabotage restores the normal action, and an uncanceled Coup ends the turn without passing the player.
Reflective Shielding produces two hits after the player's ship sustains damage. Direct Hit immunity does not prevent the sustain reaction.
Scramble Frequency can reroll a Space Cannon or Bombardment roll before hits are assigned, or one player's Anti-Fighter Barrage roll.
Reverse Engineer can recover a discarded component action, including one discarded as a cost. It can be canceled by Sabotage.
Reveal Prototype checks participating unit types, prerequisites and the four-resource cost. Technology is selected after cancellation opportunities, and Propagation replaces research for the Nekro Virus.

1. Add missing leader and faction abilities, including the Council Keleres abilities. Verify unlocks, Alliance access and timing windows.
2. Complete interrupt cards, agenda effects, riders and agenda transactions. Replace catalog exclusions as each effect becomes playable.
3. Finish technology, relic, exploration and objective edge cases. Compare representative complete games against the rules reference and Python behavior.
4. Expand bot decisions for the completed rules and verify full games across faction combinations. Measure equivalent scenarios before making speed comparisons.
5. Add expansion-specific state, UI and save compatibility tests before enabling the next expansion.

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
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --summit-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --insider-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --veto-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --acamar-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --wormhole-research-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --arbiter-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --minister-war-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --minister-industry-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --keleres-landing-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --invasion-card-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --counterstroke-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --decoy-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --disgrace-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --legal-text-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --invasion-reaction-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --deadly-plot-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --coup-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --reflective-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --scramble-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --reverse-engineer-smoke-test
cargo run --locked --manifest-path rust/Cargo.toml --features viewer --bin ti4-viewer -- --prototype-smoke-test
```

The smoke tests open the window, capture a frame in `previews/`, and exit. The tests also cover multi-round computer play, payment validation and save round trips. Performance comparisons with Python require equivalent scenarios and measurements.
