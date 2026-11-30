//! Making the map of a Gebiet, step by step, as the person sees it (as v5: "Kartendaten werden geladen · 2/5"): which part of map, which
//! step, which server is asked; and when it failed, why. Pure, tested without a browser.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// The raw data of the part is asked of this server.
    Asking(String),
    /// The street engine works on it (on the background thread).
    Deriving,
    /// The finished part goes up.
    Uploading,
    /// The parts are put together and the houses counted.
    Pinning,
    /// It did not work; the words say why.
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Making {
    /// The name of the Gebiet.
    pub name: String,
    /// Which part (from 1) of how many.
    pub part: u32,
    pub parts: u32,
    pub step: Step,
}

impl Making {
    pub fn failed(&self) -> bool {
        matches!(self.step, Step::Failed(_))
    }

    /// "Kartendaten laden · Teil 2 von 4 · overpass-api.de".
    pub fn words(&self) -> String {
        let part = if self.parts > 1 { format!(" · Teil {} von {}", self.part, self.parts) } else { String::new() };
        match &self.step {
            Step::Asking(host) => format!("Kartendaten laden{part} · {host}"),
            Step::Deriving => format!("Straßen berechnen{part}"),
            Step::Uploading => format!("Hochladen{part}"),
            Step::Pinning => "Häuser zählen".to_string(),
            Step::Failed(why) => why.clone(),
        }
    }

    /// How far, in percent: three steps for each part, one at the end.
    pub fn percent(&self) -> u32 {
        let total = self.parts.max(1) * 3 + 1;
        let done = match self.step {
            Step::Asking(_) => (self.part.max(1) - 1) * 3,
            Step::Deriving => (self.part.max(1) - 1) * 3 + 1,
            Step::Uploading => (self.part.max(1) - 1) * 3 + 2,
            Step::Pinning => self.parts.max(1) * 3,
            Step::Failed(_) => return 0,
        };
        done * 100 / total
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(part: u32, parts: u32, step: Step) -> Making {
        Making { name: "Nord".into(), part, parts, step }
    }

    #[test]
    fn every_step_says_what_happens_and_how_far_it_is() {
        assert_eq!(at(2, 4, Step::Asking("overpass-api.de".into())).words(), "Kartendaten laden · Teil 2 von 4 · overpass-api.de");
        assert_eq!(at(1, 1, Step::Deriving).words(), "Straßen berechnen", "one part needs no count");
        assert_eq!(at(3, 4, Step::Uploading).words(), "Hochladen · Teil 3 von 4");
        assert_eq!(at(4, 4, Step::Pinning).words(), "Häuser zählen");
        let steps = [
            at(1, 2, Step::Asking("a".into())),
            at(1, 2, Step::Deriving),
            at(1, 2, Step::Uploading),
            at(2, 2, Step::Asking("a".into())),
            at(2, 2, Step::Pinning),
        ];
        let p: Vec<u32> = steps.iter().map(Making::percent).collect();
        assert_eq!(p, [0, 14, 28, 42, 85]);
        assert!(p.windows(2).all(|w| w[0] < w[1]), "it only goes forward");
        let failed = at(2, 4, Step::Failed("Die Kartendatenquelle …".into()));
        assert!(failed.failed() && failed.words().starts_with("Die Kartendatenquelle"));
    }
}
