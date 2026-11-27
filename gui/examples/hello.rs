use protoos_gui::{
    app::{Action, Application},
    event::Event,
    geometry::{Point, Rect},
    renderer::{PixelFormat, Surface},
    theme::Theme,
};
fn main() {
    let mut pixels = vec![0; 480 * 320 * 3];
    let mut surface = Surface::new(&mut pixels, 480, 320, 480 * 3, PixelFormat::Rgb888).unwrap();
    let mut app = Application::<4>::new(
        "org.protoos.hello",
        "Hello ProtoOS",
        Rect::new(20, 20, 420, 260),
    )
    .unwrap();
    app.label("Welcome to ProtoOS").unwrap();
    app.button(1, "Close").unwrap();
    app.render(&mut surface, Theme::BLUE);
    let button = app.widget_bounds(1, Theme::BLUE);
    let p = Point {
        x: button.x + 2,
        y: button.y + 2,
    };
    app.handle(
        Event::PointerButton {
            position: p,
            pressed: true,
        },
        Theme::BLUE,
    );
    assert_eq!(
        app.handle(
            Event::PointerButton {
                position: p,
                pressed: false
            },
            Theme::BLUE
        ),
        Some(Action::Activate(1))
    );
    println!(
        "Hello ProtoOS rendered; button activation dispatched without an application message pump."
    );
}
