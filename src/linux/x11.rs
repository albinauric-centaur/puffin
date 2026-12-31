use std::ffi::{CString, c_char, c_int, c_long, c_uint, c_ulong, c_void};

use crate::{Error, Event, Key, MouseButton, RawHandle};

const KEY_PRESS: c_int = 2;
const KEY_RELEASE: c_int = 3;
const BUTTON_PRESS: c_int = 4;
const BUTTON_RELEASE: c_int = 5;
const MOTION_NOTIFY: c_int = 6;
const CONFIGURE_NOTIFY: c_int = 22;
const CLIENT_MESSAGE: c_int = 33;
const FOCUS_IN: c_int = 9;
const FOCUS_OUT: c_int = 10;

const EVENT_MASK: c_long =
    (1 << 0) | (1 << 1) | (1 << 2) | (1 << 3) | (1 << 6) | (1 << 17) | (1 << 21);

const Z_PIXMAP: c_int = 2;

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
    fn XkbSetDetectableAutoRepeat(
        display: *mut c_void,
        detectable: c_int,
        supported: *mut c_int,
    ) -> c_int;
    fn XInternAtom(display: *mut c_void, name: *const c_char, only_if_exists: c_int) -> c_ulong;
    fn XSetWMProtocols(
        display: *mut c_void,
        window: c_ulong,
        protocols: *mut c_ulong,
        count: c_int,
    ) -> c_int;
    fn XNextEvent(display: *mut c_void, event: *mut XEvent) -> c_int;
    fn XSelectInput(display: *mut c_void, window: c_ulong, mask: c_long) -> c_int;
    fn XLookupKeysym(event: *mut XInputEvent, index: c_int) -> c_ulong;
    fn XPending(display: *mut c_void) -> c_int;
    fn XDefaultScreen(display: *mut c_void) -> c_int;
    fn XDefaultVisual(display: *mut c_void, screen: c_int) -> *mut c_void;
    fn XDefaultDepth(display: *mut c_void, screen: c_int) -> c_int;
    fn XDefaultGC(display: *mut c_void, screen: c_int) -> *mut c_void;
    fn XCreateImage(
        display: *mut c_void,
        visual: *mut c_void,
        depth: c_uint,
        format: c_int,
        offset: c_int,
        data: *mut c_char,
        width: c_uint,
        height: c_uint,
        bitmap_pad: c_int,
        bytes_per_line: c_int,
    ) -> *mut c_void;
    fn XPutImage(
        display: *mut c_void,
        drawable: c_ulong,
        gc: *mut c_void,
        image: *mut c_void,
        src_x: c_int,
        src_y: c_int,
        dst_x: c_int,
        dst_y: c_int,
        width: c_uint,
        height: c_uint,
    ) -> c_int;
    fn XFree(data: *mut c_void) -> c_int;
    fn XStoreName(display: *mut c_void, window: c_ulong, name: *const c_char) -> c_int;
}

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

pub struct X11Window {
    display: *mut c_void,
    window: c_ulong,
    wm_delete: c_ulong,
    width: u32,
    height: u32,
}

impl X11Window {
    pub fn new(title: &str, width: u32, height: u32) -> Result<Self, Error> {
        // X11 rejects zero-sized windows; CString rejects interior NULs
        if width == 0 || height == 0 {
            return Err(Error::InvalidSize);
        }

        // TODO: offer better error message here.
        let title = CString::new(title).map_err(|_| Error::InvalidTitle)?;
        let display = unsafe { XOpenDisplay(std::ptr::null()) };

        if display.is_null() {
            return Err(Error::NoDisplay);
        }

        let (window, wm_delete) = unsafe {
            let root = XDefaultRootWindow(display);
            let window = XCreateSimpleWindow(display, root, 0, 0, width, height, 0, 0, 0);
            XStoreName(display, window, title.as_ptr());
            let mut wm_delete = XInternAtom(display, c"WM_DELETE_WINDOW".as_ptr(), 0);
            XSetWMProtocols(display, window, &mut wm_delete, 1);
            XSelectInput(display, window, EVENT_MASK);

            // Repeats arrive as extra presses, with no fake releases
            XkbSetDetectableAutoRepeat(display, 1, std::ptr::null_mut());
            XMapWindow(display, window);
            XFlush(display);

            (window, wm_delete)
        };

        Ok(Self {
            display,
            window,
            wm_delete,
            width,
            height,
        })
    }

    pub fn poll_event(&mut self) -> Option<Event> {
        // XPending returns the number of queued events without blocking
        if unsafe { XPending(self.display) } > 0 {
            Some(self.wait_event())
        } else {
            None
        }
    }

    fn wait_event(&mut self) -> Event {
        unsafe {
            let mut event = XEvent { pad: [0; 24] };
            XNextEvent(self.display, &mut event);

            match event.kind {
                KEY_PRESS => Event::KeyPressed {
                    key: translate_key(&mut event.input),
                },
                KEY_RELEASE => Event::KeyReleased {
                    key: translate_key(&mut event.input),
                },
                BUTTON_PRESS => match event.input.detail {
                    4 => Event::MouseScrolled { dx: 0, dy: 1 },
                    5 => Event::MouseScrolled { dx: 0, dy: -1 },
                    6 => Event::MouseScrolled { dx: -1, dy: 0 },
                    7 => Event::MouseScrolled { dx: 1, dy: 0 },
                    button => Event::MousePressed {
                        button: translate_button(button),
                        x: event.input.x,
                        y: event.input.y,
                    },
                },
                BUTTON_RELEASE => match event.input.detail {
                    // Each scroll step also sends a release, which we ignore.
                    4..=7 => Event::Other,
                    button => Event::MouseReleased {
                        button: translate_button(button),
                        x: event.input.x,
                        y: event.input.y,
                    },
                },
                MOTION_NOTIFY => Event::MouseMoved {
                    x: event.input.x,
                    y: event.input.y,
                },
                CONFIGURE_NOTIFY => {
                    let width = event.configure.width as u32;
                    let height = event.configure.height as u32;
                    if (width, height) == (self.width, self.height) {
                        Event::Other // Moved or restacked, same size.
                    } else {
                        (self.width, self.height) = (width, height);
                        Event::Resized { width, height }
                    }
                }
                CLIENT_MESSAGE if event.client_message.data[0] as c_ulong == self.wm_delete => {
                    Event::CloseRequested
                }
                FOCUS_IN => Event::FocusGained,
                FOCUS_OUT => Event::FocusLost,
                _ => Event::Other,
            }
        }
    }

    /// Pixels are 0x00RRGGBB, row by row from the top left.
    pub fn present(&mut self, pixels: &[u32], width: u32, height: u32) {
        assert_eq!(pixels.len(), width as usize * height as usize);
        unsafe {
            let screen = XDefaultScreen(self.display);
            let image = XCreateImage(
                self.display,
                XDefaultVisual(self.display, screen),
                XDefaultDepth(self.display, screen) as c_uint,
                Z_PIXMAP,
                0,
                pixels.as_ptr() as *mut c_char, // XPutImage only reads it
                width,
                height,
                32,
                0,
            );

            assert!(!image.is_null(), "XCreateImage failed.");

            let gc = XDefaultGC(self.display, screen);
            XPutImage(
                self.display,
                self.window,
                gc,
                image,
                0,
                0,
                0,
                0,
                width,
                height,
            );

            // Frees only the XImage struct; The pixels still belong to Rust.
            // (XDestroyImage would try to free them too.)
            XFree(image);
            XFlush(self.display);
        }
    }

    /// Returns the `RawHandle` containing display, window, and screen.
    pub fn raw_handle(&self) -> RawHandle {
        RawHandle::Xlib {
            display: self.display,
            window: self.window,
            screen: unsafe { XDefaultScreen(self.display) },
        }
    }

    /// Returns a tuple containing the width and height of the `Window`
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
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

fn translate_key(event: &mut XInputEvent) -> Key {
    // Index 0 gives the unshifted symbol for the current layout.
    let sym = unsafe { XLookupKeysym(event, 0) } as u32;
    match sym {
        0x20 => Key::Space,
        0x30..=0x39 | 0x61..=0x7a => Key::Char(sym as u8 as char),
        0xff08 => Key::Backspace,
        0xff09 => Key::Tab,
        0xffbe..=0xffc9 => Key::F((sym - 0xffbe + 1) as u8),
        // Left and right variants
        0xffe1 | 0xffe2 => Key::Shift,
        0xffe3 | 0xffe4 => Key::Control,
        0xffe9 | 0xffea => Key::Alt,
        0xff0d => Key::Enter,
        0xff1b => Key::Escape,
        0xff51 => Key::Left,
        0xff52 => Key::Up,
        0xff53 => Key::Right,
        0xff54 => Key::Down,
        _ => Key::Unknown(sym),
    }
}

fn translate_button(button: c_uint) -> MouseButton {
    match button {
        1 => MouseButton::Left,
        2 => MouseButton::Middle,
        3 => MouseButton::Right,
        other => MouseButton::Other(other),
    }
}
