//! A made-up place as an Overpass answer, for the try-out mode and for tests: a lattice of streets, houses with addresses along them, now and
//! then a block without houses. Everything about it depends on where it is, never on the box asked for, so two overlapping boxes describe the
//! same streets and houses with the same ids, as the real source does.
use fm_domain::map::CellId;
use serde_json::{json, Value};

/// The lattice is anchored here; nothing of it is real.
pub const ORIGIN: [f64; 2] = [13.0, 51.2];
/// The distance between two streets, in metres.
pub const BLOCK: f64 = 90.0;
const M_LAT: f64 = 110_574.0;
const M_LNG: f64 = 111_320.0;
const EAST_WEST: [&str; 8] = ["Lindenweg", "Hauptstraße", "Kirchgasse", "Schulstraße", "Rosenweg", "Gartenstraße", "Bergstraße", "Uferweg"];
const NORTH_SOUTH: [&str; 8] = ["Am Markt", "Birkenallee", "Mühlenweg", "Eichenweg", "Wiesenpfad", "Tulpenstraße", "Sonnenhang", "Akazienweg"];
/// Houses on each side of a block, along an east-west street.
const PER_SIDE: i64 = 3;

fn cos() -> f64 {
    ORIGIN[1].to_radians().cos()
}
fn at(x: f64, y: f64) -> Value {
    json!({"lat": ORIGIN[1] + y / M_LAT, "lon": ORIGIN[0] + x / (cos() * M_LNG)})
}
fn metres(lng: f64, lat: f64) -> (f64, f64) {
    ((lng - ORIGIN[0]) * cos() * M_LNG, (lat - ORIGIN[1]) * M_LAT)
}
fn mix(a: i64, b: i64) -> u64 {
    (a as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (b as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f)
}
/// Some blocks are a park: no houses.
fn park(i: i64, j: i64) -> bool {
    mix(i, j).is_multiple_of(11)
}
fn node(i: i64, j: i64) -> i64 {
    1_000_000_000 + (i + 50_000) * 100_000 + (j + 50_000)
}
fn name(list: &[&str; 8], lane: i64) -> String {
    list[lane.rem_euclid(8) as usize].to_string()
}

/// The answer for `[south, west, north, east]`.
pub fn overpass(bbox: [f64; 4]) -> Value {
    let (x0, y0) = metres(bbox[1], bbox[0]);
    let (x1, y1) = metres(bbox[3], bbox[2]);
    let lanes = |lo: f64, hi: f64| ((lo / BLOCK).floor() as i64)..=((hi / BLOCK).ceil() as i64);
    let (is, js) = (lanes(x0, x1), lanes(y0, y1));
    let mut elements = Vec::new();
    // streets: one way per lattice line, running over the whole box (one node per crossing: the engine joins them there)
    for j in js.clone() {
        let nodes: Vec<i64> = is.clone().map(|i| node(i, j)).collect();
        let geometry: Vec<Value> = is.clone().map(|i| at(i as f64 * BLOCK, j as f64 * BLOCK)).collect();
        elements.push(json!({"type": "way", "id": 10_000_000_000i64 + j, "tags": {"highway": "residential", "name": name(&EAST_WEST, j)}, "nodes": nodes, "geometry": geometry}));
    }
    for i in is.clone() {
        let nodes: Vec<i64> = js.clone().map(|j| node(i, j)).collect();
        let geometry: Vec<Value> = js.clone().map(|j| at(i as f64 * BLOCK, j as f64 * BLOCK)).collect();
        elements.push(json!({"type": "way", "id": 20_000_000_000i64 + i, "tags": {"highway": "residential", "name": name(&NORTH_SOUTH, i)}, "nodes": nodes, "geometry": geometry}));
    }
    // houses: along the east-west streets, on both sides, and one on each side of a north-south street in the middle of the block
    let mut house = |x: f64, y: f64, id: i64, number: i64, street: String| {
        if x < x0 || x > x1 || y < y0 || y > y1 {
            return;
        }
        let (w, h) = (6.5, 5.0);
        let ring: Vec<Value> = [(x - w, y - h), (x + w, y - h), (x + w, y + h), (x - w, y + h), (x - w, y - h)].iter().map(|p| at(p.0, p.1)).collect();
        elements.push(
            json!({"type": "way", "id": id, "tags": {"building": "house", "addr:housenumber": number.to_string(), "addr:street": street}, "geometry": ring}),
        );
    };
    for i in is.clone() {
        for j in js.clone() {
            let (x, y) = (i as f64 * BLOCK, j as f64 * BLOCK);
            let id = |k: i64| 30_000_000_000i64 + ((i + 50_000) * 100_000 + (j + 50_000)) * 10 + k;
            for n in 0..PER_SIDE {
                let hx = x + BLOCK * (n as f64 + 0.5) / PER_SIDE as f64;
                let number = (i * PER_SIDE + n).rem_euclid(200) * 2;
                if !park(i, j) {
                    house(hx, y + 15.0, id(n), number + 1, name(&EAST_WEST, j));
                }
                if !park(i, j - 1) {
                    house(hx, y - 15.0, id(3 + n), number + 2, name(&EAST_WEST, j));
                }
            }
            let number = j.rem_euclid(200) * 2;
            if !park(i, j) {
                house(x + 15.0, y + BLOCK / 2.0, id(6), number + 1, name(&NORTH_SOUTH, i));
            }
            if !park(i - 1, j) {
                house(x - 15.0, y + BLOCK / 2.0, id(7), number + 2, name(&NORTH_SOUTH, i));
            }
        }
    }
    json!({"version": 0.6, "elements": elements})
}

/// The answer the source would give for a cell.
pub fn for_cell(cell: CellId) -> Value {
    overpass(crate::fetch_box(cell))
}

/// An outline of whole blocks: from crossing (`i`, `j`), `w` blocks east and `h` blocks north, pulled in by `pull` metres.
pub fn blocks(i: i64, j: i64, w: i64, h: i64, pull: f64) -> Vec<[f64; 2]> {
    let (a, b) = ((i as f64 * BLOCK + pull, j as f64 * BLOCK + pull), ((i + w) as f64 * BLOCK - pull, (j + h) as f64 * BLOCK - pull));
    let p = |x: f64, y: f64| {
        let v = at(x, y);
        [v["lon"].as_f64().unwrap_or(0.0), v["lat"].as_f64().unwrap_or(0.0)]
    };
    vec![p(a.0, a.1), p(b.0, a.1), p(b.0, b.1), p(a.0, b.1), p(a.0, a.1)]
}

/// The streets in a box, as lines: the base map of the try-out mode (drawn, not derived).
pub fn streets(bbox: [f64; 4]) -> Vec<Vec<[f64; 2]>> {
    let answer = overpass(bbox);
    let point = |v: &Value| [v["lon"].as_f64().unwrap_or(0.0), v["lat"].as_f64().unwrap_or(0.0)];
    answer["elements"]
        .as_array()
        .map(|all| {
            all.iter()
                .filter(|e| e["tags"]["highway"].is_string())
                .map(|e| e["geometry"].as_array().map(|g| g.iter().map(point).collect()).unwrap_or_default())
                .collect()
        })
        .unwrap_or_default()
}
