//! Road width along a stroke: steady widths from the lane counts, with gradual tapers where they
//! change and no bulges.
//!
//! Every lane has the same drawn width, so a road's width shows its number of lanes. The width is
//! kept separately for the left and the right carriageway half (lanes against and along the
//! stroke's direction), which places the centre line. Lane counts are made consistent first:
//! - a piece of at most `SMOOTH_MAX_M` whose neighbours on both sides have the same lanes gets
//!   those lanes too (OSM often has a short piece tagged differently in the middle of a road);
//! - a piece wider or narrower than both neighbours that cannot hold its two tapers is flattened
//!   to the neighbour closest in width;
//! - a different width over the last few metres of a road is ignored;
//! - the one exception is a real widening right before a junction (turn lanes): a piece that is
//!   wider than the road before it in the direction of travel and ends at a junction keeps its
//!   lanes.
//!
//! Where the lanes still change, the width follows a smooth taper whose length comes from the
//! class's taper ratio (metres of taper per metre of width change, from design values).

use crate::geom::smoothstep;

/// A piece of at most this length between two pieces with the same lanes takes their lanes.
pub const SMOOTH_MAX_M: f64 = 100.0;
/// A piece shorter than its two tapers plus this is flattened.
const MIN_PLATEAU_M: f64 = 10.0;
/// A different width over less than this at the very end of a road is ignored.
const MIN_END_PIECE_M: f64 = 8.0;
/// Widths closer than this are the same.
const SAME_M: f64 = 0.01;

/// One stretch of the road with its widths and the taper ratio of its class.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Piece {
    pub s0: f64,
    pub s1: f64,
    /// Width of the left and right halves (lanes × lane width).
    pub left: f64,
    pub right: f64,
    pub taper_ratio: f64,
    /// A junction (three or more roads) at its start and at its end.
    pub junction_start: bool,
    pub junction_end: bool,
}

impl Piece {
    fn total(&self) -> f64 {
        self.left + self.right
    }

    fn same_widths(&self, o: &Piece) -> bool {
        (self.left - o.left).abs() < SAME_M && (self.right - o.right).abs() < SAME_M
    }

    fn len(&self) -> f64 {
        self.s1 - self.s0
    }
}

/// A gradual change of width between `s0` and `s0 + length`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Taper {
    pub s0: f64,
    pub length: f64,
    pub d_left: f64,
    pub d_right: f64,
}

/// The width profile of a stroke.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Profile {
    pub left0: f64,
    pub right0: f64,
    pub tapers: Vec<Taper>,
    /// The flattened pieces (steady widths between the tapers).
    pub pieces: Vec<Piece>,
}

impl Profile {
    /// Left and right width at distance `s`.
    pub fn at(&self, s: f64) -> (f64, f64) {
        self.tapers.iter().fold((self.left0, self.right0), |(l, r), t| {
            let f = if t.length > 1e-9 { smoothstep((s - t.s0) / t.length) } else { f64::from(u8::from(s >= t.s0)) };
            (l + t.d_left * f, r + t.d_right * f)
        })
    }

    /// Is the width steady at `s` (not inside a taper)?
    pub fn steady(&self, s: f64) -> bool {
        self.tapers.iter().all(|t| s <= t.s0 + 1e-6 || s >= t.s0 + t.length - 1e-6)
    }

    /// Distances where extra points make the tapers smooth.
    pub fn sample_points(&self) -> impl Iterator<Item = f64> + '_ {
        self.tapers.iter().flat_map(|t| (0..=10).map(move |i| t.s0 + t.length * f64::from(i) / 10.0))
    }
}

/// The width profile from the pieces of a stroke (in order, covering it from start to end).
pub(crate) fn profile(pieces: &[Piece]) -> Profile {
    let mut p = merge(pieces);
    flatten(&mut p);
    let tapers = tapers(&p);
    let (left0, right0) = p.first().map_or((0.0, 0.0), |f| (f.left, f.right));
    Profile { left0, right0, tapers, pieces: p }
}

/// Joins neighbouring pieces with the same widths.
fn merge(pieces: &[Piece]) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::with_capacity(pieces.len());
    for &p in pieces {
        match out.last_mut() {
            Some(last) if last.same_widths(&p) => {
                last.s1 = p.s1;
                last.taper_ratio = last.taper_ratio.max(p.taper_ratio);
                last.junction_end = p.junction_end;
            }
            _ => out.push(p),
        }
    }
    out
}

/// Taper length for a change between two pieces.
fn taper_length(a: &Piece, b: &Piece) -> f64 {
    let change = (a.left - b.left).abs() + (a.right - b.right).abs();
    change * a.taper_ratio.max(b.taper_ratio)
}

/// Is `p` a turn-lane widening before a junction: more lanes than the road before it in the
/// direction of travel (right half: along the stroke, left half: against it), ending at a junction?
pub(crate) fn turn_lanes(prev: Option<&Piece>, p: &Piece, next: Option<&Piece>) -> bool {
    let along = p.junction_end && prev.is_some_and(|a| p.right > a.right + SAME_M);
    let against = p.junction_start && next.is_some_and(|b| p.left > b.left + SAME_M);
    along || against
}

/// Makes the lane counts consistent (see the module comment), until nothing changes.
fn flatten(p: &mut Vec<Piece>) {
    loop {
        let n = p.len();
        if n < 2 {
            return;
        }
        let mut changed = false;
        for i in 0..n {
            let len = p[i].len();
            let (prev, next) = (i.checked_sub(1).map(|k| p[k]), p.get(i + 1).copied());
            if turn_lanes(prev.as_ref(), &p[i], next.as_ref()) {
                continue;
            }
            let target = match (prev, next) {
                (Some(a), Some(b)) if a.same_widths(&b) && len <= SMOOTH_MAX_M => Some(a),
                (Some(a), Some(b)) => {
                    let w = p[i].total();
                    let extreme = (w > a.total() + SAME_M && w > b.total() + SAME_M)
                        || (w < a.total() - SAME_M && w < b.total() - SAME_M);
                    let needed = taper_length(&a, &p[i]) / 2.0 + taper_length(&p[i], &b) / 2.0 + MIN_PLATEAU_M;
                    (extreme && len < needed).then(|| {
                        // The neighbour closest in width (the longer one on a tie).
                        let (da, db) = ((w - a.total()).abs(), (w - b.total()).abs());
                        if da < db - SAME_M || (da < db + SAME_M && a.len() >= b.len()) { a } else { b }
                    })
                }
                (None, Some(b)) => (len < MIN_END_PIECE_M).then_some(b),
                (Some(a), None) => (len < MIN_END_PIECE_M).then_some(a),
                (None, None) => None,
            };
            if let Some(t) = target {
                p[i].left = t.left;
                p[i].right = t.right;
                changed = true;
                break;
            }
        }
        if !changed {
            return;
        }
        *p = merge(p);
    }
}

/// Places a taper at every change: centred on it where there is room, otherwise moved into the
/// longer side, and shortened only if the two pieces together are shorter than the taper.
fn tapers(p: &[Piece]) -> Vec<Taper> {
    let n = p.len();
    (1..n)
        .map(|k| {
            let (a, b) = (&p[k - 1], &p[k]);
            let mut length = taper_length(a, b);
            // A piece between two changes gives each of them half its length.
            let room = |piece: &Piece, shared: bool| if shared { piece.len() / 2.0 } else { piece.len() };
            let (room_a, room_b) = (room(a, k >= 2), room(b, k + 1 < n));
            // Turn lanes end at their junction: the road narrows after it (along the stroke) or
            // before it (against the stroke), never inside the turn lanes.
            let flare_ends_here = turn_lanes(k.checked_sub(2).map(|i| &p[i]), a, Some(b)) && a.junction_end;
            let flare_starts_here = turn_lanes(Some(a), b, p.get(k + 1)) && b.junction_start;
            let before = if flare_ends_here {
                length = length.min(room(b, k + 1 < n));
                0.0
            } else if flare_starts_here {
                length = length.min(room(a, k >= 2));
                length
            } else {
                length = length.min(room_a + room_b);
                // (max/min rather than clamp: the bounds may cross by a rounding error.)
                (length / 2.0).max(length - room_b).min(room_a)
            };
            Taper { s0: a.s1 - before, length, d_left: b.left - a.left, d_right: b.right - a.right }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(s0: f64, s1: f64, lanes_left: u8, lanes_right: u8, ratio: f64) -> Piece {
        Piece {
            s0,
            s1,
            left: 3.5 * f64::from(lanes_left),
            right: 3.5 * f64::from(lanes_right),
            taper_ratio: ratio,
            junction_start: false,
            junction_end: false,
        }
    }

    #[test]
    fn a_piece_between_equal_neighbours_takes_their_lanes() {
        // 2 + 2 lanes, then 90 m with 3 + 2, then 2 + 2 again: long enough for its tapers, but
        // the road around it has the same lanes on both sides, so it is the same road.
        let p =
            profile(&[piece(0.0, 300.0, 2, 2, 5.0), piece(300.0, 390.0, 3, 2, 5.0), piece(390.0, 700.0, 2, 2, 5.0)]);
        assert!(p.tapers.is_empty(), "{:?}", p.tapers);
        // Longer than SMOOTH_MAX_M: a real change of the road, kept with tapers.
        let p =
            profile(&[piece(0.0, 300.0, 2, 2, 5.0), piece(300.0, 450.0, 3, 2, 5.0), piece(450.0, 700.0, 2, 2, 5.0)]);
        assert_eq!(p.tapers.len(), 2);
    }

    #[test]
    fn turn_lanes_before_a_junction_are_kept_and_tapered() {
        // One-way, 2 lanes; the last 60 m before a junction have 4 lanes; after it 2 lanes again.
        let mut flare = piece(200.0, 260.0, 0, 4, 12.0);
        flare.junction_end = true;
        let mut after = piece(260.0, 500.0, 0, 2, 12.0);
        after.junction_start = true;
        let p = profile(&[piece(0.0, 200.0, 0, 2, 12.0), flare, after]);
        assert_eq!(p.pieces.len(), 3, "the widening stays");
        assert_eq!(p.at(240.0), (0.0, 14.0));
        // It widens gradually (7 m × 12 = 84 m, as much as fits) and never jumps.
        let mut prev = p.at(100.0).1;
        for i in 0..400 {
            let w = p.at(100.0 + f64::from(i)).1;
            assert!((w - prev).abs() < 0.3, "jump at {}", 100 + i);
            prev = w;
        }
        // The same widening after the junction (against the direction of travel) is no turn lane.
        let mut before = piece(0.0, 200.0, 0, 2, 12.0);
        before.junction_end = true;
        let mut wide = piece(200.0, 260.0, 0, 4, 12.0);
        wide.junction_start = true;
        let p = profile(&[before, wide, piece(260.0, 500.0, 0, 2, 12.0)]);
        assert_eq!(p.pieces.len(), 1, "flattened");
    }

    #[test]
    fn a_short_wide_piece_between_normal_ones_is_flattened() {
        // Tadeusza Kościuszki: 3 lanes, then 45 m with 5 lanes, then 3 lanes again (one-way, G).
        let p =
            profile(&[piece(0.0, 200.0, 0, 3, 12.0), piece(200.0, 245.0, 0, 5, 12.0), piece(245.0, 400.0, 0, 3, 12.0)]);
        assert!(p.tapers.is_empty(), "{:?}", p.tapers);
        for s in [0.0, 100.0, 220.0, 300.0, 400.0] {
            assert_eq!(p.at(s), (0.0, 10.5));
        }
    }

    #[test]
    fn a_long_wide_piece_keeps_its_lanes_with_full_tapers() {
        let p =
            profile(&[piece(0.0, 200.0, 1, 1, 12.0), piece(200.0, 500.0, 2, 2, 12.0), piece(500.0, 700.0, 1, 1, 12.0)]);
        assert_eq!(p.tapers.len(), 2);
        // 7 m of width change × 12 = 84 m, centred on each change.
        assert!((p.tapers[0].length - 84.0).abs() < 1e-9 && (p.tapers[0].s0 - 158.0).abs() < 1e-9);
        assert_eq!(p.at(350.0), (7.0, 7.0));
        assert_eq!(p.at(100.0), (3.5, 3.5));
        // Gradual: the width never changes by more than 1.5 × the average slope.
        let mut prev = p.at(150.0).0 + p.at(150.0).1;
        for i in 1..=100 {
            let s = 150.0 + f64::from(i);
            let w = p.at(s).0 + p.at(s).1;
            assert!((w - prev).abs() <= 1.5 * 7.0 / 84.0 + 1e-9, "jump at {s}");
            prev = w;
        }
    }

    #[test]
    fn a_taper_near_the_end_of_a_road_moves_into_the_longer_side() {
        // 300 m with 1 + 1 lanes, then the last 20 m with 2 + 1 (a turn lane before a junction).
        let p = profile(&[piece(0.0, 300.0, 1, 1, 12.0), piece(300.0, 320.0, 2, 1, 12.0)]);
        let t = p.tapers[0];
        assert!((t.length - 42.0).abs() < 1e-9, "full taper length");
        assert!((t.s0 + t.length - 320.0).abs() < 1e-9, "finished by the end of the road");
    }

    #[test]
    fn tiny_end_pieces_and_pinches_are_ignored() {
        let p = profile(&[
            piece(0.0, 4.0, 1, 1, 5.0),
            piece(4.0, 100.0, 2, 2, 5.0),
            piece(100.0, 115.0, 1, 1, 5.0),
            piece(115.0, 300.0, 2, 2, 5.0),
        ]);
        assert!(p.tapers.is_empty(), "{:?}", p.tapers);
        assert_eq!(p.at(0.0), (7.0, 7.0));
    }
}
