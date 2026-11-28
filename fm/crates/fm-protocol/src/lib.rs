//! The protocol between a device and the server of an Aktion (Plan 062 §4.3). One ordered channel carries commands one way and answers, entries
//! and what is passing (who is there, how far a Gebiet is) the other; the same messages go over HTTP where a network lets no WebSocket through.
//!
//! Every frame says which version it speaks. New fields are added with a default, so a device and a server one step apart still understand
//! each other; a change that cannot be made that way raises [`VERSION`].
mod directory;
mod frame;
mod view;

pub use directory::{display_code, is_code, normalize_code, Invite, People, PeopleAsk, Person, CODE_LEN, CODE_LETTERS};
pub use frame::{ClientFrame, ClientMsg, Online, ProtocolError, ServerFrame, ServerMsg, You};
pub use view::{Catchup, SheetPage, Snapshot};

/// The protocol version in every frame.
pub const VERSION: u16 = 7;
/// Commands in one HTTP push.
pub const MAX_COMMANDS: usize = 100;
/// Entries in one catch-up answer.
pub const MAX_PAGE_ENTRIES: u32 = 1_000;
