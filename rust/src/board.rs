use crate::hex::Hex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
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
    /// Clockwise seat number when the map specifies seating.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<usize>,
    /// Connected sides in Hex::neighbors order. Hyperlanes are not systems.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hyperlanes: Vec<[usize; 2]>,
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
    InvalidHyperlane(Hex),
    InvalidSeats,
}

impl fmt::Display for MapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(e) => write!(f, "Invalid map JSON: {e}"),
            Self::Empty => write!(f, "Map has no tiles"),
            Self::DuplicatePosition(p) => write!(f, "Duplicate tile at {}, {}", p.q, p.r),
            Self::InvalidHyperlane(p) => write!(f, "Invalid hyperlane at {}, {}", p.q, p.r),
            Self::InvalidSeats => write!(f, "Home seats must be unique and numbered from zero"),
        }
    }
}

impl std::error::Error for MapError {}

#[derive(Debug, Clone)]
pub struct Board {
    tiles: BTreeMap<Hex, Tile>,
    setup: Option<String>,
    adjacency: BTreeMap<Hex, Vec<Hex>>,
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
            if tile
                .hyperlanes
                .iter()
                .any(|[a, b]| *a >= 6 || *b >= 6 || a == b)
            {
                return Err(MapError::InvalidHyperlane(position));
            }
            if tiles.insert(position, tile).is_some() {
                return Err(MapError::DuplicatePosition(position));
            }
        }
        let homes: Vec<_> = tiles.values().filter(|t| t.faction.is_some()).collect();
        if homes.iter().any(|t| t.seat.is_some())
            && homes.iter().filter_map(|t| t.seat).collect::<BTreeSet<_>>()
                != (0..homes.len()).collect()
        {
            return Err(MapError::InvalidSeats);
        }
        let mut board = Self {
            tiles,
            setup: map.setup,
            adjacency: BTreeMap::new(),
        };
        board.rebuild_adjacency();
        Ok(board)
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
        let seats: Vec<_> = board.homes().into_iter().map(|t| t.position).collect();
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
                seat: None,
                hyperlanes: Vec::new(),
            };
            board.tiles.insert(home, tile);
        }
        board.rebuild_adjacency();
        Ok(board)
    }

    pub fn get(&self, position: Hex) -> Option<&Tile> {
        self.tiles.get(&position)
    }

    pub fn tiles(&self) -> impl Iterator<Item = &Tile> {
        self.tiles.values()
    }

    /// Legacy maps retain coordinate order when no seat numbers are provided.
    pub fn homes(&self) -> Vec<&Tile> {
        let mut homes: Vec<_> = self
            .tiles
            .values()
            .filter(|t| t.faction.is_some())
            .collect();
        homes.sort_by_key(|t| (t.seat.unwrap_or(usize::MAX), t.position));
        homes
    }

    /// Follow each printed connection independently, including chains of lanes.
    pub fn neighbors(&self, position: Hex) -> impl Iterator<Item = &Tile> {
        self.adjacency
            .get(&position)
            .into_iter()
            .flatten()
            .filter_map(|p| self.tiles.get(p))
    }

    fn rebuild_adjacency(&mut self) {
        self.adjacency = self
            .tiles
            .values()
            .filter(|t| t.hyperlanes.is_empty())
            .map(|t| (t.position, self.connected_systems(t.position)))
            .collect();
    }

    fn connected_systems(&self, position: Hex) -> Vec<Hex> {
        let mut found = Vec::new();
        let mut systems = BTreeSet::new();
        let mut visited = BTreeSet::new();
        let mut queue: Vec<_> = position
            .neighbors()
            .into_iter()
            .enumerate()
            .map(|(side, p)| (p, (side + 3) % 6))
            .collect();
        queue.reverse();
        while let Some((p, entry)) = queue.pop() {
            if p == position || !visited.insert((p, entry)) {
                continue;
            }
            let Some(tile) = self.get(p) else { continue };
            if tile.hyperlanes.is_empty() {
                if systems.insert(p) {
                    found.push(p);
                }
            } else {
                for &[a, b] in &tile.hyperlanes {
                    let exit = if a == entry {
                        Some(b)
                    } else if b == entry {
                        Some(a)
                    } else {
                        None
                    };
                    if let Some(exit) = exit {
                        queue.push((p.neighbors()[exit], (exit + 3) % 6));
                    }
                }
            }
        }
        found
    }
}
