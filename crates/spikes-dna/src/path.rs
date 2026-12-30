//! The shortest way from one place to another inside a tube: how a connection runs, and so how long it is.
//!
//! Between two neighboring points of its center line, a tube is the hull of the balls around them, which is convex. So a path
//! that comes through the balls one after another, going straight from each to the next, stays inside. The shortest such path is a
//! string pulled tight through them: straight where it can be, along the inner wall where the tube bends.
//!
//! Most connections are straight, which is quick to find out. For the others, balls that a straight line would miss are added
//! one at a time, each with a corner of the path in it, and the corners move until the path is no longer getting shorter. (As
//! in `shape`, only with arithmetic that is the same to the last bit everywhere.)

use crate::shape::{Shape, TOLERANCE_UM, Tube, distance, outside_piece};

type Point = [f64; 3];

/// A path's corners keep this part of the radius from the center line, so what is straight between two of them can
/// bulge a little toward the wall: a path along a curved wall needs only so many corners.
const CORNERS_AT: f64 = 0.99;
/// The corners are moved until that shortens a path by no more than this part of it.
const TIGHT: f64 = 1e-7;
/// Corners that turn out not to be needed are dropped, but only in this many rounds: one could be dropped and added again for
/// ever. After that there can only be more of them, up to one for each ball.
const DROPPING: usize = 6;
/// How often all corners are moved in a round, at most.
const MOVES: usize = 200;

/// Where a place is along a shape, for finding ways from there: found once for each neuron.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Whereabouts {
    /// The pieces of the tube that it is in: the one it is deepest in, and those next to it.
    first: u32,
    last: u32,
}

/// A corner of a path: the ball it is in, and where.
type Corner = (usize, Point);

impl Shape {
    /// Where `p` is along the shape.
    pub fn whereabouts(&self, p: Point) -> Whereabouts {
        match self {
            Self::Tube(tube) => tube.whereabouts(p),
        }
    }

    /// The length of the shortest path inside the shape, µm, between two places in it. It is the same both ways.
    pub fn length_um(&self, a: (Point, Whereabouts), b: (Point, Whereabouts)) -> f64 {
        let Self::Tube(tube) = self;
        let corners = tube.corners(a, b);
        if corners.is_empty() {
            return distance(a.0, b.0);
        }
        // (From the end that comes first along the tube, so rounding is the same both ways as well.)
        let (a, b) = if a.1.first <= b.1.first { (a, b) } else { (b, a) };
        length(a.0, &corners, b.0)
    }

    /// The shortest path inside the shape between two places in it, from `a` to `b`: both, and its corners in between.
    pub fn path(&self, a: Point, b: Point) -> Vec<Point> {
        let Self::Tube(tube) = self;
        let places = (tube.whereabouts(a), tube.whereabouts(b));
        let mut corners = tube.corners((a, places.0), (b, places.1));
        if places.0.first > places.1.first {
            corners.reverse();
        }
        let corners = corners.into_iter().map(|(_, p)| p);
        std::iter::once(a).chain(corners).chain(std::iter::once(b)).collect()
    }
}

impl Tube {
    fn whereabouts(&self, p: Point) -> Whereabouts {
        let line = self.line();
        let outside = |i: usize| outside_piece(p, line[i], line[i + 1]);
        let pieces = line.len().saturating_sub(1);
        let mut deepest = (0, f64::INFINITY);
        for i in 0..pieces {
            let d = outside(i);
            if d < deepest.1 {
                deepest = (i, d);
            }
        }
        let inside = |i: &usize| outside(*i) <= TOLERANCE_UM;
        let first = (0..deepest.0).rev().take_while(inside).last().unwrap_or(deepest.0);
        let last = (deepest.0 + 1..pieces).take_while(inside).last().unwrap_or(deepest.0);
        Whereabouts {
            first: first as u32,
            last: last as u32,
        }
    }

    /// The corners of the shortest path, in the order of the tube (whichever end is first). None: it is straight.
    fn corners(&self, a: (Point, Whereabouts), b: (Point, Whereabouts)) -> Vec<Corner> {
        let ((a, at_a), (b, at_b)) = if a.1.first <= b.1.first { (a, b) } else { (b, a) };
        if at_b.first <= at_a.last {
            return Vec::new(); // both in one piece
        }
        // The balls to come through.
        let (from, to) = (at_a.last as usize + 1, at_b.first as usize + 1);
        let Some(first) = self.missed(a, b, from, to) else {
            return Vec::new();
        };
        let mut corners = vec![first];
        for round in 0.. {
            self.tighten(a, &mut corners, b);
            if round < DROPPING {
                self.drop_unneeded(a, &mut corners, b, from, to);
            }
            // Whatever the path misses now.
            let mut more = Vec::with_capacity(2 * corners.len() + 1);
            let mut before = (from - 1, a);
            for corner in corners.iter().copied().chain(std::iter::once((to, b))) {
                more.extend(self.missed(before.1, corner.1, before.0 + 1, corner.0));
                if corner.0 < to {
                    more.push(corner);
                }
                before = corner;
            }
            if more.len() == corners.len() {
                break;
            }
            corners = more;
        }
        corners
    }

    /// Of the balls `from..to`, the one that the straight line from `a` to `b` misses by most, if it doesn't come through all
    /// of them in order; and a corner in it, close to the line.
    fn missed(&self, a: Point, b: Point, from: usize, to: usize) -> Option<Corner> {
        let way: Point = std::array::from_fn(|d| b[d] - a[d]);
        let square = dot(way, way);
        let mut most = (0.0, None);
        // How far along the line it is by now (0 to 1).
        let mut along = 0.0f64;
        for (i, &(center, r)) in self.line().iter().enumerate().take(to).skip(from) {
            let r = r + TOLERANCE_UM;
            let to_center: Point = std::array::from_fn(|d| center[d] - a[d]);
            // The nearest place to the center, and how far to either side of it the line is in the ball.
            let nearest = if square > 0.0 {
                dot(way, to_center) / square
            } else {
                0.0
            };
            let off: Point = std::array::from_fn(|d| to_center[d] - way[d] * nearest);
            let left = r * r - dot(off, off);
            let half = if left > 0.0 && square > 0.0 {
                (left / square).sqrt()
            } else {
                0.0
            };
            // (A line misses the ball too if it ends before it, or was past it when it came through the one before.)
            let misses = left < 0.0 || along > nearest + half || nearest - half > 1.0;
            along = along.max(nearest - half).min(1.0);
            if misses {
                let p: Point = std::array::from_fn(|d| a[d] + way[d] * along);
                let by = distance(p, center) - r;
                if by > most.0 {
                    most = (by, Some((i, into(p, center, r * CORNERS_AT))));
                }
            }
        }
        most.1
    }

    /// Moves the corners, each within its ball, until the path is as short as it gets.
    fn tighten(&self, a: Point, corners: &mut [Corner], b: Point) {
        let mut before = length(a, corners, b);
        for _ in 0..MOVES {
            let mut last = a;
            for i in 0..corners.len() {
                let (ball, mut p) = corners[i];
                let (center, r) = self.line()[ball];
                let next = corners.get(i + 1).map_or(b, |c| c.1);
                // Of the points in the ball, the one from which it is shortest to both: found by steps, each to the nearest one to
                // both, by how far they were before. (No step makes the path longer.)
                for _ in 0..4 {
                    let (u, v) = (distance(p, last), distance(p, next));
                    if u + v <= 0.0 {
                        break;
                    }
                    p = into(
                        std::array::from_fn(|d| (last[d] * v + next[d] * u) / (u + v)),
                        center,
                        r * CORNERS_AT,
                    );
                }
                corners[i].1 = p;
                last = p;
            }
            let now = length(a, corners, b);
            if before - now <= TIGHT * before {
                break;
            }
            before = now;
        }
    }

    /// Drops the corners without which the path comes through all the balls `from..to` too.
    fn drop_unneeded(&self, a: Point, corners: &mut Vec<Corner>, b: Point, from: usize, to: usize) {
        let mut last = (from, a);
        let mut kept = 0;
        for i in 0..corners.len() {
            let (ball, p) = corners[i];
            let next = corners.get(i + 1).copied().unwrap_or((to, b));
            if self.missed(last.1, next.1, last.0, next.0).is_some() {
                corners[kept] = (ball, p);
                kept += 1;
                last = (ball + 1, p);
            }
        }
        corners.truncate(kept);
    }
}

/// The nearest point of the ball to `p`.
fn into(p: Point, center: Point, r: f64) -> Point {
    let far = distance(p, center);
    if far <= r {
        return p;
    }
    std::array::from_fn(|d| center[d] + (p[d] - center[d]) * (r / far))
}

fn length(a: Point, corners: &[Corner], b: Point) -> f64 {
    let mut last = a;
    let mut sum = 0.0;
    for &(_, p) in corners {
        sum += distance(last, p);
        last = p;
    }
    sum + distance(last, b)
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::{RngExt, SeedableRng};
    use rand_xoshiro::Xoshiro256PlusPlus;

    fn between(shape: &Shape, a: Point, b: Point) -> f64 {
        shape.length_um((a, shape.whereabouts(a)), (b, shape.whereabouts(b)))
    }

    fn random_tube(rng: &mut Xoshiro256PlusPlus) -> Tube {
        let mut at = [0.0; 3];
        let points: Vec<Point> = (0..rng.random_range(2..9))
            .map(|_| {
                at = std::array::from_fn(|d| at[d] + rng.random_range(-100.0..100.0) + if d == 0 { 60.0 } else { 0.0 });
                at
            })
            .collect();
        let radii: Vec<f64> = points.iter().map(|_| rng.random_range(5.0..40.0)).collect();
        Tube::through(&points, &radii)
    }

    fn inside(tube: &Tube, rng: &mut Xoshiro256PlusPlus) -> Point {
        let (center, r) = tube.line()[rng.random_range(0..tube.line().len())];
        into(std::array::from_fn(|d| center[d] + rng.random_range(-r..r)), center, r)
    }

    /// The same by another way: a corner in every ball, all moved in turn, many times.
    fn slowly(tube: &Tube, a: Point, b: Point) -> f64 {
        let (at_a, at_b) = (tube.whereabouts(a), tube.whereabouts(b));
        let ((a, at_a), (b, at_b)) = if at_a.first <= at_b.first {
            ((a, at_a), (b, at_b))
        } else {
            ((b, at_b), (a, at_a))
        };
        if at_b.first <= at_a.last {
            return distance(a, b);
        }
        let balls = &tube.line()[at_a.last as usize + 1..=at_b.first as usize];
        let mut path: Vec<Point> = vec![a];
        path.extend(balls.iter().map(|&(c, _)| c));
        path.push(b);
        // (Lengths rounded off at first, by less and less: corners that come together would otherwise stay there.)
        for round in 0..24 {
            let soft = 20.0 * 0.5f64.powi(round);
            for _ in 0..1_000 {
                for (i, &(center, r)) in balls.iter().enumerate() {
                    let (last, next) = (path[i], path[i + 2]);
                    let far = |p| (distance(path[i + 1], p).powi(2) + soft * soft).sqrt();
                    let (u, v) = (far(last), far(next));
                    path[i + 1] = into(
                        std::array::from_fn(|d| (last[d] * v + next[d] * u) / (u + v)),
                        center,
                        r,
                    );
                }
            }
        }
        path.windows(2).map(|w| distance(w[0], w[1])).sum()
    }

    #[test]
    fn it_is_straight_in_a_straight_tube() {
        let shape = Shape::Tube(Tube::through(
            &[[0.0; 3], [50.0, 0.0, 0.0], [300.0, 0.0, 0.0]],
            &[10.0; 3],
        ));
        for (a, b) in [
            ([0.0, 0.0, 0.0], [300.0, 0.0, 0.0]),
            ([-9.0, 0.0, 0.0], [305.0, 5.0, 0.0]),
            // Along the wall, and across to the other side.
            ([0.0, 10.0, 0.0], [300.0, 10.0, 0.0]),
            ([5.0, 6.0, 8.0], [280.0, -6.0, -8.0]),
        ] {
            assert_eq!(between(&shape, a, b), distance(a, b));
            assert_eq!(shape.path(a, b), [a, b]);
        }
    }

    #[test]
    fn around_a_bend_it_follows_the_inner_wall() {
        // Three quarters of a circle of radius 100, in a tube of radius 20: straight to the circle of radius 80, along it, and
        // straight on.
        let on = |degrees: f64| {
            [
                100.0 * degrees.to_radians().cos(),
                100.0 * degrees.to_radians().sin(),
                0.0,
            ]
        };
        let points: Vec<Point> = (0..=27).map(|i| on(f64::from(i) * 10.0)).collect();
        let shape = Shape::Tube(Tube::through(&points, &[20.0; 28]));
        for degrees in [90.0f64, 180.0, 270.0] {
            let exact = 2.0 * 60.0 + 80.0 * (degrees.to_radians() - 2.0 * 0.8f64.acos());
            let found = between(&shape, on(0.0), on(degrees));
            assert!((found / exact - 1.0).abs() < 0.004, "{degrees}°: {found}, not {exact}");
        }
        // Not far round, it is straight.
        assert_eq!(between(&shape, on(0.0), on(60.0)), distance(on(0.0), on(60.0)));
    }

    #[test]
    fn it_stays_inside_a_tube_from_formulas() {
        // Pointed at both ends, waving once, and pinched in the middle.
        let place = |i: u32| {
            let s = f64::from(i) / 4096.0;
            let wave = 120.0 * (2.0 * std::f64::consts::PI * s).sin();
            let r = 40.0 * (std::f64::consts::PI * s).sin().max(0.0).powf(0.3) * (0.1 + 2.0 * (s - 0.5).abs()).min(1.0);
            ([600.0 * s, wave, 0.0], r)
        };
        let places: Vec<_> = (0..=4096).map(place).collect();
        let tube = Tube::along(&places);
        let shape = Shape::Tube(tube.clone());
        let mut rng = Xoshiro256PlusPlus::seed_from_u64(2);
        for _ in 0..2_000 {
            let mut end = || {
                let (center, r) = places[rng.random_range(1..4096)];
                into(
                    std::array::from_fn(|d| center[d] + rng.random_range(-r..r)),
                    center,
                    0.99 * r,
                )
            };
            let (a, b) = (end(), end());
            for w in shape.path(a, b).windows(2) {
                for k in 0..=20 {
                    let p = std::array::from_fn(|d| w[0][d] + (w[1][d] - w[0][d]) * f64::from(k) / 20.0);
                    assert!(shape.outside_um(p) < 0.05, "{p:?} is {} outside", shape.outside_um(p));
                }
            }
        }
        // From one tip to the other.
        let whole = between(&shape, places[0].0, places[4096].0);
        assert!((620.0..780.0).contains(&whole), "{whole}");
    }

    #[test]
    fn it_is_inside_and_as_short_as_any() {
        let mut rng = Xoshiro256PlusPlus::seed_from_u64(1);
        let mut bent = 0;
        for i in 0..60 {
            let tube = random_tube(&mut rng);
            let shape = Shape::Tube(tube.clone());
            for _ in 0..200 {
                let (a, b) = (inside(&tube, &mut rng), inside(&tube, &mut rng));
                let path = shape.path(a, b);
                for w in path.windows(2) {
                    for k in 0..=20 {
                        let p = std::array::from_fn(|d| w[0][d] + (w[1][d] - w[0][d]) * f64::from(k) / 20.0);
                        assert!(
                            shape.outside_um(p) < 1e-5,
                            "tube {i}: {p:?} is {} outside",
                            shape.outside_um(p)
                        );
                    }
                }
                let (there, back) = (between(&shape, a, b), between(&shape, b, a));
                assert_eq!(there.to_bits(), back.to_bits());
                let sum: f64 = path.windows(2).map(|w| distance(w[0], w[1])).sum();
                assert!((sum - there).abs() < 1e-9 && there >= distance(a, b));
            }
            let (a, b) = (inside(&tube, &mut rng), inside(&tube, &mut rng));
            let (quick, slow) = (between(&shape, a, b), slowly(&tube, a, b));
            bent += u32::from(quick > distance(a, b));
            assert!(
                (-0.001..0.01).contains(&(quick / slow - 1.0)),
                "tube {i}: {quick}, not {slow}"
            );
        }
        assert!(bent > 15, "{bent}");
    }
}
