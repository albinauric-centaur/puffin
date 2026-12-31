pub struct WaylandWindow;
use crate::Event;

impl WaylandWindow {
    pub fn new() -> Option<Self> {
        None
    }

    pub fn poll_event(&mut self) -> Option<Event> {
        unimplemented!()
    }

    fn wait_event(&mut self) -> Event {
        unimplemented!()
    }
}
