//! Shared experimental application definitions and models used by hosted tests
//! and the native GUI-03 shell. This is a toolkit-level registry, not an OS ABI.
use crate::{
    app::{Action, AppError, Application, draw_button},
    event::{Event, Key},
    file_explorer::{DocumentViewer, Explorer},
    geometry::{Point, Rect},
    renderer::{Surface, TextSize},
    runtime::{ApplicationFailure, ApplicationOutcome, ApplicationSignal, RuntimeApplication},
    theme::{Theme, VisualState},
    widgets::{ListView, TextViewport, WidgetEvent},
};

#[cfg(feature = "dos-hello")]
mod dos;
#[cfg(feature = "dos-hello")]
pub use dos::DosHelloInstance;
#[cfg(feature = "dos-console")]
pub use dos::{DosConsoleInstance, DosLabInstance, DosVgaInstance};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApplicationDefinition {
    pub id: u16,
    pub identity: &'static str,
    pub title: &'static str,
    pub menu_label: &'static str,
}
pub const NOTES_VIEWER_APP_ID: u16 = 7;
pub const FILE_EXPLORER_APP_ID: u16 = 8;
pub const DOCUMENT_VIEWER_APP_ID: u16 = 9;
#[cfg(feature = "dos-hello")]
pub const DOS_HELLO_APP_ID: u16 = 10;
#[cfg(feature = "dos-console")]
pub const DOS_CONSOLE_APP_ID: u16 = 11;
#[cfg(feature = "dos-console")]
pub const DOS_VGA_APP_ID: u16 = 12;
#[cfg(feature = "dos-console")]
pub const DOS_LAB_APP_ID: u16 = 13;

pub const BUILTIN_APPLICATIONS: &[ApplicationDefinition] = &[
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
    ApplicationDefinition {
        id: NOTES_VIEWER_APP_ID,
        identity: "org.protoos.notes",
        title: "ProtoOS Notes Viewer",
        menu_label: "Notes Viewer",
    },
    ApplicationDefinition {
        id: FILE_EXPLORER_APP_ID,
        identity: "org.protoos.file-explorer-experiment",
        title: "File Explorer",
        menu_label: "File Explorer",
    },
    #[cfg(feature = "dos-hello")]
    ApplicationDefinition {
        id: DOS_HELLO_APP_ID,
        identity: "org.protoos.dos-hello-experiment",
        title: "DOS — Hello.COM",
        menu_label: "DOS Hello",
    },
    #[cfg(feature = "dos-console")]
    ApplicationDefinition {
        id: DOS_CONSOLE_APP_ID,
        identity: "org.protoos.dos-console-experiment",
        title: "DOS — Interactive.COM",
        menu_label: "DOS Console",
    },
    #[cfg(feature = "dos-console")]
    ApplicationDefinition {
        id: DOS_VGA_APP_ID,
        identity: "org.protoos.dos-vga-demo",
        title: "DOS — VGA Demo.COM",
        menu_label: "DOS VGA Demo",
    },
    #[cfg(feature = "dos-console")]
    ApplicationDefinition {
        id: DOS_LAB_APP_ID,
        identity: "org.protoos.dos-compatibility-lab",
        title: "DOS Compatibility Lab",
        menu_label: "DOS Compatibility Lab",
    },
];

const DOCUMENT_VIEWER_DEFINITION: ApplicationDefinition = ApplicationDefinition {
    id: DOCUMENT_VIEWER_APP_ID,
    identity: "org.protoos.readonly-document-experiment",
    title: "Document Viewer",
    menu_label: "Document Viewer",
};

pub fn definition(id: u16) -> Option<ApplicationDefinition> {
    BUILTIN_APPLICATIONS
        .iter()
        .copied()
        .find(|app| app.id == id)
        .or_else(|| (id == DOCUMENT_VIEWER_APP_ID).then_some(DOCUMENT_VIEWER_DEFINITION))
}

pub const TEXT_EDITOR_CAPACITY: usize = 1024;

/// Bounded, temporary plain-text editor state kept outside window management.
pub struct TextEditorApplication {
    bytes: [u8; TEXT_EDITOR_CAPACITY],
    length: usize,
    cursor: usize,
    anchor: Option<usize>,
}
impl TextEditorApplication {
    pub const fn new() -> Self {
        Self {
            bytes: [0; TEXT_EDITOR_CAPACITY],
            length: 0,
            cursor: 0,
            anchor: None,
        }
    }
    pub fn type_ascii(&mut self, character: char) -> bool {
        if !character.is_ascii() || !(character.is_ascii_graphic() || character == ' ') {
            return false;
        }
        self.insert_byte(character as u8)
    }
    pub fn newline(&mut self) -> bool {
        self.insert_byte(b'\n')
    }
    fn insert_byte(&mut self, byte: u8) -> bool {
        let (start, end) = self.selection_range().unwrap_or((self.cursor, self.cursor));
        let next_length = self.length - (end - start) + 1;
        if next_length > self.bytes.len() {
            return false;
        }
        self.bytes.copy_within(end..self.length, start + 1);
        self.bytes[start] = byte;
        self.length = next_length;
        self.cursor = start + 1;
        self.anchor = None;
        true
    }
    pub fn backspace(&mut self) -> bool {
        if let Some((start, end)) = self.selection_range() {
            return self.remove_range(start, end);
        }
        if self.cursor == 0 {
            return false;
        }
        self.remove_range(self.cursor - 1, self.cursor)
    }
    pub fn delete(&mut self) -> bool {
        if let Some((start, end)) = self.selection_range() {
            return self.remove_range(start, end);
        }
        if self.cursor >= self.length {
            return false;
        }
        self.remove_range(self.cursor, self.cursor + 1)
    }
    fn remove_range(&mut self, start: usize, end: usize) -> bool {
        if start >= end || end > self.length {
            return false;
        }
        self.bytes.copy_within(end..self.length, start);
        self.length -= end - start;
        self.bytes[self.length..self.length + (end - start)].fill(0);
        self.cursor = start;
        self.anchor = None;
        true
    }
    pub fn text(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.length]).unwrap_or("")
    }
    pub fn cursor(&self) -> usize {
        self.cursor
    }
    pub fn is_full(&self) -> bool {
        self.length == self.bytes.len()
    }
    pub fn selection_range(&self) -> Option<(usize, usize)> {
        let anchor = self.anchor?;
        (anchor != self.cursor).then_some((anchor.min(self.cursor), anchor.max(self.cursor)))
    }
    pub fn select_all(&mut self) {
        if self.length == 0 {
            self.anchor = None;
            self.cursor = 0;
        } else {
            self.anchor = Some(0);
            self.cursor = self.length;
        }
    }
    pub fn move_horizontal(&mut self, direction: i8, extend: bool) {
        if !extend {
            if let Some((start, end)) = self.selection_range() {
                self.cursor = if direction < 0 { start } else { end };
                self.anchor = None;
                return;
            }
        }
        let next = if direction < 0 {
            self.cursor.saturating_sub(1)
        } else {
            self.cursor.saturating_add(1).min(self.length)
        };
        self.move_to(next, extend);
    }
    pub fn move_vertical(&mut self, direction: i8, extend: bool) {
        let start = self.bytes[..self.cursor]
            .iter()
            .rposition(|byte| *byte == b'\n')
            .map_or(0, |index| index + 1);
        let column = self.cursor - start;
        let end = self.bytes[self.cursor..self.length]
            .iter()
            .position(|byte| *byte == b'\n')
            .map_or(self.length, |index| self.cursor + index);
        let target = if direction < 0 {
            if start == 0 {
                self.cursor
            } else {
                let previous_end = start - 1;
                let previous_start = self.bytes[..previous_end]
                    .iter()
                    .rposition(|byte| *byte == b'\n')
                    .map_or(0, |index| index + 1);
                previous_start + column.min(previous_end - previous_start)
            }
        } else if end == self.length {
            self.cursor
        } else {
            let next_start = end + 1;
            let next_end = self.bytes[next_start..self.length]
                .iter()
                .position(|byte| *byte == b'\n')
                .map_or(self.length, |index| next_start + index);
            next_start + column.min(next_end - next_start)
        };
        self.move_to(target, extend);
    }
    pub fn move_line_edge(&mut self, to_end: bool, extend: bool) {
        let start = self.bytes[..self.cursor]
            .iter()
            .rposition(|byte| *byte == b'\n')
            .map_or(0, |index| index + 1);
        let end = self.bytes[self.cursor..self.length]
            .iter()
            .position(|byte| *byte == b'\n')
            .map_or(self.length, |index| self.cursor + index);
        self.move_to(if to_end { end } else { start }, extend);
    }
    pub fn move_to_line_column(&mut self, line: usize, column: usize, extend: bool) {
        let mut start = 0;
        for _ in 0..line {
            let Some(next) = self.bytes[start..self.length]
                .iter()
                .position(|byte| *byte == b'\n')
            else {
                start = self.length;
                break;
            };
            start += next + 1;
        }
        let end = self.bytes[start..self.length]
            .iter()
            .position(|byte| *byte == b'\n')
            .map_or(self.length, |index| start + index);
        self.move_to(start + column.min(end - start), extend);
    }
    fn move_to(&mut self, next: usize, extend: bool) {
        if next == self.cursor {
            if !extend {
                self.anchor = None;
            }
            return;
        }
        if extend {
            self.anchor.get_or_insert(self.cursor);
        } else {
            self.anchor = None;
        }
        self.cursor = next.min(self.length);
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
    pending: Option<(i32, CalculatorOperation)>,
    repeated: Option<(CalculatorOperation, i32)>,
    entering_new_value: bool,
    negative_entry: bool,
    error: Option<CalculatorError>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CalculatorOperation {
    Add,
    Subtract,
    Multiply,
    Divide,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalculatorError {
    DivisionByZero,
    Overflow,
}
impl CalculatorApplication {
    pub const fn new() -> Self {
        Self {
            value: 0,
            pending: None,
            repeated: None,
            entering_new_value: true,
            negative_entry: false,
            error: None,
        }
    }
    pub const fn value(&self) -> i32 {
        self.value
    }
    pub const fn error(&self) -> Option<CalculatorError> {
        self.error
    }
    pub fn digit(&mut self, digit: u8) {
        if digit > 9 {
            return;
        }
        if self.error.is_some() {
            self.clear();
        }
        let next = if self.entering_new_value {
            Some(if self.negative_entry {
                -(digit as i32)
            } else {
                digit as i32
            })
        } else if self.negative_entry {
            self.value
                .checked_mul(10)
                .and_then(|value| value.checked_sub(digit as i32))
        } else {
            self.value
                .checked_mul(10)
                .and_then(|value| value.checked_add(digit as i32))
        };
        if let Some(value) = next {
            self.value = value;
            self.entering_new_value = false;
        } else {
            self.error = Some(CalculatorError::Overflow);
        }
    }
    pub fn add(&mut self) {
        self.set_operation(CalculatorOperation::Add);
    }
    pub fn subtract(&mut self) {
        self.set_operation(CalculatorOperation::Subtract);
    }
    pub fn multiply(&mut self) {
        self.set_operation(CalculatorOperation::Multiply);
    }
    pub fn divide(&mut self) {
        self.set_operation(CalculatorOperation::Divide);
    }
    fn set_operation(&mut self, operation: CalculatorOperation) {
        if self.error.is_some() {
            return;
        }
        let left = if let Some((left, previous)) = self.pending {
            if self.entering_new_value {
                left
            } else {
                match Self::calculate(previous, left, self.value) {
                    Ok(value) => {
                        self.value = value;
                        value
                    }
                    Err(error) => {
                        self.error = Some(error);
                        return;
                    }
                }
            }
        } else {
            self.value
        };
        self.pending = Some((left, operation));
        self.repeated = None;
        self.entering_new_value = true;
        self.negative_entry = false;
    }
    pub fn equals(&mut self) {
        if self.error.is_some() {
            return;
        }
        let (left, operation, right) = if let Some((left, operation)) = self.pending {
            let right = if self.entering_new_value {
                left
            } else {
                self.value
            };
            (left, operation, right)
        } else if let Some((operation, right)) = self.repeated {
            (self.value, operation, right)
        } else {
            return;
        };
        match Self::calculate(operation, left, right) {
            Ok(value) => {
                self.value = value;
                self.repeated = Some((operation, right));
                self.pending = None;
                self.entering_new_value = true;
                self.negative_entry = false;
            }
            Err(error) => self.error = Some(error),
        }
    }
    fn calculate(
        operation: CalculatorOperation,
        left: i32,
        right: i32,
    ) -> Result<i32, CalculatorError> {
        if operation == CalculatorOperation::Divide && right == 0 {
            return Err(CalculatorError::DivisionByZero);
        }
        let value = match operation {
            CalculatorOperation::Add => left.checked_add(right),
            CalculatorOperation::Subtract => left.checked_sub(right),
            CalculatorOperation::Multiply => left.checked_mul(right),
            CalculatorOperation::Divide => left.checked_div(right),
        };
        value.ok_or(CalculatorError::Overflow)
    }
    pub fn toggle_sign(&mut self) {
        if self.error.is_some() {
            self.clear();
        } else if self.entering_new_value && (self.pending.is_some() || self.value == 0) {
            self.negative_entry = !self.negative_entry;
        } else if let Some(value) = self.value.checked_neg() {
            self.value = value;
            self.entering_new_value = false;
            self.negative_entry = value < 0;
        } else {
            self.error = Some(CalculatorError::Overflow);
        }
    }
    pub fn backspace(&mut self) {
        if self.error.is_some() {
            self.clear();
        } else if !self.entering_new_value {
            self.value /= 10;
        }
    }
    pub fn clear(&mut self) {
        self.value = 0;
        self.pending = None;
        self.repeated = None;
        self.entering_new_value = true;
        self.negative_entry = false;
        self.error = None;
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
    Notes(NotesViewerInstance),
    FileExplorer(Explorer),
    DocumentViewer(DocumentViewer),
    #[cfg(feature = "dos-hello")]
    DosHello(DosHelloInstance),
    #[cfg(feature = "dos-console")]
    DosConsole(DosConsoleInstance),
    #[cfg(feature = "dos-console")]
    DosVga(DosVgaInstance),
    #[cfg(feature = "dos-console")]
    DosLab(DosLabInstance),
}

const NOTES: [(&str, &str); 4] = [
    (
        "Welcome",
        "Welcome to ProtoOS.\n\nThis is a small, experimental desktop built around a shared GUI runtime.",
    ),
    (
        "GUI framework",
        "The GUI uses bounded application instances, reusable widgets, and damage-driven window composition.",
    ),
    (
        "Shortcuts",
        "Tab moves focus.\nArrow keys navigate the selected control.\nEscape closes the focused application.",
    ),
    (
        "Architecture",
        "ProtoOS is a new, portable operating system.\nThis desktop is an experimental graphical path.\nIt uses bounded in-process application instances.\nThe GUI runtime is not a permanent application ABI.\nNo process isolation or IPC is implemented here.\nWindow management remains owned by the desktop shell.\nApplications receive normalized input events.\nRendering uses the shared GUI toolkit.\nDamage tracking limits repaint to changed regions.\nClassic and Blue are the available visual themes.\nThe desktop can still boot without its GUI feature.\nThis note is read-only and exists in memory only.\nIt does not access a filesystem or save changes.\nFurther architecture choices remain open for review.",
    ),
];
static NOTE_LABELS: [&str; 4] = [NOTES[0].0, NOTES[1].0, NOTES[2].0, NOTES[3].0];

pub struct NotesViewerInstance {
    bounds: Rect,
    list: ListView<'static>,
    viewport: TextViewport<'static>,
    content_focused: bool,
}

impl NotesViewerInstance {
    pub fn new() -> Self {
        Self {
            bounds: Rect::new(0, 0, 420, 300),
            list: ListView::new(&NOTE_LABELS),
            viewport: TextViewport::new(NOTES[0].1),
            content_focused: false,
        }
    }

    fn set_note(&mut self, index: usize) -> bool {
        let Some((_, text)) = NOTES.get(index).copied() else {
            return false;
        };
        self.viewport.set_text(text)
    }

    fn panes(&self, theme: Theme) -> (Rect, Rect) {
        let content = app_content_bounds(self.bounds, theme);
        let gap = theme.spacing as i32;
        let heading_height = TextSize::Display.line_height() + 4;
        let list_width = (content.width / 3).clamp(92, 156);
        let inner = Rect::new(
            content.x + gap,
            content.y + gap + heading_height,
            content.width.saturating_sub((gap * 2) as u32),
            content
                .height
                .saturating_sub((gap * 2) as u32 + heading_height as u32),
        );
        let list = Rect::new(inner.x, inner.y, list_width.min(inner.width), inner.height);
        let text_x = list.x.saturating_add(list.width as i32).saturating_add(gap);
        let text_width = inner
            .x
            .saturating_add(inner.width as i32)
            .saturating_sub(text_x)
            .max(0) as u32;
        let text = Rect::new(text_x, inner.y, text_width, inner.height);
        (list, text)
    }

    fn handle_event(&mut self, event: Event, theme: Theme) -> ApplicationOutcome {
        match event {
            Event::Key {
                key: Key::Escape,
                pressed: true,
            }
            | Event::Close { .. } => ApplicationOutcome::request_close(),
            Event::Key {
                key: Key::Tab,
                pressed: true,
            } => {
                self.content_focused = !self.content_focused;
                ApplicationOutcome {
                    view_invalidated: true,
                    ..ApplicationOutcome::no_action()
                }
            }
            Event::Resize { bounds, .. } => {
                let changed = self.bounds != bounds;
                self.bounds = bounds;
                ApplicationOutcome {
                    view_invalidated: changed,
                    ..ApplicationOutcome::no_action()
                }
            }
            Event::PointerButton {
                position,
                pressed: true,
            } => {
                let (list_bounds, text_bounds) = self.panes(theme);
                let next_focus = if text_bounds.contains(position) {
                    Some(true)
                } else if list_bounds.contains(position) {
                    Some(false)
                } else {
                    None
                };
                let focus_changed = next_focus.is_some_and(|next| self.content_focused != next);
                if let Some(next) = next_focus {
                    self.content_focused = next;
                }
                let list_event = self.list.handle_event(event, list_bounds);
                let selected = match list_event {
                    WidgetEvent::Changed | WidgetEvent::Activated(_) => self.list.selected(),
                    WidgetEvent::None => None,
                };
                let note_changed = selected.is_some_and(|index| self.set_note(index));
                let selection = selected.unwrap_or(0) as u64;
                ApplicationOutcome {
                    state_changed: note_changed,
                    view_invalidated: focus_changed || note_changed,
                    signal: note_changed.then_some(ApplicationSignal {
                        code: 10,
                        value: selection,
                    }),
                    ..ApplicationOutcome::no_action()
                }
            }
            Event::Key {
                key: Key::Up | Key::Down | Key::Enter,
                pressed: true,
            } => {
                let (list_bounds, text_bounds) = self.panes(theme);
                if self.content_focused {
                    let changed = self.viewport.handle_event(event, text_bounds);
                    ApplicationOutcome {
                        state_changed: changed,
                        view_invalidated: changed,
                        signal: changed.then_some(ApplicationSignal {
                            code: 11,
                            value: self.viewport.first_line() as u64,
                        }),
                        ..ApplicationOutcome::no_action()
                    }
                } else {
                    let result = self.list.handle_event(event, list_bounds);
                    let selected = match result {
                        WidgetEvent::Changed | WidgetEvent::Activated(_) => self.list.selected(),
                        WidgetEvent::None => None,
                    };
                    let note_changed = selected.is_some_and(|index| self.set_note(index));
                    ApplicationOutcome {
                        state_changed: note_changed,
                        view_invalidated: note_changed,
                        signal: note_changed.then_some(ApplicationSignal {
                            code: 10,
                            value: selected.unwrap_or(0) as u64,
                        }),
                        ..ApplicationOutcome::no_action()
                    }
                }
            }
            Event::InputReset => {
                self.list.handle_event(event, self.panes(theme).0);
                ApplicationOutcome::no_action()
            }
            _ => ApplicationOutcome::no_action(),
        }
    }

    fn render(&self, surface: &mut Surface<'_>, content: Rect, theme: Theme) {
        surface.fill_rect(content, theme.window);
        let (list, text) = self.panes(theme);
        self.list.render(surface, list, theme);
        self.viewport.render(surface, text, theme);
        surface.text_sized(
            list.x,
            list.y.saturating_sub(TextSize::Display.line_height() + 4),
            "Notes",
            theme.text,
            TextSize::Display,
        );
        surface.text_sized(
            text.x,
            text.y.saturating_sub(TextSize::Display.line_height() + 4),
            "Selected note",
            theme.text,
            TextSize::Display,
        );
        if self.content_focused {
            surface.stroke_rect(text, 2, theme.focus);
        } else {
            surface.stroke_rect(list, 2, theme.focus);
        }
    }
}

impl Default for NotesViewerInstance {
    fn default() -> Self {
        Self::new()
    }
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
            bounds: Rect::new(0, 0, 360, 360),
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
                key: Key::Character(character),
                pressed: true,
            } => {
                let old_value = self.model.value();
                let old_error = self.model.error();
                match character {
                    '0'..='9' => self.model.digit(character as u8 - b'0'),
                    '+' => self.model.add(),
                    '-' => self.model.subtract(),
                    '*' | 'x' | 'X' => self.model.multiply(),
                    '/' => self.model.divide(),
                    '=' => self.model.equals(),
                    'c' | 'C' => self.model.clear(),
                    _ => return ApplicationOutcome::no_action(),
                }
                ApplicationOutcome {
                    state_changed: old_value != self.model.value()
                        || old_error != self.model.error(),
                    view_invalidated: true,
                    ..ApplicationOutcome::no_action()
                }
            }
            Event::Key {
                key: Key::Backspace,
                pressed: true,
            } => {
                let before = self.model.value();
                self.model.backspace();
                ApplicationOutcome {
                    state_changed: before != self.model.value(),
                    view_invalidated: true,
                    ..ApplicationOutcome::no_action()
                }
            }
            Event::Key {
                key: Key::Enter,
                pressed: true,
            } => match self.focused {
                Some(index) => self.activate(index, theme),
                None => {
                    let before = self.model.value();
                    let old_error = self.model.error();
                    self.model.equals();
                    ApplicationOutcome {
                        state_changed: before != self.model.value()
                            || old_error != self.model.error(),
                        view_invalidated: before != self.model.value()
                            || old_error != self.model.error(),
                        ..ApplicationOutcome::no_action()
                    }
                }
            },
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
        let old_error = self.model.error();
        match code {
            0..=9 => self.model.digit(code),
            10 => self.model.add(),
            11 => self.model.subtract(),
            12 => self.model.multiply(),
            13 => self.model.divide(),
            14 => self.model.equals(),
            15 => self.model.clear(),
            16 => self.model.toggle_sign(),
            _ => return ApplicationOutcome::no_action(),
        }
        ApplicationOutcome {
            state_changed: self.model.value() != old_value || self.model.error() != old_error,
            view_invalidated: true,
            action: Some(Action::Activate(code as u16)),
            signal: Some(ApplicationSignal {
                code: code as u16,
                value: self.model.value() as i64 as u64,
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
            42,
        );
        surface.fill_rect(display, crate::renderer::Color::WHITE);
        surface.stroke_rect(display, 1, theme.frame);
        if let Some(error) = self.model.error() {
            surface.text(
                display.x + 6,
                display.y + 15,
                match error {
                    CalculatorError::DivisionByZero => "DIVIDE BY ZERO",
                    CalculatorError::Overflow => "INTEGER OVERFLOW",
                },
                theme.text,
            );
        } else {
            if let Some((left, operation)) = self.model.pending {
                let (digits, len) = decimal_bytes(left);
                let symbol = operation_symbol(operation);
                let mut expression = [0u8; 20];
                expression[..len].copy_from_slice(&digits[..len]);
                expression[len] = b' ';
                expression[len + 1] = symbol as u8;
                let label = core::str::from_utf8(&expression[..len + 2]).unwrap_or("");
                surface.text(display.x + 6, display.y + 4, label, theme.text);
            }
            let (digits, len) = decimal_bytes(self.model.value());
            let text = core::str::from_utf8(&digits[..len]).unwrap_or("0");
            surface.text(display.x + 6, display.y + 23, text, theme.text);
        }
        for (index, (code, bounds)) in calculator_controls(self.bounds, theme)
            .into_iter()
            .enumerate()
        {
            let label = match code {
                0..=9 => digit_label(code),
                10 => "+",
                11 => "-",
                12 => "*",
                13 => "/",
                14 => "=",
                15 => "C",
                16 => "+/-",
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
    shift_down: bool,
    control_down: bool,
    first_line: usize,
    first_column: usize,
}

impl EditorInstance {
    pub const fn new() -> Self {
        Self {
            model: TextEditorApplication::new(),
            bounds: Rect::new(0, 0, 560, 420),
            input_focused: true,
            shift_down: false,
            control_down: false,
            first_line: 0,
            first_column: 0,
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
                let focus_changed = self.input_focused != next;
                self.input_focused = next;
                if next {
                    let field = editor_input_bounds(self.bounds, theme);
                    let columns = editor_columns(field);
                    let row = position.y.saturating_sub(field.y + 6).max(0) as usize / 18;
                    let column = position.x.saturating_sub(field.x + 6).max(0) as usize
                        / TextSize::Display.advance() as usize;
                    let before = self.model.cursor();
                    self.model.move_to_line_column(
                        self.first_line + row,
                        self.first_column + column.min(columns.saturating_sub(1)),
                        self.shift_down,
                    );
                    self.keep_cursor_visible(theme);
                    let changed = focus_changed || self.model.cursor() != before;
                    return ApplicationOutcome {
                        view_invalidated: changed,
                        ..ApplicationOutcome::no_action()
                    };
                }
                ApplicationOutcome {
                    view_invalidated: focus_changed,
                    ..ApplicationOutcome::no_action()
                }
            }
            Event::Key {
                key: Key::Shift,
                pressed,
            } => {
                let changed = self.shift_down != pressed;
                self.shift_down = pressed;
                ApplicationOutcome {
                    view_invalidated: changed,
                    ..ApplicationOutcome::no_action()
                }
            }
            Event::Key {
                key: Key::Control,
                pressed,
            } => {
                self.control_down = pressed;
                ApplicationOutcome::no_action()
            }
            Event::Key {
                key: Key::Tab,
                pressed: true,
            } => {
                self.input_focused = !self.input_focused;
                ApplicationOutcome {
                    view_invalidated: true,
                    ..ApplicationOutcome::no_action()
                }
            }
            Event::Key {
                key: Key::Character('a' | 'A'),
                pressed: true,
            } if self.input_focused && self.control_down => {
                self.model.select_all();
                self.keep_cursor_visible(theme);
                ApplicationOutcome::state_and_view_changed()
            }
            Event::Key {
                key: Key::Character(character),
                pressed: true,
            } if self.input_focused && !self.control_down => {
                if self.model.type_ascii(character) {
                    self.keep_cursor_visible(theme);
                    self.edit_signal(1)
                } else {
                    ApplicationOutcome::no_action()
                }
            }
            Event::Key {
                key: Key::Enter,
                pressed: true,
            } if self.input_focused => {
                if self.model.newline() {
                    self.keep_cursor_visible(theme);
                    self.edit_signal(3)
                } else {
                    ApplicationOutcome::no_action()
                }
            }
            Event::Key {
                key: Key::Backspace,
                pressed: true,
            } if self.input_focused => {
                if self.model.backspace() {
                    self.keep_cursor_visible(theme);
                    self.edit_signal(2)
                } else {
                    ApplicationOutcome::no_action()
                }
            }
            Event::Key {
                key: Key::Delete,
                pressed: true,
            } if self.input_focused => {
                if self.model.delete() {
                    self.keep_cursor_visible(theme);
                    self.edit_signal(4)
                } else {
                    ApplicationOutcome::no_action()
                }
            }
            Event::Key {
                key: Key::Left | Key::Right,
                pressed: true,
            } if self.input_focused => {
                let direction = if matches!(event, Event::Key { key: Key::Left, .. }) {
                    -1
                } else {
                    1
                };
                let before = self.model.cursor();
                self.model.move_horizontal(direction, self.shift_down);
                self.keep_cursor_visible(theme);
                ApplicationOutcome {
                    state_changed: before != self.model.cursor(),
                    view_invalidated: before != self.model.cursor(),
                    ..ApplicationOutcome::no_action()
                }
            }
            Event::Key {
                key: Key::Up | Key::Down,
                pressed: true,
            } if self.input_focused => {
                let direction = if matches!(event, Event::Key { key: Key::Up, .. }) {
                    -1
                } else {
                    1
                };
                let before = self.model.cursor();
                self.model.move_vertical(direction, self.shift_down);
                self.keep_cursor_visible(theme);
                ApplicationOutcome {
                    state_changed: before != self.model.cursor(),
                    view_invalidated: before != self.model.cursor(),
                    ..ApplicationOutcome::no_action()
                }
            }
            Event::Key {
                key: Key::Home | Key::End,
                pressed: true,
            } if self.input_focused => {
                let to_end = matches!(event, Event::Key { key: Key::End, .. });
                let before = self.model.cursor();
                self.model.move_line_edge(to_end, self.shift_down);
                self.keep_cursor_visible(theme);
                ApplicationOutcome {
                    state_changed: before != self.model.cursor(),
                    view_invalidated: before != self.model.cursor(),
                    ..ApplicationOutcome::no_action()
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
                self.keep_cursor_visible(theme);
                ApplicationOutcome {
                    view_invalidated: changed,
                    ..ApplicationOutcome::no_action()
                }
            }
            Event::InputReset => {
                let changed = self.input_focused || self.shift_down || self.control_down;
                self.input_focused = false;
                self.shift_down = false;
                self.control_down = false;
                ApplicationOutcome {
                    view_invalidated: changed,
                    ..ApplicationOutcome::no_action()
                }
            }
            _ => ApplicationOutcome::no_action(),
        }
    }

    fn keep_cursor_visible(&mut self, theme: Theme) {
        let field = editor_input_bounds(self.bounds, theme);
        let columns = editor_columns(field).max(1);
        let rows = editor_rows(field).max(1);
        let (line, column) = editor_line_column(self.model.text().as_bytes(), self.model.cursor());
        if line < self.first_line {
            self.first_line = line;
        } else if line >= self.first_line.saturating_add(rows) {
            self.first_line = line.saturating_sub(rows - 1);
        }
        if column < self.first_column {
            self.first_column = column;
        } else if column >= self.first_column.saturating_add(columns) {
            self.first_column = column.saturating_sub(columns - 1);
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
        let field = editor_input_bounds(self.bounds, theme);
        surface.fill_rect(field, crate::renderer::Color::WHITE);
        surface.stroke_rect(field, 1, theme.frame);
        surface.text_sized(
            content.x + 12,
            content.y + 6,
            "Temporary plain text",
            theme.text,
            TextSize::Display,
        );
        surface.text_sized(
            content.x + content.width as i32 - 110,
            content.y + 6,
            "Not saved",
            theme.focus,
            TextSize::Display,
        );
        let bytes = self.model.text().as_bytes();
        let columns = editor_columns(field).max(1);
        let rows = editor_rows(field).max(1);
        let (cursor_line, cursor_column) = editor_line_column(bytes, self.model.cursor());
        let selection = self.model.selection_range();
        for row in 0..rows {
            let line_number = self.first_line + row;
            let Some((line_start, line_end)) = editor_line_bounds(bytes, line_number) else {
                break;
            };
            let shown_start = line_start + self.first_column.min(line_end - line_start);
            let shown_end = line_end.min(shown_start.saturating_add(columns));
            let y = field.y + 6 + row as i32 * 18;
            for byte_index in shown_start..shown_end {
                let column = byte_index - line_start;
                let x =
                    field.x + 6 + (column - self.first_column) as i32 * TextSize::Display.advance();
                let selected =
                    selection.is_some_and(|(start, end)| byte_index >= start && byte_index < end);
                if selected {
                    surface.fill_rect(
                        Rect::new(
                            x,
                            y,
                            TextSize::Display.advance() as u32,
                            TextSize::Display.line_height() as u32,
                        ),
                        theme.focus,
                    );
                }
                let character =
                    core::str::from_utf8(&bytes[byte_index..byte_index + 1]).unwrap_or("?");
                surface.text_sized(
                    x,
                    y,
                    character,
                    if selected {
                        crate::renderer::Color::WHITE
                    } else {
                        theme.text
                    },
                    TextSize::Display,
                );
            }
            if self.input_focused && cursor_line == line_number {
                let cursor_x = field.x
                    + 6
                    + cursor_column.saturating_sub(self.first_column) as i32
                        * TextSize::Display.advance();
                if cursor_column >= self.first_column
                    && cursor_column <= self.first_column.saturating_add(columns)
                {
                    surface.fill_rect(
                        Rect::new(cursor_x, y, 2, TextSize::Display.line_height() as u32),
                        theme.focus,
                    );
                }
            }
        }
        if self.input_focused {
            surface.stroke_rect(field, 1, theme.focus);
        }
        let footer_y = field.y + field.height as i32 + 8;
        surface.text(
            content.x + 12,
            footer_y,
            "Enter: new line | Ctrl+A: select all | Shift+arrows: select",
            theme.text,
        );
        surface.text(
            content.x + 12,
            footer_y + 18,
            if self.model.is_full() {
                "Capacity reached (1,024 bytes)"
            } else {
                "1,024-byte limit | Arrow keys move | No persistent Save"
            },
            theme.text,
        );
    }
}

fn editor_columns(field: Rect) -> usize {
    field
        .width
        .saturating_sub(14)
        .checked_div(TextSize::Display.advance() as u32)
        .unwrap_or(0) as usize
}

fn editor_rows(field: Rect) -> usize {
    field.height.saturating_sub(14).checked_div(18).unwrap_or(0) as usize
}

fn editor_line_column(bytes: &[u8], cursor: usize) -> (usize, usize) {
    let cursor = cursor.min(bytes.len());
    let line = bytes[..cursor]
        .iter()
        .filter(|byte| **byte == b'\n')
        .count();
    let column = bytes[..cursor]
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(cursor, |index| cursor - index - 1);
    (line, column)
}

fn editor_line_bounds(bytes: &[u8], line: usize) -> Option<(usize, usize)> {
    let newline_count = bytes.iter().filter(|byte| **byte == b'\n').count();
    if line > newline_count {
        return None;
    }
    let mut start = 0;
    for _ in 0..line {
        let next = bytes.get(start..)?.iter().position(|byte| *byte == b'\n')?;
        start += next + 1;
    }
    if start == bytes.len() {
        return Some((start, start));
    }
    let end = bytes[start..]
        .iter()
        .position(|byte| *byte == b'\n')
        .map_or(bytes.len(), |offset| start + offset);
    Some((start, end))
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
            Self::Notes(notes) => notes.handle_event(event, theme),
            Self::FileExplorer(explorer) => explorer.handle_event(event, theme),
            Self::DocumentViewer(viewer) => viewer.handle_event(event),
            #[cfg(feature = "dos-hello")]
            Self::DosHello(dos) => {
                if matches!(
                    event,
                    Event::Close { .. }
                        | Event::Key {
                            key: Key::Escape,
                            pressed: true
                        }
                ) {
                    return Ok(ApplicationOutcome::request_close());
                }
                let changed = matches!(event, Event::Resize { .. });
                if let Event::Resize { bounds, .. } = event {
                    dos.bounds = bounds;
                }
                ApplicationOutcome {
                    view_invalidated: changed,
                    ..ApplicationOutcome::no_action()
                }
            }
            #[cfg(feature = "dos-console")]
            Self::DosConsole(dos) => dos.handle_event(event),
            #[cfg(feature = "dos-console")]
            Self::DosVga(dos) => dos.handle_event(event),
            #[cfg(feature = "dos-console")]
            Self::DosLab(dos) => dos.handle_event(event),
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
            Self::Notes(notes) => notes.bounds = bounds,
            Self::FileExplorer(explorer) => explorer.set_bounds(bounds),
            Self::DocumentViewer(viewer) => viewer.set_bounds(bounds),
            #[cfg(feature = "dos-hello")]
            Self::DosHello(dos) => dos.bounds = bounds,
            #[cfg(feature = "dos-console")]
            Self::DosConsole(dos) => dos.bounds = bounds,
            #[cfg(feature = "dos-console")]
            Self::DosVga(dos) => dos.bounds = bounds,
            #[cfg(feature = "dos-console")]
            Self::DosLab(dos) => dos.bounds = bounds,
        }
    }

    fn render_content(&self, surface: &mut Surface<'_>, bounds: Rect, theme: Theme) {
        match self {
            Self::Counter(counter) => counter.render_content(surface, bounds, theme),
            Self::Calculator(calculator) => calculator.render(surface, bounds, theme),
            Self::Editor(editor) => editor.render(surface, bounds, theme),
            Self::Notes(notes) => notes.render(surface, bounds, theme),
            Self::FileExplorer(explorer) => explorer.render(surface, bounds, theme),
            Self::DocumentViewer(viewer) => viewer.render(surface, bounds, theme),
            #[cfg(feature = "dos-hello")]
            Self::DosHello(dos) => dos.render(surface, bounds, theme),
            #[cfg(feature = "dos-console")]
            Self::DosConsole(dos) => dos.render(surface, bounds, theme),
            #[cfg(feature = "dos-console")]
            Self::DosVga(dos) => dos.render(surface, bounds, theme),
            #[cfg(feature = "dos-console")]
            Self::DosLab(dos) => dos.render(surface, bounds, theme),
        }
    }

    fn bounds(&self) -> Rect {
        match self {
            Self::Counter(counter) => counter.bounds(),
            Self::Calculator(calculator) => calculator.bounds,
            Self::Editor(editor) => editor.bounds,
            Self::Notes(notes) => notes.bounds,
            Self::FileExplorer(explorer) => explorer.bounds(),
            Self::DocumentViewer(viewer) => viewer.bounds(),
            #[cfg(feature = "dos-hello")]
            Self::DosHello(dos) => dos.bounds,
            #[cfg(feature = "dos-console")]
            Self::DosConsole(dos) => dos.bounds,
            #[cfg(feature = "dos-console")]
            Self::DosVga(dos) => dos.bounds,
            #[cfg(feature = "dos-console")]
            Self::DosLab(dos) => dos.bounds,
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

pub fn create_notes_instance() -> Result<NativeApplication, ApplicationFailure> {
    Ok(NativeApplication::Notes(NotesViewerInstance::new()))
}

pub fn create_file_explorer_instance() -> Result<NativeApplication, ApplicationFailure> {
    Ok(NativeApplication::FileExplorer(Explorer::new()))
}

pub fn create_document_viewer_instance() -> Result<NativeApplication, ApplicationFailure> {
    Ok(NativeApplication::DocumentViewer(DocumentViewer::new()))
}

#[cfg(feature = "dos-hello")]
pub fn create_dos_hello_instance() -> Result<NativeApplication, ApplicationFailure> {
    Ok(NativeApplication::DosHello(DosHelloInstance::new()))
}

#[cfg(feature = "dos-console")]
pub fn create_dos_console_instance() -> Result<NativeApplication, ApplicationFailure> {
    Ok(NativeApplication::DosConsole(DosConsoleInstance::new()))
}

#[cfg(feature = "dos-console")]
pub fn create_dos_vga_instance() -> Result<NativeApplication, ApplicationFailure> {
    Ok(NativeApplication::DosVga(DosVgaInstance::new()))
}

#[cfg(feature = "dos-console")]
pub fn create_dos_lab_instance() -> Result<NativeApplication, ApplicationFailure> {
    Ok(NativeApplication::DosLab(DosLabInstance::new()))
}

fn calculator_controls(bounds: Rect, theme: Theme) -> [(u8, Rect); 17] {
    let content = app_content_bounds(bounds, theme);
    let width = content.width.saturating_sub(20).min(280);
    let cell = (width / 4).max(32);
    let grid_width = cell.saturating_mul(4);
    let left = content.x + content.width.saturating_sub(grid_width) as i32 / 2;
    let height = 25u32;
    let gap = 4u32;
    let top = content.y + 64;
    let layout: [(u8, usize, usize); 16] = [
        (7, 0, 0),
        (8, 0, 1),
        (9, 0, 2),
        (13, 0, 3),
        (4, 1, 0),
        (5, 1, 1),
        (6, 1, 2),
        (12, 1, 3),
        (1, 2, 0),
        (2, 2, 1),
        (3, 2, 2),
        (11, 2, 3),
        (16, 3, 0),
        (0, 3, 1),
        (15, 3, 2),
        (10, 3, 3),
    ];
    let mut output = [(0, Rect::default()); 17];
    for (index, (code, row, column)) in layout.into_iter().enumerate() {
        output[index] = (
            code,
            Rect::new(
                left + column as i32 * (cell + gap) as i32,
                top + row as i32 * (height + gap) as i32,
                cell.saturating_sub(gap),
                height,
            ),
        );
    }
    output[16] = (
        14,
        Rect::new(
            left,
            top + 4 * (height + gap) as i32,
            grid_width.saturating_sub(gap),
            height,
        ),
    );
    output
}

fn operation_symbol(operation: CalculatorOperation) -> char {
    match operation {
        CalculatorOperation::Add => '+',
        CalculatorOperation::Subtract => '-',
        CalculatorOperation::Multiply => '*',
        CalculatorOperation::Divide => '/',
    }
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
        content.y + 32,
        content.width.saturating_sub(24),
        content.height.saturating_sub(62),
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

/// Fits the Mode 13h image into its client rectangle as a 4:3 display.
pub fn mode13_display_rect(content: Rect) -> Rect {
    if content.is_empty() {
        return Rect::new(content.x, content.y, 0, 0);
    }
    let max_width = content.width as u64;
    let max_height = content.height as u64;
    let (width, height) = if max_width * 3 <= max_height * 4 {
        (max_width as u32, ((max_width * 3) / 4) as u32)
    } else {
        (((max_height * 4) / 3) as u32, max_height as u32)
    };
    Rect::new(
        content.x + (content.width.saturating_sub(width) / 2) as i32,
        content.y + (content.height.saturating_sub(height) / 2) as i32,
        width,
        height,
    )
}

#[cfg(test)]
mod tests;
