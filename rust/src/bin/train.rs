//! Paired neuroevolution against the Rust opponents.
use std::{
    env,
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
    process,
};
use ti4_core::{
    board::Board,
    catalog,
    game::{Decks, Game},
    neural::NeuralPolicy,
    simulation,
    tactical::TacticalState,
};

struct Scenario {
    seed: u64,
    board: Board,
    state: TacticalState,
    players: Vec<(String, u8)>,
    seat: usize,
}

struct Random(u64);
impl Random {
    fn uniform(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 11) as f64 + 0.5) / ((1u64 << 53) as f64)
    }
    fn normal(&mut self) -> f64 {
        (-2.0 * self.uniform().ln()).sqrt() * (std::f64::consts::TAU * self.uniform()).cos()
    }
    fn mutate(&mut self, parent: &NeuralPolicy, sigma: f64) -> Result<NeuralPolicy, String> {
        NeuralPolicy::from_weights(
            parent
                .weights()
                .iter()
                .map(|&w| (w + sigma * self.normal()).clamp(-4.0, 4.0))
                .collect(),
        )
    }
}

fn seeds(value: &str) -> Result<Vec<u64>, String> {
    let result: Vec<_> = value
        .split(',')
        .map(|s| s.parse::<u64>().map_err(|_| format!("Invalid seed: {s}")))
        .collect::<Result<_, _>>()?;
    if result.is_empty() {
        return Err("At least one seed is required".into());
    }
    Ok(result)
}

fn evaluate(
    scenarios: &[Scenario],
    decks: &Decks,
    policy: Option<&NeuralPolicy>,
) -> Result<f64, String> {
    let mut total = 0.0;
    for scenario in scenarios {
        let mut state = scenario.state.clone();
        let mut game = Game::new(scenario.players.clone(), 0, decks.clone(), scenario.seed)
            .map_err(str::to_owned)?;
        let report = simulation::run_match_with_policy_for_seat(
            &scenario.board,
            &mut state,
            &mut game,
            scenario.seed,
            15000,
            50,
            policy.cloned(),
            Some(scenario.seat),
        )?;
        total += f64::from(report.points[scenario.seat])
            + if report.winner == scenario.seat {
                4.0
            } else {
                0.0
            };
    }
    Ok(total / scenarios.len() as f64)
}

fn run() -> Result<(), String> {
    let mut output = None;
    let mut initial = None;
    let mut faction = "sol".to_owned();
    let mut train_seeds = vec![7, 23];
    let mut validation_seeds = vec![41, 67];
    let mut population: usize = 6;
    let mut generations: usize = 3;
    let mut random_seed: u64 = 12345;
    for arg in env::args().skip(1) {
        if arg == "--help" {
            println!("train --output=NEW_PATH [--faction=sol|jolnar|letnev] [--initial=PATH] [--train-seeds=7,23] [--validation-seeds=41,67] [--population=6] [--generations=3] [--random-seed=12345]");
            return Ok(());
        } else if let Some(v) = arg.strip_prefix("--output=") {
            output = Some(PathBuf::from(v));
        } else if let Some(v) = arg.strip_prefix("--initial=") {
            initial = Some(PathBuf::from(v));
        } else if let Some(v) = arg.strip_prefix("--faction=") {
            faction = v.to_owned();
        } else if let Some(v) = arg.strip_prefix("--train-seeds=") {
            train_seeds = seeds(v)?;
        } else if let Some(v) = arg.strip_prefix("--validation-seeds=") {
            validation_seeds = seeds(v)?;
        } else if let Some(v) = arg.strip_prefix("--population=") {
            population = v.parse().map_err(|_| "Invalid population")?;
        } else if let Some(v) = arg.strip_prefix("--generations=") {
            generations = v.parse().map_err(|_| "Invalid generation count")?;
        } else if let Some(v) = arg.strip_prefix("--random-seed=") {
            random_seed = v.parse().map_err(|_| "Invalid random seed")?;
        } else {
            return Err(format!("Unknown option: {arg}"));
        }
    }
    let output: PathBuf = output.ok_or("--output is required")?;
    if output.exists() {
        return Err(format!("Output already exists: {}", output.display()));
    }
    if !matches!(faction.as_str(), "sol" | "jolnar" | "letnev") {
        return Err("The version-one policy supports sol, jolnar and letnev".into());
    }
    if !(2..=64).contains(&population) || !(1..=100).contains(&generations) || random_seed == 0 {
        return Err("Population must be 2..64, generations 1..100 and random seed nonzero".into());
    }
    if train_seeds.iter().any(|s| validation_seeds.contains(s)) {
        return Err("Training and validation seeds must be disjoint".into());
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_owned();
    let resources = root.join("assets/source/asyncti4/src/main/resources");
    let base = Board::from_json(
        &fs::read_to_string(root.join("maps/four_player.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let catalog = catalog::load_faction_setup(&resources)?;
    let decks = Decks::load(&resources)?;
    let scenarios = |seeds: &[u64]| -> Result<Vec<Scenario>, String> {
        seeds
            .iter()
            .enumerate()
            .map(|(index, &seed)| {
                let mut aliases = vec![faction.as_str()];
                aliases.extend(
                    ["hacan", "sol", "jolnar", "letnev"]
                        .into_iter()
                        .filter(|&f| f != faction)
                        .take(3),
                );
                aliases.rotate_left((seed as usize % 4 + index) % 4);
                let picks = aliases
                    .iter()
                    .map(|alias| {
                        catalog
                            .iter()
                            .find(|f| f.alias == *alias)
                            .cloned()
                            .ok_or_else(|| format!("Unknown faction {alias}"))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                let board = base.with_factions(&picks)?;
                let state = catalog::load_tactical(&board, &resources)?;
                let players = catalog::load_players(&board, &resources)?;
                let seat = players
                    .iter()
                    .position(|(f, _)| f == &faction)
                    .ok_or("Missing target seat")?;
                Ok(Scenario {
                    seed,
                    board,
                    state,
                    players,
                    seat,
                })
            })
            .collect()
    };
    let training = scenarios(&train_seeds)?;
    let validation = scenarios(&validation_seeds)?;
    let baseline = (match initial {
        Some(path) => NeuralPolicy::load(&path)?,
        None => NeuralPolicy::from_weights(vec![0.0; 183])?,
    })
    .with_faction_scope(&faction)?;
    let mut rng = Random(random_seed);
    let mut best = baseline.clone();
    let mut best_score = evaluate(&training, &decks, Some(&best))?;
    for generation in 0..generations {
        let sigma = 0.3 / (1.0 + generation as f64 * 0.5);
        let mut candidates = vec![(best_score, best.clone())];
        for _ in 1..population {
            let candidate = rng.mutate(&best, sigma)?;
            let score = evaluate(&training, &decks, Some(&candidate))?;
            candidates.push((score, candidate));
        }
        candidates.sort_by(|a, b| b.0.total_cmp(&a.0));
        (best_score, best) = candidates.remove(0);
        eprintln!(
            "Generation {} training score {:.3}",
            generation + 1,
            best_score
        );
    }
    let baseline_score = evaluate(&validation, &decks, Some(&baseline))?;
    let candidate_score = evaluate(&validation, &decks, Some(&best))?;
    let accepted = candidate_score > baseline_score;
    let payload = serde_json::json!({
        "version": 1, "policy": best.with_faction_scope(&faction)?,
        "training": {
            "environment": "rust", "faction": faction, "random_seed": random_seed,
            "population": population, "generations": generations,
            "train_seeds": train_seeds, "validation_seeds": validation_seeds,
            "training_score": best_score, "baseline_validation_score": baseline_score,
            "candidate_validation_score": candidate_score, "accepted": accepted,
            "fitness": "mean points plus four for a win"
        }
    });
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&output)
        .map_err(|e| format!("{}: {e}", output.display()))?;
    serde_json::to_writer_pretty(&mut file, &payload).map_err(|e| e.to_string())?;
    writeln!(file).map_err(|e| e.to_string())?;
    println!("Candidate saved to {}. Validation accepted: {accepted} ({baseline_score:.3} -> {candidate_score:.3})", output.display());
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mutation_is_reproducible_and_bounded() {
        let parent = NeuralPolicy::from_weights(vec![0.0; 183]).unwrap();
        let a = Random(123).mutate(&parent, 10.0).unwrap();
        let b = Random(123).mutate(&parent, 10.0).unwrap();
        assert_eq!(a.weights(), b.weights());
        assert!(a.weights().iter().all(|w| w.abs() <= 4.0));
    }
}
