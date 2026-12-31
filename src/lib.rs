#[cfg(target_os = "linux")]
mod linux;

#[cfg(target_os = "linux")]
pub use linux::Window;

#[derive(Debug)]
pub enum Event {
    CloseRequested,
    KeyPressed { keycode: u32 },
    KeyReleased { keycode: u32 },
    MousePressed { button: u32, x: i32, y: i32 },
    MouseReleased { button: u32, x: i32, y: i32 },
    MouseMoved { x: i32, y: i32 },
    Resized { width: u32, height: u32 },
    Other,
}
