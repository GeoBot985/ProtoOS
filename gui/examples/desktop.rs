use protoos_gui::{
    renderer::{PixelFormat, Surface},
    shell::{DesktopState, render_desktop},
    theme::ThemeId,
};
fn main() {
    let width = 1024u32;
    let height = 768u32;
    let mut pixels = vec![0; (width * height * 3) as usize];
    let mut surface = Surface::new(
        &mut pixels,
        width,
        height,
        width as usize * 3,
        PixelFormat::Rgb888,
    )
    .unwrap();
    let stats = render_desktop(
        &mut surface,
        DesktopState {
            theme: ThemeId::Blue,
            ..DesktopState::default()
        },
    );
    let mut out = std::io::BufWriter::new(std::fs::File::create("desktop.ppm").unwrap());
    use std::io::Write;
    write!(out, "P6\n{} {}\n255\n", width, height).unwrap();
    out.write_all(surface.buffer()).unwrap();
    println!(
        "rendered {}x{}; full={} damage={} idle={}",
        width, height, stats.full_screen_repaints, stats.damage_repaints, stats.idle_repaints
    );
}
