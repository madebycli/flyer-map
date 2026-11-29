//! Drawing a Gebiet tap by tap: a corner that would make the path cross itself is refused, and so is a closing edge that would.
use fm_area::{check, close, closing_crosses, next_crosses, DrawError};

// a few hundred metres around 51.2 N, 13.0 E
fn p(x: f64, y: f64) -> [f64; 2] {
    [13.0 + x * 0.001, 51.2 + y * 0.001]
}

#[test]
fn a_corner_that_would_cross_the_path_is_refused() {
    let path = [p(0.0, 0.0), p(2.0, 0.0), p(2.0, 2.0)];
    assert!(!next_crosses(&path, p(0.0, 2.0)), "a square goes on");
    assert!(next_crosses(&path, p(1.0, -1.0)), "back across the first edge");
    assert!(!next_crosses(&path[..1], p(5.0, 5.0)), "one corner has nothing to cross");
}

#[test]
fn turning_straight_back_counts_as_crossing() {
    let path = [p(0.0, 0.0), p(2.0, 0.0)];
    assert!(next_crosses(&path, p(1.0, 0.0)), "back along the edge just drawn");
    assert!(!next_crosses(&path, p(3.0, 0.0)), "straight on is fine");
}

#[test]
fn a_closing_edge_that_would_cross_is_seen() {
    // a spiral, valid tap by tap, whose closing edge cuts through its inner turn
    let spiral = [p(0.0, 0.0), p(4.0, 0.0), p(4.0, 4.0), p(1.0, 4.0), p(1.0, 1.0), p(3.0, 1.0), p(3.0, 2.0)];
    for i in 2..spiral.len() {
        assert!(!next_crosses(&spiral[..i], spiral[i]), "tap {i} is fine");
    }
    assert!(closing_crosses(&spiral));
    let square = [p(0.0, 0.0), p(2.0, 0.0), p(2.0, 2.0), p(0.0, 2.0)];
    assert!(!closing_crosses(&square));
}

/// What the taps let through, the full check takes: a path built only of accepted taps whose closing edge does not cross is never refused
/// as self-crossing.
#[test]
fn what_the_taps_accept_the_check_accepts() {
    let mut seed = 7u64;
    let mut next = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) % 1000) as f64 / 250.0
    };
    let mut checked = 0;
    for _ in 0..400 {
        let mut path = Vec::new();
        for _ in 0..8 {
            let c = p(next(), next());
            if !next_crosses(&path, c) {
                path.push(c);
            }
        }
        if path.len() >= 3 && !closing_crosses(&path) {
            checked += 1;
            assert_ne!(check(&close(&path), &[]), Err(DrawError::SelfCrossing), "{path:?}");
        }
    }
    assert!(checked > 100, "enough paths to mean something: {checked}");
}
