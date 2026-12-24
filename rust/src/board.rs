use crate::hex::Hex;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, Deserialize)]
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
