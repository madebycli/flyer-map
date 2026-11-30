//! Field notes: a quick flag and/or a short text on a street, a house or a whole Gebiet. The note itself is `model::Notiz`; here are its flag, the
//! keys a note may hang on and the one rule for its text.
use serde::{Deserialize, Serialize};

pub const NOTE_TEXT_MAX: usize = 500;
pub const PIN_TITLE_MAX: usize = 160;

/// A Sonder-Marker (Plan 064 P8, as v5): something to fetch at a house or a street piece, with a title and how it stands. It rides on a note
/// (whose text is its hint) and never counts as progress.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pin {
    pub title: String,
    pub status: PinStatus,
}

/// How a Sonder-Marker stands (v5: open, collected, unavailable, needs-follow-up).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PinStatus {
    Open,
    Collected,
    Unavailable,
    NeedsFollowUp,
}

impl PinStatus {
    pub const ALL: [PinStatus; 4] = [PinStatus::Open, PinStatus::Collected, PinStatus::NeedsFollowUp, PinStatus::Unavailable];
    pub fn label(self) -> &'static str {
        match self {
            PinStatus::Open => "Offen",
            PinStatus::Collected => "Abgeholt",
            PinStatus::Unavailable => "Nicht da",
            PinStatus::NeedsFollowUp => "Nachfassen",
        }
    }
}

/// A pin with its title cleaned as every text is; `None` when no title is left.
pub fn clean_pin(pin: &Pin) -> Option<Pin> {
    let title = clean(&pin.title, PIN_TITLE_MAX);
    (!title.is_empty()).then_some(Pin { title, status: pin.status })
}

/// What a flag says in one tap. `Dog` and `Danger` are no longer offered but may sit in older notes: they are still read, shown and synced.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Flag {
    Locked,
    Nope,
    Full,
    Again,
    Info,
    Dog,
    Danger,
}

impl Flag {
    /// The order of the picker; legacy flags last.
    pub const ALL: [Flag; 7] = [Flag::Locked, Flag::Nope, Flag::Full, Flag::Again, Flag::Info, Flag::Dog, Flag::Danger];
    pub const OFFERED: [Flag; 5] = [Flag::Locked, Flag::Nope, Flag::Full, Flag::Again, Flag::Info];

    pub fn as_str(self) -> &'static str {
        match self {
            Flag::Locked => "locked",
            Flag::Nope => "nope",
            Flag::Full => "full",
            Flag::Again => "again",
            Flag::Info => "info",
            Flag::Dog => "dog",
            Flag::Danger => "danger",
        }
    }
    pub fn parse(text: &str) -> Option<Flag> {
        Flag::ALL.into_iter().find(|f| f.as_str() == text)
    }
    pub fn label(self) -> &'static str {
        match self {
            Flag::Dog => "Hund",
            Flag::Locked => "Kein Zutritt",
            Flag::Nope => "Keine Werbung",
            Flag::Full => "Briefkasten voll",
            Flag::Again => "Nochmal kommen",
            Flag::Danger => "Gefahr",
            Flag::Info => "Hinweis",
        }
    }
}

/// `s:`/`h:` for a street piece or a house, `a:<areaId>` for a whole Gebiet; 1 to 80 characters of `A-Za-z0-9#:._~@-` after the prefix.
pub fn is_note_key(key: &str) -> bool {
    let Some((prefix, id)) = key.split_at_checked(2) else { return false };
    matches!(prefix, "s:" | "h:" | "a:") && (1..=80).contains(&id.chars().count()) && id.chars().all(|c| c.is_ascii_alphanumeric() || "#:._~@-".contains(c))
}

fn is_control(c: char) -> bool {
    matches!(c, '\u{0}'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' | '\u{7f}')
}

/// Control characters out, whitespace trimmed, length capped (in UTF-16 units, as JavaScript counts): the same rule on device and server.
pub fn clean_text(value: &str) -> String {
    clean(value, NOTE_TEXT_MAX)
}

fn clean(value: &str, max: usize) -> String {
    let kept: String = value.chars().filter(|c| !is_control(*c)).collect();
    let trimmed = kept.trim_matches(|c: char| c.is_whitespace() || c == '\u{FEFF}');
    let mut units = 0;
    trimmed
        .chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= max
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_flags_and_text() {
        assert!(is_note_key("a:area_n") && is_note_key("s:12~3") && is_note_key("h:w9"));
        assert!(!is_note_key("x:1") && !is_note_key("a:") && !is_note_key("a"));
        assert_eq!(Flag::parse("dog"), Some(Flag::Dog));
        assert_eq!(Flag::parse("cat"), None);
        assert_eq!(clean_text("  hi\u{0007}\tthere \n"), "hi\tthere");
        assert_eq!(clean_text(&"x".repeat(600)).len(), 500);
        assert_eq!(clean_text(&"😀".repeat(300)).chars().count(), 250, "an emoji is two units, as in JavaScript");
        let pin = |title: &str| Pin { title: title.into(), status: PinStatus::Open };
        assert_eq!(clean_pin(&pin(" \u{0007} ")), None);
        assert_eq!(clean_pin(&pin(&"x".repeat(200))).map(|p| p.title.len()), Some(160));
        assert_eq!(serde_json::to_string(&PinStatus::NeedsFollowUp).unwrap(), "\"needs-follow-up\"");
    }
}
