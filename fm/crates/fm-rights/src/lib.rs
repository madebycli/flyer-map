//! The rights of Flyer Map (Plan 062 §4.1).
//!
//! - [`Role`], [`Capability`], [`Scope`], [`Grant`], [`AccessSet`]: what a person or guest may do, where.
//! - [`decide`]: the one function every right goes through, on the server and on the device. Nothing else decides.
//! - [`may_grant`]: who may hand out which role where (no escalation).
//!
//! Everything here is pure. Time comes in as milliseconds: the caller owns the clock.
mod access;
mod action;
mod grant;
mod ids;
mod resource;
mod role;
mod scope;

pub use access::{arts_of, decide, may_enter, may_grant, AccessSet, Decision, Denial};
pub use action::Action;
pub use grant::Grant;
pub use ids::{AktionId, GebietId, GruppeId, OrgId};
pub use resource::{Art, Resource};
pub use role::{Capability, Role};
pub use scope::{Scope, ScopeColumns};
