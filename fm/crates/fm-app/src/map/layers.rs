//! What the map draws, as MapLibre JSON: the style, our sources and layers, and the data of each source. Pure, tested without a browser.
//!
//! Status colours are feature-state (`s`: 0 open … 3 not deliverable), set by key, so a mark repaints one house and not the source.
use fm_domain::{Art, GebietId, Status, World};
use fm_field::Field;
use serde_json::{json, Value};

pub const AREAS: &str = "fm-areas";
pub const BASE: &str = "fm-base";
pub const STREETS: &str = "fm-streets";
pub const HOUSES: &str = "fm-houses";
pub const DOTS: &str = "fm-dots";
/// The Sonder-Marker of the Gebiet worked in (P8).
pub const PINS: &str = "fm-pins";
pub const INK: &str = "fm-ink";
/// Where the device is.
pub const ME: &str = "fm-me";
/// Sources painted by status.
pub const PAINTED: [&str; 3] = [STREETS, HOUSES, DOTS];

/// The colours of the map in one scheme. Status colours are those of the interface (style/00-tokens.css).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors {
    pub ground: &'static str,
    pub block: &'static str,
    pub street: &'static str,
    pub casing: &'static str,
    pub open: &'static str,
    pub done: &'static str,
    pub later: &'static str,
    pub nope: &'static str,
    pub ink: &'static str,
    pub halo: &'static str,
    /// The device's own position.
    pub me: &'static str,
}

pub const LIGHT: Colors = Colors {
    ground: "#e9efec",
    block: "#dde5e1",
    street: "#ffffff",
    casing: "#c9d2ce",
    open: "#8a9590",
    done: "#2a7d3b",
    later: "#c58a00",
    nope: "#c4352c",
    ink: "#006b56",
    halo: "#ffffff",
    me: "#1a6dff",
};

pub const DARK: Colors = Colors {
    ground: "#101614",
    block: "#18201d",
    street: "#2c3532",
    casing: "#0a0f0d",
    open: "#6f7b76",
    done: "#6fcf7e",
    later: "#f1c04c",
    nope: "#ff8a80",
    ink: "#84d6bd",
    halo: "#0f1513",
    me: "#7aa7ff",
};

/// The colours of the Gruppen: twelve hues that stay apart in light and dark, cycled for higher numbers.
/// The colours of the Gruppen: twelve to choose from by sight, then twenty hues every 18° for a colour of one's own (U7: a colour field picks
/// the nearest of them). `fm_domain::limits::COLORS` (32) is how many there may be.
pub const GRUPPE_COLORS: [&str; 32] = [
    "#4f7cff", "#e8590c", "#12a37f", "#c2255c", "#7048e8", "#d9a400", "#1098ad", "#a35d2b", "#5c940d", "#e64980", "#3b5bdb", "#868e96", "#ba2c2c", "#ba562c",
    "#ba812c", "#baac2c", "#9dba2c", "#73ba2c", "#48ba2c", "#2cba3a", "#2cba65", "#2cba8f", "#2cbaba", "#2c8fba", "#2c65ba", "#2c3aba", "#482cba", "#732cba",
    "#9d2cba", "#ba2cac", "#ba2c81", "#ba2c56",
];

/// The first of the hues of one's own, and how far apart they are (degrees).
pub const OWN_COLORS_FROM: u8 = 12;

/// The colour of one's own nearest to a hue (0..360).
pub fn own_color(hue: u16) -> u8 {
    OWN_COLORS_FROM + ((u32::from(hue % 360) + 9) / 18 % 20) as u8
}

#[cfg(test)]
mod colors {
    #[test]
    fn every_gruppe_colour_is_allowed_and_a_hue_finds_its_nearest() {
        assert_eq!(super::GRUPPE_COLORS.len(), usize::from(fm_domain::limits::COLORS));
        assert_eq!(super::own_color(0), 12);
        assert_eq!(super::own_color(17), 13);
        assert_eq!(super::own_color(359), 12);
        assert_eq!(super::own_color(200), 23);
    }
}

/// The ring of a house with a hint or note on it (P8): violet, apart from every status colour.
pub const NOTE: &str = "#8e44ec";

pub fn gruppe_color(index: u8) -> &'static str {
    GRUPPE_COLORS[usize::from(index) % GRUPPE_COLORS.len()]
}

pub fn status_code(status: Status) -> u8 {
    status.index() as u8
}

fn by_status(c: &Colors) -> Value {
    json!(["match", ["coalesce", ["feature-state", "s"], 0], 1, c.done, 2, c.later, 3, c.nope, c.open])
}

fn flag(name: &str) -> Value {
    json!(["boolean", ["feature-state", name], false])
}

fn empty() -> Value {
    json!({"type": "geojson", "data": {"type": "FeatureCollection", "features": []}, "promoteId": "key"})
}

/// A style with nothing but the ground: our layers are added on `style.load`.
/// The base map of a real Aktion: OpenFreeMap (vector tiles from OpenStreetMap, no key, no account), light or dark. Replaceable: only this
/// address knows it, and the app's own sources and layers are put on top of whatever it draws.
pub const BASEMAP_LIGHT: &str = "https://tiles.openfreemap.org/styles/liberty";
pub const BASEMAP_DARK: &str = "https://tiles.openfreemap.org/styles/dark";

/// The style the map starts from: the real base map for a real Aktion, a plain ground for the try-out (its streets are made up and drawn
/// by the app; a real map under them would show places that are not there). A style is JSON, or the address of one.
pub fn style(c: &Colors, real: bool, dark: bool) -> String {
    if real {
        return (if dark { BASEMAP_DARK } else { BASEMAP_LIGHT }).to_string();
    }
    json!({"version": 8, "sources": {}, "layers": [{"id": "ground", "type": "background", "paint": {"background-color": c.ground}}]}).to_string()
}

pub fn sources() -> Vec<(&'static str, Value)> {
    vec![(BASE, empty()), (AREAS, empty()), (STREETS, empty()), (HOUSES, empty()), (DOTS, empty()), (PINS, empty()), (INK, empty()), (ME, empty())]
}

pub fn layers(c: &Colors) -> Vec<Value> {
    let width = |a: f64, b: f64| json!(["interpolate", ["exponential", 1.6], ["zoom"], 13, a, 19, b]);
    vec![
        json!({"id": "base-casing", "type": "line", "source": BASE, "layout": {"line-cap": "round", "line-join": "round"},
            "paint": {"line-color": c.casing, "line-width": width(2.5, 26.0)}}),
        json!({"id": "base-line", "type": "line", "source": BASE, "layout": {"line-cap": "round", "line-join": "round"},
            "paint": {"line-color": c.street, "line-width": width(1.5, 22.0)}}),
        json!({"id": "areas-fill", "type": "fill", "source": AREAS,
            "paint": {"fill-color": ["get", "color"], "fill-opacity": ["case", ["==", ["get", "on"], 1], 0.06, 0.14]}}),
        json!({"id": "areas-line", "type": "line", "source": AREAS, "layout": {"line-join": "round"},
            "paint": {"line-color": ["get", "color"], "line-width": ["case", ["==", ["get", "on"], 1], 3.5, 2],
                "line-dasharray": ["case", ["==", ["get", "art"], "abholen"], ["literal", [2, 1.5]], ["literal", [1, 0]]]}}),
        json!({"id": "streets-line", "type": "line", "source": STREETS, "minzoom": 14, "layout": {"line-cap": "round", "line-join": "round"},
            "paint": {"line-color": by_status(c), "line-opacity": ["case", ["==", ["coalesce", ["feature-state", "s"], 0], 0], 0.35, 0.8],
                "line-width": width(1.0, 8.0)}}),
        // the pieces of a Strecke being put together, wide in ink under nothing else
        json!({"id": "streets-hint", "type": "line", "source": STREETS, "minzoom": 13, "layout": {"line-cap": "round", "line-join": "round"},
            "paint": {"line-color": c.ink, "line-opacity": ["case", flag("hint"), 0.5, 0], "line-width": width(3.0, 16.0)}}),
        json!({"id": "dots", "type": "circle", "source": DOTS, "maxzoom": 16,
            "paint": {"circle-color": by_status(c), "circle-radius": ["interpolate", ["linear"], ["zoom"], 12, 1.5, 16, 5],
                "circle-stroke-width": ["case", flag("sel"), 2.5, flag("hint"), 1.5, flag("note"), 1.5, 0],
                "circle-stroke-color": ["case", ["all", flag("note"), ["!", flag("sel")], ["!", flag("hint")]], NOTE, c.ink]}}),
        json!({"id": "houses-fill", "type": "fill", "source": HOUSES, "minzoom": 16,
            "paint": {"fill-color": by_status(c), "fill-opacity": ["case", ["==", ["coalesce", ["feature-state", "s"], 0], 0], 0.45, 0.92]}}),
        json!({"id": "houses-line", "type": "line", "source": HOUSES, "minzoom": 16,
            "paint": {"line-color": ["case", ["any", flag("sel"), flag("hint")], c.ink, flag("note"), NOTE, c.halo], "line-width": ["case", flag("sel"), 3.5, ["case", flag("hint"), 2.5, flag("note"), 2.5, 1]]}}),
        json!({"id": "pins", "type": "circle", "source": PINS,
            "paint": {"circle-color": ["get", "color"], "circle-radius": ["interpolate", ["linear"], ["zoom"], 13, 5, 18, 9],
                "circle-stroke-color": c.halo, "circle-stroke-width": 2.5}}),
        json!({"id": "ink-fill", "type": "fill", "source": INK, "filter": ["==", ["geometry-type"], "Polygon"],
            "paint": {"fill-color": c.ink, "fill-opacity": 0.12}}),
        json!({"id": "ink-line", "type": "line", "source": INK, "filter": ["!=", ["geometry-type"], "Point"], "layout": {"line-cap": "round", "line-join": "round"},
            "paint": {"line-color": c.ink, "line-width": 4, "line-opacity": 0.85}}),
        json!({"id": "ink-points", "type": "circle", "source": INK, "filter": ["==", ["geometry-type"], "Point"],
            "paint": {"circle-color": c.halo, "circle-radius": ["case", ["==", ["get", "first"], 1], 9, 6], "circle-stroke-color": c.ink, "circle-stroke-width": 3}}),
        // the device, over everything: a blue no status uses, the circle of how far off it may be, a ring that keeps it apart
        json!({"id": "me-accuracy", "type": "fill", "source": ME, "filter": ["==", ["geometry-type"], "Polygon"],
            "paint": {"fill-color": c.me, "fill-opacity": 0.14}}),
        json!({"id": "me-accuracy-line", "type": "line", "source": ME, "filter": ["==", ["geometry-type"], "Polygon"],
            "paint": {"line-color": c.me, "line-opacity": 0.4, "line-width": 1}}),
        json!({"id": "me-dot", "type": "circle", "source": ME, "filter": ["==", ["geometry-type"], "Point"],
            "paint": {"circle-color": c.me, "circle-radius": 7.5, "circle-stroke-color": c.halo, "circle-stroke-width": 3,
                "circle-pitch-alignment": "map"}}),
    ]
}

/// The device's position and the circle of how far off it may be (nothing when it is not shown).
pub fn me(fix: Option<crate::app::locate::Fix>) -> String {
    let Some(fix) = fix else { return collection(vec![]) };
    let ring = crate::app::locate::circle(fix.at, fix.accuracy.clamp(3.0, 2_000.0));
    collection(vec![
        json!({"type": "Feature", "properties": {}, "geometry": {"type": "Polygon", "coordinates": [ring]}}),
        json!({"type": "Feature", "properties": {}, "geometry": {"type": "Point", "coordinates": fix.at}}),
    ])
}

fn collection(features: Vec<Value>) -> String {
    json!({"type": "FeatureCollection", "features": features}).to_string()
}

/// The Gebiete the person may know of. `on`: the one being worked in.
pub fn areas(world: &World, on: Option<&GebietId>) -> String {
    let features = world
        .gebiete
        .values()
        .filter(|h| !h.deleted)
        .map(|h| {
            let g = &h.value;
            let color = g.gruppe.as_ref().and_then(|id| world.gruppe(id)).map(|gr| gruppe_color(gr.color)).unwrap_or("#868e96");
            let art = if g.art == Art::Abholen { "abholen" } else { "austeilen" };
            json!({"type": "Feature", "properties": {"key": g.id.as_str(), "color": color, "art": art, "on": u8::from(on == Some(&g.id))},
                "geometry": {"type": "Polygon", "coordinates": [g.ring]}})
        })
        .collect();
    collection(features)
}

/// The streets of the field (for the base: every street in view; for the opened Gebiet: its pieces, by key).
/// The street pieces of a field, but those `left_out` says.
pub fn streets(field: &Field, left_out: impl Fn(usize) -> bool) -> String {
    collection(
        field
            .streets
            .iter()
            .enumerate()
            .filter(|(i, _)| !left_out(*i))
            .map(|(_, s)| json!({"type": "Feature", "properties": {"key": s.key.as_str()}, "geometry": {"type": "LineString", "coordinates": s.line}}))
            .collect(),
    )
}

/// Plain lines (the base map of the try-out mode).
pub fn lines(lines: &[Vec<[f64; 2]>]) -> String {
    collection(lines.iter().map(|l| json!({"type": "Feature", "properties": {}, "geometry": {"type": "LineString", "coordinates": l}})).collect())
}

pub fn houses(field: &Field) -> String {
    collection(
        field
            .houses
            .iter()
            .map(|h| json!({"type": "Feature", "properties": {"key": h.key.as_str()}, "geometry": {"type": "Polygon", "coordinates": [h.ring]}}))
            .collect(),
    )
}

pub fn dots(field: &Field) -> String {
    collection(
        field
            .houses
            .iter()
            .map(|h| json!({"type": "Feature", "properties": {"key": h.key.as_str()}, "geometry": {"type": "Point", "coordinates": h.at}}))
            .collect(),
    )
}

/// The colour of a Sonder-Marker's status (v5's).
pub fn pin_color(status: fm_domain::note::PinStatus) -> &'static str {
    use fm_domain::note::PinStatus;
    match status {
        PinStatus::Open => "#c77dff",
        PinStatus::Collected => "#3ee0b8",
        PinStatus::NeedsFollowUp => "#ffd24a",
        PinStatus::Unavailable => "#8d9bb0",
    }
}

/// The Sonder-Marker among these notes as points: at their house, or in the middle of their street piece.
pub fn pins<'a>(field: &Field, notes: impl IntoIterator<Item = &'a fm_domain::Notiz>) -> String {
    let at = |key: &fm_domain::Key| {
        field
            .houses
            .iter()
            .find(|h| &h.key == key)
            .map(|h| h.at)
            .or_else(|| field.streets.iter().find(|s| &s.key == key).and_then(|s| s.line.get(s.line.len() / 2).copied()))
    };
    collection(
        notes
            .into_iter()
            .filter(|n| !n.deleted)
            .filter_map(|n| Some((n.pin.as_ref()?, at(&n.key)?, n)))
            .map(|(pin, at, n)| json!({"type": "Feature", "properties": {"key": n.id.as_str(), "color": pin_color(pin.status)}, "geometry": {"type": "Point", "coordinates": at}}))
            .collect(),
    )
}

/// A stroke or a drawing in progress: the line (closed into a shape when `closed`), and the points when `points`.
pub fn ink(line: &[[f64; 2]], closed: bool, points: bool) -> String {
    let mut features = Vec::new();
    if line.len() >= 3 && closed {
        let mut ring = line.to_vec();
        ring.push(line[0]);
        features.push(json!({"type": "Feature", "properties": {}, "geometry": {"type": "Polygon", "coordinates": [ring]}}));
    } else if line.len() >= 2 {
        features.push(json!({"type": "Feature", "properties": {}, "geometry": {"type": "LineString", "coordinates": line}}));
    }
    if points {
        for (i, p) in line.iter().enumerate() {
            features.push(json!({"type": "Feature", "properties": {"first": u8::from(i == 0)}, "geometry": {"type": "Point", "coordinates": p}}));
        }
    }
    collection(features)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_layer_draws_from_a_source_that_exists() {
        let ids: Vec<&str> = sources().iter().map(|(id, _)| *id).collect();
        for layer in layers(&LIGHT) {
            assert!(ids.contains(&layer["source"].as_str().unwrap()), "{}", layer["id"]);
        }
        let text = serde_json::to_string(&layers(&DARK)).unwrap();
        for c in [DARK.done, DARK.later, DARK.nope, DARK.open] {
            assert!(text.contains(c));
        }
    }

    #[test]
    fn the_status_codes_are_the_order_of_the_statuses() {
        assert_eq!(Status::ALL.map(status_code), [0, 1, 2, 3]);
        assert_eq!(gruppe_color(32), gruppe_color(0), "the colours begin again after the 32 the rules allow");
    }

    #[test]
    fn ink_closes_a_loop_only_when_asked_and_only_with_three_points() {
        let pts = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]];
        let closed: Value = serde_json::from_str(&ink(&pts, true, false)).unwrap();
        assert_eq!(closed["features"][0]["geometry"]["type"], "Polygon");
        assert_eq!(closed["features"][0]["geometry"]["coordinates"][0].as_array().unwrap().len(), 4);
        let two: Value = serde_json::from_str(&ink(&pts[..2], true, true)).unwrap();
        assert_eq!(two["features"][0]["geometry"]["type"], "LineString");
        assert_eq!(two["features"].as_array().unwrap().len(), 3);
        let none: Value = serde_json::from_str(&ink(&[], false, true)).unwrap();
        assert!(none["features"].as_array().unwrap().is_empty());
    }

    #[test]
    fn a_sonder_marker_stands_at_its_house_or_the_middle_of_its_street() {
        use fm_domain::{
            note::{Pin, PinStatus},
            GebietId, Key, NoteId, Notiz, OpId,
        };
        let field = Field {
            houses: vec![fm_field::House { key: Key::house("1"), at: [1.0, 2.0], ring: vec![], street: None, number: "1".into(), addr: None }],
            streets: vec![fm_field::Street { key: Key::segment("s"), name: "A".into(), line: vec![[0.0, 0.0], [5.0, 5.0], [9.0, 9.0]], path: false }],
        };
        let note = |id: &str, key: Key, pin: Option<PinStatus>, deleted: bool| Notiz {
            id: NoteId::new(id),
            key,
            gebiet: GebietId::new("g"),
            flag: None,
            text: String::new(),
            rev: OpId::new("x"),
            deleted,
            by: "a".into(),
            pin: pin.map(|status| Pin { title: "Kiste".into(), status }),
        };
        let notes = [
            note("p1", Key::house("1"), Some(PinStatus::Collected), false),
            note("p2", Key::segment("s"), Some(PinStatus::Open), false),
            note("n1", Key::house("1"), None, false),
            note("p3", Key::house("1"), Some(PinStatus::Open), true),
            note("p4", Key::house("9"), Some(PinStatus::Open), false),
        ];
        let v: Value = serde_json::from_str(&pins(&field, &notes)).unwrap();
        let got: Vec<(String, Value, String)> = v["features"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| (f["properties"]["key"].as_str().unwrap().into(), f["geometry"]["coordinates"].clone(), f["properties"]["color"].as_str().unwrap().into()))
            .collect();
        assert_eq!(
            got,
            [("p1".into(), json!([1.0, 2.0]), pin_color(PinStatus::Collected).into()), ("p2".into(), json!([5.0, 5.0]), pin_color(PinStatus::Open).into())]
        );
        assert_ne!(pin_color(PinStatus::Collected), pin_color(PinStatus::Open));
    }
}
