//! What the person is told about what happened, in words.
use crate::ui::Snack;
use fm_domain::Reason;

/// What happened that the person should hear about, in words.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    /// The server said no to something the person did.
    No(Reason),
    /// The server has used up its day: edits wait on the device.
    Later,
    /// Access to the Aktion is gone.
    Shut,
    /// The app is older than the server.
    Update,
    /// Words of the app itself.
    Said(String),
    /// Something done that went well: said quietly (Plan 064 U9), not as a message.
    Done(String),
}

/// The words for what was heard.
pub fn snack_of(heard: &Heard) -> Snack {
    Snack::say(match heard {
        Heard::No(reason) => format!("Nicht gespeichert: {}", crate::model::words::reason(reason)),
        Heard::Later => "Der Server ist für heute voll. Deine Änderungen warten auf dem Gerät.".into(),
        Heard::Shut => "Du hast keinen Zugang mehr zu dieser Aktion.".into(),
        Heard::Update => "Es gibt eine neue Version der App. Bitte neu laden.".into(),
        Heard::Said(text) | Heard::Done(text) => text.clone(),
    })
}
