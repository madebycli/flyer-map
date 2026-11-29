//! Strecke (as in v5): the street pieces between tapped pieces, along the streets. The pieces are the edges of a graph whose nodes are their
//! ends (ends within 10 cm are one node); the way between two tapped pieces is the shortest one (Dijkstra over pieces, footways counted
//! 1.6 times their length so that a route keeps to the streets). Ported from the v5 engine (`session/route.rs`) onto the field of 8.
use crate::geo::Metres;
use std::{cmp::Ordering, collections::BinaryHeap, collections::HashMap};

/// Ends of pieces this close (metres) are one node.
const NODE_M: f64 = 0.1;

/// Footways and tracks cost this much more than their length.
const PATH_COST: f64 = 1.6;

pub struct Graph {
    from: Vec<u32>,
    to: Vec<u32>,
    cost: Vec<f64>,
    /// The pieces at each node.
    at: Vec<Vec<u32>>,
}

/// A heap entry ordered by (cost, piece), smallest first.
struct Item(f64, u32);
impl PartialEq for Item {
    fn eq(&self, o: &Self) -> bool {
        self.0 == o.0 && self.1 == o.1
    }
}
impl Eq for Item {}
impl PartialOrd for Item {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Item {
    fn cmp(&self, o: &Self) -> Ordering {
        o.0.partial_cmp(&self.0).unwrap_or(Ordering::Equal).then(o.1.cmp(&self.1))
    }
}

fn length(line: &[Metres]) -> f64 {
    line.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum()
}

impl Graph {
    /// From the pieces in metres, and whether each is a footway.
    pub fn new(lines: &[Vec<Metres>], paths: &[bool]) -> Graph {
        // the nodes by 10 cm cell; an end joins a node within 10 cm in its own or a neighbouring cell (two ends a hair apart on either side
        // of a cell's edge are still one node)
        let mut cells: HashMap<(i64, i64), Vec<(Metres, u32)>> = HashMap::new();
        let mut at: Vec<Vec<u32>> = Vec::new();
        let mut node = |p: Metres, at: &mut Vec<Vec<u32>>| -> u32 {
            let key = ((p[0] / NODE_M).floor() as i64, (p[1] / NODE_M).floor() as i64);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    if let Some(found) = cells.get(&(key.0 + dx, key.1 + dy)).and_then(|c| c.iter().find(|(q, _)| (q[0] - p[0]).hypot(q[1] - p[1]) <= NODE_M)) {
                        return found.1;
                    }
                }
            }
            at.push(Vec::new());
            let n = (at.len() - 1) as u32;
            cells.entry(key).or_default().push((p, n));
            n
        };
        let (mut from, mut to, mut cost) = (Vec::new(), Vec::new(), Vec::new());
        for (i, line) in lines.iter().enumerate() {
            let (a, b) = match (line.first(), line.last()) {
                (Some(a), Some(b)) => (node(*a, &mut at), node(*b, &mut at)),
                _ => (u32::MAX, u32::MAX),
            };
            from.push(a);
            to.push(b);
            cost.push(length(line).max(0.1) * if paths.get(i).copied().unwrap_or(false) { PATH_COST } else { 1.0 });
            if a != u32::MAX {
                at[a as usize].push(i as u32);
                if b != a {
                    at[b as usize].push(i as u32);
                }
            }
        }
        Graph { from, to, cost, at }
    }

    /// The pieces from `a` to `b`, both included, along the cheapest way; `None` when they are not connected.
    fn shortest(&self, a: u32, b: u32) -> Option<Vec<u32>> {
        if a == b {
            return Some(vec![a]);
        }
        let n = self.cost.len();
        let (mut dist, mut prev) = (vec![f64::INFINITY; n], vec![u32::MAX; n]);
        let mut heap = BinaryHeap::new();
        dist[a as usize] = 0.0;
        heap.push(Item(0.0, a));
        while let Some(Item(d, piece)) = heap.pop() {
            if d > dist[piece as usize] {
                continue;
            }
            if piece == b {
                break;
            }
            for end in [self.from[piece as usize], self.to[piece as usize]] {
                let Some(next) = self.at.get(end as usize) else { continue };
                for &other in next {
                    let c = d + self.cost[other as usize];
                    if other != piece && c < dist[other as usize] {
                        dist[other as usize] = c;
                        prev[other as usize] = piece;
                        heap.push(Item(c, other));
                    }
                }
            }
        }
        if dist[b as usize].is_infinite() {
            return None;
        }
        let mut out = vec![b];
        while let Some(&last) = out.last().filter(|l| **l != a) {
            out.push(prev[last as usize]);
        }
        out.reverse();
        Some(out)
    }

    /// The pieces of the way through all `anchors` in order (each piece once); `None` when two following anchors are not connected.
    pub fn route(&self, anchors: &[u32]) -> Option<Vec<u32>> {
        if anchors.iter().any(|a| *a as usize >= self.cost.len()) {
            return None;
        }
        let mut out: Vec<u32> = anchors.first().copied().into_iter().collect();
        for w in anchors.windows(2) {
            for piece in self.shortest(w[0], w[1])? {
                if !out.contains(&piece) {
                    out.push(piece);
                }
            }
        }
        Some(out)
    }
}
