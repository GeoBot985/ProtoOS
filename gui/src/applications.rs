//! Shared experimental application definitions and models used by hosted tests
//! and the native GUI-03 shell. This is a toolkit-level registry, not an OS ABI.
use crate::{
    app::{Action, AppError, Application},
    event::Event,
    geometry::{Point, Rect},
    renderer::Surface,
    runtime::{ApplicationFailure, ApplicationOutcome, RuntimeApplication},
    theme::Theme,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApplicationDefinition {
    pub id: u16,
    pub identity: &'static str,
    pub title: &'static str,
    pub menu_label: &'static str,
}

pub const BUILTIN_APPLICATIONS: [ApplicationDefinition; 6] = [
    ApplicationDefinition {
        id: 1,
        identity: "org.protoos.welcome",
        title: "ProtoOS Welcome",
        menu_label: "Welcome",
    },
    ApplicationDefinition {
        id: 3,
        identity: "org.protoos.calculator",
        title: "ProtoOS Calculator",
        menu_label: "Calculator",
    },
    ApplicationDefinition {
        id: 4,
        identity: "org.protoos.editor",
        title: "ProtoOS Text Editor",
        menu_label: "Text Editor",
    },
    ApplicationDefinition {
        id: 2,
        identity: "org.protoos.settings",
        title: "Quick Settings",
        menu_label: "Appearance",
    },
    ApplicationDefinition {
        id: 5,
        identity: "org.protoos.about",
        title: "About ProtoOS",
        menu_label: "About ProtoOS",
    },
    ApplicationDefinition {
        id: 6,
        identity: "org.protoos.counter",
        title: "ProtoOS Counter",
        menu_label: "Counter",
    },
];

pub fn definition(id: u16) -> Option<ApplicationDefinition> {
    BUILTIN_APPLICATIONS
        .iter()
        .copied()
        .find(|app| app.id == id)
}

/// Small bounded editor model kept outside desktop/window-management logic.
pub struct TextEditorApplication {
    bytes: [u8; 64],
    length: usize,
}
impl TextEditorApplication {
    pub const fn new() -> Self {
        Self {
            bytes: [0; 64],
            length: 0,
        }
    }
    pub fn type_ascii(&mut self, character: char) -> bool {
        if !character.is_ascii() || self.length == self.bytes.len() {
            return false;
        }
        self.bytes[self.length] = character as u8;
        self.length += 1;
        true
    }
    pub fn backspace(&mut self) -> bool {
        if self.length == 0 {
            return false;
        }
        self.length -= 1;
        self.bytes[self.length] = 0;
        true
    }
    pub fn text(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.length]).unwrap_or("")
    }
}
impl Default for TextEditorApplication {
    fn default() -> Self {
        Self::new()
    }
}

/// Calculator behavior is an application model; the desktop forwards semantic
/// controls but owns no arithmetic state or rules.
pub struct CalculatorApplication {
    value: i32,
    pending: Option<i32>,
    add_pending: bool,
}
impl CalculatorApplication {
    pub const fn new() -> Self {
        Self {
            value: 0,
            pending: None,
            add_pending: false,
        }
    }
    pub const fn value(&self) -> i32 {
        self.value
    }
    pub fn digit(&mut self, digit: u8) {
        if digit <= 9 {
            self.value = self.value.saturating_mul(10).saturating_add(digit as i32);
        }
    }
    pub fn add(&mut self) {
        self.pending = Some(self.value);
        self.add_pending = true;
        self.value = 0;
    }
    pub fn equals(&mut self) {
        if self.add_pending {
            self.value = self.pending.unwrap_or(0).saturating_add(self.value);
        }
        self.add_pending = false;
        self.pending = None;
    }
    pub fn clear(&mut self) {
        self.value = 0;
        self.pending = None;
        self.add_pending = false;
    }
}
impl Default for CalculatorApplication {
    fn default() -> Self {
        Self::new()
    }
}

/// Small shared model: hosted tests and the native desktop dispatch the same
/// semantic button activation and use the same retained view/widget code.
pub struct CounterApplication {
    value: u32,
    view: Application<'static, 2>,
}

impl CounterApplication {
    pub fn new(bounds: Rect) -> Result<Self, AppError> {
        let definition = definition(6).expect("counter definition is registered");
        let mut view = Application::new(definition.identity, definition.title, bounds)?;
        view.dynamic_label(1, "Count: 0")?;
        view.grid_button(2, "Increment", 1, 2)?;
        Ok(Self { value: 0, view })
    }

    pub fn value(&self) -> u32 {
        self.value
    }
    pub fn button_bounds(&self, theme: Theme) -> Rect {
        self.view.widget_bounds(1, theme)
    }
    pub fn set_bounds(&mut self, bounds: Rect) {
        self.view.set_bounds(bounds);
    }
    pub fn render_content(&self, surface: &mut Surface<'_>, bounds: Rect, theme: Theme) {
        self.view.render_content(surface, bounds, theme);
    }
    pub fn handle(&mut self, event: Event, theme: Theme) -> Option<Action> {
        let action = self.view.handle(event, theme)?;
        if action == Action::Activate(2) {
            self.value = self.value.saturating_add(1);
            let mut text = [0u8; 48];
            let prefix = b"Count: ";
            text[..prefix.len()].copy_from_slice(prefix);
            let mut digits = [0u8; 10];
            let mut n = self.value;
            let mut len = 0;
            loop {
                digits[len] = b'0' + (n % 10) as u8;
                len += 1;
                n /= 10;
                if n == 0 {
                    break;
                }
            }
            for index in 0..len {
                text[prefix.len() + index] = digits[len - 1 - index];
            }
            let rendered = core::str::from_utf8(&text[..prefix.len() + len]).unwrap_or("Count");
            let _ = self.view.set_dynamic_label(1, rendered);
        }
        Some(action)
    }
    pub fn activate(&mut self, position: Point, pressed: bool, theme: Theme) -> Option<Action> {
        self.handle(Event::PointerButton { position, pressed }, theme)
    }
}

impl RuntimeApplication for CounterApplication {
    fn handle_event(
        &mut self,
        event: Event,
        theme: Theme,
    ) -> Result<ApplicationOutcome, ApplicationFailure> {
        let value_before = self.value;
        let action = self.handle(event, theme);
        let view_invalidated = self.view.take_redraw();
        if action == Some(Action::CloseRequested) {
            return Ok(ApplicationOutcome {
                view_invalidated,
                action,
                ..ApplicationOutcome::request_close()
            });
        }
        Ok(ApplicationOutcome {
            state_changed: value_before != self.value,
            view_invalidated,
            title_changed: None,
            close_requested: false,
            action,
        })
    }

    fn set_content_bounds(&mut self, bounds: Rect) {
        self.set_bounds(bounds);
    }

    fn render_content(&self, surface: &mut Surface<'_>, bounds: Rect, theme: Theme) {
        CounterApplication::render_content(self, surface, bounds, theme);
    }

    fn bounds(&self) -> Rect {
        self.view.bounds
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counter_definition_and_shared_widget_model_increment_once() {
        let mut counter = CounterApplication::new(Rect::new(20, 30, 360, 260)).unwrap();
        let bounds = counter.button_bounds(Theme::CLASSIC);
        let point = Point {
            x: bounds.x + 2,
            y: bounds.y + 2,
        };
        assert_eq!(counter.activate(point, true, Theme::CLASSIC), None);
        assert_eq!(
            counter.activate(point, false, Theme::CLASSIC),
            Some(Action::Activate(2))
        );
        assert_eq!(counter.value(), 1);
        assert_eq!(definition(6).unwrap().identity, "org.protoos.counter");
    }

    #[test]
    fn calculator_and_editor_own_their_behavior_and_bounds() {
        let mut calculator = CalculatorApplication::new();
        calculator.digit(4);
        calculator.add();
        calculator.digit(5);
        calculator.equals();
        assert_eq!(calculator.value(), 9);
        calculator.clear();
        assert_eq!(calculator.value(), 0);
        calculator.digit(9);
        calculator.digit(9);
        calculator.digit(9);
        calculator.digit(9);
        assert_eq!(calculator.value(), 9999);

        let mut editor = TextEditorApplication::new();
        assert!(editor.type_ascii('A'));
        assert!(!editor.type_ascii('λ'));
        assert_eq!(editor.text(), "A");
        assert!(editor.backspace());
        assert!(!editor.backspace());
        assert_eq!(editor.text(), "");
    }
}
