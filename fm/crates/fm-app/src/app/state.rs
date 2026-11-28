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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StudioTab {
    #[default]
    Gebiete,
    Laeufe,
    Personen,
    Zugaenge,
}

/// The sheet that is open.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    Gebiet(GebietId),
    House(GebietId, Key),
    /// The Studio as a sheet (on a narrow screen; on a wide one it is a column of its own).
    Studio,
    Settings,
    Help,
    /// Name and Gruppe of a Gebiet just drawn.
    SaveDrawing,
    /// Start a Lauf in a Gebiet.
    StartLauf(GebietId),
}

/// What the map is asked to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Camera {
    /// Show this box: west, south, east, north.
    Fit([f64; 4]),
    ZoomIn,
    ZoomOut,
    North,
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
    pub place: RwSignal<Option<Place>>,
    /// The points of a Gebiet being drawn.
    pub drawing: RwSignal<Option<Vec<[f64; 2]>>>,
    /// The first house of a walk.
    pub walk_from: RwSignal<Option<Key>>,
    /// The house whose sheet is open.
    pub selected: RwSignal<Option<Key>>,
    pub undo: RwSignal<Vec<Undo>>,
    pub snack: RwSignal<Option<Snack>>,
    pub theme: RwSignal<Theme>,
    /// The scheme in effect now (the choice, or what the device asks for).
    pub dark: RwSignal<bool>,
    pub studio_tab: RwSignal<StudioTab>,
    /// The screen is wide enough for the Studio column (900 px).
    pub wide: RwSignal<bool>,
    pub search: RwSignal<String>,
    pub searching: RwSignal<bool>,
    pub camera: RwSignal<Option<Camera>>,
    pub mode_menu: RwSignal<bool>,
    /// The Studio column is shown (wide screens).
    pub studio: RwSignal<bool>,
}

impl Ui {
    pub fn new(theme: Theme) -> Ui {
        Ui {
            working: RwSignal::new(None),
            tool: RwSignal::new(Tool::Look),
            paint: RwSignal::new(Status::Completed),
            place: RwSignal::new(None),
            drawing: RwSignal::new(None),
            walk_from: RwSignal::new(None),
            selected: RwSignal::new(None),
            undo: RwSignal::new(Vec::new()),
            snack: RwSignal::new(None),
            theme: RwSignal::new(theme),
            dark: RwSignal::new(false),
            studio_tab: RwSignal::new(StudioTab::Gebiete),
            wide: RwSignal::new(false),
            search: RwSignal::new(String::new()),
            searching: RwSignal::new(false),
            camera: RwSignal::new(None),
            mode_menu: RwSignal::new(false),
            studio: RwSignal::new(true),
        }
    }

    pub fn say(self, text: impl Into<String>) {
        self.snack.set(Some(Snack::say(text)));
    }

    pub fn show(self, place: Place) {
        self.place.set(Some(place));
    }

    pub fn close(self) {
        self.place.set(None);
        self.selected.set(None);
    }
}
