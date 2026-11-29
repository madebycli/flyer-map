//! The app's words for the codes of the server and the names of things. German, in one place.
use fm_domain::{note::Flag, Reason, RingFault, Status};
use fm_rights::Role;

pub fn reason(reason: &Reason) -> &'static str {
    match reason {
        Reason::Forbidden { .. } => "dafür fehlt dir das Recht",
        Reason::NotFound => "das gibt es nicht (mehr)",
        Reason::BadId | Reason::BadKey | Reason::BadValue | Reason::BadClock => "die Angabe ist ungültig",
        Reason::BadName => "der Name passt nicht (1 bis 80 Zeichen)",
        Reason::BadText => "der Text ist leer oder zu lang",
        Reason::ClockSkew => "die Uhr des Geräts geht falsch",
        Reason::BadRing { fault: RingFault::TooFewPoints } => "ein Gebiet braucht mindestens drei Punkte",
        Reason::BadRing { fault: RingFault::SelfCrossing } => "der Umriss kreuzt sich selbst",
        Reason::BadRing { fault: RingFault::TooSmall } => "das Gebiet ist zu klein",
        Reason::BadRing { .. } => "der Umriss ist ungültig",
        Reason::TooLarge { .. } => "das ist zu viel auf einmal",
        Reason::LimitReached { .. } => "die Aktion hat davon schon so viele, wie sie darf",
        Reason::Exists => "das gibt es schon",
        Reason::Deleted => "das wurde gelöscht",
        Reason::NotDeleted => "das ist nicht gelöscht",
        Reason::RevMismatch { .. } => "jemand anderes hat es inzwischen geändert",
        Reason::WrongArt => "das passt nicht zur Art des Gebiets",
        Reason::BadParent => "die Gruppe oder das Hauptgebiet passt nicht",
        Reason::OutsideParent => "das Teilgebiet muss im Hauptgebiet liegen",
        Reason::Overlaps { .. } => "es überdeckt ein anderes Gebiet",
        Reason::HasChildren => "es hängt noch etwas daran",
        Reason::InUse => "das Gebiet ist gerade in Arbeit",
        Reason::NotFree => "das Gebiet hat schon jemand übernommen",
        Reason::NotCollected => "das Gebiet hat niemand übernommen",
        Reason::NotLeaf => "nur ein Gebiet ohne Teilgebiete kann übernommen werden",
        Reason::RunActive => "dort läuft schon ein Lauf",
        Reason::RunEnded => "der Lauf ist schon zu Ende",
        Reason::ConfirmMismatch { .. } => "inzwischen hat sich etwas geändert, bitte noch einmal prüfen",
        Reason::CidReused => "doppelt gesendet",
        Reason::Storage => "der Server konnte es gerade nicht speichern",
        Reason::Quota => "der Server ist für heute voll",
    }
}

pub fn status(status: Status) -> &'static str {
    match status {
        Status::Open => "Offen",
        Status::Completed => "Erledigt",
        Status::Later => "Später",
        Status::NotDeliverable => "Geht nicht",
    }
}

pub fn role(role: Role) -> &'static str {
    match role {
        Role::Owner => "Inhaber",
        Role::Admin => "Leitung der Aktion",
        Role::Lead => "Gruppenleitung",
        Role::Member => "Mitglied",
        Role::Helper => "Helfer",
        Role::Viewer => "Zuschauen",
    }
}

/// What a role may do, in a few words (from `fm_rights::Role::capabilities` and `works_in`).
pub fn role_does(role: Role) -> &'static str {
    match role {
        Role::Owner => "Alles, auch die Sicherheit der Organisation",
        Role::Admin => "Alles in der Aktion: Gebiete, Gruppen, Läufe, Team",
        Role::Lead => "Führt eine Gruppe: Gebiete zeichnen, Läufe, Mitglieder einladen",
        Role::Member => "Verteilt und startet Läufe",
        Role::Helper => "Holt ab: übernimmt Abholgebiete",
        Role::Viewer => "Sieht nur, wie weit es ist",
    }
}

pub fn flag(flag: Flag) -> &'static str {
    flag.label()
}

/// "vor 5 Min.", "vor 2 Std.", "gerade eben": how long ago, from milliseconds.
pub fn ago(ms: u64) -> String {
    let min = ms / 60_000;
    match min {
        0 => "gerade eben".into(),
        1..=59 => format!("vor {min} Min."),
        _ if min < 48 * 60 => format!("vor {} Std.", min / 60),
        _ => format!("vor {} Tagen", min / (24 * 60)),
    }
}

/// "1 Haus", "12 Häuser".
pub fn houses(n: u32) -> String {
    if n == 1 {
        "1 Haus".into()
    } else {
        format!("{n} Häuser")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_and_numbers_read_as_people_say_them() {
        assert_eq!(ago(0), "gerade eben");
        assert_eq!(ago(59_999), "gerade eben");
        assert_eq!(ago(5 * 60_000), "vor 5 Min.");
        assert_eq!(ago(125 * 60_000), "vor 2 Std.");
        assert_eq!(ago(3 * 24 * 60 * 60_000), "vor 3 Tagen");
        assert_eq!(houses(1), "1 Haus");
        assert_eq!(houses(0), "0 Häuser");
    }

    #[test]
    fn every_reason_has_words() {
        for r in [Reason::NotFound, Reason::Quota, Reason::Overlaps { with: None }, Reason::RevMismatch { current: 2 }] {
            assert!(!reason(&r).is_empty());
        }
    }
}
