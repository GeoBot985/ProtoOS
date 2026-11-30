use protoos_gui::{
    app::draw_button,
    geometry::Rect,
    layout::grid,
    renderer::{Color, PixelFormat, Surface},
    theme::{Theme, VisualState},
};
fn main() {
    let mut pixels = vec![0; 420 * 360 * 3];
    let mut surface = Surface::new(&mut pixels, 420, 360, 420 * 3, PixelFormat::Rgb888).unwrap();
    let theme = Theme::BLUE;
    surface.clear(theme.desktop);
    let window = Rect::new(24, 24, 372, 312);
    surface.fill_rect(window, theme.frame);
    surface.fill_rect(Rect::new(26, 26, 368, 308), theme.window);
    surface.fill_rect(Rect::new(26, 26, 368, 34), theme.title_active);
    surface.text(38, 39, "CALCULATOR", Color::WHITE);
    surface.fill_rect(Rect::new(44, 80, 330, 42), Color::WHITE);
    surface.text(58, 96, "0", theme.text);
    let mut cells = [Rect::default(); 16];
    grid(Rect::new(44, 142, 330, 166), 4, 4, 6, &mut cells).unwrap();
    for (i, r) in cells.iter().enumerate() {
        let label = match i {
            0 => "7",
            1 => "8",
            2 => "9",
            3 => "/",
            4 => "4",
            5 => "5",
            6 => "6",
            7 => "*",
            8 => "1",
            9 => "2",
            10 => "3",
            11 => "-",
            12 => "0",
            13 => ".",
            14 => "=",
            _ => "+",
        };
        draw_button(&mut surface, *r, label, theme, VisualState::Normal)
    }
    println!("Calculator grid rendered: 16 controls, one application-owned display state.");
}
