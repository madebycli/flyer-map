//! The people of an Aktion: who is in it with which rights, and the invitations that are open. This is not part of the log of the Aktion (it
//! is kept in the directory, Plan 062 §3); the Aktion only ever sees the rights a caller comes with.
use fm_rights::{Grant, Role, Scope};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    pub principal: String,
    pub name: String,
    /// The rights in this Aktion. Empty for callers who may not manage people: they learn the names of those they work with, nothing more.
    pub grants: Vec<Grant>,
}

/// An invitation: whoever comes with the code gets the role at the scope.
/// The characters of an invitation code: letters and digits that cannot be mistaken for each other (no 0, O, 1, I).
pub const CODE_LETTERS: &str = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
/// An invitation code has this many of them.
pub const CODE_LEN: usize = 6;

/// Could this be an invitation code?
pub fn is_code(code: &str) -> bool {
    code.chars().count() == CODE_LEN && code.chars().all(|c| CODE_LETTERS.contains(c))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Invite {
    pub code: String,
    pub role: Role,
    pub scope: Scope,
    /// Until when the code can be used (ms).
    pub not_after: u64,
    pub by: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct People {
    pub people: Vec<Person>,
    /// The open invitations the caller may see (those for scopes it manages).
    pub invites: Vec<Invite>,
}

/// What a device asks of the directory about the people of its Aktion. Every answer is the list as it is afterwards.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "kebab-case")]
pub enum PeopleAsk {
    List,
    Invite {
        role: Role,
        scope: Scope,
    },
    /// Take an open invitation back.
    Withdraw {
        code: String,
    },
    /// Take one right of a person away.
    Revoke {
        principal: String,
        grant: Grant,
    },
}
