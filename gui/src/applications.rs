//! Shared experimental application definitions and models used by hosted tests
//! and the native GUI-03 shell. This is a toolkit-level registry, not an OS ABI.
use crate::{
    app::{Action, AppError, Application},
    event::Event,
    geometry::{Point, Rect},
    renderer::Surface,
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

/// Small shared model: hosted tests and the native desktop dispatch the same
/// semantic button activation and use the same retained view/widget code.
pub struct CounterApplication {
    value: u32,
    view: Application<'static, 3>,
}

impl CounterApplication {
    pub fn new(bounds: Rect) -> Result<Self, AppError> {
        let definition = definition(6).expect("counter definition is registered");
        let mut view = Application::new(definition.identity, definition.title, bounds)?;
        view.dynamic_label(1, "Count: 0")?;
        view.grid_button(2, "Increment", 1, 2)?;
        view.label("Shared Counter demo")?;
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
}
