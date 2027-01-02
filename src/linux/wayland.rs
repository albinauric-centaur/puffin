//! Wayland backend (in progress). It connects and reads the compositor's
//! globals, but `new` still fails so that `Window` uses X11.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr::null_mut;

use crate::{Error, Event};

const GET_REGISTRY: u32 = 1; // wl_display request opcode.

#[repr(C)]
struct Interface {
    _private: [u8; 0],
}

#[repr(C)]
struct RegistryListener {
    global: unsafe extern "C" fn(*mut c_void, *mut c_void, u32, *const c_char, u32),
    global_remove: unsafe extern "C" fn(*mut c_void, *mut c_void, u32),
}

#[link(name = "wayland-client")]
unsafe extern "C" {
    static wl_registry_interface: Interface;
    fn wl_display_connect(name: *const c_char) -> *mut c_void;
    fn wl_display_disconnect(display: *mut c_void);
    fn wl_display_roundtrip(display: *mut c_void) -> c_int;
    fn wl_proxy_get_version(proxy: *mut c_void) -> u32;
    fn wl_proxy_marshal_flags(
        proxy: *mut c_void,
        opcode: u32,
        interface: *const Interface,
        version: u32,
        flags: u32,
        ...
    ) -> *mut c_void;
    fn wl_proxy_add_listener(
        proxy: *mut c_void,
        listener: *const c_void,
        data: *mut c_void,
    ) -> c_int;
    fn wl_proxy_destroy(proxy: *mut c_void);
}

/// Numeric name, interface, and version of each global.
type Globals = Vec<(u32, String, u32)>;

unsafe extern "C" fn on_global(
    data: *mut c_void,
    _registry: *mut c_void,
    name: u32,
    interface: *const c_char,
    version: u32,
) {
    // SAFETY: `data` is the `Globals` passed in `discover`.
    unsafe {
        let interface = CStr::from_ptr(interface).to_string_lossy().into_owned();
        (*data.cast::<Globals>()).push((name, interface, version));
    }
}

unsafe extern "C" fn on_global_remove(_: *mut c_void, _: *mut c_void, _: u32) {}

static LISTENER: RegistryListener = RegistryListener {
    global: on_global,
    global_remove: on_global_remove,
};

/// Returns `None` if there is no Wayland compositor to talk to.
fn discover() -> Option<Globals> {
    let mut globals = Globals::new();
    unsafe {
        let display = wl_display_connect(std::ptr::null());
        if display.is_null() {
            return None;
        }

        let registry = wl_proxy_marshal_flags(
            display,
            GET_REGISTRY,
            &wl_registry_interface,
            wl_proxy_get_version(display),
            0,
            null_mut::<c_void>(),
        );
        if registry.is_null() {
            wl_display_disconnect(display);
            return None;
        }

        wl_proxy_add_listener(
            registry,
            (&raw const LISTENER).cast(),
            (&raw mut globals).cast(),
        );

        let status = wl_display_roundtrip(display);
        wl_proxy_destroy(registry);
        wl_display_disconnect(display);
        (status >= 0).then_some(globals)
    }
}

pub struct WaylandWindow;

impl WaylandWindow {
    pub fn new(_title: &str, _width: u32, _height: u32) -> Result<Self, Error> {
        // No window support just yet, so report failure after looking around.
        let _ = discover();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "needs a running Wayland compositor"]
    fn lists_globals() {
        let globals = discover().expect("No Wayland compositor.");
        println!("{globals:#?}");
        assert!(globals.iter().any(|(_, name, _)| name == "wl_compositor"));
    }
}
