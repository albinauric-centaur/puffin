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

    pub fn present(&mut self, _pixels: &[u32], _width: u32, _height: u32) {
        unimplemented!()
    }
}
