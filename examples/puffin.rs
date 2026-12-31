fn main() {
    let mut window = puffin::Window::new().expect("Can't open window.");
    loop {
        match window.wait_event() {
            puffin::Event::CloseRequested => break,
            puffin::Event::KeyPressed {
                key: puffin::Key::Escape,
            } => break,
            event => println!("{event:?}"),
        }
    }
}
