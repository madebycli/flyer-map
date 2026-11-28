//! Flyer Map 7 on Cloudflare (Plan 062 §3). The edge Worker carries the directory (`fm_directory`: who someone is, what they hold); behind
//! its `Akteure` sits one Durable Object per Aktion that runs `fm_aktion` over its own SQLite. Pieces of map lie in Workers KV under their names.
//!
//! [`serve`] is what the object answers over HTTP, worked out natively and tested; the rest is the platform (wasm only) and decides nothing.
pub mod serve;

#[cfg(target_arch = "wasm32")]
mod convert;
#[cfg(target_arch = "wasm32")]
mod entry;
#[cfg(target_arch = "wasm32")]
mod journal;
#[cfg(target_arch = "wasm32")]
mod kdf_web;
#[cfg(target_arch = "wasm32")]
mod object;
#[cfg(target_arch = "wasm32")]
mod pieces;
#[cfg(target_arch = "wasm32")]
mod stub;

/// How often an Aktion stores what was sent to it (ms), and how often the devices send: the beat (Plan 062 §5a).
pub const PACE_MS: u32 = 4_000;
