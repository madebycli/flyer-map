//! Who asks. The edge has worked out who the person is and loaded their grants once; the rules trust neither beyond `decide`: the principal is a
//! label for the log, the access set is the source of rights.
use crate::limits::MAX_ID;
use fm_rights::AccessSet;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Caller {
    /// An opaque label of the person or guest (never a name): what the log calls `by`, and who holds a Gebiet taken over.
    pub principal: String,
    pub access: AccessSet,
}

impl Caller {
    pub fn new(principal: impl Into<String>, access: AccessSet) -> Caller {
        Caller { principal: principal.into(), access }
    }

    /// A label the log can keep: 1 to 64 characters, no control characters.
    pub fn is_valid(&self) -> bool {
        let n = self.principal.chars().count();
        (1..=MAX_ID).contains(&n) && !self.principal.chars().any(char::is_control)
    }
}
