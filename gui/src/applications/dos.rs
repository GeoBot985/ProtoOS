//! Desktop views and event handling for the DOS applications.
use super::*;

#[cfg(feature = "dos-console")]
pub struct DosConsoleInstance {
    pub(super) bounds: Rect,
    session: crate::dos_execution::DosConsoleSession,
}

#[cfg(feature = "dos-console")]
pub struct DosVgaInstance {
    pub(super) bounds: Rect,
    session: crate::dos_execution::DosVgaSession,
}

#[cfg(feature = "dos-console")]
pub struct DosLabInstance {
    pub(super) bounds: Rect,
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
        let available = self
            .protected_output
            .len()
            .saturating_sub(self.protected_output_len);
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

    pub(super) fn render(&self, surface: &mut Surface<'_>, content: Rect, theme: Theme) {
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
                let ch = if byte.is_ascii_graphic() || byte == b' ' {
                    byte
                } else {
                    b'?'
                };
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
                if y > display.y + display.height as i32 - 14 {
                    break;
                }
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

    pub(super) fn handle_event(&mut self, event: Event) -> ApplicationOutcome {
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

    pub(super) fn render(&self, surface: &mut Surface<'_>, content: Rect, theme: Theme) {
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

    pub(super) fn handle_event(&mut self, event: Event) -> ApplicationOutcome {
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

    pub(super) fn render(&self, surface: &mut Surface<'_>, content: Rect, theme: Theme) {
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

    pub(super) fn handle_event(&mut self, event: Event) -> ApplicationOutcome {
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
    pub(super) bounds: Rect,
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

    pub(super) fn render(&self, surface: &mut Surface<'_>, content: Rect, theme: Theme) {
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
