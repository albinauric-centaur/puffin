//! Linux support. Prefers Wayland if available, otherwise defaults to X11.

mod wayland;
mod x11;

use crate::{Error, Event, RawHandle};

enum Backend {
    X11(x11::X11Window),
    Wayland(wayland::WaylandWindow),
}

/// A native window. It is destroyed when dropped.
pub struct Window {
    backend: Backend,
}

impl Window {
    /// Creates and shows a window with a drawable area of `width` x `height`.
    /// The title may contain any Unicode text except NUL.
    ///
    /// # Errors
    /// Fails on a zero size, a NUL in the title, or if there is no display to connect to.
    pub fn new(title: &str, width: u32, height: u32) -> Result<Self, Error> {
        // Prefer wayland when available to avoid compatibility layer latency.
        let backend = wayland::WaylandWindow::new(title, width, height)
            .map(Backend::Wayland)
            .or_else(|_| x11::X11Window::new(title, width, height).map(Backend::X11))?;
        Ok(Self { backend })
    }

    /// Returns the next queued event, or `None` without blocking.
    pub fn poll_event(&mut self) -> Option<Event> {
        match &mut self.backend {
            Backend::X11(w) => w.poll_event(),
            Backend::Wayland(w) => w.poll_event(),
        }
    }

    /// Blocks until the next event.
    pub fn wait_event(&mut self) -> Event {
        match &mut self.backend {
            Backend::X11(w) => w.wait_event(),
            Backend::Wayland(w) => w.wait_event(),
        }
    }

    /// Copies `0x00RRGGBB` pixels, top row first, to the top-left corner.
    ///
    /// # Panics
    /// If `pixels.len()` isn't `width` x `height`.
    pub fn present(&mut self, pixels: &[u32], width: u32, height: u32) {
        match &mut self.backend {
            Backend::X11(w) => w.present(pixels, width, height),
            Backend::Wayland(w) => w.present(pixels, width, height),
        }
    }

    /// Returns `None` if the backend does not expose handles yet.
    pub fn raw_handle(&self) -> Option<RawHandle> {
        match &self.backend {
            Backend::X11(w) => Some(w.raw_handle()),
            Backend::Wayland(_) => None,
        }
    }

    /// Returns a tuple containing the `width` and `height` of the `Window`.
    pub fn size(&self) -> (u32, u32) {
        match &self.backend {
            Backend::X11(w) => w.size(),
            Backend::Wayland(w) => w.size(),
        }
    }

    /// Changes the window title.
    ///
    /// # Errors
    /// Returns `Error::InvalidTitle` if the title contains a NUL byte.
    pub fn set_title(&mut self, title: &str) -> Result<(), Error> {
        match &mut self.backend {
            Backend::X11(w) => w.set_title(title),
            Backend::Wayland(w) => w.set_title(title),
        }
    }

    /// Switches between fullscreen and windowed mode. A `Resized` event
    /// follows if the size changes. On X11, the window manager may ignore the request.
    pub fn set_fullscreen(&mut self, fullscreen: bool) {
        match &mut self.backend {
            Backend::X11(w) => w.set_fullscreen(fullscreen),
            Backend::Wayland(w) => w.set_fullscreen(fullscreen),
        }
    }
}
