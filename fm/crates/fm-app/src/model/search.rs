//! The search that is also the command line (Plan 061 §6): Gebiete, Läufe, streets and house numbers, people, and what the app can do, found
//! by any word or the start of one, with umlauts and case not mattering and one slip of the finger forgiven.
use fm_domain::{GebietId, Key};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Command,
    Gebiet,
    Lauf,
    Street,
    Person,
}

/// What the app can be told to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    NewGebiet,
    Studio,
    People,
    Settings,
    Help,
    Dark,
    Light,
    ShowAll,
    Leave,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Gebiet(GebietId),
    House(GebietId, Key),
    Lauf(GebietId),
    Person(String),
    Cmd(Cmd),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub kind: Kind,
    pub title: String,
    pub sub: String,
    pub target: Target,
    /// More words it is found by (not shown).
    pub also: String,
}

impl Entry {
    pub fn new(kind: Kind, title: impl Into<String>, sub: impl Into<String>, target: Target) -> Entry {
        Entry { kind, title: title.into(), sub: sub.into(), target, also: String::new() }
    }
    pub fn also(mut self, words: &str) -> Entry {
        self.also = words.to_string();
        self
    }
}

/// Lower case, umlauts as their vowel, ß as ss, everything else that is not a letter or a digit a space.
pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            'ä' => out.push('a'),
            'ö' => out.push('o'),
            'ü' => out.push('u'),
            'ß' => out.push_str("ss"),
            'é' | 'è' | 'ê' => out.push('e'),
            c if c.is_alphanumeric() => out.push(c),
            _ => out.push(' '),
        }
    }
    out
}

/// One slip: `a` and `b` differ by at most one letter added, dropped, changed, or two neighbours swapped.
fn one_slip(a: &[char], b: &[char]) -> bool {
    let (n, m) = (a.len(), b.len());
    if n.abs_diff(m) > 1 {
        return false;
    }
    let mut prev2 = vec![0usize; m + 1];
    let mut prev: Vec<usize> = (0..=m).collect();
    for i in 1..=n {
        let mut row = vec![i; m + 1];
        for j in 1..=m {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            row[j] = (prev[j] + 1).min(row[j - 1] + 1).min(prev[j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                row[j] = row[j].min(prev2[j - 2] + 1);
            }
        }
        prev2 = std::mem::replace(&mut prev, row);
    }
    prev[m] <= 1
}

/// How well one word of the query fits a word of the entry: 3 its start, 2 inside it, 1 with one slip, 0 not.
fn fit(q: &str, word: &str) -> u8 {
    if word.starts_with(q) {
        return 3;
    }
    if q.len() >= 3 && word.contains(q) {
        return 2;
    }
    let q: Vec<char> = q.chars().collect();
    if q.len() >= 4 {
        let w: Vec<char> = word.chars().collect();
        // against the start of the word as long as the query (and one longer or shorter)
        for len in [q.len(), q.len() + 1, q.len().saturating_sub(1)] {
            if len <= w.len() && one_slip(&q, &w[..len]) {
                return 1;
            }
        }
    }
    0
}

/// How well the entry fits the query; 0: not at all. Every word of the query must fit some word of the entry.
pub fn score(entry: &Entry, query: &str) -> u32 {
    let q = fold(query);
    let words: Vec<&str> = q.split_whitespace().collect();
    if words.is_empty() {
        return 0;
    }
    let text = fold(&format!("{} {} {}", entry.title, entry.sub, entry.also));
    let have: Vec<&str> = text.split_whitespace().collect();
    let mut total = 0u32;
    for w in &words {
        let best = have.iter().map(|h| fit(w, h)).max().unwrap_or(0);
        if best == 0 {
            return 0;
        }
        total += u32::from(best);
    }
    // the title counts more than the line under it
    let title = fold(&entry.title);
    if title.starts_with(&q) {
        total += 4;
    }
    total * 10 + (10 - entry.kind as u32)
}

/// Text in the order people expect: numbers by their value, so "Weg 2" comes before "Weg 10".
pub fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, _) => return std::cmp::Ordering::Less,
            (_, None) => return std::cmp::Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let take = |it: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut n = 0u64;
                    while let Some(c) = it.peek().copied().filter(char::is_ascii_digit) {
                        n = n.saturating_mul(10).saturating_add(u64::from(c as u8 - b'0'));
                        it.next();
                    }
                    n
                };
                let (m, n) = (take(&mut x), take(&mut y));
                if m != n {
                    return m.cmp(&n);
                }
            }
            (Some(c), Some(d)) => {
                if c != d {
                    return c.cmp(&d);
                }
                x.next();
                y.next();
            }
        }
    }
}

/// The query fits the text the way the search finds things: every word of the query fits some word of the text. A list filtered by a field
/// (Plan 064 U11) keeps what fits; an empty query keeps everything.
pub fn fits(text: &str, query: &str) -> bool {
    let have = fold(text);
    let have: Vec<&str> = have.split_whitespace().collect();
    fold(query).split_whitespace().all(|w| have.iter().any(|h| fit(w, h) > 0))
}

/// The best entries for the query, best first.
pub fn find<'a>(entries: &'a [Entry], query: &str, limit: usize) -> Vec<&'a Entry> {
    let mut hits: Vec<(u32, &Entry)> = entries.iter().map(|e| (score(e, query), e)).filter(|(s, _)| *s > 0).collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| natural(&a.1.title, &b.1.title)));
    hits.into_iter().take(limit).map(|(_, e)| e).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries() -> Vec<Entry> {
        vec![
            Entry::new(Kind::Gebiet, "Nordstadt", "Gruppe Nord · 212 Häuser", Target::Gebiet(GebietId::new("n"))),
            Entry::new(Kind::Gebiet, "Südviertel", "Gruppe Süd", Target::Gebiet(GebietId::new("s"))),
            Entry::new(Kind::Street, "Mühlenweg 12", "Nordstadt", Target::House(GebietId::new("n"), Key::house("1"))),
            Entry::new(Kind::Street, "Mühlenweg 14", "Nordstadt", Target::House(GebietId::new("n"), Key::house("2"))),
            Entry::new(Kind::Command, "Neues Gebiet zeichnen", "", Target::Cmd(Cmd::NewGebiet)).also("anlegen erstellen"),
            Entry::new(Kind::Person, "Anna Schmidt", "Mitglied", Target::Person("p-anna".into())),
        ]
    }

    fn titles(q: &str) -> Vec<String> {
        let all = entries();
        find(&all, q, 10).into_iter().map(|e| e.title.clone()).collect()
    }

    #[test]
    fn umlauts_and_case_do_not_matter() {
        assert_eq!(titles("sud"), vec!["Südviertel"]);
        assert_eq!(titles("SÜDVIERTEL"), vec!["Südviertel"]);
        assert_eq!(fold("Straße Nr.3"), "strasse nr 3");
    }

    #[test]
    fn every_word_must_fit_and_numbers_narrow_a_street() {
        assert_eq!(titles("mühlenweg 14"), vec!["Mühlenweg 14"]);
        assert_eq!(titles("muhlen").len(), 2);
        assert!(titles("mühlenweg 99").is_empty());
    }

    #[test]
    fn one_slip_is_forgiven_but_not_two() {
        assert_eq!(titles("nrodstadt")[0], "Nordstadt", "two letters swapped (the houses in it come after it)");
        assert_eq!(titles("nordstat")[0], "Nordstadt", "a letter missing");
        assert_eq!(titles("sudvirtel"), vec!["Südviertel"]);
        assert!(titles("nrdstat").is_empty(), "two slips");
        assert!(titles("xy").is_empty());
    }

    #[test]
    fn house_numbers_come_in_their_order() {
        use std::cmp::Ordering::*;
        assert_eq!(natural("Weg 2", "Weg 10"), Less);
        assert_eq!(natural("Weg 10", "Weg 10"), Equal);
        assert_eq!(natural("Weg 10a", "Weg 10"), Greater);
        assert_eq!(natural("Am Hang", "Weg 1"), Less);
        assert_eq!(titles("mühlenweg"), vec!["Mühlenweg 12", "Mühlenweg 14"]);
    }

    #[test]
    fn commands_are_found_by_what_people_say() {
        assert_eq!(titles("gebiet anlegen"), vec!["Neues Gebiet zeichnen"]);
        // the start of a title beats a word inside a line
        assert_eq!(titles("nord")[0], "Nordstadt");
        assert!(titles("").is_empty());
    }

    #[test]
    fn a_list_keeps_what_fits_its_filter() {
        assert!(fits("Gruppe Nord · Nordstadt", ""), "an empty filter keeps everything");
        assert!(fits("Gruppe Nord · Nordstadt", "nord"));
        assert!(fits("Gruppe Süd · Südviertel", "sud vier"), "every word, umlauts folded");
        assert!(fits("Anna Schmidt", "schmitd"), "one slip");
        assert!(!fits("Anna Schmidt", "anna meier"), "every word must fit");
        assert!(!fits("Nordstadt", "süd"));
    }
}
