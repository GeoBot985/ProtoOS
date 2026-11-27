use protoos_gui::{
    app::{Action, Application},
    event::{Event, Key},
    geometry::Rect,
    renderer::{PixelFormat, Surface},
    theme::Theme,
};
fn main() {
    let mut pixels = vec![0; 560 * 360 * 3];
    let mut surface = Surface::new(&mut pixels, 560, 360, 560 * 3, PixelFormat::Rgb888).unwrap();
    let mut app = Application::<4>::new(
        "org.protoos.editor",
        "ProtoOS Notes",
        Rect::new(16, 16, 520, 320),
    )
    .unwrap();
    app.text_input(10, "Type a note...").unwrap();
    app.button(11, "Save note").unwrap();
    app.render(&mut surface, Theme::CLASSIC);
    app.handle(
        Event::Key {
            key: Key::Tab,
            pressed: true,
        },
        Theme::CLASSIC,
    );
    assert_eq!(
        app.handle(
            Event::Key {
                key: Key::Character('N'),
                pressed: true
            },
            Theme::CLASSIC
        ),
        Some(Action::TextChanged(10))
    );
    println!(
        "Text-input reference view rendered; user text stays in app state; file I/O is intentionally absent."
    );
}
