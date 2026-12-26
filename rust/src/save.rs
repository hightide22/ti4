//! Versioned local saves. A save includes hidden decks and the random generator
//! state, so it should be treated as private game data.
use crate::{board::Board, game::Game, tactical::TacticalState};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct Snapshot {
    version: u32,
    board: String,
    game: Game,
    tactical: TacticalState,
}

fn board_id(board: &Board) -> Result<String, String> {
    serde_json::to_string(&(board.starting_fleets(), board.tiles().collect::<Vec<_>>()))
        .map_err(|e| e.to_string())
}

pub fn encode(board: &Board, game: &Game, tactical: &TacticalState) -> Result<String, String> {
    if tactical.active.is_some() || game.strategy.is_some() {
        return Err("Finish the current action before saving".into());
    }
    let snapshot = Snapshot {
        version: VERSION,
        board: board_id(board)?,
        game: game.clone(),
        tactical: tactical.clone(),
    };
    serde_json::to_string(&snapshot).map_err(|e| e.to_string())
}

pub fn decode(board: &Board, data: &str) -> Result<(Game, TacticalState), String> {
    let mut snapshot: Snapshot = serde_json::from_str(data).map_err(|e| e.to_string())?;
    if snapshot.version != VERSION {
        return Err("Unsupported save version".into());
    }
    if snapshot.board != board_id(board)? {
        return Err("Save belongs to a different map".into());
    }
    if snapshot.tactical.active.is_some() || snapshot.game.strategy.is_some() {
        return Err("Save contains an unfinished action".into());
    }
    snapshot.game.migrate_resolution_queue();
    snapshot.tactical.home_systems = board
        .tiles()
        .filter(|t| board.is_home_system(t.position))
        .map(|t| t.position)
        .collect();
    if snapshot.tactical.home_owners.is_empty() {
        let mut homes: Vec<_> = board.tiles().filter(|t| t.faction.is_some()).collect();
        homes.sort_by_key(|t| t.position);
        for (seat, tile) in homes.into_iter().enumerate() {
            let home = if tile.faction.as_deref() == Some("ghost") {
                board
                    .tiles()
                    .find(|t| t.id == "51")
                    .map_or(tile.position, |t| t.position)
            } else {
                tile.position
            };
            snapshot.tactical.home_owners.insert(home, seat);
        }
    }
    if snapshot.game.turns.phase() != &crate::turns::Phase::Status {
        snapshot.game.refresh_heroes(&mut snapshot.tactical);
    }
    Ok((snapshot.game, snapshot.tactical))
}

pub fn write(
    path: &Path,
    board: &Board,
    game: &Game,
    tactical: &TacticalState,
) -> Result<(), String> {
    let data = encode(board, game, tactical)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, data).map_err(|e| e.to_string())?;
    fs::rename(&temporary, path).map_err(|e| e.to_string())
}

pub fn read(path: &Path, board: &Board) -> Result<(Game, TacticalState), String> {
    let data = fs::read_to_string(path).map_err(|e| e.to_string())?;
    decode(board, &data)
}
