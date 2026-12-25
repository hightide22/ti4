use crate::hex::Hex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Tile {
    #[serde(flatten)]
    pub position: Hex,
    /// Keep IDs as strings: some systems have leading zeroes or letter suffixes.
    pub id: String,
    pub player: Option<String>,
    pub faction: Option<String>,
    pub unit_color: Option<String>,
    pub color: Option<[u8; 3]>,
}

#[derive(Deserialize)]
struct MapFile {
    tiles: Vec<Tile>,
    setup: Option<String>,
}

#[derive(Debug)]
pub enum MapError {
    Json(serde_json::Error),
    Empty,
    DuplicatePosition(Hex),
}

impl fmt::Display for MapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(e) => write!(f, "Invalid map JSON: {e}"),
            Self::Empty => write!(f, "Map has no tiles"),
            Self::DuplicatePosition(p) => write!(f, "Duplicate tile at {}, {}", p.q, p.r),
        }
    }
}

impl std::error::Error for MapError {}

#[derive(Debug, Clone)]
pub struct Board {
    tiles: BTreeMap<Hex, Tile>,
    setup: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FactionSetup {
    pub alias: String,
    #[serde(rename = "factionName")]
    pub name: String,
    #[serde(rename = "homeSystem")]
    pub home: String,
}

impl Board {
    pub fn from_json(json: &str) -> Result<Self, MapError> {
        let map: MapFile = serde_json::from_str(json).map_err(MapError::Json)?;
        if map.tiles.is_empty() {
            return Err(MapError::Empty);
        }
        let mut tiles = BTreeMap::new();
        for tile in map.tiles {
            let position = tile.position;
            if tiles.insert(position, tile).is_some() {
                return Err(MapError::DuplicatePosition(position));
            }
        }
        Ok(Self {
            tiles,
            setup: map.setup,
        })
    }

    pub fn starting_fleets(&self) -> bool {
        self.setup.as_deref() == Some("starting_fleets")
    }

    pub fn is_home_system(&self, position: Hex) -> bool {
        self.get(position).is_some_and(|tile| {
            tile.faction.is_some()
                || (tile.id == "51" && self.tiles().any(|t| t.faction.as_deref() == Some("ghost")))
        })
    }

    /// Replace the starter home systems while preserving their seat colors.
    pub fn with_factions(&self, factions: &[FactionSetup]) -> Result<Self, String> {
        let mut board = self.clone();
        let seats: Vec<_> = board
            .tiles
            .values()
            .filter(|t| t.faction.is_some())
            .map(|t| t.position)
            .collect();
        let unique: std::collections::BTreeSet<_> = factions.iter().map(|f| &f.alias).collect();
        if seats.len() != factions.len() || unique.len() != factions.len() {
            return Err("Choose a distinct faction for each seat".into());
        }
        let keleres: Vec<_> = factions
            .iter()
            .filter_map(|f| match f.alias.as_str() {
                "keleresm" => Some("mentak"),
                "keleresx" => Some("xxcha"),
                "keleresa" => Some("argent"),
                _ => None,
            })
            .collect();
        if keleres.len() > 1
            || keleres
                .iter()
                .any(|parent| unique.contains(&parent.to_string()))
        {
            return Err("Council Keleres must use one unchosen faction home system".into());
        }
        // Remove the old Creuss home if this board was already configured.
        board.tiles.retain(|_, t| t.id != "51");
        for (i, (&position, faction)) in seats.iter().zip(factions).enumerate() {
            let tile = board
                .tiles
                .get_mut(&position)
                .ok_or("Missing home system")?;
            tile.id = faction.home.clone();
            tile.faction = Some(faction.alias.clone());
            tile.player = Some(format!("Player {} · {}", i + 1, faction.name));
        }
        if let Some(index) = factions.iter().position(|f| f.alias == "ghost") {
            let gate = seats[index];
            let home = gate
                .neighbors()
                .into_iter()
                .find(|h| !board.tiles.contains_key(h))
                .or_else(|| {
                    gate.neighbors()
                        .into_iter()
                        .flat_map(|h| h.neighbors())
                        .find(|h| !board.tiles.contains_key(h))
                })
                .ok_or("No space for the Creuss home system")?;
            let gate_tile = board.tiles.get(&gate).ok_or("Missing Creuss gate")?;
            let tile = Tile {
                position: home,
                id: "51".into(),
                player: Some("The Ghosts of Creuss".into()),
                faction: None,
                unit_color: None,
                color: gate_tile.color,
            };
            board.tiles.insert(home, tile);
        }
        Ok(board)
    }

    pub fn get(&self, position: Hex) -> Option<&Tile> {
        self.tiles.get(&position)
    }

    pub fn tiles(&self) -> impl Iterator<Item = &Tile> {
        self.tiles.values()
    }

    pub fn neighbors(&self, position: Hex) -> impl Iterator<Item = &Tile> {
        position.neighbors().into_iter().filter_map(|p| self.get(p))
    }
}
