//! How people prove who they are in Flyer Map 6 (Plan 061 §3): [`invite`], [`token`], [`totp`], [`passkey`], [`recovery`].
//!
//! The rights (roles, scopes, grants, `decide`) are the crate `fm-rights` of Flyer Map 7 (Plan 062) and are passed on from here under their old
//! names, so that there is one copy of them.
//!
//! Everything here is pure. Time comes in as milliseconds, randomness as bytes: the caller owns the clock and the entropy source.
pub mod b64;
pub mod invite;
pub mod passkey;
pub mod recovery;
pub mod token;
pub mod totp;

pub use fm_rights::{
    arts_of, decide, may_enter, may_grant, AccessSet, Action, AktionId, Art, Capability, Decision, Denial, GebietId, Grant, GruppeId, OrgId, Resource, Role,
    Scope, ScopeColumns,
};
