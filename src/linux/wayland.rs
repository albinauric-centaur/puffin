pub struct WaylandWindow;
use crate::Event;

impl WaylandWindow {
    pub fn new() -> Option<Self> {
        None
    }

    pub fn wait_event(&mut self) -> Event {
        unimplemented!()
    }
}
