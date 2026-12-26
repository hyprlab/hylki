//! Whether rays are traced: they take a while to be got ready, and until they
//! are there a scene goes on without.

use std::thread::JoinHandle;

use super::super::super::gl::Gl;
use super::card::{Ids, Shares};
use super::rays::Rays;
use super::settle::Sheets;

#[derive(Default)]
pub(in super::super) struct Tracer {
    pub(in super::super) rays: Option<Rays>,
    /// Those that are being got ready.
    coming: Option<JoinHandle<Result<Rays, String>>>,
    /// Whether it has been tried to trace rays, or to do without.
    tried: Option<bool>,
}

impl Tracer {
    /// Trace rays or do without, as the settings have it and the card can.
    /// `build` makes what puts them together, on a thread of its own.
    pub(in super::super) fn choose<B>(&mut self, gl: &Gl, sheets: &mut Option<Sheets>, wanted: bool, build: impl FnOnce() -> B)
    where
        B: FnOnce((Shares, Ids)) -> Result<Rays, String> + Send + 'static,
    {
        if self.tried != Some(wanted) {
            self.tried = Some(wanted);
            if wanted && self.coming.is_none() {
                match Shares::of(gl) {
                    Ok(on) => {
                        let build = build();
                        self.coming = Some(std::thread::spawn(move || {
                            super::super::step_back();
                            build(on)
                        }));
                    }
                    Err(e) => tracing::info!(target: "hylki::holo", "no ray tracing: {e}"),
                }
            }
            if self.rays.is_some() {
                self.trace_with(gl, sheets, None);
            }
        }
        if let Some(coming) = self.coming.take_if(|c| c.is_finished()) {
            match coming.join().unwrap_or_else(|_| Err("it broke off".into())) {
                Ok(rays) if wanted => {
                    tracing::info!(target: "hylki::holo", "the card traces rays");
                    self.trace_with(gl, sheets, Some(rays));
                }
                Ok(rays) => rays.close(gl),
                Err(e) => tracing::info!(target: "hylki::holo", "no ray tracing: {e}"),
            }
        }
    }

    /// The pictures are shared with those that trace, and go with them.
    fn trace_with(&mut self, gl: &Gl, sheets: &mut Option<Sheets>, rays: Option<Rays>) {
        if let Some(sheets) = sheets.take() {
            sheets.close(gl);
        }
        if let Some(rays) = std::mem::replace(&mut self.rays, rays) {
            rays.close(gl);
        }
    }

    /// The pictures at this size. Whether they had to be made anew.
    pub(in super::super) fn fit(&mut self, gl: &Gl, sheets: &mut Option<Sheets>, size: (i32, i32)) -> Result<bool, String> {
        if sheets.as_ref().is_some_and(|s| s.size == size) {
            return Ok(false);
        }
        if let Some(sheets) = sheets.take() {
            sheets.close(gl);
        }
        let mut shared = None;
        if let Some(mut rays) = self.rays.take() {
            match rays.fit(gl, size) {
                Ok(s) => {
                    shared = Some([s.place.picture, s.faces.picture, s.sun.picture, s.light.picture]);
                    self.rays = Some(rays);
                }
                Err(e) => {
                    tracing::warn!(target: "hylki::holo", "no ray tracing at {size:?}: {e}");
                    rays.close(gl);
                }
            }
        }
        *sheets = Some(Sheets::new(gl, size, shared)?);
        Ok(true)
    }

    /// How many times as long a picture will take with the rays that are on
    /// their way, by what cards take that trace them.
    pub(in super::super) fn heavier(&self) -> f32 {
        if self.coming.is_some() { 1.7 } else { 1.0 }
    }

    pub(in super::super) fn close(self, gl: &Gl) {
        let coming = self.coming.and_then(|c| c.join().ok()?.ok());
        self.rays.into_iter().chain(coming).for_each(|rays| rays.close(gl));
    }
}
