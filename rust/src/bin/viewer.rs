use macroquad::prelude::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::PathBuf,
};
use ti4_core::{
    board::Board,
    catalog::{load_players, load_tactical},
    combat::{Battle, Outcome},
    fire::FireWindow,
    game::{Decks, Game},
    hex::Hex,
    production::Order,
    tactical::{Abilities, Activation, Kind, Location, TacticalState},
};

#[path = "viewer/indoctrination.rs"]
mod indoctrination;
#[path = "viewer/play_ui.rs"]
mod play_ui;
#[path = "viewer/setup.rs"]
mod setup;

#[derive(serde::Deserialize)]
struct System {
    name: String,
    #[serde(rename = "imagePath")]
    image: String,
}

fn window_conf() -> Conf {
    Conf {
        window_title: "Twilight Imperium | Galaxy Viewer".into(),
        window_width: 1440,
        window_height: 900,
        high_dpi: true,
        ..Default::default()
    }
}

fn root() -> PathBuf {
    ti4_core::paths::project_root()
}

fn point(hex: Hex) -> Vec2 {
    let (x, y) = hex.world();
    vec2(x as f32, -y as f32)
}

enum LandingResolution {
    Cannon(FireWindow),
    Battle(Battle),
    Claimed,
}

fn prepare_combat(
    mut battle: Battle,
    game: Option<&mut Game>,
    state: &TacticalState,
    board: &Board,
) -> Battle {
    if let Some(game) = game {
        game.prepare_battle(state, board, &mut battle);
    }
    battle
}

fn resolve_landing(
    state: &mut TacticalState,
    activation: &Activation,
    planet: &str,
    seat: usize,
    game: Option<&mut Game>,
    board: &Board,
) -> Result<LandingResolution, &'static str> {
    if let Some(window) = FireWindow::defense(state, activation.target(), planet, seat) {
        return Ok(LandingResolution::Cannon(window));
    }
    if let Some(battle) = Battle::ground(state, activation.target(), planet, seat)? {
        return Ok(LandingResolution::Battle(prepare_combat(
            battle, game, state, board,
        )));
    }
    claim_planet(state, activation, planet, game)?;
    Ok(LandingResolution::Claimed)
}

fn claim_planet(
    state: &mut TacticalState,
    activation: &Activation,
    planet: &str,
    game: Option<&mut Game>,
) -> Result<(), &'static str> {
    match game {
        Some(game) => game.claim_planet(state, activation, planet),
        None => state.claim(activation, planet),
    }
}

fn sprite_code(kind: Kind) -> &'static str {
    match kind {
        Kind::Carrier => "cv",
        Kind::Cruiser => "ca",
        Kind::Destroyer => "dd",
        Kind::Dreadnought => "dn",
        Kind::Fighter => "ff",
        Kind::Flagship => "fs",
        Kind::WarSun => "ws",
        Kind::Infantry => "gf",
        Kind::Mech => "mf",
        Kind::Pds => "pd",
        Kind::SpaceDock => "sd",
    }
}

fn fit(board: &Board, width: f32, height: f32) -> (Vec2, f32) {
    let points: Vec<_> = board.tiles().map(|t| point(t.position)).collect();
    let min = points
        .iter()
        .fold(vec2(f32::INFINITY, f32::INFINITY), |a, &b| a.min(b));
    let max = points
        .iter()
        .fold(vec2(f32::NEG_INFINITY, f32::NEG_INFINITY), |a, &b| a.max(b));
    let span = max - min + vec2(2.4, 2.4);
    (
        (min + max) * 0.5,
        (width / span.x).min(height / span.y).max(8.0),
    )
}

#[macroquad::main(window_conf)]
async fn main() {
    let root = root();
    let args: Vec<_> = std::env::args().skip(1).collect();
    let smoke = args.iter().any(|a| a == "--smoke-test");
    let game_smoke = args.iter().any(|a| a == "--game-smoke-test");
    let bot_combat_smoke = args.iter().any(|a| a == "--bot-combat-smoke-test");
    let hacan_hero_smoke = args.iter().any(|a| a == "--hacan-hero-smoke-test");
    let sardakk_agent_smoke = args.iter().any(|a| a == "--sardakk-agent-smoke-test");
    let yssaril_hero_smoke = args.iter().any(|a| a == "--yssaril-hero-smoke-test");
    let sabotage_smoke = args.iter().any(|a| a == "--sabotage-smoke-test");
    let arborec_production_smoke = args.iter().any(|a| a == "--arborec-production-smoke-test");
    let relocation_hero_smoke = args.iter().any(|a| a == "--relocation-hero-smoke-test");
    let rift_smoke = args.iter().any(|a| a == "--rift-smoke-test");
    let titans_hero_smoke = args.iter().any(|a| a == "--titans-hero-smoke-test");
    let law_order_smoke = args.iter().any(|a| a == "--law-order-smoke-test");
    let keleres_commander_smoke = args.iter().any(|a| a == "--keleres-commander-smoke-test");
    let naalu_hero_smoke = args.iter().any(|a| a == "--naalu-hero-smoke-test");
    let rider_smoke = args.iter().any(|a| a == "--keleres-rider-smoke-test");
    let xxcha_hero_smoke = args.iter().any(|a| a == "--xxcha-hero-smoke-test");
    let committee_smoke = args.iter().any(|a| a == "--committee-smoke-test");
    let artifact_smoke = args.iter().any(|a| a == "--artifact-smoke-test");
    let redistribution_smoke = args.iter().any(|a| a == "--redistribution-smoke-test");
    let classified_smoke = args.iter().any(|a| a == "--classified-smoke-test");
    let action_rider_smoke = args.iter().any(|a| a == "--action-rider-smoke-test");
    let assassin_smoke = args.iter().any(|a| a == "--assassin-smoke-test");
    let agenda_trade_smoke = args.iter().any(|a| a == "--agenda-trade-smoke-test");
    let covert_smoke = args.iter().any(|a| a == "--covert-smoke-test");
    let crisis_smoke = args.iter().any(|a| a == "--crisis-smoke-test");
    let agenda_smoke = assassin_smoke
        || covert_smoke
        || crisis_smoke
        || agenda_trade_smoke
        || rider_smoke
        || xxcha_hero_smoke
        || committee_smoke
        || artifact_smoke
        || redistribution_smoke
        || classified_smoke
        || action_rider_smoke
        || args.iter().any(|a| a == "--agenda-smoke-test");
    let commander_vote_smoke = args.iter().any(|a| a == "--commander-vote-smoke-test");
    let zeal_smoke = args.iter().any(|a| a == "--zeal-smoke-test");
    let directive_smoke = args.iter().any(|a| a == "--directive-smoke-test");
    let arms_smoke = args.iter().any(|a| a == "--arms-reduction-smoke-test");
    let defense_smoke = args.iter().any(|a| a == "--defense-act-smoke-test");
    let checks_smoke = args.iter().any(|a| a == "--checks-balances-smoke-test");
    let revolution_smoke = args.iter().any(|a| a == "--revolution-smoke-test");
    let ambush_smoke = args.iter().any(|a| a == "--ambush-smoke-test");
    let harrow_smoke = args.iter().any(|a| a == "--harrow-smoke-test");
    let nekro_smoke = args.iter().any(|a| a == "--nekro-smoke-test");
    let quash_smoke = args.iter().any(|a| a == "--quash-smoke-test");
    let veto_smoke = args.iter().any(|a| a == "--veto-smoke-test");
    let foresight_smoke = args.iter().any(|a| a == "--foresight-smoke-test");
    let devotion_smoke = args.iter().any(|a| a == "--devotion-smoke-test");
    let sol_commander_smoke = args.iter().any(|a| a == "--sol-commander-smoke-test");
    let kuuasi_smoke = args.iter().any(|a| a == "--kuuasi-smoke-test");
    let yin_agent_smoke = args.iter().any(|a| a == "--yin-agent-smoke-test");
    let duranium_smoke = args.iter().any(|a| a == "--duranium-smoke-test");
    let magen_smoke = args.iter().any(|a| a == "--magen-smoke-test");
    let assault_smoke = args.iter().any(|a| a == "--assault-smoke-test");
    let scanlink_smoke = args.iter().any(|a| a == "--scanlink-smoke-test");
    let psycho_smoke = args.iter().any(|a| a == "--psycho-smoke-test");
    let production_tech_smoke = args.iter().any(|a| a == "--production-tech-smoke-test");
    let warrant_smoke = args.iter().any(|a| a == "--warrant-smoke-test");
    let grant_smoke = args.iter().any(|a| a == "--grant-smoke-test");
    let commander_reward_smoke = args.iter().any(|a| a == "--commander-reward-smoke-test");
    let commander_action_smoke = args.iter().any(|a| a == "--commander-action-smoke-test");
    let antivirus_smoke = args.iter().any(|a| a == "--antivirus-smoke-test");
    let reclamation_smoke = args.iter().any(|a| a == "--reclamation-smoke-test");
    let xxcha_agent_smoke = args.iter().any(|a| a == "--xxcha-agent-smoke-test");
    let nekro_agent_smoke = args.iter().any(|a| a == "--nekro-agent-smoke-test");
    let arborec_agent_smoke = args.iter().any(|a| a == "--arborec-agent-smoke-test");
    let naaz_agent_smoke = args.iter().any(|a| a == "--naaz-agent-smoke-test");
    let agent_smoke = naaz_agent_smoke
        || xxcha_agent_smoke
        || nekro_agent_smoke
        || arborec_agent_smoke
        || args.iter().any(|a| a == "--agent-smoke-test");
    let winnu_smoke = args.iter().any(|a| a == "--winnu-commander-smoke-test");
    let support_smoke = args.iter().any(|a| a == "--support-smoke-test");
    let agreement_smoke = args.iter().any(|a| a == "--agreement-smoke-test");
    let ceasefire_smoke = args.iter().any(|a| a == "--ceasefire-smoke-test");
    let political_smoke = args.iter().any(|a| a == "--political-secret-smoke-test");
    let convoys_smoke = args.iter().any(|a| a == "--convoys-smoke-test");
    let terraform_smoke = args.iter().any(|a| a == "--terraform-smoke-test");
    let trait_smoke = args.iter().any(|a| a == "--exploration-trait-smoke-test");
    let research_note_smoke = args.iter().any(|a| a == "--research-agreement-smoke-test");
    let cybernetic_smoke = args.iter().any(|a| a == "--cybernetic-smoke-test");
    let turn_note_smoke = args.iter().any(|a| a == "--turn-note-smoke-test");
    let peace_accords_smoke = args.iter().any(|a| a == "--peace-accords-smoke-test");
    let pillage_smoke = args.iter().any(|a| a == "--pillage-smoke-test");
    let mentak_agent_smoke = args.iter().any(|a| a == "--mentak-agent-smoke-test");
    let umbat_smoke = args.iter().any(|a| a == "--umbat-smoke-test");
    let fire_smoke = args.iter().any(|a| a == "--fire-smoke-test");
    let scramble_smoke = args.iter().any(|a| a == "--scramble-smoke-test");
    let waylay_smoke = args.iter().any(|a| a == "--waylay-smoke-test");
    let reflective_smoke = args.iter().any(|a| a == "--reflective-smoke-test");
    let rout_smoke = args.iter().any(|a| a == "--rout-smoke-test");
    let vote_card_smoke = args.iter().any(|a| a == "--vote-card-smoke-test");
    let infiltrate_smoke = args.iter().any(|a| a == "--infiltrate-smoke-test");
    let reparations_smoke = args.iter().any(|a| a == "--reparations-smoke-test");
    let counterstroke_smoke = args.iter().any(|a| a == "--counterstroke-smoke-test");
    let decoy_smoke = args.iter().any(|a| a == "--decoy-smoke-test");
    let disgrace_smoke = args.iter().any(|a| a == "--disgrace-smoke-test");
    let coup_smoke = args.iter().any(|a| a == "--coup-smoke-test");
    let reverse_smoke = args.iter().any(|a| a == "--reverse-engineer-smoke-test");
    let prototype_smoke = args.iter().any(|a| a == "--prototype-smoke-test");
    let legal_text_smoke = args.iter().any(|a| a == "--legal-text-smoke-test");
    let invasion_reaction_smoke = args.iter().any(|a| a == "--invasion-reaction-smoke-test");
    let deadly_plot_smoke = args.iter().any(|a| a == "--deadly-plot-smoke-test");
    let bombard_smoke = args.iter().any(|a| a == "--bombard-smoke-test");
    let retreat_smoke = args.iter().any(|a| a == "--retreat-smoke-test");
    let skilled_smoke = args.iter().any(|a| a == "--skilled-retreat-smoke-test");
    let secret_smoke = args.iter().any(|a| a == "--secret-smoke-test");
    let starting_secret_smoke = args.iter().any(|a| a == "--starting-secret-smoke-test");
    let starting_technology_smoke = args.iter().any(|a| a == "--starting-technology-smoke-test");
    let secret_discard_smoke = args.iter().any(|a| a == "--secret-discard-smoke-test");
    let action_discard_smoke = args.iter().any(|a| a == "--action-discard-smoke-test");
    let mitosis_smoke = args.iter().any(|a| a == "--mitosis-smoke-test");
    let fleet_smoke = args.iter().any(|a| a == "--fleet-smoke-test");
    let munitions_smoke = args.iter().any(|a| a == "--munitions-smoke-test");
    let blood_ties_smoke = args.iter().any(|a| a == "--blood-ties-smoke-test");
    let custodians_smoke = args.iter().any(|a| a == "--custodians-smoke-test");
    let keleres_landing_smoke = args.iter().any(|a| a == "--keleres-landing-smoke-test");
    let keleres_activation_smoke = args.iter().any(|a| a == "--keleres-activation-smoke-test");
    let agency_supply_smoke = args.iter().any(|a| a == "--agency-supply-smoke-test");
    let indoctrination_smoke = args.iter().any(|a| a == "--indoctrination-smoke-test");
    let research_card_smoke = args.iter().any(|a| a == "--research-card-smoke-test");
    let divert_funding_smoke = args.iter().any(|a| a == "--divert-funding-smoke-test");
    let scuttle_smoke = args.iter().any(|a| a == "--scuttle-smoke-test");
    let plague_smoke = args.iter().any(|a| a == "--plague-smoke-test");
    let repeal_smoke = args.iter().any(|a| a == "--repeal-smoke-test");
    let expedition_smoke = args.iter().any(|a| a == "--expedition-smoke-test");
    let censure_smoke = args.iter().any(|a| a == "--censure-smoke-test");
    let card_smoke = args.iter().any(|a| a == "--activation-card-smoke-test");
    let summit_smoke = args.iter().any(|a| a == "--summit-smoke-test");
    let stability_smoke = args.iter().any(|a| a == "--political-stability-smoke-test");
    let investments_smoke = args.iter().any(|a| a == "--investments-smoke-test");
    let pressure_smoke = args.iter().any(|a| a == "--diplomatic-pressure-smoke-test");
    let insider_smoke = args.iter().any(|a| a == "--insider-smoke-test");
    let acamar_smoke = args.iter().any(|a| a == "--acamar-smoke-test");
    let wormhole_research_smoke = args.iter().any(|a| a == "--wormhole-research-smoke-test");
    let arbiter_smoke = args.iter().any(|a| a == "--arbiter-smoke-test");
    let minister_war_smoke = args.iter().any(|a| a == "--minister-war-smoke-test");
    let minister_peace_smoke = args.iter().any(|a| a == "--minister-peace-smoke-test");
    let secret_fragment_smoke = args.iter().any(|a| a == "--secret-fragment-smoke-test");
    let master_plan_smoke = args.iter().any(|a| a == "--master-plan-smoke-test");
    let courageous_smoke = args.iter().any(|a| a == "--courageous-smoke-test");
    let experimental_smoke = args.iter().any(|a| a == "--experimental-smoke-test");
    let relic_smoke = args.iter().any(|a| a == "--relic-smoke-test");
    let minister_industry_smoke = args.iter().any(|a| a == "--minister-industry-smoke-test");
    let targeted_smoke = args.iter().any(|a| a == "--targeted-card-smoke-test");
    let stall_smoke = args.iter().any(|a| a == "--stall-smoke-test");
    let sol_hero_smoke = args.iter().any(|a| a == "--sol-hero-smoke-test");
    let saar_hero_smoke = args.iter().any(|a| a == "--saar-hero-smoke-test");
    let nomad_hero_smoke = args.iter().any(|a| a == "--nomad-hero-smoke-test");
    let letnev_hero_smoke = args.iter().any(|a| a == "--letnev-hero-smoke-test");
    let empyrean_hero_smoke = args.iter().any(|a| a == "--empyrean-hero-smoke-test");
    let jolnar_hero_smoke = args.iter().any(|a| a == "--jolnar-hero-smoke-test");
    let nekro_hero_smoke = args.iter().any(|a| a == "--nekro-hero-smoke-test");
    let harka_hero_smoke = args.iter().any(|a| a == "--harka-hero-smoke-test");
    let winnu_hero_smoke = args.iter().any(|a| a == "--winnu-hero-smoke-test");
    let fabrication_smoke = args.iter().any(|a| a == "--fabrication-smoke-test");
    let jamming_smoke = args.iter().any(|a| a == "--jamming-smoke-test");
    let component_smoke = harka_hero_smoke
        || winnu_hero_smoke
        || nekro_hero_smoke
        || jolnar_hero_smoke
        || empyrean_hero_smoke
        || letnev_hero_smoke
        || nomad_hero_smoke
        || saar_hero_smoke
        || sol_hero_smoke
        || targeted_smoke
        || stall_smoke
        || fabrication_smoke
        || jamming_smoke
        || args.iter().any(|a| a == "--component-card-smoke-test");
    let invasion_smoke = args.iter().any(|a| a == "--invasion-card-smoke-test");
    let resources = root.join("assets/source/asyncti4/src/main/resources");
    let setup_smoke = args.iter().any(|a| a == "--setup-smoke-test");
    let setup_result = if setup_smoke || args.iter().any(|a| a == "--setup") {
        match setup::choose(&root, &resources, setup_smoke).await {
            Some(result) => Some(result),
            None => return,
        }
    } else {
        None
    };
    let setup_human = setup_result.as_ref().and_then(|(_, human)| *human);
    let map = args
        .iter()
        .find(|a| !a.starts_with("--"))
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("maps/three_player.json"));
    let board = if let Some((board, _)) = setup_result {
        board
    } else {
        let board = Board::from_json(&fs::read_to_string(map).expect("Cannot read map"))
            .expect("Invalid map");
        if starting_technology_smoke {
            let factions = ti4_core::catalog::load_faction_setup(&resources).unwrap();
            let picks: Vec<_> = ["keleresm", "argent", "winnu"]
                .iter()
                .map(|alias| factions.iter().find(|f| f.alias == *alias).unwrap().clone())
                .collect();
            board.with_factions(&picks).unwrap()
        } else {
            board
        }
    };
    let mut tactical = load_tactical(&board, &resources).expect("Cannot load tactical catalog");
    let mut game = if args.iter().any(|a| a == "--sandbox")
        || fire_smoke
        || bombard_smoke
        || retreat_smoke
        || skilled_smoke
        || smoke
        || board.tiles().filter(|t| t.faction.is_some()).count() < 3
    {
        None
    } else {
        Some(
            Game::new(
                load_players(&board, &resources).expect("Cannot load players"),
                0,
                Decks::load(&resources).expect("Cannot load decks"),
                0x71_04_2026,
            )
            .expect("Cannot start game"),
        )
    };
    if game_smoke
        || waylay_smoke
        || rout_smoke
        || vote_card_smoke
        || infiltrate_smoke
        || reparations_smoke
        || counterstroke_smoke
        || decoy_smoke
        || disgrace_smoke
        || coup_smoke
        || reverse_smoke
        || prototype_smoke
        || reflective_smoke
        || scramble_smoke
        || legal_text_smoke
        || invasion_reaction_smoke
        || deadly_plot_smoke
        || hacan_hero_smoke
        || sardakk_agent_smoke
        || yssaril_hero_smoke
        || naalu_hero_smoke
        || keleres_commander_smoke
        || law_order_smoke
        || sabotage_smoke
        || arborec_production_smoke
        || relocation_hero_smoke
        || rift_smoke
        || titans_hero_smoke
        || checks_smoke
        || revolution_smoke
        || ambush_smoke
        || harrow_smoke
        || nekro_smoke
        || quash_smoke
        || veto_smoke
        || foresight_smoke
        || devotion_smoke
        || sol_commander_smoke
        || kuuasi_smoke
        || yin_agent_smoke
        || duranium_smoke
        || magen_smoke
        || assault_smoke
        || scanlink_smoke
        || psycho_smoke
        || production_tech_smoke
        || warrant_smoke
        || grant_smoke
        || commander_reward_smoke
        || commander_action_smoke
        || antivirus_smoke
        || reclamation_smoke
        || agenda_smoke
        || commander_vote_smoke
        || zeal_smoke
        || directive_smoke
        || arms_smoke
        || defense_smoke
        || agent_smoke
        || winnu_smoke
        || support_smoke
        || agreement_smoke
        || ceasefire_smoke
        || political_smoke
        || convoys_smoke
        || terraform_smoke
        || trait_smoke
        || research_note_smoke
        || cybernetic_smoke
        || turn_note_smoke
        || peace_accords_smoke
        || pillage_smoke
        || mentak_agent_smoke
        || umbat_smoke
        || secret_smoke
        || card_smoke
        || summit_smoke
        || stability_smoke
        || investments_smoke
        || pressure_smoke
        || insider_smoke
        || acamar_smoke
        || wormhole_research_smoke
        || arbiter_smoke
        || minister_war_smoke
        || minister_peace_smoke
        || secret_fragment_smoke
        || master_plan_smoke
        || courageous_smoke
        || experimental_smoke
        || relic_smoke
        || minister_industry_smoke
        || invasion_smoke
        || component_smoke
        || secret_discard_smoke
        || action_discard_smoke
        || mitosis_smoke
        || fleet_smoke
        || munitions_smoke
        || blood_ties_smoke
        || custodians_smoke
        || keleres_landing_smoke
        || keleres_activation_smoke
        || agency_supply_smoke
        || indoctrination_smoke
        || research_card_smoke
        || divert_funding_smoke
        || scuttle_smoke
        || plague_smoke
        || repeal_smoke
        || expedition_smoke
        || censure_smoke
    {
        if let Some(g) = game.as_mut() {
            while let Some((seat, cards)) = g.starting_secret_choice() {
                let alias = cards[0].alias.clone();
                g.choose_starting_secret(seat, &alias).unwrap();
            }
        }
    }
    let mut play = play_ui::PlayUi::default();
    let mut human = setup_human.or_else(|| {
        args.iter()
            .find_map(|a| a.strip_prefix("--human="))
            .and_then(|n| n.parse::<usize>().ok())
            .and_then(|n| n.checked_sub(1))
            .filter(|&n| game.as_ref().is_some_and(|g| n < g.players.len()))
    });
    play.human = human;
    let policy_path = args
        .iter()
        .find_map(|a| a.strip_prefix("--policy="))
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("data/ai_neural_policy.json"));
    let policy = if policy_path.exists() || args.iter().any(|a| a.starts_with("--policy=")) {
        match ti4_core::neural::NeuralPolicy::load(&policy_path) {
            Ok(policy) => Some(policy),
            Err(error) => {
                eprintln!("Neural policy unavailable: {error}");
                None
            }
        }
    } else {
        None
    };
    let mut bot = ti4_core::bot::Bot::with_policy(policy.clone());
    let mut sprites = BTreeMap::new();
    let homes = board.homes();
    for (seat, home) in homes.iter().enumerate() {
        let Some(color) = &home.unit_color else {
            continue;
        };
        for kind in [
            Kind::Carrier,
            Kind::Cruiser,
            Kind::Destroyer,
            Kind::Dreadnought,
            Kind::Fighter,
            Kind::Flagship,
            Kind::WarSun,
            Kind::Infantry,
            Kind::Mech,
            Kind::Pds,
            Kind::SpaceDock,
        ] {
            let path = resources
                .join("units")
                .join(format!("{color}_{}.png", sprite_code(kind)));
            if let Ok(texture) = load_texture(&path.to_string_lossy()).await {
                texture.set_filter(FilterMode::Linear);
                sprites.insert((seat, kind), texture);
            }
        }
    }
    let mut activation: Option<Activation> = None;
    let mut seat = 0usize;
    let mut notice = String::new();
    let mut save_feedback = String::new();
    let mut feedback_frames = 0u32;
    let mut chosen_ship: Option<u64> = None;
    let mut cargo: Vec<u64> = Vec::new();
    let mut battle: Option<Battle> = None;
    let mut bot_combat = false;
    let mut battle_choice: Option<(usize, u64)> = None;
    let mut ambush_selection = BTreeSet::new();
    let mut kuuasi_selection = BTreeSet::new();
    let mut kuuasi_returns = BTreeSet::new();
    let mut kuuasi_cursor = 0usize;
    let mut duranium_cursor = 0usize;
    let mut assault_cursor = 0usize;
    let mut magen_cursor = 0usize;
    let mut kuuasi_fleet = false;
    let mut harrow_picker = false;
    let mut harrow_selection = BTreeSet::new();
    let mut devotion_sacrifice: Option<u64> = None;
    let mut devotion_target_choice: Option<u64> = None;
    let mut combat_menu = false;
    let mut fire_team: Option<(usize, String)> = None;
    let mut fire_team_selected = BTreeSet::new();
    let mut fire_team_cursor = 0usize;
    let mut skilled_retreat: Option<(usize, String)> = None;
    let mut skilled_destination = 0usize;
    let mut space_ready = false;
    let mut landing = false;
    let mut landing_planet: Option<String> = None;
    let mut landing_units: Vec<u64> = Vec::new();
    let mut ground_battle: Option<String> = None;
    let mut cannon: Option<FireWindow> = None;
    let mut cannon_ground: Option<String> = None;
    let mut cannon_choice: Option<u64> = None;
    let mut defended_planets = std::collections::BTreeSet::new();
    let mut activation_locked = false;
    let mut ceasefire_prompt: Option<usize> = None;
    let mut bombard_form = false;
    let mut bombard_done = false;
    let mut bombardment_active = false;
    let mut bombard_choice = 0usize;
    let mut bombard_orders: BTreeMap<u64, String> = BTreeMap::new();
    let mut retreat_picker = false;
    let mut retreat_index = 0usize;
    let mut activation_cards_open = false;
    let mut activation_card_index = 0usize;
    let mut activation_origin_index = 0usize;
    let mut upgrade_index = 0usize;
    let mut war_machine_selected = false;
    let mut invasion_started = false;
    let mut invasion_done = false;
    let mut invasion_form = false;
    let mut invasion_offset = 0usize;
    let mut invasion_card_index = 0usize;
    let mut indoctrination = indoctrination::IndoctrinationUi::default();
    let mut production_open = false;
    let mut order = Order::default();
    let mut rng = 0x71_04_2026_u64;
    let mut systems = BTreeMap::new();
    for tile in board.tiles() {
        if systems.contains_key(&tile.id) {
            continue;
        }
        if !tile.hyperlanes.is_empty() {
            let texture = load_texture(
                &resources
                    .join("tiles")
                    .join(format!("{}_Hyperlane.png", tile.id))
                    .to_string_lossy(),
            )
            .await
            .ok();
            if let Some(ref texture) = texture {
                texture.set_filter(FilterMode::Linear);
            }
            systems.insert(tile.id.clone(), ("Hyperlane".into(), texture));
            continue;
        }
        let definition =
            fs::read_to_string(resources.join("systems").join(format!("{}.json", tile.id)))
                .ok()
                .and_then(|s| serde_json::from_str::<System>(&s).ok());
        if let Some(definition) = definition {
            let texture = load_texture(
                &resources
                    .join("tiles")
                    .join(&definition.image)
                    .to_string_lossy(),
            )
            .await
            .ok();
            if let Some(ref texture) = texture {
                texture.set_filter(FilterMode::Linear);
            }
            systems.insert(tile.id.clone(), (definition.name, texture));
        }
    }
    let mut selected: Option<Hex> = None;
    let (mut center, mut zoom) = fit(&board, 1000.0, 700.0);
    let mut last_size = vec2(0.0, 0.0);
    let mut manual = false;
    let mut drag: Option<Vec2> = None;
    let mut frames = 0;
    let mut action_secret_cursor = 0usize;
    if secret_smoke {
        let g = game.as_mut().expect("Secret smoke test needs a game");
        for card in [1, 2, 3, 4, 5, 6] {
            g.pick(card).unwrap();
        }
        for p in &mut g.players {
            p.secrets.push(ti4_core::game::Card {
                alias: "pe".into(),
                name: "Prove Endurance".into(),
                text: String::new(),
                points: 1,
                phase: "Action".into(),
                source: "pok".into(),
            });
        }
        loop {
            let seat = g.turns.active();
            if let Some(card) = g
                .turns
                .cards(seat)
                .unwrap()
                .iter()
                .copied()
                .find(|&c| !g.turns.used(seat, c))
            {
                g.turns.use_strategy(card, false).unwrap();
            }
            g.end_turn(&mut tactical).unwrap();
            if g.action_secret_window().is_some() {
                break;
            }
        }
    }
    loop {
        let save_path = root.join("saves/rust-game.json");
        if feedback_frames > 0 {
            feedback_frames -= 1;
        }
        if activation.is_none() && battle.is_none() && !bot.has_pending_attack() && game.is_some() {
            if is_key_pressed(KeyCode::F5) {
                save_feedback = if !play.is_idle() {
                    "Close the current form before saving".into()
                } else {
                    match ti4_core::save::write(
                        &save_path,
                        &board,
                        game.as_ref().unwrap(),
                        &tactical,
                    ) {
                        Ok(()) => "Game saved".into(),
                        Err(e) => format!("Save failed: {e}"),
                    }
                };
                feedback_frames = 240;
            }
            if is_key_pressed(KeyCode::F9) {
                match ti4_core::save::read(&save_path, &board) {
                    Ok((mut loaded_game, mut loaded_state)) => {
                        if let Err(e) = loaded_game.migrate_agendas(&resources) {
                            save_feedback = format!("Agenda migration failed: {e}");
                            feedback_frames = 240;
                            continue;
                        }
                        if let Err(e) = ti4_core::catalog::migrate_planet_metadata(
                            &mut loaded_state,
                            &board,
                            &resources,
                        ) {
                            save_feedback = format!("Planet migration failed: {e}");
                            feedback_frames = 240;
                            continue;
                        }
                        if let Err(e) = ti4_core::catalog::migrate_combat_profiles(
                            &mut loaded_state,
                            &board,
                            &resources,
                        ) {
                            save_feedback = format!("Combat profile migration failed: {e}");
                            feedback_frames = 240;
                            continue;
                        }
                        game = Some(loaded_game);
                        tactical = loaded_state;
                        play = play_ui::PlayUi::default();
                        play.human = human;
                        bot = ti4_core::bot::Bot::with_policy(policy.clone());
                        selected = None;
                        chosen_ship = None;
                        cargo.clear();
                        save_feedback = "Game loaded".into();
                    }
                    Err(e) => save_feedback = format!("Load failed: {e}"),
                }
                feedback_frames = 240;
            }
        }
        let size = vec2(screen_width(), screen_height());
        if let Some((owner, aliases)) = game.as_ref().and_then(|g| g.action_secret_window()) {
            let aliases = aliases.to_vec();
            let g = game.as_mut().unwrap();
            if human.is_some_and(|h| h != owner) {
                if g.score_action_secret(&mut tactical, &board, owner, &aliases[0])
                    .is_err()
                {
                    let _ = g.decline_action_secret();
                }
                action_secret_cursor = 0;
                next_frame().await;
                continue;
            }
            action_secret_cursor %= aliases.len();
            if is_key_pressed(KeyCode::Down) {
                action_secret_cursor = (action_secret_cursor + 1) % aliases.len();
            }
            if is_key_pressed(KeyCode::Up) {
                action_secret_cursor = (action_secret_cursor + aliases.len() - 1) % aliases.len();
            }
            if is_key_pressed(KeyCode::Enter) {
                match g.score_action_secret(
                    &mut tactical,
                    &board,
                    owner,
                    &aliases[action_secret_cursor],
                ) {
                    Ok(()) => {
                        action_secret_cursor = 0;
                        notice = "Secret objective scored".into();
                    }
                    Err(e) => notice = e.into(),
                }
            } else if is_key_pressed(KeyCode::D) {
                let _ = g.decline_action_secret();
                action_secret_cursor = 0;
            }
            clear_background(Color::from_rgba(8, 13, 23, 255));
            draw_text(
                &format!("PLAYER {} | SECRET OBJECTIVE", owner + 1),
                32.0,
                45.0,
                28.0,
                SKYBLUE,
            );
            for (i, alias) in aliases.iter().enumerate() {
                let name = g.players[owner]
                    .secrets
                    .iter()
                    .find(|c| &c.alias == alias)
                    .map(|c| c.name.as_str())
                    .unwrap_or(alias);
                draw_text(
                    &format!(
                        "{} {name}",
                        if i == action_secret_cursor { ">" } else { " " }
                    ),
                    32.0,
                    110.0 + i as f32 * 28.0,
                    20.0,
                    if i == action_secret_cursor {
                        GOLD
                    } else {
                        WHITE
                    },
                );
            }
            draw_text(
                "Up/Down: select | Enter: score | D: decline",
                32.0,
                size.y - 30.0,
                20.0,
                SKYBLUE,
            );
            if secret_smoke {
                frames += 1;
                if frames == 12 {
                    let directory = root.join("previews");
                    fs::create_dir_all(&directory).unwrap();
                    get_screen_data().export_png(
                        &directory
                            .join("rust-action-secret-smoke.png")
                            .to_string_lossy(),
                    );
                    std::process::exit(0);
                }
            }
            next_frame().await;
            continue;
        }
        if let Some(g) = game.as_mut() {
            match g.resume_agenda_secrets(&mut tactical, &board) {
                Ok(true) => {
                    next_frame().await;
                    continue;
                }
                Ok(false) => {}
                Err(e) => notice = e.into(),
            }
        }
        let panel = 280.0_f32.min(size.x * 0.32);
        let area = size.x - panel;
        if (!manual && size != last_size) || is_key_pressed(KeyCode::F) {
            (center, zoom) = fit(&board, area - 36.0, size.y - 80.0);
            manual = false;
        }
        last_size = size;
        let origin = vec2(area * 0.5, size.y * 0.5);
        let mouse: Vec2 = mouse_position().into();
        if let Some(g) = game.as_ref() {
            if activation.is_none() {
                seat = g.turns.active();
            }
        }
        let completed_landing = if bot.has_pending_attack() {
            None
        } else if let Some(g) = game.as_mut() {
            if let Some(landing) = g.take_custodians_landing() {
                Some(landing)
            } else {
                match g.resume_invasion_landing(&mut tactical) {
                    Ok(landing) => landing,
                    Err(e) => {
                        notice = e.into();
                        None
                    }
                }
            }
        } else {
            None
        };
        if let Some((owner, system, planet)) = completed_landing {
            if let Some(a) = activation.as_ref().filter(|a| a.target() == system) {
                defended_planets.insert(planet.clone());
                match resolve_landing(&mut tactical, a, &planet, owner, game.as_mut(), &board) {
                    Ok(LandingResolution::Cannon(window)) => {
                        cannon = Some(window);
                        cannon_ground = Some(planet);
                    }
                    Ok(LandingResolution::Battle(b)) => {
                        battle = Some(b);
                        ground_battle = Some(planet);
                    }
                    Ok(LandingResolution::Claimed) => {}
                    Err(e) => notice = e.into(),
                }
            } else {
                notice = "Custodians landing has no active system".into();
            }
        }
        if let (Some(g), Some(b)) = (game.as_mut(), battle.as_mut()) {
            g.collect_technological_singularity(&tactical, b);
            g.collect_yin_agent(&mut tactical, b);
            if let Some((owner, _, _, _)) = b.yin_agent().cloned() {
                if human.is_some_and(|h| h != owner) {
                    let count = g.yin_agent_capacity(&tactical, b);
                    let _ = g.resolve_yin_agent(&mut tactical, b, count);
                }
            }
            b.refresh_unit_profiles(&tactical);
            if let Some(side) = b.kuuasi_pending() {
                if human.is_some_and(|h| b.owner(side) != Some(h)) {
                    let options = g.kuuasi_options(&tactical, b);
                    let mut picks = Vec::new();
                    let mut escorts = 0;
                    let mut flagship = false;
                    for (i, (kind, _)) in options.iter().enumerate() {
                        if *kind == Kind::Flagship && !flagship {
                            picks.push(i);
                            flagship = true;
                        } else if *kind != Kind::Flagship && escorts < 2 {
                            picks.push(i);
                            escorts += 1;
                        }
                    }
                    let result =
                        g.kuuasi_fleet_choices(&tactical, b, &picks)
                            .and_then(|(ships, count)| {
                                g.resolve_kuuasi(&mut tactical, b, &picks, &ships[..count])
                            });
                    if result.is_err() {
                        let _ = g.resolve_kuuasi(&mut tactical, b, &[], &[]);
                    }
                }
            }
        }
        let combat_auto =
            if let (Some(g), Some(b), Some(h)) = (game.as_mut(), battle.as_mut(), human) {
                match ti4_core::bot::Bot::combat_step(g, &mut tactical, &board, b, h) {
                    Ok(acted) => acted,
                    Err(e) => {
                        notice = format!("Computer combat decision failed: {e}");
                        false
                    }
                }
            } else {
                false
            };
        let bot_acted = if let (Some(g), Some(h)) = (game.as_mut(), human) {
            match bot.step(g, &mut tactical, &board, h) {
                Ok(acted) => acted,
                Err(e) => {
                    notice = format!("Computer paused: {e}");
                    human = None;
                    play.human = None;
                    false
                }
            }
        } else {
            false
        };
        if battle.is_none() {
            if let Some(b) = bot.take_battle() {
                battle = Some(b);
                bot_combat = true;
                notice = "Computer tactical action: space combat".into();
            }
        }
        if bot_acted {
            play = play_ui::PlayUi::default();
            play.human = human;
        }
        if game.as_ref().is_some_and(|g| g.minister_peace_decided()) && activation.is_some() {
            let a = activation.take().unwrap();
            match game
                .as_mut()
                .unwrap()
                .resume_minister_peace(&mut tactical, a)
            {
                Ok(Some(mut a)) => {
                    let g = game.as_ref().unwrap();
                    if let Some((_, holder)) = g.ceasefire_window(&a) {
                        if human.is_some_and(|h| h != holder) {
                            activation_locked = g.play_ceasefire(&mut a, holder).is_ok();
                        } else {
                            ceasefire_prompt = Some(holder);
                        }
                    }
                    activation = Some(a);
                    notice = "Activation resumed".into();
                }
                Ok(None) => {
                    activation_locked = false;
                    notice = "Minister of Peace ended the turn".into();
                }
                Err(e) => notice = e.into(),
            }
        }
        let ceasefire_input = ceasefire_prompt.is_some();
        if let Some(holder) = ceasefire_prompt {
            if macroquad::prelude::is_key_pressed(KeyCode::Enter) {
                if let (Some(g), Some(a)) = (game.as_ref(), activation.as_mut()) {
                    match g.play_ceasefire(a, holder) {
                        Ok(()) => {
                            activation_locked = true;
                            notice = "Ceasefire played".into();
                        }
                        Err(e) => notice = e.into(),
                    }
                }
                ceasefire_prompt = None;
            } else if macroquad::prelude::is_key_pressed(KeyCode::D) {
                ceasefire_prompt = None;
            }
        }
        if play.is_idle()
            && activation.is_none()
            && battle.is_none()
            && game.is_some()
            && macroquad::prelude::is_key_pressed(KeyCode::I)
        {
            play.show_public_secrets();
        }
        let modal = ceasefire_input
            || bot_acted
            || combat_auto
            || cannon.is_some()
            || bombard_form
            || activation_cards_open
            || invasion_form
            || game.as_mut().is_some_and(|g| {
                play.update(
                    g,
                    &mut tactical,
                    &board,
                    activation.is_some() || battle.is_some(),
                )
            });
        // The game form owns input while visible.
        let is_key_pressed = |key| !modal && macroquad::prelude::is_key_pressed(key);
        let is_mouse_button_pressed =
            |key| !modal && macroquad::prelude::is_mouse_button_pressed(key);
        let is_mouse_button_down = |key| !modal && macroquad::prelude::is_mouse_button_down(key);
        let mouse_wheel = || {
            if modal {
                (0.0, 0.0)
            } else {
                macroquad::prelude::mouse_wheel()
            }
        };
        if mouse.x < area && !production_open && !landing && battle.is_none() {
            let wheel = mouse_wheel().1;
            if wheel != 0.0 {
                let before = center + (mouse - origin) / zoom;
                zoom = (zoom * 1.15_f32.powf(wheel)).clamp(8.0, 400.0);
                center = before - (mouse - origin) / zoom;
                manual = true;
            }
            if is_mouse_button_pressed(MouseButton::Right)
                || is_mouse_button_pressed(MouseButton::Middle)
            {
                drag = Some(mouse);
            }
        }
        if !is_mouse_button_down(MouseButton::Right) && !is_mouse_button_down(MouseButton::Middle) {
            drag = None;
        }
        if let Some(previous) = drag {
            center -= (mouse - previous) / zoom;
            drag = Some(mouse);
            manual = true;
        }
        let screen = |h: Hex| origin + (point(h) - center) * zoom;
        let hover = board
            .tiles()
            .filter(|t| t.hyperlanes.is_empty())
            .filter(|t| screen(t.position).distance(mouse) < zoom * 0.9)
            .min_by(|a, b| {
                screen(a.position)
                    .distance(mouse)
                    .total_cmp(&screen(b.position).distance(mouse))
            })
            .map(|t| t.position)
            .filter(|_| mouse.x < area);
        if is_mouse_button_pressed(MouseButton::Left)
            && mouse.x < area
            && activation.is_none()
            && battle.is_none()
        {
            selected = hover;
        }
        if is_key_pressed(KeyCode::Escape) && activation.is_none() {
            selected = None;
        }
        for (key, index) in [
            (KeyCode::Key1, 0),
            (KeyCode::Key2, 1),
            (KeyCode::Key3, 2),
            (KeyCode::Key4, 3),
            (KeyCode::Key5, 4),
            (KeyCode::Key6, 5),
            (KeyCode::Key7, 6),
            (KeyCode::Key8, 7),
        ] {
            if game.is_none()
                && is_key_pressed(key)
                && activation.is_none()
                && tactical.reserves.contains_key(&index)
            {
                seat = index;
            }
        }
        let activation_request = play.activation_request.take();
        if (is_key_pressed(KeyCode::A) || activation_request.is_some()) && activation.is_none() {
            if let Some(target) = activation_request.as_ref().map(|r| r.0).or(selected) {
                let needs_payment = activation_request.is_none()
                    && game
                        .as_ref()
                        .is_some_and(|g| g.activation_cost(&tactical, target) > 0);
                if needs_payment {
                    play.show_activation_payment(target);
                } else {
                    let result = if let Some(g) = game.as_mut() {
                        if let Some((_, payment)) = activation_request.as_ref() {
                            g.activate_with_payment(&mut tactical, &board, target, payment)
                        } else {
                            g.activate(&mut tactical, &board, target)
                        }
                    } else {
                        tactical.activate(&board, seat, target)
                    };
                    match result {
                        Ok(mut a) => {
                            activation_locked = false;
                            if let Some(g) = game.as_ref().filter(|g| {
                                !matches!(
                                    g.pending_resolution(),
                                    Some(
                                        ti4_core::resolution::ResolutionChoice::MinisterPeace { .. }
                                    )
                                )
                            }) {
                                if let Some((_, holder)) = g.ceasefire_window(&a) {
                                    if human.is_some_and(|h| h != holder) {
                                        if g.play_ceasefire(&mut a, holder).is_ok() {
                                            activation_locked = true;
                                            notice = "Ceasefire played".into();
                                        }
                                    } else {
                                        ceasefire_prompt = Some(holder);
                                    }
                                }
                            }
                            activation = Some(a);
                            if tactical.fleet_violation().is_some() {
                                play.show_fleet();
                                notice = "Return excess ships to reinforcements".into();
                            }
                            defended_planets.clear();
                            bombard_done = false;
                            bombardment_active = false;
                            bombard_form = false;
                            bombard_orders.clear();
                            invasion_started = false;
                            invasion_done = false;
                            invasion_form = false;
                            invasion_offset = 0;
                            space_ready = false;
                            if !activation_locked && tactical.fleet_violation().is_none() {
                                notice = "Activation started".into();
                            }
                        }
                        Err(e) => notice = e.into(),
                    }
                }
            }
        }
        if is_key_pressed(KeyCode::C) && activation.as_ref().is_some_and(|a| !a.can_cancel()) {
            notice = "Movement has already resolved".into();
        }
        if is_key_pressed(KeyCode::C)
            && battle.is_none()
            && !combat_menu
            && !activation_locked
            && activation.as_ref().is_none_or(|a| a.can_cancel())
        {
            if let Some(a) = activation.take() {
                a.cancel(&mut tactical);
                notice = "Activation cancelled".into();
            }
            chosen_ship = None;
            cargo.clear();
            landing = false;
            landing_planet = None;
            landing_units.clear();
            ground_battle = None;
            cannon = None;
            cannon_ground = None;
            cannon_choice = None;
            defended_planets.clear();
            production_open = false;
            order = Order::default();
            space_ready = false;
        }
        if is_key_pressed(KeyCode::O) {
            if let (Some(g), Some(a)) = (game.as_mut(), activation.as_mut()) {
                match g.use_dominus_orb(&mut tactical, a) {
                    Ok(()) => {
                        activation_locked = true;
                        notice = "Dominus Orb purged for this tactical action".into();
                    }
                    Err(e) => notice = e.into(),
                }
            }
        }
        if is_key_pressed(KeyCode::V) {
            if let (Some(g), Some(a)) = (game.as_ref(), activation.as_ref()) {
                if g.activation_cards(&tactical, a).is_empty() {
                    notice = "No cards available after activation".into();
                } else {
                    activation_cards_open = true;
                    activation_card_index = 0;
                    activation_origin_index = 0;
                }
            }
        }
        if activation_cards_open {
            if let (Some(g), Some(a)) = (game.as_mut(), activation.as_ref()) {
                let cards = g.activation_cards(&tactical, a);
                let origins = g.silence_origins(&tactical, seat);
                if macroquad::prelude::is_key_pressed(KeyCode::Escape) {
                    activation_cards_open = false;
                }
                if !cards.is_empty() {
                    if macroquad::prelude::is_key_pressed(KeyCode::Down) {
                        activation_card_index = (activation_card_index + 1) % cards.len();
                        activation_origin_index = 0;
                        upgrade_index = 0;
                    }
                    if macroquad::prelude::is_key_pressed(KeyCode::Up) {
                        activation_card_index =
                            (activation_card_index + cards.len() - 1) % cards.len();
                        activation_origin_index = 0;
                        upgrade_index = 0;
                    }
                    if !origins.is_empty() {
                        if macroquad::prelude::is_key_pressed(KeyCode::Right) {
                            activation_origin_index = (activation_origin_index + 1) % origins.len();
                        }
                        if macroquad::prelude::is_key_pressed(KeyCode::Left) {
                            activation_origin_index =
                                (activation_origin_index + origins.len() - 1) % origins.len();
                        }
                    }
                    let cruisers = g.upgrade_cruisers(&tactical, a);
                    if cards[activation_card_index]
                        .name
                        .eq_ignore_ascii_case("Upgrade")
                        && !cruisers.is_empty()
                    {
                        if is_key_pressed(KeyCode::Right) {
                            upgrade_index = (upgrade_index + 1) % cruisers.len();
                        }
                        if is_key_pressed(KeyCode::Left) {
                            upgrade_index = (upgrade_index + cruisers.len() - 1) % cruisers.len();
                        }
                    }
                    if macroquad::prelude::is_key_pressed(KeyCode::Enter) {
                        let card = &cards[activation_card_index];
                        let origin = if card.name.eq_ignore_ascii_case("In The Silence Of Space") {
                            origins.get(activation_origin_index).copied()
                        } else {
                            None
                        };
                        let result = if card.name.eq_ignore_ascii_case("Upgrade") {
                            cruisers
                                .get(upgrade_index)
                                .ok_or("Choose a cruiser")
                                .and_then(|id| {
                                    g.play_upgrade_card(&mut tactical, a, &card.alias, *id)
                                })
                        } else {
                            g.play_activation_card(&mut tactical, a, &card.alias, origin)
                        };
                        match result {
                            Ok(()) => {
                                activation_cards_open = false;
                                activation_locked = true;
                                notice = format!("Played {}", card.name);
                            }
                            Err(e) => notice = e.into(),
                        }
                    }
                }
            }
        }
        let was_space_ready = space_ready;
        if is_key_pressed(KeyCode::Enter)
            && battle.is_none()
            && !landing
            && !space_ready
            && !production_open
        {
            if let Some(a) = activation.as_mut() {
                if tactical.fleet_violation().is_some() {
                    play.show_fleet();
                    notice = "Return excess ships to reinforcements".into();
                } else if game
                    .as_mut()
                    .is_some_and(|g| g.check_movement_capacity(&tactical, seat))
                {
                    notice = "Remove excess units before continuing".into();
                } else if game
                    .as_mut()
                    .is_some_and(|g| g.open_empyrean_agent(&tactical, a))
                {
                    activation_locked = true;
                    notice = "Resolve Acamar before space cannon".into();
                } else if game
                    .as_mut()
                    .is_some_and(|g| g.open_foresight(&tactical, &board, a))
                {
                    activation_locked = true;
                    notice = "Resolve Foresight before space cannon".into();
                } else if game
                    .as_mut()
                    .is_some_and(|g| g.open_experimental_battlestation(&tactical, &board, a))
                {
                    activation_locked = true;
                    notice = "Resolve Experimental Battlestation before space cannon".into();
                } else {
                    activation_locked = true;
                    a.begin_resolution();
                    let window = if let Some(g) = game.as_mut() {
                        g.space_cannon_offense(&tactical, &board, a.target(), seat)
                    } else {
                        FireWindow::offense(&tactical, &board, a.target(), seat, 6)
                    };
                    if let Some(window) = window {
                        cannon = Some(window);
                        cannon_ground = None;
                    } else {
                        match Battle::space(&tactical, a.target(), seat) {
                            Ok(Some(b)) => {
                                battle = Some(prepare_combat(b, game.as_mut(), &tactical, &board));
                                notice = "Space combat".into();
                            }
                            Ok(None) => {
                                space_ready = true;
                                notice = "Space clear. L: land".into();
                            }
                            Err(e) => notice = e.into(),
                        }
                    }
                }
            }
            chosen_ship = None;
            cargo.clear();
        }
        if is_key_pressed(KeyCode::L)
            && space_ready
            && battle.is_none()
            && activation.is_some()
            && !production_open
        {
            landing = !landing;
        }
        if is_key_pressed(KeyCode::Enter)
            && was_space_ready
            && !landing
            && battle.is_none()
            && !production_open
            && !game.as_ref().is_some_and(|g| {
                matches!(
                    g.pending_resolution(),
                    Some(ti4_core::resolution::ResolutionChoice::MinisterPeace { .. })
                )
            })
        {
            if let Some(a) = activation.take() {
                if let Some(g) = game.as_mut() {
                    if let Err(e) = g.finish_tactical(&mut tactical, a) {
                        notice = e.into();
                    } else {
                        notice = "Tactical action finished".into();
                    }
                } else {
                    a.finish(&mut tactical);
                    notice = "Tactical action finished".into();
                }
            }
            space_ready = false;
        }
        if is_key_pressed(KeyCode::P) && space_ready && !landing && battle.is_none() {
            if activation
                .as_ref()
                .is_some_and(|a| tactical.production_capacity(seat, a.target()) > 0)
            {
                production_open = true;
                war_machine_selected = false;
                order = Order::default();
            } else {
                notice = "No production site".into();
            }
        }
        if production_open && is_key_pressed(KeyCode::Escape) {
            production_open = false;
        }
        if production_open && is_key_pressed(KeyCode::W) {
            if game
                .as_ref()
                .and_then(|g| g.war_machine_card(seat))
                .is_some()
            {
                war_machine_selected = !war_machine_selected;
            }
        }
        if production_open
            && is_key_pressed(KeyCode::H)
            && game.as_ref().is_some_and(|g| g.can_use_hacan_hero(seat))
        {
            order.hacan_hero = !order.hacan_hero;
            if order.hacan_hero {
                order.pay_planets.clear();
                order.trade_goods = 0;
            }
        }
        let build_kinds = [
            Kind::Carrier,
            Kind::Cruiser,
            Kind::Destroyer,
            Kind::Dreadnought,
            Kind::Fighter,
            Kind::Flagship,
            Kind::WarSun,
            Kind::Infantry,
            Kind::Mech,
        ];
        let pay_planets: Vec<_> = tactical
            .planet_owners
            .iter()
            .filter(|((_, _), owner)| **owner == seat)
            .map(|((_, p), _)| p.clone())
            .filter(|p| !tactical.production.exhausted.contains(&(seat, p.clone())))
            .collect();
        let build_planets: Vec<_> = tactical
            .planet_owners
            .iter()
            .filter(|((h, _), owner)| {
                **owner == seat && activation.as_ref().is_some_and(|a| a.target() == *h)
            })
            .map(|((_, p), _)| p.clone())
            .collect();
        if production_open {
            let row = ((mouse.y - 150.0) / 28.0).floor() as i32;
            if row >= 0
                && (is_mouse_button_pressed(MouseButton::Left)
                    || is_mouse_button_pressed(MouseButton::Right))
            {
                let index = row as usize;
                if mouse.x < size.x / 3.0 {
                    if let Some(kind) = build_kinds.get(index) {
                        let n = order.units.entry(*kind).or_default();
                        if is_mouse_button_pressed(MouseButton::Left) {
                            *n = n.saturating_add(1);
                        } else {
                            *n = n.saturating_sub(1);
                        }
                    }
                } else if mouse.x < size.x * 2.0 / 3.0 && !order.hacan_hero {
                    if let Some(p) = pay_planets.get(index) {
                        if !order.pay_planets.remove(p) {
                            order.pay_planets.insert(p.clone());
                        }
                    }
                } else if let Some(p) = build_planets.get(index) {
                    order.planet = Some(p.clone());
                }
            }
            if !order.hacan_hero && is_key_pressed(KeyCode::Up) {
                order.trade_goods = order.trade_goods.saturating_add(1).min(
                    tactical
                        .production
                        .trade_goods
                        .get(&seat)
                        .copied()
                        .unwrap_or(0),
                );
            }
            if !order.hacan_hero && is_key_pressed(KeyCode::Down) {
                order.trade_goods = order.trade_goods.saturating_sub(1);
            }
            if is_key_pressed(KeyCode::Enter) {
                if let Some(a) = activation.as_ref() {
                    let result = if let Some(g) = game.as_mut() {
                        let card = if war_machine_selected {
                            g.war_machine_card(seat).map(str::to_owned)
                        } else {
                            None
                        };
                        g.produce_tactical(&mut tactical, a, &order, card.as_deref())
                    } else {
                        tactical.produce(seat, a.target(), &order)
                    };
                    match result {
                        Ok(_) => {
                            production_open = false;
                            let a = activation.take().unwrap();
                            let finished = if let Some(g) = game.as_mut() {
                                g.finish_tactical(&mut tactical, a)
                            } else {
                                a.finish(&mut tactical);
                                Ok(())
                            };
                            space_ready = false;
                            notice = match finished {
                                Ok(()) => "Units produced".into(),
                                Err(e) => e.into(),
                            };
                        }
                        Err(e) => notice = e.into(),
                    }
                }
            }
        }
        let landing_planets: Vec<_> = activation
            .as_ref()
            .and_then(|a| tactical.planets.get(&a.target()))
            .map(|p| {
                p.iter()
                    .filter(|p| !defended_planets.contains(*p))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let landing_cargo: Vec<_> = if landing {
            tactical.units.values().filter(|u| u.owner == seat && matches!(u.kind, Kind::Infantry | Kind::Mech) &&
                matches!(u.location, Location::Cargo { carrier } if tactical.units.get(&carrier)
                    .is_some_and(|c| activation.as_ref().is_some_and(|a| c.location == Location::Space(a.target())))))
                .map(|u| (u.id, u.kind)).collect()
        } else {
            Vec::new()
        };
        if landing && is_mouse_button_pressed(MouseButton::Left) {
            let row = ((mouse.y - 150.0) / 25.0).floor() as i32;
            if row >= 0 {
                if let Some(p) = landing_planets.get(row as usize) {
                    landing_planet = Some(p.clone());
                } else if let Some((id, _)) =
                    landing_cargo.get(row as usize - landing_planets.len())
                {
                    if let Some(i) = landing_units.iter().position(|u| u == id) {
                        landing_units.remove(i);
                    } else {
                        landing_units.push(*id);
                    }
                }
            }
        }
        if landing && is_key_pressed(KeyCode::M) && !landing_units.is_empty() {
            if let (Some(a), Some(planet)) = (activation.as_ref(), landing_planet.as_ref()) {
                let landed = if let Some(g) = game.as_mut() {
                    g.land(&mut tactical, a, planet, &landing_units)
                } else {
                    tactical.land(a, planet, &landing_units).map(|()| true)
                };
                match landed {
                    Ok(true) => {
                        defended_planets.insert(planet.clone());
                        match resolve_landing(&mut tactical, a, planet, seat, game.as_mut(), &board)
                        {
                            Ok(LandingResolution::Cannon(window)) => {
                                cannon = Some(window);
                                cannon_ground = Some(planet.clone());
                            }
                            Ok(LandingResolution::Battle(b)) => {
                                battle = Some(b);
                                ground_battle = Some(planet.clone());
                            }
                            Ok(LandingResolution::Claimed) => {}
                            Err(e) => notice = e.into(),
                        }
                        landing = false;
                        landing_units.clear();
                        landing_planet = None;
                    }
                    Ok(false) => {
                        notice = "Resolve the landing prompt first".into();
                        landing = false;
                        landing_units.clear();
                        landing_planet = None;
                    }
                    Err(e) => notice = e.into(),
                }
            }
        }
        let abilities = tactical.technology.movement(seat);
        let ships: Vec<_> = if activation.as_ref().is_some_and(|a| !a.movement_blocked())
            && !space_ready
        {
            tactical
                .units
                .values()
                .filter(|u| {
                    u.owner == seat && u.kind.is_ship() && matches!(u.location, Location::Space(_))
                })
                .filter(|u| {
                    activation.as_ref().is_some_and(|a| {
                        Some(a.target()).is_some_and(|target| {
                            tactical
                                .route(&board, u.id, target, &abilities, false)
                                .is_some()
                        })
                    })
                })
                .map(|u| (u.id, u.kind))
                .collect()
        } else {
            Vec::new()
        };
        let passengers: Vec<_> = chosen_ship
            .and_then(|id| tactical.units.get(&id))
            .and_then(|ship| {
                let target = activation.as_ref()?.target();
                let path = tactical.route(&board, ship.id, target, &abilities, false)?;
                Some(
                    tactical
                        .units
                        .values()
                        .filter(|u| {
                            u.owner == seat
                                && matches!(u.kind, Kind::Infantry | Kind::Mech | Kind::Fighter)
                                && match &u.location {
                                    Location::Space(h) | Location::Planet { system: h, .. } => {
                                        path.contains(h)
                                    }
                                    _ => false,
                                }
                        })
                        .map(|u| (u.id, u.kind))
                        .collect(),
                )
            })
            .unwrap_or_default();
        if is_mouse_button_pressed(MouseButton::Left) && mouse.x >= area && battle.is_none() {
            let row = ((mouse.y - 210.0) / 25.0).floor() as i32;
            if row >= 0 {
                if chosen_ship.is_some() {
                    if let Some((id, _)) = passengers.get(row as usize) {
                        if let Some(i) = cargo.iter().position(|c| c == id) {
                            cargo.remove(i);
                        } else {
                            cargo.push(*id);
                        }
                    }
                } else if let Some((id, _)) = ships.get(row as usize) {
                    chosen_ship = Some(*id);
                    cargo.clear();
                }
            }
        }
        if is_key_pressed(KeyCode::M) && battle.is_none() {
            if let (Some(id), Some(a)) = (chosen_ship, activation.as_mut()) {
                let result = if let Some(g) = game.as_mut() {
                    g.move_tactical_ship(&mut tactical, &board, a, id, &cargo, &abilities, false)
                        .map(|m| m.removed)
                } else {
                    tactical
                        .move_ship(&board, a, id, &cargo, &abilities, false)
                        .map(|_| false)
                };
                notice = match result {
                    Ok(true) => {
                        chosen_ship = None;
                        cargo.clear();
                        "Ship removed by gravity rift".into()
                    }
                    Ok(_) => {
                        chosen_ship = None;
                        cargo.clear();
                        "Ship moved".into()
                    }
                    Err(e) => e.into(),
                };
            }
        }
        if battle.is_some()
            && game.is_some()
            && !game
                .as_ref()
                .zip(battle.as_ref())
                .is_some_and(|(g, b)| g.indoctrination_options(&tactical, b).is_some())
            && !retreat_picker
            && fire_team.is_none()
            && skilled_retreat.is_none()
            && is_key_pressed(KeyCode::K)
        {
            combat_menu = !combat_menu;
        }
        let combat_rows = || -> Vec<(usize, String, String)> {
            let (Some(b), Some(g)) = (battle.as_ref(), game.as_ref()) else {
                return Vec::new();
            };
            let mut rows = Vec::new();
            for side in 0..2 {
                let Some(owner) = b.owner(side).or_else(|| {
                    b.side(side)
                        .and_then(|s| s.keys().next())
                        .and_then(|id| tactical.units.get(id))
                        .map(|u| u.owner)
                }) else {
                    continue;
                };
                if g.has_relic(owner, "thalnos")
                    && b.thalnos_dice(side).is_some_and(|d| !d.is_empty())
                {
                    rows.push((
                        side,
                        "@thalnos".into(),
                        format!(
                            "{}: Crown of Thalnos",
                            if side == 0 { "Attacker" } else { "Defender" }
                        ),
                    ));
                }
                if !g.can_play_actions(owner) {
                    continue;
                }
                for card in &g.players[owner].actions {
                    if (card.name == "Salvage" && b.salvage_opponent(side).is_some())
                        || (card.name == "Rout"
                            && b.clone().play_rout(&tactical, &board, side).is_ok())
                        || (card.name == "Skilled Retreat"
                            && !b
                                .skilled_retreat_destinations(&tactical, &board, side)
                                .is_empty())
                        || (card.name == "Fire Team"
                            && b.fire_team_dice(side).is_some_and(|d| !d.is_empty()))
                        || b.clone().card_effect(side, &card.name).is_ok()
                    {
                        rows.push((
                            side,
                            card.alias.clone(),
                            format!(
                                "{}: {}",
                                if side == 0 { "Attacker" } else { "Defender" },
                                card.name
                            ),
                        ));
                    }
                }
            }
            rows
        };
        let combat_cards = if combat_menu {
            combat_rows()
        } else {
            Vec::new()
        };
        let munitions_side = battle
            .as_ref()
            .and_then(|b| (0..2).find(|&s| b.munitions_dice(s).is_some()));
        let thalnos_offer = game.as_ref().zip(battle.as_ref()).and_then(|(g, b)| {
            (0..2).find(|&side| {
                b.owner(side).is_some_and(|s| g.has_relic(s, "thalnos"))
                    && b.thalnos_dice(side).is_some_and(|d| !d.is_empty())
            })
        });
        if let Some(side) = thalnos_offer {
            if let Some(b) = battle.as_mut() {
                if human.is_some_and(|h| b.owner(side) != Some(h)) {
                    if let Some(g) = game.as_mut() {
                        let _ = ti4_core::bot::Bot::resolve_thalnos(g, b, side);
                    }
                } else if is_key_pressed(KeyCode::D) {
                    b.decline_thalnos(side);
                } else if is_key_pressed(KeyCode::K) && fire_team.is_none() {
                    combat_menu = false;
                    fire_team = Some((side, "@thalnos".into()));
                    fire_team_selected.clear();
                    fire_team_cursor = 0;
                }
            }
        }
        let yin_agent_input = battle.as_ref().is_some_and(|b| b.yin_agent().is_some());
        let courageous_target = battle.as_ref().and_then(|b| b.courageous_target_side());
        let courageous_offer = battle
            .as_ref()
            .and_then(|b| b.courageous_offer())
            .filter(|_| courageous_target.is_none() && !yin_agent_input);
        if let Some((side, _)) = courageous_offer {
            if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::D) {
                if let (Some(g), Some(b)) = (game.as_mut(), battle.as_mut()) {
                    match g.resolve_courageous(&mut tactical, b, !is_key_pressed(KeyCode::D)) {
                        Ok(()) => {
                            notice = format!(
                                "Courageous to the End resolved for player {}",
                                b.owner(side).unwrap_or(0) + 1
                            )
                        }
                        Err(e) => notice = e.into(),
                    }
                }
            }
        }
        if let Some(side) = courageous_target {
            if let Some(b) = battle.as_mut() {
                let targets: Vec<_> = b.side(side).unwrap().keys().copied().collect();
                if !targets.is_empty() {
                    assault_cursor %= targets.len();
                    if is_key_pressed(KeyCode::Down) {
                        assault_cursor = (assault_cursor + 1) % targets.len();
                    }
                    if is_key_pressed(KeyCode::Up) {
                        assault_cursor = (assault_cursor + targets.len() - 1) % targets.len();
                    }
                    if is_key_pressed(KeyCode::Enter) {
                        match b.resolve_courageous_target(targets[assault_cursor]) {
                            Ok(()) => {
                                assault_cursor = 0;
                                notice = "Ship destroyed".into();
                            }
                            Err(e) => notice = e.into(),
                        }
                    }
                }
            }
        }
        let assault_input = battle
            .as_ref()
            .and_then(|b| b.assault_side().map(|side| (side, b.assault_targets())))
            .filter(|_| courageous_target.is_none() && courageous_offer.is_none());
        if let Some((_, targets)) = assault_input.as_ref() {
            if !targets.is_empty() {
                assault_cursor %= targets.len();
                if is_key_pressed(KeyCode::Down) {
                    assault_cursor = (assault_cursor + 1) % targets.len();
                }
                if is_key_pressed(KeyCode::Up) {
                    assault_cursor = (assault_cursor + targets.len() - 1) % targets.len();
                }
                if is_key_pressed(KeyCode::Enter) {
                    if let Some(b) = battle.as_mut() {
                        match b.resolve_assault(targets[assault_cursor]) {
                            Ok(()) => {
                                assault_cursor = 0;
                                notice = "Assault Cannon resolved".into();
                            }
                            Err(e) => notice = e.into(),
                        }
                    }
                }
            }
        }
        let magen_input = battle.as_ref().and_then(|b| b.magen_pending());
        if magen_input.is_some() {
            if let Some(b) = battle.as_mut() {
                if b.magen_target().is_some() {
                    if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::S) {
                        match b.resolve_magen_hit(is_key_pressed(KeyCode::S)) {
                            Ok(()) => {
                                magen_cursor = 0;
                                notice = "Magen Defense Grid resolved".into();
                            }
                            Err(e) => notice = e.into(),
                        }
                    }
                } else {
                    let targets = b.magen_targets();
                    if !targets.is_empty() {
                        magen_cursor %= targets.len();
                        if is_key_pressed(KeyCode::Down) {
                            magen_cursor = (magen_cursor + 1) % targets.len();
                        }
                        if is_key_pressed(KeyCode::Up) {
                            magen_cursor = (magen_cursor + targets.len() - 1) % targets.len();
                        }
                        if is_key_pressed(KeyCode::Enter) {
                            if let Err(e) = b.select_magen_target(targets[magen_cursor]) {
                                notice = e.into();
                            }
                        }
                    }
                }
            }
        }
        let duranium_input = battle.as_ref().and_then(|b| b.duranium_pending());
        if let Some((side, units)) = duranium_input.as_ref() {
            if !units.is_empty() {
                duranium_cursor %= units.len();
                if is_key_pressed(KeyCode::Down) {
                    duranium_cursor = (duranium_cursor + 1) % units.len();
                }
                if is_key_pressed(KeyCode::Up) {
                    duranium_cursor = (duranium_cursor + units.len() - 1) % units.len();
                }
                if is_key_pressed(KeyCode::Enter) {
                    if let Some(b) = battle.as_mut() {
                        match b.resolve_duranium(*side, units[duranium_cursor]) {
                            Ok(()) => {
                                duranium_cursor = 0;
                                notice = "Duranium Armor resolved".into();
                            }
                            Err(e) => notice = e.into(),
                        }
                    }
                }
            }
        }
        if yin_agent_input {
            if let (Some(g), Some(b)) = (game.as_mut(), battle.as_mut()) {
                if is_key_pressed(KeyCode::D) || is_key_pressed(KeyCode::Enter) {
                    let count = if is_key_pressed(KeyCode::D) {
                        0
                    } else {
                        g.yin_agent_capacity(&tactical, b)
                    };
                    match g.resolve_yin_agent(&mut tactical, b, count) {
                        Ok(()) => notice = "Brother Milor resolved".into(),
                        Err(e) => notice = e.into(),
                    }
                }
            }
        }
        let kuuasi_input = battle
            .as_ref()
            .is_some_and(|b| b.kuuasi_pending().is_some());
        if kuuasi_input {
            if let (Some(g), Some(b)) = (game.as_mut(), battle.as_mut()) {
                let picks: Vec<_> = kuuasi_selection.iter().copied().collect();
                let (length, required) = if kuuasi_fleet {
                    g.kuuasi_fleet_choices(&tactical, b, &picks)
                        .map_or((0, 0), |(ids, n)| (ids.len(), n))
                } else {
                    (g.kuuasi_options(&tactical, b).len(), 0)
                };
                if length > 0 {
                    kuuasi_cursor %= length;
                    if is_key_pressed(KeyCode::Down) {
                        kuuasi_cursor = (kuuasi_cursor + 1) % length;
                    }
                    if is_key_pressed(KeyCode::Up) {
                        kuuasi_cursor = (kuuasi_cursor + length - 1) % length;
                    }
                    if is_key_pressed(KeyCode::Space) {
                        if kuuasi_fleet {
                            if let Ok((ids, _)) = g.kuuasi_fleet_choices(&tactical, b, &picks) {
                                let id = ids[kuuasi_cursor];
                                if !kuuasi_returns.remove(&id) && kuuasi_returns.len() < required {
                                    kuuasi_returns.insert(id);
                                }
                            }
                        } else if !kuuasi_selection.remove(&kuuasi_cursor) {
                            kuuasi_selection.insert(kuuasi_cursor);
                        }
                    }
                }
                if is_key_pressed(KeyCode::Escape) && kuuasi_fleet {
                    kuuasi_fleet = false;
                    kuuasi_returns.clear();
                    kuuasi_cursor = 0;
                } else if is_key_pressed(KeyCode::D) && !kuuasi_fleet {
                    let _ = g.resolve_kuuasi(&mut tactical, b, &[], &[]);
                    kuuasi_selection.clear();
                    kuuasi_cursor = 0;
                } else if is_key_pressed(KeyCode::Enter) {
                    if !kuuasi_fleet {
                        match g.kuuasi_fleet_choices(&tactical, b, &picks) {
                            Ok((_, n)) if n > 0 => {
                                kuuasi_fleet = true;
                                kuuasi_cursor = 0;
                            }
                            Ok(_) => match g.resolve_kuuasi(&mut tactical, b, &picks, &[]) {
                                Ok(()) => {
                                    kuuasi_selection.clear();
                                    kuuasi_cursor = 0;
                                    notice = "Overwing Zeta resolved".into();
                                }
                                Err(e) => notice = e.into(),
                            },
                            Err(e) => notice = e.into(),
                        }
                    } else {
                        let returned: Vec<_> = kuuasi_returns.iter().copied().collect();
                        match g.resolve_kuuasi(&mut tactical, b, &picks, &returned) {
                            Ok(()) => {
                                kuuasi_selection.clear();
                                kuuasi_returns.clear();
                                kuuasi_fleet = false;
                                kuuasi_cursor = 0;
                                notice = "Overwing Zeta resolved".into();
                            }
                            Err(e) => notice = e.into(),
                        }
                    }
                }
            }
        }
        let sol_pending = battle
            .as_ref()
            .is_some_and(|b| b.sol_reinforcement().is_some());
        let yin_first = game
            .as_ref()
            .zip(battle.as_ref())
            .and_then(|(g, b)| g.indoctrination_options(&tactical, b))
            .is_some_and(|(side, _, _)| side == 0);
        let sol_input = sol_pending && !yin_first && magen_input.is_none();
        if sol_input {
            if let (Some(g), Some(b)) = (game.as_ref(), battle.as_mut()) {
                if is_key_pressed(KeyCode::S) || is_key_pressed(KeyCode::D) {
                    match g.resolve_sol_reinforcement(&mut tactical, b, is_key_pressed(KeyCode::S))
                    {
                        Ok(()) => notice = "Sol commander resolved".into(),
                        Err(e) => notice = e.into(),
                    }
                }
            }
        }
        let indoctrination_open = magen_input.is_none()
            && (!sol_pending || yin_first)
            && game
                .as_ref()
                .zip(battle.as_ref())
                .is_some_and(|(g, b)| g.indoctrination_options(&tactical, b).is_some());
        if indoctrination_open {
            if let (Some(g), Some(b)) = (game.as_mut(), battle.as_mut()) {
                if let Some(message) = indoctrination.update(g, &mut tactical, b) {
                    notice = message;
                }
            }
        }
        let combat_input = combat_menu
            || thalnos_offer.is_some()
            || fire_team.is_some()
            || skilled_retreat.is_some()
            || munitions_side.is_some()
            || sol_input
            || kuuasi_input
            || yin_agent_input
            || courageous_target.is_some()
            || courageous_offer.is_some()
            || duranium_input.is_some()
            || assault_input.is_some()
            || magen_input.is_some()
            || indoctrination_open;
        if !combat_input && is_key_pressed(KeyCode::U) {
            if let (Some(g), Some(b)) = (game.as_mut(), battle.as_mut()) {
                if let Some(side) = (0..2).find(|&s| g.can_use_munitions(&tactical, b, s)) {
                    match g.use_munitions(&mut tactical, b, side) {
                        Ok(()) => {
                            fire_team_selected.clear();
                            fire_team_cursor = 0;
                            notice = "Munitions Reserves paid. Roll combat dice".into();
                        }
                        Err(e) => notice = e.into(),
                    }
                }
            }
        }
        if let Some(side) = munitions_side {
            let count = battle
                .as_ref()
                .and_then(|b| b.munitions_dice(side))
                .map_or(0, |d| d.len());
            if count > 0 {
                fire_team_cursor %= count;
                if is_key_pressed(KeyCode::Down) {
                    fire_team_cursor = (fire_team_cursor + 1) % count;
                }
                if is_key_pressed(KeyCode::Up) {
                    fire_team_cursor = (fire_team_cursor + count - 1) % count;
                }
                if is_key_pressed(KeyCode::Space) && !fire_team_selected.remove(&fire_team_cursor) {
                    fire_team_selected.insert(fire_team_cursor);
                }
            }
            if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::D) {
                if let (Some(g), Some(b)) = (game.as_mut(), battle.as_mut()) {
                    if is_key_pressed(KeyCode::D) {
                        fire_team_selected.clear();
                    }
                    let rolls: Vec<_> = fire_team_selected.iter().map(|_| g.roll_d10()).collect();
                    match b.reroll_munitions(side, &fire_team_selected, &rolls) {
                        Ok(()) => {
                            fire_team_selected.clear();
                            fire_team_cursor = 0;
                            notice = "Munitions Reserves resolved".into();
                        }
                        Err(e) => notice = e.into(),
                    }
                }
            }
        }
        if combat_menu {
            if is_key_pressed(KeyCode::Escape) {
                combat_menu = false;
            }
            if is_mouse_button_pressed(MouseButton::Left) {
                let index = ((mouse.y - 105.0) / 28.0).floor() as i32;
                if index >= 0 {
                    if let (Some((side, alias, _)), Some(g), Some(b)) = (
                        combat_cards.get(index as usize),
                        game.as_mut(),
                        battle.as_mut(),
                    ) {
                        let is_rout = b.owner(*side).is_some_and(|owner| {
                            g.players[owner]
                                .actions
                                .iter()
                                .any(|c| c.alias == *alias && c.name == "Rout")
                        });
                        let is_fire_team = b.owner(*side).is_some_and(|owner| {
                            g.players[owner]
                                .actions
                                .iter()
                                .any(|c| c.alias == *alias && c.name == "Fire Team")
                        });
                        let is_skilled_retreat = b.owner(*side).is_some_and(|owner| {
                            g.players[owner]
                                .actions
                                .iter()
                                .any(|c| c.alias == *alias && c.name == "Skilled Retreat")
                        });
                        if is_rout {
                            match g.play_rout(&tactical, &board, b, *side, alias) {
                                Ok(true) => {
                                    retreat_index = 0;
                                    retreat_picker = true;
                                    notice = "Attacker must announce a retreat".into();
                                }
                                Ok(false) => notice = "No legal retreat destination".into(),
                                Err(e) => notice = e.into(),
                            }
                        } else if is_skilled_retreat {
                            skilled_retreat = Some((*side, alias.clone()));
                            skilled_destination = 0;
                        } else if is_fire_team || alias == "@thalnos" {
                            fire_team = Some((*side, alias.clone()));
                            fire_team_selected.clear();
                            fire_team_cursor = 0;
                        } else if let Err(e) = g.combat_card(&mut tactical, b, *side, alias) {
                            notice = e.into();
                        }
                        combat_menu = false;
                    }
                }
            }
        }
        if let Some((side, alias)) = skilled_retreat.clone() {
            let destinations = battle
                .as_ref()
                .map(|b| b.skilled_retreat_destinations(&tactical, &board, side))
                .unwrap_or_default();
            if is_key_pressed(KeyCode::Escape) || destinations.is_empty() {
                skilled_retreat = None;
            } else {
                if is_key_pressed(KeyCode::Down) {
                    skilled_destination = (skilled_destination + 1) % destinations.len();
                }
                if is_key_pressed(KeyCode::Up) {
                    skilled_destination =
                        (skilled_destination + destinations.len() - 1) % destinations.len();
                }
                if is_key_pressed(KeyCode::Enter) {
                    if let (Some(g), Some(b)) = (game.as_mut(), battle.as_mut()) {
                        match g.play_skilled_retreat(
                            &tactical,
                            &board,
                            b,
                            side,
                            &alias,
                            destinations[skilled_destination],
                        ) {
                            Ok(()) => {
                                skilled_retreat = None;
                                notice = "Skilled Retreat played".into();
                            }
                            Err(e) => notice = e.into(),
                        }
                    }
                }
            }
        }
        if let Some((side, alias)) = fire_team.clone() {
            let count = battle
                .as_ref()
                .and_then(|b| {
                    if alias == "@thalnos" {
                        b.thalnos_dice(side)
                    } else {
                        b.fire_team_dice(side)
                    }
                })
                .map_or(0, |d| d.len());
            if is_key_pressed(KeyCode::Escape) || count == 0 {
                fire_team = None;
            } else {
                if is_key_pressed(KeyCode::Down) {
                    fire_team_cursor = (fire_team_cursor + 1) % count;
                }
                if is_key_pressed(KeyCode::Up) {
                    fire_team_cursor = (fire_team_cursor + count - 1) % count;
                }
                if is_key_pressed(KeyCode::Space) && !fire_team_selected.remove(&fire_team_cursor) {
                    fire_team_selected.insert(fire_team_cursor);
                }
                if is_key_pressed(KeyCode::Enter) && !fire_team_selected.is_empty() {
                    if let (Some(g), Some(b)) = (game.as_mut(), battle.as_mut()) {
                        let result = if alias == "@thalnos" {
                            g.play_thalnos(b, side, &fire_team_selected)
                        } else {
                            g.play_fire_team(b, side, &alias, &fire_team_selected)
                        };
                        match result {
                            Ok(()) => {
                                fire_team = None;
                                notice = "Combat rerolls resolved".into();
                            }
                            Err(e) => notice = e.into(),
                        }
                    }
                }
            }
        }
        if let Some(b) = battle.as_mut().filter(|_| !combat_input) {
            if let Some((side, _)) = b.sustain_reaction() {
                let available = game
                    .as_ref()
                    .and_then(|g| b.owner(1 - side).map(|owner| (g, owner)))
                    .is_some_and(|(g, _)| {
                        (0..2).any(|candidate| {
                            b.owner(candidate).is_some_and(|owner| {
                                g.can_play_actions(owner)
                                    && g.players[owner].actions.iter().any(|c| {
                                        matches!(
                                            c.name.as_str(),
                                            "Direct Hit" | "Reflective Shielding"
                                        ) && b.clone().card_effect(candidate, &c.name).is_ok()
                                    })
                            })
                        })
                    });
                if !available || is_key_pressed(KeyCode::D) {
                    b.close_sustain_reaction();
                }
            }
        }
        let devotion_input = battle
            .as_ref()
            .is_some_and(|b| b.devotion_side().is_some() || b.devotion_target().is_some());
        if let Some(b) = battle.as_mut().filter(|_| devotion_input && !combat_input) {
            if let Some(side) = b.devotion_side() {
                if is_mouse_button_pressed(MouseButton::Left) {
                    let column = usize::from(mouse.x >= size.x * 0.5);
                    let row = ((mouse.y - 150.0) / 25.0).floor() as i32;
                    if row >= 0 {
                        if column == 0 {
                            devotion_sacrifice =
                                b.devotion_ships(&tactical).get(row as usize).copied();
                        } else {
                            devotion_target_choice = b
                                .side(1 - side)
                                .and_then(|s| s.keys().nth(row as usize))
                                .copied();
                        }
                    }
                }
                if is_key_pressed(KeyCode::D) {
                    let _ = b.use_devotion(&tactical, None);
                    devotion_sacrifice = None;
                    devotion_target_choice = None;
                } else if is_key_pressed(KeyCode::Enter) {
                    if let (Some(ship), Some(target)) = (devotion_sacrifice, devotion_target_choice)
                    {
                        match b.use_devotion(&tactical, Some((ship, target))) {
                            Ok(()) => notice = "Devotion used".into(),
                            Err(e) => notice = e.into(),
                        }
                        devotion_sacrifice = None;
                        devotion_target_choice = None;
                    }
                }
            } else if b.devotion_target().is_some() {
                if !b.devotion_can_sustain() || is_key_pressed(KeyCode::D) {
                    let _ = b.resolve_devotion_hit(false);
                } else if is_key_pressed(KeyCode::S) {
                    let _ = b.resolve_devotion_hit(true);
                }
            }
        }
        if let Some(b) = battle.as_mut().filter(|b| b.has_barrage_scramble()) {
            if is_key_pressed(KeyCode::D) {
                if let Err(e) = b.close_barrage_scramble(None) {
                    notice = e.into();
                }
            } else {
                for (key, side) in [(KeyCode::Key1, 0), (KeyCode::Key2, 1)] {
                    if is_key_pressed(key) {
                        if let Some(g) = game.as_mut() {
                            let dice: Vec<_> =
                                (0..b.barrage_dice(side)).map(|_| g.roll_d10()).collect();
                            match g.play_scramble_barrage(b, side, &dice) {
                                Ok(hits) => {
                                    notice = format!("Barrage: {} / {} hits", hits[0], hits[1])
                                }
                                Err(e) => notice = e.into(),
                            }
                        }
                    }
                }
            }
        }
        if let Some(b) = battle.as_mut().filter(|b| {
            !combat_input
                && !devotion_input
                && b.sustain_reaction().is_none()
                && !b.has_barrage_scramble()
        }) {
            let mut ambush_resolved = false;
            let mut harrow_resolved = false;
            if b.harrow_ready() {
                if !harrow_picker && is_key_pressed(KeyCode::H) {
                    harrow_selection = b.harrow_weapons().keys().copied().collect();
                    harrow_picker = true;
                } else if is_key_pressed(KeyCode::D)
                    || (harrow_picker && is_key_pressed(KeyCode::R))
                {
                    let ships: Vec<_> = if is_key_pressed(KeyCode::D) {
                        Vec::new()
                    } else {
                        harrow_selection.iter().copied().collect()
                    };
                    let dice: Vec<_> = (0..b.harrow_dice(&ships))
                        .map(|_| {
                            game.as_mut()
                                .map_or_else(|| Game::random_d10(&mut rng), |g| g.roll_d10())
                        })
                        .collect();
                    match b.roll_harrow(&mut tactical, &ships, &dice) {
                        Ok(hits) => notice = format!("Harrow: {hits} hits"),
                        Err(e) => notice = e.into(),
                    }
                    harrow_picker = false;
                    harrow_selection.clear();
                    harrow_resolved = true;
                } else if harrow_picker && is_mouse_button_pressed(MouseButton::Left) {
                    let row = ((mouse.y - 150.0) / 25.0).floor() as i32;
                    if row >= 0 {
                        if let Some(&id) = b.harrow_weapons().keys().nth(row as usize) {
                            if !harrow_selection.remove(&id) {
                                harrow_selection.insert(id);
                            }
                        }
                    }
                }
            }
            if b.ambush_side().is_some()
                && (is_key_pressed(KeyCode::R) || is_key_pressed(KeyCode::D))
            {
                let ships: Vec<_> = if is_key_pressed(KeyCode::D) {
                    Vec::new()
                } else {
                    ambush_selection.iter().copied().collect()
                };
                let dice: Vec<_> = ships
                    .iter()
                    .map(|_| {
                        game.as_mut()
                            .map_or_else(|| Game::random_d10(&mut rng), |g| g.roll_d10())
                    })
                    .collect();
                match b.roll_ambush(&ships, &dice) {
                    Ok(hits) => notice = format!("Ambush: {hits} hits"),
                    Err(e) => notice = e.into(),
                }
                ambush_selection.clear();
                ambush_resolved = true;
            }
            while let Some(side) = b.retreat_stage().filter(|_| !ambush_resolved) {
                let destinations = b.retreat_destinations(&tactical, &board, side);
                if destinations.is_empty() {
                    let _ = b.decline_retreat(side);
                    continue;
                }
                if retreat_picker {
                    if is_key_pressed(KeyCode::Escape) {
                        retreat_picker = false;
                    }
                    if is_key_pressed(KeyCode::Down) {
                        retreat_index = (retreat_index + 1) % destinations.len();
                    }
                    if is_key_pressed(KeyCode::Up) {
                        retreat_index =
                            (retreat_index + destinations.len() - 1) % destinations.len();
                    }
                    if is_key_pressed(KeyCode::Enter) {
                        match b.announce_retreat(
                            &tactical,
                            &board,
                            side,
                            destinations[retreat_index],
                        ) {
                            Ok(()) => {
                                retreat_picker = false;
                                notice = "Retreat announced".into();
                            }
                            Err(e) => notice = e.into(),
                        }
                    }
                } else if is_key_pressed(KeyCode::T) {
                    retreat_index = 0;
                    retreat_picker = true;
                } else if is_key_pressed(KeyCode::D) {
                    let _ = b.decline_retreat(side);
                }
                break;
            }
            if !ambush_resolved
                && !harrow_resolved
                && !b.harrow_ready()
                && b.assault_side().is_none()
                && b.ambush_side().is_none()
                && !retreat_picker
                && b.retreat_stage().is_none()
                && !b.round_needs_finish()
                && b.outcome() == Outcome::Ongoing
                && is_key_pressed(KeyCode::R)
                && b.pending(0) == Some(0)
                && b.pending(1) == Some(0)
            {
                let mut rolls = [Vec::new(), Vec::new()];
                for (side, values) in rolls.iter_mut().enumerate() {
                    let count = if b.barrage_pending() {
                        b.barrage_dice(side)
                    } else {
                        b.dice_count(side)
                    };
                    for _ in 0..count {
                        values.push(if let Some(g) = game.as_mut() {
                            g.roll_d10()
                        } else {
                            ti4_core::game::Game::random_d10(&mut rng)
                        });
                    }
                }
                if b.barrage_pending() {
                    let result = if let Some(g) = game.as_ref() {
                        g.roll_barrage(b, [&rolls[0], &rolls[1]])
                    } else {
                        b.roll_barrage([&rolls[0], &rolls[1]])
                    };
                    match result {
                        Ok(hits) => notice = format!("Barrage: {} / {} hits", hits[0], hits[1]),
                        Err(e) => notice = e.into(),
                    }
                } else if let Err(e) = b.roll([&rolls[0], &rolls[1]], [0, 0]) {
                    notice = e.into();
                }
                battle_choice = None;
            }
            if is_mouse_button_pressed(MouseButton::Left) {
                let side = usize::from(mouse.x >= size.x * 0.5);
                let row = ((mouse.y - 150.0) / 25.0).floor() as i32;
                if row >= 0 && b.ambush_side() == Some(side) {
                    if let Some((&id, _)) = b.side(side).and_then(|s| s.iter().nth(row as usize)) {
                        if b.ambush_candidates().contains(&id)
                            && !ambush_selection.remove(&id)
                            && ambush_selection.len() < 2
                        {
                            ambush_selection.insert(id);
                        }
                    }
                } else if row >= 0 && b.pending(side).unwrap_or(0) > 0 {
                    if let Some((&id, _)) = b.side(side).and_then(|s| s.iter().nth(row as usize)) {
                        battle_choice = Some((side, id));
                    }
                }
            }
            if !ambush_resolved
                && !harrow_resolved
                && (is_key_pressed(KeyCode::S) || is_key_pressed(KeyCode::D))
            {
                if let Some((side, id)) = battle_choice {
                    if let Err(e) = b.assign_hit(side, id, is_key_pressed(KeyCode::S)) {
                        notice = e.into();
                    }
                    battle_choice = None;
                }
            }
        }
        if let Some(b) = battle.as_mut().filter(|b| {
            b.round_needs_finish()
                && !game.as_ref().is_some_and(|g| {
                    (0..2).any(|s| {
                        b.owner(s).is_some_and(|o| g.has_relic(o, "thalnos"))
                            && b.thalnos_dice(s).is_some_and(|d| !d.is_empty())
                    })
                })
        }) {
            match b.finish_space_round(&mut tactical, &board) {
                Ok(Some((owner, destination))) => {
                    let result = if let Some(g) = game.as_mut() {
                        g.place_retreat_token(&mut tactical, owner, destination)
                    } else {
                        tactical
                            .tokens
                            .entry(destination)
                            .or_default()
                            .insert(owner);
                        Ok(())
                    };
                    notice = match result {
                        Ok(()) => "Retreat resolved".into(),
                        Err(e) => e.into(),
                    };
                }
                Ok(None) => (),
                Err(e) => notice = e.into(),
            }
        }
        let computer_battle_finished = human.is_some_and(|h| {
            battle.as_ref().is_some_and(|b| {
                b.owner(0) != Some(h) && b.owner(1) != Some(h) && b.outcome() != Outcome::Ongoing
            })
        });
        if (is_key_pressed(KeyCode::Enter) || computer_battle_finished)
            && !combat_input
            && battle
                .as_ref()
                .is_some_and(|b| b.outcome() != Outcome::Ongoing)
        {
            if let Some(b) = battle.take() {
                let outcome = b.outcome();
                if let Some(g) = game.as_mut() {
                    g.record_combat_end(&tactical, &board, &b);
                }
                if b.apply(&mut tactical).is_ok() {
                    notice = "Combat resolved".into();
                    if bot_combat {
                        bot_combat = false;
                        bot.complete_battle();
                    } else if let Some(planet) = ground_battle.take() {
                        if outcome == Outcome::Winner(0) {
                            if let Some(a) = activation.as_ref() {
                                if let Err(e) =
                                    claim_planet(&mut tactical, a, &planet, game.as_mut())
                                {
                                    notice = e.into();
                                }
                            }
                        }
                    } else {
                        space_ready = true;
                    }
                }
            }
        }
        if bombard_form {
            if let Some(a) = activation.as_ref() {
                let ships = FireWindow::bombard_ships(&tactical, a.target(), seat);
                let planets = FireWindow::bombard_targets(&tactical, a.target(), seat);
                if macroquad::prelude::is_mouse_button_pressed(MouseButton::Left) {
                    let row = ((mouse.y - 150.0) / 25.0).floor() as i32;
                    if row >= 0 && (row as usize) < ships.len() {
                        bombard_choice = row as usize;
                    }
                }
                if macroquad::prelude::is_key_pressed(KeyCode::Down) && !ships.is_empty() {
                    bombard_choice = (bombard_choice + 1) % ships.len();
                }
                if macroquad::prelude::is_key_pressed(KeyCode::Up) && !ships.is_empty() {
                    bombard_choice = (bombard_choice + ships.len() - 1) % ships.len();
                }
                if let Some(id) = ships.get(bombard_choice).copied() {
                    if macroquad::prelude::is_key_pressed(KeyCode::Space) {
                        if bombard_orders.remove(&id).is_none() {
                            if let Some(p) = planets.first() {
                                bombard_orders.insert(id, p.clone());
                            }
                        }
                    }
                    let direction = if macroquad::prelude::is_key_pressed(KeyCode::Right) {
                        1
                    } else if macroquad::prelude::is_key_pressed(KeyCode::Left) {
                        -1
                    } else {
                        0
                    };
                    if direction != 0 && !planets.is_empty() {
                        let index = bombard_orders
                            .get(&id)
                            .and_then(|p| planets.iter().position(|v| v == p))
                            .unwrap_or(0);
                        let next =
                            (index as i32 + direction).rem_euclid(planets.len() as i32) as usize;
                        bombard_orders.insert(id, planets[next].clone());
                    }
                }
                if macroquad::prelude::is_key_pressed(KeyCode::D) {
                    bombard_form = false;
                    bombard_done = true;
                } else if macroquad::prelude::is_key_pressed(KeyCode::Enter) {
                    match FireWindow::bombardment(&tactical, a.target(), seat, &bombard_orders) {
                        Ok(window) => {
                            bombardment_active = window.is_some();
                            cannon = window;
                            bombard_form = false;
                            bombard_done = true;
                        }
                        Err(e) => notice = e.into(),
                    }
                }
            }
        }
        // The fire window owns input until every player has resolved their fire.
        if let Some(window) = cannon.as_mut() {
            if window.scramble_shooter().is_some() {
                if is_key_pressed(KeyCode::D) {
                    window.close_scramble(&tactical);
                } else if is_key_pressed(KeyCode::K) {
                    if let Some(g) = game.as_mut() {
                        let dice: Vec<_> = (0..window.dice_count(&tactical))
                            .map(|_| g.roll_d10())
                            .collect();
                        match g.play_scramble_fire(&mut tactical, window, &dice) {
                            Ok(hits) => notice = format!("Scramble Frequency: {hits} hits"),
                            Err(e) => notice = e.into(),
                        }
                    }
                }
            } else {
                if macroquad::prelude::is_key_pressed(KeyCode::K) {
                    if let Some(g) = game.as_mut() {
                        if let Some((_, alias)) = g
                            .maneuvering_jets_card(window)
                            .map(|(s, a)| (s, a.to_owned()))
                        {
                            match g.play_maneuvering_jets(&tactical, window, &alias) {
                                Ok(()) => notice = "Maneuvering Jets canceled one hit".into(),
                                Err(e) => notice = e.into(),
                            }
                        }
                    }
                }
                if macroquad::prelude::is_mouse_button_pressed(MouseButton::Left)
                    && window.pending() > 0
                {
                    let row = ((mouse.y - 150.0) / 25.0).floor() as i32;
                    if row >= 0 {
                        cannon_choice = window.targets(&tactical).get(row as usize).copied();
                    }
                }
                if window.pending() == 0 && macroquad::prelude::is_key_pressed(KeyCode::R) {
                    let rolls: Vec<_> = (0..window.dice_count(&tactical))
                        .map(|_| {
                            if let Some(g) = game.as_mut() {
                                g.roll_d10()
                            } else {
                                Game::random_d10(&mut rng)
                            }
                        })
                        .collect();
                    let result = if let Some(g) = game.as_ref() {
                        g.roll_fire(&mut tactical, window, &rolls)
                    } else {
                        window.roll(&mut tactical, &rolls)
                    };
                    match result {
                        Ok(hits) => notice = format!("Unit ability: {hits} hits"),
                        Err(e) => notice = e.into(),
                    }
                    cannon_choice = None;
                } else if window.pending() == 0 && macroquad::prelude::is_key_pressed(KeyCode::D) {
                    if let Err(e) = window.skip(&tactical) {
                        notice = e.into();
                    }
                } else if window.pending() > 0
                    && (macroquad::prelude::is_key_pressed(KeyCode::S)
                        || macroquad::prelude::is_key_pressed(KeyCode::D))
                {
                    if let Some(id) = cannon_choice {
                        let sustain = macroquad::prelude::is_key_pressed(KeyCode::S);
                        let result = if let Some(g) = game.as_mut() {
                            g.assign_fire_hit(&mut tactical, window, id, sustain)
                        } else {
                            window.assign(&mut tactical, id, sustain)
                        };
                        if let Err(e) = result {
                            notice = e.into();
                        }
                        cannon_choice = None;
                    }
                }
            }
        }
        if cannon.as_ref().is_some_and(FireWindow::finished) {
            cannon = None;
            cannon_choice = None;
            if bombardment_active {
                bombardment_active = false;
            } else if let Some(planet) = cannon_ground.take() {
                if let Some(a) = activation.as_ref() {
                    match Battle::ground(&tactical, a.target(), &planet, seat) {
                        Ok(Some(b)) => {
                            battle = Some(prepare_combat(b, game.as_mut(), &tactical, &board));
                            ground_battle = Some(planet);
                        }
                        Ok(None) => {
                            if let Err(e) = claim_planet(&mut tactical, a, &planet, game.as_mut()) {
                                notice = e.into();
                            }
                        }
                        Err(e) => notice = e.into(),
                    }
                }
            } else if let Some(a) = activation.as_ref() {
                match Battle::space(&tactical, a.target(), seat) {
                    Ok(Some(b)) => {
                        battle = Some(prepare_combat(b, game.as_mut(), &tactical, &board))
                    }
                    Ok(None) => {
                        space_ready = true;
                        notice = "Space clear. L: land".into();
                    }
                    Err(e) => notice = e.into(),
                }
            }
        }
        if invasion_form {
            if let (Some(g), Some(a)) = (game.as_mut(), activation.as_ref()) {
                let player = (seat + invasion_offset) % g.players.len();
                let cards = g.invasion_cards(&tactical, a, player);
                if macroquad::prelude::is_key_pressed(KeyCode::Down) && !cards.is_empty() {
                    invasion_card_index = (invasion_card_index + 1) % cards.len();
                }
                if macroquad::prelude::is_key_pressed(KeyCode::Up) && !cards.is_empty() {
                    invasion_card_index = (invasion_card_index + cards.len() - 1) % cards.len();
                }
                if macroquad::prelude::is_key_pressed(KeyCode::D)
                    || macroquad::prelude::is_key_pressed(KeyCode::Escape)
                {
                    invasion_offset += 1;
                    invasion_form = false;
                    invasion_card_index = 0;
                } else if macroquad::prelude::is_key_pressed(KeyCode::Enter) {
                    if let Some(card) = cards.get(invasion_card_index) {
                        match g.play_invasion_card(&mut tactical, a, player, &card.alias) {
                            Ok(()) => {
                                notice = format!("Played {}", card.name);
                                invasion_form = false;
                                invasion_card_index = 0;
                            }
                            Err(e) => notice = e.into(),
                        }
                    }
                }
            }
        }
        if space_ready && !invasion_done && !invasion_form && battle.is_none() && cannon.is_none() {
            if let Some(a) = activation.as_mut() {
                if !invasion_started {
                    a.begin_invasion_cards();
                    invasion_started = true;
                }
                if let Some(g) = game.as_mut() {
                    while invasion_offset < g.players.len() {
                        let player = (seat + invasion_offset) % g.players.len();
                        let cards = g.invasion_cards(&tactical, a, player);
                        if cards.is_empty() {
                            invasion_offset += 1;
                            continue;
                        }
                        if human.is_some_and(|h| h != player) {
                            if g.play_invasion_card(&mut tactical, a, player, &cards[0].alias)
                                .is_err()
                            {
                                invasion_offset += 1;
                            }
                            continue;
                        }
                        invasion_card_index = 0;
                        invasion_form = true;
                        break;
                    }
                }
                if !invasion_form {
                    a.end_invasion_cards();
                    invasion_done = true;
                }
            }
        }
        if space_ready
            && invasion_done
            && !bombard_done
            && !bombard_form
            && battle.is_none()
            && cannon.is_none()
        {
            if let Some(a) = activation.as_ref() {
                let ships = FireWindow::bombard_ships(&tactical, a.target(), seat);
                let planets = FireWindow::bombard_targets(&tactical, a.target(), seat);
                if let Some(planet) = planets.first().filter(|_| !ships.is_empty()) {
                    bombard_orders = ships.into_iter().map(|id| (id, planet.clone())).collect();
                    bombard_choice = 0;
                    bombard_form = true;
                } else {
                    bombard_done = true;
                }
            }
        }
        clear_background(Color::from_rgba(9, 14, 25, 255));
        for i in 0..160_u32 {
            let x = ((i.wrapping_mul(7919) % 1009) as f32 / 1009.0) * area;
            let y = ((i.wrapping_mul(3571) % 997) as f32 / 997.0) * size.y;
            draw_circle(x, y, 1.0, Color::from_rgba(90, 117, 150, 105));
        }
        for tile in board.tiles() {
            let p = screen(tile.position);
            if p.x > area + zoom || p.x < -zoom || p.y < -zoom || p.y > size.y + zoom {
                continue;
            }
            if let Some((_, Some(texture))) = systems.get(&tile.id) {
                let w = zoom * 2.0;
                let h = w * texture.height() / texture.width();
                draw_texture_ex(
                    texture,
                    p.x - w / 2.0,
                    p.y - h / 2.0,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(vec2(w, h)),
                        ..Default::default()
                    },
                );
            } else {
                draw_poly(p.x, p.y, 6, zoom, 30.0, DARKGRAY);
            }
            if selected == Some(tile.position) || hover == Some(tile.position) {
                draw_poly_lines(
                    p.x,
                    p.y,
                    6,
                    zoom * 0.98,
                    30.0,
                    3.0,
                    if selected == Some(tile.position) {
                        GOLD
                    } else {
                        SKYBLUE
                    },
                );
            }
        }
        if zoom > 22.0 {
            let mut groups = BTreeMap::new();
            for unit in tactical.units.values() {
                let (system, ground) = match &unit.location {
                    Location::Space(h) => (*h, false),
                    Location::Planet { system, .. } => (*system, true),
                    Location::Cargo { .. } => continue,
                };
                *groups
                    .entry((system, ground, unit.owner, unit.kind))
                    .or_insert(0usize) += 1;
            }
            let mut slots = BTreeMap::new();
            for ((system, ground, owner, kind), count) in groups {
                let p = screen(system);
                let slot = slots.entry((system, ground)).or_insert(0usize);
                let x = p.x + ((*slot % 4) as f32 - 1.5) * zoom * 0.32;
                let y = p.y
                    + if ground { 0.30 } else { -0.30 } * zoom
                    + (*slot / 4) as f32 * zoom * 0.22;
                *slot += 1;
                if let Some(texture) = sprites.get(&(owner, kind)) {
                    let width = zoom * 0.30;
                    let height = width * texture.height() / texture.width();
                    draw_texture_ex(
                        texture,
                        x - width / 2.0,
                        y - height / 2.0,
                        WHITE,
                        DrawTextureParams {
                            dest_size: Some(vec2(width, height)),
                            ..Default::default()
                        },
                    );
                }
                if count > 1 {
                    draw_text(
                        &count.to_string(),
                        x + zoom * 0.10,
                        y + zoom * 0.10,
                        (zoom * 0.15).max(12.0),
                        GOLD,
                    );
                }
            }
        }
        draw_rectangle(area, 0.0, panel, size.y, Color::from_rgba(18, 27, 43, 255));
        draw_rectangle(area, 0.0, 2.0, size.y, Color::from_rgba(61, 97, 127, 255));
        draw_text("TWILIGHT IMPERIUM", area + 18.0, 38.0, 23.0, SKYBLUE);
        draw_text("GALAXY VIEWER", area + 18.0, 62.0, 16.0, LIGHTGRAY);
        draw_line(area + 18.0, 78.0, size.x - 18.0, 78.0, 1.0, DARKGRAY);
        if let Some(tile) = selected.and_then(|h| board.get(h)) {
            let name = systems
                .get(&tile.id)
                .map(|s| s.0.as_str())
                .unwrap_or("Unknown system");
            draw_text(&tile.id, area + 18.0, 112.0, 24.0, GOLD);
            let words: Vec<_> = name.split_whitespace().collect();
            let mut line = String::new();
            let mut y = 142.0;
            for word in words {
                let candidate = format!("{line} {word}").trim().to_owned();
                if !line.is_empty() && measure_text(&candidate, None, 20, 1.0).width > panel - 36.0
                {
                    draw_text(&line, area + 18.0, y, 20.0, WHITE);
                    y += 24.0;
                    line.clear();
                }
                if !line.is_empty() {
                    line.push(' ');
                }
                line.push_str(word);
            }
            draw_text(&line, area + 18.0, y, 20.0, WHITE);
        } else {
            draw_text("Select a system", area + 18.0, 112.0, 20.0, LIGHTGRAY);
        }
        draw_text(
            &format!(
                "Seat {} | tokens {}",
                seat + 1,
                tactical.reserves.get(&seat).unwrap_or(&0)
            ),
            area + 18.0,
            180.0,
            17.0,
            SKYBLUE,
        );
        if activation.is_some() {
            draw_text(
                if chosen_ship.is_some() {
                    "Cargo (click), M: move"
                } else {
                    "Select ship:"
                },
                area + 18.0,
                202.0,
                16.0,
                LIGHTGRAY,
            );
            let rows = if chosen_ship.is_some() {
                &passengers
            } else {
                &ships
            };
            for (index, (id, kind)) in rows.iter().enumerate() {
                draw_text(
                    &format!(
                        "{} {kind:?} #{id}",
                        if cargo.contains(id) { "[x]" } else { "[ ]" }
                    ),
                    area + 18.0,
                    228.0 + index as f32 * 25.0,
                    17.0,
                    WHITE,
                );
            }
        }
        draw_rectangle(
            area,
            size.y - 156.0,
            panel,
            156.0,
            Color::from_rgba(18, 27, 43, 255),
        );
        draw_text(&notice, area + 18.0, size.y - 137.0, 15.0, GOLD);
        for (i, hint) in [
            if game.is_some() {
                "A: activate | S: strategy"
            } else {
                "1-8: seat | A: activate"
            },
            "M: move | C: cancel | V: cards | O: Dominus Orb",
            "L: land | P: production",
            "Enter: finish movement",
            "F: fit | I: public info",
            if game.is_some() {
                "E: end | X: actions | G: agent"
            } else {
                "Right drag: pan"
            },
        ]
        .iter()
        .enumerate()
        {
            draw_text(
                hint,
                area + 18.0,
                size.y - 114.0 + i as f32 * 22.0,
                16.0,
                LIGHTGRAY,
            );
        }
        if invasion_form {
            draw_rectangle(0.0, 0.0, size.x, size.y, Color::from_rgba(8, 13, 23, 250));
            let player = game
                .as_ref()
                .map(|g| (seat + invasion_offset) % g.players.len())
                .unwrap_or(seat);
            draw_text(
                &format!("START OF INVASION | PLAYER {}", player + 1),
                32.0,
                42.0,
                28.0,
                SKYBLUE,
            );
            if let (Some(g), Some(a)) = (game.as_ref(), activation.as_ref()) {
                for (i, card) in g.invasion_cards(&tactical, a, player).iter().enumerate() {
                    draw_text(
                        &format!(
                            "{} {}",
                            if i == invasion_card_index { ">" } else { " " },
                            card.name
                        ),
                        32.0,
                        120.0 + i as f32 * 28.0,
                        20.0,
                        if i == invasion_card_index {
                            GOLD
                        } else {
                            WHITE
                        },
                    );
                }
            }
            draw_text(
                "Up/Down: card | Enter: play | D: decline",
                32.0,
                size.y - 30.0,
                20.0,
                SKYBLUE,
            );
        }
        if let Some(holder) = ceasefire_prompt {
            draw_rectangle(0.0, 0.0, size.x, size.y, Color::from_rgba(8, 13, 23, 250));
            draw_text("CEASEFIRE", 32.0, 42.0, 28.0, SKYBLUE);
            draw_text(
                &format!(
                    "Seat {} may prevent movement into the active system",
                    holder + 1
                ),
                32.0,
                120.0,
                20.0,
                GOLD,
            );
            draw_text(
                "Enter: play | D: keep the note",
                32.0,
                size.y - 30.0,
                20.0,
                SKYBLUE,
            );
        }
        if activation_cards_open {
            draw_rectangle(0.0, 0.0, size.x, size.y, Color::from_rgba(8, 13, 23, 250));
            draw_text("AFTER ACTIVATION", 32.0, 42.0, 28.0, SKYBLUE);
            if let (Some(g), Some(a)) = (game.as_ref(), activation.as_ref()) {
                let cards = g.activation_cards(&tactical, a);
                for (i, card) in cards.iter().enumerate() {
                    draw_text(
                        &format!(
                            "{} {}",
                            if i == activation_card_index { ">" } else { " " },
                            card.name
                        ),
                        32.0,
                        120.0 + i as f32 * 28.0,
                        20.0,
                        if i == activation_card_index {
                            GOLD
                        } else {
                            WHITE
                        },
                    );
                }
                if cards
                    .get(activation_card_index)
                    .is_some_and(|c| c.name.eq_ignore_ascii_case("In The Silence Of Space"))
                {
                    if let Some(h) = g
                        .silence_origins(&tactical, seat)
                        .get(activation_origin_index)
                    {
                        draw_text(
                            &format!(
                                "Ship origin: {} ({}, {})",
                                board.get(*h).map(|t| t.id.as_str()).unwrap_or(""),
                                h.q,
                                h.r
                            ),
                            32.0,
                            350.0,
                            20.0,
                            GOLD,
                        );
                    }
                }
                if cards
                    .get(activation_card_index)
                    .is_some_and(|c| c.name.eq_ignore_ascii_case("Upgrade"))
                {
                    if let Some(id) = g.upgrade_cruisers(&tactical, a).get(upgrade_index) {
                        draw_text(
                            &format!("Cruiser to replace: #{id}"),
                            32.0,
                            350.0,
                            20.0,
                            GOLD,
                        );
                    }
                }
            }
            draw_text(
                "Up/Down: card | Left/Right: target | Enter: play | Escape: close",
                32.0,
                size.y - 30.0,
                20.0,
                SKYBLUE,
            );
        }
        if let Some(b) = battle.as_ref().filter(|b| b.has_barrage_scramble()) {
            draw_rectangle(0.0, 0.0, size.x, size.y, Color::from_rgba(8, 13, 23, 250));
            draw_text("SCRAMBLE FREQUENCY", 32.0, 45.0, 28.0, SKYBLUE);
            if let Some(g) = game.as_ref() {
                for side in g.barrage_scramble_sides(b) {
                    draw_text(
                        &format!(
                            "{}: reroll {} barrage",
                            side + 1,
                            if side == 0 { "attacker" } else { "defender" }
                        ),
                        32.0,
                        100.0 + side as f32 * 28.0,
                        20.0,
                        WHITE,
                    );
                }
            }
            draw_text("D: keep rolls", 32.0, 180.0, 20.0, LIGHTGRAY);
        }
        if let Some(window) = &cannon {
            draw_rectangle(0.0, 0.0, size.x, size.y, Color::from_rgba(8, 13, 23, 248));
            draw_text(
                if bombardment_active {
                    "BOMBARDMENT"
                } else if cannon_ground.is_some() {
                    "SPACE CANNON DEFENSE"
                } else {
                    "SPACE CANNON OFFENSE"
                },
                32.0,
                42.0,
                28.0,
                SKYBLUE,
            );
            if let Some((shooter, target)) = window.participants() {
                draw_text(
                    &format!(
                        "Player {} fires at {} | {} dice | {} hits to assign",
                        shooter + 1,
                        target
                            .map(|s| format!("player {}", s + 1))
                            .unwrap_or_else(|| "an uncontrolled planet".into()),
                        window.dice_count(&tactical),
                        window.pending()
                    ),
                    32.0,
                    80.0,
                    20.0,
                    LIGHTGRAY,
                );
            }
            for (i, id) in window.targets(&tactical).iter().enumerate() {
                if let Some(unit) = tactical.units.get(id) {
                    let selected = cannon_choice == Some(*id);
                    draw_text(
                        &format!(
                            "{} {:?} #{} {}",
                            if selected { ">" } else { " " },
                            unit.kind,
                            id,
                            if unit.damaged { "damaged" } else { "" }
                        ),
                        32.0,
                        169.0 + i as f32 * 25.0,
                        18.0,
                        if selected { GOLD } else { WHITE },
                    );
                }
            }
            draw_text(
                if window.scramble_shooter().is_some() {
                    "K: play Scramble Frequency | D: keep roll"
                } else if window.pending() > 0 {
                    if game
                        .as_ref()
                        .and_then(|g| g.maneuvering_jets_card(window))
                        .is_some()
                    {
                        "Click unit | S: sustain | D: destroy | K: Maneuvering Jets"
                    } else {
                        "Click unit | S: sustain | D: destroy"
                    }
                } else {
                    if bombardment_active {
                        "R: roll bombardment"
                    } else {
                        "R: roll | D: decline"
                    }
                },
                32.0,
                size.y - 30.0,
                20.0,
                SKYBLUE,
            );
        }
        if bombard_form {
            draw_rectangle(0.0, 0.0, size.x, size.y, Color::from_rgba(8, 13, 23, 248));
            draw_text("BOMBARDMENT", 32.0, 42.0, 28.0, SKYBLUE);
            draw_text(
                "Declare a planet for each ship",
                32.0,
                80.0,
                20.0,
                LIGHTGRAY,
            );
            if let Some(a) = activation.as_ref() {
                for (i, id) in FireWindow::bombard_ships(&tactical, a.target(), seat)
                    .iter()
                    .enumerate()
                {
                    let unit = &tactical.units[id];
                    draw_text(
                        &format!(
                            "{} {:?} #{}  ->  {}",
                            if i == bombard_choice { ">" } else { " " },
                            unit.kind,
                            id,
                            bombard_orders
                                .get(id)
                                .map(String::as_str)
                                .unwrap_or("Hold fire")
                        ),
                        32.0,
                        169.0 + i as f32 * 25.0,
                        18.0,
                        if i == bombard_choice { GOLD } else { WHITE },
                    );
                }
                draw_text("Eligible planets", size.x * 0.65, 126.0, 20.0, SKYBLUE);
                for (i, planet) in FireWindow::bombard_targets(&tactical, a.target(), seat)
                    .iter()
                    .enumerate()
                {
                    draw_text(planet, size.x * 0.65, 169.0 + i as f32 * 25.0, 18.0, WHITE);
                }
            }
            draw_text(
                "Up/Down: ship | Left/Right: planet | Space: toggle | Enter: confirm | D: decline",
                32.0,
                size.y - 30.0,
                20.0,
                SKYBLUE,
            );
        }
        if let Some(b) = &battle {
            draw_rectangle(0.0, 0.0, size.x, size.y, Color::from_rgba(8, 13, 23, 242));
            draw_text(
                if ground_battle.is_some() {
                    "GROUND COMBAT"
                } else {
                    "SPACE COMBAT"
                },
                32.0,
                42.0,
                28.0,
                SKYBLUE,
            );
            draw_text(&format!("Round {}", b.round()), 32.0, 74.0, 20.0, LIGHTGRAY);
            if let Some((side, destination)) = b.announced_retreat() {
                draw_text(
                    &format!(
                        "{} announced retreat to {}, {}",
                        if side == 0 { "Attacker" } else { "Defender" },
                        destination.q,
                        destination.r
                    ),
                    32.0,
                    101.0,
                    17.0,
                    SKYBLUE,
                );
            }
            for side in 0..2 {
                let x = size.x * 0.5 * side as f32 + 32.0;
                draw_text(
                    &format!(
                        "{} | hits to assign: {}",
                        if side == 0 { "Attacker" } else { "Defender" },
                        b.pending(side).unwrap_or(0)
                    ),
                    x,
                    126.0,
                    20.0,
                    GOLD,
                );
                if let Some(units) = b.side(side) {
                    for (row, (id, unit)) in units.iter().enumerate() {
                        let y = 169.0 + row as f32 * 25.0;
                        let selected =
                            battle_choice == Some((side, *id)) || ambush_selection.contains(id);
                        draw_text(
                            &format!(
                                "{} {} {} | {}+ {}",
                                if selected { ">" } else { " " },
                                tactical
                                    .units
                                    .get(id)
                                    .map(|u| format!("{:?}", u.kind))
                                    .unwrap_or_default(),
                                id,
                                b.hit_threshold(side, *id)
                                    .unwrap_or(i16::from(unit.hits_on)),
                                if unit.damaged { "damaged" } else { "" }
                            ),
                            x,
                            y,
                            17.0,
                            if selected { GOLD } else { WHITE },
                        );
                    }
                }
            }
            let hint = if b.harrow_ready() {
                "H: select Harrow ships | D: decline"
            } else if b.ambush_side().is_some() {
                "Ambush | Click up to 2 cruisers or destroyers | R: roll | D: decline"
            } else if b.barrage_pending() {
                "R: roll anti-fighter barrage | K: cards"
            } else if b.sustain_reaction().is_some() {
                "K: sustain reaction cards | D: continue"
            } else if b.retreat_is_forced() {
                "Rout: T to choose mandatory retreat destination"
            } else if b.retreat_stage().is_some() {
                "T: choose retreat | D: decline retreat | K: cards"
            } else if b.outcome() != Outcome::Ongoing {
                if (0..2).any(|side| b.salvage_opponent(side).is_some()) && game.is_some() {
                    "Enter: resolve battle | K: cards"
                } else {
                    "Enter: resolve battle"
                }
            } else if game
                .as_ref()
                .is_some_and(|g| (0..2).any(|s| g.can_use_munitions(&tactical, b, s)))
            {
                "U: Munitions Reserves (2 trade goods) | R: roll | K: cards"
            } else if b.pending(0) != Some(0) || b.pending(1) != Some(0) {
                "Click unit | S: sustain | D: destroy | K: cards"
            } else {
                "R: roll combat dice | K: cards"
            };
            draw_text(hint, 32.0, size.y - 30.0, 20.0, SKYBLUE);
            if let Some(side) = magen_input {
                draw_rectangle(0.0, 0.0, size.x, size.y, Color::from_rgba(8, 13, 23, 250));
                draw_text(
                    "MAGEN DEFENSE GRID | OPENING HIT",
                    32.0,
                    42.0,
                    28.0,
                    SKYBLUE,
                );
                if let Some(id) = b.magen_target() {
                    draw_text(
                        &format!("Unit #{id} receives the hit"),
                        32.0,
                        110.0,
                        20.0,
                        WHITE,
                    );
                    draw_text(
                        if b.magen_can_sustain() {
                            "Enter: destroy | S: sustain"
                        } else {
                            "Enter: destroy"
                        },
                        32.0,
                        size.y - 30.0,
                        20.0,
                        SKYBLUE,
                    );
                } else {
                    for (i, id) in b.magen_targets().iter().enumerate() {
                        draw_text(
                            &format!(
                                "{} Side {} | unit #{id}",
                                if i == magen_cursor { ">" } else { " " },
                                2 - side
                            ),
                            32.0,
                            100.0 + i as f32 * 27.0,
                            20.0,
                            if i == magen_cursor { GOLD } else { WHITE },
                        );
                    }
                    draw_text(
                        "Up/Down: select | Enter: target",
                        32.0,
                        size.y - 30.0,
                        20.0,
                        SKYBLUE,
                    );
                }
            } else if let Some((side, threshold)) = courageous_offer {
                draw_rectangle(0.0, 0.0, size.x, size.y, Color::from_rgba(8, 13, 23, 250));
                draw_text("COURAGEOUS TO THE END", 32.0, 42.0, 28.0, SKYBLUE);
                draw_text(
                    &format!(
                        "Player {} | Roll 2 dice, hitting on {threshold}+",
                        b.owner(side).unwrap_or(0) + 1
                    ),
                    32.0,
                    105.0,
                    22.0,
                    WHITE,
                );
                draw_text(
                    "Enter: play card | D: decline",
                    32.0,
                    size.y - 30.0,
                    20.0,
                    SKYBLUE,
                );
            } else if let Some(side) = courageous_target {
                draw_rectangle(0.0, 0.0, size.x, size.y, Color::from_rgba(8, 13, 23, 250));
                draw_text(
                    "COURAGEOUS TO THE END | DESTROY A SHIP",
                    32.0,
                    42.0,
                    28.0,
                    SKYBLUE,
                );
                if let Some(units) = b.side(side) {
                    for (i, id) in units.keys().enumerate() {
                        let kind = tactical
                            .units
                            .get(id)
                            .map_or_else(|| "Ship".into(), |u| format!("{:?}", u.kind));
                        draw_text(
                            &format!(
                                "{} {kind} #{id}",
                                if i == assault_cursor { ">" } else { " " }
                            ),
                            32.0,
                            100.0 + i as f32 * 27.0,
                            20.0,
                            if i == assault_cursor { GOLD } else { WHITE },
                        );
                    }
                }
                draw_text(
                    "Up/Down: select | Enter: destroy",
                    32.0,
                    size.y - 30.0,
                    20.0,
                    SKYBLUE,
                );
            } else if let Some((side, units)) = assault_input.as_ref() {
                draw_rectangle(0.0, 0.0, size.x, size.y, Color::from_rgba(8, 13, 23, 250));
                draw_text("ASSAULT CANNON | DESTROY A SHIP", 32.0, 42.0, 28.0, SKYBLUE);
                for (i, id) in units.iter().enumerate() {
                    let kind = tactical
                        .units
                        .get(id)
                        .map_or_else(|| "Ship".into(), |u| format!("{:?}", u.kind));
                    draw_text(
                        &format!(
                            "{} Side {} | {kind} #{id}",
                            if i == assault_cursor { ">" } else { " " },
                            2 - side
                        ),
                        32.0,
                        100.0 + i as f32 * 27.0,
                        20.0,
                        if i == assault_cursor { GOLD } else { WHITE },
                    );
                }
                draw_text(
                    "Up/Down: select | Enter: destroy",
                    32.0,
                    size.y - 30.0,
                    20.0,
                    SKYBLUE,
                );
            } else if let Some((side, units)) = duranium_input.as_ref() {
                draw_rectangle(0.0, 0.0, size.x, size.y, Color::from_rgba(8, 13, 23, 250));
                draw_text("DURANIUM ARMOR | REPAIR A UNIT", 32.0, 42.0, 28.0, SKYBLUE);
                for (i, id) in units.iter().enumerate() {
                    draw_text(
                        &format!(
                            "{} Side {} | unit #{id}",
                            if i == duranium_cursor { ">" } else { " " },
                            side + 1
                        ),
                        32.0,
                        100.0 + i as f32 * 27.0,
                        20.0,
                        if i == duranium_cursor { GOLD } else { WHITE },
                    );
                }
                draw_text(
                    "Up/Down: select | Enter: repair",
                    32.0,
                    size.y - 30.0,
                    20.0,
                    SKYBLUE,
                );
            } else if yin_agent_input && b.yin_agent().is_some() {
                draw_rectangle(0.0, 0.0, size.x, size.y, Color::from_rgba(8, 13, 23, 250));
                draw_text("YIN AGENT | BROTHER MILOR", 32.0, 42.0, 28.0, SKYBLUE);
                if let (Some(g), Some((_, side, kind, _))) = (game.as_ref(), b.yin_agent()) {
                    draw_text(
                        &format!(
                            "Place {} {kind:?} for {}?",
                            g.yin_agent_capacity(&tactical, b),
                            b.owner(*side).map_or_else(
                                || "the combatant".into(),
                                |s| format!("player {}", s + 1)
                            )
                        ),
                        32.0,
                        110.0,
                        20.0,
                        WHITE,
                    );
                }
                draw_text(
                    "Enter: exhaust and place | D: decline",
                    32.0,
                    size.y - 30.0,
                    20.0,
                    SKYBLUE,
                );
            } else if kuuasi_input && b.kuuasi_pending().is_some() {
                draw_rectangle(0.0, 0.0, size.x, size.y, Color::from_rgba(8, 13, 23, 250));
                draw_text(
                    if kuuasi_fleet {
                        "OVERWING ZETA | FLEET LIMIT"
                    } else {
                        "KUUASI AUN JALATAI | OVERWING ZETA"
                    },
                    32.0,
                    42.0,
                    28.0,
                    SKYBLUE,
                );
                if let Some(g) = game.as_ref() {
                    let picks: Vec<_> = kuuasi_selection.iter().copied().collect();
                    let labels: Vec<(String, bool)> = if kuuasi_fleet {
                        g.kuuasi_fleet_choices(&tactical, b, &picks)
                            .unwrap_or_default()
                            .0
                            .iter()
                            .map(|id| {
                                let kind = tactical
                                    .units
                                    .get(id)
                                    .map(|u| format!("{:?}", u.kind))
                                    .unwrap_or_default();
                                (format!("Return {kind} #{id}"), kuuasi_returns.contains(id))
                            })
                            .collect()
                    } else {
                        g.kuuasi_options(&tactical, b)
                            .iter()
                            .enumerate()
                            .map(|(i, (kind, source))| {
                                (
                                    match source {
                                        Some(id) => {
                                            format!("{kind:?} | return ship #{id} from board")
                                        }
                                        None => format!("{kind:?} | reinforcements"),
                                    },
                                    kuuasi_selection.contains(&i),
                                )
                            })
                            .collect()
                    };
                    let start = kuuasi_cursor.saturating_sub(15);
                    for (i, (label, selected)) in labels.iter().enumerate().skip(start).take(19) {
                        draw_text(
                            &format!(
                                "{} [{}] {label}",
                                if i == kuuasi_cursor { ">" } else { " " },
                                if *selected { "x" } else { " " }
                            ),
                            32.0,
                            100.0 + (i - start) as f32 * 27.0,
                            20.0,
                            if i == kuuasi_cursor { GOLD } else { WHITE },
                        );
                    }
                }
                draw_text(
                    "Up/Down: select | Space: toggle | Enter: confirm | D: decline | Esc: back",
                    32.0,
                    size.y - 30.0,
                    20.0,
                    SKYBLUE,
                );
            } else if sol_input && b.sol_reinforcement().is_some() {
                draw_rectangle(0.0, 0.0, size.x, size.y, Color::from_rgba(8, 13, 23, 250));
                draw_text("SOL COMMANDER | CLAIRE GIBSON", 32.0, 42.0, 28.0, SKYBLUE);
                if let Some((_, _, planet)) = b.sol_reinforcement() {
                    draw_text(
                        &format!("Place 1 infantry on {planet}?"),
                        32.0,
                        110.0,
                        20.0,
                        WHITE,
                    );
                }
                draw_text(
                    "S: place infantry | D: decline",
                    32.0,
                    size.y - 30.0,
                    20.0,
                    SKYBLUE,
                );
            } else if let Some(side) = b.devotion_side() {
                draw_rectangle(0.0, 0.0, size.x, size.y, Color::from_rgba(8, 13, 23, 250));
                draw_text("YIN DEVOTION", 32.0, 42.0, 28.0, SKYBLUE);
                draw_text("Sacrifice a ship", 32.0, 126.0, 20.0, GOLD);
                draw_text("Assign a hit to", size.x * 0.5 + 32.0, 126.0, 20.0, GOLD);
                for (row, id) in b.devotion_ships(&tactical).iter().enumerate() {
                    let selected = devotion_sacrifice == Some(*id);
                    let kind = tactical
                        .units
                        .get(id)
                        .map(|u| format!("{:?}", u.kind))
                        .unwrap_or_default();
                    draw_text(
                        &format!("{} {kind} #{id}", if selected { ">" } else { " " }),
                        32.0,
                        169.0 + row as f32 * 25.0,
                        18.0,
                        if selected { GOLD } else { WHITE },
                    );
                }
                if let Some(units) = b.side(1 - side) {
                    for (row, id) in units.keys().enumerate() {
                        let selected = devotion_target_choice == Some(*id);
                        let kind = tactical
                            .units
                            .get(id)
                            .map(|u| format!("{:?}", u.kind))
                            .unwrap_or_default();
                        draw_text(
                            &format!("{} {kind} #{id}", if selected { ">" } else { " " }),
                            size.x * 0.5 + 32.0,
                            169.0 + row as f32 * 25.0,
                            18.0,
                            if selected { GOLD } else { WHITE },
                        );
                    }
                }
                draw_text(
                    "Click both ships | Enter: confirm | D: decline",
                    32.0,
                    size.y - 30.0,
                    20.0,
                    SKYBLUE,
                );
            } else if let Some((_, id)) = b.devotion_target() {
                draw_rectangle(0.0, 0.0, size.x, size.y, Color::from_rgba(8, 13, 23, 250));
                draw_text("YIN DEVOTION HIT", 32.0, 42.0, 28.0, SKYBLUE);
                draw_text(&format!("Ship #{id}"), 32.0, 100.0, 20.0, WHITE);
                draw_text(
                    "S: sustain damage | D: destroy",
                    32.0,
                    size.y - 30.0,
                    20.0,
                    SKYBLUE,
                );
            } else if harrow_picker && b.harrow_ready() {
                draw_rectangle(0.0, 0.0, size.x, size.y, Color::from_rgba(8, 13, 23, 250));
                draw_text("HARROW", 32.0, 42.0, 28.0, SKYBLUE);
                for (i, (id, ability)) in b.harrow_weapons().iter().enumerate() {
                    draw_text(
                        &format!(
                            "{} Ship #{id} | Bombardment {} (x{})",
                            if harrow_selection.contains(id) {
                                ">"
                            } else {
                                " "
                            },
                            ability.hits_on,
                            ability.dice
                        ),
                        32.0,
                        169.0 + i as f32 * 25.0,
                        18.0,
                        if harrow_selection.contains(id) {
                            GOLD
                        } else {
                            WHITE
                        },
                    );
                }
                draw_text(
                    "Click: toggle | R: roll | D: decline",
                    32.0,
                    size.y - 30.0,
                    20.0,
                    SKYBLUE,
                );
            }
            if retreat_picker {
                draw_rectangle(0.0, 0.0, size.x, size.y, Color::from_rgba(8, 13, 23, 250));
                draw_text("RETREAT DESTINATION", 32.0, 42.0, 28.0, SKYBLUE);
                if let Some(side) = b.retreat_stage() {
                    for (i, h) in b
                        .retreat_destinations(&tactical, &board, side)
                        .iter()
                        .enumerate()
                    {
                        let name = board.get(*h).map(|t| t.id.as_str()).unwrap_or("");
                        draw_text(
                            &format!(
                                "{} System {} ({}, {})",
                                if i == retreat_index { ">" } else { " " },
                                name,
                                h.q,
                                h.r
                            ),
                            32.0,
                            169.0 + i as f32 * 25.0,
                            18.0,
                            if i == retreat_index { GOLD } else { WHITE },
                        );
                    }
                }
                draw_text(
                    "Up/Down: select | Enter: announce | Escape: close",
                    32.0,
                    size.y - 30.0,
                    20.0,
                    SKYBLUE,
                );
            }
        }
        if combat_menu {
            draw_rectangle(0.0, 0.0, size.x, size.y, Color::from_rgba(8, 13, 23, 250));
            draw_text("COMBAT ACTION CARDS", 32.0, 45.0, 28.0, SKYBLUE);
            if combat_cards.is_empty() {
                draw_text(
                    "No cards available in this window",
                    32.0,
                    120.0,
                    20.0,
                    LIGHTGRAY,
                );
            }
            for (i, (_, _, label)) in combat_cards.iter().enumerate() {
                draw_text(label, 32.0, 125.0 + i as f32 * 28.0, 20.0, WHITE);
            }
            draw_text(
                "Click a card | Escape: close",
                32.0,
                size.y - 30.0,
                20.0,
                SKYBLUE,
            );
        }
        if let Some((side, _)) = skilled_retreat.as_ref() {
            draw_rectangle(0.0, 0.0, size.x, size.y, Color::from_rgba(8, 13, 23, 250));
            draw_text("SKILLED RETREAT", 32.0, 45.0, 28.0, SKYBLUE);
            if let Some(b) = battle.as_ref() {
                for (i, h) in b
                    .skilled_retreat_destinations(&tactical, &board, *side)
                    .iter()
                    .enumerate()
                {
                    let name = board.get(*h).map(|t| t.id.as_str()).unwrap_or("");
                    draw_text(
                        &format!(
                            "{} System {} ({}, {})",
                            if i == skilled_destination { ">" } else { " " },
                            name,
                            h.q,
                            h.r
                        ),
                        32.0,
                        110.0 + i as f32 * 25.0,
                        18.0,
                        if i == skilled_destination {
                            GOLD
                        } else {
                            WHITE
                        },
                    );
                }
            }
            draw_text(
                "Up/Down: select | Enter: retreat | Escape: cancel",
                32.0,
                size.y - 30.0,
                20.0,
                SKYBLUE,
            );
        }
        if let Some(side) = thalnos_offer {
            draw_rectangle(
                20.0,
                size.y - 75.0,
                size.x - 40.0,
                55.0,
                Color::from_rgba(8, 13, 23, 245),
            );
            draw_text(
                &format!(
                    "{}: Crown of Thalnos | K: select dice | D: decline",
                    if side == 0 { "Attacker" } else { "Defender" }
                ),
                32.0,
                size.y - 40.0,
                20.0,
                GOLD,
            );
        }
        if let Some((side, alias)) = fire_team.as_ref() {
            draw_rectangle(0.0, 0.0, size.x, size.y, Color::from_rgba(8, 13, 23, 250));
            draw_text(
                if alias == "@thalnos" {
                    "CROWN OF THALNOS"
                } else {
                    "FIRE TEAM"
                },
                32.0,
                45.0,
                28.0,
                SKYBLUE,
            );
            if let Some(dice) = battle.as_ref().and_then(|b| {
                if alias == "@thalnos" {
                    b.thalnos_dice(*side)
                } else {
                    b.fire_team_dice(*side)
                }
            }) {
                for (i, die) in dice.iter().enumerate() {
                    draw_text(
                        &format!(
                            "{} [{}] Die {}  |  {}  |  {}+  |  {}",
                            if i == fire_team_cursor { ">" } else { " " },
                            if fire_team_selected.contains(&i) {
                                "x"
                            } else {
                                " "
                            },
                            i + 1,
                            die.value,
                            die.threshold,
                            if die.hit() { "hit" } else { "miss" }
                        ),
                        32.0,
                        110.0 + i as f32 * 25.0,
                        18.0,
                        if i == fire_team_cursor { GOLD } else { WHITE },
                    );
                }
            }
            draw_text(
                "Up/Down: select | Space: toggle | Enter: reroll | Escape: cancel",
                32.0,
                size.y - 30.0,
                20.0,
                SKYBLUE,
            );
        }
        if let Some(side) = munitions_side {
            draw_rectangle(0.0, 0.0, size.x, size.y, Color::from_rgba(8, 13, 23, 250));
            draw_text("MUNITIONS RESERVES", 32.0, 45.0, 28.0, SKYBLUE);
            if let Some(dice) = battle.as_ref().and_then(|b| b.munitions_dice(side)) {
                for (i, die) in dice.iter().enumerate() {
                    draw_text(
                        &format!(
                            "{} [{}] Die {} | {} | {}+ | {}",
                            if i == fire_team_cursor { ">" } else { " " },
                            if fire_team_selected.contains(&i) {
                                "x"
                            } else {
                                " "
                            },
                            i + 1,
                            die.value,
                            die.threshold,
                            if die.hit() { "hit" } else { "miss" }
                        ),
                        32.0,
                        110.0 + i as f32 * 25.0,
                        18.0,
                        if i == fire_team_cursor { GOLD } else { WHITE },
                    );
                }
            }
            draw_text(
                "Up/Down: select | Space: toggle | Enter: reroll | D: keep all",
                32.0,
                size.y - 30.0,
                20.0,
                SKYBLUE,
            );
        }
        if let (Some(g), Some(b)) = (game.as_ref(), battle.as_ref()) {
            indoctrination.draw(g, &tactical, b);
        }
        if landing {
            draw_rectangle(0.0, 0.0, size.x, size.y, Color::from_rgba(8, 13, 23, 242));
            draw_text("PLANETARY LANDING", 32.0, 42.0, 28.0, SKYBLUE);
            draw_text(
                "Select planet and ground forces",
                32.0,
                80.0,
                20.0,
                LIGHTGRAY,
            );
            for (i, planet) in landing_planets.iter().enumerate() {
                draw_text(
                    &format!(
                        "{} {planet}",
                        if landing_planet.as_ref() == Some(planet) {
                            ">"
                        } else {
                            " "
                        }
                    ),
                    32.0,
                    169.0 + i as f32 * 25.0,
                    20.0,
                    GOLD,
                );
            }
            for (i, (id, kind)) in landing_cargo.iter().enumerate() {
                draw_text(
                    &format!(
                        "{} {kind:?} #{id}",
                        if landing_units.contains(id) {
                            "[x]"
                        } else {
                            "[ ]"
                        }
                    ),
                    32.0,
                    169.0 + (i + landing_planets.len()) as f32 * 25.0,
                    18.0,
                    WHITE,
                );
            }
            draw_text(
                "M: land selected units | L: close",
                32.0,
                size.y - 30.0,
                20.0,
                SKYBLUE,
            );
        }
        if production_open {
            draw_rectangle(0.0, 0.0, size.x, size.y, Color::from_rgba(8, 13, 23, 250));
            draw_text("TACTICAL PRODUCTION", 32.0, 42.0, 28.0, SKYBLUE);
            let target = activation.as_ref().map(|a| a.target());
            let capacity = target
                .map(|h| tactical.production_capacity(seat, h))
                .unwrap_or(0)
                + if war_machine_selected { 4 } else { 0 };
            let count: u32 = order.units.values().map(|&n| u32::from(n)).sum();
            let halves: u32 = order
                .units
                .iter()
                .map(|(&k, &n)| {
                    tactical
                        .production
                        .profiles
                        .get(&(seat, k))
                        .map(|p| u32::from(p.cost_halves) * u32::from(n))
                        .unwrap_or(0)
                })
                .sum();
            let cost = if order.hacan_hero {
                0
            } else {
                ((halves + 1) / 2)
                    .saturating_sub(u32::from(tactical.production.sarween.contains(&seat)))
                    .saturating_sub(u32::from(war_machine_selected))
            };
            draw_text(
                &format!(
                    "Units {count}/{capacity} | Cost {cost} | Goods {}",
                    order.trade_goods
                ),
                32.0,
                80.0,
                20.0,
                GOLD,
            );
            for (column, title) in [
                "Units (+ left / - right)",
                "Exhaust planets",
                "Ground destination",
            ]
            .iter()
            .enumerate()
            {
                draw_text(
                    title,
                    size.x / 3.0 * column as f32 + 32.0,
                    132.0,
                    19.0,
                    SKYBLUE,
                );
            }
            for (i, kind) in build_kinds.iter().enumerate() {
                let n = order.units.get(kind).copied().unwrap_or(0);
                draw_text(
                    &format!("{kind:?}  x{n}"),
                    32.0,
                    171.0 + i as f32 * 28.0,
                    18.0,
                    WHITE,
                );
            }
            for (i, planet) in pay_planets.iter().enumerate() {
                draw_text(
                    &format!(
                        "{} {planet}",
                        if order.pay_planets.contains(planet) {
                            "[x]"
                        } else {
                            "[ ]"
                        }
                    ),
                    size.x / 3.0 + 32.0,
                    171.0 + i as f32 * 28.0,
                    18.0,
                    WHITE,
                );
            }
            for (i, planet) in build_planets.iter().enumerate() {
                draw_text(
                    &format!(
                        "{} {planet}",
                        if order.planet.as_ref() == Some(planet) {
                            ">"
                        } else {
                            " "
                        }
                    ),
                    size.x * 2.0 / 3.0 + 32.0,
                    171.0 + i as f32 * 28.0,
                    18.0,
                    GOLD,
                );
            }
            draw_text(&notice, 32.0, size.y - 58.0, 18.0, GOLD);
            let production_hint = if game
                .as_ref()
                .and_then(|g| g.war_machine_card(seat))
                .is_some()
            {
                if war_machine_selected {
                    "W: War Machine [ON] | Up/Down: goods | Enter: produce"
                } else {
                    "W: War Machine [OFF] | Up/Down: goods | Enter: produce"
                }
            } else {
                "Up/Down: trade goods | Enter: produce | Escape: close"
            };
            let production_hint = if game.as_ref().is_some_and(|g| g.can_use_hacan_hero(seat)) {
                format!(
                    "H: Hacan hero [{}] | {production_hint}",
                    if order.hacan_hero { "ON" } else { "OFF" }
                )
            } else {
                production_hint.into()
            };
            draw_text(&production_hint, 32.0, size.y - 30.0, 20.0, SKYBLUE);
        }
        if let Some(g) = game
            .as_ref()
            .filter(|_| ceasefire_prompt.is_none() && cannon.is_none())
        {
            play.draw(g, &tactical, &board);
        }
        if feedback_frames > 0 {
            draw_text(&save_feedback, 32.0, 92.0, 20.0, GOLD);
        }
        if invasion_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Invasion smoke test needs a game");
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                play = play_ui::PlayUi::default();
                let owner = g.turns.active();
                if empyrean_hero_smoke {
                    g.players[owner].faction = "empyrean".into();
                    g.players[owner]
                        .scored_public
                        .extend(["a".into(), "b".into(), "c".into()]);
                }
                if letnev_hero_smoke {
                    g.players[owner].faction = "letnev".into();
                    g.players[owner]
                        .scored_public
                        .extend(["a".into(), "b".into(), "c".into()]);
                }
                if nomad_hero_smoke {
                    g.players[owner].faction = "nomad".into();
                    g.players[owner]
                        .scored_public
                        .extend(["a".into(), "b".into(), "c".into()]);
                }
                let target = tactical
                    .units
                    .values()
                    .find_map(|u| match u.location {
                        Location::Space(h) if u.owner == owner && u.kind.is_ship() => Some(h),
                        _ => None,
                    })
                    .unwrap();
                g.players[owner].actions.push(ti4_core::game::Card {
                    alias: "blitz".into(),
                    name: "Blitz".into(),
                    text: String::new(),
                    points: 0,
                    phase: String::new(),
                    source: "base".into(),
                });
                let mut a = g.activate(&mut tactical, &board, target).unwrap();
                a.begin_resolution();
                activation = Some(a);
                seat = owner;
                space_ready = true;
                activation_locked = true;
            }
            if frames == 3 {
                assert!(invasion_form, "Invasion card form must be visible");
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-invasion-card-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if munitions_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Munitions smoke test needs a game");
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                g.players[0].faction = "letnev".into();
                tactical.production.trade_goods.insert(0, 2);
                let system = board.tiles().next().unwrap().position;
                let mut ship = tactical
                    .units
                    .values()
                    .find(|u| u.kind.is_ship())
                    .unwrap()
                    .clone();
                tactical.units.clear();
                ship.kind = Kind::Cruiser;
                ship.location = Location::Space(system);
                ship.combat_hits_on = 8;
                ship.combat_dice = 1;
                ship.id = 1;
                ship.owner = 0;
                tactical.units.insert(1, ship.clone());
                ship.id = 2;
                ship.owner = 1;
                tactical.units.insert(2, ship);
                let mut b = Battle::space(&tactical, system, 0).unwrap().unwrap();
                b.decline_retreat(1).unwrap();
                b.decline_retreat(0).unwrap();
                g.use_munitions(&mut tactical, &mut b, 0).unwrap();
                b.roll([&[3], &[4]], [0, 0]).unwrap();
                battle = Some(b);
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-munitions-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if censure_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Censure smoke test needs a game");
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let card = g
                    .agenda
                    .deck
                    .iter()
                    .find(|c| c.alias == "censure")
                    .unwrap()
                    .clone();
                g.agenda.laws.push(ti4_core::agenda::Law {
                    card,
                    target: "player:0".into(),
                });
                g.players[0].faction = "sol".into();
                g.players[0].actions.push(ti4_core::game::Card {
                    alias: "spy".into(),
                    name: "Spy".into(),
                    text: String::new(),
                    points: 0,
                    phase: String::new(),
                    source: "base".into(),
                });
                human = Some(0);
                play = play_ui::PlayUi::default();
                play.human = human;
                play.show_components();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-censure-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if research_card_smoke
            || divert_funding_smoke
            || scuttle_smoke
            || plague_smoke
            || repeal_smoke
            || expedition_smoke
        {
            frames += 1;
            if frames == 1 {
                let g = game
                    .as_mut()
                    .expect("Research card smoke test needs a game");
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let (alias, name) = if expedition_smoke {
                    let key = tactical
                        .planet_owners
                        .iter()
                        .find(|(_, &owner)| owner == 0)
                        .unwrap()
                        .0
                        .clone();
                    tactical.planet_info.get_mut(&key).unwrap().trait_name =
                        Some("CULTURAL".into());
                    ("arch_expedition", "Archaeological Expedition")
                } else if repeal_smoke {
                    let card = g
                        .agenda
                        .deck
                        .iter()
                        .find(|c| c.alias == "conventions")
                        .unwrap()
                        .clone();
                    g.agenda.laws.push(ti4_core::agenda::Law {
                        card,
                        target: "for".into(),
                    });
                    ("repeal", "Repeal Law")
                } else if divert_funding_smoke {
                    if tactical.divert_funding_returns(0).is_empty() {
                        tactical.gain_technology(0, "st").unwrap();
                    }
                    ("divert_funding", "Divert Funding")
                } else if plague_smoke {
                    ("plague", "Plague")
                } else if scuttle_smoke {
                    ("scuttle", "Scuttle")
                } else {
                    ("f_researched", "Focused Research")
                };
                g.players[0].actions.push(ti4_core::game::Card {
                    alias: alias.into(),
                    name: name.into(),
                    text: String::new(),
                    points: 0,
                    phase: String::new(),
                    source: "base".into(),
                });
                human = Some(0);
                play = play_ui::PlayUi::default();
                play.human = human;
                play.show_component(alias.into());
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                let filename = if expedition_smoke {
                    "rust-expedition-smoke.png"
                } else if repeal_smoke {
                    "rust-repeal-smoke.png"
                } else if divert_funding_smoke {
                    "rust-divert-funding-smoke.png"
                } else if plague_smoke {
                    "rust-plague-smoke.png"
                } else if scuttle_smoke {
                    "rust-scuttle-smoke.png"
                } else {
                    "rust-research-card-smoke.png"
                };
                get_screen_data().export_png(&directory.join(filename).to_string_lossy());
                std::process::exit(0);
            }
        }
        if indoctrination_smoke {
            frames += 1;
            if frames == 1 {
                let g = game
                    .as_mut()
                    .expect("Indoctrination smoke test needs a game");
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                g.players[0].faction = "yin".into();
                tactical.production.trade_goods.insert(0, 3);
                let h = board
                    .tiles()
                    .map(|t| t.position)
                    .find(|h| {
                        !tactical
                            .units
                            .values()
                            .any(|u| u.kind.is_ship() && u.location == Location::Space(*h))
                    })
                    .unwrap();
                let mut infantry = tactical
                    .units
                    .values()
                    .find(|u| u.kind == Kind::Infantry)
                    .unwrap()
                    .clone();
                tactical.units.clear();
                infantry.location = Location::Planet {
                    system: h,
                    planet: "test".into(),
                };
                infantry.id = 1;
                infantry.owner = 0;
                tactical.units.insert(1, infantry.clone());
                infantry.id = 2;
                infantry.owner = 1;
                tactical.units.insert(2, infantry);
                battle = Battle::ground(&tactical, h, "test", 0).unwrap();
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-indoctrination-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if umbat_smoke {
            frames += 1;
            if frames == 1 {
                use ti4_core::{game::Component, resolution::ResolutionDecision};
                let g = game.as_mut().expect("Umbat smoke test requires a game");
                while let Some((seat, cards)) = g.starting_secret_choice() {
                    let alias = cards[0].alias.clone();
                    g.choose_starting_secret(seat, &alias).unwrap();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let seat = g.turns.active();
                g.players[seat].faction = "muaat".into();
                let system = board
                    .tiles()
                    .find(|t| !board.is_home_system(t.position))
                    .unwrap()
                    .position;
                let mut ship = tactical
                    .units
                    .values()
                    .find(|u| u.owner == seat && u.kind.is_ship())
                    .unwrap()
                    .clone();
                ship.id = 10000;
                ship.kind = Kind::WarSun;
                ship.location = Location::Space(system);
                tactical.units.insert(ship.id, ship);
                g.component(&mut tactical, &board, Component::MuaatAgent)
                    .unwrap();
                g.resolve_choice(
                    &mut tactical,
                    &board,
                    seat,
                    ResolutionDecision::Player(seat),
                )
                .unwrap();
                g.resolve_choice(
                    &mut tactical,
                    &board,
                    seat,
                    ResolutionDecision::System(system),
                )
                .unwrap();
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-umbat-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if pillage_smoke || mentak_agent_smoke {
            frames += 1;
            if frames == 1 {
                use ti4_core::{game::TradeOffer, tactical::Location};
                let g = game.as_mut().expect("Pillage smoke test needs a game");
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let victim = g.turns.active();
                let mentak = (victim + 1) % g.players.len();
                let partner = (victim + 2) % g.players.len();
                g.players[victim].faction = "hacan".into();
                g.players[mentak].faction = "mentak".into();
                let system = tactical
                    .planet_owners
                    .iter()
                    .find(|(_, &s)| s == victim)
                    .unwrap()
                    .0
                     .0;
                let ship = tactical
                    .units
                    .values_mut()
                    .find(|u| {
                        u.owner == mentak
                            && u.kind.is_ship()
                            && matches!(u.location, Location::Space(_))
                    })
                    .unwrap();
                ship.location = Location::Space(system);
                tactical.production.trade_goods.insert(victim, 3);
                tactical.production.trade_goods.insert(partner, 3);
                g.players[victim].commodities = 1;
                g.trade(
                    &mut tactical,
                    &board,
                    TradeOffer {
                        partner,
                        give_goods: 1,
                        take_goods: 1,
                        ..Default::default()
                    },
                )
                .unwrap();
                if mentak_agent_smoke {
                    g.resolve_pillage(&mut tactical, mentak, victim, Some(true))
                        .unwrap();
                }
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join(if mentak_agent_smoke {
                            "rust-mentak-agent-smoke.png"
                        } else {
                            "rust-pillage-smoke.png"
                        })
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if peace_accords_smoke {
            frames += 1;
            if frames == 1 {
                use ti4_core::game::Choice;
                let g = game
                    .as_mut()
                    .expect("Peace Accords smoke test needs a game");
                for card in [2, 1, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                g.turns.use_strategy(1, false).unwrap();
                g.end_turn(&mut tactical).unwrap();
                let seat = g.turns.active();
                g.players[seat].faction = "xxcha".into();
                let target = tactical
                    .planet_info
                    .keys()
                    .find(|(h, _)| {
                        board.get(*h).is_some_and(|t| t.id != "18")
                            && tactical
                                .planet_info
                                .keys()
                                .any(|(other, _)| h.neighbors().contains(other))
                    })
                    .unwrap()
                    .clone();
                let origin = tactical
                    .planet_info
                    .keys()
                    .find(|(h, _)| target.0.neighbors().contains(h))
                    .unwrap()
                    .clone();
                tactical.planet_owners.insert(origin, seat);
                g.start_strategy(&tactical, 2).unwrap();
                g.resolve(
                    &mut tactical,
                    Choice::Diplomacy {
                        system: None,
                        ready: vec![],
                    },
                    &board,
                )
                .unwrap();
                assert_eq!(g.pending_peace_accords(), Some(seat));
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-peace-accords-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if turn_note_smoke {
            frames += 1;
            if frames == 1 {
                use ti4_core::promissory::{Kind, Note};
                let g = game.as_mut().expect("Turn note smoke test needs a game");
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let current = g.turns.active();
                let owner = (current + 1) % g.players.len();
                let holder = (current + 2) % g.players.len();
                g.notes.push(Note {
                    kind: Kind::MilitarySupport,
                    owner,
                    holder,
                    in_play: false,
                    attached_planet: None,
                });
                let card = g.turns.cards(current).unwrap()[0];
                g.turns.use_strategy(card, false).unwrap();
                g.end_turn(&mut tactical).unwrap();
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-turn-note-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if cybernetic_smoke {
            frames += 1;
            if frames == 1 {
                use ti4_core::promissory::{Kind, Note};
                let g = game.as_mut().expect("Cybernetic smoke test needs a game");
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let holder = g.turns.active();
                let owner = (holder + 1) % g.players.len();
                g.notes.push(Note {
                    kind: Kind::CyberneticEnhancements,
                    owner,
                    holder,
                    in_play: false,
                    attached_planet: None,
                });
                loop {
                    let seat = g.turns.active();
                    if let Some(card) = g
                        .turns
                        .cards(seat)
                        .unwrap()
                        .iter()
                        .copied()
                        .find(|&c| !g.turns.used(seat, c))
                    {
                        g.turns.use_strategy(card, false).unwrap();
                    }
                    g.end_turn(&mut tactical).unwrap();
                    if g.turns.phase() == &ti4_core::turns::Phase::Status {
                        break;
                    }
                }
                while g.action_secret_window().is_some() {
                    g.decline_action_secret().unwrap();
                }
                g.finish_status(&mut tactical).unwrap();
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-cybernetic-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if research_note_smoke {
            frames += 1;
            if frames == 1 {
                use ti4_core::{
                    game::{Card, Component},
                    promissory::{Kind, Note},
                };
                let g = game
                    .as_mut()
                    .expect("Research Agreement smoke test needs a game");
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let owner = g.turns.active();
                let holder = (owner + 1) % g.players.len();
                g.notes.push(Note {
                    kind: Kind::ResearchAgreement,
                    owner,
                    holder,
                    in_play: false,
                    attached_planet: None,
                });
                let tech = tactical
                    .technology
                    .catalog
                    .cards
                    .keys()
                    .find(|t| {
                        let mut candidate = tactical.clone();
                        candidate.technology.catalog.cards[*t].faction.is_none()
                            && candidate.technology.can_gain(holder, t)
                            && candidate.research(owner, t, &[], false).is_ok()
                    })
                    .unwrap()
                    .clone();
                g.players[owner].actions.push(Card {
                    alias: "focused".into(),
                    name: "Focused Research".into(),
                    text: String::new(),
                    points: 0,
                    phase: String::new(),
                    source: "base".into(),
                });
                tactical.production.trade_goods.insert(owner, 4);
                g.component(
                    &mut tactical,
                    &board,
                    Component::FocusedResearch {
                        card: "focused".into(),
                        technology: tech,
                        specialties: vec![],
                        aida: false,
                        xander: 0,
                    },
                )
                .unwrap();
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-research-agreement-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if trait_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Trait smoke test needs a game");
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let seat = g.turns.active();
                let system = *tactical.planets.keys().next().unwrap();
                let mut rng = 42;
                g.exploration.explore_planet(
                    seat,
                    system,
                    "Test planet".into(),
                    "CULTURAL, HAZARDOUS, INDUSTRIAL",
                    &mut rng,
                );
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-exploration-trait-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if terraform_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Terraform smoke test needs a game");
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let holder = g.turns.active();
                let index = g.notes.len();
                g.notes.push(ti4_core::promissory::Note {
                    kind: ti4_core::promissory::Kind::Terraform,
                    owner: (holder + 1) % g.players.len(),
                    holder,
                    in_play: false,
                    attached_planet: None,
                });
                let target = tactical
                    .planets
                    .iter()
                    .find_map(|(&h, planets)| {
                        if board.get(h).is_none_or(|t| t.faction.is_some()) {
                            return None;
                        }
                        planets
                            .iter()
                            .find(|p| p.as_str() != "mr")
                            .map(|p| (h, p.clone()))
                    })
                    .unwrap();
                tactical.planet_owners.insert(target, holder);
                play = play_ui::PlayUi::default();
                play.show_terraform(index);
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-terraform-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if convoys_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Convoys smoke test needs a game");
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let holder = g.turns.active();
                let owner = (holder + 1) % g.players.len();
                g.players[owner].faction = "hacan".into();
                let index = g.notes.len();
                g.notes.push(ti4_core::promissory::Note {
                    kind: ti4_core::promissory::Kind::TradeConvoys,
                    owner,
                    holder: owner,
                    in_play: false,
                    attached_planet: None,
                });
                g.trade(
                    &mut tactical,
                    &board,
                    ti4_core::game::TradeOffer {
                        partner: owner,
                        take_notes: [index].into(),
                        ..Default::default()
                    },
                )
                .unwrap();
                play = play_ui::PlayUi::default();
                play.show_components();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-convoys-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if ceasefire_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Ceasefire smoke test needs a game");
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let owner = g.turns.active();
                let holder = (owner + 1) % g.players.len();
                g.players[owner].faction = "hacan".into();
                let index = g
                    .notes
                    .iter()
                    .position(|n| {
                        n.owner == owner && n.kind == ti4_core::promissory::Kind::Ceasefire
                    })
                    .unwrap();
                g.trade(
                    &mut tactical,
                    &board,
                    ti4_core::game::TradeOffer {
                        partner: holder,
                        give_notes: [index].into(),
                        ..Default::default()
                    },
                )
                .unwrap();
                let target = tactical
                    .units
                    .values()
                    .find_map(|u| match u.location {
                        Location::Space(h) | Location::Planet { system: h, .. }
                            if u.owner == holder =>
                        {
                            Some(h)
                        }
                        _ => None,
                    })
                    .unwrap();
                let a = g.activate(&mut tactical, &board, target).unwrap();
                assert_eq!(g.ceasefire_window(&a), Some((index, holder)));
                activation = Some(a);
                ceasefire_prompt = Some(holder);
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-ceasefire-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if agreement_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Agreement smoke test needs a game");
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let holder = g.turns.active();
                let owner = (holder + 1) % g.players.len();
                g.players[holder].faction = "hacan".into();
                let index = g
                    .notes
                    .iter()
                    .position(|n| {
                        n.owner == owner && n.kind == ti4_core::promissory::Kind::TradeAgreement
                    })
                    .unwrap();
                g.trade(
                    &mut tactical,
                    &board,
                    ti4_core::game::TradeOffer {
                        partner: owner,
                        take_notes: [index].into(),
                        ..Default::default()
                    },
                )
                .unwrap();
                g.use_hacan_agent(&tactical, holder, Some(owner)).unwrap();
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-agreement-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if support_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Support smoke test needs a game");
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let active = g.turns.active();
                let partner = (active + 1) % g.players.len();
                g.players[active].faction = "hacan".into();
                g.exploration.fragments.entry(active).or_default().push(
                    ti4_core::exploration::Card {
                        id: "smoke_fragment".into(),
                        name: "Cultural Fragment".into(),
                        trait_name: "CULTURAL".into(),
                        resolution: "fragment".into(),
                        text: String::new(),
                    },
                );
                play.show_trade(partner);
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-support-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if winnu_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Winnu smoke test needs a game");
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                g.players[0].faction = "winnu".into();
                tactical.technology.factions.insert(0, "winnu".into());
                let system = *tactical
                    .planets
                    .iter()
                    .find(|(_, p)| p.contains("mr"))
                    .unwrap()
                    .0;
                let mut unit = tactical
                    .units
                    .values()
                    .find(|u| u.kind == Kind::Infantry)
                    .unwrap()
                    .clone();
                tactical.units.clear();
                for (id, owner) in [(1, 0), (2, 1)] {
                    unit.id = id;
                    unit.owner = owner;
                    unit.location = Location::Planet {
                        system,
                        planet: "mr".into(),
                    };
                    tactical.units.insert(id, unit.clone());
                }
                let b = Battle::ground(&tactical, system, "mr", 0).unwrap().unwrap();
                battle = Some(prepare_combat(b, Some(g), &tactical, &board));
                ground_battle = Some("mr".into());
                seat = 0;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-winnu-commander-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if agent_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Agent smoke test needs a game");
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let owner = g.turns.active();
                play = play_ui::PlayUi::default();
                if naaz_agent_smoke {
                    let naaz = (owner + 1) % g.players.len();
                    g.players[naaz].faction = "naaz".into();
                    let planet = tactical
                        .planet_info
                        .iter()
                        .find_map(|(key, info)| {
                            (!info.blocked
                                && info.trait_name.as_ref().is_some_and(|t| !t.is_empty()))
                            .then(|| key.clone())
                        })
                        .unwrap();
                    tactical.planet_owners.insert(planet, owner);
                    let card = g.turns.cards(owner).unwrap()[0];
                    g.turns.use_strategy(card, false).unwrap();
                    g.end_turn(&mut tactical).unwrap();
                } else if arborec_agent_smoke {
                    g.players[owner].faction = "arborec".into();
                    play.show_arborec_agent(owner);
                } else if nekro_agent_smoke {
                    g.players[owner].faction = "nekro".into();
                    play.show_nekro_agent(owner);
                } else if xxcha_agent_smoke {
                    g.players[owner].faction = "xxcha".into();
                    let planet = tactical
                        .planet_owners
                        .iter()
                        .find(|(_, &s)| s == owner)
                        .unwrap()
                        .0
                         .1
                        .clone();
                    tactical.production.exhausted.insert((owner, planet));
                    play.show_xxcha_agent(owner);
                } else {
                    g.players[owner].faction = "hacan".into();
                    play.show_hacan_agent(owner);
                }
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join(if naaz_agent_smoke {
                            "rust-naaz-agent-smoke.png"
                        } else if arborec_agent_smoke {
                            "rust-arborec-agent-smoke.png"
                        } else if nekro_agent_smoke {
                            "rust-nekro-agent-smoke.png"
                        } else if xxcha_agent_smoke {
                            "rust-xxcha-agent-smoke.png"
                        } else {
                            "rust-agent-smoke.png"
                        })
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if agency_supply_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Agency Supply smoke needs a game");
                while let Some((seat, cards)) = g.starting_secret_choice() {
                    let alias = cards[0].alias.clone();
                    g.choose_starting_secret(seat, &alias).unwrap();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let seat = g.turns.active();
                let source = tactical
                    .units
                    .values()
                    .find(|u| u.owner == seat && u.kind == Kind::SpaceDock)
                    .unwrap()
                    .id;
                tactical
                    .technology
                    .owned
                    .entry(seat)
                    .or_default()
                    .insert("asn".into());
                g.resolutions
                    .push_back(ti4_core::resolution::ResolutionChoice::AgencySupply {
                        seat,
                        sources: vec![source],
                    });
                human = Some(seat);
                play = play_ui::PlayUi::default();
                play.human = human;
            }
            if frames == 5 {
                let g = game.as_mut().unwrap();
                let (seat, source) = match g.pending_resolution().unwrap() {
                    ti4_core::resolution::ResolutionChoice::AgencySupply { seat, sources } => {
                        (*seat, sources[0])
                    }
                    _ => panic!("Expected Agency Supply source choice"),
                };
                g.resolve_choice(
                    &mut tactical,
                    &board,
                    seat,
                    ti4_core::resolution::ResolutionDecision::Unit(source),
                )
                .unwrap();
                play = play_ui::PlayUi::default();
                play.human = human;
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-agency-supply-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if keleres_activation_smoke {
            frames += 1;
            if frames == 1 {
                let g = game
                    .as_mut()
                    .expect("Keleres activation smoke needs a game");
                let seat = g.turns.active();
                let other = (seat + 1) % g.players.len();
                g.players[other].faction = "keleresm".into();
                tactical
                    .technology
                    .owned
                    .entry(seat)
                    .or_default()
                    .insert("iihq".into());
                let target = *tactical.planets.keys().next().unwrap();
                let mut flagship = tactical.units.values().next().unwrap().clone();
                flagship.id = 99990;
                flagship.owner = other;
                flagship.kind = Kind::Flagship;
                flagship.location = Location::Space(target);
                tactical.units.insert(flagship.id, flagship);
                assert_eq!(g.activation_cost(&tactical, target), 2);
                human = Some(seat);
                play = play_ui::PlayUi::default();
                play.human = human;
                play.show_activation_payment(target);
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-keleres-activation-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if keleres_landing_smoke {
            frames += 1;
            if frames == 1 {
                let g = game
                    .as_mut()
                    .expect("Keleres landing smoke test needs a game");
                g.keleres_landing = Some(ti4_core::game::KeleresLanding {
                    seat: 0,
                    system: ti4_core::hex::Hex { q: 0, r: 0 },
                    planet: "mr".into(),
                    units: vec![],
                    cost: 2,
                });
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-keleres-landing-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if blood_ties_smoke || custodians_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Custodians smoke test needs a game");
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let owner = g.turns.active();
                if blood_ties_smoke {
                    g.players[owner].faction = "winnu".into();
                }
                let system = *tactical
                    .planets
                    .iter()
                    .find(|(_, p)| p.contains("mr"))
                    .unwrap()
                    .0;
                let mut ship = tactical
                    .units
                    .values()
                    .find(|u| u.kind.is_ship())
                    .unwrap()
                    .clone();
                ship.id = 99999;
                ship.owner = owner;
                ship.location = Location::Space(system);
                let mut infantry = tactical
                    .units
                    .values()
                    .find(|u| u.kind == Kind::Infantry)
                    .unwrap()
                    .clone();
                infantry.id = 99998;
                infantry.owner = owner;
                infantry.location = Location::Cargo { carrier: ship.id };
                tactical.units.insert(ship.id, ship);
                tactical.units.insert(infantry.id, infantry);
                tactical.production.trade_goods.insert(owner, 6);
                let a = g.activate(&mut tactical, &board, system).unwrap();
                assert!(!g.land(&mut tactical, &a, "mr", &[99998]).unwrap());
                activation = Some(a);
                activation_locked = true;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join(if blood_ties_smoke {
                            "rust-blood-ties-smoke.png"
                        } else {
                            "rust-custodians-smoke.png"
                        })
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if fleet_smoke {
            frames += 1;
            if frames == 1 {
                tactical.production.fleet_supply.insert(0, 0);
                assert!(tactical.fleet_violation().is_some());
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-fleet-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if mitosis_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Mitosis smoke test needs a game");
                g.players[0].faction = "arborec".into();
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                loop {
                    let seat = g.turns.active();
                    if let Some(card) = g
                        .turns
                        .cards(seat)
                        .unwrap()
                        .iter()
                        .copied()
                        .find(|&c| !g.turns.used(seat, c))
                    {
                        g.turns.use_strategy(card, false).unwrap();
                    }
                    g.end_turn(&mut tactical).unwrap();
                    if g.turns.phase() == &ti4_core::turns::Phase::Status {
                        break;
                    }
                }
                while g.action_secret_window().is_some() {
                    g.decline_action_secret().unwrap();
                }
                human = Some(0);
                play = play_ui::PlayUi::default();
                play.human = human;
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-mitosis-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if action_discard_smoke {
            frames += 1;
            if frames == 1 {
                let g = game
                    .as_mut()
                    .expect("Action discard smoke test needs a game");
                for card in [3, 1, 2, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                while g.turns.active() != 0 {
                    let seat = g.turns.active();
                    if let Some(card) = g
                        .turns
                        .cards(seat)
                        .unwrap()
                        .iter()
                        .copied()
                        .find(|&c| !g.turns.used(seat, c))
                    {
                        g.turns.use_strategy(card, false).unwrap();
                    }
                    g.end_turn(&mut tactical).unwrap();
                }
                let sample = ti4_core::game::Card {
                    alias: "test".into(),
                    name: "Test card".into(),
                    text: String::new(),
                    points: 0,
                    phase: "Action".into(),
                    source: "base".into(),
                };
                g.players[0].actions = (0..7)
                    .map(|i| {
                        let mut card = sample.clone();
                        card.alias = format!("test{i}");
                        card.name = format!("Test card {i}");
                        card
                    })
                    .collect();
                g.start_strategy(&tactical, 3).unwrap();
                g.resolve(
                    &mut tactical,
                    ti4_core::game::Choice::Politics { speaker: Some(1) },
                    &board,
                )
                .unwrap();
                assert_eq!(g.pending_action_discard(), Some(0));
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-action-discard-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if secret_discard_smoke {
            frames += 1;
            if frames == 1 {
                let g = game
                    .as_mut()
                    .expect("Secret discard smoke test needs a game");
                for card in [8, 1, 2, 3, 4, 5] {
                    g.pick(card).unwrap();
                }
                while g.turns.active() != 0 {
                    let seat = g.turns.active();
                    if let Some(card) = g
                        .turns
                        .cards(seat)
                        .unwrap()
                        .iter()
                        .copied()
                        .find(|&c| !g.turns.used(seat, c))
                    {
                        g.turns.use_strategy(card, false).unwrap();
                    }
                    g.end_turn(&mut tactical).unwrap();
                }
                let mut extra = g.players[0].secrets[0].clone();
                for alias in ["test_one", "test_two"] {
                    extra.alias = alias.into();
                    g.players[0].secrets.push(extra.clone());
                }
                g.start_strategy(&tactical, 8).unwrap();
                g.resolve(
                    &mut tactical,
                    ti4_core::game::Choice::Imperial {
                        public: None,
                        payment: Default::default(),
                    },
                    &board,
                )
                .unwrap();
                assert_eq!(g.pending_secret_discard(), Some(0));
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-secret-discard-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if starting_technology_smoke {
            frames += 1;
            if frames == 12 {
                assert!(game
                    .as_ref()
                    .unwrap()
                    .starting_technology_choice(&tactical)
                    .is_some());
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-starting-technology-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if starting_secret_smoke {
            frames += 1;
            if frames == 12 {
                assert!(game.as_ref().unwrap().starting_secret_choice().is_some());
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-starting-secret-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if component_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Component smoke test needs a game");
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let owner = g.turns.active();
                if harka_hero_smoke {
                    g.players[owner].faction = "keleresm".into();
                    g.players[owner]
                        .scored_public
                        .extend(["a".into(), "b".into(), "c".into()]);
                    assert!(g.can_use_keleres_harka_hero(&tactical, owner));
                }
                if winnu_hero_smoke {
                    g.players[owner].faction = "winnu".into();
                    g.players[owner]
                        .scored_public
                        .extend(["a".into(), "b".into(), "c".into()]);
                    assert!(g.can_use_winnu_hero(&tactical, owner));
                }
                if nekro_hero_smoke {
                    g.players[owner].faction = "nekro".into();
                    g.players[owner]
                        .scored_public
                        .extend(["a".into(), "b".into(), "c".into()]);
                    tactical.technology.factions.insert(owner, "nekro".into());
                    let system = tactical
                        .technology
                        .specialties
                        .iter()
                        .find(|(key, specialties)| {
                            !specialties.is_empty() && tactical.planet_info.contains_key(*key)
                        })
                        .unwrap()
                        .0
                         .0;
                    let ship = tactical
                        .units
                        .values_mut()
                        .find(|u| u.owner == owner && u.kind.is_ship())
                        .unwrap();
                    ship.location = Location::Space(system);
                    assert!(
                        !g.nekro_hero_planets(&tactical, owner).is_empty(),
                        "Nekro smoke needs an eligible planet"
                    );
                }
                if jolnar_hero_smoke {
                    g.players[owner].faction = "jolnar".into();
                    g.players[owner]
                        .scored_public
                        .extend(["a".into(), "b".into(), "c".into()]);
                }
                if saar_hero_smoke {
                    g.players[owner].faction = "saar".into();
                    g.players[owner]
                        .scored_public
                        .extend(["a".into(), "b".into(), "c".into()]);
                    let dock = tactical
                        .units
                        .values()
                        .find(|u| u.owner == owner && u.kind == Kind::SpaceDock)
                        .unwrap();
                    let system = match dock.location {
                        Location::Space(h) | Location::Planet { system: h, .. } => h,
                        _ => panic!(),
                    };
                    let target = board.neighbors(system).next().unwrap().position;
                    let mut infantry = tactical
                        .units
                        .values()
                        .find(|u| u.owner != owner && u.kind == Kind::Infantry)
                        .unwrap()
                        .clone();
                    infantry.id = 90000;
                    infantry.location = Location::Space(target);
                    tactical.units.insert(infantry.id, infantry);
                }
                if sol_hero_smoke {
                    g.players[owner].faction = "sol".into();
                    g.players[owner]
                        .scored_public
                        .extend(["a".into(), "b".into(), "c".into()]);
                    let system = board.tiles().next().unwrap().position;
                    tactical.tokens.entry(system).or_default().insert(owner);
                }
                if stall_smoke {
                    g.players[owner].faction = "yssaril".into();
                }
                if fabrication_smoke {
                    g.players[owner].faction = "naaz".into();
                    g.exploration.fragments.insert(
                        owner,
                        vec![ti4_core::exploration::Card {
                            id: "cf1".into(),
                            name: "Cultural Fragment".into(),
                            trait_name: "CULTURAL".into(),
                            resolution: "Fragment".into(),
                            text: String::new(),
                        }],
                    );
                }
                let (alias, name) = if jamming_smoke {
                    ("jamming", "Signal Jamming")
                } else if targeted_smoke {
                    ("uprising", "Uprising")
                } else {
                    ("f_deployment", "Frontline Deployment")
                };
                if targeted_smoke {
                    let (system, planet) = tactical
                        .planets
                        .iter()
                        .find_map(|(&h, planets)| {
                            (!board.is_home_system(h))
                                .then(|| planets.iter().next().map(|p| (h, p.clone())))
                                .flatten()
                        })
                        .expect("Targeted smoke test needs a non-home planet");
                    tactical
                        .planet_owners
                        .insert((system, planet), (owner + 1) % g.players.len());
                }
                g.players[owner].actions.push(ti4_core::game::Card {
                    alias: alias.into(),
                    name: name.into(),
                    text: String::new(),
                    points: 0,
                    phase: "Action".into(),
                    source: "base".into(),
                });
                human = Some(owner);
                play = play_ui::PlayUi::default();
                play.human = human;
                play.show_component(if harka_hero_smoke {
                    "keleres_harka".into()
                } else if winnu_hero_smoke {
                    "winnu_hero".into()
                } else if nekro_hero_smoke {
                    "nekro_hero".into()
                } else if jolnar_hero_smoke {
                    "jolnar_hero".into()
                } else if empyrean_hero_smoke {
                    "empyrean_hero".into()
                } else if letnev_hero_smoke {
                    "letnev_hero".into()
                } else if nomad_hero_smoke {
                    "nomad_hero".into()
                } else if saar_hero_smoke {
                    "saar_hero".into()
                } else if sol_hero_smoke {
                    "sol_hero".into()
                } else if fabrication_smoke {
                    "fabrication".into()
                } else if stall_smoke {
                    "stall".into()
                } else {
                    alias.into()
                });
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                if nekro_hero_smoke {
                    let g = game.as_ref().unwrap();
                    assert_eq!(
                        Some(g.turns.active()),
                        human,
                        "Nekro smoke changed active seat"
                    );
                    assert!(
                        !g.nekro_hero_planets(&tactical, g.turns.active()).is_empty(),
                        "Nekro smoke lost its target"
                    );
                }
                let filename = if harka_hero_smoke {
                    "rust-harka-hero-smoke.png"
                } else if winnu_hero_smoke {
                    "rust-winnu-hero-smoke.png"
                } else if nekro_hero_smoke {
                    "rust-nekro-hero-smoke.png"
                } else if jolnar_hero_smoke {
                    "rust-jolnar-hero-smoke.png"
                } else if empyrean_hero_smoke {
                    "rust-empyrean-hero-smoke.png"
                } else if letnev_hero_smoke {
                    "rust-letnev-hero-smoke.png"
                } else if nomad_hero_smoke {
                    "rust-nomad-hero-smoke.png"
                } else if saar_hero_smoke {
                    "rust-saar-hero-smoke.png"
                } else if sol_hero_smoke {
                    "rust-sol-hero-smoke.png"
                } else if jamming_smoke {
                    "rust-jamming-smoke.png"
                } else if fabrication_smoke {
                    "rust-fabrication-smoke.png"
                } else if stall_smoke {
                    "rust-stall-smoke.png"
                } else if targeted_smoke {
                    "rust-targeted-card-smoke.png"
                } else {
                    "rust-component-card-smoke.png"
                };
                get_screen_data().export_png(&directory.join(filename).to_string_lossy());
                std::process::exit(0);
            }
        }
        if minister_industry_smoke {
            frames += 1;
            if frames == 1 {
                let g = game
                    .as_mut()
                    .expect("Minister of Industry smoke test needs a game");
                g.resolutions
                    .push_back(ti4_core::resolution::ResolutionChoice::MinisterIndustry {
                        seat: 0,
                        system: ti4_core::hex::Hex { q: 0, r: 0 },
                    });
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-minister-industry-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if relic_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Relic smoke test needs a game");
                let key = tactical
                    .planet_info
                    .iter()
                    .find(|((h, _), p)| {
                        !tactical.home_systems.contains(h) && !p.legendary && !p.blocked
                    })
                    .map(|(k, _)| k.clone())
                    .unwrap();
                tactical.planet_owners.insert(key, 0);
                g.players[0].relics.push(ti4_core::game::Card {
                    alias: "nanoforge".into(),
                    name: "Nano-Forge".into(),
                    text: String::new(),
                    points: 0,
                    phase: "Action".into(),
                    source: "pok".into(),
                });
                g.resolutions
                    .push_back(ti4_core::resolution::ResolutionChoice::RelicPlanet {
                        seat: 0,
                        alias: "nanoforge".into(),
                    });
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-relic-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if experimental_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Experimental smoke test needs a game");
                g.resolutions.push_back(
                    ti4_core::resolution::ResolutionChoice::ExperimentalBattlestation {
                        seat: 0,
                        system: ti4_core::hex::Hex { q: 0, r: 0 },
                        docks: vec![100, 101],
                    },
                );
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-experimental-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if master_plan_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Master Plan smoke test needs a game");
                g.resolutions
                    .push_back(ti4_core::resolution::ResolutionChoice::MasterPlan { seat: 0 });
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-master-plan-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if secret_fragment_smoke {
            frames += 1;
            if frames == 1 {
                let g = game
                    .as_mut()
                    .expect("Secret fragment smoke test needs a game");
                let fragment = |id: &str| ti4_core::exploration::Card {
                    id: id.into(),
                    name: id.into(),
                    trait_name: "CULTURAL".into(),
                    resolution: "Fragment".into(),
                    text: String::new(),
                };
                g.exploration
                    .fragments
                    .insert(0, vec![fragment("cf1"), fragment("cf2"), fragment("cf3")]);
                human = None;
                play = play_ui::PlayUi::default();
                play.show_secret_score(0, "dhw".into());
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-secret-fragment-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if minister_peace_smoke {
            frames += 1;
            if frames == 1 {
                let g = game
                    .as_mut()
                    .expect("Minister of Peace smoke test needs a game");
                while let Some((seat, cards)) = g.starting_secret_choice() {
                    let alias = cards[0].alias.clone();
                    g.choose_starting_secret(seat, &alias).unwrap();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let card = g
                    .agenda
                    .deck
                    .iter()
                    .find(|c| c.alias == "minister_peace")
                    .unwrap()
                    .clone();
                g.agenda.laws.push(ti4_core::agenda::Law {
                    card,
                    target: "player:1".into(),
                });
                let active = g.turns.active();
                let target = *tactical
                    .planets
                    .keys()
                    .find(|h| !tactical.tokens.get(h).is_some_and(|t| t.contains(&active)))
                    .unwrap();
                let mut unit = tactical.units.values().next().unwrap().clone();
                unit.id = 10000;
                unit.owner = 1;
                unit.location = Location::Space(target);
                tactical.units.insert(unit.id, unit);
                activation = Some(g.activate(&mut tactical, &board, target).unwrap());
                assert!(matches!(
                    g.pending_resolution(),
                    Some(ti4_core::resolution::ResolutionChoice::MinisterPeace { .. })
                ));
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-minister-peace-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if minister_war_smoke {
            frames += 1;
            if frames == 1 {
                let g = game
                    .as_mut()
                    .expect("Minister of War smoke test needs a game");
                tactical
                    .tokens
                    .entry(ti4_core::hex::Hex { q: 0, r: 0 })
                    .or_default()
                    .insert(0);
                g.resolutions
                    .push_back(ti4_core::resolution::ResolutionChoice::MinisterWar { seat: 0 });
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-minister-war-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if arbiter_smoke {
            frames += 1;
            if frames == 1 {
                let g = game
                    .as_mut()
                    .expect("Imperial Arbiter smoke test needs a game");
                for card in [1, 2, 3, 4, 5, 6] {
                    g.turns.pick(card).unwrap();
                }
                g.resolutions
                    .push_back(ti4_core::resolution::ResolutionChoice::ImperialArbiter { seat: 0 });
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-arbiter-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if wormhole_research_smoke {
            frames += 1;
            if frames == 1 {
                let g = game
                    .as_mut()
                    .expect("Wormhole Research smoke test needs a game");
                g.resolutions
                    .push_back(ti4_core::resolution::ResolutionChoice::WormholeCleanup { seat: 0 });
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-wormhole-research-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if acamar_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Acamar smoke test needs a game");
                g.resolutions
                    .push_back(ti4_core::resolution::ResolutionChoice::EmpyreanAgent {
                        seat: 0,
                        target: 1,
                    });
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-acamar-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if insider_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Insider smoke test needs a game");
                let cards = g.agenda.deck.iter().rev().take(3).cloned().collect();
                g.resolutions.push_back(
                    ti4_core::resolution::ResolutionChoice::InsiderInformation { seat: 0, cards },
                );
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-insider-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if investments_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Investments smoke test needs a game");
                g.players[0].actions.push(ti4_core::game::Card {
                    alias: "investments".into(),
                    name: "Manipulate Investments".into(),
                    text: String::new(),
                    points: 0,
                    phase: "Strategy".into(),
                    source: "pok".into(),
                });
                g.resolutions
                    .push_back(ti4_core::resolution::ResolutionChoice::Investments { seat: 0 });
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-investments-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if deadly_plot_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Deadly Plot smoke test needs a game");
                g.resolutions
                    .push_back(ti4_core::resolution::ResolutionChoice::DeadlyPlot {
                        seat: 0,
                        remaining: Vec::new(),
                    });
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-deadly-plot-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if invasion_reaction_smoke {
            frames += 1;
            if frames == 1 {
                let g = game
                    .as_mut()
                    .expect("Invasion reaction smoke test needs a game");
                g.resolutions
                    .push_back(ti4_core::resolution::ResolutionChoice::Parley { seat: 0 });
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-invasion-reaction-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if legal_text_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Legal Text smoke test needs a game");
                g.resolutions
                    .push_back(ti4_core::resolution::ResolutionChoice::LegalText {
                        seat: 0,
                        elected: 1,
                        remaining: Vec::new(),
                    });
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-legal-text-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if prototype_smoke {
            frames += 1;
            if frames == 1 {
                let g = game
                    .as_mut()
                    .expect("Reveal Prototype smoke test needs a game");
                for player in &mut g.players {
                    player.actions.clear();
                }
                g.players[0].faction = "sol".into();
                tactical.technology.factions.insert(0, "sol".into());
                let basic: Vec<_> = tactical
                    .technology
                    .catalog
                    .cards
                    .values()
                    .filter(|c| c.faction.is_none() && !c.is_upgrade())
                    .map(|c| c.alias.clone())
                    .collect();
                tactical
                    .technology
                    .owned
                    .entry(0)
                    .or_default()
                    .extend(basic);
                tactical.production.trade_goods.insert(0, 4);
                g.players[0].actions.push(ti4_core::game::Card {
                    alias: "reveal_prototype".into(),
                    name: "Reveal Prototype".into(),
                    text: String::new(),
                    points: 0,
                    phase: "Action".into(),
                    source: "pok".into(),
                });
                let h = ti4_core::hex::Hex { q: 0, r: 0 };
                let mut ship = tactical
                    .units
                    .values()
                    .find(|u| u.kind == Kind::Destroyer)
                    .unwrap()
                    .clone();
                tactical.units.clear();
                for (id, owner) in [(90000, 0), (90001, 1)] {
                    ship.id = id;
                    ship.owner = owner;
                    ship.location = Location::Space(h);
                    tactical.units.insert(id, ship.clone());
                }
                let mut b = Battle::space(&tactical, h, 0).unwrap().unwrap();
                g.prepare_battle(&tactical, &board, &mut b);
                g.resolve_choice(
                    &mut tactical,
                    &board,
                    0,
                    ti4_core::resolution::ResolutionDecision::Place(true),
                )
                .unwrap();
                battle = Some(b);
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-prototype-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if reverse_smoke {
            frames += 1;
            if frames == 1 {
                let g = game
                    .as_mut()
                    .expect("Reverse Engineer smoke test needs a game");
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                for player in &mut g.players {
                    player.actions.clear();
                }
                let actor = g.turns.active();
                let owner = (actor + 1) % g.players.len();
                g.players[owner].actions.push(ti4_core::game::Card {
                    alias: "reverse_engineer".into(),
                    name: "Reverse Engineer".into(),
                    text: String::new(),
                    points: 0,
                    phase: "Action".into(),
                    source: "pok".into(),
                });
                g.players[actor].actions.push(ti4_core::game::Card {
                    alias: "economic_initiative".into(),
                    name: "Economic Initiative".into(),
                    text: String::new(),
                    points: 0,
                    phase: "Action".into(),
                    source: "base".into(),
                });
                g.component(
                    &mut tactical,
                    &board,
                    ti4_core::game::Component::EconomicInitiative {
                        card: "economic_initiative".into(),
                    },
                )
                .unwrap();
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-reverse-engineer-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if coup_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Coup smoke test needs a game");
                g.players[0].actions.push(ti4_core::game::Card {
                    alias: "coup".into(),
                    name: "Coup d'Etat".into(),
                    text: String::new(),
                    points: 0,
                    phase: "Action".into(),
                    source: "pok".into(),
                });
                g.resolutions
                    .push_back(ti4_core::resolution::ResolutionChoice::Coup {
                        seat: 0,
                        actor: 1,
                        card: 1,
                        remaining: Vec::new(),
                    });
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-coup-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if disgrace_smoke {
            frames += 1;
            if frames == 1 {
                let g = game
                    .as_mut()
                    .expect("Public Disgrace smoke test needs a game");
                g.players[0].actions.push(ti4_core::game::Card {
                    alias: "disgrace".into(),
                    name: "Public Disgrace".into(),
                    text: String::new(),
                    points: 0,
                    phase: "Action".into(),
                    source: "base".into(),
                });
                g.resolutions
                    .push_back(ti4_core::resolution::ResolutionChoice::PublicDisgrace {
                        seat: 0,
                        chooser: 1,
                        card: 7,
                        recipient: 1,
                        remaining: Vec::new(),
                    });
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-disgrace-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if decoy_smoke {
            frames += 1;
            if frames == 1 {
                let g = game
                    .as_mut()
                    .expect("Decoy Operation smoke test needs a game");
                g.players[0].actions.push(ti4_core::game::Card {
                    alias: "decoy".into(),
                    name: "Decoy Operation".into(),
                    text: String::new(),
                    points: 0,
                    phase: "Action".into(),
                    source: "pok".into(),
                });
                g.resolutions
                    .push_back(ti4_core::resolution::ResolutionChoice::DecoyOperation {
                        seat: 0,
                        system: board.tiles().next().unwrap().position,
                    });
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-decoy-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if counterstroke_smoke {
            frames += 1;
            if frames == 1 {
                let g = game
                    .as_mut()
                    .expect("Counterstroke smoke test needs a game");
                g.players[0].actions.push(ti4_core::game::Card {
                    alias: "counterstroke".into(),
                    name: "Counterstroke".into(),
                    text: String::new(),
                    points: 0,
                    phase: "Action".into(),
                    source: "codex1".into(),
                });
                g.resolutions
                    .push_back(ti4_core::resolution::ResolutionChoice::Counterstroke {
                        seat: 0,
                        system: board.tiles().next().unwrap().position,
                    });
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-counterstroke-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if reparations_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Reparations smoke test needs a game");
                g.players[0].actions.push(ti4_core::game::Card {
                    alias: "reparations".into(),
                    name: "Reparations".into(),
                    text: String::new(),
                    points: 0,
                    phase: "Action".into(),
                    source: "pok".into(),
                });
                g.resolutions
                    .push_back(ti4_core::resolution::ResolutionChoice::Reparations {
                        seat: 0,
                        conqueror: 1,
                    });
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-reparations-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if infiltrate_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Infiltrate smoke test needs a game");
                g.players[0].actions.push(ti4_core::game::Card {
                    alias: "infiltrate".into(),
                    name: "Infiltrate".into(),
                    text: String::new(),
                    points: 0,
                    phase: "Action".into(),
                    source: "pok".into(),
                });
                let (system, planet) = tactical
                    .planet_owners
                    .iter()
                    .find_map(|(key, &owner)| (owner == 0).then(|| key.clone()))
                    .unwrap();
                g.resolutions
                    .push_back(ti4_core::resolution::ResolutionChoice::Infiltrate {
                        seat: 0,
                        system,
                        planet,
                        structures: vec![Kind::Pds, Kind::SpaceDock],
                    });
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-infiltrate-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if vote_card_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Vote card smoke test needs a game");
                g.players[0].actions.push(ti4_core::game::Card {
                    alias: "bribery".into(),
                    name: "Bribery".into(),
                    text: String::new(),
                    points: 0,
                    phase: "Agenda".into(),
                    source: "base".into(),
                });
                tactical.production.trade_goods.insert(0, 3);
                g.resolutions
                    .push_back(ti4_core::resolution::ResolutionChoice::AgendaVoteCard {
                        seat: 0,
                        kind: ti4_core::agenda::VoteCardKind::Bribery,
                    });
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-vote-card-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if stability_smoke {
            frames += 1;
            if frames == 1 {
                let g = game
                    .as_mut()
                    .expect("Political Stability smoke test needs a game");
                g.players[0].actions.push(ti4_core::game::Card {
                    alias: "stability".into(),
                    name: "Political Stability".into(),
                    text: String::new(),
                    points: 0,
                    phase: "Status".into(),
                    source: "base".into(),
                });
                g.resolutions.push_back(
                    ti4_core::resolution::ResolutionChoice::PoliticalStability { seat: 0 },
                );
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-political-stability-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if summit_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Summit smoke test needs a game");
                g.players[0].actions.push(ti4_core::game::Card {
                    alias: "summit".into(),
                    name: "Summit".into(),
                    text: String::new(),
                    points: 0,
                    phase: "Strategy".into(),
                    source: "base".into(),
                });
                g.resolutions
                    .push_back(ti4_core::resolution::ResolutionChoice::Summit { seat: 0 });
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-summit-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if card_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Card smoke test needs a game");
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                play = play_ui::PlayUi::default();
                let owner = g.turns.active();
                g.players[owner].actions.push(ti4_core::game::Card {
                    alias: "fs1".into(),
                    name: "Flank Speed".into(),
                    text: String::new(),
                    points: 0,
                    phase: String::new(),
                    source: "base".into(),
                });
                g.players[owner].actions.push(ti4_core::game::Card {
                    alias: "nav_suite".into(),
                    name: "Nav Suite".into(),
                    text: String::new(),
                    points: 0,
                    phase: String::new(),
                    source: "pok".into(),
                });
                g.players[owner].actions.push(ti4_core::game::Card {
                    alias: "lost_star".into(),
                    name: "Lost Star Chart".into(),
                    text: String::new(),
                    points: 0,
                    phase: String::new(),
                    source: "pok".into(),
                });
                let target = board
                    .tiles()
                    .find(|t| {
                        !tactical
                            .tokens
                            .get(&t.position)
                            .is_some_and(|s| s.contains(&owner))
                    })
                    .unwrap()
                    .position;
                activation = Some(g.activate(&mut tactical, &board, target).unwrap());
                seat = owner;
                activation_cards_open = true;
            }
            if frames == 3 {
                assert!(activation_cards_open);
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-activation-card-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if retreat_smoke || skilled_smoke {
            frames += 1;
            if frames == 1 {
                let system = board
                    .tiles()
                    .find(|t| board.neighbors(t.position).next().is_some())
                    .unwrap()
                    .position;
                let destination = board.neighbors(system).next().unwrap().position;
                let ships: Vec<_> = (0..2)
                    .map(|owner| {
                        tactical
                            .units
                            .values()
                            .find(|u| u.owner == owner && u.kind == Kind::Cruiser)
                            .map(|u| u.id)
                            .or_else(|| {
                                tactical
                                    .units
                                    .values()
                                    .find(|u| u.owner == owner && u.kind == Kind::Carrier)
                                    .map(|u| u.id)
                            })
                            .unwrap()
                    })
                    .collect();
                tactical.units.retain(|_, u| {
                    !matches!(u.location, Location::Space(h) if h == system)
                        || ships.contains(&u.id)
                });
                tactical.units.retain(|_, u| {
                    !(u.owner != 1
                        && u.kind.is_ship()
                        && u.location == Location::Space(destination)
                        && !ships.contains(&u.id))
                });
                for id in ships {
                    tactical.units.get_mut(&id).unwrap().location = Location::Space(system);
                }
                tactical
                    .planet_owners
                    .insert((destination, "smoke".into()), 1);
                battle = Battle::space(&tactical, system, 0).unwrap();
                assert!(battle.as_ref().is_some_and(|b| !b.barrage_pending()
                    && !b.retreat_destinations(&tactical, &board, 1).is_empty()));
                if skilled_smoke {
                    assert!(
                        battle
                            .as_ref()
                            .unwrap()
                            .skilled_retreat_destinations(&tactical, &board, 1)
                            .len()
                            > 0
                    );
                    skilled_retreat = Some((1, "s_retreat1".into()));
                } else {
                    retreat_picker = true;
                }
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).expect("Cannot create preview directory");
                get_screen_data().export_png(
                    &directory
                        .join(if skilled_smoke {
                            "rust-skilled-retreat-smoke.png"
                        } else {
                            "rust-retreat-smoke.png"
                        })
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if bombard_smoke {
            frames += 1;
            if frames == 1 {
                let (owner, system, planet) = tactical
                    .units
                    .values()
                    .find_map(|u| {
                        if let Location::Space(h) = u.location {
                            if tactical
                                .production
                                .profiles
                                .get(&(u.owner, u.kind))
                                .is_some_and(|p| p.bombardment.is_some())
                            {
                                return tactical
                                    .planets
                                    .get(&h)
                                    .and_then(|p| p.first())
                                    .map(|p| (u.owner, h, p.clone()));
                            }
                        }
                        None
                    })
                    .expect("Bombardment smoke test needs a ship over a planet");
                let enemy = tactical
                    .units
                    .values()
                    .find(|u| u.owner != owner && u.kind == Kind::Infantry)
                    .expect("Bombardment smoke test needs an enemy infantry")
                    .id;
                tactical.units.retain(|_, u| {
                    !(u.kind == Kind::Pds
                        && matches!(u.location, Location::Planet { system: h, .. } if h == system))
                });
                tactical.units.get_mut(&enemy).unwrap().location = Location::Planet {
                    system,
                    planet: planet.clone(),
                };
                tactical
                    .planet_owners
                    .insert((system, planet), tactical.units[&enemy].owner);
                seat = owner;
                activation = Some(tactical.activate(&board, owner, system).unwrap());
                space_ready = true;
                activation_locked = true;
            }
            if frames == 3 {
                assert!(bombard_form, "Bombardment form must be visible");
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).expect("Cannot create preview directory");
                get_screen_data()
                    .export_png(&directory.join("rust-bombard-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if waylay_smoke || rout_smoke || reflective_smoke {
            frames += 1;
            if frames == 1 {
                let g = game.as_mut().expect("Waylay smoke test needs a game");
                for card in [1, 2, 3, 4, 6, 5] {
                    g.pick(card).unwrap();
                }
                play = play_ui::PlayUi::default();
                let system = board.tiles().next().unwrap().position;
                let mut ship = tactical
                    .units
                    .values()
                    .find(|u| {
                        u.kind
                            == if rout_smoke || reflective_smoke {
                                Kind::Cruiser
                            } else {
                                Kind::Destroyer
                            }
                    })
                    .expect("Combat card smoke test needs a ship")
                    .clone();
                tactical
                    .units
                    .retain(|_, u| u.location != Location::Space(system));
                for (id, owner) in [(10000, 0), (10001, 1)] {
                    ship.id = id;
                    ship.owner = owner;
                    ship.location = Location::Space(system);
                    if reflective_smoke {
                        ship.sustain = true;
                    }
                    tactical.units.insert(id, ship.clone());
                }
                let (owner, alias, name) = if reflective_smoke {
                    (0, "reflective", "Reflective Shielding")
                } else if rout_smoke {
                    (1, "rout", "Rout")
                } else {
                    (0, "waylay", "Waylay")
                };
                g.players[owner].actions.push(ti4_core::game::Card {
                    alias: alias.into(),
                    name: name.into(),
                    text: String::new(),
                    points: 0,
                    phase: "Action".into(),
                    source: "pok".into(),
                });
                let mut b = Battle::space(&tactical, system, 0).unwrap().unwrap();
                if reflective_smoke {
                    b.decline_retreat(1).unwrap();
                    b.decline_retreat(0).unwrap();
                    b.roll([&[1], &[10]], [0, 0]).unwrap();
                    // The smoke fixture uses a ship with Sustain Damage.
                    b.assign_hit(0, 10000, true).unwrap();
                    assert!(b.clone().card_effect(0, "Reflective Shielding").is_ok());
                } else if rout_smoke {
                    let destination = board
                        .neighbors(system)
                        .map(|tile| tile.position)
                        .find(|h| {
                            !tactical.units.values().any(|u| {
                                u.owner != 0
                                    && u.kind.is_ship()
                                    && u.location == Location::Space(*h)
                            })
                        })
                        .unwrap();
                    tactical
                        .planet_owners
                        .insert((destination, "smoke".into()), 0);
                    assert!(b.clone().play_rout(&tactical, &board, 1).is_ok());
                } else {
                    assert!(b.clone().card_effect(0, "Waylay").is_ok());
                }
                battle = Some(b);
                combat_menu = true;
                human = None;
            }
            if rout_smoke && frames == 3 {
                let g = game.as_mut().unwrap();
                let b = battle.as_mut().unwrap();
                assert!(g.play_rout(&tactical, &board, b, 1, "rout").unwrap());
                combat_menu = false;
                retreat_picker = true;
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join(if reflective_smoke {
                            "rust-reflective-smoke.png"
                        } else if rout_smoke {
                            "rust-rout-smoke.png"
                        } else {
                            "rust-waylay-smoke.png"
                        })
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if fire_smoke || scramble_smoke {
            frames += 1;
            if frames == 1 {
                play = play_ui::PlayUi::default();
                human = None;
                let pds = tactical
                    .units
                    .values()
                    .find(|u| u.kind == Kind::Pds)
                    .expect("Fire smoke test needs a PDS");
                let (pds_id, pds_owner) = (pds.id, pds.owner);
                let (owner, system) = tactical
                    .units
                    .values()
                    .find_map(|u| match u.location {
                        Location::Space(h) if u.owner != pds_owner && u.kind.is_ship() => {
                            Some((u.owner, h))
                        }
                        _ => None,
                    })
                    .expect("Fire smoke test needs an opposing ship");
                tactical.units.get_mut(&pds_id).unwrap().location = Location::Planet {
                    system,
                    planet: "smoke".into(),
                };
                let mut window =
                    FireWindow::offense(&tactical, &board, system, owner, tactical.reserves.len())
                        .expect("Fire smoke test needs a cannon window");
                let dice = vec![10; window.dice_count(&tactical)];
                window
                    .roll_with_scramble(&mut tactical, &dice, scramble_smoke)
                    .unwrap();
                cannon_choice = window.targets(&tactical).first().copied();
                cannon = Some(window);
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).expect("Cannot create preview directory");
                get_screen_data().export_png(
                    &directory
                        .join(if scramble_smoke {
                            "rust-scramble-smoke.png"
                        } else {
                            "rust-fire-smoke.png"
                        })
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if agenda_smoke
            || pressure_smoke
            || commander_vote_smoke
            || political_smoke
            || zeal_smoke
            || directive_smoke
            || arms_smoke
            || defense_smoke
        {
            frames += 1;
            if frames == 3 {
                let g = game
                    .as_mut()
                    .expect("Agenda smoke test requires a starting map");
                if zeal_smoke {
                    g.players[g.speaker].faction = "argent".into();
                }
                if xxcha_hero_smoke {
                    g.players[0].faction = "xxcha".into();
                    g.players[0].strategic = 0;
                    g.players[0].scored_public = ["a".into(), "b".into(), "c".into()].into();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                loop {
                    let seat = g.turns.active();
                    if let Some(card) = g
                        .turns
                        .cards(seat)
                        .unwrap()
                        .iter()
                        .copied()
                        .find(|&c| !g.turns.used(seat, c))
                    {
                        g.turns.use_strategy(card, false).unwrap();
                    }
                    g.end_turn(&mut tactical).unwrap();
                    if g.turns.phase() == &ti4_core::turns::Phase::Status {
                        break;
                    }
                }
                g.custodians_removed = true;
                if pressure_smoke {
                    for player in &mut g.players {
                        player.actions.clear();
                        player.faction = "sol".into();
                    }
                }
                g.finish_status(&mut tactical).unwrap();
                if pressure_smoke {
                    while let Some(choice) = g.pending_resolution().cloned() {
                        g.resolve_choice(
                            &mut tactical,
                            &board,
                            choice.seat(),
                            ti4_core::resolution::ResolutionDecision::Place(false),
                        )
                        .unwrap();
                    }
                }
                while let Some((seat, count)) = g.pending_allocation() {
                    g.allocate_status(
                        &mut tactical,
                        seat,
                        ti4_core::game::Allocation {
                            tactical: count,
                            ..Default::default()
                        },
                    )
                    .unwrap();
                }
                let i = g
                    .agenda
                    .deck
                    .iter()
                    .position(|c| {
                        c.alias
                            == if crisis_smoke {
                                "crisis"
                            } else if covert_smoke {
                                "covert"
                            } else if classified_smoke {
                                "classified"
                            } else if redistribution_smoke {
                                "redistribution"
                            } else if artifact_smoke {
                                "artifact"
                            } else if committee_smoke {
                                "minister_policy"
                            } else if defense_smoke {
                                "defense_act"
                            } else if arms_smoke {
                                "arms_reduction"
                            } else if directive_smoke {
                                "cladenstine"
                            } else {
                                "economic_equality"
                            }
                    })
                    .unwrap();
                let card = g.agenda.deck.remove(i);
                if crisis_smoke {
                    for p in &mut g.players {
                        p.actions.clear();
                        p.strategic = 0;
                    }
                }
                if covert_smoke {
                    let hidden = g
                        .agenda
                        .deck
                        .iter()
                        .position(|c| c.alias == "travel_ban")
                        .unwrap();
                    let hidden = g.agenda.deck.remove(hidden);
                    g.agenda.deck.push(hidden);
                }
                g.agenda.deck.push(card);
                if political_smoke {
                    let note = g
                        .notes
                        .iter_mut()
                        .find(|n| {
                            n.owner == 0 && n.kind == ti4_core::promissory::Kind::PoliticalSecret
                        })
                        .unwrap();
                    note.holder = 1;
                }
                if rider_smoke {
                    g.notes.push(ti4_core::promissory::Note {
                        kind: ti4_core::promissory::Kind::KeleresRider,
                        owner: 0,
                        holder: 1,
                        in_play: false,
                        attached_planet: None,
                    });
                }
                if committee_smoke {
                    let card = g
                        .agenda
                        .deck
                        .iter()
                        .find(|c| c.alias == "committee")
                        .unwrap()
                        .clone();
                    g.agenda.laws.push(ti4_core::agenda::Law {
                        card,
                        target: "player:1".into(),
                    });
                }
                if classified_smoke {
                    g.players[0].scored_secrets.push(ti4_core::game::Card {
                        alias: "ctr".into(),
                        name: "Control the Region".into(),
                        text: String::new(),
                        points: 1,
                        phase: "Status".into(),
                        source: "base".into(),
                    });
                    g.players[0].points = 1;
                }
                for player in &mut g.players {
                    player.actions.retain(|c| {
                        c.alias != "assassin"
                            && ti4_core::agenda::RiderKind::from_alias(&c.alias).is_none()
                    });
                }
                if assassin_smoke {
                    g.players[g.speaker].actions.push(ti4_core::game::Card {
                        alias: "assassin".into(),
                        name: "Assassinate Representative".into(),
                        text: String::new(),
                        points: 0,
                        phase: "Agenda".into(),
                        source: "test".into(),
                    });
                }
                if action_rider_smoke {
                    g.players[g.speaker].actions.push(ti4_core::game::Card {
                        alias: "hack".into(),
                        name: "Hack Election".into(),
                        text: String::new(),
                        points: 0,
                        phase: "Agenda".into(),
                        source: "test".into(),
                    });
                    g.players[g.speaker].actions.push(ti4_core::game::Card {
                        alias: "trade_rider".into(),
                        name: "Trade Rider".into(),
                        text: String::new(),
                        points: 0,
                        phase: "Agenda".into(),
                        source: "test".into(),
                    });
                }
                let redistribution_target = if redistribution_smoke {
                    let target = tactical
                        .planets
                        .iter()
                        .filter(|(h, _)| !board.is_home_system(**h))
                        .flat_map(|(h, planets)| {
                            planets
                                .iter()
                                .filter(|p| p.as_str() != "mr")
                                .map(move |p| (*h, p.clone()))
                        })
                        .next()
                        .expect("Redistribution smoke test needs a non-home planet");
                    tactical.planet_owners.insert(target.clone(), 0);
                    g.players[0].points = 3;
                    Some(target)
                } else {
                    None
                };
                g.next_round(&board, &mut tactical).unwrap();
                if crisis_smoke {
                    let first = g.agenda.current(g.speaker).unwrap();
                    let planet = tactical
                        .planet_owners
                        .iter()
                        .find(|(k, &s)| {
                            s == first
                                && tactical.production.influence.get(*k).copied().unwrap_or(0) > 0
                        })
                        .unwrap()
                        .0
                         .1
                        .clone();
                    g.cast_vote(
                        &mut tactical,
                        &board,
                        first,
                        Some("strategy:4"),
                        &[planet].into(),
                    )
                    .unwrap();
                    while g.agenda.session.is_some() {
                        let seat = g.agenda.current(g.speaker).unwrap();
                        g.cast_vote(&mut tactical, &board, seat, None, &Default::default())
                            .unwrap();
                    }
                    human = g.strategy.as_ref().map(|s| s.actor);
                    assert!(human.is_some());
                }
                if covert_smoke {
                    assert_eq!(g.agenda.session.as_ref().unwrap().card.alias, "travel_ban");
                    human = g.agenda.current(g.speaker);
                    play.human = human;
                }
                if pressure_smoke {
                    for player in &mut g.players {
                        player.actions.clear();
                    }
                    g.players[0].actions.push(ti4_core::game::Card {
                        alias: "dp1".into(),
                        name: "Diplomatic Pressure".into(),
                        text: String::new(),
                        points: 0,
                        phase: "Agenda".into(),
                        source: "pok".into(),
                    });
                }
                if xxcha_hero_smoke {
                    let order = &mut g.agenda.session.as_mut().unwrap().order;
                    order.retain(|&seat| seat != 0);
                    order.insert(0, 0);
                    assert!(tactical.production.combined_planet_values.contains(&0));
                }
                if arms_smoke {
                    use ti4_core::tactical::{Kind, Location};
                    let mut ship = tactical
                        .units
                        .values()
                        .find(|u| u.owner == 0 && u.kind.is_ship())
                        .unwrap()
                        .clone();
                    ship.kind = Kind::Dreadnought;
                    let systems: Vec<_> = board
                        .tiles()
                        .map(|t| t.position)
                        .filter(|h| {
                            !tactical.units.values().any(|u| {
                                u.owner == 0
                                    && u.kind.is_ship()
                                    && u.location == Location::Space(*h)
                            })
                        })
                        .take(4)
                        .collect();
                    for (id, system) in (10000..10004).zip(systems) {
                        ship.location = Location::Space(system);
                        ship.id = id;
                        tactical.units.insert(id, ship.clone());
                    }
                }
                if artifact_smoke {
                    loop {
                        let mut probe = g.clone();
                        if probe.roll_d10() >= 6 {
                            break;
                        }
                        g.roll_d10();
                    }
                }
                if redistribution_smoke {
                    let target = redistribution_target.as_ref().unwrap();
                    let first = g.agenda.current(g.speaker).unwrap();
                    let planet = tactical
                        .planet_owners
                        .iter()
                        .find_map(|(key, &owner)| {
                            (owner == first
                                && tactical.production.influence.get(key).copied().unwrap_or(0) > 0)
                                .then(|| key.1.clone())
                        })
                        .unwrap();
                    g.cast_vote(
                        &mut tactical,
                        &board,
                        first,
                        Some(&format!("planet:{}", target.1)),
                        &[planet].into(),
                    )
                    .unwrap();
                    while g.agenda.session.is_some() {
                        let seat = g.agenda.current(g.speaker).unwrap();
                        g.cast_vote(&mut tactical, &board, seat, None, &Default::default())
                            .unwrap();
                    }
                    assert!(g.pending_resolution().is_some());
                }
                if directive_smoke || arms_smoke || defense_smoke || artifact_smoke {
                    let first = g.agenda.current(g.speaker).unwrap();
                    let planet = tactical
                        .planet_owners
                        .iter()
                        .find_map(|(key, &owner)| {
                            (owner == first
                                && tactical.production.influence.get(key).copied().unwrap_or(0) > 0)
                                .then(|| key.1.clone())
                        })
                        .unwrap();
                    g.cast_vote(
                        &mut tactical,
                        &board,
                        first,
                        Some(if defense_smoke { "against" } else { "for" }),
                        &[planet].into(),
                    )
                    .unwrap();
                    while g.agenda.session.is_some() {
                        let seat = g.agenda.current(g.speaker).unwrap();
                        g.cast_vote(&mut tactical, &board, seat, None, &Default::default())
                            .unwrap();
                    }
                    assert!(g.pending_resolution().is_some());
                }
                if commander_vote_smoke {
                    let seat = g.agenda.current(g.speaker).unwrap();
                    g.players[seat].faction = "hacan".into();
                    tactical.production.trade_goods.insert(seat, 10);
                }
                play = play_ui::PlayUi::default();
                if covert_smoke || crisis_smoke {
                    play.human = human;
                }
            }
            if assassin_smoke && frames == 8 {
                play.show_action_rider_target("assassin".into());
            }
            if agenda_trade_smoke && frames == 8 {
                let g = game.as_mut().unwrap();
                for player in &mut g.players {
                    player.faction = "sol".into();
                    player.actions.clear();
                }
                assert!(g.can_trade_as(&tactical, &board, 0, 1));
                play.show_agenda_trade();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).expect("Cannot create preview directory");
                get_screen_data().export_png(
                    &directory
                        .join(if crisis_smoke {
                            "rust-crisis-smoke.png"
                        } else if covert_smoke {
                            "rust-covert-smoke.png"
                        } else if pressure_smoke {
                            "rust-diplomatic-pressure-smoke.png"
                        } else if assassin_smoke {
                            "rust-assassin-smoke.png"
                        } else if agenda_trade_smoke {
                            "rust-agenda-trade-smoke.png"
                        } else if action_rider_smoke {
                            "rust-action-rider-smoke.png"
                        } else if classified_smoke {
                            "rust-classified-smoke.png"
                        } else if redistribution_smoke {
                            "rust-redistribution-smoke.png"
                        } else if artifact_smoke {
                            "rust-artifact-smoke.png"
                        } else if committee_smoke {
                            "rust-committee-smoke.png"
                        } else if xxcha_hero_smoke {
                            "rust-xxcha-hero-smoke.png"
                        } else if rider_smoke {
                            "rust-keleres-rider-smoke.png"
                        } else if political_smoke {
                            "rust-political-secret-smoke.png"
                        } else if defense_smoke {
                            "rust-defense-act-smoke.png"
                        } else if arms_smoke {
                            "rust-arms-reduction-smoke.png"
                        } else if directive_smoke {
                            "rust-directive-smoke.png"
                        } else if zeal_smoke {
                            "rust-zeal-smoke.png"
                        } else if commander_vote_smoke {
                            "rust-commander-vote-smoke.png"
                        } else {
                            "rust-agenda-smoke.png"
                        })
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if foresight_smoke {
            frames += 1;
            if frames == 3 {
                let g = game.as_mut().expect("Foresight smoke test requires a game");
                while let Some((seat, cards)) = g.starting_secret_choice() {
                    let alias = cards[0].alias.clone();
                    g.choose_starting_secret(seat, &alias).unwrap();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let active = g.turns.active();
                let naalu = (active + 1) % g.players.len();
                g.players[naalu].faction = "naalu".into();
                g.players[naalu].strategic = 2;
                tactical.technology.factions.insert(naalu, "naalu".into());
                let target = *tactical
                    .planets
                    .iter()
                    .find(|(_, p)| p.contains("mr"))
                    .unwrap()
                    .0;
                let source = board
                    .neighbors(target)
                    .find(|t| !board.is_home_system(t.position))
                    .unwrap()
                    .position;
                let mut ship = tactical
                    .units
                    .values()
                    .find(|u| u.kind == Kind::Carrier)
                    .unwrap()
                    .clone();
                tactical.units.retain(
                    |_, u| !matches!(u.location, Location::Space(h) if h == target || h == source),
                );
                ship.id = 90000;
                ship.owner = active;
                ship.move_value = 3;
                ship.location = Location::Space(source);
                tactical.units.insert(ship.id, ship.clone());
                ship.id = 90001;
                ship.owner = naalu;
                ship.location = Location::Space(target);
                tactical.units.insert(ship.id, ship);
                let mut a = g.activate(&mut tactical, &board, target).unwrap();
                let abilities = tactical.technology.movement(active);
                tactical
                    .move_ship(&board, &mut a, 90000, &[], &abilities, false)
                    .unwrap();
                assert!(g.open_foresight(&tactical, &board, &mut a));
                activation = Some(a);
                activation_locked = true;
                human = Some(naalu);
                play = play_ui::PlayUi::default();
                play.human = human;
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-foresight-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if reclamation_smoke {
            frames += 1;
            if frames == 3 {
                let g = game
                    .as_mut()
                    .expect("Reclamation smoke test requires a game");
                g.resolutions
                    .push_back(ti4_core::resolution::ResolutionChoice::Reclamation {
                        seat: 0,
                        kind: Kind::Pds,
                    });
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-reclamation-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if antivirus_smoke {
            frames += 1;
            if frames == 3 {
                let g = game.as_mut().expect("Antivirus smoke test requires a game");
                while let Some((seat, cards)) = g.starting_secret_choice() {
                    let alias = cards[0].alias.clone();
                    g.choose_starting_secret(seat, &alias).unwrap();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                g.players[0].faction = "nekro".into();
                g.notes.push(ti4_core::promissory::Note {
                    kind: ti4_core::promissory::Kind::Antivirus,
                    owner: 0,
                    holder: 1,
                    in_play: false,
                    attached_planet: None,
                });
                let h = board.tiles().next().unwrap().position;
                let mut ship = tactical
                    .units
                    .values()
                    .find(|u| u.kind == Kind::Cruiser)
                    .unwrap()
                    .clone();
                tactical
                    .units
                    .retain(|_, u| u.location != Location::Space(h));
                for (id, owner) in [(10000, 0), (10001, 1)] {
                    ship.id = id;
                    ship.owner = owner;
                    ship.location = Location::Space(h);
                    tactical.units.insert(id, ship.clone());
                }
                let b = Battle::space(&tactical, h, 0).unwrap().unwrap();
                battle = Some(prepare_combat(b, Some(g), &tactical, &board));
                assert_eq!(g.pending_antivirus(), Some((1, 0)));
                human = Some(1);
                play = play_ui::PlayUi::default();
                play.human = human;
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-antivirus-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if nekro_smoke || quash_smoke || veto_smoke {
            frames += 1;
            if frames == 3 {
                let g = game.as_mut().expect("Nekro smoke test requires a game");
                g.players[0].faction = if quash_smoke { "xxcha" } else { "nekro" }.into();
                g.players[0].strategic = 1;
                if veto_smoke {
                    g.players[0].faction = "sol".into();
                    g.players[0].actions.push(ti4_core::game::Card {
                        alias: "veto".into(),
                        name: "Veto".into(),
                        text: String::new(),
                        points: 0,
                        phase: "Agenda".into(),
                        source: "base".into(),
                    });
                }
                let card = g
                    .agenda
                    .deck
                    .iter()
                    .find(|c| c.alias == "rep_govt")
                    .unwrap()
                    .clone();
                g.agenda.session = Some(ti4_core::agenda::Session {
                    card,
                    number: 1,
                    revote: false,
                    cover: None,
                    order: vec![1, 2],
                    votes: vec![],
                    awaiting_vote_cards: false,
                    tied: vec![],
                    pending_outcome: None,
                    pending_agenda_outcome: None,
                    secrets_checked: false,
                    deadly_plot_checked: false,
                    deadly_plot_played: false,
                    prediction_decided: false,
                    prediction: None,
                    quash_decided: !quash_smoke,
                    keleres_rider_decided: false,
                    keleres_rider: None,
                    odlynn_decided: false,
                    odlynn: None,
                    committee_decided: false,
                    action_riders: Vec::new(),
                    reveal_order: Vec::new(),
                    rider_cursor: 0,
                    rider_passed: Default::default(),
                    when_cursor: 0,
                    veto_passed: Default::default(),
                    pressure_passed: Default::default(),
                    pressure_targets: Default::default(),
                    transactions: Default::default(),
                });
                human = Some(0);
                play = play_ui::PlayUi::default();
                play.human = human;
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join(if veto_smoke {
                            "rust-veto-smoke.png"
                        } else if quash_smoke {
                            "rust-quash-smoke.png"
                        } else {
                            "rust-nekro-smoke.png"
                        })
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if production_tech_smoke {
            frames += 1;
            if frames == 3 {
                let g = game
                    .as_mut()
                    .expect("Production technology smoke test requires a game");
                while let Some((seat, cards)) = g.starting_secret_choice() {
                    let alias = cards[0].alias.clone();
                    g.choose_starting_secret(seat, &alias).unwrap();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let seat = g.turns.active();
                let system = tactical
                    .planet_owners
                    .iter()
                    .find_map(|((h, _), &s)| (s == seat).then_some(*h))
                    .unwrap();
                tactical
                    .technology
                    .owned
                    .entry(seat)
                    .or_default()
                    .extend(["sar".into(), "yso".into()]);
                g.resolutions
                    .push_back(ti4_core::resolution::ResolutionChoice::SelfAssembly {
                        seat,
                        system,
                    });
                g.resolutions
                    .push_back(ti4_core::resolution::ResolutionChoice::YinSpinner {
                        seat,
                        remaining: 2,
                    });
                human = Some(seat);
                play = play_ui::PlayUi::default();
                play.human = human;
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-production-tech-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if psycho_smoke {
            frames += 1;
            if frames == 3 {
                let g = game
                    .as_mut()
                    .expect("Psychoarchaeology smoke test requires a game");
                while let Some((seat, cards)) = g.starting_secret_choice() {
                    let alias = cards[0].alias.clone();
                    g.choose_starting_secret(seat, &alias).unwrap();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let seat = g.turns.active();
                let key = tactical
                    .planet_owners
                    .iter()
                    .find_map(|(key, &owner)| (owner == seat).then(|| key.clone()))
                    .unwrap();
                tactical
                    .technology
                    .specialties
                    .insert(key, vec!["B".into()]);
                tactical
                    .technology
                    .owned
                    .entry(seat)
                    .or_default()
                    .insert("pa".into());
                human = Some(seat);
                play = play_ui::PlayUi::default();
                play.human = human;
                play.show_psychoarchaeology();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-psycho-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if scanlink_smoke {
            frames += 1;
            if frames == 3 {
                let g = game.as_mut().expect("Scanlink smoke test requires a game");
                while let Some((seat, cards)) = g.starting_secret_choice() {
                    let alias = cards[0].alias.clone();
                    g.choose_starting_secret(seat, &alias).unwrap();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let seat = g.turns.active();
                let (system, planet) = tactical
                    .planet_info
                    .iter()
                    .find_map(|((h, p), info)| info.trait_name.as_ref().map(|_| (*h, p.clone())))
                    .unwrap();
                let mut unit = tactical
                    .units
                    .values()
                    .find(|u| u.kind == Kind::Infantry)
                    .unwrap()
                    .clone();
                unit.id = 10000;
                unit.owner = seat;
                unit.location = Location::Planet { system, planet };
                tactical.units.insert(unit.id, unit);
                tactical
                    .technology
                    .owned
                    .entry(seat)
                    .or_default()
                    .insert("sdn".into());
                let _activation = g.activate(&mut tactical, &board, system).unwrap();
                assert!(matches!(
                    g.pending_resolution(),
                    Some(ti4_core::resolution::ResolutionChoice::Scanlink { .. })
                ));
                human = Some(seat);
                play = play_ui::PlayUi::default();
                play.human = human;
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-scanlink-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if assault_smoke {
            frames += 1;
            if frames == 3 {
                let g = game
                    .as_mut()
                    .expect("Assault Cannon smoke test requires a game");
                while let Some((seat, cards)) = g.starting_secret_choice() {
                    let alias = cards[0].alias.clone();
                    g.choose_starting_secret(seat, &alias).unwrap();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let mut unit = tactical
                    .units
                    .values()
                    .find(|u| matches!(u.location, Location::Space(_)) && u.kind.is_ship())
                    .unwrap()
                    .clone();
                let Location::Space(system) = unit.location else {
                    unreachable!()
                };
                tactical
                    .units
                    .retain(|_, u| u.location != Location::Space(system));
                tactical.technology.factions.insert(0, "sol".into());
                tactical.technology.factions.insert(1, "sol".into());
                tactical
                    .technology
                    .owned
                    .entry(0)
                    .or_default()
                    .insert("asc".into());
                for (id, owner, kind) in [
                    (10000, 0, Kind::Cruiser),
                    (10001, 0, Kind::Cruiser),
                    (10002, 0, Kind::Cruiser),
                    (10003, 1, Kind::Dreadnought),
                    (10004, 1, Kind::Cruiser),
                ] {
                    unit.id = id;
                    unit.owner = owner;
                    unit.kind = kind;
                    tactical.units.insert(id, unit.clone());
                }
                let b = Battle::space(&tactical, system, 0).unwrap().unwrap();
                assert_eq!(b.assault_side(), Some(0));
                battle = Some(b);
                human = Some(0);
                play = play_ui::PlayUi::default();
                play.human = human;
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-assault-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if magen_smoke {
            frames += 1;
            if frames == 3 {
                let g = game.as_mut().expect("Magen smoke test requires a game");
                while let Some((seat, cards)) = g.starting_secret_choice() {
                    let alias = cards[0].alias.clone();
                    g.choose_starting_secret(seat, &alias).unwrap();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                tactical.technology.factions.insert(0, "sol".into());
                tactical.technology.factions.insert(1, "sol".into());
                tactical
                    .technology
                    .owned
                    .entry(1)
                    .or_default()
                    .insert("md".into());
                let mut unit = tactical
                    .units
                    .values()
                    .find(|u| u.kind == Kind::Infantry)
                    .unwrap()
                    .clone();
                let Location::Planet { system, planet } = unit.location.clone() else {
                    panic!("Expected planet")
                };
                tactical.units.retain(|_, u| u.location != unit.location);
                for (id, owner, kind) in [
                    (10000, 0, Kind::Infantry),
                    (10001, 1, Kind::Infantry),
                    (10002, 1, Kind::Pds),
                ] {
                    unit.id = id;
                    unit.owner = owner;
                    unit.kind = kind;
                    tactical.units.insert(id, unit.clone());
                }
                let b = Battle::ground(&tactical, system, &planet, 0)
                    .unwrap()
                    .unwrap();
                assert_eq!(b.magen_pending(), Some(1));
                battle = Some(b);
                human = Some(0);
                play = play_ui::PlayUi::default();
                play.human = human;
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-magen-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if duranium_smoke {
            frames += 1;
            if frames == 3 {
                let g = game.as_mut().expect("Duranium smoke test requires a game");
                while let Some((seat, cards)) = g.starting_secret_choice() {
                    let alias = cards[0].alias.clone();
                    g.choose_starting_secret(seat, &alias).unwrap();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let system = board.tiles().next().unwrap().position;
                let mut ship = tactical
                    .units
                    .values()
                    .find(|u| u.kind == Kind::Cruiser)
                    .unwrap()
                    .clone();
                tactical
                    .units
                    .retain(|_, u| u.location != Location::Space(system));
                tactical.technology.factions.insert(0, "sol".into());
                tactical.technology.factions.insert(1, "sol".into());
                tactical
                    .technology
                    .owned
                    .entry(1)
                    .or_default()
                    .insert("da".into());
                for (id, owner) in [(10000, 0), (10001, 1)] {
                    ship.id = id;
                    ship.owner = owner;
                    ship.kind = if owner == 1 {
                        Kind::Dreadnought
                    } else {
                        Kind::Cruiser
                    };
                    ship.location = Location::Space(system);
                    ship.combat_dice = 1;
                    ship.combat_hits_on = 8;
                    ship.sustain = owner == 1;
                    ship.damaged = owner == 1;
                    tactical.units.insert(id, ship.clone());
                }
                let mut b = Battle::space(&tactical, system, 0).unwrap().unwrap();
                b.decline_retreat(1).unwrap();
                b.decline_retreat(0).unwrap();
                b.roll([&[1], &[1]], [0, 0]).unwrap();
                assert!(b.duranium_pending().is_some());
                battle = Some(b);
                human = Some(0);
                play = play_ui::PlayUi::default();
                play.human = human;
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-duranium-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if courageous_smoke {
            frames += 1;
            if frames == 3 {
                let g = game
                    .as_mut()
                    .expect("Courageous smoke test requires a game");
                while let Some((seat, cards)) = g.starting_secret_choice() {
                    g.choose_starting_secret(seat, &cards[0].alias.clone())
                        .unwrap();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let card = ti4_core::game::Card {
                    alias: "courageous".into(),
                    name: "Courageous to the End".into(),
                    text: String::new(),
                    points: 1,
                    phase: "Action".into(),
                    source: "base".into(),
                };
                g.players[0].actions = vec![card];
                let system = board.tiles().next().unwrap().position;
                let mut ship = tactical
                    .units
                    .values()
                    .find(|u| u.kind == Kind::Cruiser)
                    .unwrap()
                    .clone();
                tactical
                    .units
                    .retain(|_, u| u.location != Location::Space(system));
                for (id, owner) in [(10000, 0), (10001, 1)] {
                    ship.id = id;
                    ship.owner = owner;
                    ship.kind = Kind::Cruiser;
                    ship.location = Location::Space(system);
                    ship.combat_hits_on = 8;
                    ship.combat_dice = 1;
                    ship.sustain = false;
                    tactical.units.insert(id, ship.clone());
                }
                let mut b = Battle::space(&tactical, system, 0).unwrap().unwrap();
                b.decline_retreat(1).unwrap();
                b.decline_retreat(0).unwrap();
                b.roll([&[1], &[10]], [0, 0]).unwrap();
                b.assign_hit(0, 10000, false).unwrap();
                g.collect_yin_agent(&mut tactical, &mut b);
                assert!(b.courageous_offer().is_some());
                battle = Some(b);
                human = Some(0);
                play = play_ui::PlayUi::default();
                play.human = human;
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-courageous-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if yin_agent_smoke {
            frames += 1;
            if frames == 3 {
                let g = game.as_mut().expect("Yin agent smoke test requires a game");
                while let Some((seat, cards)) = g.starting_secret_choice() {
                    let alias = cards[0].alias.clone();
                    g.choose_starting_secret(seat, &alias).unwrap();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                g.players[0].faction = "yin".into();
                tactical.technology.factions.insert(0, "yin".into());
                let system = board.tiles().next().unwrap().position;
                let mut ship = tactical
                    .units
                    .values()
                    .find(|u| u.kind == Kind::Cruiser)
                    .unwrap()
                    .clone();
                tactical
                    .units
                    .retain(|_, u| u.location != Location::Space(system));
                for (id, owner) in [(10000, 1), (10001, 2)] {
                    ship.id = id;
                    ship.owner = owner;
                    ship.location = Location::Space(system);
                    ship.combat_dice = 1;
                    ship.combat_hits_on = 8;
                    ship.sustain = false;
                    tactical.units.insert(id, ship.clone());
                }
                let mut b = Battle::space(&tactical, system, 1).unwrap().unwrap();
                g.prepare_battle(&tactical, &board, &mut b);
                b.decline_retreat(1).unwrap();
                b.decline_retreat(0).unwrap();
                b.roll([&[1], &[10]], [0, 0]).unwrap();
                b.assign_hit(0, 10000, false).unwrap();
                g.collect_yin_agent(&mut tactical, &mut b);
                assert!(b.yin_agent().is_some());
                battle = Some(b);
                human = Some(0);
                play = play_ui::PlayUi::default();
                play.human = human;
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-yin-agent-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if kuuasi_smoke {
            frames += 1;
            if frames == 3 {
                let g = game.as_mut().expect("Kuuasi smoke test requires a game");
                while let Some((seat, cards)) = g.starting_secret_choice() {
                    let alias = cards[0].alias.clone();
                    g.choose_starting_secret(seat, &alias).unwrap();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                g.players[0].faction = "keleresa".into();
                g.players[0].scored_public = ["a".into(), "b".into(), "c".into()].into();
                tactical.technology.factions.insert(0, "keleresa".into());
                let system = board.tiles().next().unwrap().position;
                let mut cruiser = tactical
                    .units
                    .values()
                    .find(|u| u.kind == Kind::Cruiser)
                    .unwrap()
                    .clone();
                tactical
                    .units
                    .retain(|_, u| u.location != Location::Space(system));
                for (id, owner) in [(10000, 0), (10001, 1)] {
                    cruiser.id = id;
                    cruiser.owner = owner;
                    cruiser.location = Location::Space(system);
                    tactical.units.insert(id, cruiser.clone());
                }
                let b = Battle::space(&tactical, system, 0).unwrap().unwrap();
                battle = Some(prepare_combat(b, Some(g), &tactical, &board));
                assert_eq!(battle.as_ref().unwrap().kuuasi_pending(), Some(0));
                human = Some(0);
                play = play_ui::PlayUi::default();
                play.human = human;
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-kuuasi-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if sol_commander_smoke {
            frames += 1;
            if frames == 3 {
                let g = game
                    .as_mut()
                    .expect("Sol commander smoke test requires a game");
                while let Some((seat, cards)) = g.starting_secret_choice() {
                    let alias = cards[0].alias.clone();
                    g.choose_starting_secret(seat, &alias).unwrap();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                play = play_ui::PlayUi::default();
                g.players[1].faction = "sol".into();
                tactical.technology.factions.insert(1, "sol".into());
                let (system, planet) = tactical
                    .planets
                    .iter()
                    .find_map(|(&h, p)| p.iter().next().map(|p| (h, p.clone())))
                    .unwrap();
                tactical.planet_owners.insert((system, planet.clone()), 1);
                tactical
                    .production
                    .resources
                    .insert((system, planet.clone()), 12);
                tactical.units.retain(|_, u| {
                    u.location
                        != (Location::Planet {
                            system,
                            planet: planet.clone(),
                        })
                });
                let mut infantry = tactical
                    .units
                    .values()
                    .find(|u| u.kind == Kind::Infantry)
                    .unwrap()
                    .clone();
                for (id, owner) in [(99000, 0), (99001, 1)] {
                    infantry.id = id;
                    infantry.owner = owner;
                    infantry.location = Location::Planet {
                        system,
                        planet: planet.clone(),
                    };
                    tactical.units.insert(id, infantry.clone());
                }
                let b = Battle::ground(&tactical, system, &planet, 0)
                    .unwrap()
                    .unwrap();
                let b = prepare_combat(b, Some(g), &tactical, &board);
                assert!(b.sol_reinforcement().is_some());
                battle = Some(b);
                ground_battle = Some(planet);
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-sol-commander-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if commander_reward_smoke || commander_action_smoke {
            frames += 1;
            if frames == 3 {
                let g = game
                    .as_mut()
                    .expect("Commander reward smoke test requires a game");
                g.resolutions.push_back(if commander_action_smoke {
                    ti4_core::resolution::ResolutionChoice::CommanderActionCard { seat: 0 }
                } else {
                    ti4_core::resolution::ResolutionChoice::CommanderTradeGood {
                        seat: 0,
                        faction: "titans".into(),
                    }
                });
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join(if commander_action_smoke {
                            "rust-commander-action-smoke.png"
                        } else {
                            "rust-commander-reward-smoke.png"
                        })
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if grant_smoke {
            frames += 1;
            if frames == 3 {
                let g = game
                    .as_mut()
                    .expect("Research Grant smoke test requires a game");
                let options = tactical
                    .technology
                    .catalog
                    .cards
                    .keys()
                    .filter(|a| tactical.technology.can_gain(0, a))
                    .take(8)
                    .cloned()
                    .collect();
                g.resolutions
                    .push_back(ti4_core::resolution::ResolutionChoice::ResearchGrant {
                        seat: 0,
                        options,
                    });
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-grant-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if warrant_smoke {
            frames += 1;
            if frames == 3 {
                let g = game
                    .as_mut()
                    .expect("Search Warrant smoke test requires a game");
                let index = g
                    .agenda
                    .deck
                    .iter()
                    .position(|c| c.alias == "warrant")
                    .unwrap();
                let card = g.agenda.deck.remove(index);
                g.agenda.laws.push(ti4_core::agenda::Law {
                    card,
                    target: "player:0".into(),
                });
                play = play_ui::PlayUi::default();
                play.show_public_secrets();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-warrant-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if devotion_smoke {
            frames += 1;
            if frames == 3 {
                let g = game.as_mut().expect("Devotion smoke test requires a game");
                while let Some((seat, cards)) = g.starting_secret_choice() {
                    let alias = cards[0].alias.clone();
                    g.choose_starting_secret(seat, &alias).unwrap();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                play = play_ui::PlayUi::default();
                g.players[0].faction = "yin".into();
                tactical.technology.factions.insert(0, "yin".into());
                let h = board.tiles().next().unwrap().position;
                let mut ship = tactical
                    .units
                    .values()
                    .find(|u| u.kind == Kind::Cruiser)
                    .unwrap()
                    .clone();
                tactical
                    .units
                    .retain(|_, u| u.location != Location::Space(h));
                for (id, owner) in [(10000, 0), (10001, 0), (10002, 1)] {
                    ship.id = id;
                    ship.owner = owner;
                    ship.location = Location::Space(h);
                    ship.combat_dice = 1;
                    tactical.units.insert(id, ship.clone());
                }
                let b = Battle::space(&tactical, h, 0).unwrap().unwrap();
                let mut b = prepare_combat(b, Some(g), &tactical, &board);
                b.decline_retreat(1).unwrap();
                b.decline_retreat(0).unwrap();
                b.roll([&[1, 1], &[1]], [0, 0]).unwrap();
                b.finish_space_round(&mut tactical, &board).unwrap();
                assert_eq!(b.devotion_side(), Some(0));
                battle = Some(b);
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-devotion-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if harrow_smoke {
            frames += 1;
            if frames == 3 {
                let g = game.as_mut().expect("Harrow smoke test requires a game");
                while let Some((seat, cards)) = g.starting_secret_choice() {
                    let alias = cards[0].alias.clone();
                    g.choose_starting_secret(seat, &alias).unwrap();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                play = play_ui::PlayUi::default();
                g.players[0].faction = "l1z1x".into();
                tactical.technology.factions.insert(0, "l1z1x".into());
                let h = board.tiles().next().unwrap().position;
                let mut infantry = tactical
                    .units
                    .values()
                    .find(|u| u.kind == Kind::Infantry)
                    .unwrap()
                    .clone();
                for (id, owner) in [(10000, 0), (10001, 1)] {
                    infantry.id = id;
                    infantry.owner = owner;
                    infantry.combat_dice = 1;
                    infantry.location = Location::Planet {
                        system: h,
                        planet: "harrow".into(),
                    };
                    tactical.units.insert(id, infantry.clone());
                }
                let mut ship = tactical
                    .units
                    .values()
                    .find(|u| u.kind == Kind::Dreadnought)
                    .unwrap()
                    .clone();
                ship.id = 10002;
                ship.owner = 0;
                ship.location = Location::Space(h);
                tactical.units.insert(ship.id, ship);
                let b = Battle::ground(&tactical, h, "harrow", 0).unwrap().unwrap();
                let mut b = prepare_combat(b, Some(g), &tactical, &board);
                b.roll([&[1], &[1]], [0, 0]).unwrap();
                assert!(b.harrow_ready());
                harrow_selection = b.harrow_weapons().keys().copied().collect();
                harrow_picker = true;
                battle = Some(b);
                ground_battle = Some("harrow".into());
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-harrow-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if ambush_smoke {
            frames += 1;
            if frames == 3 {
                let g = game.as_mut().expect("Ambush smoke test requires a game");
                while let Some((seat, cards)) = g.starting_secret_choice() {
                    let alias = cards[0].alias.clone();
                    g.choose_starting_secret(seat, &alias).unwrap();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                play = play_ui::PlayUi::default();
                g.players[0].faction = "mentak".into();
                tactical.technology.factions.insert(0, "mentak".into());
                let mut ship = tactical
                    .units
                    .values()
                    .find(|u| u.kind == Kind::Cruiser)
                    .unwrap()
                    .clone();
                let system = board.tiles().next().unwrap().position;
                tactical
                    .units
                    .retain(|_, u| u.location != Location::Space(system));
                for (id, owner) in [(10000, 0), (10001, 0), (10002, 1)] {
                    ship.id = id;
                    ship.owner = owner;
                    ship.location = Location::Space(system);
                    tactical.units.insert(id, ship.clone());
                }
                let b = Battle::space(&tactical, system, 0).unwrap().unwrap();
                battle = Some(prepare_combat(b, Some(g), &tactical, &board));
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).expect("Cannot create preview directory");
                get_screen_data()
                    .export_png(&directory.join("rust-ambush-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if titans_hero_smoke {
            frames += 1;
            if frames == 3 {
                let g = game.as_mut().expect("Titans smoke needs a game");
                while let Some((seat, cards)) = g.starting_secret_choice() {
                    let alias = cards[0].alias.clone();
                    g.choose_starting_secret(seat, &alias).unwrap();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let seat = g.turns.active();
                g.players[seat].faction = "titans".into();
                g.players[seat]
                    .scored_public
                    .extend(["a".into(), "b".into(), "c".into()]);
                let system = *tactical.planets.keys().next().unwrap();
                tactical
                    .planets
                    .entry(system)
                    .or_default()
                    .insert("elysium".into());
                tactical
                    .production
                    .resources
                    .insert((system, "elysium".into()), 4);
                tactical
                    .production
                    .influence
                    .insert((system, "elysium".into()), 1);
                assert!(g.can_use_titans_hero(&tactical, seat));
                human = Some(seat);
                play = play_ui::PlayUi::default();
                play.human = human;
                play.show_component("titans_hero".into());
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-titans-hero-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if rift_smoke {
            frames += 1;
            if frames == 3 {
                let g = game.as_mut().expect("Rift smoke needs a game");
                while let Some((seat, cards)) = g.starting_secret_choice() {
                    let alias = cards[0].alias.clone();
                    g.choose_starting_secret(seat, &alias).unwrap();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                seat = g.turns.active();
                let (origin, target) = board
                    .tiles()
                    .find_map(|t| {
                        board
                            .neighbors(t.position)
                            .next()
                            .map(|n| (t.position, n.position))
                    })
                    .unwrap();
                tactical.terrain.remove(&origin);
                tactical.terrain.remove(&target);
                tactical.terrain.entry(origin).or_default().gravity_rift = true;
                let mut ship = tactical
                    .units
                    .values()
                    .find(|u| u.owner == seat && u.kind == Kind::Carrier)
                    .unwrap()
                    .clone();
                ship.id = 99990;
                ship.location = Location::Space(origin);
                ship.move_value = 2;
                tactical.units.insert(ship.id, ship);
                for _ in 0..100 {
                    if g.clone().roll_d10() <= 3 {
                        break;
                    }
                    g.roll_d10();
                }
                let mut a = g.activate(&mut tactical, &board, target).unwrap();
                let moved = g
                    .move_tactical_ship(
                        &mut tactical,
                        &board,
                        &mut a,
                        99990,
                        &[],
                        &Abilities::default(),
                        false,
                    )
                    .unwrap();
                assert!(moved.removed && !a.can_cancel());
                activation = Some(a);
                notice = "Ship removed by gravity rift".into();
                human = Some(seat);
                play = play_ui::PlayUi::default();
                play.human = human;
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-rift-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if relocation_hero_smoke {
            frames += 1;
            if frames == 3 {
                let g = game.as_mut().expect("Relocation smoke needs a game");
                while let Some((seat, cards)) = g.starting_secret_choice() {
                    let alias = cards[0].alias.clone();
                    g.choose_starting_secret(seat, &alias).unwrap();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let seat = g.turns.active();
                g.players[seat].faction = "l1z1x".into();
                g.players[seat]
                    .scored_public
                    .extend(["a".into(), "b".into(), "c".into()]);
                human = Some(seat);
                play = play_ui::PlayUi::default();
                play.human = human;
                play.show_component("l1z1x_hero".into());
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-relocation-hero-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if arborec_production_smoke {
            frames += 1;
            if frames == 3 {
                let g = game.as_mut().expect("Arborec smoke needs a game");
                while let Some((seat, cards)) = g.starting_secret_choice() {
                    let alias = cards[0].alias.clone();
                    g.choose_starting_secret(seat, &alias).unwrap();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let seat = g.turns.active();
                g.players[seat].faction = "arborec".into();
                g.players[seat]
                    .scored_public
                    .extend(["a".into(), "b".into(), "c".into()]);
                tactical.technology.factions.insert(seat, "arborec".into());
                g.component(
                    &mut tactical,
                    &board,
                    ti4_core::game::Component::ArborecHero,
                )
                .unwrap();
                assert!(matches!(
                    g.pending_resolution(),
                    Some(ti4_core::resolution::ResolutionChoice::ArborecHero { .. })
                ));
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-arborec-production-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if sabotage_smoke {
            frames += 1;
            if frames == 3 {
                let g = game.as_mut().expect("Sabotage smoke needs a game");
                while let Some((seat, cards)) = g.starting_secret_choice() {
                    let alias = cards[0].alias.clone();
                    g.choose_starting_secret(seat, &alias).unwrap();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let actor = g.turns.active();
                let other = (actor + 1) % g.players.len();
                for (seat, alias, name) in [
                    (actor, "economic_smoke", "Economic Initiative"),
                    (other, "sabo_smoke", "Sabotage"),
                ] {
                    g.players[seat].actions.push(ti4_core::game::Card {
                        alias: alias.into(),
                        name: name.into(),
                        text: String::new(),
                        points: 0,
                        phase: "Action".into(),
                        source: "base".into(),
                    });
                }
                g.component(
                    &mut tactical,
                    &board,
                    ti4_core::game::Component::EconomicInitiative {
                        card: "economic_smoke".into(),
                    },
                )
                .unwrap();
                assert!(matches!(
                    g.pending_resolution(),
                    Some(ti4_core::resolution::ResolutionChoice::Sabotage { .. })
                ));
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-sabotage-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if law_order_smoke {
            frames += 1;
            if frames == 3 {
                let g = game.as_mut().expect("Law Order smoke needs a game");
                while let Some((seat, cards)) = g.starting_secret_choice() {
                    let alias = cards[0].alias.clone();
                    g.choose_starting_secret(seat, &alias).unwrap();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let keleres = (g.turns.active() + 1) % g.players.len();
                g.players[keleres].faction = "keleresx".into();
                g.players[keleres].commodities = 1;
                let card = g
                    .agenda
                    .deck
                    .iter()
                    .find(|c| c.alias == "censure")
                    .unwrap()
                    .clone();
                g.agenda.laws.push(ti4_core::agenda::Law {
                    card,
                    target: "player:0".into(),
                });
                g.turns.complete_action(false).unwrap();
                g.end_turn(&mut tactical).unwrap();
                assert!(g.pending_resolution().is_some());
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data()
                    .export_png(&directory.join("rust-law-order-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        if keleres_commander_smoke {
            frames += 1;
            if frames == 3 {
                let g = game.as_mut().expect("Keleres commander smoke needs a game");
                while let Some((seat, cards)) = g.starting_secret_choice() {
                    let alias = cards[0].alias.clone();
                    g.choose_starting_secret(seat, &alias).unwrap();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let seat = g.turns.active();
                g.players[seat].faction = "keleresm".into();
                tactical.production.trade_goods.insert(seat, 1);
                g.players[seat].actions.push(ti4_core::game::Card {
                    alias: "economic_smoke".into(),
                    name: "Economic Initiative".into(),
                    text: String::new(),
                    points: 0,
                    phase: "Action".into(),
                    source: "base".into(),
                });
                g.component(
                    &mut tactical,
                    &board,
                    ti4_core::game::Component::EconomicInitiative {
                        card: "economic_smoke".into(),
                    },
                )
                .unwrap();
                assert!(g.pending_resolution().is_some());
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-keleres-commander-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if naalu_hero_smoke {
            frames += 1;
            if frames == 3 {
                let g = game.as_mut().expect("Naalu smoke needs a game");
                while let Some((seat, cards)) = g.starting_secret_choice() {
                    let alias = cards[0].alias.clone();
                    g.choose_starting_secret(seat, &alias).unwrap();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let hero = g.turns.active();
                g.players[hero].faction = "naalu".into();
                g.players[hero]
                    .scored_public
                    .extend(["a".into(), "b".into(), "c".into()]);
                g.component(&mut tactical, &board, ti4_core::game::Component::NaaluHero)
                    .unwrap();
                assert!(g.pending_resolution().is_some());
                human = None;
                play = play_ui::PlayUi::default();
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-naalu-hero-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if yssaril_hero_smoke {
            frames += 1;
            if frames == 3 {
                let g = game.as_mut().unwrap();
                g.players[1].actions.push(ti4_core::game::Card {
                    alias: "test_card".into(),
                    name: "Flank Speed".into(),
                    text: String::new(),
                    points: 0,
                    phase: "Action".into(),
                    source: "base".into(),
                });
                g.resolutions
                    .push_back(ti4_core::resolution::ResolutionChoice::YssarilChoice {
                        seat: 0,
                        player: 1,
                        card: "test_card".into(),
                    });
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-yssaril-hero-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if sardakk_agent_smoke {
            frames += 1;
            if frames == 3 {
                let g = game.as_mut().expect("Sardakk smoke test needs a game");
                let system = tactical.planet_owners.keys().next().unwrap().0;
                g.resolutions
                    .push_back(ti4_core::resolution::ResolutionChoice::SardakkAgent {
                        seat: 0,
                        target: 1,
                        system,
                    });
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-sardakk-agent-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if revolution_smoke {
            frames += 1;
            if frames == 3 {
                let g = game.as_mut().expect("Directive smoke test requires a game");
                g.resolutions.push_back(
                    ti4_core::resolution::ResolutionChoice::DestroyNonFighter { seat: 0 },
                );
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).expect("Cannot create preview directory");
                get_screen_data().export_png(
                    &directory
                        .join("rust-revolution-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if checks_smoke {
            frames += 1;
            if frames == 3 {
                let g = game.as_mut().expect("Draft smoke test requires a game");
                let card = g
                    .agenda
                    .deck
                    .iter()
                    .find(|c| c.alias == "checks")
                    .unwrap()
                    .clone();
                g.agenda.laws.push(ti4_core::agenda::Law {
                    card,
                    target: "for".into(),
                });
                assert!(g.draft_recipients().len() > 1);
                play.show_draft_recipient(1);
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).expect("Cannot create preview directory");
                get_screen_data().export_png(
                    &directory
                        .join("rust-checks-balances-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if bot_combat_smoke {
            frames += 1;
            if frames == 1 {
                let g = game
                    .as_mut()
                    .expect("Computer combat smoke test requires a game");
                while let Some((seat, cards)) = g.starting_secret_choice() {
                    let alias = cards[0].alias.clone();
                    g.choose_starting_secret(seat, &alias).unwrap();
                }
                for card in [1, 2, 3, 4, 5, 6] {
                    g.pick(card).unwrap();
                }
                let owner = g.turns.active();
                let enemy = (owner + 1) % g.players.len();
                for p in &mut g.players {
                    p.actions.clear();
                }
                let origin = board
                    .tiles()
                    .find(|t| board.neighbors(t.position).next().is_some())
                    .unwrap()
                    .position;
                let target = board.neighbors(origin).next().unwrap().position;
                let mut ship = tactical.units.values().next().unwrap().clone();
                tactical.units.clear();
                tactical.tokens.clear();
                tactical.terrain.clear();
                ship.id = 10000;
                ship.owner = owner;
                ship.kind = Kind::Dreadnought;
                ship.location = Location::Space(origin);
                ship.move_value = 2;
                ship.capacity = 0;
                ship.combat_hits_on = 5;
                ship.combat_dice = 1;
                ship.sustain = true;
                ship.damaged = false;
                tactical.units.insert(ship.id, ship.clone());
                ship.id += 1;
                ship.owner = enemy;
                ship.kind = Kind::Cruiser;
                ship.location = Location::Space(target);
                ship.combat_hits_on = 8;
                ship.sustain = false;
                tactical.units.insert(ship.id, ship);
                human = Some(enemy);
                play.human = human;
            }
            if frames == 12 {
                assert!(
                    bot_combat && battle.is_some(),
                    "Computer combat was not handed to the viewer"
                );
                let directory = root.join("previews");
                fs::create_dir_all(&directory).unwrap();
                get_screen_data().export_png(
                    &directory
                        .join("rust-bot-combat-smoke.png")
                        .to_string_lossy(),
                );
                std::process::exit(0);
            }
        }
        if game_smoke || hacan_hero_smoke {
            frames += 1;
            if frames == 3 {
                let g = game
                    .as_mut()
                    .expect("Game smoke test requires a starting map");
                let count = g.players.len() as u8;
                let cards = if count <= 4 { count * 2 } else { count };
                for card in 1..=cards {
                    g.pick(card).expect("Draft failed");
                }
                play = play_ui::PlayUi::default();
                if hacan_hero_smoke {
                    let seat = g.turns.active();
                    g.players[seat].faction = "hacan".into();
                    g.players[seat]
                        .scored_public
                        .extend(["a".into(), "b".into(), "c".into()]);
                    let home = tactical
                        .planet_owners
                        .iter()
                        .find_map(|((h, _), &owner)| {
                            (owner == seat && tactical.production_capacity(seat, *h) > 0)
                                .then_some(*h)
                        })
                        .expect("Hacan smoke needs production");
                    activation = Some(g.activate(&mut tactical, &board, home).unwrap());
                    production_open = true;
                    order.hacan_hero = true;
                } else {
                    g.start_strategy(&tactical, 1).expect("Strategy failed");
                }
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).expect("Cannot create preview directory");
                let filename = if hacan_hero_smoke {
                    "rust-hacan-hero-smoke.png"
                } else {
                    "rust-game-smoke.png"
                };
                get_screen_data().export_png(&directory.join(filename).to_string_lossy());
                std::process::exit(0);
            }
        }
        if smoke {
            frames += 1;
            if frames == 3 && !tactical.planet_owners.is_empty() {
                let (&(home, ref planet), &owner) = tactical
                    .planet_owners
                    .iter()
                    .find(|(key, owner)| {
                        tactical.production_capacity(**owner, key.0) >= 2
                            && tactical
                                .production
                                .resources
                                .get(*key)
                                .copied()
                                .unwrap_or(0)
                                >= 1
                    })
                    .expect("Smoke test needs a home production site");
                let planet = planet.clone();
                let activation = tactical
                    .activate(&board, owner, home)
                    .expect("Smoke activation failed");
                let smoke_order = Order {
                    hacan_hero: false,
                    xander: 0,
                    ground_placements: Vec::new(),
                    units: BTreeMap::from([(Kind::Infantry, 2)]),
                    planet: Some(planet.clone()),
                    pay_planets: std::collections::BTreeSet::from([planet.clone()]),
                    trade_goods: 0,
                };
                tactical
                    .produce(owner, home, &smoke_order)
                    .expect("Smoke production failed");
                activation.cancel(&mut tactical);
                selected = Some(home);
            }
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).expect("Cannot create preview directory");
                get_screen_data()
                    .export_png(&directory.join("rust-galaxy-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        next_frame().await;
    }
}
