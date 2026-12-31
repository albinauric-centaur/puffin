fn main() {
    let mut window = puffin::Window::new().expect("Can't open window.");
    loop {
        match window.wait_event() {
            puffin::Event::CloseRequested => break,
            event => println!("{event:?}"),
        }
    }
}
