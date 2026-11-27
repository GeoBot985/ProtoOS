use protoos_gui::{
    geometry::Rect,
    renderer::{Color, PixelFormat, Surface},
    theme::Theme,
};
fn draw(surface: &mut Surface<'_>, bounds: Rect) {
    surface.fill_rect(bounds, Color::rgb(236, 243, 248));
    let center_x = bounds.x + bounds.width as i32 / 2;
    let center_y = bounds.y + bounds.height as i32 / 2;
    surface.stroke_rect(
        Rect::new(center_x - 46, center_y - 30, 92, 60),
        3,
        Color::rgb(35, 110, 160),
    );
    surface.fill_rect(
        Rect::new(center_x - 18, center_y - 12, 36, 24),
        Color::rgb(235, 162, 55),
    );
    surface.text(
        bounds.x + 8,
        bounds.y + 8,
        "CUSTOM CANVAS",
        Color::rgb(30, 50, 65),
    );
}
fn main() {
    let mut pixels = vec![0; 360 * 240 * 3];
    let mut surface = Surface::new(&mut pixels, 360, 240, 1080, PixelFormat::Rgb888).unwrap();
    surface.clear(Theme::CLASSIC.desktop);
    draw(&mut surface, Rect::new(20, 20, 320, 200));
    println!("Custom drawing uses the same bounded software surface.");
}
