//! The state of the interface (not of the data, which is the core's): where the person is, which tool is in the hand, which sheet is open.
//! All of it is signals in one `Copy` handle, so every closure can hold it.
use crate::ui::{Snack, Theme};
use fm_domain::{GebietId, Key, Status};
use leptos::prelude::*;

/// What a finger on the map does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    /// Looks: a tap opens what was tapped.
    #[default]
    Look,
    /// A tap sets the house (or the whole street piece) to the chosen status; a second tap takes it back.
    Tap,
    /// A stroke sets every house it passes.
    Brush,
    /// Two taps set every house of the street between them.
    Walk,
    /// A loop sets every house inside it.
    Lasso,
}

impl Tool {
    /// Tools that draw with one finger (the map moves with two).
    pub fn strokes(self) -> bool {
        matches!(self, Tool::Brush | Tool::Lasso)
    }
}

/// What kind of screen. A phone and a tablet (up to iPad size) share the mobile layout: the map, the search on top, which is also the way to
/// the places, each a page of its own (owner, 2026-11-29: a tablet is used like a phone; Plan 064 N). A desktop has a rail, a list beside the map and
/// details in a column at the end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Form {
    #[default]
    Phone,
    Desktop,
}

impl Form {
    pub fn of_width(px: f64) -> Form {
        if px < 1200.0 {
            Form::Phone
        } else {
            Form::Desktop
        }
    }
    pub fn class(self) -> &'static str {
        match self {
            Form::Phone => "phone",
            Form::Desktop => "desktop",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StudioTab {
    #[default]
    Gebiete,
    Laeufe,
    Personen,
}

/// The sheet that is open.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    Gebiet(GebietId),
    /// The notes of a Gebiet (P8).
    Notes(GebietId),
    /// The window of a Gruppe (P2).
    Gruppe(fm_domain::GruppeId),
    /// The page of a Lauf (Plan 064 P6).
    Lauf(fm_domain::LaufId),
    House(GebietId, Key),
    Settings,
    Help,
    /// What the app knows about itself (Plan 064 P1, as v5).
    Diagnose,
    /// Invite someone: role, place, then the code (P5; a window of its own, design manifest §3).
    Invite,
    /// Name and Gruppe of a Gebiet just drawn.
    SaveDrawing,
    /// Start a Lauf in a Gebiet; `then_mark`: and go marking in it at once, out with it (the marker button, Plan 064 N5).
    StartLauf {
        gebiet: GebietId,
        then_mark: bool,
    },
}

/// What the map is asked to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Camera {
    /// Show this box: west, south, east, north.
    Fit([f64; 4]),
    ZoomIn,
    ZoomOut,
    North,
    /// Keep the zoom (at least close enough to see houses) and put this point in the middle.
    Center([f64; 2]),
}

/// Where the device is, on the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Locate {
    Off,
    /// Asked, no position yet.
    Seeking,
    /// Shown; the map was moved away from it.
    Shown,
    /// Shown, and the map keeps it in the middle.
    Following,
}

/// What the marking bar has unfolded into (it is one row either way).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picker {
    Status,
    Tool,
}

/// A short word over the marking bar about what just happened (how many houses, taken back). It rises and fades by itself; `seq` starts it
/// again when the same thing happens twice.
#[derive(Clone, Debug, PartialEq)]
pub struct Flash {
    pub seq: u32,
    pub text: String,
    pub status: Option<Status>,
    /// Something that went well (a note while working, Plan 064 U9): light, with a check.
    pub quiet: bool,
}

/// One step that can be taken back: the statuses the keys had before.
#[derive(Clone, Debug, PartialEq)]
pub struct Undo {
    pub gebiet: GebietId,
    pub before: Vec<(Key, Status)>,
}

#[derive(Clone, Copy)]
pub struct Ui {
    /// The Gebiet being worked in: its houses are on the map and the tools act on them.
    pub working: RwSignal<Option<GebietId>>,
    pub tool: RwSignal<Tool>,
    /// The status the tools set.
    pub paint: RwSignal<Status>,
    /// How the tools take streets and houses (P10).
    pub marking: RwSignal<super::marking::Marking>,
    pub place: RwSignal<Option<Place>>,
    /// The points of a Gebiet being drawn.
    pub drawing: RwSignal<Option<Vec<[f64; 2]>>>,
    /// The drawing is a new outline of this Gebiet (P4), not a new Gebiet.
    pub reshaping: RwSignal<Option<GebietId>>,
    /// The drawing is a part of this collecting area (Abholen, P9).
    pub part_of: RwSignal<Option<GebietId>>,
    /// Strecke (as in v5): the street pieces tapped, in order, and houses tapped one by one (their keys). The way between the pieces and
    /// their houses are shown, and set together with "Setzen".
    pub walk: RwSignal<Vec<Key>>,
    /// The house whose sheet is open.
    pub selected: RwSignal<Option<Key>>,
    pub undo: RwSignal<Vec<Undo>>,
    pub snack: RwSignal<Option<Snack>>,
    pub theme: RwSignal<Theme>,
    /// The scheme in effect now (the choice, or what the device asks for).
    pub dark: RwSignal<bool>,
    pub studio_tab: RwSignal<StudioTab>,
    /// The screen is wide enough for sheets at the side (tablet and desktop).
    pub wide: RwSignal<bool>,
    pub form: RwSignal<Form>,
    /// The bar for working sits under the left thumb instead of the right one.
    pub left_hand: RwSignal<bool>,
    /// The street map under the Gebiete is shown (P1).
    pub basemap: RwSignal<bool>,
    /// The screen stays on while marking (P1).
    pub awake: RwSignal<bool>,
    pub search: RwSignal<String>,
    pub searching: RwSignal<bool>,
    pub camera: RwSignal<Option<Camera>>,
    /// The map is turned away from north: only then is there a compass (Plan 064 N6).
    pub rotated: RwSignal<bool>,
    /// Everything floating is put away: a tap on an empty spot of the map gives the screen to the map, the next one brings it back (N7).
    pub bare: RwSignal<bool>,
    /// The card of the marker button is open (which Gebiet, which Lauf; Plan 064 N5).
    pub choosing: RwSignal<bool>,
    /// The words that filter the list on show (Plan 064 U11); empty: all of it.
    pub filter: RwSignal<String>,
    /// The marking bar is unfolded into the statuses or the tools.
    pub picker: RwSignal<Option<Picker>>,
    /// A finger works on the map (a stroke, a drag): the bars step back.
    pub gesture: RwSignal<bool>,
    pub flash: RwSignal<Option<Flash>>,
    /// The quiet word about something that went well (`note`), with a counter so that the same words twice show twice.
    pub noted: RwSignal<Option<(u32, String)>>,
    /// A list is shown: on a phone as a page over the map, on a tablet or desktop as a panel beside it.
    pub studio: RwSignal<bool>,
    pub locate: RwSignal<Locate>,
    /// The device's position while it is shown.
    pub me: RwSignal<Option<super::locate::Fix>>,
}

impl Ui {
    pub fn new(theme: Theme) -> Ui {
        Ui {
            working: RwSignal::new(None),
            tool: RwSignal::new(Tool::Look),
            paint: RwSignal::new(Status::Completed),
            marking: RwSignal::new(super::marking::Marking::kept()),
            place: RwSignal::new(None),
            drawing: RwSignal::new(None),
            reshaping: RwSignal::new(None),
            part_of: RwSignal::new(None),
            walk: RwSignal::new(Vec::new()),
            selected: RwSignal::new(None),
            undo: RwSignal::new(Vec::new()),
            snack: RwSignal::new(None),
            theme: RwSignal::new(theme),
            dark: RwSignal::new(false),
            studio_tab: RwSignal::new(StudioTab::Gebiete),
            wide: RwSignal::new(false),
            form: RwSignal::new(Form::Phone),
            left_hand: RwSignal::new(crate::platform::kept("fm-hand").as_deref() == Some("left")),
            basemap: RwSignal::new(crate::platform::basemap_wanted()),
            awake: RwSignal::new(crate::platform::awake_wanted()),
            search: RwSignal::new(String::new()),
            searching: RwSignal::new(false),
            camera: RwSignal::new(None),
            picker: RwSignal::new(None),
            filter: RwSignal::new(String::new()),
            choosing: RwSignal::new(false),
            rotated: RwSignal::new(false),
            bare: RwSignal::new(false),
            gesture: RwSignal::new(false),
            flash: RwSignal::new(None),
            noted: RwSignal::new(None),
            studio: RwSignal::new(false),
            locate: RwSignal::new(Locate::Off),
            me: RwSignal::new(None),
        }
    }

    /// A message: for what went wrong (and what can be taken back). It stays a few seconds and can be closed.
    pub fn say(self, text: impl Into<String>) {
        self.snack.set(Some(Snack::say(text)));
    }

    /// Something went well: a small light bubble that leaves by itself, or, while working, a word over the bench (Plan 064 U9: messages
    /// only for errors and what can be taken back).
    pub fn note(self, text: impl Into<String>) {
        let text = text.into();
        if self.working.with_untracked(Option::is_some) {
            let seq = self.flash.with_untracked(|f| f.as_ref().map_or(0, |f| f.seq.wrapping_add(1)));
            self.flash.set(Some(Flash { seq, text, status: None, quiet: true }));
            // a note still standing goes at once (the two would stand on each other)
            self.noted.update(|n| *n = n.take().map(|(seq, _)| (seq.wrapping_add(1), String::new())));
        } else {
            let seq = self.noted.with_untracked(|n| n.as_ref().map_or(0, |n| n.0.wrapping_add(1)));
            self.noted.set(Some((seq, text)));
        }
    }

    /// Say over the marking bar what just happened, briefly.
    pub fn flash(self, text: impl Into<String>, status: Option<Status>) {
        let seq = self.flash.with_untracked(|f| f.as_ref().map_or(0, |f| f.seq.wrapping_add(1)));
        self.flash.set(Some(Flash { seq, text: text.into(), status, quiet: false }));
    }

    pub fn show(self, place: Place) {
        // the kind of place only (never which Gebiet or house), as a step of the report
        let kind = format!("{place:?}");
        fm_diag::breadcrumb(&format!("open.{}", kind.split(['(', ' ', '{']).next().unwrap_or("").to_lowercase()), None);
        self.place.set(Some(place));
    }

    /// Fold or unfold the bench.
    pub fn pick(self, p: Option<Picker>) {
        if self.picker.get_untracked() != p {
            self.picker.set(p);
        }
    }

    pub fn close(self) {
        fm_diag::breadcrumb("close", None);
        self.place.set(None);
        self.selected.set(None);
    }
}

#[cfg(test)]
mod tests {
    use super::Form;

    #[test]
    fn two_forms_by_width() {
        assert_eq!(Form::of_width(390.0), Form::Phone);
        assert_eq!(Form::of_width(599.0), Form::Phone);
        assert_eq!(Form::of_width(820.0), Form::Phone, "an iPad is used like a phone");
        assert_eq!(Form::of_width(1199.0), Form::Phone);
        assert_eq!(Form::of_width(1200.0), Form::Desktop);
    }
}
