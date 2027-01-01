pub struct WaylandWindow;
use crate::{Error, Event};

impl WaylandWindow {
    pub fn new(_title: &str, _width: u32, _height: u32) -> Result<Self, Error> {
        Err(Error::NoDisplay)
    }

    pub fn poll_event(&mut self) -> Option<Event> {
        unimplemented!()
    }

    pub fn wait_event(&mut self) -> Event {
        unimplemented!()
    }

    pub fn present(&mut self, _pixels: &[u32], _width: u32, _height: u32) {
        unimplemented!()
    }

    pub fn size(&self) -> (u32, u32) {
        unimplemented!()
    }

    pub fn set_title(&mut self, _title: &str) -> Result<(), Error> {
        unimplemented!()
    }

    pub fn set_fullscreen(&mut self, _fullscreen: bool) {
        unimplemented!()
    }
}
