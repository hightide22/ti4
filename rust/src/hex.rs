use serde::{Deserialize, Serialize};

/// Axial coordinates, matching the existing map files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Hex {
    pub q: i32,
    pub r: i32,
}

impl Hex {
    pub fn neighbors(self) -> [Self; 6] {
        [(1, 0), (1, -1), (0, -1), (-1, 0), (-1, 1), (0, 1)].map(|(q, r)| Self {
            q: self.q + q,
            r: self.r + r,
        })
    }

    /// Pointy grid in world coordinates, with unit radius and positive Y upwards.
    pub fn world(self) -> (f64, f64) {
        (
            1.5 * f64::from(self.q),
            3_f64.sqrt() * (f64::from(self.r) + f64::from(self.q) / 2.0),
        )
    }
}
