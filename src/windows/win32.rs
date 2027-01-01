//! `wnd_proc` queues events into `State`, which `Window` then drains.

use crate::{Error, Event, Key, MouseButton, RawHandle};
use std::{collections::VecDeque, ffi::c_void, ptr::null_mut};

type Handle = *mut c_void;
type WndProc = unsafe extern "system" fn(Handle, u32, usize, isize) -> isize;

const WM_SIZE: u32 = 0x0005;
const WM_CLOSE: u32 = 0x0010;
const SIZE_MINIMIZED: usize = 1;
const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
const CW_USEDEFAULT: i32 = i32::MIN;
const GWLP_USERDATA: i32 = -21;
const SW_SHOW: i32 = 5;
const PM_REMOVE: u32 = 1;
const IDC_ARROW: usize = 32512;
const SRCCOPY: u32 = 0x00CC_0020;
const WM_PAINT: u32 = 0x000F;

const WM_SETFOCUS: u32 = 0x0007;
const WM_KILLFOCUS: u32 = 0x0008;
const WM_KEYDOWN: u32 = 0x0100;
const WM_KEYUP: u32 = 0x0101;
const WM_CHAR: u32 = 0x0102;
const WM_SYSKEYDOWN: u32 = 0x0104; // Alt and keys held with Alt.
const WM_SYSKEYUP: u32 = 0x0105;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_RBUTTONDOWN: u32 = 0x0204;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_MBUTTONDOWN: u32 = 0x0207;
const WM_MBUTTONUP: u32 = 0x0208;
const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_MOUSEHWHEEL: u32 = 0x020E;

/// NOTE: THIS REQUIRES WINDOWS 10 VERSION 1703 (RELEASE: 2017).
/// Ideally should fallback to previous awareness modes such as
/// Per-Monitor v2 on Windows 10 1703+, Per-Monitor v1 on Windows 8.1
/// through 1607, and System Aware on Windows Vista through 8. TODO.
const PER_MONITOR_AWARE_V2: isize = -4;

const GWL_STYLE: i32 = -16;
const MONITOR_NEAREST: u32 = 2;
const SWP_FRAMECHANGED: u32 = 0x0020;

#[repr(C)]
struct WndClass {
    style: u32,
    wnd_proc: WndProc,
    cls_extra: i32,
    wnd_extra: i32,
    instance: Handle,
    icon: Handle,
    cursor: Handle,
    background: Handle,
    menu_name: *const u16,
    class_name: *const u16,
}

#[repr(C)]
struct Msg {
    hwnd: Handle,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    pt: [i32; 2],
}

#[derive(Clone, Copy)]
#[repr(C)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct MonitorInfo {
    size: u32,
    monitor: Rect,
    work: Rect,
    flags: u32,
}

#[repr(C)]
struct BitmapInfo {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_ppm: i32,
    y_ppm: i32,
    clr_used: u32,
    clr_important: u32,
    colors: [u32; 1],
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> Handle;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClassW(class: *const WndClass) -> u16;
    fn CreateWindowExW(
        ex_style: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: Handle,
        menu: Handle,
        instance: Handle,
        param: Handle,
    ) -> Handle;
    fn DefWindowProcW(hwnd: Handle, msg: u32, wparam: usize, lparam: isize) -> isize;
    fn DestroyWindow(hwnd: Handle) -> i32;
    fn SetCapture(hwnd: Handle) -> Handle;
    fn ReleaseCapture() -> i32;
    fn ShowWindow(hwnd: Handle, cmd: i32) -> i32;
    fn SetProcessDpiAwarenessContext(ctx: isize) -> i32;
    fn GetDpiForSystem() -> u32;
    fn GetClientRect(hwnd: Handle, rect: *mut Rect) -> i32;
    fn AdjustWindowRectExForDpi(
        rect: *mut Rect,
        style: u32,
        menu: i32,
        ex_style: u32,
        dpi: u32,
    ) -> i32;
    fn SetWindowLongPtrW(hwnd: Handle, index: i32, value: isize) -> isize;
    fn GetWindowLongPtrW(hwnd: Handle, index: i32) -> isize;
    fn LoadCursorW(instance: Handle, name: *const u16) -> Handle;
    fn GetMessageW(msg: *mut Msg, hwnd: Handle, min: u32, max: u32) -> i32;
    fn PeekMessageW(msg: *mut Msg, hwnd: Handle, min: u32, max: u32, remove: u32) -> i32;
    fn DispatchMessageW(msg: *const Msg) -> isize;
    fn GetDC(hwnd: Handle) -> Handle;
    fn ReleaseDC(hwnd: Handle, dc: Handle) -> i32;
    fn SetWindowTextW(hwnd: Handle, text: *const u16) -> i32;
    fn TranslateMessage(msg: *const Msg) -> i32;
    fn GetWindowRect(hwnd: Handle, rect: *mut Rect) -> i32;
    fn MonitorFromWindow(hwnd: Handle, flags: u32) -> Handle;
    fn GetMonitorInfoW(monitor: Handle, info: *mut MonitorInfo) -> i32;
    fn SetWindowPos(
        hwnd: Handle,
        after: Handle,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        flags: u32,
    ) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn StretchDIBits(
        dc: Handle,
        dst_x: i32,
        dst_y: i32,
        dst_w: i32,
        dst_h: i32,
        src_x: i32,
        src_y: i32,
        src_w: i32,
        src_h: i32,
        bits: *const c_void,
        info: *const BitmapInfo,
        usage: u32,
        rop: u32,
    ) -> i32;
}

/// Shared between the window procedure and `Window`.
struct State {
    events: VecDeque<Event>,
    width: u32,
    height: u32,
    // Leftover wheel movement; One notch is 120 units
    wheel_x: i32,
    wheel_y: i32,
    high_surrogate: Option<u16>,
}

unsafe extern "system" fn wnd_proc(hwnd: Handle, msg: u32, wparam: usize, lparam: isize) -> isize {
    unsafe {
        let state = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State;
        if !state.is_null() {
            match msg {
                WM_CLOSE => {
                    (*state).events.push_back(Event::CloseRequested);
                    return 0; // User decides whether to close.
                }
                WM_SIZE if wparam != SIZE_MINIMIZED => {
                    let width = (lparam & 0xffff) as u32;
                    let height = ((lparam >> 16) & 0xffff) as u32;

                    if (width, height) != ((*state).width, (*state).height) {
                        ((*state).width, (*state).height) = (width, height);
                        (*state).events.push_back(Event::Resized { width, height });
                    }
                }
                WM_SETFOCUS => (*state).events.push_back(Event::FocusGained),
                WM_KILLFOCUS => (*state).events.push_back(Event::FocusLost),
                WM_KEYDOWN | WM_SYSKEYDOWN => {
                    (*state).events.push_back(Event::KeyPressed {
                        key: translate_key(wparam),
                    });
                }
                WM_KEYUP | WM_SYSKEYUP => {
                    (*state).events.push_back(Event::KeyReleased {
                        key: translate_key(wparam),
                    });
                }
                WM_CHAR => {
                    // Characters outside the BMP arrive as two messages
                    let unit = wparam as u16;
                    if (0xD800..0xDC00).contains(&unit) {
                        (*state).high_surrogate = Some(unit);
                    } else {
                        let units = (*state).high_surrogate.take().into_iter().chain([unit]);
                        for c in char::decode_utf16(units).flatten() {
                            if !c.is_control() {
                                (*state).events.push_back(Event::TextInput(c));
                            }
                        }
                    }
                }
                WM_MOUSEMOVE => {
                    let (x, y) = position(lparam);
                    (*state).events.push_back(Event::MouseMoved { x, y });
                }
                WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
                    SetCapture(hwnd);
                    let (x, y) = position(lparam);
                    let button = translate_button(msg);
                    (*state)
                        .events
                        .push_back(Event::MousePressed { button, x, y });
                }
                WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP => {
                    // wparam flags the buttons still held (left, right, middle)
                    if wparam & (0x01 | 0x02 | 0x10) == 0 {
                        ReleaseCapture();
                    }

                    let (x, y) = position(lparam);
                    let button = translate_button(msg);
                    (*state)
                        .events
                        .push_back(Event::MouseReleased { button, x, y });
                }
                WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                    let delta = (wparam >> 16) as u16 as i16 as i32;
                    let (mut dx, mut dy) = (0, 0);
                    if msg == WM_MOUSEWHEEL {
                        (*state).wheel_y += delta;
                        dy = (*state).wheel_y / 120;
                        (*state).wheel_y %= 120;
                    } else {
                        (*state).wheel_x += delta;
                        dx = (*state).wheel_x / 120;
                        (*state).wheel_x %= 120;
                    }

                    if (dx, dy) != (0, 0) {
                        (*state).events.push_back(Event::MouseScrolled { dx, dy });
                    }
                }
                // No return: DefWindowProcW then marks the window as painted.
                WM_PAINT => (*state).events.push_back(Event::RedrawRequested),
                _ => {}
            }
        }

        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

/// Native window. Destroyed when dropped.
pub struct Window {
    hwnd: Handle,
    state: *mut State,
    restore: Option<Rect>, // Position before going fullsreen. None when windowed.
}

impl Window {
    /// Creates and shows a window with a drawable area of `width` x `height`.
    ///
    /// # Errors
    /// Fails on a zero size, a NUL in the title, or if Windows can't create
    /// the window.
    pub fn new(title: &str, width: u32, height: u32) -> Result<Self, Error> {
        if width == 0 || height == 0 {
            return Err(Error::InvalidSize);
        }

        if title.contains('\0') {
            return Err(Error::InvalidTitle);
        }

        let title: Vec<u16> = title.encode_utf16().chain([0]).collect();
        let class_name: Vec<u16> = "puffin\0".encode_utf16().collect();

        unsafe {
            // Process-wide. Harmlessly fails if it was already set
            SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2);

            let instance = GetModuleHandleW(std::ptr::null());
            let class = WndClass {
                style: 0,
                wnd_proc,
                cls_extra: 0,
                wnd_extra: 0,
                instance,
                icon: null_mut(),
                cursor: LoadCursorW(null_mut(), IDC_ARROW as *const u16),
                background: null_mut(),
                menu_name: std::ptr::null(),
                class_name: class_name.as_ptr(),
            };

            // Fails harmlessly if a previous window already registered it.
            RegisterClassW(&class);

            // The requested size of the drawable area, not including the outer frame.
            let mut rect = Rect {
                left: 0,
                top: 0,
                right: width as i32,
                bottom: height as i32,
            };
            AdjustWindowRectExForDpi(&mut rect, WS_OVERLAPPEDWINDOW, 0, 0, GetDpiForSystem());

            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                title.as_ptr(),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                rect.right - rect.left,
                rect.bottom - rect.top,
                null_mut(),
                null_mut(),
                instance,
                null_mut(),
            );

            if hwnd.is_null() {
                return Err(Error::CreationFailed);
            }

            // The actual size can differ, e.g. on a monitor with another scale.
            let mut client = Rect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            GetClientRect(hwnd, &mut client);
            let (width, height) = (client.right as u32, client.bottom as u32);

            let state = Box::into_raw(Box::new(State {
                events: VecDeque::new(),
                width,
                height,
                wheel_x: 0,
                wheel_y: 0,
                high_surrogate: None,
            }));

            SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as isize);
            ShowWindow(hwnd, SW_SHOW);

            Ok(Self {
                hwnd,
                state,
                restore: None,
            })
        }
    }

    /// Blocks until the next event.
    pub fn wait_event(&mut self) -> Event {
        unsafe {
            loop {
                if let Some(event) = (*self.state).events.pop_front() {
                    return event;
                }

                let mut msg: Msg = std::mem::zeroed();
                if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
                    return Event::CloseRequested;
                }

                TranslateMessage(&msg); // Produces WM_CHAR.
                DispatchMessageW(&msg);
            }
        }
    }

    /// Returns the next queued event, or `None` without blocking.
    ///
    /// While the user drags or resizes the `Window`, Windows may not
    /// return from this call until they let go.
    pub fn poll_event(&mut self) -> Option<Event> {
        unsafe {
            let mut msg: Msg = std::mem::zeroed();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg); // Produces WM_CHAR.
                DispatchMessageW(&msg);
            }

            (*self.state).events.pop_front()
        }
    }

    /// Returns the current drawable size as `(width, height)`.
    pub fn size(&self) -> (u32, u32) {
        unsafe { ((*self.state).width, (*self.state).height) }
    }

    /// Copies `0x00RRGGBB` pixels, top row first, to the top-left corner.
    ///
    /// # Panics
    /// If `pixels.len()` is not equal to `width * height`.
    pub fn present(&mut self, pixels: &[u32], width: u32, height: u32) {
        assert_eq!(pixels.len(), width as usize * height as usize);
        let (w, h) = (width as i32, height as i32);

        let info = BitmapInfo {
            size: 40, // Size of the header, without `colors`.
            width: w,
            height: -h, // Top row first.
            planes: 1,
            bit_count: 32,
            compression: 0,
            size_image: 0,
            x_ppm: 0,
            y_ppm: 0,
            clr_used: 0,
            clr_important: 0,
            colors: [0],
        };

        unsafe {
            let dc = GetDC(self.hwnd);
            StretchDIBits(
                dc,
                0,
                0,
                w,
                h,
                0,
                0,
                w,
                h,
                pixels.as_ptr().cast(),
                &info,
                0,
                SRCCOPY,
            );
            ReleaseDC(self.hwnd, dc);
        }
    }

    /// Returns the window's Win32 handles.
    pub fn raw_handle(&self) -> Option<RawHandle> {
        Some(RawHandle::Win32 {
            hwnd: self.hwnd,
            hinstance: unsafe { GetModuleHandleW(std::ptr::null()) },
        })
    }

    /// Changes the window title.
    ///
    /// # Errors
    /// Returns `Error::InvalidTitle` if the title contains a NUL character.
    pub fn set_title(&mut self, title: &str) -> Result<(), Error> {
        if title.contains('\0') {
            return Err(Error::InvalidTitle);
        }

        let title: Vec<u16> = title.encode_utf16().chain([0]).collect();
        unsafe { SetWindowTextW(self.hwnd, title.as_ptr()) };

        Ok(())
    }

    /// Switches between fullscreen and windowed mode. A `Resized` event follows
    /// if the size changes.
    pub fn set_fullscreen(&mut self, fullscreen: bool) {
        if fullscreen == self.restore.is_some() {
            return;
        }

        unsafe {
            let style = GetWindowLongPtrW(self.hwnd, GWL_STYLE);
            let frame = WS_OVERLAPPEDWINDOW as isize;
            let (style, rect) = if fullscreen {
                let mut old: Rect = std::mem::zeroed();
                GetWindowRect(self.hwnd, &mut old);

                let mut info: MonitorInfo = std::mem::zeroed();
                info.size = size_of::<MonitorInfo>() as u32;
                GetMonitorInfoW(MonitorFromWindow(self.hwnd, MONITOR_NEAREST), &mut info);

                self.restore = Some(old);
                (style & !frame, info.monitor)
            } else {
                let Some(old) = self.restore.take() else {
                    return;
                };
                (style | frame, old)
            };

            SetWindowLongPtrW(self.hwnd, GWL_STYLE, style);
            SetWindowPos(
                self.hwnd,
                null_mut(),
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                SWP_FRAMECHANGED,
            );
        }
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            DestroyWindow(self.hwnd);
            drop(Box::from_raw(self.state));
        }
    }
}

fn position(lparam: isize) -> (i32, i32) {
    // Signed, since coordinates can be negative.
    (lparam as i16 as i32, (lparam >> 16) as i16 as i32)
}

// Maps win32 mouse keycodes to our enumeration.
fn translate_button(msg: u32) -> MouseButton {
    match msg {
        WM_LBUTTONDOWN | WM_LBUTTONUP => MouseButton::Left,
        WM_RBUTTONDOWN | WM_RBUTTONUP => MouseButton::Right,
        WM_MBUTTONDOWN | WM_MBUTTONUP => MouseButton::Middle,
        _ => MouseButton::Other(msg),
    }
}

fn translate_key(vk: usize) -> Key {
    match vk as u32 {
        0x08 => Key::Backspace,
        0x09 => Key::Tab,
        0x0D => Key::Enter,
        0x10 => Key::Shift,
        0x11 => Key::Control,
        0x12 => Key::Alt,
        0x1B => Key::Escape,
        0x20 => Key::Space,
        0x21 => Key::PageUp,
        0x22 => Key::PageDown,
        0x23 => Key::End,
        0x24 => Key::Home,
        0x25 => Key::Left,
        0x26 => Key::Up,
        0x27 => Key::Right,
        0x28 => Key::Down,
        0x2D => Key::Insert,
        0x2E => Key::Delete,
        c @ (0x30..=0x39 | 0x41..=0x5A) => Key::Char((c as u8).to_ascii_lowercase() as char),
        f @ 0x70..=0x7B => Key::F((f - 0x70 + 1) as u8),
        other => Key::Unknown(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_virtual_keys() {
        assert_eq!(translate_key(0x41), Key::Char('a'));
        assert_eq!(translate_key(0x70), Key::F(1));
        assert_eq!(translate_key(0x7B), Key::F(12));
    }

    #[test]
    fn unpacks_negative_positions() {
        // x = -1, y = 2
        assert_eq!(position(0x0002_FFFF), (-1, 2));
    }
}
