//! Shared experimental application definitions and models used by hosted tests
//! and the native GUI-03 shell. This is a toolkit-level registry, not an OS ABI.
use crate::{
    app::{Action, AppError, Application, draw_button},
    event::{Event, Key},
    file_explorer::{DocumentViewer, Explorer},
    geometry::{Point, Rect},
    renderer::Surface,
    runtime::{ApplicationFailure, ApplicationOutcome, ApplicationSignal, RuntimeApplication},
    theme::{Theme, VisualState},
    widgets::{ListView, TextViewport, WidgetEvent},
};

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

#[cfg(feature = "dos-console")]
pub struct DosConsoleInstance {
    bounds: Rect,
    session: crate::dos_execution::DosConsoleSession,
}

#[cfg(feature = "dos-console")]
pub struct DosVgaInstance {
    bounds: Rect,
    session: crate::dos_execution::DosVgaSession,
}

#[cfg(feature = "dos-console")]
pub struct DosLabInstance {
    bounds: Rect,
    selected: usize,
    session: Option<crate::dos_execution::DosLabSession>,
    protected_output: [u8; 256],
    protected_output_len: usize,
}

#[cfg(feature = "dos-console")]
impl DosLabInstance {
    pub fn new() -> Self {
        Self {
            bounds: Rect::new(0, 0, 900, 620),
            selected: 0,
            session: None,
            protected_output: [0; 256],
            protected_output_len: 0,
        }
    }

    pub fn append_protected_output(&mut self, bytes: &[u8]) -> usize {
        let available = self.protected_output.len().saturating_sub(self.protected_output_len);
        let copied = available.min(bytes.len());
        self.protected_output[self.protected_output_len..self.protected_output_len + copied]
            .copy_from_slice(&bytes[..copied]);
        self.protected_output_len += copied;
        copied
    }

    pub fn session(&self) -> Option<&crate::dos_execution::DosLabSession> {
        self.session.as_ref()
    }

    pub fn session_mut(&mut self) -> Option<&mut crate::dos_execution::DosLabSession> {
        self.session.as_mut()
    }

    pub fn advance_session(&mut self) -> Option<crate::dos_execution::SessionStatus> {
        let session = self.session.as_mut()?;
        let specimen = crate::dos_catalog::CATALOG
            .iter()
            .find(|item| item.id == session.specimen_id())?;
        Some(session.advance(specimen))
    }

    fn selected_specimen(&self) -> &'static crate::dos_catalog::DosSpecimen {
        &crate::dos_catalog::CATALOG[self.selected]
    }

    fn run_selected(&mut self) {
        self.session.take();
        self.session = Some(crate::dos_execution::DosLabSession::new(
            self.selected_specimen(),
        ));
    }

    fn select(&mut self, index: usize) {
        if index >= crate::dos_catalog::CATALOG.len() || index == self.selected {
            return;
        }
        let was_active = self
            .session
            .as_ref()
            .is_some_and(crate::dos_execution::DosLabSession::active);
        self.session.take();
        self.selected = index;
        if was_active {
            self.run_selected();
        }
    }

    fn render(&self, surface: &mut Surface<'_>, content: Rect, theme: Theme) {
        use crate::{
            dos_execution::{ExpectationResult, ObservedOutcome, SessionStatus},
            renderer::Color,
        };
        surface.fill_rect(content, Color::rgb(24, 28, 36));
        let catalog = Rect::new(
            content.x + 6,
            content.y + 28,
            206,
            content.height.saturating_sub(36),
        );
        surface.text(catalog.x, content.y + 10, "PROGRAM CATALOG", theme.focus);
        for (index, specimen) in crate::dos_catalog::CATALOG.iter().enumerate() {
            let row = Rect::new(
                catalog.x,
                catalog.y + (index as i32 * 34),
                catalog.width,
                30,
            );
            if index == self.selected {
                surface.fill_rect(row, theme.focus);
            }
            surface.text(row.x + 4, row.y + 4, specimen.name, theme.text);
            surface.text(row.x + 4, row.y + 17, specimen.category, theme.text);
        }
        surface.stroke_rect(catalog, 1, theme.frame);

        let main_x = content.x + 222;
        draw_button(
            surface,
            Rect::new(main_x, content.y + 4, 56, 22),
            "Run",
            theme,
            VisualState::Normal,
        );
        draw_button(
            surface,
            Rect::new(main_x + 62, content.y + 4, 56, 22),
            "Stop",
            theme,
            VisualState::Normal,
        );
        draw_button(
            surface,
            Rect::new(main_x + 124, content.y + 4, 56, 22),
            "Reset",
            theme,
            VisualState::Normal,
        );
        surface.text(
            main_x,
            content.y + 34,
            self.selected_specimen().id,
            theme.focus,
        );
        let display = Rect::new(
            main_x,
            content.y + 52,
            content.width.saturating_sub(232).min(450),
            content.height.saturating_sub(200),
        );
        surface.fill_rect(display, Color::rgb(8, 10, 12));
        if self.selected_specimen().profile == crate::dos_catalog::ExecutionProfile::Graphics {
            if let Some(session) = self.session.as_ref() {
                if session.snapshot_pixel(0).is_some() {
                    let area = mode13_display_rect(display);
                    for y in 0..area.height {
                        for x in 0..area.width {
                            let sx = (x as u64 * 320 / area.width.max(1) as u64) as usize;
                            let sy = (y as u64 * 200 / area.height.max(1) as u64) as usize;
                            let pixel = session
                                .snapshot_pixel(sy.min(199) * 320 + sx.min(319))
                                .unwrap_or(0);
                            let (r, g, b) = crate::dos_execution::palette_rgb(pixel);
                            surface.set_pixel(
                                area.x + x as i32,
                                area.y + y as i32,
                                Color::rgb(r, g, b),
                            );
                        }
                    }
                } else {
                    surface.text(
                        display.x + 8,
                        display.y + 10,
                        "VGA frame not captured",
                        theme.text,
                    );
                }
            } else {
                surface.text(
                    display.x + 8,
                    display.y + 10,
                    "Select Run to execute",
                    theme.text,
                );
            }
        } else if self.protected_output_len != 0 {
            let mut x = display.x + 8;
            let mut y = display.y + 10;
            for &byte in &self.protected_output[..self.protected_output_len] {
                if byte == b'\n' {
                    y += 14;
                    x = display.x + 8;
                    continue;
                }
                if byte == b'\r' {
                    continue;
                }
                let ch = if byte.is_ascii_graphic() || byte == b' ' { byte } else { b'?' };
                surface.text(
                    x,
                    y,
                    core::str::from_utf8(&[ch]).unwrap_or("?"),
                    Color::rgb(185, 255, 190),
                );
                x += 7;
                if x > display.x + display.width as i32 - 8 {
                    y += 14;
                    x = display.x + 8;
                }
                if y > display.y + display.height as i32 - 14 { break; }
            }
        } else if let Some(session) = self.session.as_ref() {
            let mut x = display.x + 8;
            let mut y = display.y + 10;
            for &byte in session.output() {
                if byte == b'\n' {
                    y += 14;
                    x = display.x + 8;
                    continue;
                }
                if byte == b'\r' {
                    continue;
                }
                let ch = if byte.is_ascii_graphic() || byte == b' ' {
                    byte as char
                } else {
                    '?'
                };
                surface.text(
                    x,
                    y,
                    core::str::from_utf8(&[ch as u8]).unwrap_or("?"),
                    Color::rgb(185, 255, 190),
                );
                x += 7;
                if x > display.x + display.width as i32 - 8 {
                    y += 14;
                    x = display.x + 8;
                }
                if y > display.y + display.height as i32 - 14 {
                    break;
                }
            }
        } else {
            surface.text(
                display.x + 8,
                display.y + 10,
                "Select Run to execute",
                theme.text,
            );
        }
        surface.stroke_rect(display, 1, theme.frame);

        let diag_y = display.y + display.height as i32 + 8;
        surface.text(main_x, diag_y, "DIAGNOSTICS", theme.focus);
        let (
            state,
            observed,
            expectation,
            instructions,
            operations,
            video,
            writes,
            accepted,
            rejected,
            code,
        ) = if let Some(s) = self.session.as_ref() {
            (
                match s.status() {
                    SessionStatus::Running => "RUNNING",
                    SessionStatus::WaitingForInput => "WAITING",
                    SessionStatus::Completed => "COMPLETE",
                    SessionStatus::Error => "ERROR",
                    SessionStatus::WorkspaceOccupied => "OCCUPIED",
                    SessionStatus::Stale => "STOPPED",
                },
                match s.observed() {
                    ObservedOutcome::NotRun => "NOT_RUN",
                    ObservedOutcome::Running => "RUNNING",
                    ObservedOutcome::WaitingForInput => "WAITING",
                    ObservedOutcome::Terminated => "TERMINATED",
                    ObservedOutcome::UnsupportedOpcode => "UNSUPPORTED_OPCODE",
                    ObservedOutcome::UnsupportedInterrupt => "UNSUPPORTED_INTERRUPT",
                    ObservedOutcome::UnsupportedDosService => "UNSUPPORTED_DOS_SERVICE",
                    ObservedOutcome::BudgetExceeded => "BUDGET_EXCEEDED",
                    ObservedOutcome::Error => "ERROR",
                    ObservedOutcome::Cancelled => "CANCELLED",
                    ObservedOutcome::WorkspaceOccupied => "WORKSPACE_OCCUPIED",
                },
                match s.expectation() {
                    ExpectationResult::NotAssessed => "NOT_ASSESSED",
                    ExpectationResult::Pass => "PASS",
                    ExpectationResult::ExpectedFailure => "EXPECTED_FAILURE",
                    ExpectationResult::Mismatch => "MISMATCH",
                },
                s.instructions(),
                s.operations(),
                s.video_mode(),
                s.vga_write_count(),
                s.accepted_input(),
                s.rejected_input(),
                s.exit_code(),
            )
        } else {
            ("NOT_RUN", "NOT_RUN", "NOT_ASSESSED", 0, 0, 3, 0, 0, 0, None)
        };
        let mut text = [0u8; 128];
        let mut len = append_console_text(&mut text, 0, b"State: ");
        len = append_console_text(&mut text, len, state.as_bytes());
        len = append_console_text(&mut text, len, b"  Observed: ");
        len = append_console_text(&mut text, len, observed.as_bytes());
        len = append_console_text(&mut text, len, b"  Expected: ");
        len = append_console_text(&mut text, len, expectation.as_bytes());
        if let Ok(line) = core::str::from_utf8(&text[..len]) {
            surface.text(main_x, diag_y + 18, line, theme.text);
        }
        let mut counts = [0u8; 128];
        let mut len = append_console_text(&mut counts, 0, b"Instructions: ");
        len = append_console_decimal(&mut counts, len, instructions);
        len = append_console_text(&mut counts, len, b"  Operations: ");
        len = append_console_decimal(&mut counts, len, operations);
        len = append_console_text(&mut counts, len, b"  INT21 01/02/08/09/4C: ");
        if let Some(s) = self.session.as_ref() {
            for (index, count) in [
                s.ah01_calls(),
                s.ah02_calls(),
                s.ah08_calls(),
                s.ah09_calls(),
                s.ah4c_calls(),
            ]
            .iter()
            .enumerate()
            {
                if index != 0 {
                    len = append_console_text(&mut counts, len, b"/");
                }
                len = append_console_decimal(&mut counts, len, *count);
            }
        } else {
            len = append_console_text(&mut counts, len, b"0/0/0/0/0");
        }
        if let Ok(line) = core::str::from_utf8(&counts[..len]) {
            surface.text(main_x, diag_y + 34, line, theme.text);
        }
        let mut video_line = [0u8; 128];
        let mut len = append_console_text(&mut video_line, 0, b"Video: ");
        len = append_console_decimal(&mut video_line, len, video as u32);
        len = append_console_text(&mut video_line, len, b"  VGA writes: ");
        len = append_console_decimal(&mut video_line, len, writes);
        len = append_console_text(&mut video_line, len, b"  Input +/rejected: ");
        len = append_console_decimal(&mut video_line, len, accepted);
        len = append_console_text(&mut video_line, len, b"/");
        len = append_console_decimal(&mut video_line, len, rejected);
        len = append_console_text(&mut video_line, len, b"  Exit: ");
        len = if let Some(value) = code {
            append_console_decimal(&mut video_line, len, value as u32)
        } else {
            append_console_text(&mut video_line, len, b"-")
        };
        if let Ok(line) = core::str::from_utf8(&video_line[..len]) {
            surface.text(main_x, diag_y + 50, line, theme.text);
        }
        let mut lifecycle = [0u8; 128];
        let mut len = append_console_text(&mut lifecycle, 0, b"Captured output: ");
        len = append_console_decimal(
            &mut lifecycle,
            len,
            self.session.as_ref().map_or(0, |s| s.output().len()) as u32,
        );
        len = append_console_text(&mut lifecycle, len, b"  Queue: ");
        len = append_console_decimal(
            &mut lifecycle,
            len,
            self.session.as_ref().map_or(0, |s| s.queued_input()) as u32,
        );
        len = append_console_text(&mut lifecycle, len, b"/");
        len = append_console_decimal(
            &mut lifecycle,
            len,
            self.session.as_ref().map_or(0, |s| s.peak_queued_input()),
        );
        len = append_console_text(&mut lifecycle, len, b"  Workspace: ");
        len = append_console_text(
            &mut lifecycle,
            len,
            if self
                .session
                .as_ref()
                .is_some_and(crate::dos_execution::DosLabSession::active)
            {
                b"OWNED"
            } else {
                b"RELEASED"
            },
        );
        if let Ok(line) = core::str::from_utf8(&lifecycle[..len]) {
            surface.text(main_x, diag_y + 66, line, theme.text);
        }
        if let Some(session) = self.session.as_ref() {
            let diag = session.diagnostic();
            if diag.opcode.is_some() || diag.interrupt.is_some() {
                let mut fault = [0u8; 96];
                let mut len = append_console_text(&mut fault, 0, b"Fault CS:IP ");
                len = append_console_hex(&mut fault, len, diag.instruction_cs);
                len = append_console_text(&mut fault, len, b":");
                len = append_console_hex(&mut fault, len, diag.instruction_ip);
                if let Some(op) = diag.opcode {
                    len = append_console_text(&mut fault, len, b" opcode ");
                    len = append_console_hex(&mut fault, len, op as u16);
                }
                if let Some(int) = diag.interrupt {
                    len = append_console_text(&mut fault, len, b" INT ");
                    len = append_console_hex(&mut fault, len, int as u16);
                }
                if let Some(svc) = diag.dos_service {
                    len = append_console_text(&mut fault, len, b" AH=");
                    len = append_console_hex(&mut fault, len, svc as u16);
                }
                if let Ok(line) = core::str::from_utf8(&fault[..len]) {
                    surface.text(main_x, diag_y + 82, line, theme.focus);
                }
            }
        }
    }

    fn handle_event(&mut self, event: Event) -> ApplicationOutcome {
        use crate::dos_catalog::CATALOG;
        match event {
            Event::Close { .. } => return ApplicationOutcome::request_close(),
            Event::Resize { bounds, .. } => self.bounds = bounds,
            Event::Key {
                key: Key::Up,
                pressed: true,
            } => self.select(self.selected.saturating_sub(1)),
            Event::Key {
                key: Key::Down,
                pressed: true,
            } => self.select((self.selected + 1).min(CATALOG.len() - 1)),
            Event::Key {
                key: Key::Enter,
                pressed: true,
            } => self.run_selected(),
            Event::Key {
                key: Key::Character(ch),
                pressed: true,
            } => {
                let graphics = self.selected_specimen().profile
                    == crate::dos_catalog::ExecutionProfile::Graphics;
                if let Some(session) = self.session.as_mut() {
                    if ch.is_ascii() {
                        let byte = if graphics {
                            ch.to_ascii_lowercase() as u8
                        } else {
                            ch as u8
                        };
                        session.enqueue_byte(byte);
                    }
                }
            }
            Event::Key {
                key: Key::Backspace,
                pressed: true,
            } => {
                if let Some(s) = self.session.as_mut() {
                    s.enqueue_byte(8);
                }
            }
            Event::Key {
                key: Key::Escape,
                pressed: true,
            } => {
                if let Some(s) = self.session.as_mut() {
                    s.enqueue_byte(0x1b);
                }
            }
            Event::PointerButton {
                position,
                pressed: true,
            } => {
                let local_x = position.x - self.bounds.x - 2;
                let local_y = position.y - self.bounds.y - 32;
                if local_y >= 28 && local_x >= 6 && local_x < 212 {
                    let row = ((local_y - 28) / 34) as usize;
                    self.select(row);
                } else if (4..26).contains(&local_y) {
                    if (222..278).contains(&local_x) {
                        self.run_selected();
                    } else if (284..340).contains(&local_x) {
                        if let Some(s) = self.session.as_mut() {
                            s.stop();
                        }
                    } else if (346..402).contains(&local_x) {
                        self.session.take();
                    }
                }
            }
            Event::Key { pressed: false, .. } | Event::PointerButton { pressed: false, .. } => {}
            _ => {}
        }
        ApplicationOutcome {
            state_changed: true,
            view_invalidated: true,
            ..ApplicationOutcome::no_action()
        }
    }
}

#[cfg(feature = "dos-console")]
impl DosVgaInstance {
    pub fn new() -> Self {
        Self {
            bounds: Rect::new(0, 0, 680, 540),
            session: crate::dos_execution::DosVgaSession::new(),
        }
    }
    pub fn session(&self) -> &crate::dos_execution::DosVgaSession {
        &self.session
    }
    pub fn session_mut(&mut self) -> &mut crate::dos_execution::DosVgaSession {
        &mut self.session
    }

    fn render(&self, surface: &mut Surface<'_>, content: Rect, theme: Theme) {
        use crate::{dos_execution::SessionStatus, renderer::Color};
        surface.fill_rect(content, Color::rgb(8, 8, 12));
        if self.session.snapshot_pixel(0).is_none() {
            let label = match self.session.status() {
                SessionStatus::Running => "Starting DOS VGA execution...",
                SessionStatus::WaitingForInput => "Waiting for A/D/W/S or Escape",
                SessionStatus::Completed => "DOS program completed",
                SessionStatus::Error => "DOS program error",
                SessionStatus::WorkspaceOccupied => "DOS workspace is occupied",
                SessionStatus::Stale => "DOS session ended",
            };
            surface.text(content.x + 12, content.y + 12, label, theme.focus);
            return;
        }
        let display = mode13_display_rect(content);
        for y in 0..display.height {
            let source_y = (y as u64 * 200 / display.height.max(1) as u64) as usize;
            for x in 0..display.width {
                let source_x = (x as u64 * 320 / display.width.max(1) as u64) as usize;
                let index = self
                    .session
                    .snapshot_pixel(source_y.min(199) * 320 + source_x.min(319))
                    .unwrap_or(0);
                let (r, g, b) = crate::dos_execution::palette_rgb(index);
                surface.set_pixel(
                    display.x + x as i32,
                    display.y + y as i32,
                    Color::rgb(r, g, b),
                );
            }
        }
        if self.session.status() == SessionStatus::Completed {
            let bar = Rect::new(content.x, content.y, content.width, 18);
            surface.fill_rect(bar, Color::BLACK);
            let mut text = [0u8; 48];
            let length = append_console_text(&mut text, 0, b"Completed; exit code ");
            let length = append_console_decimal(
                &mut text,
                length,
                self.session.exit_code().unwrap_or(0) as u32,
            );
            if let Ok(label) = core::str::from_utf8(&text[..length]) {
                surface.text(content.x + 6, content.y + 5, label, Color::WHITE);
            }
        }
    }

    fn handle_event(&mut self, event: Event) -> ApplicationOutcome {
        match event {
            Event::Close { .. } => return ApplicationOutcome::request_close(),
            Event::Key {
                key: Key::Escape,
                pressed: true,
            } => {
                self.session.enqueue_byte(0x1b);
            }
            Event::Key {
                key: Key::Character(ch),
                pressed: true,
            } => {
                let byte = match ch.to_ascii_lowercase() {
                    'a' | 'd' | 'w' | 's' => ch.to_ascii_lowercase() as u8,
                    _ => {
                        return ApplicationOutcome::no_action();
                    }
                };
                self.session.enqueue_byte(byte);
            }
            Event::Key { pressed: false, .. } => return ApplicationOutcome::no_action(),
            Event::Resize { bounds, .. } => self.bounds = bounds,
            _ => return ApplicationOutcome::no_action(),
        }
        ApplicationOutcome {
            state_changed: true,
            view_invalidated: true,
            ..ApplicationOutcome::no_action()
        }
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

#[cfg(feature = "dos-console")]
impl DosConsoleInstance {
    pub fn new() -> Self {
        Self {
            bounds: Rect::new(0, 0, 520, 340),
            session: crate::dos_execution::DosConsoleSession::new(),
        }
    }

    pub fn session(&self) -> &crate::dos_execution::DosConsoleSession {
        &self.session
    }

    pub fn session_mut(&mut self) -> &mut crate::dos_execution::DosConsoleSession {
        &mut self.session
    }

    fn render(&self, surface: &mut Surface<'_>, content: Rect, theme: Theme) {
        use crate::dos_execution::SessionStatus;
        surface.fill_rect(content, crate::renderer::Color::rgb(10, 18, 14));
        let console_text = crate::renderer::Color::rgb(185, 255, 185);
        let status = match self.session.status() {
            SessionStatus::Running => "Running DOS slice...",
            SessionStatus::WaitingForInput => "Waiting for input (ASCII / Enter)",
            SessionStatus::Completed => "Program completed",
            SessionStatus::Error => "Program error",
            SessionStatus::WorkspaceOccupied => "DOS workspace is occupied",
            SessionStatus::Stale => "Session ended",
        };
        surface.text(content.x + 12, content.y + 10, status, theme.focus);
        let mut line = [0u8; 96];
        let mut line_len = 0usize;
        let mut y = content.y + 34;
        for &byte in self.session.output() {
            if byte == b'\r' {
                continue;
            }
            if byte == b'\n' || line_len == line.len() {
                draw_console_line(surface, &line[..line_len], content.x + 12, y, console_text);
                line_len = 0;
                y += 18;
                if y > content
                    .y
                    .saturating_add(content.height as i32)
                    .saturating_sub(48)
                {
                    break;
                }
                if byte == b'\n' {
                    continue;
                }
            }
            line[line_len] = if byte.is_ascii_graphic() || byte == b' ' {
                byte
            } else {
                b'?'
            };
            line_len += 1;
        }
        if line_len != 0
            && y <= content
                .y
                .saturating_add(content.height as i32)
                .saturating_sub(48)
        {
            draw_console_line(surface, &line[..line_len], content.x + 12, y, console_text);
        }
        let mut details = [0u8; 64];
        let mut len = append_console_text(&mut details, 0, b"Instructions: ");
        len = append_console_decimal(&mut details, len, self.session.instructions());
        len = append_console_text(&mut details, len, b"  Queued: ");
        len = append_console_decimal(&mut details, len, self.session.queued_input() as u32);
        if let Ok(text) = core::str::from_utf8(&details[..len]) {
            surface.text(
                content.x + 12,
                content.y + content.height as i32 - 30,
                text,
                console_text,
            );
        }
        if let Some(code) = self.session.exit_code() {
            let mut text = [0u8; 32];
            let len = append_console_text(&mut text, 0, b"Exit code: ");
            let end = append_console_decimal(&mut text, len, code as u32);
            if let Ok(value) = core::str::from_utf8(&text[..end]) {
                surface.text(
                    content.x + 12,
                    content.y + content.height as i32 - 14,
                    value,
                    console_text,
                );
            }
        }
    }

    fn handle_event(&mut self, event: Event) -> ApplicationOutcome {
        match event {
            Event::Close { .. }
            | Event::Key {
                key: Key::Escape,
                pressed: true,
            } => {
                return ApplicationOutcome::request_close();
            }
            Event::Key {
                key: Key::Character(ch),
                pressed: true,
            } => {
                if ch.is_ascii() && (' '..='~').contains(&ch) {
                    self.session.enqueue_byte(ch as u8);
                } else {
                    self.session.reject_input();
                }
                return ApplicationOutcome {
                    state_changed: true,
                    view_invalidated: true,
                    ..ApplicationOutcome::no_action()
                };
            }
            Event::Key {
                key: Key::Enter,
                pressed: true,
            } => {
                self.session.enqueue_byte(b'\r');
                return ApplicationOutcome {
                    state_changed: true,
                    view_invalidated: true,
                    ..ApplicationOutcome::no_action()
                };
            }
            Event::Key {
                key: Key::Backspace,
                pressed: true,
            } => self.session.ignore_input(),
            Event::Key { pressed: false, .. } => self.session.ignore_input(),
            Event::Resize { bounds, .. } => self.bounds = bounds,
            _ => {}
        }
        let changed = matches!(event, Event::Resize { .. });
        ApplicationOutcome {
            view_invalidated: changed,
            ..ApplicationOutcome::no_action()
        }
    }
}

#[cfg(feature = "dos-console")]
fn draw_console_line(
    surface: &mut Surface<'_>,
    bytes: &[u8],
    x: i32,
    y: i32,
    color: crate::renderer::Color,
) {
    if let Ok(text) = core::str::from_utf8(bytes) {
        surface.text(x, y, text, color);
    }
}

#[cfg(feature = "dos-console")]
fn append_console_text(out: &mut [u8], mut at: usize, value: &[u8]) -> usize {
    for &byte in value {
        if at == out.len() {
            break;
        }
        out[at] = byte;
        at += 1;
    }
    at
}

#[cfg(feature = "dos-console")]
fn append_console_decimal(out: &mut [u8], at: usize, value: u32) -> usize {
    let mut digits = [0u8; 10];
    let mut count = 0;
    let mut remaining = value;
    loop {
        digits[count] = b'0' + (remaining % 10) as u8;
        count += 1;
        remaining /= 10;
        if remaining == 0 {
            break;
        }
    }
    let mut end = at;
    for digit in digits[..count].iter().rev() {
        if end == out.len() {
            break;
        }
        out[end] = *digit;
        end += 1;
    }
    end
}

#[cfg(feature = "dos-hello")]
fn append_console_hex(out: &mut [u8], mut at: usize, value: u16) -> usize {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    for shift in [12, 8, 4, 0] {
        if at < out.len() {
            out[at] = DIGITS[((value >> shift) & 0xf) as usize];
            at += 1;
        }
    }
    at
}

#[cfg(feature = "dos-hello")]
pub struct DosHelloInstance {
    bounds: Rect,
    result: crate::dos_execution::ExecutionResult,
}

#[cfg(feature = "dos-hello")]
impl DosHelloInstance {
    pub fn new() -> Self {
        let mut application = Self {
            bounds: Rect::new(0, 0, 420, 240),
            result: crate::dos_execution::ExecutionResult::running(),
        };
        application.result = crate::dos_execution::run_hello();
        application
    }

    pub const fn result(&self) -> crate::dos_execution::ExecutionResult {
        self.result
    }

    fn render(&self, surface: &mut Surface<'_>, content: Rect, theme: Theme) {
        surface.fill_rect(content, theme.window);
        let status = match self.result.status {
            crate::dos_execution::ExecutionStatus::Running => "Status: Running",
            crate::dos_execution::ExecutionStatus::Completed => "Status: Completed",
            crate::dos_execution::ExecutionStatus::Error => "Status: Error",
            crate::dos_execution::ExecutionStatus::WorkspaceOccupied => {
                "Status: Error (workspace occupied)"
            }
        };
        surface.text(content.x + 12, content.y + 12, status, theme.text);
        let output_len = self.result.output[..self.result.output_len]
            .iter()
            .rposition(|byte| *byte != b'\r' && *byte != b'\n')
            .map_or(0, |index| index + 1);
        let output = core::str::from_utf8(&self.result.output[..output_len])
            .unwrap_or("[invalid DOS output encoding]");
        surface.text(content.x + 12, content.y + 40, output, theme.text);
        if let Some(code) = self.result.exit_code {
            let mut text = [0u8; 32];
            let prefix = b"Exit code: 0x";
            text[..prefix.len()].copy_from_slice(prefix);
            const HEX: &[u8; 16] = b"0123456789ABCDEF";
            text[prefix.len()] = HEX[(code >> 4) as usize];
            text[prefix.len() + 1] = HEX[(code & 0x0f) as usize];
            text[prefix.len() + 2..prefix.len() + 4].copy_from_slice(b" (");
            let decimal_len = if code >= 100 {
                text[prefix.len() + 4] = b'0' + code / 100;
                text[prefix.len() + 5] = b'0' + (code / 10) % 10;
                text[prefix.len() + 6] = b'0' + code % 10;
                3
            } else if code >= 10 {
                text[prefix.len() + 4] = b'0' + code / 10;
                text[prefix.len() + 5] = b'0' + code % 10;
                2
            } else {
                text[prefix.len() + 4] = b'0' + code;
                1
            };
            let end = prefix.len() + 4 + decimal_len;
            text[end] = b')';
            if let Ok(line) = core::str::from_utf8(&text[..=end]) {
                surface.text(content.x + 12, content.y + 68, line, theme.text);
            }
        } else if let Some(error) = self.result.error {
            surface.text(
                content.x + 12,
                content.y + 68,
                dos_error_label(error),
                theme.text,
            );
        }
    }
}

#[cfg(feature = "dos-hello")]
fn dos_error_label(error: protoos_dos16::Error) -> &'static str {
    use protoos_dos16::Error;
    match error {
        Error::Empty => "Error: invalid empty .COM input",
        Error::TooLarge => "Error: .COM input is too large",
        Error::UnsupportedOpcode(_) => "Error: unsupported instruction",
        Error::UnsupportedDosFunction(_) => "Error: unsupported DOS service",
        Error::InstructionBudget => "Error: instruction budget exhausted",
        _ => "Error: DOS execution failed",
    }
}

#[cfg(feature = "dos-hello")]
impl Default for DosHelloInstance {
    fn default() -> Self {
        Self::new()
    }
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
        let list_width = (content.width / 3).clamp(92, 156);
        let inner = Rect::new(
            content.x + gap,
            content.y + gap,
            content.width.saturating_sub((gap * 2) as u32),
            content.height.saturating_sub((gap * 2) as u32),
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
        surface.text(list.x, list.y.saturating_sub(12), "Notes", theme.text);
        surface.text(
            text.x,
            text.y.saturating_sub(12),
            "Selected note",
            theme.text,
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
                key: Key::Character(character),
                pressed: true,
            } => {
                match character {
                    '0'..='9' => self.model.digit(character as u8 - b'0'),
                    '+' => self.model.add(),
                    '=' => self.model.equals(),
                    'c' | 'C' => self.model.clear(),
                    _ => return ApplicationOutcome::no_action(),
                }
                ApplicationOutcome {
                    state_changed: true,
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
                    self.model.equals();
                    ApplicationOutcome {
                        state_changed: true,
                        view_invalidated: true,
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
    fn mode13_display_fit_preserves_four_to_three_and_letterboxes() {
        let wide = mode13_display_rect(Rect::new(10, 20, 800, 480));
        assert_eq!(wide, Rect::new(90, 20, 640, 480));
        assert_eq!(wide.width as u64 * 3, wide.height as u64 * 4);
        let square = mode13_display_rect(Rect::new(0, 0, 300, 300));
        assert_eq!(square, Rect::new(0, 37, 300, 225));
        assert_eq!(square.width as u64 * 3, square.height as u64 * 4);
        assert_eq!(
            mode13_display_rect(Rect::new(1, 2, 0, 20)),
            Rect::new(1, 2, 0, 0)
        );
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
    fn calculator_accepts_keyboard_digits_operators_and_clear() {
        let mut calculator = CalculatorInstance::new();
        let theme = Theme::BLUE;
        let press = |calculator: &mut CalculatorInstance, key| {
            calculator.handle_event(Event::Key { key, pressed: true }, theme)
        };

        for key in [
            Key::Character('1'),
            Key::Character('+'),
            Key::Character('6'),
            Key::Enter,
        ] {
            assert!(press(&mut calculator, key).view_invalidated);
        }
        assert_eq!(calculator.value(), 7);

        press(&mut calculator, Key::Character('C'));
        assert_eq!(calculator.value(), 0);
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

    #[test]
    fn notes_instances_select_scroll_and_keep_state_independent() {
        let mut first = NotesViewerInstance::new();
        let second = NotesViewerInstance::new();
        let theme = Theme::BLUE;
        assert_eq!(
            definition(NOTES_VIEWER_APP_ID).unwrap().menu_label,
            "Notes Viewer"
        );

        for _ in 0..3 {
            first.handle_event(
                Event::Key {
                    key: Key::Down,
                    pressed: true,
                },
                theme,
            );
        }
        assert_eq!(first.list.selected(), Some(3));
        assert_eq!(first.viewport.text(), NOTES[3].1);
        assert_eq!(second.list.selected(), Some(0));
        assert_eq!(second.viewport.first_line(), 0);

        let mut bounds = first.bounds;
        bounds.height = 110;
        first.handle_event(Event::Resize { window: 1, bounds }, theme);
        first.handle_event(
            Event::Key {
                key: Key::Tab,
                pressed: true,
            },
            theme,
        );
        let scroll = first.handle_event(
            Event::Key {
                key: Key::Down,
                pressed: true,
            },
            theme,
        );
        assert_eq!(scroll.signal.map(|signal| signal.code), Some(11));
        assert!(first.viewport.first_line() > 0);
        assert_eq!(second.viewport.first_line(), 0);
        assert!(
            first
                .handle_event(
                    Event::Key {
                        key: Key::Escape,
                        pressed: true
                    },
                    theme
                )
                .close_requested
        );
    }
}
