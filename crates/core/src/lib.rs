//! Domain logic and storage for Cloister. No UI or Tauri dependencies.

pub mod blocking;
pub mod calendar;
pub mod db;
pub mod error;
pub mod planner;
pub mod reminders;
pub mod repo;
pub mod review;
pub mod scoreboard;
pub mod sessions;
pub mod settings;
pub mod shutdown;
pub mod time;
pub mod transfer;

pub use error::{Error, Result};
