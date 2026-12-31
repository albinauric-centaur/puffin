use puffin::{Event, Key, Window};
use std::{thread, time::Duration};

fn main() {
    let mut window = Window::new().expect("Can't open window.");

    'running: loop {
        // Handle everything that is queued.
        while let Some(event) = window.poll_event() {
            match event {
                Event::CloseRequested | Event::KeyPressed { key: Key::Escape } => break 'running,
                event => println!("{event:?}"),
            }
        }

        thread::sleep(Duration::from_millis(16));
    }
}
