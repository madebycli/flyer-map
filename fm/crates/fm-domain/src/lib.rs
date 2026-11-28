//! What an Aktion is (Plan 062 §4.1): its things, the events that change them, and what each event means.
//!
//! - [`World`]: the small part (Gruppen, Gebiete, Läufe), always held whole.
//! - [`Sheet`]: the marks and notes of one Gebiet, held only while the Gebiet is in use.
//! - [`Event`], [`Entry`]: one numbered thing that happened; [`apply`] is what it means. The state of an Aktion is `apply` over its entries and
//!   nothing else, on the server and on every device: this is the one copy of that function.
//! - [`Command`], [`judge::judge`]: what a device asks, and the rules that turn it into events or a [`Reason`]. [`handle`] is both in one step.
//! - [`Ctx`], [`effective`]: the one place the rules ask `fm_rights::decide`, and the rights that follow from the state.
//!
//! Everything here is pure. Time comes in as milliseconds, stamps come from the clock of whoever made the edit.
mod answer;
pub mod block;
mod caller;
pub mod clock;
mod command;
mod event;
mod handle;
mod ids;
pub mod judge;
pub mod key;
pub mod limits;
pub mod map;
mod model;
pub mod note;
mod rights;
mod sheet;
mod state;
pub mod status;
mod world;

pub use answer::{Answer, Reason, Refused, RingFault, Verdict, Why};
pub use caller::Caller;
pub use clock::OpId;
pub use command::{Body, Command, GebietIn, GruppeIn, LaufIn, MarkIn, NoteIn};
pub use event::{Entry, Event};
pub use fm_rights::{Action, AktionId, Art, GebietId, GruppeId, OrgId};
pub use handle::{handle, Frame, Handled};
pub use ids::{CommandId, LaufId, NoteId};
pub use key::{EntityKind, Key};
pub use limits::Limits;
pub use model::{Collected, Counts, Gebiet, Gruppe, Join, Lauf, LaufStatus, Notiz, Ring};
pub use rights::{effective, Ctx};
pub use sheet::{Mark, Sheet, Tally};
pub use state::{apply, apply_event, Sheets};
pub use status::Status;
pub use world::{Held, World};
