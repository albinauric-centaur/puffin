//! X11 backend
//!
//! # Assumptions
//! - Foreign function declarations must match X11 headers. Rust can't check this.
//! - The default visual is 24-bit TrueColor.
//! - `XInitThreads` is never called, so this implementation is not currently thread-safe.
//! - Each window owns its own display connection, so every event read from it is treated as beloning to that window.
//! - Xlib's default error handler is in place, which exits the process.

use std::collections::VecDeque;
use std::ffi::{CStr, CString, c_char, c_int, c_long, c_uint, c_ulong, c_void};

use crate::{Error, Event, Key, MouseButton, RawHandle};

// Event type codes from `X11/X.h`.
const LC_CTYPE: c_int = 0;
const KEY_PRESS: c_int = 2;
const KEY_RELEASE: c_int = 3;
const BUTTON_PRESS: c_int = 4;
const BUTTON_RELEASE: c_int = 5;
const MOTION_NOTIFY: c_int = 6;
const IM_STYLE: c_ulong = 0x0008 | 0x0400;
const FOCUS_IN: c_int = 9;
const FOCUS_OUT: c_int = 10;
const EXPOSE: c_int = 12;
const CONFIGURE_NOTIFY: c_int = 22;
const CLIENT_MESSAGE: c_int = 33;

/// Events to subscribe to. In bit order: key press(0), key release (1),
/// button press (2), button release (3), cursor motion (6), exposure (15),
/// structure changes (17) and focus changes (21).
/// The close button is requested separately through `XSetWMProtocols`.
const EVENT_MASK: c_long =
    (1 << 0) | (1 << 1) | (1 << 2) | (1 << 3) | (1 << 6) | (1 << 15) | (1 << 17) | (1 << 21);

/// `XImage` format with whole pixels stored together.
const Z_PIXMAP: c_int = 2;

unsafe extern "C" {
    fn setlocale(category: c_int, locale: *const c_char) -> *mut c_char;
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
    fn XChangeProperty(
        display: *mut c_void,
        window: c_ulong,
        property: c_ulong,
        kind: c_ulong,
        format: c_int,
        mode: c_int,
        data: *const u8,
        count: c_int,
    ) -> c_int;
    fn XSetLocaleModifiers(modifiers: *const c_char) -> *mut c_char;
    fn XOpenIM(
        display: *mut c_void,
        db: *mut c_void,
        name: *mut c_char,
        class: *mut c_char,
    ) -> *mut c_void;
    fn XCloseIM(im: *mut c_void) -> c_int;
    fn XCreateIC(im: *mut c_void, ...) -> *mut c_void;
    fn XDestroyIC(ic: *mut c_void);
    fn XSetICFocus(ic: *mut c_void);
    fn XUnsetICFocus(ic: *mut c_void);
    fn XFilterEvent(event: *mut XEvent, window: c_ulong) -> c_int;
    fn Xutf8LookupString(
        ic: *mut c_void,
        event: *mut XInputEvent,
        buffer: *mut c_char,
        bytes: c_int,
        keysym: *mut c_ulong,
        status: *mut c_int,
    ) -> c_int;
    fn XSendEvent(
        display: *mut c_void,
        window: c_ulong,
        propagate: c_int,
        mask: c_long,
        event: *mut XEvent,
    ) -> c_int;
}

/// Sent by the window manager, here to report a close request.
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

/// Stands in for `XKeyEvent` and `XButtonEvent`, which share a layout.
/// Also used to read `x` and `y` from `XMotionEvent`, whose layout
/// matches through `state`.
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

/// Reports a change to the window's position, size of stacking.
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

/// Partial version of Xlib's `XEvent`. `kind` is the first field of every event
/// and states which other member is valid. `pad` keeps the unions as large as
/// its C counterpart, since Xlib may write any event into it.
#[repr(C)]
union XEvent {
    kind: c_int,
    input: XInputEvent,
    configure: XConfigureEvent,
    client_message: XClientMessageEvent,
    pad: [c_long; 24], // Xlib writes up to this size.
}

/// One X window and the display connection that owns it.
/// `display` is non-null from construction until drop.
pub struct X11Window {
    display: *mut c_void,
    window: c_ulong,
    /// Atom identifying a close request in a client message.
    wm_delete: c_ulong,
    /// Last known width, used to filter out moves in `ConfigureNotify`.
    width: u32,
    /// Last known height, used to filter out moves in `ConfigureNotify`.
    height: u32,
    im: *mut c_void,
    ic: *mut c_void,
    pending: VecDeque<Event>,
}

impl X11Window {
    /// Connects to the display named by `DISPLAY`, then creates and shows a window.
    pub fn new(title: &str, width: u32, height: u32) -> Result<Self, Error> {
        // X11 rejects zero-sized windows; CString rejects interior NULs
        if width == 0 || height == 0 {
            return Err(Error::InvalidSize);
        }

        let title = CString::new(title).map_err(|_| Error::InvalidTitle)?;
        let display = unsafe { XOpenDisplay(std::ptr::null()) };

        if display.is_null() {
            return Err(Error::NoDisplay);
        }

        let (window, wm_delete) = unsafe {
            let root = XDefaultRootWindow(display);
            let window = XCreateSimpleWindow(display, root, 0, 0, width, height, 0, 0, 0);

            apply_title(display, window, &title);

            let mut wm_delete = XInternAtom(display, c"WM_DELETE_WINDOW".as_ptr(), 0);
            XSetWMProtocols(display, window, &mut wm_delete, 1);
            XSelectInput(display, window, EVENT_MASK);

            // Repeats arrive as extra presses, with no fake releases
            XkbSetDetectableAutoRepeat(display, 1, std::ptr::null_mut());
            XMapWindow(display, window);
            XFlush(display);

            (window, wm_delete)
        };

        let (im, ic) = unsafe {
            setlocale(LC_CTYPE, c"".as_ptr());
            XSetLocaleModifiers(c"".as_ptr());

            let null = std::ptr::null_mut();
            let im = XOpenIM(display, null, std::ptr::null_mut(), std::ptr::null_mut());
            let ic = if im.is_null() {
                std::ptr::null_mut()
            } else {
                XCreateIC(
                    im,
                    c"inputStyle".as_ptr(),
                    IM_STYLE,
                    c"clientWindow".as_ptr(),
                    window,
                    c"focusWindow".as_ptr(),
                    window,
                    std::ptr::null_mut::<c_void>(),
                )
            };

            (im, ic)
        };

        Ok(Self {
            display,
            window,
            wm_delete,
            width,
            height,
            im,
            ic,
            pending: VecDeque::new(),
        })
    }

    /// Handles one queued event without blocking. May return `Some(Event::Other)` for events that
    /// aren't translated.
    pub fn poll_event(&mut self) -> Option<Event> {
        if !self.pending.is_empty() || unsafe { XPending(self.display) } > 0 {
            Some(self.wait_event())
        } else {
            None
        }
    }

    /// Blocks for one X event and translates it.
    pub fn wait_event(&mut self) -> Event {
        if let Some(event) = self.pending.pop_front() {
            return event;
        }

        unsafe {
            let mut event = XEvent { pad: [0; 24] };
            XNextEvent(self.display, &mut event);

            // The input method may consume events, e.g. dead keys.
            if XFilterEvent(&mut event, 0) != 0 {
                return Event::Other;
            }

            if event.kind == KEY_PRESS {
                self.queue_text(&mut event.input);

                // Keycode 0 means the event only carries composed text.
                if event.input.detail == 0 {
                    return self.pending.pop_front().unwrap_or(Event::Other);
                }
            }

            // SAFETY: each union member read below matches `event.kind`.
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
                FOCUS_IN => {
                    if !self.ic.is_null() {
                        XSetICFocus(self.ic);
                    }

                    Event::FocusGained
                }
                FOCUS_OUT => {
                    if !self.ic.is_null() {
                        XUnsetICFocus(self.ic);
                    }

                    Event::FocusLost
                }
                EXPOSE => Event::RedrawRequested,
                _ => Event::Other,
            }
        }
    }

    /// Pixels are 0x00RRGGBB, row by row from the top left.
    pub fn present(&mut self, pixels: &[u32], width: u32, height: u32) {
        // SAFETY: this check ensures that Xlib stays within `pixels`, and
        // `XPutImage` only reads from it.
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

    /// Returns the last known size as `(width, height)`. It updates when the
    /// resize event is read.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn set_title(&mut self, title: &str) -> Result<(), Error> {
        let title = CString::new(title).map_err(|_| Error::InvalidTitle)?;
        unsafe {
            apply_title(self.display, self.window, &title);
            XFlush(self.display);
        }

        Ok(())
    }

    /// Queues a `TextInput` for each character this key press typed.
    fn queue_text(&mut self, event: &mut XInputEvent) {
        if self.ic.is_null() {
            return;
        }

        let mut buffer = vec![0u8; 64];
        let (mut keysym, mut status) = (0, 0);
        let mut lookup = |buffer: &mut Vec<u8>, status: &mut c_int| unsafe {
            Xutf8LookupString(
                self.ic,
                event,
                buffer.as_mut_ptr().cast(),
                buffer.len() as c_int,
                &mut keysym,
                status,
            )
        };

        let mut len = lookup(&mut buffer, &mut status);
        if status == -1 {
            // Buffer too small. len is the size needed.
            buffer.resize(len as usize, 0);
            len = lookup(&mut buffer, &mut status);
        }

        if status == 2 || status == 4 {
            let text = String::from_utf8_lossy(&buffer[..len as usize]);
            let chars = text.chars().filter(|c| !c.is_control());
            self.pending.extend(chars.map(Event::TextInput));
        }
    }

    pub fn set_fullscreen(&mut self, fullscreen: bool) {
        unsafe {
            let state = XInternAtom(self.display, c"_NET_WM_STATE".as_ptr(), 0);
            let full = XInternAtom(self.display, c"_NET_WM_STATE_FULLSCREEN".as_ptr(), 0);
            let mut event = XEvent { pad: [0; 24] };

            event.client_message = XClientMessageEvent {
                kind: CLIENT_MESSAGE,
                serial: 0,
                send_event: 1,
                display: self.display,
                window: self.window,
                message_type: state,
                format: 32,
                data: [fullscreen as c_long, full as c_long, 0, 1, 0],
            };

            // Window manager lsitens for this on the root window
            let root = XDefaultRootWindow(self.display);
            XSendEvent(self.display, root, 0, (1 << 19) | (1 << 20), &mut event);
            XFlush(self.display);
        }
    }
}

impl Drop for X11Window {
    fn drop(&mut self) {
        unsafe {
            if !self.ic.is_null() {
                XDestroyIC(self.ic);
            }

            if !self.im.is_null() {
                XCloseIM(self.im);
            }

            XDestroyWindow(self.display, self.window);
            XCloseDisplay(self.display);
        }
    }
}

/// Maps a key event to a `Key`, ignoring Shift and other modifiers.
fn translate_key(event: &mut XInputEvent) -> Key {
    // Index 0 gives the unshifted symbol for the current layout.
    let sym = unsafe { XLookupKeysym(event, 0) } as u32;
    keysym_to_key(sym)
}

fn keysym_to_key(sym: u32) -> Key {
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
        0xff50 => Key::Home,
        0xff51 => Key::Left,
        0xff52 => Key::Up,
        0xff53 => Key::Right,
        0xff54 => Key::Down,
        0xff55 => Key::PageUp,
        0xff56 => Key::PageDown,
        0xff57 => Key::End,
        0xff63 => Key::Insert,
        0xffff => Key::Delete,
        _ => Key::Unknown(sym),
    }
}

/// Maps X11 button numbers. Scroll buttons (4-7) are handled by the caller.
fn translate_button(button: c_uint) -> MouseButton {
    match button {
        1 => MouseButton::Left,
        2 => MouseButton::Middle,
        3 => MouseButton::Right,
        other => MouseButton::Other(other),
    }
}

/// Sets both the legacy and UTF-8 window titles.
///
/// # Safety
/// `display` and `window` must be valid.
unsafe fn apply_title(display: *mut c_void, window: c_ulong, title: &CStr) {
    let bytes = title.to_bytes();
    unsafe {
        XStoreName(display, window, title.as_ptr());
        let name = XInternAtom(display, c"_NET_WM_NAME".as_ptr(), 0);
        let utf8 = XInternAtom(display, c"UTF8_STRING".as_ptr(), 0);
        XChangeProperty(
            display,
            window,
            name,
            utf8,
            8,
            0,
            bytes.as_ptr(),
            bytes.len() as c_int,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_characters_and_function_keys() {
        assert_eq!(keysym_to_key(0x61), Key::Char('a'));
        assert_eq!(keysym_to_key(0xffbe), Key::F(1));
        assert_eq!(keysym_to_key(0xffc9), Key::F(12));
    }

    #[test]
    fn keeps_unknown_codes() {
        assert_eq!(keysym_to_key(0x1234), Key::Unknown(0x1234));
    }
}
