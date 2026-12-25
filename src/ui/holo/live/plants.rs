//! What much that grows is made of.

use std::f32::consts::TAU;

use super::shape::{add, times, Shape, V3};

/// A ball at `at`, pushed out at each place by `swell`.
pub(super) fn ball(shape: &mut Shape, at: V3, r: f32, (around, up): (usize, usize), swell: impl Fn(V3, f32) -> f32, tint: impl Fn(f32) -> [f32; 4]) {
    let (first, from) = (shape.len(), shape.order.len());
    for j in 0..=up {
        let t = j as f32 / up as f32;
        let (ring, z) = (std::f32::consts::PI * t).sin_cos();
        for i in 0..around {
            let (s, c) = (TAU * i as f32 / around as f32).sin_cos();
            let out = [ring * c, ring * s, -z];
            shape.point(add(at, times(out, r * swell(out, t))), out, tint(t));
        }
    }
    let n = around as u32;
    for j in 0..up as u32 {
        for i in 0..n {
            let (a, b) = (first as u32 + j * n + i, first as u32 + j * n + (i + 1) % n);
            shape.quad(a, b, b + n, a + n);
        }
    }
    shape.smooth_from(first, from);
}
