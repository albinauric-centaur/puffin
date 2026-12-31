//! `wnd_proc` queues events into `State`, which `Window` then drains.

use crate::{Error, Event, RawHandle};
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

#[repr(C)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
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
    fn ShowWindow(hwnd: Handle, cmd: i32) -> i32;
    fn AdjustWindowRect(rect: *mut Rect, style: u32, menu: i32) -> i32;
    fn SetWindowLongPtrW(hwnd: Handle, index: i32, value: isize) -> isize;
    fn GetWindowLongPtrW(hwnd: Handle, index: i32) -> isize;
    fn LoadCursorW(instance: Handle, name: *const u16) -> Handle;
    fn GetMessageW(msg: *mut Msg, hwnd: Handle, min: u32, max: u32) -> i32;
    fn PeekMessageW(msg: *mut Msg, hwnd: Handle, min: u32, max: u32, remove: u32) -> i32;
    fn DispatchMessageW(msg: *const Msg) -> isize;
    fn GetDC(hwnd: Handle) -> Handle;
    fn ReleaseDC(hwnd: Handle, dc: Handle) -> i32;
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
            AdjustWindowRect(&mut rect, WS_OVERLAPPEDWINDOW, 0);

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

            let state = Box::into_raw(Box::new(State {
                events: VecDeque::new(),
                width,
                height,
            }));

            SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as isize);
            ShowWindow(hwnd, SW_SHOW);

            Ok(Self { hwnd, state })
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

    /// Always returns `None`: handles are not exposed on Windows yet.
    pub fn raw_handle(&self) -> Option<RawHandle> {
        None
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
