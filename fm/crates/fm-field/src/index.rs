//! The questions the marking tools ask, answered from a grid over the field so that a tap among a hundred thousand houses looks at a few.
use crate::{
    geo::{self, Bounds, Frame, Metres},
    Field, LngLat,
};
use std::collections::HashMap;

/// The side of a grid cell, in metres.
const CELL: f64 = 60.0;

/// The street a house's address names: its own, else that of its piece.
fn street_name<'a>(field: &'a Field, h: &'a crate::House) -> &'a str {
    h.addr.as_deref().or_else(|| h.street.and_then(|s| field.streets.get(s as usize)).map(|s| s.name.as_str())).unwrap_or("")
}

pub struct Index {
    frame: Frame,
    houses: Vec<Metres>,
    streets: Vec<Vec<Metres>>,
    house_cells: HashMap<(i32, i32), Vec<u32>>,
    street_cells: HashMap<(i32, i32), Vec<u32>>,
    by_street: Vec<Vec<u32>>,
    /// The streets between crossings: each piece's street, and the pieces of each street in order.
    street_of: Vec<u32>,
    whole: Vec<Vec<u32>>,
    graph: crate::route::Graph,
}

fn cell(p: Metres) -> (i32, i32) {
    ((p[0] / CELL).floor() as i32, (p[1] / CELL).floor() as i32)
}

impl Index {
    pub fn new(field: &Field) -> Index {
        let origin = field.houses.first().map(|h| h.at).or_else(|| field.streets.first().and_then(|s| s.line.first().copied())).unwrap_or([0.0, 0.0]);
        let frame = Frame::at(origin);
        let houses: Vec<Metres> = field.houses.iter().map(|h| frame.xy(h.at)).collect();
        let streets: Vec<Vec<Metres>> = field.streets.iter().map(|s| s.line.iter().map(|p| frame.xy(*p)).collect()).collect();
        let mut house_cells: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        let mut by_street = vec![Vec::new(); streets.len()];
        for (i, p) in houses.iter().enumerate() {
            house_cells.entry(cell(*p)).or_default().push(i as u32);
            if let Some(list) = field.houses[i].street.and_then(|s| by_street.get_mut(s as usize)) {
                list.push(i as u32);
            }
        }
        let mut street_cells: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for (i, line) in streets.iter().enumerate() {
            let b = Bounds::of(line);
            if b.is_empty() {
                continue;
            }
            let (lo, hi) = (cell(b.min), cell(b.max));
            for x in lo.0..=hi.0 {
                for y in lo.1..=hi.1 {
                    street_cells.entry((x, y)).or_default().push(i as u32);
                }
            }
        }
        let paths: Vec<bool> = field.streets.iter().map(|s| s.path).collect();
        let graph = crate::route::Graph::new(&streets, &paths);
        let mut named: HashMap<&str, u32> = HashMap::new();
        let mut whole: Vec<Vec<(u32, u32)>> = Vec::new();
        let street_of: Vec<u32> = field
            .streets
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let (name, n) = s.group();
                let g = *named.entry(name).or_insert_with(|| {
                    whole.push(Vec::new());
                    (whole.len() - 1) as u32
                });
                whole[g as usize].push((n, i as u32));
                g
            })
            .collect();
        let whole = whole
            .into_iter()
            .map(|mut w| {
                w.sort_unstable();
                w.into_iter().map(|(_, i)| i).collect()
            })
            .collect();
        Index { frame, houses, streets, house_cells, street_cells, by_street, street_of, whole, graph }
    }

    fn around<'a>(cells: &'a HashMap<(i32, i32), Vec<u32>>, p: Metres, reach: f64) -> impl Iterator<Item = u32> + 'a {
        let (lo, hi) = (cell([p[0] - reach, p[1] - reach]), cell([p[0] + reach, p[1] + reach]));
        (lo.0..=hi.0).flat_map(move |x| (lo.1..=hi.1).map(move |y| (x, y))).filter_map(|c| cells.get(&c)).flatten().copied()
    }

    /// The house nearest to `p`, if one is within `reach` metres.
    pub fn house_at(&self, p: LngLat, reach: f64) -> Option<u32> {
        let m = self.frame.xy(p);
        let dist = |i: u32| (self.houses[i as usize][0] - m[0]).hypot(self.houses[i as usize][1] - m[1]);
        Self::around(&self.house_cells, m, reach).map(|i| (dist(i), i)).filter(|(d, _)| *d <= reach).min_by(|a, b| a.partial_cmp(b).unwrap()).map(|(_, i)| i)
    }

    /// The street piece nearest to `p`, if one is within `reach` metres.
    pub fn street_at(&self, p: LngLat, reach: f64) -> Option<u32> {
        let m = self.frame.xy(p);
        let mut seen: Vec<u32> = Self::around(&self.street_cells, m, reach).collect();
        seen.sort_unstable();
        seen.dedup();
        seen.into_iter()
            .map(|i| (geo::to_line(m, &self.streets[i as usize]), i))
            .filter(|(d, _)| *d <= reach)
            .min_by(|a, b| a.partial_cmp(b).unwrap())
            .map(|(_, i)| i)
    }

    /// The houses within `reach` metres of a stroke, in the order the stroke meets them.
    pub fn houses_along(&self, stroke: &[LngLat], reach: f64) -> Vec<u32> {
        let line: Vec<Metres> = stroke.iter().map(|p| self.frame.xy(*p)).collect();
        let mut out = Vec::new();
        let mut taken = std::collections::HashSet::new();
        let pieces: Vec<[Metres; 2]> = if line.len() == 1 { vec![[line[0], line[0]]] } else { line.windows(2).map(|w| [w[0], w[1]]).collect() };
        for [a, b] in pieces {
            let steps = ((a[0] - b[0]).hypot(a[1] - b[1]) / CELL).ceil().max(1.0) as usize;
            let mut found: Vec<(f64, u32)> = Vec::new();
            for s in 0..=steps {
                let t = s as f64 / steps as f64;
                let at = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                for i in Self::around(&self.house_cells, at, reach) {
                    let (d, along) = geo::to_piece(self.houses[i as usize], a, b);
                    if d <= reach && taken.insert(i) {
                        found.push((along, i));
                    }
                }
            }
            found.sort_by(|x, y| x.partial_cmp(y).unwrap());
            out.extend(found.into_iter().map(|(_, i)| i));
        }
        out
    }

    /// The houses inside a loop.
    pub fn houses_in(&self, ring: &[LngLat]) -> Vec<u32> {
        let ring: Vec<Metres> = ring.iter().map(|p| self.frame.xy(*p)).collect();
        let b = Bounds::of(&ring);
        if b.is_empty() || ring.len() < 3 {
            return Vec::new();
        }
        let (lo, hi) = (cell(b.min), cell(b.max));
        let mut out: Vec<u32> = (lo.0..=hi.0)
            .flat_map(|x| (lo.1..=hi.1).map(move |y| (x, y)))
            .filter_map(|c| self.house_cells.get(&c))
            .flatten()
            .copied()
            .filter(|i| geo::contains(&ring, self.houses[*i as usize]))
            .collect();
        out.sort_unstable();
        out
    }

    /// Every piece of the street between two crossings that `piece` is part of, in order (v5: a tap marks the whole street).
    pub fn whole_street(&self, piece: u32) -> &[u32] {
        self.street_of.get(piece as usize).and_then(|g| self.whole.get(*g as usize)).map_or(&[], Vec::as_slice)
    }

    /// No house stands along the street between crossings that `piece` is part of ("Nur Straßen mit Häusern" leaves such streets out).
    pub fn bare(&self, piece: u32) -> bool {
        self.whole_street(piece).iter().all(|p| self.houses_of(*p).is_empty())
    }

    /// The street pieces a stroke passes within `reach` metres, in the order it meets them.
    pub fn streets_along(&self, stroke: &[LngLat], reach: f64) -> Vec<u32> {
        let line: Vec<Metres> = stroke.iter().map(|p| self.frame.xy(*p)).collect();
        let mut out = Vec::new();
        let mut taken = std::collections::HashSet::new();
        for (n, at) in line.iter().enumerate() {
            // between two points of the stroke, every few metres: a fast finger leaves gaps
            let from = if n == 0 { *at } else { line[n - 1] };
            let steps = ((at[0] - from[0]).hypot(at[1] - from[1]) / (reach.max(1.0))).ceil().max(1.0) as usize;
            for s in 1..=steps {
                let t = s as f64 / steps as f64;
                let p = [from[0] + (at[0] - from[0]) * t, from[1] + (at[1] - from[1]) * t];
                let mut near: Vec<(f64, u32)> = Self::around(&self.street_cells, p, reach)
                    .filter(|i| !taken.contains(i))
                    .map(|i| (geo::to_line(p, &self.streets[i as usize]), i))
                    .filter(|(d, _)| *d <= reach)
                    .collect();
                near.sort_by(|x, y| x.partial_cmp(y).unwrap());
                for (_, i) in near {
                    if taken.insert(i) {
                        out.push(i);
                    }
                }
            }
        }
        out
    }

    /// The street pieces whose middle lies inside a loop.
    pub fn streets_in(&self, ring: &[LngLat]) -> Vec<u32> {
        let ring: Vec<Metres> = ring.iter().map(|p| self.frame.xy(*p)).collect();
        if ring.len() < 3 {
            return Vec::new();
        }
        let b = Bounds::of(&ring);
        (0..self.streets.len() as u32)
            .filter(|i| {
                let l = &self.streets[*i as usize];
                let (Some(a), Some(z)) = (l.first(), l.last()) else { return false };
                let mid = [(a[0] + z[0]) / 2.0, (a[1] + z[1]) / 2.0];
                b.has(mid) && geo::contains(&ring, mid)
            })
            .collect()
    }

    /// The houses of a street piece.
    pub fn houses_of(&self, street: u32) -> &[u32] {
        self.by_street.get(street as usize).map(Vec::as_slice).unwrap_or(&[])
    }

    /// The houses a walk from house `a` to house `b` passes: those of the same street (by name) that lie between the two, both included, in
    /// the order of the walk. Houses on different streets have nothing between them: just the two.
    pub fn between(&self, field: &Field, a: u32, b: u32) -> Vec<u32> {
        let (ha, hb) = (&field.houses[a as usize], &field.houses[b as usize]);
        if a == b {
            return vec![a];
        }
        let want = street_name(field, ha);
        if want.is_empty() || want != street_name(field, hb) {
            return vec![a, b];
        }
        let (pa, pb) = (self.houses[a as usize], self.houses[b as usize]);
        let (dx, dy) = (pb[0] - pa[0], pb[1] - pa[1]);
        let len2 = dx * dx + dy * dy;
        let mut on: Vec<(f64, u32)> = field
            .houses
            .iter()
            .enumerate()
            .filter(|(_, h)| street_name(field, h) == want)
            .filter_map(|(i, _)| {
                let p = self.houses[i];
                let t = ((p[0] - pa[0]) * dx + (p[1] - pa[1]) * dy) / len2;
                let off = geo::to_piece(p, pa, pb).0;
                // between the two along the walk, and not on a far-away part of a street of the same name
                ((-1e-9..=1.0 + 1e-9).contains(&t) && off <= 45.0).then_some((t, i as u32))
            })
            .collect();
        on.sort_by(|x, y| x.partial_cmp(y).unwrap());
        on.into_iter().map(|(_, i)| i).collect()
    }

    /// Strecke (as in v5): the street pieces of the way through the tapped pieces, in order, along the streets (each piece once). `None`
    /// when two following pieces are not connected within the field.
    pub fn route(&self, anchors: &[u32]) -> Option<Vec<u32>> {
        self.graph.route(anchors)
    }

    /// How long these street pieces are together, in metres.
    pub fn length_m(&self, pieces: &[u32]) -> f64 {
        pieces
            .iter()
            .filter_map(|p| self.streets.get(*p as usize))
            .map(|l| l.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum::<f64>())
            .sum()
    }
}
