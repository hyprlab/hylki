//! Things that stand in many places, as an eye that stands still sees them:
//! each of as many points as it is large in the picture, and none where the
//! picture does not reach.

use std::sync::Arc;

use super::kept::keeps;
use super::super::gl::{Gl, Mesh, Table, Uniforms};
use super::eye::Eye;
use super::shape::{dot, sub, Shape, PARTS, POINT, V3};
use super::stand::{share, Crowd, Place, Places, ROW};
use super::thin::thinned;

/// How far off a thing's outline may be, in points of a picture of so many
/// lines.
const MAY: f32 = 0.8;
const LINES: f32 = 1080.0;
/// The finest a thing is thinned, in meters. Each step on takes twice that.
const FINEST: f32 = 0.0004;

/// How many faces of a large thing are thinned in one go.
const PIECE: usize = 24_000;

/// Where it is all seen from, and how large a point of the picture is at a
/// distance of 1.
#[derive(Clone, Copy)]
pub(super) struct From {
    at: V3,
    point: f32,
}

impl From {
    pub(super) fn new(eye: &Eye) -> Self {
        Self { at: eye.at, point: 2.0 * eye.half.1 / LINES }
    }

    /// How far off something may be that is so far away.
    pub(super) fn off(&self, away: f32) -> f32 {
        MAY * self.point * away
    }

    /// And at a place.
    fn may(&self, at: V3) -> f32 {
        let to = sub(at, self.at);
        self.off(dot(to, to).sqrt())
    }

    /// One large thing that is where it stands, thinned piece by piece. Where
    /// two pieces meet nothing goes, or there would be gaps.
    pub(super) fn ground(&self, shape: &Shape) -> Shape {
        let faces = shape.order.as_chunks::<3>().0;
        let pieces: Vec<&[[u32; 3]]> = faces.chunks(PIECE).collect();
        // Which piece has a point, or that several do.
        let mut whose = vec![0u32; shape.len()];
        for (n, piece) in pieces.iter().enumerate() {
            for i in piece.iter().flatten() {
                let whose = &mut whose[*i as usize];
                *whose = if *whose == 0 || *whose == n as u32 + 1 { n as u32 + 1 } else { u32::MAX };
            }
        }
        let thin = side_by_side(pieces.len(), |n| {
            let mut now = std::collections::HashMap::new();
            let (mut part, mut held) = (Shape::default(), Vec::new());
            for i in pieces[n].iter().flatten() {
                let new = *now.entry(*i).or_insert_with(|| {
                    part.points.extend_from_slice(&shape.points[*i as usize * POINT..][..POINT]);
                    held.push(whose[*i as usize] == u32::MAX);
                    held.len() as u32 - 1
                });
                part.order.push(new);
            }
            thinned(&part, |i, at| if held[i] { 0.0 } else { self.may(at) })
        });
        let mut all = Shape::default();
        for part in &thin {
            let first = all.len() as u32;
            all.order.extend(part.order.iter().map(|i| i + first));
            all.points.extend_from_slice(&part.points);
        }
        all
    }
}

/// One kind in one fineness, wherever it stands like that.
struct Run {
    /// Of how many places these are a part.
    of: usize,
    /// How much of all there are of the kind comes before this one, the
    /// place, its middle, and how far it reaches from there.
    places: Vec<(f32, Place, V3, f32)>,
}
keeps!(Run { of, places });

/// What stands there, off the card.
pub(super) struct Sorted {
    kinds: Vec<Shape>,
    runs: Arc<Vec<Run>>,
}
keeps!(Sorted { kinds, runs });

/// The middle of a shape and how far it reaches.
fn round(shape: &Shape) -> (V3, f32) {
    let points = shape.points.as_chunks::<POINT>().0;
    let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in points {
        for k in 0..3 {
            (low[k], high[k]) = (low[k].min(p[k]), high[k].max(p[k]));
        }
    }
    let middle: V3 = std::array::from_fn(|k| 0.5 * (low[k] + high[k]));
    let reach = points.iter().map(|p| sub([p[0], p[1], p[2]], middle)).map(|v| dot(v, v)).fold(0.0, f32::max).sqrt();
    (middle, reach)
}

/// Where a shader puts the thing at a place: three rows, each a turn and a
/// place.
pub(super) type Turned = fn(&Place) -> [f32; 12];

/// As one that only turns it does.
pub(super) fn upright([at, how]: &Place) -> [f32; 12] {
    let ((s, c), size) = (at[3].sin_cos(), how[0]);
    [c * size, -s * size, 0.0, at[0], s * size, c * size, 0.0, at[1], 0.0, 0.0, size, at[2]]
}

fn put(m: &[f32; 12], p: V3) -> V3 {
    std::array::from_fn(|r| m[r * 4] * p[0] + m[r * 4 + 1] * p[1] + m[r * 4 + 2] * p[2] + m[r * 4 + 3])
}

/// Whether something at `at` that reaches so far is not all beside the picture
/// or behind it.
fn in_sight(eye: &Eye, at: V3, reach: f32) -> bool {
    let to = sub(at, eye.at);
    let (ahead, aside) = (dot(to, eye.ahead), dot(to, eye.right).abs());
    // The wind may bend it a little farther in.
    let reach = 1.1 * reach + 0.05;
    ahead > -reach && aside - ahead * eye.half.0 < reach * (1.0 + eye.half.0 * eye.half.0).sqrt()
}

/// Every job on a thread of its own, as many at once as there are cores.
pub(super) fn side_by_side<T: Send>(count: usize, job: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let workers = std::thread::available_parallelism().map_or(2, usize::from).clamp(1, 12).min(count.max(1));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut all: Vec<(usize, T)> = std::thread::scope(|s| {
        let threads: Vec<_> = (0..workers)
            .map(|_| {
                s.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if n >= count {
                            break done;
                        }
                        done.push((n, job(n)));
                    }
                })
            })
            .collect();
        threads.into_iter().flat_map(|t| t.join().expect("the thinning")).collect()
    });
    all.sort_by_key(|(n, _)| *n);
    all.into_iter().map(|(_, t)| t).collect()
}

/// `crowd` for a picture from above or in a mirror, of which no more is seen
/// than `by` meters.
fn coarse(crowd: &Crowd, by: f32) -> Crowd {
    let kinds = side_by_side(crowd.kinds.len(), |n| {
        let (first, count) = crowd.places.runs[n];
        let largest = crowd.places.all[first as usize..(first + count) as usize].iter().map(|p| p[1][0]).fold(1e-3, f32::max);
        thinned(&crowd.kinds[n], |_, _| by / largest)
    });
    Crowd { kinds, places: Places { all: crowd.places.all.clone(), runs: crowd.places.runs.clone() } }
}

/// `crowd` for the eye, and as [`coarse`] has it.
pub(super) fn both(crowd: &Crowd, from: From, turned: Turned, by: f32) -> (Sorted, Crowd) {
    std::thread::scope(|s| {
        let rough = s.spawn(|| coarse(crowd, by));
        (Sorted::new(crowd, from, turned), rough.join().expect("the coarse ones"))
    })
}

impl Sorted {
    pub(super) fn new(crowd: &Crowd, from: From, turned: Turned) -> Self {
        // Which kind, how fine, and where.
        let mut jobs: Vec<(usize, i32, Run)> = Vec::new();
        for (n, (kind, (first, count))) in crowd.kinds.iter().zip(&crowd.places.runs).enumerate() {
            let (middle, reach) = round(kind);
            let of = *count as usize;
            let mut found: std::collections::BTreeMap<i32, Vec<(f32, Place, V3, f32)>> = Default::default();
            for (i, place) in crowd.places.all[*first as usize..(first + count) as usize].iter().enumerate() {
                let (at, wide) = (put(&turned(place), middle), reach * place[1][0]);
                let to = sub(at, from.at);
                let near = (dot(to, to).sqrt() - wide).max(0.0);
                let step = (from.off(near) / place[1][0].max(1e-3) / FINEST).max(1e-6).log2().floor() as i32;
                found.entry(step.max(-1)).or_default().push((i as f32 / of as f32, *place, at, wide));
            }
            jobs.extend(found.into_iter().map(|(step, places)| (n, step, Run { of, places })));
        }
        let kinds = side_by_side(jobs.len(), |n| {
            let (kind, step, _) = &jobs[n];
            // Right before the eye nothing can go.
            if *step < 0 { crowd.kinds[*kind].clone() } else { thinned(&crowd.kinds[*kind], |_, _| FINEST * 2.0_f32.powi(*step)) }
        });
        Self { kinds, runs: Arc::new(jobs.into_iter().map(|(_, _, run)| run).collect()) }
    }

    /// The faces there are to draw, all told.
    #[cfg(test)]
    pub(super) fn faces(&self) -> usize {
        self.kinds.iter().zip(self.runs.iter()).map(|(k, r)| k.order.len() / 3 * r.places.len()).sum()
    }
}

/// The same on the card.
pub(super) struct Sights {
    meshes: Vec<Mesh>,
    runs: Arc<Vec<Run>>,
    table: Table,
    rows: i32,
    /// The first of each run in the table, and how much of its kind comes
    /// before each one of it that the picture has.
    seen: Vec<(i32, Vec<f32>)>,
    /// How wide the picture is that is for.
    room: f32,
}

impl Sights {
    pub(super) fn new(gl: &Gl, sorted: &Sorted) -> Result<Self, String> {
        let meshes = sorted.kinds.iter().map(|s| gl.large_mesh(&s.points, &s.order, &PARTS)).collect::<Result<_, _>>()?;
        let mut all = Places::default();
        for run in sorted.runs.iter() {
            all.add(run.places.iter().map(|p| p.1));
        }
        let rows = all.values().len() as i32 / (ROW as i32 * 4);
        Ok(Self { meshes, runs: sorted.runs.clone(), table: all.table(gl)?, rows, seen: Vec::new(), room: 0.0 })
    }

    /// Leave out what is beside or behind the picture `eye` has. Above and
    /// below all is in it, or water would mirror too little.
    pub(super) fn look(&mut self, gl: &Gl, eye: &Eye) {
        if std::mem::replace(&mut self.room, eye.half.0) == eye.half.0 {
            return;
        }
        let mut all = Places::default();
        self.seen.clear();
        for run in self.runs.iter() {
            let some: Vec<_> = run.places.iter().filter(|(_, _, at, reach)| in_sight(eye, *at, *reach)).collect();
            self.seen.push((all.all.len() as i32, some.iter().map(|p| p.0).collect()));
            all.add(some.into_iter().map(|p| p.1));
        }
        let mut values = all.values();
        values.resize((self.rows * ROW as i32 * 4) as usize, 0.0);
        gl.change_table(self.table, ROW as i32, self.rows, &values);
    }

    /// Hand the places to a program, in unit `at`.
    pub(super) fn show(&self, u: &Uniforms, at: u32) {
        u.table("uPlaces", at, self.table);
    }

    /// Draw them with the program `u` is of, once it has their places: `part`
    /// of the kinds there are many of.
    pub(super) fn draw(&self, gl: &Gl, u: &Uniforms, part: f32) {
        for (mesh, (run, (first, seen))) in self.meshes.iter().zip(self.runs.iter().zip(&self.seen)) {
            let count = seen.partition_point(|before| *before < share(run.of, part, gl.software));
            if count > 0 {
                u.i("uFirst", *first);
                gl.draw_many(mesh, count as i32);
            }
        }
    }

    pub(super) fn close(self, gl: &Gl) {
        gl.drop_table(self.table);
        for mesh in self.meshes {
            gl.drop_mesh(mesh);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eye() -> Eye {
        Eye::new([0.0, 0.0, 1.0], 0.0, 0.0, 0.8, 16.0 / 9.0)
    }

    fn ball() -> Shape {
        let mut shape = Shape::default();
        shape.loft((40, 60), |t, a| {
            let (s, c) = (t * std::f32::consts::PI).sin_cos();
            [s * a.cos(), s * a.sin(), c]
        }, |_, _| [0.0; 4]);
        shape
    }

    fn standing(at: V3) -> Place {
        [[at[0], at[1], at[2], 0.0], [0.1, 0.0, 0.0, 0.0]]
    }

    #[test]
    fn what_is_farther_off_has_fewer_faces() {
        let from = From::new(&eye());
        let faces = [1.0, 5.0, 25.0, 125.0].map(|y| {
            let mut crowd = Crowd::default();
            crowd.add(ball(), [standing([0.0, y, 1.0])]);
            Sorted::new(&crowd, from, upright).faces()
        });
        assert!(faces.is_sorted_by(|a, b| a > b), "{faces:?}");
        assert!(faces[3] > 0 && faces[3] < faces[0] / 5, "{faces:?}");
    }

    #[test]
    fn every_one_still_stands_where_it_did_and_in_its_turn() {
        let mut crowd = Crowd::default();
        let places: Vec<Place> = (0..40).map(|n| standing([0.0, 1.0 + n as f32, 0.0])).collect();
        crowd.add(ball(), places.clone());
        let sorted = Sorted::new(&crowd, From::new(&eye()), upright);
        let mut all: Vec<_> = sorted.runs.iter().flat_map(|r| r.places.iter().map(|p| (p.0, p.1))).collect();
        assert!(sorted.runs.len() > 2 && sorted.runs.iter().all(|r| r.of == 40 && r.places.is_sorted_by(|a, b| a.0 < b.0)));
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(all.into_iter().map(|(_, p)| p).collect::<Vec<_>>(), places);
    }

    #[test]
    fn only_what_is_all_outside_the_picture_is_left_out() {
        let eye = eye();
        let edge = 10.0 * eye.half.0;
        assert!(in_sight(&eye, [0.0, 10.0, 1.0], 0.1) && in_sight(&eye, [edge + 0.5, 10.0, 1.0], 1.0));
        assert!(!in_sight(&eye, [edge + 3.0, 10.0, 1.0], 1.0) && !in_sight(&eye, [-edge - 3.0, 10.0, 1.0], 1.0));
        assert!(!in_sight(&eye, [0.0, -5.0, 1.0], 1.0) && in_sight(&eye, [0.0, -0.5, 1.0], 1.0));
        // Water may mirror what is above the picture.
        assert!(in_sight(&eye, [0.0, 10.0, 30.0], 0.1));
    }

    #[test]
    fn the_ground_has_no_gaps_where_its_pieces_meet() {
        let sheet = Shape::sheet(200, 200, |s, t| ([20.0 * s - 10.0, 5.0 + 20.0 * t, 0.0], [0.0, 0.0, 1.0], [0.0; 4]));
        assert!(sheet.order.len() / 3 > 2 * PIECE);
        let thin = From::new(&eye()).ground(&sheet);
        assert!(thin.order.len() < sheet.order.len() / 10, "{}", thin.order.len() / 3);
        let size: f32 = thin.order.as_chunks::<3>().0.iter().map(|f| {
            let [a, b, c] = f.map(|i| [0, 1].map(|k| thin.points[i as usize * POINT + k]));
            0.5 * ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]))
        }).sum();
        assert!((size.abs() - 400.0).abs() < 0.1, "{size}");
    }
}
