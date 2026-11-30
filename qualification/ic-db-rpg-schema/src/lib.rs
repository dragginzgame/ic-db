//! Compiled schema and record types for the local RPG Explorer fixture.

mod model;

pub use model::*;

ic_db::include_schema!();

mod fixtures;
pub use fixtures::{characters, grid};
