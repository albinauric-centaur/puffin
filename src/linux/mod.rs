mod wayland;
mod x11;

use wayland::WaylandWindow;
use x11::X11Window;

use crate::{Error, Event, RawHandle};

enum Backend {
    X11(X11Window),
    Wayland(WaylandWindow),
}

pub struct Window {
    backend: Backend,
}

impl Window {
    pub fn new(title: &str, width: u32, height: u32) -> Result<Self, Error> {
        // Prefer wayland when available to avoid compatibility layer latency.
        let backend = WaylandWindow::new(title, width, height)
            .map(Backend::Wayland)
            .or_else(|_| X11Window::new(title, width, height).map(Backend::X11))?;
        Ok(Self { backend })
    }

    pub fn poll_event(&mut self) -> Option<Event> {
        match &mut self.backend {
            Backend::X11(w) => w.poll_event(),
            Backend::Wayland(w) => w.poll_event(),
        }
    }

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

    pub fn size(&self) -> (u32, u32) {
        match &self.backend {
            Backend::X11(w) => w.size(),
            Backend::Wayland(w) => w.size(),
        }
    }
}
