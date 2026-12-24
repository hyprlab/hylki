//! The eye a scene is seen with: where it stands, which way it looks and
//! how much it takes in.

use super::super::gl::Uniforms;
use super::shape::{cross, dot, times, unit, V3};

const NEAR: f32 = 0.4;
const FAR: f32 = 14_000.0;

#[derive(Clone, Copy, Debug)]
pub(super) struct Eye {
    pub(super) at: V3,
    pub(super) ahead: V3,
    pub(super) right: V3,
    pub(super) up: V3,
    /// Half of what it takes in at a distance of 1, across and up.
    pub(super) half: (f32, f32),
}

impl Eye {
    /// `yaw` to the right and `pitch` up, in radians; `room` is how much
    /// wider the picture is than high.
    pub(super) fn new(at: V3, yaw: f32, pitch: f32, opening: f32, room: f32) -> Self {
        let ahead = [yaw.sin() * pitch.cos(), yaw.cos() * pitch.cos(), pitch.sin()];
        let right = [yaw.cos(), -yaw.sin(), 0.0];
        let up = cross(right, ahead);
        let high = (opening / 2.0).tan();
        Self { at, ahead, right, up, half: (high * room, high) }
    }

    /// From the world to the picture; `mirrored`, the world stands on its
    /// head in the plane z = 0.
    pub(super) fn matrix(&self, mirrored: bool) -> [f32; 16] {
        let row = |v: V3, by: f32| {
            let v = times(v, by);
            [v[0], v[1], v[2], -dot(v, self.at)]
        };
        let (x, y, w) = (row(self.right, 1.0 / self.half.0), row(self.up, 1.0 / self.half.1), row(self.ahead, 1.0));
        let deep = (FAR + NEAR) / (FAR - NEAR);
        let mut z = w.map(|c| c * deep);
        z[3] -= 2.0 * FAR * NEAR / (FAR - NEAR);
        let mut m = [0.0; 16];
        for c in 0..4 {
            let sign = if mirrored && c == 2 { -1.0 } else { 1.0 };
            for (r, line) in [x, y, z, w].iter().enumerate() {
                m[c * 4 + r] = line[c] * sign;
            }
        }
        m
    }

    /// Tell a program all this.
    pub(super) fn show(&self, u: &Uniforms, mirrored: bool) {
        u.matrix("uSee", &self.matrix(mirrored))
            .v3("uEye", self.at)
            .v3("uAhead", self.ahead)
            .v3("uRight", times(self.right, self.half.0))
            .v3("uUp", times(self.up, self.half.1));
    }

    /// The squares, `side` meters each, of which some may be seen between
    /// two distances, the nearest first.
    pub(super) fn squares(&self, side: f32, near: f32, far: f32, most: usize) -> Vec<[f32; 2]> {
        let flat = unit([self.ahead[0], self.ahead[1], 0.0]);
        let edge = [self.right[0], self.right[1]];
        let wide = self.half.0 * 1.06;
        let past = side * 0.75;
        let mut found = Vec::new();
        let reach = (far * (1.0 + wide * wide).sqrt() / side).ceil() as i32;
        let home = [self.at[0], self.at[1]].map(|c| (c / side).floor() as i32);
        for j in home[1] - 1..=home[1] + reach {
            for i in home[0] - reach..=home[0] + reach {
                let off = [(i as f32 + 0.5) * side - self.at[0], (j as f32 + 0.5) * side - self.at[1]];
                let deep = off[0] * flat[0] + off[1] * flat[1];
                let aside = (off[0] * edge[0] + off[1] * edge[1]).abs();
                let way = off[0].hypot(off[1]);
                if deep > -past && aside < deep.max(0.0) * wide + past * 1.3 && way > near - past && way < far + past {
                    found.push((way, [i as f32, j as f32]));
                }
            }
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found.truncate(most);
        found.into_iter().map(|(_, square)| square).collect()
    }

    /// Which way a point of the picture lies, -1 to 1 across and up.
    #[cfg(test)]
    fn toward(&self, x: f32, y: f32) -> V3 {
        use super::shape::add;
        let v = add(self.ahead, add(times(self.right, x * self.half.0), times(self.up, y * self.half.1)));
        unit(v)
    }
}

#[cfg(test)]
mod tests {
    use super::super::shape::add;
    use super::*;

    fn seen(m: &[f32; 16], p: V3) -> [f32; 4] {
        std::array::from_fn(|r| m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r])
    }

    #[test]
    fn what_it_looks_at_is_where_the_matrix_puts_it() {
        let eye = Eye::new([3.0, -2.0, 1.7], 0.1, 0.12, 0.65, 1.6);
        let m = eye.matrix(false);
        for (x, y) in [(0.0, 0.0), (0.7, -0.4), (-1.0, 1.0)] {
            let c = seen(&m, add(eye.at, times(eye.toward(x, y), 40.0)));
            assert!((c[0] / c[3] - x).abs() < 1e-3 && (c[1] / c[3] - y).abs() < 1e-3);
            assert!(c[2].abs() < c[3]);
        }
        // On its head: a point as far under the water is where it was above.
        let p = [4.0, 30.0, 2.5];
        assert_eq!(seen(&m, p), seen(&eye.matrix(true), [p[0], p[1], -p[2]]));
    }

    #[test]
    fn the_squares_cover_what_is_seen() {
        for room in [0.5, 1.6, 3.5] {
            let eye = Eye::new([5.3, 2.1, 1.7], -0.05, 0.1, 0.65, room);
            let squares = eye.squares(4.0, 6.0, 40.0, usize::MAX);
            for (x, way) in [(-1.0, 8.0), (0.0, 20.0), (1.0, 39.0), (0.9, 7.0)] {
                let to = eye.toward(x, 0.0);
                let long = to[0].hypot(to[1]);
                let at = [0, 1].map(|c| ((eye.at[c] + to[c] / long * way) / 4.0).floor());
                assert!(squares.contains(&at), "{room} {x} {way}");
            }
        }
    }
}
