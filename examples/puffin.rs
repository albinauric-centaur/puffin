use puffin::{Event, Key, Window};

fn main() {
    let mut window = Window::new("Puffin Café 窓", 800, 600).expect("Can't open window.");

    let mut fullscreen = false;
    loop {
        let event = window.wait_event();
        println!("{event:?}");

        match event {
            Event::CloseRequested => break,
            Event::KeyPressed { key: Key::Space } | Event::RedrawRequested => {
                let (width, height) = window.size();
                let pixels = vec![0x00_33_66_99; width as usize * height as usize];
                window.present(&pixels, width, height);
            }
            Event::KeyPressed { key: Key::F(11) } => {
                fullscreen = !fullscreen;
                window.set_fullscreen(fullscreen);
            }
            _ => {}
        }
    }
}
