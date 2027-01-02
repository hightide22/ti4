//! Headless matches driven through the same rules and opponents as the viewer.
use crate::{board::Board, bot::Bot, game::Game, tactical::TacticalState, turns::Phase};
use serde::Serialize;
use std::time::Instant;

#[derive(Debug, Serialize)]
pub struct MatchReport {
    pub seed: u64,
    pub rounds: u32,
    pub steps: usize,
    pub winner: usize,
    pub points: Vec<u8>,
    pub elapsed_ms: u128,
}

#[derive(Debug, Serialize)]
pub struct RoundReport {
    pub seed: u64,
    pub completed_rounds: u32,
    pub steps: usize,
    pub winner: Option<usize>,
    pub elapsed_ms: u128,
}

/// Measure a fixed number of complete rounds using the normal bot and rules.
pub fn run_rounds(
    board: &Board,
    state: &mut TacticalState,
    game: &mut Game,
    seed: u64,
    rounds: u32,
    max_steps: usize,
) -> Result<RoundReport, String> {
    let start = Instant::now();
    let first = game.turns.round();
    let mut bot = Bot::default();
    for steps in 0..max_steps {
        let completed = game.turns.round().saturating_sub(first);
        if completed >= rounds || game.winner.is_some() {
            return Ok(RoundReport {
                seed,
                completed_rounds: completed,
                steps,
                winner: game.winner,
                elapsed_ms: start.elapsed().as_millis(),
            });
        }
        let progressed = bot
            .step(game, state, board, usize::MAX)
            .map_err(|e| format!("Round {}, step {steps}: {e}", game.turns.round()))?;
        if !progressed && game.winner.is_none() {
            if game.pending_resolution().is_some()
                || game.pending_mitosis().is_some()
                || game.has_pending_discards()
                || game.action_secret_window().is_some()
            {
                continue;
            }
            if game.turns.phase() != &Phase::Status {
                return Err(format!(
                    "Benchmark stalled in {:?}, step {steps}",
                    game.turns.phase()
                ));
            }
            if !game.status_started() {
                game.finish_status(state).map_err(str::to_owned)?;
            } else if game.pending_allocation().is_none() {
                game.next_round(board, state).map_err(str::to_owned)?;
            } else {
                return Err(format!("Command allocation stalled at step {steps}"));
            }
        }
    }
    Err(format!("Benchmark exceeded {max_steps} steps"))
}

pub fn run_match(
    board: &Board,
    state: &mut TacticalState,
    game: &mut Game,
    seed: u64,
    max_steps: usize,
    max_rounds: u32,
) -> Result<MatchReport, String> {
    run_match_with_policy(board, state, game, seed, max_steps, max_rounds, None)
}

pub fn run_match_with_policy(
    board: &Board,
    state: &mut TacticalState,
    game: &mut Game,
    seed: u64,
    max_steps: usize,
    max_rounds: u32,
    policy: Option<crate::neural::NeuralPolicy>,
) -> Result<MatchReport, String> {
    run_match_with_policy_for_seat(
        board, state, game, seed, max_steps, max_rounds, policy, None,
    )
}

/// Restrict a policy to one seat for paired training against baseline opponents.
pub fn run_match_with_policy_for_seat(
    board: &Board,
    state: &mut TacticalState,
    game: &mut Game,
    seed: u64,
    max_steps: usize,
    max_rounds: u32,
    policy: Option<crate::neural::NeuralPolicy>,
    seat: Option<usize>,
) -> Result<MatchReport, String> {
    let start = Instant::now();
    let mut bot = match seat {
        Some(seat) => Bot::with_policy_for_seat(policy, seat),
        None => Bot::with_policy(policy),
    };
    for steps in 0..max_steps {
        if let Some(winner) = game.winner {
            return Ok(MatchReport {
                seed,
                rounds: game.turns.round(),
                steps,
                winner,
                points: game.players.iter().map(|p| p.points).collect(),
                elapsed_ms: start.elapsed().as_millis(),
            });
        }
        if game.turns.round() > max_rounds {
            return Err(format!(
                "Round limit reached at round {}",
                game.turns.round()
            ));
        }
        let progressed = bot.step(game, state, board, usize::MAX).map_err(|e| {
            format!(
                "Round {}, step {steps}, strategy {:?}, active {}: {e}",
                game.turns.round(),
                game.strategy,
                game.turns.active()
            )
        })?;
        if !progressed && game.winner.is_none() {
            // Scoring can open a timing window during the status-phase step.
            // Let the bot resolve it before starting the status refresh.
            if game.pending_resolution().is_some()
                || game.pending_mitosis().is_some()
                || game.has_pending_discards()
                || game.action_secret_window().is_some()
            {
                continue;
            }
            if game.turns.phase() != &Phase::Status {
                return Err(format!(
                    "Match stalled in {:?}, round {}, step {steps}",
                    game.turns.phase(),
                    game.turns.round()
                ));
            }
            if !game.status_started() {
                game.finish_status(state)
                    .map_err(|e| format!("Round {}, step {steps}: {e}", game.turns.round()))?;
            } else if game.pending_allocation().is_none() {
                game.next_round(board, state).map_err(str::to_owned)?;
            } else {
                return Err(format!("Command allocation stalled at step {steps}"));
            }
        }
    }
    Err(format!(
        "Step limit reached in round {}",
        game.turns.round()
    ))
}
