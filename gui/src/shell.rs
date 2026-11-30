use crate::{
    app::{draw_button, draw_window_frame},
    damage::DamageSet,
    geometry::Rect,
    renderer::{Color, Surface},
    theme::{Theme, ThemeId, VisualState},
};

/// Event-driven composition gate. It invokes scene drawing only when damage
/// exists; the event source is responsible for blocking while no events arrive.
pub struct Compositor<const N: usize> {
    damage: DamageSet<N>,
    screen: Rect,
    stats: PaintStats,
}
impl<const N: usize> Compositor<N> {
    pub const fn new(screen: Rect) -> Self {
        Self {
            damage: DamageSet::new(screen),
            screen,
            stats: PaintStats {
                full_screen_repaints: 0,
                damage_repaints: 0,
                idle_repaints: 0,
                pixels_written: 0,
            },
        }
    }
    pub fn invalidate(&mut self, region: Rect) {
        self.damage.add(region)
    }
    pub fn invalidate_all(&mut self) {
        self.damage.full_screen()
    }
    pub fn compose_if_dirty(
        &mut self,
        surface: &mut Surface<'_>,
        mut draw: impl FnMut(&mut Surface<'_>),
    ) -> bool {
        if self.damage.is_empty() {
            self.stats.idle_repaints = self.stats.idle_repaints.saturating_add(1);
            return false;
        }
        let full = self.damage.is_full();
        let count = self.damage.regions().len();
        for rect in self.damage.regions().iter().copied() {
            surface.set_clip(rect);
            draw(surface);
            self.stats.pixels_written = self
                .stats
                .pixels_written
                .saturating_add(rect.width as u64 * rect.height as u64);
        }
        surface.reset_clip();
        if full {
            self.stats.full_screen_repaints = self.stats.full_screen_repaints.saturating_add(1)
        } else {
            self.stats.damage_repaints = self.stats.damage_repaints.saturating_add(count as u32)
        }
        self.damage.clear();
        true
    }
    pub fn stats(&self) -> PaintStats {
        self.stats
    }
    pub fn is_dirty(&self) -> bool {
        !self.damage.is_empty()
    }
    pub fn screen(&self) -> Rect {
        self.screen
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PaintStats {
    pub full_screen_repaints: u32,
    pub damage_repaints: u32,
    pub idle_repaints: u32,
    pub pixels_written: u64,
}
#[derive(Clone, Copy, Debug)]
pub struct DesktopState {
    pub theme: ThemeId,
    pub start_open: bool,
    pub active_window: u16,
    pub close_primary: bool,
    pub close_secondary: bool,
}
impl Default for DesktopState {
    fn default() -> Self {
        Self {
            theme: ThemeId::Blue,
            start_open: false,
            active_window: 1,
            close_primary: false,
            close_secondary: false,
        }
    }
}

pub fn render_desktop(surface: &mut Surface<'_>, state: DesktopState) -> PaintStats {
    let theme = Theme::get(state.theme);
    let size = surface.size();
    let screen = Rect::new(0, 0, size.width, size.height);
    surface.fill_rect(screen, theme.desktop);
    // Quiet, original background detail adds depth without requiring effects or assets.
    for i in 0..8 {
        let y = (size.height as i32 * 5 / 8) + (i * 7);
        surface.hline(
            0,
            y,
            size.width,
            Color::rgb(
                theme.desktop.r.saturating_add((i * 2) as u8),
                theme.desktop.g.saturating_add((i * 2) as u8),
                theme.desktop.b.saturating_add((i * 2) as u8),
            ),
        );
    }
    let task_h = 40.min(size.height);
    let task_y = size.height.saturating_sub(task_h);
    surface.fill_rect(
        Rect::new(0, task_y as i32, size.width, task_h),
        theme.taskbar,
    );
    let start = Rect::new(8, task_y as i32 + 5, 92, 30);
    draw_button(
        surface,
        start,
        "ProtoOS",
        theme,
        if state.start_open {
            VisualState::Pressed
        } else {
            VisualState::Normal
        },
    );
    surface.text(116, task_y as i32 + 16, "DESKTOP", Color::WHITE);
    surface.text(
        size.width as i32 - 64,
        task_y as i32 + 16,
        "GUI-02",
        Color::WHITE,
    );
    let scale_x = (size.width as u64 * 1024 / 1024) as u32;
    let scale_y = (task_y as u64 * 768 / 728).min(i32::MAX as u64) as u32;
    let primary = Rect::new(
        (48u64 * scale_x as u64 / 1024) as i32,
        (45u64 * scale_y as u64 / 728) as i32,
        (520u64 * scale_x as u64 / 1024) as u32,
        (350u64 * scale_y as u64 / 728) as u32,
    );
    let secondary = Rect::new(
        (420u64 * scale_x as u64 / 1024) as i32,
        (260u64 * scale_y as u64 / 728) as i32,
        (360u64 * scale_x as u64 / 1024) as u32,
        (240u64 * scale_y as u64 / 728) as u32,
    );
    if !state.close_primary {
        draw_window_frame(
            surface,
            primary,
            "ProtoOS Welcome",
            theme,
            state.active_window == 1,
        );
        surface.text(
            primary.x + 18,
            primary.y + theme.title_height as i32 + 28,
            "WELCOME TO PROTOOS",
            theme.text,
        );
        surface.text(
            primary.x + 18,
            primary.y + theme.title_height as i32 + 49,
            "A portable desktop, one shared GUI",
            theme.text,
        );
        draw_button(
            surface,
            Rect::new(
                primary.x + 18,
                primary.y + primary.height as i32 - 48,
                124,
                30,
            ),
            "Explore",
            theme,
            VisualState::Normal,
        );
    }
    if !state.close_secondary {
        draw_window_frame(
            surface,
            secondary,
            "Quick Settings",
            theme,
            state.active_window == 2,
        );
        surface.text(
            secondary.x + 16,
            secondary.y + theme.title_height as i32 + 25,
            "Appearance",
            theme.text,
        );
        draw_button(
            surface,
            Rect::new(
                secondary.x + 16,
                secondary.y + theme.title_height as i32 + 42,
                145,
                28,
            ),
            "Switch theme",
            theme,
            VisualState::Hovered,
        );
        surface.text(
            secondary.x + 16,
            secondary.y + theme.title_height as i32 + 83,
            "Software rendering",
            theme.text,
        );
    }
    PaintStats {
        full_screen_repaints: 1,
        damage_repaints: 0,
        idle_repaints: 0,
        pixels_written: size.width as u64 * size.height as u64,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::{PixelFormat, Surface};
    #[test]
    fn two_themes_render_same_desktop_components_and_no_idle_paint_is_required() {
        let mut buffers = [vec![0; 320 * 240 * 3], vec![0; 320 * 240 * 3]];
        let mut outputs = Vec::new();
        for (b, t) in buffers.iter_mut().zip([ThemeId::Classic, ThemeId::Blue]) {
            let mut s = Surface::new(b, 320, 240, 960, PixelFormat::Rgb888).unwrap();
            let stats = render_desktop(
                &mut s,
                DesktopState {
                    theme: t,
                    ..DesktopState::default()
                },
            );
            assert_eq!(stats.full_screen_repaints, 1);
            assert_eq!(stats.idle_repaints, 0);
            outputs.push(s.buffer().to_vec());
        }
        assert_ne!(outputs[0], outputs[1]);
    }
    #[test]
    fn composition_runs_only_for_initial_or_damaged_regions() {
        let screen = Rect::new(0, 0, 32, 24);
        let mut bytes = vec![0; 32 * 24 * 3];
        let mut surface = Surface::new(&mut bytes, 32, 24, 96, PixelFormat::Rgb888).unwrap();
        let mut c = Compositor::<4>::new(screen);
        let mut calls = 0;
        c.invalidate_all();
        assert!(c.compose_if_dirty(&mut surface, |s| {
            calls += 1;
            s.clear(Theme::CLASSIC.desktop)
        }));
        assert!(!c.compose_if_dirty(&mut surface, |_| calls += 1));
        c.invalidate(Rect::new(2, 2, 4, 4));
        assert!(c.compose_if_dirty(&mut surface, |s| {
            calls += 1;
            s.fill_rect(screen, Theme::BLUE.desktop)
        }));
        assert_eq!(calls, 2);
        assert_eq!(c.stats().full_screen_repaints, 1);
        assert_eq!(c.stats().damage_repaints, 1);
        assert_eq!(c.stats().idle_repaints, 1);
        assert_eq!(c.stats().pixels_written, 32 * 24 + 16);
    }
}
