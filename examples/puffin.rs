use puffin::{Event, Key, MouseButton, Window};
use std::{thread, time::Duration};

fn main() {
    let mut window = Window::new("Puffin Example Window", 800, 600).expect("Can't open window.");
    let mut pixels = Vec::new();

    'running: loop {
        // Handle everything that is queued.
        while let Some(event) = window.poll_event() {
            match event {
                Event::CloseRequested | Event::KeyPressed { key: Key::Escape } => break 'running,
                Event::MousePressed {
                    button: MouseButton::Left,
                    x: 400,
                    y: 300,
                } => break 'running,
                event => println!("{event:?}"),
            }
        }

        let (width, height) = window.size();
        pixels.resize(width as usize * height as usize, 0);
        pixels.fill(0x780606);
        window.present(&pixels, width, height);
        thread::sleep(Duration::from_millis(16));
    }
}
