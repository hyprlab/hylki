//! Things that stand in many places: each kind is built once, and a table
//! on the card says where all of them are.

use super::kept::keeps;
use super::super::gl::{Gl, Kept, Mesh, Table, Uniforms};
use super::shape::{cross, unit, Shape, PARTS};

/// How many places a row of their table holds. Every place takes two of
/// them: where it is and how it is turned, then its size, its hue or time,
/// and how much it gives way.
pub(super) const ROW: usize = 1024;

pub(super) type Place = [[f32; 4]; 2];

/// Where the shaders put the thing at a place: three rows, each a turn and a
/// place.
pub(super) fn stands([at, how]: &Place) -> [f32; 12] {
    let half = |v: f32| v * 2.0 - 1.0;
    let (x, y) = (half(how[2].floor() / 1000.0), half(how[2].fract()));
    let up = [x, y, (1.0 - x * x - y * y).max(0.0).sqrt()];
    let side = unit([up[2], 0.0, -up[0]]);
    let other = cross(up, side);
    let (s, c) = at[3].sin_cos();
    std::array::from_fn(|n| {
        let (row, column) = (n / 4, n % 4);
        match column {
            0 => (side[row] * c + other[row] * s) * how[0],
            1 => (other[row] * c - side[row] * s) * how[0],
            2 => up[row] * how[0],
            _ => at[row],
        }
    })
}

/// Where things stand, and which of the places are which kind's.
#[derive(Default)]
pub(super) struct Places {
    pub(super) all: Vec<Place>,
    /// The first of a kind, and how many.
    pub(super) runs: Vec<(i32, i32)>,
}
keeps!(Places { all, runs });

impl Places {
    pub(super) fn add(&mut self, run: impl IntoIterator<Item = Place>) {
        let first = self.all.len();
        self.all.extend(run);
        self.runs.push((first as i32, (self.all.len() - first) as i32));
    }

    /// The table's numbers.
    pub(super) fn values(&self) -> Vec<f32> {
        let rows = self.all.len().div_ceil(ROW).max(1);
        let mut values = vec![0.0; ROW * rows * 2 * 4];
        for (n, place) in self.all.iter().enumerate() {
            for (half, four) in place.iter().enumerate() {
                let at = ((n / ROW * 2 + half) * ROW + n % ROW) * 4;
                values[at..at + 4].copy_from_slice(four);
            }
        }
        values
    }

    pub(super) fn table(&self, gl: &Gl) -> Result<Table, String> {
        let values = self.values();
        gl.table(ROW as i32, (values.len() / ROW / 4) as i32, &values, Kept::Fours)
    }
}

/// How much there is to be of a kind of which there are so many, where all
/// has `part`. Of kinds there are few of none are left out unless there is no
/// card at all.
pub(super) fn share(count: usize, part: f32, software: bool) -> f32 {
    match count {
        41.. => part,
        5.. if software => 0.15,
        _ => 1.0,
    }
}

/// Kinds of things and their places, off the card.
#[derive(Default)]
pub(super) struct Crowd {
    pub(super) kinds: Vec<Shape>,
    pub(super) places: Places,
}
keeps!(Crowd { kinds, places });

impl Crowd {
    pub(super) fn add(&mut self, kind: Shape, run: impl IntoIterator<Item = Place>) {
        self.kinds.push(kind);
        self.places.add(run);
    }
}

/// The same on it.
pub(super) struct Stand {
    meshes: Vec<Mesh>,
    table: Table,
    runs: Vec<(i32, i32)>,
}

impl Stand {
    pub(super) fn new(gl: &Gl, crowd: &Crowd) -> Result<Self, String> {
        let meshes = crowd.kinds.iter().map(|s| gl.large_mesh(&s.points, &s.order, &PARTS)).collect::<Result<_, _>>()?;
        Ok(Self { meshes, table: crowd.places.table(gl)?, runs: crowd.places.runs.clone() })
    }

    /// Hand the places to a program, in unit `at`. Also before it draws
    /// something else: a table no unit was named for is looked for in the
    /// first, and the card will not have that.
    pub(super) fn show(&self, u: &Uniforms, at: u32) {
        u.table("uPlaces", at, self.table);
    }

    /// Draw them all with the program `u` is of, once it has their places.
    /// Of kinds there are many of, only `part`.
    pub(super) fn draw(&self, gl: &Gl, u: &Uniforms, part: f32) {
        self.draw_some(gl, u, part, |_| true);
    }

    /// The same for those kinds that are `wanted`, by their number.
    pub(super) fn draw_some(&self, gl: &Gl, u: &Uniforms, part: f32, wanted: impl Fn(usize) -> bool) {
        for (_, (mesh, (first, count))) in self.meshes.iter().zip(&self.runs).enumerate().filter(|(n, _)| wanted(*n)) {
            u.i("uFirst", *first);
            let part = share(*count as usize, part, gl.software);
            gl.draw_many(mesh, (*count as f32 * part).ceil() as i32);
        }
    }

    pub(super) fn close(self, gl: &Gl) {
        gl.drop_table(self.table);
        for mesh in self.meshes {
            gl.drop_mesh(mesh);
        }
    }
}
