//! Platform independent game state. Rendering must consume state, never mutate it.
pub mod board;
pub mod catalog;
pub mod combat;
pub mod hex;
pub mod production;
pub mod tactical;
pub mod technology;
pub mod turns;
