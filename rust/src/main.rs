use std::{env, fs, process};
use ti4_core::board::Board;

fn main() {
    let Some(path) = env::args().nth(1) else {
        eprintln!("Usage: ti4-core <map.json>");
        process::exit(2);
    };
    let result = fs::read_to_string(&path)
        .map_err(|e| e.to_string())
        .and_then(|json| Board::from_json(&json).map_err(|e| e.to_string()));
    match result {
        Ok(board) => println!("Loaded {} tiles", board.tiles().count()),
        Err(error) => {
            eprintln!("{path}: {error}");
            process::exit(1);
        }
    }
}
