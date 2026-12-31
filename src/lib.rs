#[cfg(target_os = "linux")]
mod linux;

#[cfg(target_os = "linux")]
pub use linux::Window;

#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "windows")]
pub use windows::Window;

/// Enumeration for keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    F(u8), // Function keys, F(1) to F(12).
    Tab,
    Backspace,
    Shift,
    Control,
    Alt,
    Escape,
    Enter,
    Space,
    Left,
    Right,
    Up,
    Down,
    Unknown(u32),
}

/// Enumeration for mouse buttons
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
    Other(u32),
}

/// Something that happened to a window.
#[derive(Debug)]
pub enum Event {
    CloseRequested,
    FocusGained,
    FocusLost, // All keys and buttons are released when this event is fired.
    KeyPressed { key: Key },
    KeyReleased { key: Key },
    MousePressed { button: MouseButton, x: i32, y: i32 },
    MouseReleased { button: MouseButton, x: i32, y: i32 },
    MouseMoved { x: i32, y: i32 },
    MouseScrolled { dx: i32, dy: i32 }, // Positive dy is up, positive dx is right
    Resized { width: u32, height: u32 },
    Other,
}

/// Native handles, valid only while the `Window` they came from is alive.
#[non_exhaustive]
#[derive(Debug, Clone, Copy)]
pub enum RawHandle {
    /// Handles for X11.
    Xlib {
        display: *mut std::ffi::c_void,
        window: std::ffi::c_ulong,
        screen: std::ffi::c_int,
    },
    /// Handles for Win32.
    Win32 {
        hwnd: *mut std::ffi::c_void,
        hinstance: *mut std::ffi::c_void,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// Could not connect to display server.
    NoDisplay,
    /// Width or height was zero.
    InvalidSize,
    /// Title contained a NUL byte.
    InvalidTitle,
    /// OS refused to create the window.
    CreationFailed,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Error::NoDisplay => "Could not connect to a display server.",
            Error::InvalidSize => "Window width and height must be non-zero.",
            Error::InvalidTitle => "Window title contains a NUL byte.",
            Error::CreationFailed => "OS refused to create the window.",
        })
    }
}

impl std::error::Error for Error {}
