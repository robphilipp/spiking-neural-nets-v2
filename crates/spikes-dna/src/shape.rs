//! The shape a network has to fit in (`shape`): so far a tube around a center line.
//!
//! A tube is every point within its radius of its center line, so its ends are round. The line through the points of the
//! description is a smooth curve; here it is already cut into short straight pieces, once, when the description is
//! read. Whoever works with the shape then only adds, multiplies and takes square roots, which give the same result
//! to the last bit on every machine (sines and powers don't).

/// Straight pieces that the center line has between two of the description's points.
const PIECES: usize = 16;

/// How far outside a neuron may seem to be, µm, and still count as inside: positions on the wall are only as exact as the
/// arithmetic that placed them.
pub const TOLERANCE_UM: f64 = 1e-6;

/// What a network has to fit in.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Shape {
    /// A tube around a center line.
    Tube(Tube),
}

impl Shape {
    /// How far outside `p` is, µm: the distance to the shape's nearest point; 0 inside it.
    pub fn outside_um(&self, p: [f64; 3]) -> f64 {
        match self {
            Self::Tube(tube) => tube.outside_um(p),
        }
    }
}

/// A tube with round ends: the balls around every point of its center line.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Tube {
    /// The center line, in straight pieces from each point to the next, and the radius at each point (in between, it
    /// changes evenly), µm.
    line: Vec<([f64; 3], f64)>,
}

impl Tube {
    /// A tube around a smooth curve through `points` (at least one, no two neighbors the same), with these radii (as many,
    /// all positive).
    pub fn through(points: &[[f64; 3]], radii: &[f64]) -> Self {
        assert_eq!(points.len(), radii.len(), "a radius for each point");
        let mut line = Vec::with_capacity(points.len() * PIECES);
        for (i, (pair, r)) in points.windows(2).zip(radii.windows(2)).enumerate() {
            let [a, b] = [pair[0], pair[1]];
            // Beyond the ends, the line goes on as it was going.
            let before = if i > 0 { points[i - 1] } else { mirror(b, a) };
            let after = points.get(i + 2).copied().unwrap_or_else(|| mirror(a, b));
            for k in 0..PIECES {
                let t = k as f64 / PIECES as f64;
                line.push((curve(before, a, b, after, t), r[0] + (r[1] - r[0]) * t));
            }
        }
        line.extend(points.last().copied().zip(radii.last().copied()));
        Self { line }
    }

    /// The center line's points, and the radius at each.
    pub fn line(&self) -> &[([f64; 3], f64)] {
        &self.line
    }

    fn outside_um(&self, p: [f64; 3]) -> f64 {
        let Some(&(first, r)) = self.line.first() else {
            return 0.0;
        };
        let mut least = distance(p, first) - r;
        for pair in self.line.windows(2) {
            if least <= 0.0 {
                break;
            }
            least = least.min(outside_piece(p, pair[0], pair[1]));
        }
        least.max(0.0)
    }
}

/// How far `p` is from the balls around the points of one straight piece (negative inside): the least, over the piece,
/// of the distance to its point minus the radius there.
pub(crate) fn outside_piece(p: [f64; 3], (a, ra): ([f64; 3], f64), (b, rb): ([f64; 3], f64)) -> f64 {
    let ends = (distance(p, a) - ra).min(distance(p, b) - rb);
    let length = distance(a, b);
    let slope = (rb - ra) / length;
    if slope.is_nan() || slope.abs() >= 1.0 {
        return ends; // one end's ball holds all the others
    }
    // `p` is `along` the piece's line and `aside` from it. The nearest ball isn't the one abreast of `p` but, where the tube
    // widens, one a little further that way.
    let along = (0..3).map(|d| (p[d] - a[d]) * (b[d] - a[d])).sum::<f64>() / length;
    let from_a = distance(p, a);
    let aside = (from_a * from_a - along * along).max(0.0).sqrt();
    let at = along + aside * slope / (1.0 - slope * slope).sqrt();
    if at <= 0.0 || at >= length {
        return ends;
    }
    let (back, r) = (along - at, ra + slope * at);
    ends.min((back * back + aside * aside).sqrt() - r)
}

pub(crate) fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    let [x, y, z] = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (x * x + y * y + z * z).sqrt()
}

/// `a`'s mirror image on the other side of `b`.
fn mirror(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|d| 2.0 * b[d] - a[d])
}

/// A point of the centripetal Catmull–Rom curve from `b` (`t` = 0) to `c` (1), which passes through every point and, unlike
/// other such curves, never loops or overshoots between points that are unevenly far apart.
fn curve(a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3], t: f64) -> [f64; 3] {
    let knot = |p, q| distance(p, q).sqrt();
    let t1 = knot(a, b);
    let t2 = t1 + knot(b, c);
    let t3 = t2 + knot(c, d);
    let t = t1 + (t2 - t1) * t;
    let mix = |p: [f64; 3], q: [f64; 3], from: f64, to: f64| -> [f64; 3] {
        let s = (t - from) / (to - from);
        std::array::from_fn(|i| p[i] + (q[i] - p[i]) * s)
    };
    let (ab, bc, cd) = (mix(a, b, 0.0, t1), mix(b, c, t1, t2), mix(c, d, t2, t3));
    let (abc, bcd) = (mix(ab, bc, 0.0, t2), mix(bc, cd, t1, t3));
    mix(abc, bcd, t1, t2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn a_straight_tube_is_a_cylinder_with_round_ends() {
        let tube = Tube::through(&[[0.0; 3], [100.0, 0.0, 0.0]], &[10.0, 10.0]);
        assert_eq!(tube.outside_um([50.0, 9.0, 0.0]), 0.0);
        assert!(near(tube.outside_um([37.0, 0.0, 14.0]), 4.0));
        assert_eq!(tube.outside_um([-9.0, 0.0, 0.0]), 0.0);
        assert!(near(tube.outside_um([-13.0, 0.0, 0.0]), 3.0));
        assert!(near(tube.outside_um([106.0, 8.0, 0.0]), 0.0));
        assert!(near(tube.outside_um([109.0, 12.0, 0.0]), 5.0));
    }

    #[test]
    fn the_line_is_smooth_and_goes_through_its_points() {
        // Points of a circle of radius 100: between them, the curve stays close to it.
        let points: Vec<[f64; 3]> = (0..9)
            .map(|i| f64::from(i) * 0.3)
            .map(|a| [100.0 * a.cos(), 100.0 * a.sin(), 5.0])
            .collect();
        let tube = Tube::through(&points, &[10.0; 9]);
        for p in &points {
            assert!(tube.line().iter().any(|(q, _)| distance(*p, *q) < 1e-9));
        }
        for (q, r) in tube.line() {
            assert!(
                (q[0].hypot(q[1]) - 100.0).abs() < 1.5 && near(q[2], 5.0) && *r == 10.0,
                "{q:?}"
            );
        }
        assert!(tube.outside_um([0.0, 0.0, 5.0]) > 88.0);
    }

    #[test]
    fn a_widening_tube_is_the_balls_along_its_line() {
        let tube = Tube::through(&[[0.0; 3], [30.0, 40.0, 0.0], [90.0, 40.0, 20.0]], &[5.0, 25.0, 10.0]);
        // The same by brute force: the balls around many points of the line.
        let balls: Vec<([f64; 3], f64)> = (tube.line().windows(2))
            .flat_map(|w| {
                (0..=200).map(|k| f64::from(k) / 200.0).map(|t| {
                    let at = std::array::from_fn(|d| w[0].0[d] + (w[1].0[d] - w[0].0[d]) * t);
                    (at, w[0].1 + (w[1].1 - w[0].1) * t)
                })
            })
            .collect();
        for i in 0..12 {
            for j in 0..12 {
                let p = [
                    f64::from(i) * 12.0 - 30.0,
                    f64::from(j) * 12.0 - 40.0,
                    f64::from(i - j) * 3.0,
                ];
                let brute = balls.iter().map(|(c, r)| distance(p, *c) - r).fold(f64::MAX, f64::min);
                let exact = tube.outside_um(p);
                assert!((exact - brute.max(0.0)).abs() < 1e-3, "{p:?}: {exact} or {brute}");
            }
        }
    }

    #[test]
    fn one_point_is_a_ball() {
        let ball = Tube::through(&[[1.0, 2.0, 3.0]], &[10.0]);
        assert_eq!(ball.outside_um([1.0, 2.0, 12.0]), 0.0);
        assert!(near(ball.outside_um([1.0, 2.0, 15.0]), 2.0));
    }
}
