//! The choices of the tools (Plan 064 P10, as in v5): how wide Wischen draws, whether a street takes its houses along, whether streets
//! without houses are left out. Kept on the device.

/// How wide Wischen draws (v5: 26, 44, 72 px across): the same on every zoom, so what is under the stroke is what is marked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Brush {
    Fine,
    #[default]
    Medium,
    Wide,
}

impl Brush {
    /// How far from the middle of the stroke it reaches (screen px).
    pub fn reach_px(self) -> f64 {
        match self {
            Brush::Fine => 13.0,
            Brush::Medium => 22.0,
            Brush::Wide => 36.0,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Brush::Fine => "Fein",
            Brush::Medium => "Mittel",
            Brush::Wide => "Breit",
        }
    }

    pub fn next(self) -> Brush {
        match self {
            Brush::Fine => Brush::Medium,
            Brush::Medium => Brush::Wide,
            Brush::Wide => Brush::Fine,
        }
    }

    fn code(self) -> &'static str {
        match self {
            Brush::Fine => "f",
            Brush::Medium => "m",
            Brush::Wide => "w",
        }
    }
}

/// The choices of the tools (Plan 064 P10, as in v5), kept on the device: the width of Wischen, whether a street takes its houses along,
/// whether streets without houses are left out (and not shown).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Marking {
    pub brush: Brush,
    pub with_houses: bool,
    pub houses_only: bool,
}

impl Default for Marking {
    fn default() -> Marking {
        Marking { brush: Brush::Medium, with_houses: true, houses_only: false }
    }
}

const MARKING_KEY: &str = "fm-marking";

impl Marking {
    pub fn kept() -> Marking {
        let Some(s) = crate::platform::kept(MARKING_KEY) else { return Marking::default() };
        let mut parts = s.split(',');
        let brush = match parts.next() {
            Some("f") => Brush::Fine,
            Some("w") => Brush::Wide,
            _ => Brush::Medium,
        };
        Marking { brush, with_houses: parts.next() != Some("0"), houses_only: parts.next() == Some("1") }
    }

    pub fn keep(self) {
        crate::platform::keep(MARKING_KEY, &format!("{},{},{}", self.brush.code(), u8::from(self.with_houses), u8::from(self.houses_only)));
    }
}
