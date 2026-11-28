//! Geometry on a small piece of the earth: a flat frame in metres around a point, good for a town.
pub type LngLat = [f64; 2];
/// A point in metres, east and north of the origin of a [`Frame`].
pub type Metres = [f64; 2];

const M_LAT: f64 = 110_574.0;
const M_LNG: f64 = 111_320.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub origin: LngLat,
    cos: f64,
}

impl Frame {
    pub fn at(origin: LngLat) -> Frame {
        Frame { origin, cos: origin[1].to_radians().cos().max(0.01) }
    }
    pub fn xy(&self, p: LngLat) -> Metres {
        [(p[0] - self.origin[0]) * self.cos * M_LNG, (p[1] - self.origin[1]) * M_LAT]
    }
    pub fn lnglat(&self, m: Metres) -> LngLat {
        [self.origin[0] + m[0] / (self.cos * M_LNG), self.origin[1] + m[1] / M_LAT]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: [f64; 2],
    pub max: [f64; 2],
}

impl Bounds {
    /// The box around the points; around nothing, a box nothing is in.
    pub fn of(points: &[[f64; 2]]) -> Bounds {
        let mut b = Bounds { min: [f64::INFINITY; 2], max: [f64::NEG_INFINITY; 2] };
        for p in points {
            b.add(*p);
        }
        b
    }
    pub fn add(&mut self, p: [f64; 2]) {
        self.min = [self.min[0].min(p[0]), self.min[1].min(p[1])];
        self.max = [self.max[0].max(p[0]), self.max[1].max(p[1])];
    }
    pub fn has(&self, p: [f64; 2]) -> bool {
        (0..2).all(|i| p[i] >= self.min[i] && p[i] <= self.max[i])
    }
    pub fn is_empty(&self) -> bool {
        self.min[0] > self.max[0]
    }
    /// Width plus height: a measure of size for ordering boxes.
    pub fn span(&self) -> f64 {
        (self.max[0] - self.min[0]) + (self.max[1] - self.min[1])
    }
    pub fn center(&self) -> [f64; 2] {
        [(self.min[0] + self.max[0]) / 2.0, (self.min[1] + self.max[1]) / 2.0]
    }
}

/// Is `p` inside the ring (closed or not)? A point exactly on the border may be either.
pub fn contains(ring: &[[f64; 2]], p: [f64; 2]) -> bool {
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

/// The distance from `p` to the piece from `a` to `b`, and how far along the piece (0 to 1) the nearest point is.
pub fn to_piece(p: Metres, a: Metres, b: Metres) -> (f64, f64) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let t = if len2 == 0.0 { 0.0 } else { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0) };
    let (x, y) = (a[0] + t * dx, a[1] + t * dy);
    (((p[0] - x).powi(2) + (p[1] - y).powi(2)).sqrt(), t)
}

/// The distance from `p` to a line of several pieces.
pub fn to_line(p: Metres, line: &[Metres]) -> f64 {
    match line {
        [] => f64::INFINITY,
        [only] => to_piece(p, *only, *only).0,
        _ => line.windows(2).map(|w| to_piece(p, w[0], w[1]).0).fold(f64::INFINITY, f64::min),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frame_goes_there_and_back() {
        let f = Frame::at([13.0, 51.2]);
        let p = [13.0123, 51.2045];
        let back = f.lnglat(f.xy(p));
        assert!((back[0] - p[0]).abs() < 1e-12 && (back[1] - p[1]).abs() < 1e-12);
        // one thousandth of a degree north is about 110 m
        assert!((f.xy([13.0, 51.201])[1] - 110.574).abs() < 0.001);
    }

    #[test]
    fn inside_and_outside_of_a_ring_with_a_dent() {
        let ring = [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [2.0, 1.0], [0.0, 4.0], [0.0, 0.0]];
        assert!(contains(&ring, [1.0, 1.0]));
        assert!(contains(&ring, [3.5, 2.0]));
        assert!(!contains(&ring, [2.0, 3.0]), "in the dent");
        assert!(!contains(&ring, [5.0, 1.0]));
        assert!(!contains(&[], [0.0, 0.0]));
    }

    #[test]
    fn the_distance_to_a_piece_ends_at_its_ends() {
        assert_eq!(to_piece([5.0, 3.0], [0.0, 0.0], [10.0, 0.0]), (3.0, 0.5));
        assert_eq!(to_piece([-4.0, 3.0], [0.0, 0.0], [10.0, 0.0]), (5.0, 0.0));
        assert_eq!(to_piece([1.0, 1.0], [1.0, 1.0], [1.0, 1.0]).0, 0.0);
        assert_eq!(to_line([0.0, 2.0], &[[0.0, 0.0], [1.0, 0.0], [1.0, 5.0]]), 1.0);
    }
}
