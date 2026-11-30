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
/// The characters of an invitation code (those of the directory: Crockford's base 32, nothing that looks like something else).
pub const CODE_LETTERS: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// An invitation code has this many of them.
pub const CODE_LEN: usize = 10;

/// What people type or read out, brought to the stored form: upper case, no spaces or dashes, `O` is `0`, `I` and `L` are `1`.
pub fn normalize_code(input: &str) -> Option<String> {
    let code: String = input
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            other => other,
        })
        .collect();
    (code.chars().count() == CODE_LEN && code.chars().all(|c| CODE_LETTERS.contains(c))).then_some(code)
}

/// Could this be an invitation code?
pub fn is_code(input: &str) -> bool {
    normalize_code(input).is_some()
}

/// `ABCDE-FGHJK`: easier to read out and to type.
pub fn display_code(code: &str) -> String {
    match (code.get(..CODE_LEN / 2), code.get(CODE_LEN / 2..)) {
        (Some(a), Some(b)) if !b.is_empty() => format!("{a}-{b}"),
        _ => code.to_string(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Invite {
    /// How the directory names it (to withdraw it).
    pub id: String,
    /// The code, as far as it is known here: the directory shows it once, when it is made.
    #[serde(default)]
    pub code: String,
    pub role: Role,
    pub scope: Scope,
    /// Until when the code can be used (ms).
    pub not_after: u64,
    pub by: String,
    /// What it is called (P5: who it is for, where it hangs); empty when it was given no name.
    #[serde(default)]
    pub label: String,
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
        #[serde(default)]
        label: String,
    },
    /// Give an open invitation another name; with `valid_days`, it holds from now for so many days.
    Change {
        id: String,
        label: String,
        valid_days: Option<u32>,
    },
    /// Take an open invitation back.
    Withdraw {
        id: String,
    },
    /// Take one right of a person away.
    Revoke {
        principal: String,
        grant: Grant,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_is_read_as_people_write_it() {
        assert_eq!(normalize_code("abcde-fghjk").as_deref(), Some("ABCDEFGHJK"));
        assert_eq!(normalize_code(" O1I2L 34567 ").as_deref(), Some("0112134567"), "O is zero, I and L are one");
        assert_eq!(normalize_code("ABCDEFGHJ"), None, "too short");
        assert_eq!(normalize_code("ABCDEFGHJU"), None, "U is not a letter of codes");
        assert_eq!(display_code("ABCDEFGHJK"), "ABCDE-FGHJK");
    }
}
