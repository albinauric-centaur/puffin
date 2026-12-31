use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};

use crate::Event;

const KEY_PRESS: c_int = 2;
const KEY_RELEASE: c_int = 3;
const BUTTON_PRESS: c_int = 4;
const BUTTON_RELEASE: c_int = 5;
const MOTION_NOTIFY: c_int = 6;
const CONFIGURE_NOTIFY: c_int = 22;
const CLIENT_MESSAGE: c_int = 33;

const EVENT_MASK: c_long = (1 << 0) | (1 << 1) | (1 << 2) | (1 << 3) | (1 << 6) | (1 << 17);

#[repr(C)]
#[derive(Clone, Copy)]
struct XClientMessageEvent {
    kind: c_int,
    serial: c_ulong,
    send_event: c_int,
    display: *mut c_void,
    window: c_ulong,
    message_type: c_ulong,
    format: c_int,
    data: [c_long; 5],
}

// Shared layout for key and button events (motion matches up to x, y)
#[repr(C)]
#[derive(Clone, Copy)]
struct XInputEvent {
    kind: c_int,
    serial: c_ulong,
    send_event: c_int,
    display: *mut c_void,
    window: c_ulong,
    root: c_ulong,
    subwindow: c_ulong,
    time: c_ulong,
    x: c_int,
    y: c_int,
    x_root: c_int,
    y_root: c_int,
    state: c_uint,
    detail: c_uint, // Keycode or button
    same_screen: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct XConfigureEvent {
    kind: c_int,
    serial: c_ulong,
    send_event: c_int,
    display: *mut c_void,
    event: c_ulong,
    window: c_ulong,
    x: c_int,
    y: c_int,
    width: c_int,
    height: c_int,
    border_width: c_int,
    above: c_ulong,
    override_redirect: c_int,
}

#[repr(C)]
union XEvent {
    kind: c_int,
    input: XInputEvent,
    configure: XConfigureEvent,
    client_message: XClientMessageEvent,
    pad: [c_long; 24], // Xlib writes up to this size.
}

#[link(name = "X11")]
unsafe extern "C" {
    fn XOpenDisplay(name: *const c_char) -> *mut c_void;
    fn XCloseDisplay(display: *mut c_void) -> c_int;
    fn XDefaultRootWindow(display: *mut c_void) -> c_ulong;
    fn XCreateSimpleWindow(
        display: *mut c_void,
        parent: c_ulong,
        x: c_int,
        y: c_int,
        width: c_uint,
        height: c_uint,
        border_width: c_uint,
        border: c_ulong,
        background: c_ulong,
    ) -> c_ulong;
    fn XMapWindow(display: *mut c_void, window: c_ulong) -> c_int;
    fn XDestroyWindow(display: *mut c_void, window: c_ulong) -> c_int;
    fn XFlush(display: *mut c_void) -> c_int;
    fn XInternAtom(display: *mut c_void, name: *const c_char, only_if_exists: c_int) -> c_ulong;
    fn XSetWMProtocols(
        display: *mut c_void,
        window: c_ulong,
        protocols: *mut c_ulong,
        count: c_int,
    ) -> c_int;
    fn XNextEvent(display: *mut c_void, event: *mut XEvent) -> c_int;
    fn XSelectInput(display: *mut c_void, window: c_ulong, mask: c_long) -> c_int;
}

pub struct X11Window {
    display: *mut c_void,
    window: c_ulong,
    wm_delete: c_ulong,
}

impl X11Window {
    pub fn new() -> Option<Self> {
        let display = unsafe { XOpenDisplay(std::ptr::null()) };

        if display.is_null() {
            return None;
        }

        let (window, wm_delete) = unsafe {
            let root = XDefaultRootWindow(display);
            let window = XCreateSimpleWindow(display, root, 0, 0, 800, 600, 0, 0, 0);
            let mut wm_delete = XInternAtom(display, c"WM_DELETE_WINDOW".as_ptr(), 0);
            XSetWMProtocols(display, window, &mut wm_delete, 1);
            XSelectInput(display, window, EVENT_MASK);
            XMapWindow(display, window);
            XFlush(display);

            (window, wm_delete)
        };

        Some(Self {
            display,
            window,
            wm_delete,
        })
    }

    pub fn wait_event(&mut self) -> Event {
        unsafe {
            let mut event = XEvent { pad: [0; 24] };
            XNextEvent(self.display, &mut event);

            match event.kind {
                KEY_PRESS => Event::KeyPressed {
                    keycode: event.input.detail,
                },
                KEY_RELEASE => Event::KeyReleased {
                    keycode: event.input.detail,
                },
                BUTTON_PRESS => Event::MousePressed {
                    button: event.input.detail,
                    x: event.input.x,
                    y: event.input.y,
                },
                BUTTON_RELEASE => Event::MouseReleased {
                    button: event.input.detail,
                    x: event.input.x,
                    y: event.input.y,
                },
                MOTION_NOTIFY => Event::MouseMoved {
                    x: event.input.x,
                    y: event.input.y,
                },
                CONFIGURE_NOTIFY => Event::Resized {
                    width: event.configure.width as u32,
                    height: event.configure.height as u32,
                },
                CLIENT_MESSAGE if event.client_message.data[0] as c_ulong == self.wm_delete => {
                    Event::CloseRequested
                }
                _ => Event::Other,
            }
        }
    }
}

impl Drop for X11Window {
    fn drop(&mut self) {
        unsafe {
            XDestroyWindow(self.display, self.window);
            XCloseDisplay(self.display);
        }
    }
}
