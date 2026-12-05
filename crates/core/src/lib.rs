//! Domain logic and storage for Deep Work. No UI or Tauri dependencies.

pub mod db;
pub mod error;
pub mod planner;
pub mod repo;
pub mod scoreboard;
pub mod sessions;
pub mod settings;
pub mod time;

pub use error::{Error, Result};
