pub struct WaylandWindow;
use crate::Event;

impl WaylandWindow {
    pub fn new(_title: &str, _width: u32, _height: u32) -> Option<Self> {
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

    pub fn size(&self) -> (u32, u32) {
        unimplemented!()
    }
}
