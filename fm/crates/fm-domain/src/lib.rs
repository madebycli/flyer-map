//! What an Aktion is (Plan 062 §4.1): its things, the events that change them, and what each event means.
//!
//! - [`World`]: the small part (Gruppen, Gebiete, Läufe), always held whole.
//! - [`Sheet`]: the marks and notes of one Gebiet, held only while the Gebiet is in use.
//! - [`Event`], [`Entry`]: one numbered thing that happened; [`apply`] is what it means. The state of an Aktion is `apply` over its entries and
//!   nothing else, on the server and on every device: this is the one copy of that function.
//!
//! Everything here is pure. Time comes in as milliseconds, stamps come from the clock of whoever made the edit.
pub mod clock;
mod event;
mod ids;
pub mod key;
mod model;
pub mod note;
mod sheet;
mod state;
pub mod status;
mod world;

pub use clock::OpId;
pub use event::{Entry, Event};
pub use fm_rights::{AktionId, Art, GebietId, GruppeId, OrgId};
pub use ids::{CommandId, LaufId, NoteId};
pub use key::{EntityKind, Key};
pub use model::{Collected, Counts, Gebiet, Gruppe, Join, Lauf, LaufStatus, Notiz, Ring};
pub use sheet::{Mark, Sheet, Tally};
pub use state::{apply, Sheets};
pub use status::Status;
pub use world::{Held, World};
