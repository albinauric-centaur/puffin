<p align="center">
    <img src="assets/puffin_logo.png" alt="Project logo" width="200">
</p>

# Puffin

A lightweight, dependency-free windowing library for Rust.

Puffin creates native windows, delivers input events and presents a software framebuffer or native window
handles for hardware-accelerated rendering.

## Features

- **Native backends:** X11 on Linux, Win32 on Windows
- **Input:** keyboard, mouse, scrolling, focus, and Unicode text
- **Rendering:** software framebuffer, plus native handles for hardware APIs
- **Window control:** titles, fullscreen and cursor visibility
- **No crate dependencies**

## Platform Support

| Platform | Status |
| --- | --- |
| Linux (X11) | Supported |
| Linux (Wayland) | Not Yet Implemented |
| Windows (64-bit) | Supported |
| MacOS | Not Supported |

## Installation

```toml
[dependencies]
puffin = { git = "https://github.com/albinauric-centaur/puffin" }
```

On Debian or Ubuntu, building requires the X11 and Wayland development files:

```sh
sudo apt install libx11-dev libwayland-dev
```

## Quick Start

```rust
use puffin::{Event, Window};
use std::{thread, time::Duration};

fn main() -> Result<(), puffin::Error> {
    let mut window = Window::new("puffin example", 800, 600)?;
    let mut pixels = Vec::new();

    'running: loop {
        while let Some(event) = window.poll_event() {
            if event == Event::CloseRequested {
                break 'running;
            }
        }

        let (width, height) = window.size();
        pixels.resize(width as usize * height as usize, 0x0033_6699);
        window.present(&pixels, width, height);
        thread::sleep(Duration::from_millis(16));
    }

    Ok(())
}
```

Pixels use the `0x00RRGGBB` format, stored row by row from the top left.

## Documentation

```sh
cargo doc --open
```

## Limitations

- X11 assumes 24-bit TrueColor display.
- On X11, creating a window sets the process's `LC_CTYPE` locale.
- On Windows, `poll_event` may not return while a window is being dragged or resized.
