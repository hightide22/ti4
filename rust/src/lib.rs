//! Platform independent game state. Rendering must consume state, never mutate it.
pub mod agenda;
pub mod board;
pub mod bot;
pub mod catalog;
pub mod combat;
pub mod exploration;
pub mod fire;
pub mod game;
pub mod hex;
pub mod objectives;
pub mod production;
pub mod save;
pub mod secrets;
mod serde_pairs;
pub mod tactical;
pub mod technology;
pub mod transactions;
pub mod turns;
