//! Wayland backend (in progress). It connects and reads the compositor's
//! globals, but `new` still fails so that `Window` uses X11.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr::null_mut;

use crate::{Error, Event};

const REGISTRY_BIND: u32 = 0;
const GET_REGISTRY: u32 = 1; // wl_display request opcode.
const RTLD_NOW: c_int = 2;

#[repr(C)]
struct Interface {
    _private: [u8; 0],
}

#[repr(C)]
struct RegistryListener {
    global: unsafe extern "C" fn(*mut c_void, *mut c_void, u32, *const c_char, u32),
    global_remove: unsafe extern "C" fn(*mut c_void, *mut c_void, u32),
}

unsafe extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn dlclose(handle: *mut c_void) -> c_int;
}

/// Numeric name, interface, and version of each global.
type Globals = Vec<(u32, String, u32)>;

type MarshalFlags =
    unsafe extern "C" fn(*mut c_void, u32, *const Interface, u32, u32, ...) -> *mut c_void;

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

/// libwayland-client, loaded at runtime and closed on drop.
struct Wayland {
    handle: *mut c_void,
    registry_interface: *const Interface,
    compositor_interface: *const Interface,
    shm_interface: *const Interface,
    connect_func: unsafe extern "C" fn(*const c_char) -> *mut c_void,
    disconnect_func: unsafe extern "C" fn(*mut c_void),
    roundtrip_func: unsafe extern "C" fn(*mut c_void) -> c_int,
    get_version_func: unsafe extern "C" fn(*mut c_void) -> u32,
    marshal_flags: MarshalFlags,
    add_listener_func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> c_int,
    proxy_destroy_func: unsafe extern "C" fn(*mut c_void),
}

/// # Safety
/// `T` must be the pointer type that matches the symbol.
unsafe fn symbol<T: Copy>(handle: *mut c_void, name: &CStr) -> Option<T> {
    assert_eq!(size_of::<T>(), size_of::<*mut c_void>());
    let ptr = unsafe { dlsym(handle, name.as_ptr()) };

    (!ptr.is_null()).then(|| unsafe { std::mem::transmute_copy(&ptr) })
}

impl Wayland {
    fn load() -> Option<Self> {
        unsafe {
            let handle = dlopen(c"libwayland-client.so.0".as_ptr(), RTLD_NOW);
            if handle.is_null() {
                return None;
            }

            // The closure allows us to close the lib if any symbol is missing.
            let load = || {
                Some(Self {
                    handle,
                    registry_interface: symbol(handle, c"wl_registry_interface")?,
                    compositor_interface: symbol(handle, c"wl_compositor_interface")?,
                    shm_interface: symbol(handle, c"wl_shm_interface")?,
                    connect_func: symbol(handle, c"wl_display_connect")?,
                    disconnect_func: symbol(handle, c"wl_display_disconnect")?,
                    roundtrip_func: symbol(handle, c"wl_display_roundtrip")?,
                    get_version_func: symbol(handle, c"wl_proxy_get_version")?,
                    marshal_flags: symbol(handle, c"wl_proxy_marshal_flags")?,
                    add_listener_func: symbol(handle, c"wl_proxy_add_listener")?,
                    proxy_destroy_func: symbol(handle, c"wl_proxy_destroy")?,
                })
            };

            let lib = load();
            if lib.is_none() {
                dlclose(handle);
            }

            lib
        }
    }
}

impl Drop for Wayland {
    fn drop(&mut self) {
        unsafe { dlclose(self.handle) };
    }
}

/// A compositor connection and the globals a window requires.
struct Connection {
    wl: Wayland,
    display: *mut c_void,
    compositor: *mut c_void,
    shm: *mut c_void,
}

impl Connection {
    fn open() -> Option<Self> {
        let wl = Wayland::load()?;
        let mut globals = Globals::new();

        unsafe {
            let display = (wl.connect_func)(std::ptr::null());
            if display.is_null() {
                return None;
            }

            // From here on, `Drop` handles cleanup.
            let mut connection = Self {
                wl,
                display,
                compositor: null_mut(),
                shm: null_mut(),
            };
            let wl = &connection.wl;

            let registry = (wl.marshal_flags)(
                display,
                GET_REGISTRY,
                wl.registry_interface,
                (wl.get_version_func)(display),
                0,
                null_mut::<c_void>(),
            );
            if registry.is_null() {
                return None;
            }

            (wl.add_listener_func)(
                registry,
                (&raw const LISTENER).cast(),
                (&raw mut globals).cast(),
            );
            let status = (wl.roundtrip_func)(display);

            let bind = |wanted: &CStr, interface: *const Interface| {
                let found = globals
                    .iter()
                    .find(|(_, n, _)| n.as_bytes() == wanted.to_bytes());
                found.map_or(null_mut(), |&(id, ..)| {
                    // Version 1 is all we need for now.
                    (wl.marshal_flags)(
                        registry,
                        REGISTRY_BIND,
                        interface,
                        1,
                        0,
                        id,
                        wanted.as_ptr(),
                        1u32,
                        null_mut::<c_void>(),
                    )
                })
            };

            let compositor = bind(c"wl_compositor", wl.compositor_interface);
            let shm = bind(c"wl_shm", wl.shm_interface);

            // Destroy before `globals` goes away, since the listener points to it.
            (wl.proxy_destroy_func)(registry);

            connection.compositor = compositor;
            connection.shm = shm;

            (status >= 0 && !compositor.is_null() && !shm.is_null()).then_some(connection)
        }
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        unsafe {
            for proxy in [self.compositor, self.shm] {
                if !proxy.is_null() {
                    (self.wl.proxy_destroy_func)(proxy);
                }
            }

            (self.wl.disconnect_func)(self.display);
        }
    }
}

pub struct WaylandWindow;

impl WaylandWindow {
    pub fn new(_title: &str, _width: u32, _height: u32) -> Result<Self, Error> {
        // No window support just yet, so report failure after looking around.
        let _ = Connection::open();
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
    fn binds_globals() {
        assert!(Connection::open().is_some());
    }
}
