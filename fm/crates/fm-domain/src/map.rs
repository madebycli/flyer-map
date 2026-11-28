//! Where a Gebiet's houses and streets come from (Plan 062 §5): a fixed grid over the world, one derived piece of map per cell, each named by
//! its content. A Gebiet pins the pieces it uses, so every device sees the same houses; which cells an outline needs is a rule, the same here
//! and on every device.
use serde::{Deserialize, Serialize};

/// The size of a cell in degrees: about 2 km by 2.2 km in Germany. Fixed for good: changing it would rename every piece.
pub const CELL_LNG: f64 = 0.03;
pub const CELL_LAT: f64 = 0.02;
/// No Gebiet pins more pieces than this (about 2 800 km² at 51° N): the limit only stops a runaway outline.
pub const MAX_PINS: usize = 600;

/// A cell of the grid: column `x` east of 0° and row `y` north of the equator (negative to the west and south).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CellId {
    pub x: i32,
    pub y: i32,
}

impl CellId {
    /// The cell a point lies in. The west and south edges belong to the cell, the east and north edges to the neighbour.
    pub fn of(p: [f64; 2]) -> CellId {
        CellId { x: (p[0] / CELL_LNG).floor() as i32, y: (p[1] / CELL_LAT).floor() as i32 }
    }
    /// `[west, south, east, north]`
    pub fn bounds(self) -> [f64; 4] {
        let (w, s) = (f64::from(self.x) * CELL_LNG, f64::from(self.y) * CELL_LAT);
        [w, s, w + CELL_LNG, s + CELL_LAT]
    }
    /// Does a point belong to this cell?
    pub fn holds(self, p: [f64; 2]) -> bool {
        CellId::of(p) == self
    }
}

fn inside(ring: &[[f64; 2]], p: [f64; 2]) -> bool {
    let mut inside = false;
    let n = ring.len();
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
    }
    inside
}

fn side(p: [f64; 2], q: [f64; 2], r: [f64; 2]) -> f64 {
    (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
}

fn crosses(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
}

/// Does the outline meet the cell (share any area with it)?
fn meets(ring: &[[f64; 2]], cell: CellId) -> bool {
    let [w, s, e, n] = cell.bounds();
    let corners = [[w, s], [e, s], [e, n], [w, n]];
    if ring.iter().any(|p| p[0] >= w && p[0] < e && p[1] >= s && p[1] < n) || corners.iter().any(|c| inside(ring, *c)) {
        return true;
    }
    let edges = [(corners[0], corners[1]), (corners[1], corners[2]), (corners[2], corners[3]), (corners[3], corners[0])];
    ring.windows(2).any(|r| edges.iter().any(|(c, d)| crosses(r[0], r[1], *c, *d)))
}

/// The cells an outline needs, in order: every cell it shares area with. `None` when it would need more than [`MAX_PINS`].
pub fn cells_of(ring: &[[f64; 2]]) -> Option<Vec<CellId>> {
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for p in ring {
        lo = [lo[0].min(p[0]), lo[1].min(p[1])];
        hi = [hi[0].max(p[0]), hi[1].max(p[1])];
    }
    if ring.is_empty() || !lo[0].is_finite() || !hi[0].is_finite() {
        return Some(Vec::new());
    }
    let (a, b) = (CellId::of(lo), CellId::of(hi));
    let span = (i64::from(b.x) - i64::from(a.x) + 1) * (i64::from(b.y) - i64::from(a.y) + 1);
    if span > (MAX_PINS * 4) as i64 {
        return None;
    }
    let mut out = Vec::new();
    for y in a.y..=b.y {
        for x in a.x..=b.x {
            let cell = CellId { x, y };
            if meets(ring, cell) {
                out.push(cell);
            }
        }
    }
    (out.len() <= MAX_PINS).then_some(out)
}

/// One derived piece of map, as a Gebiet uses it: the cell and the name of the bytes (their SHA-256, 64 lower-case hex digits).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pin {
    pub cell: CellId,
    pub name: String,
}

/// The map of a Gebiet: the pieces it uses, which derivation made them, and how many houses lie inside its outline.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapPins {
    pub pins: Vec<Pin>,
    pub engine: String,
    pub houses: u32,
}

/// Is this the name of a piece: 64 lower-case hex digits?
pub fn is_name(name: &str) -> bool {
    name.len() == 64 && name.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(w: f64, s: f64, e: f64, n: f64) -> Vec<[f64; 2]> {
        vec![[w, s], [e, s], [e, n], [w, n], [w, s]]
    }

    #[test]
    fn a_point_is_in_one_cell_and_the_edges_belong_to_the_west_and_south() {
        let c = CellId::of([13.01, 51.21]);
        assert_eq!(c, CellId { x: 433, y: 2560 });
        assert!(c.holds([c.bounds()[0], c.bounds()[1]]));
        assert!(!c.holds([c.bounds()[2], c.bounds()[1] + 0.001]));
        assert_eq!(CellId::of([-0.01, -0.01]), CellId { x: -1, y: -1 }, "west and south of zero");
    }

    #[test]
    fn a_small_outline_needs_its_cell_and_one_across_an_edge_needs_both() {
        let one = cells_of(&rect(13.005, 51.205, 13.01, 51.21)).unwrap();
        assert_eq!(one.len(), 1);
        let two = cells_of(&rect(13.045, 51.205, 13.055, 51.21)).unwrap();
        assert_eq!(two, vec![CellId { x: 434, y: 2560 }, CellId { x: 435, y: 2560 }]);
    }

    #[test]
    fn a_diagonal_outline_skips_the_corners_it_does_not_touch() {
        // a thin band from south-west to north-east over a 3 by 3 block of cells
        let w = 0.003;
        let band =
            vec![[13.001, 51.201], [13.001 + w, 51.201], [13.089, 51.259 - w], [13.089, 51.259], [13.089 - w, 51.259], [13.001, 51.201 + w], [13.001, 51.201]];
        let cells = cells_of(&band).unwrap();
        assert!(cells.len() < 9, "{cells:?}");
        assert!(cells.contains(&CellId::of([13.001, 51.201])) && cells.contains(&CellId::of([13.089, 51.259])));
        assert!(!cells.contains(&CellId::of([13.089, 51.201])), "the south-east corner is not touched");
    }

    #[test]
    fn a_cell_wholly_inside_a_large_outline_is_needed_too() {
        // 3 by 3 cells: the middle one holds no corner of the outline and no edge crosses it
        let cells = cells_of(&rect(13.025, 51.205, 13.105, 51.255)).unwrap();
        assert_eq!(cells.len(), 9);
        assert!(cells.contains(&CellId::of([13.065, 51.23])));
    }

    #[test]
    fn a_runaway_outline_is_refused() {
        assert!(cells_of(&rect(5.0, 47.0, 15.0, 55.0)).is_none());
        assert_eq!(cells_of(&[]), Some(Vec::new()));
    }

    #[test]
    fn names_are_sha256_in_hex() {
        assert!(is_name(&"a1".repeat(32)));
        assert!(!is_name(&"A1".repeat(32)));
        assert!(!is_name("abc"));
    }
}
