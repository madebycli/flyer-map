//! The directory of Flyer Map (Plan 061, moved from the server of 6 for Plan 062): people, sign-in (password, passkeys, a second factor,
//! recovery), sessions, invitations, grants and the audit, under `/v6`, over the D1 database; and the way to the Aktion of each Aktion.
//!
//! `akteur` (directory → Aktion: the link that says who asks, the kick that ends connections), `directory` (queries on the database, one
//! file per table), `auth` (sign-in ceremonies and the caller of a request), `api` (the HTTP handlers), `app` (puts a request through:
//! origin check, caller, route, log line). Storage, time, randomness and key derivation come in through `Env` and `flyermap_host::db`.
pub mod akteur;
pub mod api;
pub mod app;
pub mod auth;
pub mod config;
pub mod directory;
pub mod env;
pub mod error;
pub mod kdf;
pub mod link;
pub mod seal;

pub use app::App;
pub use env::Env;

/// The directory schema, applied by tools and tests (`wrangler d1 migrations` uses the same files).
pub const SCHEMA: &str = include_str!("../migrations/0001_directory.sql");
