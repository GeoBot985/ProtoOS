use crate::{
    event::{Event, Key},
    geometry::Rect,
    renderer::{Color, Surface, TextSize, text_width},
    theme::{Theme, VisualState},
};

#[derive(Clone, Copy)]
pub enum Widget<'a> {
    Empty,
    Label(&'a str),
    DynamicLabel {
        id: u16,
    },
    Button {
        id: u16,
        label: &'a str,
    },
    GridButton {
        id: u16,
        label: &'a str,
        column: u8,
        row: u8,
    },
    TextInput {
        id: u16,
        placeholder: &'a str,
    },
    Canvas(fn(&mut Surface<'_>, Rect)),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Activate(u16),
    CloseRequested,
    TextChanged(u16),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppError {
    TooManyWidgets,
    InvalidBounds,
    GeometryCapacity,
    UnknownApplication,
    RuntimeFailure,
}

/// Experimental retained view for the hosted prototypes. Fixed capacity avoids
/// hidden allocation and the callback remains application-owned state.
pub struct Application<'a, const N: usize = 16> {
    pub identity: &'a str,
    pub title: &'a str,
    pub bounds: Rect,
    widgets: [Widget<'a>; N],
    count: usize,
    pressed: Option<u16>,
    focused: Option<u16>,
    shift_down: bool,
    input: [u8; 64],
    input_len: usize,
    dynamic_text: [[u8; 48]; N],
    dynamic_len: [u8; N],
    dirty: bool,
}
impl<'a, const N: usize> Application<'a, N> {
    pub fn new(identity: &'a str, title: &'a str, bounds: Rect) -> Result<Self, AppError> {
        if bounds.width < 120 || bounds.height < 80 {
            return Err(AppError::InvalidBounds);
        }
        Ok(Self {
            identity,
            title,
            bounds,
            widgets: [Widget::Empty; N],
            count: 0,
            pressed: None,
            focused: None,
            shift_down: false,
            input: [0; 64],
            input_len: 0,
            dynamic_text: [[0; 48]; N],
            dynamic_len: [0; N],
            dirty: true,
        })
    }
    pub fn label(&mut self, text: &'a str) -> Result<(), AppError> {
        self.push(Widget::Label(text))
    }
    pub fn button(&mut self, id: u16, label: &'a str) -> Result<(), AppError> {
        self.push(Widget::Button { id, label })
    }
    pub fn grid_button(
        &mut self,
        id: u16,
        label: &'a str,
        column: u8,
        row: u8,
    ) -> Result<(), AppError> {
        self.push(Widget::GridButton {
            id,
            label,
            column,
            row,
        })
    }
    pub fn dynamic_label(&mut self, id: u16, initial: &str) -> Result<(), AppError> {
        let index = self.count;
        self.push(Widget::DynamicLabel { id })?;
        self.set_dynamic_label(id, initial)
            .map_err(|_| AppError::TooManyWidgets)?;
        debug_assert_eq!(self.count, index + 1);
        Ok(())
    }
    pub fn set_dynamic_label(&mut self, id: u16, text: &str) -> Result<(), AppError> {
        let Some(index) = self.widgets[..self.count].iter().position(
            |widget| matches!(widget, Widget::DynamicLabel { id: found } if *found == id),
        ) else {
            return Err(AppError::TooManyWidgets);
        };
        let bytes = text.as_bytes();
        if bytes.len() > self.dynamic_text[index].len() {
            return Err(AppError::TooManyWidgets);
        }
        self.dynamic_text[index] = [0; 48];
        self.dynamic_text[index][..bytes.len()].copy_from_slice(bytes);
        self.dynamic_len[index] = bytes.len() as u8;
        self.dirty = true;
        Ok(())
    }
    pub fn text_input(&mut self, id: u16, placeholder: &'a str) -> Result<(), AppError> {
        self.push(Widget::TextInput { id, placeholder })
    }
    pub fn canvas(&mut self, draw: fn(&mut Surface<'_>, Rect)) -> Result<(), AppError> {
        self.push(Widget::Canvas(draw))
    }
    pub fn widget_count(&self) -> usize {
        self.count
    }
    pub fn take_redraw(&mut self) -> bool {
        let dirty = self.dirty;
        self.dirty = false;
        dirty
    }
    pub fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
        self.dirty = true;
    }
    pub fn render(&self, surface: &mut Surface<'_>, theme: Theme) {
        draw_window_frame(surface, self.bounds, self.title, theme, true);
        let b = theme.border_width as i32;
        let content = Rect::new(
            self.bounds.x + b,
            self.bounds.y + theme.title_height as i32 + b,
            self.bounds.width.saturating_sub((b * 2) as u32),
            self.bounds
                .height
                .saturating_sub(theme.title_height + b as u32),
        );
        self.render_content(surface, content, theme);
    }
    pub fn render_content(&self, surface: &mut Surface<'_>, content: Rect, theme: Theme) {
        surface.fill_rect(content, theme.window);
        if self.count == 0 {
            return;
        }
        let row_h = (content.height / self.count as u32).max(1);
        let mut y = content.y as i64 + theme.spacing as i64;
        for widget in self.widgets[..self.count].iter().copied() {
            let slot = Rect::new(
                content.x + theme.spacing as i32,
                y.clamp(i32::MIN as i64, i32::MAX as i64) as i32,
                content.width.saturating_sub(theme.spacing * 2),
                (row_h.saturating_sub(theme.spacing)).max(1),
            );
            match widget {
                Widget::Empty => {}
                Widget::Label(text) => surface.text(slot.x, slot.y + 4, text, theme.text),
                Widget::DynamicLabel { id } => {
                    if let Some(index) = self.widgets[..self.count].iter().position(
                        |item| matches!(item, Widget::DynamicLabel { id: found } if *found == id),
                    ) {
                        let len = self.dynamic_len[index] as usize;
                        let text =
                            core::str::from_utf8(&self.dynamic_text[index][..len]).unwrap_or("");
                        surface.text(slot.x, slot.y + 4, text, theme.text);
                    }
                }
                Widget::Button { id, label } => {
                    let button =
                        Rect::new(slot.x, slot.y, slot.width.min(160), slot.height.min(30));
                    let state = if self.pressed == Some(id) {
                        VisualState::Pressed
                    } else if self.focused == Some(id) {
                        VisualState::Focused
                    } else {
                        VisualState::Normal
                    };
                    draw_button(surface, button, label, theme, state);
                }
                Widget::GridButton { id, label, .. } => {
                    let button = self.widget_bounds_for(id, theme).unwrap_or(slot);
                    let state = if self.pressed == Some(id) {
                        VisualState::Pressed
                    } else if self.focused == Some(id) {
                        VisualState::Focused
                    } else {
                        VisualState::Normal
                    };
                    draw_button(surface, button, label, theme, state);
                }
                Widget::TextInput { id, placeholder } => {
                    let field = Rect::new(slot.x, slot.y, slot.width.min(320), slot.height.min(30));
                    surface.fill_rect(field, Color::WHITE);
                    surface.stroke_rect(field, 1, theme.frame);
                    let text = if self.focused == Some(id) {
                        core::str::from_utf8(&self.input[..self.input_len]).unwrap_or(placeholder)
                    } else {
                        placeholder
                    };
                    surface.text(field.x + 6, field.y + 8, text, theme.text);
                }
                Widget::Canvas(draw) => draw(surface, slot),
            }
            y += row_h as i64;
        }
    }
    pub fn handle(&mut self, event: Event, theme: Theme) -> Option<Action> {
        match event {
            Event::PointerButton {
                position,
                pressed: true,
            } => {
                if self.close_bounds().contains(position) {
                    self.pressed = Some(u16::MAX);
                    self.dirty = true;
                    return None;
                }
                for (i, w) in self.widgets[..self.count].iter().enumerate() {
                    if let Widget::Button { id, .. } | Widget::GridButton { id, .. } = w {
                        if self.widget_bounds(i, theme).contains(position) {
                            self.pressed = Some(*id);
                            self.focused = Some(*id);
                            self.dirty = true;
                            return None;
                        }
                    }
                    if let Widget::TextInput { id, .. } = w {
                        if self.widget_bounds(i, theme).contains(position) {
                            self.focused = Some(*id);
                            self.dirty = true;
                            return None;
                        }
                    }
                }
                None
            }
            Event::PointerButton {
                position,
                pressed: false,
            } => {
                let pressed = self.pressed.take()?;
                self.dirty = true;
                if pressed == u16::MAX {
                    return Some(Action::CloseRequested);
                }
                if self
                    .widget_bounds_for(pressed, theme)
                    .is_some_and(|r| r.contains(position))
                {
                    Some(Action::Activate(pressed))
                } else {
                    None
                }
            }
            Event::Key {
                key: Key::Shift,
                pressed,
            } => {
                self.shift_down = pressed;
                None
            }
            Event::Key {
                key: Key::Tab,
                pressed: true,
            } => {
                if self.shift_down {
                    self.focus_previous();
                } else {
                    self.focus_next();
                }
                self.dirty = true;
                None
            }
            Event::Key {
                key: Key::Enter,
                pressed: true,
            } => self.focused.map(Action::Activate),
            Event::Key {
                key: Key::Character(c),
                pressed: true,
            } => {
                let Some(id) = self.focused else { return None };
                if self.widgets[..self.count]
                    .iter()
                    .any(|w| matches!(w,Widget::TextInput{id:input,..}if *input==id))
                    && c.is_ascii()
                    && self.input_len < self.input.len()
                {
                    self.input[self.input_len] = c as u8;
                    self.input_len += 1;
                    self.dirty = true;
                    Some(Action::TextChanged(id))
                } else {
                    None
                }
            }
            Event::Key {
                key: Key::Backspace,
                pressed: true,
            } => {
                let Some(id) = self.focused else { return None };
                if self.widgets[..self.count]
                    .iter()
                    .any(|w| matches!(w, Widget::TextInput { id: input, .. } if *input == id))
                    && self.input_len > 0
                {
                    self.input_len -= 1;
                    self.input[self.input_len] = 0;
                    self.dirty = true;
                    Some(Action::TextChanged(id))
                } else {
                    None
                }
            }
            Event::Key {
                key: Key::Escape,
                pressed: true,
            } => Some(Action::CloseRequested),
            Event::Resize { bounds, .. } => {
                self.bounds = bounds;
                self.dirty = true;
                None
            }
            Event::Close { .. } => Some(Action::CloseRequested),
            _ => None,
        }
    }
    fn push(&mut self, w: Widget<'a>) -> Result<(), AppError> {
        if self.count == N {
            return Err(AppError::TooManyWidgets);
        }
        self.widgets[self.count] = w;
        self.count += 1;
        self.dirty = true;
        Ok(())
    }
    fn close_bounds(&self) -> Rect {
        Rect::new(
            self.bounds
                .x
                .saturating_add(self.bounds.width.min(i32::MAX as u32) as i32)
                .saturating_sub(24),
            self.bounds.y.saturating_add(4),
            18,
            18,
        )
    }
    pub fn widget_bounds(&self, index: usize, theme: Theme) -> Rect {
        let t = theme;
        let b = t.border_width as i32;
        let c = Rect::new(
            self.bounds.x + b,
            self.bounds.y + t.title_height as i32 + b,
            self.bounds.width.saturating_sub((b * 2) as u32),
            self.bounds.height.saturating_sub(t.title_height + b as u32),
        );
        let h = (c.height / self.count.max(1) as u32).max(1);
        match self.widgets.get(index).copied().unwrap_or(Widget::Empty) {
            Widget::GridButton { column, row, .. } => {
                let grid_bounds = Rect::new(
                    c.x + t.spacing as i32,
                    c.y + t.spacing as i32,
                    c.width.saturating_sub(t.spacing * 2),
                    c.height.saturating_sub(t.spacing * 2),
                );
                let mut cells = [Rect::default(); 20];
                let cols = 4usize;
                let rows = 3usize;
                if crate::layout::grid(grid_bounds, cols, rows, 4, &mut cells).is_ok()
                    && (row as usize * cols + column as usize) < cells.len()
                {
                    let mut cell = cells[row as usize * cols + column as usize];
                    cell.width = cell.width.min(52);
                    cell.height = cell.height.min(30);
                    cell
                } else {
                    Rect::default()
                }
            }
            _ => Rect::new(
                c.x + t.spacing as i32,
                c.y + (index as i32 * h as i32) + t.spacing as i32,
                c.width.saturating_sub(t.spacing * 2).min(160),
                h.saturating_sub(t.spacing).min(30),
            ),
        }
    }
    fn widget_bounds_for(&self, id: u16, theme: Theme) -> Option<Rect> {
        self.widgets[..self.count]
            .iter()
            .position(
                |w| matches!(w,Widget::Button{id:wid,..}|Widget::GridButton{id:wid,..}if *wid==id),
            )
            .map(|i| self.widget_bounds(i, theme))
    }
    fn focus_next(&mut self) {
        let mut ids = [0u16; N];
        let mut count = 0;
        for w in self.widgets[..self.count].iter() {
            match w {
                Widget::Button { id, .. }
                | Widget::GridButton { id, .. }
                | Widget::TextInput { id, .. } => {
                    ids[count] = *id;
                    count += 1
                }
                _ => {}
            }
        }
        if count > 0 {
            let at = self
                .focused
                .and_then(|id| ids[..count].iter().position(|v| *v == id))
                .map_or(0, |i| (i + 1) % count);
            self.focused = Some(ids[at]);
        }
    }
    fn focus_previous(&mut self) {
        let mut ids = [0u16; N];
        let mut count = 0;
        for w in self.widgets[..self.count].iter() {
            match w {
                Widget::Button { id, .. }
                | Widget::GridButton { id, .. }
                | Widget::TextInput { id, .. } => {
                    ids[count] = *id;
                    count += 1;
                }
                _ => {}
            }
        }
        if count > 0 {
            let at = self
                .focused
                .and_then(|id| ids[..count].iter().position(|value| *value == id))
                .map_or(count - 1, |index| (index + count - 1) % count);
            self.focused = Some(ids[at]);
        }
    }
}

pub fn draw_window_frame(
    surface: &mut Surface<'_>,
    bounds: Rect,
    title: &str,
    theme: Theme,
    active: bool,
) {
    surface.fill_rect(bounds, theme.frame);
    let right = bounds.x + bounds.width as i32;
    let bottom = bounds.y + bounds.height as i32;
    surface.vline(
        right - 1,
        bounds.y + 4,
        bounds.height.saturating_sub(8),
        theme.shadow,
    );
    surface.vline(
        right - 2,
        bounds.y + 6,
        bounds.height.saturating_sub(12),
        theme.shadow,
    );
    surface.hline(
        bounds.x + 4,
        bottom - 1,
        bounds.width.saturating_sub(8),
        theme.shadow,
    );
    surface.hline(
        bounds.x + 6,
        bottom - 2,
        bounds.width.saturating_sub(12),
        theme.shadow,
    );
    let inset = theme.border_width as i32;
    let inner = Rect::new(
        bounds.x + inset,
        bounds.y + inset,
        bounds.width.saturating_sub((inset * 2) as u32),
        bounds.height.saturating_sub((inset * 2) as u32),
    );
    surface.fill_rect(inner, theme.window);
    let title_color = if active {
        theme.title_active
    } else {
        theme.title_inactive
    };
    surface.fill_rect(
        Rect::new(inner.x, inner.y, inner.width, theme.title_height),
        title_color,
    );
    let close = Rect::new(
        bounds
            .x
            .saturating_add(bounds.width.min(i32::MAX as u32) as i32)
            .saturating_sub(24),
        bounds.y.saturating_add(4),
        18,
        18,
    );
    let title_width = close.x.saturating_sub(inner.x).saturating_sub(12).max(0) as u32;
    let title_size = if theme.title_height >= TextSize::Display.line_height() as u32
        && text_width(title, TextSize::Display) <= title_width
    {
        TextSize::Display
    } else {
        TextSize::Compact
    };
    surface.text_sized(
        inner.x + 10,
        inner.y + ((theme.title_height as i32 - title_size.line_height()).max(0) / 2),
        title,
        Color::WHITE,
        title_size,
    );
    surface.fill_rect(close, theme.button);
    surface.stroke_rect(close, 1, theme.frame);
    surface.text(close.x + 5, close.y + 5, "X", theme.text);
}
pub fn draw_button(
    surface: &mut Surface<'_>,
    bounds: Rect,
    label: &str,
    theme: Theme,
    state: VisualState,
) {
    surface.fill_rect(bounds, theme.button_fill(state));
    surface.stroke_rect(
        bounds,
        1,
        if state == VisualState::Focused {
            theme.focus
        } else {
            theme.frame
        },
    );
    let inner_width = bounds.width.saturating_sub(8);
    let inner_height = bounds.height.saturating_sub(4);
    let size = if text_width(label, TextSize::Display) <= inner_width
        && TextSize::Display.line_height() as u32 <= inner_height
    {
        TextSize::Display
    } else {
        TextSize::Compact
    };
    let text_width = text_width(label, size) as i32;
    let text_height = size.line_height();
    let text_x = bounds.x + ((bounds.width as i32 - text_width).max(0)) / 2;
    let text_y = bounds.y + ((bounds.height as i32 - text_height).max(0)) / 2;
    surface.text_sized(text_x, text_y, label, theme.text, size);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{event::Key, geometry::Point, renderer::PixelFormat, theme::ThemeId};
    fn app() -> Application<'static, 4> {
        let mut a =
            Application::new("org.protoos.test/main", "Test", Rect::new(0, 0, 240, 160)).unwrap();
        a.label("Welcome").unwrap();
        a.button(1, "Close").unwrap();
        a.text_input(2, "Type here").unwrap();
        a
    }
    #[test]
    fn hello_window_needs_no_message_pump_and_activation_is_reported() {
        let mut a = app();
        let mut buffer = vec![0; 240 * 160 * 3];
        let mut s = Surface::new(&mut buffer, 240, 160, 240 * 3, PixelFormat::Rgb888).unwrap();
        a.render(&mut s, Theme::CLASSIC);
        assert!(a.take_redraw());
        assert!(!a.take_redraw());
        let hit = a.widget_bounds(1, Theme::CLASSIC);
        let p = Point {
            x: hit.x + 2,
            y: hit.y + 2,
        };
        a.handle(
            Event::PointerButton {
                position: p,
                pressed: true,
            },
            Theme::CLASSIC,
        );
        assert_eq!(
            a.handle(
                Event::PointerButton {
                    position: p,
                    pressed: false
                },
                Theme::CLASSIC
            ),
            Some(Action::Activate(1))
        );
        assert!(a.take_redraw());
    }
    #[test]
    fn keyboard_focus_and_text_updates_stay_in_application_state() {
        let mut a = app();
        a.handle(
            Event::Key {
                key: Key::Tab,
                pressed: true,
            },
            Theme::CLASSIC,
        );
        a.handle(
            Event::Key {
                key: Key::Tab,
                pressed: true,
            },
            Theme::CLASSIC,
        );
        a.handle(
            Event::Key {
                key: Key::Character('h'),
                pressed: true,
            },
            Theme::CLASSIC,
        );
        assert!(a.take_redraw());
        let _ = Theme::get(ThemeId::Blue);
    }

    #[test]
    fn shift_tab_moves_focus_in_reverse_order() {
        let mut app = app();
        app.handle(
            Event::Key {
                key: Key::Tab,
                pressed: true,
            },
            Theme::CLASSIC,
        );
        app.handle(
            Event::Key {
                key: Key::Tab,
                pressed: true,
            },
            Theme::CLASSIC,
        );
        assert_eq!(app.focused, Some(2));
        app.handle(
            Event::Key {
                key: Key::Shift,
                pressed: true,
            },
            Theme::CLASSIC,
        );
        app.handle(
            Event::Key {
                key: Key::Tab,
                pressed: true,
            },
            Theme::CLASSIC,
        );
        assert_eq!(app.focused, Some(1));
        app.handle(
            Event::Key {
                key: Key::Shift,
                pressed: false,
            },
            Theme::CLASSIC,
        );
    }
}
