#[cfg(target_os = "linux")]
mod linux;

#[cfg(target_os = "linux")]
pub use linux::Window;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Escape,
    Enter,
    Space,
    Left,
    Right,
    Up,
    Down,
    Unknown(u32),
}

#[derive(Debug)]
pub enum Event {
    CloseRequested,
    KeyPressed { key: Key },
    KeyReleased { key: Key },
    MousePressed { button: u32, x: i32, y: i32 },
    MouseReleased { button: u32, x: i32, y: i32 },
    MouseMoved { x: i32, y: i32 },
    Resized { width: u32, height: u32 },
    Other,
}

/// Native handles, valid only while the `Window` they came from is alive.
#[derive(Debug, Clone, Copy)]
pub enum RawHandle {
    Xlib {
        display: *mut std::ffi::c_void,
        window: std::ffi::c_ulong,
        screen: std::ffi::c_int,
    },
}
