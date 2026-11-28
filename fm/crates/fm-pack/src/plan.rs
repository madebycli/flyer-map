//! What to ask the map source (Overpass) for: the box around an outline with a margin, and the query for it. Which cells a Gebiet needs is
//! `fm_domain::map` (the grid of Plan 062 §5).
use crate::js::to_fixed;

pub type LngLat = [f64; 2];
/// `[south, west, north, east]`
pub type Bbox = [f64; 4];

/// One request: roads (with node ids), buildings and address nodes inside the box.
pub fn overpass_query(bbox: &Bbox) -> String {
    let b = bbox.iter().map(|n| to_fixed(*n, 6)).collect::<Vec<_>>().join(",");
    format!("[out:json][timeout:60];(way[\"highway\"]({b});way[\"building\"]({b});node[\"addr:housenumber\"]({b}););out geom qt;")
}

fn radians(deg: f64) -> f64 {
    (deg * std::f64::consts::PI) / 180.0
}

/// The outline's box plus `meters` on every side.
pub fn padded_bbox(ring: &[LngLat], meters: f64) -> Bbox {
    let (mut s, mut w, mut n, mut e) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for &[lng, lat] in ring {
        s = s.min(lat);
        n = n.max(lat);
        w = w.min(lng);
        e = e.max(lng);
    }
    let d_lat = meters / 110_574.0;
    let d_lng = meters / (111_320.0 * libm::cos(radians((s + n) / 2.0)));
    [s - d_lat, w - d_lng, n + d_lat, e + d_lng]
}
