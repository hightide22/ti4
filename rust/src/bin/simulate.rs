//! Run reproducible headless matches using the viewer's baseline opponents.
use std::{env, fs, path::PathBuf, process};
use ti4_core::{
    board::Board,
    catalog,
    game::{Decks, Game},
    simulation,
};

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let root = ti4_core::paths::project_root();
    let mut map = root.join("maps/three_player.json");
    let mut resources = root.join("assets/source/asyncti4/src/main/resources");
    let mut factions = Vec::new();
    let mut seeds = vec![42u64];
    let mut max_rounds = 50;
    let mut max_steps = 15000;
    let mut policy_path = None;
    let mut benchmark_rounds = None;
    for arg in env::args().skip(1) {
        if arg == "--help" {
            println!("simulate [--map=PATH] [--resources=PATH] [--factions=ALIAS,ALIAS,...] [--seeds=1,2,...] [--policy=PATH] [--max-rounds=N] [--max-steps=N] [--benchmark-rounds=N]");
            return Ok(());
        } else if let Some(v) = arg.strip_prefix("--benchmark-rounds=") {
            benchmark_rounds = Some(v.parse::<u32>().map_err(|_| "Invalid benchmark rounds")?);
        } else if let Some(v) = arg.strip_prefix("--policy=") {
            policy_path = Some(PathBuf::from(v));
        } else if let Some(v) = arg.strip_prefix("--map=") {
            map = v.into();
        } else if let Some(v) = arg.strip_prefix("--resources=") {
            resources = v.into();
        } else if let Some(v) = arg.strip_prefix("--factions=") {
            factions = v.split(',').map(str::to_owned).collect();
        } else if let Some(v) = arg.strip_prefix("--seeds=") {
            seeds = v
                .split(',')
                .map(|s| s.parse::<u64>().map_err(|_| format!("Invalid seed: {s}")))
                .collect::<Result<_, _>>()?;
        } else if let Some(v) = arg.strip_prefix("--max-rounds=") {
            max_rounds = v.parse().map_err(|_| "Invalid round limit")?;
        } else if let Some(v) = arg.strip_prefix("--max-steps=") {
            max_steps = v.parse().map_err(|_| "Invalid step limit")?;
        } else {
            return Err(format!("Unknown option: {arg}"));
        }
    }
    let json = fs::read_to_string(&map).map_err(|e| format!("{}: {e}", map.display()))?;
    let mut board = Board::from_json(&json).map_err(|e| e.to_string())?;
    if !factions.is_empty() {
        let catalog = catalog::load_faction_setup(&resources)?;
        let picks = factions
            .iter()
            .map(|alias| {
                catalog
                    .iter()
                    .find(|f| &f.alias == alias)
                    .cloned()
                    .ok_or_else(|| format!("Unknown faction: {alias}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        board = board.with_factions(&picks)?;
    }
    let initial = catalog::load_tactical(&board, &resources)?;
    let players = catalog::load_players(&board, &resources)?;
    let decks = Decks::load(&resources)?;
    let policy = policy_path
        .as_deref()
        .map(ti4_core::neural::NeuralPolicy::load)
        .transpose()?;
    if benchmark_rounds == Some(0) || (benchmark_rounds.is_some() && policy.is_some()) {
        return Err("Benchmark rounds must be positive and use the baseline policy".into());
    }
    for seed in seeds {
        let mut state = initial.clone();
        let mut game = Game::new(players.clone(), 0, decks.clone(), seed).map_err(str::to_owned)?;
        if let Some(rounds) = benchmark_rounds {
            let report =
                simulation::run_rounds(&board, &mut state, &mut game, seed, rounds, max_steps)?;
            println!(
                "{}",
                serde_json::to_string(&report).map_err(|e| e.to_string())?
            );
            continue;
        }
        let report = simulation::run_match_with_policy(
            &board,
            &mut state,
            &mut game,
            seed,
            max_steps,
            max_rounds,
            policy.clone(),
        )?;
        println!(
            "{}",
            serde_json::to_string(&report).map_err(|e| e.to_string())?
        );
    }
    Ok(())
}
