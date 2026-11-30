//! What the team did (Plan 064 P7, as v5): per person how many houses since a moment (today) and when last, and the latest changes. From
//! the marks the device holds, by the time stamp of each mark; a mark counts for whoever set it last. Pure, tested without a browser.
use fm_domain::{EntityKind, GebietId, Key, Sheet, Status};
use std::collections::BTreeMap;

/// One person's day: houses set since the moment asked, and the time of the last one (ms).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Day {
    pub houses: u32,
    pub last: u64,
}

/// One change: where, which house, its status now, who, when (ms).
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub gebiet: GebietId,
    pub key: Key,
    pub status: Status,
    pub by: String,
    pub at: u64,
}

/// Per person (as the log names them), the houses set since `since` (ms) in these sheets.
pub fn days<'a>(sheets: impl IntoIterator<Item = &'a Sheet>, since: u64) -> BTreeMap<String, Day> {
    let mut out: BTreeMap<String, Day> = BTreeMap::new();
    for s in sheets {
        for (key, m) in &s.marks {
            if m.removed || m.status == Status::Open || key.kind() != Some(EntityKind::House) {
                continue;
            }
            let Some(at) = m.op.decode().map(|c| c.wall) else { continue };
            if at < since {
                continue;
            }
            let d = out.entry(m.by.clone()).or_default();
            d.houses += 1;
            d.last = d.last.max(at);
        }
    }
    out
}

/// The latest `n` changes to houses in these sheets, newest first.
pub fn latest<'a>(sheets: impl IntoIterator<Item = (&'a GebietId, &'a Sheet)>, n: usize) -> Vec<Change> {
    let mut all: Vec<Change> = sheets
        .into_iter()
        .flat_map(|(g, s)| {
            s.marks
                .iter()
                .filter(|(k, m)| !m.removed && k.kind() == Some(EntityKind::House))
                .filter_map(move |(k, m)| Some(Change { gebiet: g.clone(), key: k.clone(), status: m.status, by: m.by.clone(), at: m.op.decode()?.wall }))
        })
        .collect();
    all.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.key.cmp(&b.key)));
    all.truncate(n);
    all
}

/// The start of the day of `now` in the time zone `offset_min` east of UTC (ms).
pub fn start_of_day(now: u64, offset_min: i64) -> u64 {
    let day = 24 * 60 * 60_000_i64;
    let local = now as i64 + offset_min * 60_000;
    (local - local.rem_euclid(day) - offset_min * 60_000).max(0) as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use fm_domain::{clock::encode_clock, clock::ClockState, Mark};

    fn mark(s: &mut Sheet, key: Key, status: Status, at: u64, by: &str) {
        let op = encode_clock(&ClockState { wall: at, counter: 0, node: "n".into() });
        s.marks.insert(key, Mark { status, op, by: by.into(), removed: false });
    }

    #[test]
    fn who_did_how_much_today_and_when_last() {
        let (mut a, mut b) = (Sheet::default(), Sheet::default());
        mark(&mut a, Key::house("1"), Status::Completed, 1_000, "anna");
        mark(&mut a, Key::house("2"), Status::Later, 3_000, "anna");
        mark(&mut b, Key::house("3"), Status::Completed, 2_000, "ben");
        // yesterday, a street, set back to open: none of them count
        mark(&mut b, Key::house("4"), Status::Completed, 500, "ben");
        mark(&mut b, Key::segment("s"), Status::Completed, 2_000, "ben");
        mark(&mut b, Key::house("5"), Status::Open, 2_000, "ben");
        let d = days([&a, &b], 1_000);
        assert_eq!(d["anna"], Day { houses: 2, last: 3_000 });
        assert_eq!(d["ben"], Day { houses: 1, last: 2_000 });
        let (ga, gb) = (GebietId::new("a"), GebietId::new("b"));
        let l = latest([(&ga, &a), (&gb, &b)], 3);
        assert_eq!(l.iter().map(|c| (c.key.as_str(), c.at)).collect::<Vec<_>>(), [("h:2", 3_000), ("h:3", 2_000), ("h:5", 2_000)]);
    }

    #[test]
    fn a_day_begins_at_local_midnight() {
        let h = 60 * 60_000;
        // 01:30 UTC on day 1 is 02:30 in UTC+1: the day began at 23:00 UTC the day before
        assert_eq!(start_of_day(24 * h + 90 * 60_000, 60), 24 * h - h);
        assert_eq!(start_of_day(24 * h + 5, 0), 24 * h);
    }
}
