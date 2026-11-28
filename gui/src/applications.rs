//! Shared experimental application definitions and models used by hosted tests
//! and the native GUI-03 shell. This is a toolkit-level registry, not an OS ABI.
use crate::{
    app::{Action, AppError, Application, draw_button},
    event::{Event, Key},
    geometry::{Point, Rect},
    renderer::Surface,
    runtime::{ApplicationFailure, ApplicationOutcome, ApplicationSignal, RuntimeApplication},
    theme::{Theme, VisualState},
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
            signal: None,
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

/// Closed set of native GUI-04B application adapters. This enum belongs to
/// the application layer; the desktop sees only RuntimeApplication outcomes.
pub enum NativeApplication {
    Counter(CounterApplication),
    Calculator(CalculatorInstance),
    Editor(EditorInstance),
}

pub struct CalculatorInstance {
    model: CalculatorApplication,
    bounds: Rect,
    pressed: Option<u8>,
    focused: Option<u8>,
}

impl CalculatorInstance {
    pub const fn new() -> Self {
        Self {
            model: CalculatorApplication::new(),
            bounds: Rect::new(0, 0, 380, 280),
            pressed: None,
            focused: None,
        }
    }

    pub const fn value(&self) -> i32 {
        self.model.value()
    }

    fn handle_event(&mut self, event: Event, theme: Theme) -> ApplicationOutcome {
        match event {
            Event::PointerButton {
                position,
                pressed: true,
            } => {
                let next = calculator_control_at(self.bounds, position, theme);
                let changed = next != self.pressed || next != self.focused;
                self.pressed = next;
                self.focused = next;
                ApplicationOutcome {
                    view_invalidated: changed,
                    ..ApplicationOutcome::no_action()
                }
            }
            Event::PointerButton {
                position,
                pressed: false,
            } => {
                let pressed = self.pressed.take();
                let activated = pressed.filter(|index| {
                    calculator_control_at(self.bounds, position, theme) == Some(*index)
                });
                if let Some(index) = activated {
                    self.activate(index, theme)
                } else {
                    ApplicationOutcome {
                        view_invalidated: pressed.is_some(),
                        ..ApplicationOutcome::no_action()
                    }
                }
            }
            Event::Key {
                key: Key::Tab,
                pressed: true,
            } => {
                let next = self.focused.map_or(0, |index| (index + 1) % 13);
                let changed = self.focused != Some(next);
                self.focused = Some(next);
                ApplicationOutcome {
                    view_invalidated: changed,
                    ..ApplicationOutcome::no_action()
                }
            }
            Event::Key {
                key: Key::Enter,
                pressed: true,
            } => self
                .focused
                .map_or_else(ApplicationOutcome::no_action, |index| {
                    self.activate(index, theme)
                }),
            Event::Key {
                key: Key::Escape,
                pressed: true,
            }
            | Event::Close { .. } => ApplicationOutcome::request_close(),
            Event::Resize { bounds, .. } => {
                let changed = self.bounds != bounds;
                self.bounds = bounds;
                ApplicationOutcome {
                    view_invalidated: changed,
                    ..ApplicationOutcome::no_action()
                }
            }
            Event::InputReset => {
                let changed = self.pressed.take().is_some();
                ApplicationOutcome {
                    view_invalidated: changed,
                    ..ApplicationOutcome::no_action()
                }
            }
            _ => ApplicationOutcome::no_action(),
        }
    }

    fn activate(&mut self, index: u8, theme: Theme) -> ApplicationOutcome {
        let Some((code, _)) = calculator_controls(self.bounds, theme)
            .get(index as usize)
            .copied()
        else {
            return ApplicationOutcome::no_action();
        };
        let old_value = self.model.value();
        match code {
            0..=9 => self.model.digit(code),
            10 => self.model.add(),
            11 => self.model.equals(),
            12 => self.model.clear(),
            _ => return ApplicationOutcome::no_action(),
        }
        ApplicationOutcome {
            state_changed: self.model.value() != old_value || matches!(code, 10..=12),
            view_invalidated: true,
            action: Some(Action::Activate(code as u16)),
            signal: Some(ApplicationSignal {
                code: code as u16,
                value: self.model.value().max(0) as u64,
            }),
            ..ApplicationOutcome::no_action()
        }
    }

    fn render(&self, surface: &mut Surface<'_>, content: Rect, theme: Theme) {
        surface.fill_rect(content, theme.window);
        let display = Rect::new(
            content.x + 10,
            content.y + 10,
            content.width.saturating_sub(20),
            28,
        );
        surface.fill_rect(display, crate::renderer::Color::WHITE);
        let (digits, len) = decimal_bytes(self.model.value());
        let text = core::str::from_utf8(&digits[..len]).unwrap_or("0");
        surface.text(display.x + 6, display.y + 9, text, theme.text);
        for (index, (code, bounds)) in calculator_controls(self.bounds, theme)
            .into_iter()
            .enumerate()
        {
            let label = match code {
                0..=9 => digit_label(code),
                10 => "+",
                11 => "=",
                12 => "C",
                _ => "?",
            };
            let state = if self.pressed == Some(index as u8) {
                VisualState::Pressed
            } else if self.focused == Some(index as u8) {
                VisualState::Focused
            } else {
                VisualState::Normal
            };
            draw_button(surface, bounds, label, theme, state);
        }
    }
}

impl Default for CalculatorInstance {
    fn default() -> Self {
        Self::new()
    }
}

pub struct EditorInstance {
    model: TextEditorApplication,
    bounds: Rect,
    input_focused: bool,
}

impl EditorInstance {
    pub const fn new() -> Self {
        Self {
            model: TextEditorApplication::new(),
            bounds: Rect::new(0, 0, 380, 280),
            input_focused: false,
        }
    }

    pub fn text(&self) -> &str {
        self.model.text()
    }

    fn handle_event(&mut self, event: Event, theme: Theme) -> ApplicationOutcome {
        match event {
            Event::PointerButton {
                position,
                pressed: true,
            } => {
                let next = editor_input_bounds(self.bounds, theme).contains(position);
                let changed = self.input_focused != next;
                self.input_focused = next;
                ApplicationOutcome {
                    view_invalidated: changed,
                    ..ApplicationOutcome::no_action()
                }
            }
            Event::Key {
                key: Key::Character(character),
                pressed: true,
            } if self.input_focused => {
                if self.model.type_ascii(character) {
                    self.edit_signal(1)
                } else {
                    ApplicationOutcome::no_action()
                }
            }
            Event::Key {
                key: Key::Backspace,
                pressed: true,
            } if self.input_focused => {
                if self.model.backspace() {
                    self.edit_signal(2)
                } else {
                    ApplicationOutcome::no_action()
                }
            }
            Event::Key {
                key: Key::Escape,
                pressed: true,
            }
            | Event::Close { .. } => ApplicationOutcome::request_close(),
            Event::Resize { bounds, .. } => {
                let changed = self.bounds != bounds;
                self.bounds = bounds;
                ApplicationOutcome {
                    view_invalidated: changed,
                    ..ApplicationOutcome::no_action()
                }
            }
            Event::InputReset => {
                let changed = self.input_focused;
                self.input_focused = false;
                ApplicationOutcome {
                    view_invalidated: changed,
                    ..ApplicationOutcome::no_action()
                }
            }
            _ => ApplicationOutcome::no_action(),
        }
    }

    fn edit_signal(&self, code: u16) -> ApplicationOutcome {
        ApplicationOutcome {
            state_changed: true,
            view_invalidated: true,
            signal: Some(ApplicationSignal {
                code,
                value: self.model.text().len() as u64,
            }),
            ..ApplicationOutcome::no_action()
        }
    }

    fn render(&self, surface: &mut Surface<'_>, content: Rect, theme: Theme) {
        surface.fill_rect(content, theme.window);
        surface.text(
            content.x + 12,
            content.y + 12,
            "Type here (ASCII demo)",
            theme.text,
        );
        let field = editor_input_bounds(self.bounds, theme);
        surface.fill_rect(field, crate::renderer::Color::WHITE);
        surface.stroke_rect(field, 1, theme.frame);
        surface.text(field.x + 5, field.y + 10, self.model.text(), theme.text);
        if self.input_focused {
            surface.stroke_rect(field, 2, theme.focus);
        }
    }
}

impl Default for EditorInstance {
    fn default() -> Self {
        Self::new()
    }
}

impl RuntimeApplication for NativeApplication {
    fn handle_event(
        &mut self,
        event: Event,
        theme: Theme,
    ) -> Result<ApplicationOutcome, ApplicationFailure> {
        let mut outcome = match self {
            Self::Counter(counter) => {
                let mut outcome = counter.handle_event(event, theme)?;
                if outcome
                    .action
                    .is_some_and(|action| action == Action::Activate(2) && outcome.state_changed)
                {
                    outcome.signal = Some(ApplicationSignal {
                        code: 2,
                        value: counter.value() as u64,
                    });
                }
                outcome
            }
            Self::Calculator(calculator) => calculator.handle_event(event, theme),
            Self::Editor(editor) => editor.handle_event(event, theme),
        };
        if outcome.close_requested {
            outcome.action = Some(Action::CloseRequested);
        }
        Ok(outcome)
    }

    fn set_content_bounds(&mut self, bounds: Rect) {
        match self {
            Self::Counter(counter) => counter.set_bounds(bounds),
            Self::Calculator(calculator) => calculator.bounds = bounds,
            Self::Editor(editor) => editor.bounds = bounds,
        }
    }

    fn render_content(&self, surface: &mut Surface<'_>, bounds: Rect, theme: Theme) {
        match self {
            Self::Counter(counter) => counter.render_content(surface, bounds, theme),
            Self::Calculator(calculator) => calculator.render(surface, bounds, theme),
            Self::Editor(editor) => editor.render(surface, bounds, theme),
        }
    }

    fn bounds(&self) -> Rect {
        match self {
            Self::Counter(counter) => counter.bounds(),
            Self::Calculator(calculator) => calculator.bounds,
            Self::Editor(editor) => editor.bounds,
        }
    }
}

pub fn create_counter_instance() -> Result<NativeApplication, ApplicationFailure> {
    CounterApplication::new(Rect::new(0, 0, 380, 280))
        .map(NativeApplication::Counter)
        .map_err(|_| ApplicationFailure::ConstructionRejected)
}

pub fn create_calculator_instance() -> Result<NativeApplication, ApplicationFailure> {
    Ok(NativeApplication::Calculator(CalculatorInstance::new()))
}

pub fn create_editor_instance() -> Result<NativeApplication, ApplicationFailure> {
    Ok(NativeApplication::Editor(EditorInstance::new()))
}

fn calculator_controls(bounds: Rect, theme: Theme) -> [(u8, Rect); 13] {
    let content = app_content_bounds(bounds, theme);
    let width = content.width.saturating_sub(20).min(240);
    let cell = (width / 4).max(40);
    let height = 28u32;
    let top = content.y + 44;
    let mut output = [(0, Rect::default()); 13];
    for (index, entry) in output.iter_mut().enumerate().take(10) {
        let row = index / 4;
        let column = index % 4;
        let digit = if index == 9 { 0 } else { (index + 1) as u8 };
        *entry = (
            digit,
            Rect::new(
                content.x + 10 + column as i32 * cell as i32,
                top + row as i32 * (height as i32 + 4),
                cell.saturating_sub(4),
                height,
            ),
        );
    }
    output[10] = (
        10,
        Rect::new(
            content.x + 10 + 2 * cell as i32,
            top + 2 * (height as i32 + 4),
            cell.saturating_sub(4),
            height,
        ),
    );
    output[11] = (
        11,
        Rect::new(
            content.x + 10 + 3 * cell as i32,
            top + 2 * (height as i32 + 4),
            cell.saturating_sub(4),
            height,
        ),
    );
    output[12] = (
        12,
        Rect::new(
            content.x + 10,
            top + 3 * (height as i32 + 4),
            cell.saturating_sub(4),
            height,
        ),
    );
    output
}

fn calculator_control_at(bounds: Rect, position: Point, theme: Theme) -> Option<u8> {
    calculator_controls(bounds, theme)
        .iter()
        .position(|(_, button)| button.contains(position))
        .map(|index| index as u8)
}

fn editor_input_bounds(bounds: Rect, theme: Theme) -> Rect {
    let content = app_content_bounds(bounds, theme);
    Rect::new(
        content.x + 12,
        content.y + 30,
        content.width.saturating_sub(24),
        30,
    )
}

fn app_content_bounds(bounds: Rect, theme: Theme) -> Rect {
    let border = theme.border_width as i32;
    Rect::new(
        bounds.x + border,
        bounds.y + theme.title_height as i32 + border,
        bounds.width.saturating_sub((border * 2) as u32),
        bounds
            .height
            .saturating_sub(theme.title_height + border as u32),
    )
}

fn decimal_bytes(value: i32) -> ([u8; 12], usize) {
    let mut output = [0u8; 12];
    let mut number = value.unsigned_abs();
    let mut at = output.len();
    if number == 0 {
        at -= 1;
        output[at] = b'0';
    }
    while number > 0 && at > 0 {
        at -= 1;
        output[at] = b'0' + (number % 10) as u8;
        number /= 10;
    }
    if value < 0 && at > 0 {
        at -= 1;
        output[at] = b'-';
    }
    let len = output.len() - at;
    output.copy_within(at.., 0);
    (output, len)
}

fn digit_label(digit: u8) -> &'static str {
    match digit {
        0 => "0",
        1 => "1",
        2 => "2",
        3 => "3",
        4 => "4",
        5 => "5",
        6 => "6",
        7 => "7",
        8 => "8",
        _ => "9",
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

    #[test]
    fn calculator_runtime_instances_keep_arithmetic_and_focus_independent() {
        let mut first = CalculatorInstance::new();
        let mut second = CalculatorInstance::new();
        let theme = Theme::BLUE;
        let tap = |app: &mut CalculatorInstance, index: usize| {
            let (_, bounds) = calculator_controls(app.bounds, theme)[index];
            let position = Point {
                x: bounds.x + bounds.width as i32 / 2,
                y: bounds.y + bounds.height as i32 / 2,
            };
            app.handle_event(
                Event::PointerButton {
                    position,
                    pressed: true,
                },
                theme,
            );
            app.handle_event(
                Event::PointerButton {
                    position,
                    pressed: false,
                },
                theme,
            )
        };
        tap(&mut first, 0); // digit 1
        tap(&mut first, 10); // add
        tap(&mut first, 1); // digit 2
        tap(&mut first, 11); // equals
        assert_eq!(first.model.value(), 3);
        assert_eq!(second.model.value(), 0);

        let tab = Event::Key {
            key: Key::Tab,
            pressed: true,
        };
        second.handle_event(tab, theme);
        let outcome = second.handle_event(
            Event::Key {
                key: Key::Enter,
                pressed: true,
            },
            theme,
        );
        assert!(outcome.view_invalidated);
        assert_eq!(first.model.value(), 3);
        assert_eq!(second.model.value(), 1);
    }

    #[test]
    fn editor_runtime_instances_route_text_and_enforce_the_fixed_buffer() {
        let mut first = EditorInstance::new();
        let second = EditorInstance::new();
        let theme = Theme::BLUE;
        let field = editor_input_bounds(first.bounds, theme);
        let click = Point {
            x: field.x + 4,
            y: field.y + 4,
        };
        first.handle_event(
            Event::PointerButton {
                position: click,
                pressed: true,
            },
            theme,
        );
        first.handle_event(
            Event::Key {
                key: Key::Character('A'),
                pressed: true,
            },
            theme,
        );
        assert_eq!(first.model.text(), "A");
        assert_eq!(second.model.text(), "");
        first.handle_event(
            Event::Key {
                key: Key::Backspace,
                pressed: true,
            },
            theme,
        );
        assert_eq!(first.model.text(), "");
        let unsupported = first.handle_event(
            Event::Key {
                key: Key::Character('λ'),
                pressed: true,
            },
            theme,
        );
        assert!(!unsupported.state_changed);
        for _ in 0..64 {
            first.handle_event(
                Event::Key {
                    key: Key::Character('x'),
                    pressed: true,
                },
                theme,
            );
        }
        assert_eq!(first.model.text().len(), 64);
        let overflow = first.handle_event(
            Event::Key {
                key: Key::Character('y'),
                pressed: true,
            },
            theme,
        );
        assert!(!overflow.state_changed);
        assert_eq!(first.model.text().len(), 64);
        assert_eq!(second.model.text(), "");
    }
}
