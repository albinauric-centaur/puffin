mod wayland;
mod x11;

use wayland::WaylandWindow;
use x11::X11Window;

use crate::Event;

enum Backend {
    X11(X11Window),
    Wayland(WaylandWindow),
}

pub struct Window {
    backend: Backend,
}

impl Window {
    pub fn new() -> Option<Self> {
        // Prefer wayland when available to avoid compatibility layer latency.
        let backend = WaylandWindow::new()
            .map(Backend::Wayland)
            .or_else(|| X11Window::new().map(Backend::X11))?;
        Some(Self { backend })
    }

    pub fn wait_event(&mut self) -> Event {
        match &mut self.backend {
            Backend::X11(w) => w.wait_event(),
            Backend::Wayland(w) => w.wait_event(),
        }
    }
}
