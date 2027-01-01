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
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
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

/// Input and window changes, returned by `Window::wait_event` and `Window::poll_event`.
///
/// Positions and sizes are in pixels. Positions are relative to the top-left of the drawable area, with `y` increasing downward.
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    /// The user requested to close the window, for example with the close button. `Window` stays open until it is dropped.
    CloseRequested,
    /// `Window` gained keyboard focus.
    FocusGained,
    /// `Window` lost keyboard focus. Treat all keys and buttons as released, since their release events may never arrive.
    FocusLost,
    /// A key was pressed. Repeats while the key is held, so track `KeyReleased` to tell a new press from a repeat.
    KeyPressed {
        /// The key that was pressed.
        key: Key,
    },
    /// A key was released.
    KeyReleased {
        /// the key that was released.
        key: Key,
    },
    /// A mouse button was pressed.
    MousePressed {
        /// The button that was pressed.
        button: MouseButton,
        /// Horizontal position of the cursor.
        x: i32,
        /// Vertical position of the cursor.
        y: i32,
    },
    /// A mouse button was released. After a drag, the position could be outside of the window, including negative.
    MouseReleased {
        /// The button that was released.
        button: MouseButton,
        /// Horizontal position of the cursor.
        x: i32,
        /// Vertical position of the cursor.
        y: i32,
    },
    /// The cursor moved.
    MouseMoved {
        /// New horizontal position.
        x: i32,
        /// New vertical position.
        y: i32,
    },
    /// The scroll wheel or touchpad scrolled, measured in steps.
    MouseScrolled {
        /// Horizontal steps. Positive is right.
        dx: i32,
        /// Vertical steps. Positive is up.
        dy: i32,
    },
    /// The drawable area changed size.
    Resized {
        /// New width.
        width: u32,
        /// New height.
        height: u32,
    },
    /// Part or all of the window needs repainting. Call `present` again.
    /// May arrive several times in a row.
    RedrawRequested,
    /// A character was typed, respecting layout, Shift, and composition.
    /// Use this for text fields. Control characters such as Enter and Backspace,
    /// are reported only through `KeyPressed`.
    TextInput(char),
    /// An event the library does not translate yet. Safe to ignore.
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
