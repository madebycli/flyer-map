//! A Lauf as its page shows it (Plan 064 P6): who set how many houses in it. A mark counts for a Lauf when it was set in its Gebiet while
//! the Lauf ran (from its start to its end, or until now), by the time stamp of the mark; it counts for whoever set it last.
use fm_domain::{EntityKind, Lauf, Sheet, Status};

/// Per person (as the log names them, `by`): houses set in the Lauf, most first, then by name.
pub fn who_did(sheet: &Sheet, lauf: &Lauf, now_ms: u64) -> Vec<(String, u32)> {
    let until = lauf.ended_at.unwrap_or(now_ms);
    let mut by: std::collections::BTreeMap<&str, u32> = std::collections::BTreeMap::new();
    for (key, mark) in &sheet.marks {
        if mark.removed || mark.status == Status::Open || key.kind() != Some(EntityKind::House) {
            continue;
        }
        let Some(at) = mark.op.decode().map(|c| c.wall) else { continue };
        if (lauf.started_at..=until).contains(&at) {
            *by.entry(mark.by.as_str()).or_default() += 1;
        }
    }
    let mut v: Vec<(String, u32)> = by.into_iter().map(|(p, n)| (p.to_string(), n)).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v
}

/// "1 h 05 min", "12 min": how long from `from` to `to` (ms).
pub fn duration(from: u64, to: u64) -> String {
    let min = to.saturating_sub(from) / 60_000;
    match (min / 60, min % 60) {
        (0, m) => format!("{m} min"),
        (h, m) => format!("{h} h {m:02} min"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fm_domain::{clock::encode_clock, clock::ClockState, GebietId, Join, Key, LaufId, LaufStatus, Mark};

    fn mark(sheet: &mut Sheet, key: Key, status: Status, at: u64, by: &str) {
        let op = encode_clock(&ClockState { wall: at, counter: 0, node: "n".into() });
        sheet.marks.insert(key, Mark { status, op, by: by.into(), removed: false });
    }

    #[test]
    fn who_set_how_many_houses_while_the_lauf_ran() {
        let lauf = Lauf {
            id: LaufId::new("l"),
            gebiet: GebietId::new("g"),
            persons: 2,
            join: Join::Team,
            status: LaufStatus::Ended,
            started_at: 1_000_000,
            ended_at: Some(2_000_000),
            houses: 0,
            by: "anna".into(),
            rev: 1,
        };
        let mut s = Sheet::default();
        mark(&mut s, Key::house("1"), Status::Completed, 1_000_000, "anna");
        mark(&mut s, Key::house("2"), Status::Later, 1_500_000, "anna");
        mark(&mut s, Key::house("3"), Status::Completed, 1_600_000, "ben");
        mark(&mut s, Key::house("8"), Status::NotDeliverable, 1_700_000, "aaron");
        // before and after the Lauf, a street, a house set back to open, one cleaned away: none of them count
        mark(&mut s, Key::house("4"), Status::Completed, 999_999, "ben");
        mark(&mut s, Key::house("5"), Status::Completed, 2_000_001, "ben");
        mark(&mut s, Key::segment("s"), Status::Completed, 1_500_000, "ben");
        mark(&mut s, Key::house("6"), Status::Open, 1_500_000, "ben");
        mark(&mut s, Key::house("7"), Status::Completed, 1_500_000, "ben");
        s.marks.get_mut(&Key::house("7")).unwrap().removed = true;
        // most first; the same number by name
        assert_eq!(who_did(&s, &lauf, 9_000_000), [("anna".to_string(), 2), ("aaron".to_string(), 1), ("ben".to_string(), 1)]);
        // still running: until now
        let running = Lauf { ended_at: None, status: LaufStatus::Active, ..lauf };
        assert_eq!(who_did(&s, &running, 3_000_000).iter().map(|x| x.1).sum::<u32>(), 5);
    }

    #[test]
    fn how_long() {
        assert_eq!(duration(0, 12 * 60_000 + 59_999), "12 min");
        assert_eq!(duration(0, 65 * 60_000), "1 h 05 min");
        assert_eq!(duration(5, 0), "0 min");
    }
}
