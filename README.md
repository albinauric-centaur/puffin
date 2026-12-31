<p align="center">
    <img src="assets/puffin_logo.png" alt="Project logo" width="200">
</p>

# Puffin

A small windowing library written in Rust with minimal dependencies.

## Features

- Support for Linux (X11) and 64-bit Windows (Win32)
- Events: keyboard, mouse, focus, and resize 
- Provides software framebuffer for presentation 
- Exposes raw native handles for hardware rendering

This library will function on applications using Wayland via compatibility layer. Native Wayland is not yet supported.

## Building

On Debian or Ubuntu, install the X11 development files first:

```sh
sudo apt install libx11-dev
```

Then run the example:

```sh
cargo run --example puffin
```
