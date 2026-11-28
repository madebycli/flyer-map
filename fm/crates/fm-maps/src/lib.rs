//! Map data as cells (Plan 062 §5). The world is cut by a fixed grid (`fm_domain::map`); for each cell, the device of whoever draws a
//! Gebiet fetches the raw data once, derives its houses and street pieces with the street engine, and uploads the result as a piece named
//! by its content. Every other device loads the pieces a Gebiet has pinned and puts the Gebiet together from them.
//!
//! The same raw data must give the same bytes on every device, or the name by content would be worthless: the order of the source, the
//! order of the engine's output and the last digits of a coordinate must not show in them. The tests hold that.
mod assemble;
mod derive;
pub mod made_up;
mod piece;

pub use assemble::{assemble, ground, pins};
pub use derive::{derive, fetch_box, overpass_query, MapError, ENGINE};
pub use piece::{looks_like_piece, name_of, Piece, PieceHouse, PieceStreet, FORMAT, HEAD};
