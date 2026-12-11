//! Bounded GUI-07 file and read-only document models. These are private
//! experimental application details, not a filesystem or application ABI.
use crate::{
    app::draw_button,
    event::{Event, Key},
    geometry::{Point, Rect},
    renderer::{Surface, TextSize, text_width},
    runtime::{ApplicationOutcome, ApplicationSignal},
    theme::{Theme, VisualState},
    widgets::WrappedLines,
};

pub const PAGE_CAPACITY: usize = 8;
pub const NAME_CAPACITY: usize = 260;
pub const PATH_CAPACITY: usize = 260;
pub const DOCUMENT_CAPACITY: usize = 4096;
const EXPLORER_DOUBLE_CLICK_TICKS: u8 = 5;
pub const SIGNAL_DOCUMENT_NEXT_CHUNK: u16 = 80;
pub const SIGNAL_DOCUMENT_PREVIOUS_CHUNK: u16 = 81;
pub const SIGNAL_NAVIGATE: u16 = 70;
pub const SIGNAL_PARENT: u16 = 71;
pub const SIGNAL_REFRESH: u16 = 72;
pub const SIGNAL_OPEN: u16 = 73;
pub const SIGNAL_PAGE: u16 = 74;
pub const SIGNAL_ITEM_SELECTED: u16 = 75;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PendingExplorerClick {
    row: u8,
    ticks_remaining: u8,
    released: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FsAction {
    Refresh,
    Parent,
    Navigate,
    Open,
    UnsupportedNameEncoding,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FsRequest {
    pub action: FsAction,
    pub path: [u8; PATH_CAPACITY],
    pub path_len: u16,
    pub page: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: [u16; NAME_CAPACITY],
    pub name_len: u16,
    pub size: u32,
    pub is_directory: bool,
}

impl Entry {
    pub const EMPTY: Self = Self {
        name: [0; NAME_CAPACITY],
        name_len: 0,
        size: 0,
        is_directory: false,
    };

    pub fn from_utf16(name: &[u16], size: u32, is_directory: bool) -> Option<Self> {
        if name.is_empty() || name.len() > NAME_CAPACITY {
            return None;
        }
        let mut entry = Self::EMPTY;
        entry.name[..name.len()].copy_from_slice(name);
        entry.name_len = name.len() as u16;
        entry.size = size;
        entry.is_directory = is_directory;
        Some(entry)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Page {
    pub entries: [Entry; PAGE_CAPACITY],
    pub len: u8,
    pub total: u32,
    pub page: u16,
}

impl Page {
    pub const EMPTY: Self = Self {
        entries: [Entry::EMPTY; PAGE_CAPACITY],
        len: 0,
        total: 0,
        page: 0,
    };

    pub fn push(&mut self, entry: Entry) -> bool {
        let index = self.len as usize;
        if index == PAGE_CAPACITY {
            return false;
        }
        self.entries[index] = entry;
        self.len += 1;
        true
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExplorerStatus {
    Unavailable,
    Ready,
    Empty,
    Error,
    UnsupportedNameEncoding,
}

pub struct Explorer {
    bounds: Rect,
    path: [u8; PATH_CAPACITY],
    path_len: u16,
    page: Page,
    selected: Option<u8>,
    status: ExplorerStatus,
    pending_click: Option<PendingExplorerClick>,
    select_page_edge: Option<bool>,
}

impl Explorer {
    pub const fn new() -> Self {
        Self {
            bounds: Rect::new(0, 0, 520, 380),
            path: [0; PATH_CAPACITY],
            path_len: 0,
            page: Page::EMPTY,
            selected: None,
            status: ExplorerStatus::Unavailable,
            pending_click: None,
            select_page_edge: None,
        }
    }

    pub fn current_path(&self) -> &[u8] {
        &self.path[..self.path_len as usize]
    }

    pub fn selected_entry(&self) -> Option<Entry> {
        self.page.entries.get(self.selected? as usize).copied()
    }

    pub fn request_for(&self, code: u16, value: u64) -> Option<FsRequest> {
        let action = match code {
            SIGNAL_REFRESH => FsAction::Refresh,
            SIGNAL_PARENT => FsAction::Parent,
            SIGNAL_NAVIGATE => FsAction::Navigate,
            SIGNAL_OPEN => FsAction::Open,
            SIGNAL_PAGE => FsAction::Refresh,
            _ => return None,
        };
        let mut request = FsRequest {
            action,
            path: self.path,
            path_len: self.path_len,
            page: self.page.page,
        };
        if code == SIGNAL_PAGE {
            let next = value.min(u16::MAX as u64) as u16;
            if (next as usize).saturating_mul(PAGE_CAPACITY) >= self.page.total as usize
                && self.page.total != 0
            {
                return None;
            }
            request.page = next;
            return Some(request);
        }
        if matches!(action, FsAction::Navigate | FsAction::Open) {
            let entry = *self.page.entries.get(value as usize)?;
            if entry.name_len == 0 {
                return None;
            }
            let name = &entry.name[..entry.name_len as usize];
            if !name.iter().all(|unit| *unit > 0 && *unit <= 0x7f) {
                request.action = FsAction::UnsupportedNameEncoding;
                return Some(request);
            }
            let mut length = request.path_len as usize;
            if action == FsAction::Navigate {
                // A child directory always starts at its first page; the
                // current page belongs to the parent listing only.
                request.page = 0;
                if length != 0 {
                    request.path[length] = b'/';
                    length += 1;
                }
                if length
                    .checked_add(name.len())
                    .filter(|end| *end < PATH_CAPACITY)
                    .is_none()
                {
                    return None;
                }
                for unit in name {
                    request.path[length] = *unit as u8;
                    length += 1;
                }
                request.path_len = length as u16;
            } else {
                if length != 0 {
                    request.path[length] = b'/';
                    length += 1;
                }
                if length
                    .checked_add(name.len())
                    .filter(|end| *end < PATH_CAPACITY)
                    .is_none()
                {
                    return None;
                }
                for unit in name {
                    request.path[length] = *unit as u8;
                    length += 1;
                }
                request.path_len = length as u16;
            }
        } else if action == FsAction::Parent {
            let path = &request.path[..request.path_len as usize];
            if let Some(separator) = path.iter().rposition(|byte| *byte == b'/') {
                request.path_len = separator as u16;
                request.path[separator..].fill(0);
            } else {
                request.path_len = 0;
                request.path.fill(0);
            }
            request.page = 0;
        }
        Some(request)
    }

    pub fn show_error(&mut self) {
        self.status = ExplorerStatus::Error;
    }

    pub fn show_unavailable(&mut self) {
        self.status = ExplorerStatus::Unavailable;
    }

    pub fn show_unsupported_name_encoding(&mut self) {
        self.status = ExplorerStatus::UnsupportedNameEncoding;
    }

    pub fn page(&self) -> Page {
        self.page
    }

    pub fn apply_page(&mut self, path: &[u8], page: Page) -> bool {
        if path.len() >= PATH_CAPACITY || !path.is_ascii() || page.len as usize > PAGE_CAPACITY {
            self.status = ExplorerStatus::Error;
            return false;
        }
        if page.entries[..page.len as usize]
            .iter()
            .any(|entry| entry.name_len == 0 || entry.name_len as usize > NAME_CAPACITY)
        {
            self.status = ExplorerStatus::Error;
            return false;
        }
        self.path = [0; PATH_CAPACITY];
        self.path[..path.len()].copy_from_slice(path);
        self.path_len = path.len() as u16;
        self.page = page;
        self.selected = self
            .select_page_edge
            .take()
            .map(|last| if last { page.len.saturating_sub(1) } else { 0 })
            .filter(|_| page.len != 0);
        self.pending_click = None;
        self.status = if page.total == 0 {
            ExplorerStatus::Empty
        } else {
            ExplorerStatus::Ready
        };
        true
    }

    fn request(&self, code: u16, value: u64) -> ApplicationOutcome {
        ApplicationOutcome {
            state_changed: false,
            view_invalidated: false,
            title_changed: None,
            close_requested: false,
            action: None,
            signal: Some(ApplicationSignal { code, value }),
        }
    }

    pub fn handle_event(&mut self, event: Event, theme: Theme) -> ApplicationOutcome {
        match event {
            Event::Close { .. }
            | Event::Key {
                key: Key::Escape,
                pressed: true,
            } => {
                self.pending_click = None;
                ApplicationOutcome::request_close()
            }
            Event::InputReset => {
                self.pending_click = None;
                ApplicationOutcome::no_action()
            }
            Event::Resize { bounds, .. } => {
                self.pending_click = None;
                let changed = self.bounds != bounds;
                self.bounds = bounds;
                ApplicationOutcome {
                    view_invalidated: changed,
                    ..ApplicationOutcome::no_action()
                }
            }
            Event::Key {
                key: Key::Up,
                pressed: true,
            } => {
                self.pending_click = None;
                if self.page.len == 0 {
                    return ApplicationOutcome::no_action();
                }
                match self.selected {
                    Some(index) if index > 0 => {
                        self.selected = Some(index - 1);
                        ApplicationOutcome::state_and_view_changed()
                    }
                    Some(0) if self.page.page > 0 => {
                        self.select_page_edge = Some(true);
                        self.request(SIGNAL_PAGE, self.page.page as u64 - 1)
                    }
                    None => {
                        self.selected = Some(0);
                        ApplicationOutcome::state_and_view_changed()
                    }
                    _ => ApplicationOutcome::no_action(),
                }
            }
            Event::Key {
                key: Key::Down,
                pressed: true,
            } => {
                self.pending_click = None;
                if self.page.len == 0 {
                    return ApplicationOutcome::no_action();
                }
                match self.selected {
                    Some(index) if index + 1 < self.page.len => {
                        self.selected = Some(index + 1);
                        ApplicationOutcome::state_and_view_changed()
                    }
                    Some(_)
                        if (self.page.page as u32 + 1) * (PAGE_CAPACITY as u32)
                            < self.page.total =>
                    {
                        self.select_page_edge = Some(false);
                        self.request(SIGNAL_PAGE, self.page.page as u64 + 1)
                    }
                    None => {
                        self.selected = Some(0);
                        ApplicationOutcome::state_and_view_changed()
                    }
                    _ => ApplicationOutcome::no_action(),
                }
            }
            Event::Key {
                key: Key::Backspace,
                pressed: true,
            } => {
                self.pending_click = None;
                self.request(SIGNAL_PARENT, 0)
            }
            Event::Key {
                key: Key::Right,
                pressed: true,
            } => {
                self.pending_click = None;
                self.request(SIGNAL_PAGE, (self.page.page as u64).saturating_add(1))
            }
            Event::Key {
                key: Key::Left,
                pressed: true,
            } if self.page.page > 0 => {
                self.pending_click = None;
                self.request(SIGNAL_PAGE, self.page.page as u64 - 1)
            }
            Event::Key {
                key: Key::Enter,
                pressed: true,
            } => {
                self.pending_click = None;
                self.activate_selection()
            }
            Event::PointerButton {
                position,
                pressed: true,
            } if self.toolbar_up(position, theme) => {
                self.pending_click = None;
                self.request(SIGNAL_PARENT, 0)
            }
            Event::PointerButton {
                position,
                pressed: true,
            } if self.toolbar_refresh(position, theme) => {
                self.pending_click = None;
                self.request(SIGNAL_REFRESH, 0)
            }
            Event::PointerButton {
                position,
                pressed: true,
            } if self.toolbar_page(position, theme, true) => {
                self.pending_click = None;
                self.request(SIGNAL_PAGE, (self.page.page as u64).saturating_add(1))
            }
            Event::PointerButton {
                position,
                pressed: true,
            } if self.toolbar_page(position, theme, false) && self.page.page > 0 => {
                self.pending_click = None;
                self.request(SIGNAL_PAGE, self.page.page as u64 - 1)
            }
            Event::PointerButton {
                position,
                pressed: true,
            } => {
                let Some(index) = self.row_at(position, theme) else {
                    self.pending_click = None;
                    let changed = self.selected.is_some();
                    self.selected = None;
                    return ApplicationOutcome {
                        state_changed: changed,
                        view_invalidated: changed,
                        ..ApplicationOutcome::no_action()
                    };
                };
                let activate = self.pending_click.is_some_and(|pending| {
                    pending.row == index && pending.ticks_remaining > 0 && pending.released
                });
                if activate {
                    self.pending_click = None;
                    self.selected = Some(index);
                    self.activate_selection()
                } else {
                    let changed = self.selected != Some(index);
                    self.selected = Some(index);
                    self.pending_click = Some(PendingExplorerClick {
                        row: index,
                        ticks_remaining: EXPLORER_DOUBLE_CLICK_TICKS,
                        released: false,
                    });
                    ApplicationOutcome {
                        state_changed: changed,
                        view_invalidated: changed,
                        ..self.request(SIGNAL_ITEM_SELECTED, index as u64)
                    }
                }
            }
            Event::PointerButton {
                position,
                pressed: false,
            } => {
                let row = self.row_at(position, theme);
                match self.pending_click.as_mut() {
                    Some(pending) if row == Some(pending.row) => pending.released = true,
                    Some(_) => self.pending_click = None,
                    None => {}
                }
                ApplicationOutcome::no_action()
            }
            _ => ApplicationOutcome::no_action(),
        }
    }

    pub fn double_click_pending(&self) -> bool {
        self.pending_click.is_some()
    }

    pub fn cancel_pending_click(&mut self) {
        self.pending_click = None;
    }

    pub fn advance_double_click_tick(&mut self) {
        if let Some(mut pending) = self.pending_click {
            if pending.ticks_remaining <= 1 {
                self.pending_click = None;
            } else {
                pending.ticks_remaining -= 1;
                self.pending_click = Some(pending);
            }
        }
    }

    fn activate_selection(&mut self) -> ApplicationOutcome {
        self.pending_click = None;
        let Some(index) = self.selected else {
            return ApplicationOutcome::no_action();
        };
        let Some(entry) = self.page.entries.get(index as usize) else {
            return ApplicationOutcome::no_action();
        };
        self.request(
            if entry.is_directory {
                SIGNAL_NAVIGATE
            } else {
                SIGNAL_OPEN
            },
            index as u64,
        )
    }

    fn toolbar_up(&self, point: Point, theme: Theme) -> bool {
        let content = content_bounds(self.bounds, theme);
        Rect::new(content.x + 8, content.y + 4, 42, 26).contains(point)
    }
    fn toolbar_refresh(&self, point: Point, theme: Theme) -> bool {
        let content = content_bounds(self.bounds, theme);
        Rect::new(content.x + 56, content.y + 4, 72, 26).contains(point)
    }
    fn toolbar_page(&self, point: Point, theme: Theme, next: bool) -> bool {
        let content = content_bounds(self.bounds, theme);
        let x = if next {
            content.x + 220
        } else {
            content.x + 166
        };
        Rect::new(x, content.y + 4, 48, 26).contains(point)
    }
    fn row_at(&self, point: Point, theme: Theme) -> Option<u8> {
        let content = content_bounds(self.bounds, theme);
        let top = content.y + 88;
        if point.x < content.x + 4
            || point.x >= content.x + content.width as i32 - 4
            || point.y < top
        {
            return None;
        }
        let index = ((point.y - top) / 24) as usize;
        (index < self.page.len as usize).then_some(index as u8)
    }

    pub fn render(&self, surface: &mut Surface<'_>, bounds: Rect, theme: Theme) {
        // Runtime rendering receives the compositor's client rectangle.
        // Hit testing derives the same rectangle from the full window bounds.
        let content = bounds;
        surface.fill_rect(content, theme.window);
        let path = core::str::from_utf8(self.current_path()).unwrap_or("/");
        draw_button(
            surface,
            Rect::new(content.x + 8, content.y + 4, 42, 26),
            "Up",
            theme,
            VisualState::Normal,
        );
        draw_button(
            surface,
            Rect::new(content.x + 56, content.y + 4, 72, 26),
            "Refresh",
            theme,
            VisualState::Normal,
        );
        draw_button(
            surface,
            Rect::new(content.x + 166, content.y + 4, 48, 26),
            "Prev",
            theme,
            if self.page.page == 0 {
                VisualState::Disabled
            } else {
                VisualState::Normal
            },
        );
        draw_button(
            surface,
            Rect::new(content.x + 220, content.y + 4, 48, 26),
            "Next",
            theme,
            if (self.page.page as u32 + 1) * PAGE_CAPACITY as u32 >= self.page.total {
                VisualState::Disabled
            } else {
                VisualState::Normal
            },
        );
        draw_button(
            surface,
            Rect::new(
                content.x + content.width as i32 - 104,
                content.y + 4,
                96,
                26,
            ),
            "READ-ONLY",
            theme,
            VisualState::Disabled,
        );
        surface.text(content.x + 8, content.y + 36, "Location:", theme.text);
        let mut path_buffer = [0u8; PATH_CAPACITY];
        let path_label = clipped_path(
            path,
            content.width.saturating_sub(112) as usize / TextSize::Compact.advance() as usize,
            &mut path_buffer,
        );
        surface.text(
            content.x + 86,
            content.y + 36,
            if path.is_empty() { "/" } else { path_label },
            theme.text,
        );
        surface.fill_rect(
            Rect::new(
                content.x + 4,
                content.y + 64,
                content.width.saturating_sub(8),
                1,
            ),
            theme.frame,
        );
        surface.text_sized(
            content.x + 10,
            content.y + 68,
            "Type",
            theme.text,
            TextSize::Display,
        );
        surface.text_sized(
            content.x + 62,
            content.y + 68,
            "Name",
            theme.text,
            TextSize::Display,
        );
        surface.text_sized(
            content.x + content.width as i32 - 76,
            content.y + 68,
            "Size",
            theme.text,
            TextSize::Display,
        );
        let list_top = content.y + 88;
        let list_bottom = content.y + content.height as i32 - 30;
        let visible_rows = list_bottom.saturating_sub(list_top).max(0) as usize / 24;
        if self.status == ExplorerStatus::Unavailable {
            surface.text(
                content.x + 12,
                list_top + 8,
                "Read-only volume unavailable",
                theme.text,
            );
        } else if self.status == ExplorerStatus::Empty {
            surface.text(
                content.x + 12,
                list_top + 8,
                "This folder is empty",
                theme.text,
            );
        } else if self.status == ExplorerStatus::UnsupportedNameEncoding {
            surface.text(
                content.x + 12,
                list_top + 8,
                "Unsupported filename encoding",
                theme.text,
            );
        } else if self.status == ExplorerStatus::Error {
            surface.text(
                content.x + 12,
                list_top + 8,
                "Could not read this folder",
                theme.text,
            );
        } else {
            for (index, entry) in self.page.entries[..self.page.len as usize]
                .iter()
                .take(visible_rows)
                .enumerate()
            {
                let y = list_top + index as i32 * 24;
                if self.selected == Some(index as u8) {
                    surface.fill_rect(
                        Rect::new(content.x + 4, y, content.width.saturating_sub(8), 22),
                        theme.focus,
                    );
                }
                draw_file_icon(surface, content.x + 12, y + 4, entry.is_directory, theme);
                surface.text(
                    content.x + 34,
                    y + 3,
                    if entry.is_directory { "Folder" } else { "File" },
                    theme.text,
                );
                let mut name_bytes = [0u8; NAME_CAPACITY];
                let name = &entry.name[..entry.name_len as usize];
                let supported = name.iter().all(|unit| *unit <= 0x7f);
                let name_x = content.x + 82;
                let size_x = content.x + content.width as i32 - 76;
                let available = size_x.saturating_sub(name_x + 8).max(0) as usize
                    / TextSize::Display.advance() as usize;
                let mut label_len = 0usize;
                if supported {
                    let count = name.len().min(available);
                    for unit in name.iter().take(count) {
                        name_bytes[label_len] = *unit as u8;
                        label_len += 1;
                    }
                    if name.len() > available && available >= 3 {
                        label_len = available;
                        name_bytes[label_len - 3..label_len].copy_from_slice(b"...");
                    }
                } else {
                    let unavailable = b"Unsupported filename encoding";
                    label_len = unavailable.len().min(available);
                    name_bytes[..label_len].copy_from_slice(&unavailable[..label_len]);
                }
                let display_name = core::str::from_utf8(&name_bytes[..label_len]).unwrap_or("");
                surface.text_sized(name_x, y + 3, display_name, theme.text, TextSize::Display);
                if !entry.is_directory {
                    let mut size = [0u8; 16];
                    let label = format_size(entry.size, &mut size);
                    surface.text(size_x, y + 3, label, theme.text);
                }
            }
        }
        surface.fill_rect(
            Rect::new(
                content.x + 4,
                content.y + content.height as i32 - 26,
                content.width.saturating_sub(8),
                1,
            ),
            theme.frame,
        );
        let first = self.page.page as u32 * PAGE_CAPACITY as u32;
        let shown = (visible_rows as u8).min(self.page.len);
        let last = first.saturating_add(shown as u32);
        let mut footer = [0u8; 48];
        let footer_len = make_status(&mut footer, first, last, self.page.total, self.status);
        surface.text(
            content.x + 8,
            content.y + content.height as i32 - 20,
            core::str::from_utf8(&footer[..footer_len]).unwrap_or("Read-only volume"),
            theme.text,
        );
    }

    pub fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }
    pub fn bounds(&self) -> Rect {
        self.bounds
    }
}

fn content_bounds(bounds: Rect, theme: Theme) -> Rect {
    Rect::new(
        bounds.x + theme.border_width as i32,
        bounds.y + theme.title_height as i32,
        bounds.width.saturating_sub(theme.border_width * 2),
        bounds
            .height
            .saturating_sub(theme.title_height + theme.border_width),
    )
}

fn format_size(size: u32, buffer: &mut [u8; 16]) -> &str {
    let (value, suffix) = if size < 1024 {
        (size, b" B" as &[u8])
    } else if size < 1024 * 1024 {
        (size / 1024, b" KB" as &[u8])
    } else {
        (size / (1024 * 1024), b" MB" as &[u8])
    };
    let mut n = value;
    let mut digits = [0u8; 10];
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
        buffer[index] = digits[len - 1 - index];
    }
    buffer[len..len + suffix.len()].copy_from_slice(suffix);
    core::str::from_utf8(&buffer[..len + suffix.len()]).unwrap_or("")
}

fn clipped_path<'a>(
    path: &'a str,
    max_chars: usize,
    buffer: &'a mut [u8; PATH_CAPACITY],
) -> &'a str {
    if path.len() <= max_chars {
        return path;
    }
    if max_chars < 4 {
        return "...";
    }
    let suffix = &path[path.len() - (max_chars - 3)..];
    buffer[..3].copy_from_slice(b"...");
    buffer[3..max_chars].copy_from_slice(suffix.as_bytes());
    core::str::from_utf8(&buffer[..max_chars]).unwrap_or("...")
}

fn draw_file_icon(surface: &mut Surface<'_>, x: i32, y: i32, directory: bool, theme: Theme) {
    if directory {
        surface.fill_rect(
            Rect::new(x, y + 3, 14, 10),
            crate::renderer::Color::rgb(220, 164, 54),
        );
        surface.fill_rect(
            Rect::new(x + 1, y + 1, 6, 4),
            crate::renderer::Color::rgb(238, 194, 88),
        );
        surface.stroke_rect(Rect::new(x, y + 1, 14, 12), 1, theme.frame);
    } else {
        surface.fill_rect(Rect::new(x + 2, y, 10, 14), crate::renderer::Color::WHITE);
        surface.stroke_rect(Rect::new(x + 2, y, 10, 14), 1, theme.frame);
        surface.fill_rect(Rect::new(x + 4, y + 4, 6, 1), theme.frame);
        surface.fill_rect(Rect::new(x + 4, y + 7, 6, 1), theme.frame);
        surface.fill_rect(Rect::new(x + 4, y + 10, 5, 1), theme.frame);
    }
}

fn make_status(
    buffer: &mut [u8; 48],
    first: u32,
    last: u32,
    total: u32,
    status: ExplorerStatus,
) -> usize {
    let text: &[u8] = match status {
        ExplorerStatus::Unavailable => b"Filesystem unavailable",
        ExplorerStatus::Error => b"Request failed | Read-only volume",
        ExplorerStatus::UnsupportedNameEncoding => b"Unsupported filename encoding",
        ExplorerStatus::Empty => b"0 entries | Read-only volume",
        ExplorerStatus::Ready => b"",
    };
    if !text.is_empty() {
        buffer[..text.len()].copy_from_slice(text);
        return text.len();
    }
    let mut index = 0;
    for (value, suffix) in [
        (first.saturating_add(1), b"-" as &[u8]),
        (last, b" of " as &[u8]),
        (total, b" entries | Read-only volume" as &[u8]),
    ] {
        let mut digits = [0u8; 10];
        let mut count = 0;
        let mut number = value;
        loop {
            digits[count] = b'0' + (number % 10) as u8;
            count += 1;
            number /= 10;
            if number == 0 {
                break;
            }
        }
        for digit in digits[..count].iter().rev() {
            buffer[index] = *digit;
            index += 1;
        }
        buffer[index..index + suffix.len()].copy_from_slice(suffix);
        index += suffix.len();
    }
    index
}

pub struct DocumentViewer {
    bounds: Rect,
    name: [u8; 64],
    name_len: u8,
    path: [u8; PATH_CAPACITY],
    path_len: u16,
    text: [u8; DOCUMENT_CAPACITY],
    text_len: u16,
    file_len: u64,
    file_offset: u64,
    scroll: u16,
    skip_initial_lf: bool,
    valid: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocumentChunkDirection {
    Forward,
    Backward,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DocumentReadRequest {
    pub name: [u8; 64],
    pub name_len: u8,
    pub path: [u8; PATH_CAPACITY],
    pub path_len: u16,
    pub offset: u64,
    pub direction: DocumentChunkDirection,
}

impl DocumentViewer {
    pub const fn new() -> Self {
        Self {
            bounds: Rect::new(0, 0, 560, 420),
            name: [0; 64],
            name_len: 0,
            path: [0; PATH_CAPACITY],
            path_len: 0,
            text: [0; DOCUMENT_CAPACITY],
            text_len: 0,
            file_len: 0,
            file_offset: 0,
            scroll: 0,
            skip_initial_lf: false,
            valid: false,
        }
    }
    pub fn set_document(&mut self, name: &str, text: &[u8]) -> bool {
        self.set_file_chunk(name, b"", text, text.len() as u64, 0)
    }

    pub fn set_file_chunk(
        &mut self,
        name: &str,
        path: &[u8],
        text: &[u8],
        file_len: u64,
        file_offset: u64,
    ) -> bool {
        if name.len() > self.name.len()
            || path.len() >= PATH_CAPACITY
            || !path.is_ascii()
            || text.len() > self.text.len()
            || file_offset
                .checked_add(text.len() as u64)
                .is_none_or(|end| end > file_len)
            || (text.is_empty() && file_offset < file_len)
            || core::str::from_utf8(text).is_err()
            || text
                .iter()
                .any(|b| *b == 0 || (*b < 0x20 && !matches!(*b, b'\n' | b'\r' | b'\t')))
        {
            self.valid = false;
            return false;
        }
        let continues_crlf = self.valid
            && self.file_len == file_len
            && self.file_offset.checked_add(self.text_len as u64) == Some(file_offset)
            && self.path_len as usize == path.len()
            && &self.path[..self.path_len as usize] == path
            && self.text_len != 0
            && self.text[self.text_len as usize - 1] == b'\r'
            && text.first() == Some(&b'\n');
        self.name = [0; 64];
        self.name[..name.len()].copy_from_slice(name.as_bytes());
        self.name_len = name.len() as u8;
        self.path = [0; PATH_CAPACITY];
        self.path[..path.len()].copy_from_slice(path);
        self.path_len = path.len() as u16;
        self.text = [0; DOCUMENT_CAPACITY];
        self.text[..text.len()].copy_from_slice(text);
        self.text_len = text.len() as u16;
        self.file_len = file_len;
        self.file_offset = file_offset;
        self.scroll = 0;
        self.skip_initial_lf = continues_crlf;
        self.valid = true;
        true
    }

    fn max_scroll(&self) -> u16 {
        let max_chars = self
            .bounds
            .width
            .saturating_sub(20)
            .checked_div(6)
            .unwrap_or(0) as usize;
        let visible = self
            .bounds
            .height
            .saturating_sub(50)
            .checked_div(18)
            .unwrap_or(0) as usize;
        self.wrapped_line_count(max_chars)
            .saturating_sub(visible)
            .min(u16::MAX as usize) as u16
    }

    fn wrapped_line_count(&self, max_chars: usize) -> usize {
        if max_chars == 0 {
            return 0;
        }
        let text = core::str::from_utf8(&self.text[..self.text_len as usize]).unwrap_or("");
        let text = if self.skip_initial_lf {
            text.strip_prefix('\n').unwrap_or(text)
        } else {
            text
        };
        WrappedLines::new(text, max_chars).count()
    }

    pub fn read_request(&self, code: u16, value: u64) -> Option<DocumentReadRequest> {
        if !self.valid || self.path_len == 0 {
            return None;
        }
        let (offset, direction) = match code {
            SIGNAL_DOCUMENT_NEXT_CHUNK => {
                let next = self.file_offset.checked_add(self.text_len as u64)?;
                if value != next || next >= self.file_len {
                    return None;
                }
                (next, DocumentChunkDirection::Forward)
            }
            SIGNAL_DOCUMENT_PREVIOUS_CHUNK => {
                if value != self.file_offset || self.file_offset == 0 {
                    return None;
                }
                (self.file_offset, DocumentChunkDirection::Backward)
            }
            _ => return None,
        };
        Some(DocumentReadRequest {
            name: self.name,
            name_len: self.name_len,
            path: self.path,
            path_len: self.path_len,
            offset,
            direction,
        })
    }

    pub fn apply_chunk(
        &mut self,
        request: DocumentReadRequest,
        text: &[u8],
        file_len: u64,
        actual_offset: u64,
    ) -> bool {
        let expected = match request.direction {
            DocumentChunkDirection::Forward => {
                self.read_request(SIGNAL_DOCUMENT_NEXT_CHUNK, request.offset)
            }
            DocumentChunkDirection::Backward => {
                self.read_request(SIGNAL_DOCUMENT_PREVIOUS_CHUNK, request.offset)
            }
        };
        if expected != Some(request)
            || (request.direction == DocumentChunkDirection::Forward
                && actual_offset != request.offset)
            || (request.direction == DocumentChunkDirection::Backward
                && (actual_offset >= request.offset
                    || actual_offset.checked_add(text.len() as u64) != Some(request.offset)))
        {
            self.valid = false;
            return false;
        }
        let name =
            core::str::from_utf8(&request.name[..request.name_len as usize]).unwrap_or("Document");
        if !self.set_file_chunk(
            name,
            &request.path[..request.path_len as usize],
            text,
            file_len,
            actual_offset,
        ) {
            return false;
        }
        if request.direction == DocumentChunkDirection::Backward {
            self.scroll = self.max_scroll();
        }
        true
    }

    pub fn show_read_error(&mut self) {
        self.valid = false;
    }

    fn request(&self, code: u16, value: u64) -> ApplicationOutcome {
        ApplicationOutcome {
            state_changed: false,
            view_invalidated: false,
            title_changed: None,
            close_requested: false,
            action: None,
            signal: Some(ApplicationSignal { code, value }),
        }
    }
    pub fn handle_event(&mut self, event: Event) -> ApplicationOutcome {
        match event {
            Event::Close { .. }
            | Event::Key {
                key: Key::Escape,
                pressed: true,
            } => ApplicationOutcome::request_close(),
            Event::Resize { bounds, .. } => {
                let changed = bounds != self.bounds;
                self.bounds = bounds;
                ApplicationOutcome {
                    view_invalidated: changed,
                    ..ApplicationOutcome::no_action()
                }
            }
            Event::Key {
                key: Key::Down,
                pressed: true,
            }
            | Event::Key {
                key: Key::Enter,
                pressed: true,
            } => {
                let previous = self.scroll;
                let maximum = self.max_scroll();
                if self.scroll < maximum {
                    self.scroll += 1;
                } else if let Some(next) = self
                    .file_offset
                    .checked_add(self.text_len as u64)
                    .filter(|end| *end < self.file_len)
                {
                    return self.request(SIGNAL_DOCUMENT_NEXT_CHUNK, next);
                }
                ApplicationOutcome {
                    state_changed: previous != self.scroll,
                    view_invalidated: previous != self.scroll,
                    ..ApplicationOutcome::no_action()
                }
            }
            Event::Key {
                key: Key::Up,
                pressed: true,
            } => {
                if self.scroll != 0 {
                    self.scroll -= 1;
                    ApplicationOutcome::state_and_view_changed()
                } else if self.file_offset != 0 {
                    self.request(SIGNAL_DOCUMENT_PREVIOUS_CHUNK, self.file_offset)
                } else {
                    ApplicationOutcome::no_action()
                }
            }
            _ => ApplicationOutcome::no_action(),
        }
    }
    pub fn render(&self, surface: &mut Surface<'_>, bounds: Rect, theme: Theme) {
        // `bounds` is already the compositor-provided client rectangle.
        let content = bounds;
        surface.fill_rect(content, theme.window);
        let name = core::str::from_utf8(&self.name[..self.name_len as usize]).unwrap_or("Document");
        let name_size = if text_width(name, TextSize::Display) <= content.width.saturating_sub(120)
        {
            TextSize::Display
        } else {
            TextSize::Compact
        };
        surface.text_sized(content.x + 8, content.y + 4, name, theme.text, name_size);
        surface.text(
            content.x + content.width as i32 - 90,
            content.y + 8,
            "Read-only",
            theme.text,
        );
        if !self.valid {
            surface.text(
                content.x + 8,
                content.y + 32,
                "Unsupported or unavailable text",
                theme.text,
            );
            return;
        }
        let text = core::str::from_utf8(&self.text[..self.text_len as usize]).unwrap_or("");
        let text = if self.skip_initial_lf {
            text.strip_prefix('\n').unwrap_or(text)
        } else {
            text
        };
        let line_step = TextSize::Display.line_height() as u32 + 4;
        let max_chars = content
            .width
            .saturating_sub(20)
            .checked_div(TextSize::Display.advance() as u32)
            .unwrap_or(0) as usize;
        let mut y = content.y + 32;
        if max_chars != 0 {
            for line in WrappedLines::new(text, max_chars)
                .skip(self.scroll as usize)
                .take(
                    content
                        .height
                        .saturating_sub(42)
                        .checked_div(line_step)
                        .unwrap_or(0) as usize,
                )
            {
                surface.text_sized(content.x + 8, y, line, theme.text, TextSize::Display);
                y += line_step as i32;
            }
        }
    }
    pub fn bounds(&self) -> Rect {
        self.bounds
    }
    pub fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::{PixelFormat, Surface};

    fn page_with_files(count: usize) -> Page {
        let mut page = Page::EMPTY;
        page.total = count as u32;
        for index in 0..count {
            let name = [b'A' as u16 + index as u16];
            assert!(page.push(Entry::from_utf16(&name, 1, false).unwrap()));
        }
        page
    }

    fn row_point_for_theme(explorer: &Explorer, row: usize, theme: Theme) -> Point {
        let content = content_bounds(explorer.bounds, theme);
        Point {
            x: content.x + 20,
            y: content.y + 88 + row as i32 * 24 + 4,
        }
    }

    fn row_point(explorer: &Explorer, row: usize) -> Point {
        row_point_for_theme(explorer, row, Theme::BLUE)
    }

    fn click_row_for_theme(
        explorer: &mut Explorer,
        row: usize,
        theme: Theme,
    ) -> ApplicationOutcome {
        let position = row_point_for_theme(explorer, row, theme);
        let outcome = explorer.handle_event(
            Event::PointerButton {
                position,
                pressed: true,
            },
            theme,
        );
        explorer.handle_event(
            Event::PointerButton {
                position,
                pressed: false,
            },
            theme,
        );
        outcome
    }

    fn click_row(explorer: &mut Explorer, row: usize) -> ApplicationOutcome {
        click_row_for_theme(explorer, row, Theme::BLUE)
    }

    fn pixel_rgb(pixels: &[u8], stride: usize, x: i32, y: i32) -> [u8; 3] {
        let offset = y as usize * stride + x as usize * 3;
        [pixels[offset], pixels[offset + 1], pixels[offset + 2]]
    }

    #[test]
    fn pages_are_fixed_and_reject_invalid_names_and_paths() {
        assert!(Entry::from_utf16(&[], 0, false).is_none());
        assert!(Entry::from_utf16(&[b'A' as u16; NAME_CAPACITY + 1], 0, false).is_none());
        let mut explorer = Explorer::new();
        let mut page = Page::EMPTY;
        assert!(page.push(Entry::from_utf16(&[b'A' as u16], 1, false).unwrap()));
        assert!(explorer.apply_page(b"DOCUMENTS", page));
        assert_eq!(explorer.current_path(), b"DOCUMENTS");
        assert!(!explorer.apply_page(&[b'X'; PATH_CAPACITY], Page::EMPTY));
    }

    #[test]
    fn directory_pagination_is_explicit_and_path_requests_cannot_escape_root() {
        let mut explorer = Explorer::new();
        let mut page = Page::EMPTY;
        page.total = 17;
        page.push(Entry::from_utf16(&[b'D' as u16], 0, true).unwrap());
        assert!(explorer.apply_page(b"", page));
        let next = explorer.request_for(SIGNAL_PAGE, 1).unwrap();
        assert_eq!(next.page, 1);
        assert!(explorer.request_for(SIGNAL_PAGE, 3).is_none());
        page.page = 1;
        assert!(explorer.apply_page(b"", page));
        explorer.selected = Some(0);
        let child = explorer.request_for(SIGNAL_NAVIGATE, 0).unwrap();
        assert_eq!(&child.path[..child.path_len as usize], b"D");
        assert_eq!(child.page, 0, "child navigation must start at page zero");

        let mut small_child = Page::EMPTY;
        small_child.total = 3;
        assert!(explorer.apply_page(b"D/SMALL", small_child));
        assert!(explorer.request_for(SIGNAL_PAGE, 1).is_none());
        let parent = explorer.request_for(SIGNAL_PARENT, 0).unwrap();
        assert_eq!(&parent.path[..parent.path_len as usize], b"D");
        assert_eq!(parent.page, 0, "returning to a parent resets its page");

        let mut large_child = Page::EMPTY;
        large_child.total = 10;
        assert!(explorer.apply_page(b"D/MULTI", large_child));
        assert_eq!(explorer.page().page, 0);
        assert_eq!(explorer.request_for(SIGNAL_PAGE, 1).unwrap().page, 1);

        let mut nested = Page::EMPTY;
        nested.total = 0;
        assert!(explorer.apply_page(b"D", nested));
        let parent = explorer.request_for(SIGNAL_PARENT, 0).unwrap();
        assert_eq!(parent.path_len, 0);
        assert_eq!(parent.path[0], 0);
    }

    #[test]
    fn explorer_keyboard_selection_crosses_page_edges_in_both_directions() {
        let mut explorer = Explorer::new();
        let mut first_page = page_with_files(PAGE_CAPACITY);
        first_page.total = 10;
        assert!(explorer.apply_page(b"", first_page));
        for _ in 0..PAGE_CAPACITY {
            explorer.handle_event(
                Event::Key {
                    key: Key::Down,
                    pressed: true,
                },
                Theme::BLUE,
            );
        }
        assert_eq!(explorer.selected, Some((PAGE_CAPACITY - 1) as u8));
        let next = explorer.handle_event(
            Event::Key {
                key: Key::Down,
                pressed: true,
            },
            Theme::BLUE,
        );
        assert_eq!(next.signal.unwrap().code, SIGNAL_PAGE);
        assert_eq!(next.signal.unwrap().value, 1);

        let mut second_page = Page::EMPTY;
        second_page.total = 10;
        second_page.page = 1;
        for index in 8..10 {
            assert!(second_page.push(Entry::from_utf16(&[b'A' as u16 + index], 1, false).unwrap()));
        }
        assert!(explorer.apply_page(b"", second_page));
        assert_eq!(explorer.selected, Some(0));

        let previous = explorer.handle_event(
            Event::Key {
                key: Key::Up,
                pressed: true,
            },
            Theme::BLUE,
        );
        assert_eq!(previous.signal.unwrap().code, SIGNAL_PAGE);
        assert_eq!(previous.signal.unwrap().value, 0);
        assert!(explorer.apply_page(b"", first_page));
        assert_eq!(explorer.selected, Some((PAGE_CAPACITY - 1) as u8));
    }

    #[test]
    fn document_viewer_scroll_range_includes_wrapped_long_lines() {
        let mut viewer = DocumentViewer::new();
        viewer.set_bounds(Rect::new(0, 0, 160, 104));
        assert!(viewer.set_document("long.txt", &[b'X'; 100]));
        assert_eq!(viewer.max_scroll(), 2);
        for _ in 0..5 {
            viewer.handle_event(Event::Key {
                key: Key::Down,
                pressed: true,
            });
        }
        assert_eq!(viewer.scroll, 2);
    }

    #[test]
    fn compositor_client_bounds_align_explorer_rows_and_toolbar_in_both_themes() {
        for theme in [Theme::BLUE, Theme::CLASSIC] {
            let full_bounds = Rect::new(8, 8, 520, 380);
            let mut explorer = Explorer::new();
            explorer.set_bounds(full_bounds);
            assert!(explorer.apply_page(b"PARENT", page_with_files(2)));
            let client = content_bounds(full_bounds, theme);

            for row in 0..2 {
                let selected = click_row_for_theme(&mut explorer, row, theme);
                assert_eq!(explorer.selected, Some(row as u8));
                assert_eq!(selected.signal.unwrap().value, row as u64);

                let width = 640usize;
                let height = 480usize;
                let stride = width * 3;
                let mut pixels = vec![0; stride * height];
                let mut surface = Surface::new(
                    &mut pixels,
                    width as u32,
                    height as u32,
                    stride,
                    PixelFormat::Rgb888,
                )
                .unwrap();
                surface.clear(crate::renderer::Color::BLACK);
                explorer.render(&mut surface, client, theme);
                assert_eq!(
                    pixel_rgb(
                        surface.buffer(),
                        stride,
                        client.x + 4,
                        client.y + 88 + row as i32 * 24,
                    ),
                    [theme.focus.r, theme.focus.g, theme.focus.b],
                    "the selected visible row must be rendered at its hit-tested coordinates"
                );
                assert_eq!(
                    pixel_rgb(surface.buffer(), stride, client.x, client.y),
                    [theme.window.r, theme.window.g, theme.window.b],
                    "rendering must fill the supplied client bounds without another inset"
                );

                let refresh_click = Point {
                    x: client.x + 62,
                    y: client.y + 10,
                };
                let refresh = explorer.handle_event(
                    Event::PointerButton {
                        position: refresh_click,
                        pressed: true,
                    },
                    theme,
                );
                assert_eq!(refresh.signal.unwrap().code, SIGNAL_REFRESH);
            }
        }
    }

    #[test]
    fn document_viewer_renders_inside_compositor_client_bounds_in_both_themes() {
        for theme in [Theme::BLUE, Theme::CLASSIC] {
            let full_bounds = Rect::new(8, 8, 520, 380);
            let client = content_bounds(full_bounds, theme);
            let mut viewer = DocumentViewer::new();
            viewer.set_bounds(full_bounds);
            assert!(viewer.set_document("sample.txt", b"document text"));

            let width = 640usize;
            let height = 480usize;
            let stride = width * 3;
            let mut pixels = vec![0; stride * height];
            let mut surface = Surface::new(
                &mut pixels,
                width as u32,
                height as u32,
                stride,
                PixelFormat::Rgb888,
            )
            .unwrap();
            surface.clear(crate::renderer::Color::BLACK);
            viewer.render(&mut surface, client, theme);
            assert_eq!(
                pixel_rgb(surface.buffer(), stride, client.x, client.y),
                [theme.window.r, theme.window.g, theme.window.b],
                "the viewer must render at the client origin without a second title-bar inset"
            );
        }
    }

    #[test]
    fn unsupported_utf16_names_are_not_aliased_to_an_ascii_path() {
        let mut explorer = Explorer::new();
        let mut page = Page::EMPTY;
        page.push(Entry::from_utf16(&[0x00e9], 0, false).unwrap());
        page.total = 1;
        assert!(explorer.apply_page(b"", page));
        explorer.selected = Some(0);
        let request = explorer.request_for(SIGNAL_OPEN, 0).unwrap();
        assert_eq!(request.action, FsAction::UnsupportedNameEncoding);
        assert_eq!(request.path_len, 0);
        assert_eq!(request.path[0], 0);
        explorer.show_unsupported_name_encoding();
        assert_eq!(explorer.status, ExplorerStatus::UnsupportedNameEncoding);
    }

    #[test]
    fn unavailable_filesystem_state_is_restored_after_a_failed_refresh() {
        let mut explorer = Explorer::new();
        assert_eq!(explorer.status, ExplorerStatus::Unavailable);
        explorer.show_error();
        assert_eq!(explorer.status, ExplorerStatus::Error);
        explorer.show_unavailable();
        assert_eq!(explorer.status, ExplorerStatus::Unavailable);
    }

    #[test]
    fn explorer_double_click_requires_release_same_row_and_live_interval() {
        let mut explorer = Explorer::new();
        assert!(explorer.apply_page(b"EXAMPLES", page_with_files(2)));

        let first = click_row(&mut explorer, 0);
        assert_eq!(explorer.selected, Some(0));
        assert_eq!(first.signal.unwrap().code, SIGNAL_ITEM_SELECTED);
        assert!(explorer.double_click_pending());

        let second = click_row(&mut explorer, 0);
        assert_eq!(second.signal.unwrap().code, SIGNAL_OPEN);
        assert!(!explorer.double_click_pending());
        assert!(
            explorer
                .handle_event(
                    Event::PointerButton {
                        position: row_point(&explorer, 0),
                        pressed: true
                    },
                    Theme::BLUE
                )
                .signal
                .is_some_and(|signal| signal.code == SIGNAL_ITEM_SELECTED)
        );
        explorer.handle_event(Event::InputReset, Theme::BLUE);
        assert!(!explorer.double_click_pending());
    }

    #[test]
    fn explorer_timeout_and_different_row_do_not_activate_stale_selection() {
        let mut explorer = Explorer::new();
        assert!(explorer.apply_page(b"EXAMPLES", page_with_files(2)));
        click_row(&mut explorer, 0);
        for _ in 0..EXPLORER_DOUBLE_CLICK_TICKS {
            explorer.advance_double_click_tick();
        }
        assert!(!explorer.double_click_pending());
        let late = click_row(&mut explorer, 0);
        assert_eq!(late.signal.unwrap().code, SIGNAL_ITEM_SELECTED);
        let other = click_row(&mut explorer, 1);
        assert_eq!(other.signal.unwrap().code, SIGNAL_ITEM_SELECTED);
        assert_eq!(explorer.selected, Some(1));
        assert_eq!(
            click_row(&mut explorer, 1).signal.unwrap().code,
            SIGNAL_OPEN
        );
    }

    #[test]
    fn explorer_listing_changes_focus_reset_and_keyboard_invalidate_pending_click() {
        let mut explorer = Explorer::new();
        assert!(explorer.apply_page(b"", page_with_files(2)));
        click_row(&mut explorer, 0);
        let mut next = page_with_files(2);
        next.page = 1;
        assert!(explorer.apply_page(b"", next));
        assert!(!explorer.double_click_pending());

        click_row(&mut explorer, 0);
        explorer.handle_event(Event::InputReset, Theme::BLUE);
        assert!(!explorer.double_click_pending());
        click_row(&mut explorer, 0);
        let enter = explorer.handle_event(
            Event::Key {
                key: Key::Enter,
                pressed: true,
            },
            Theme::BLUE,
        );
        assert_eq!(enter.signal.unwrap().code, SIGNAL_OPEN);
        assert!(!explorer.double_click_pending());

        click_row(&mut explorer, 0);
        let outside = Point { x: 2, y: 2 };
        explorer.handle_event(
            Event::PointerButton {
                position: outside,
                pressed: true,
            },
            Theme::BLUE,
        );
        assert!(!explorer.double_click_pending());
    }

    #[test]
    fn explorer_navigation_refresh_and_close_cancel_pending_double_click() {
        let mut explorer = Explorer::new();
        assert!(explorer.apply_page(b"EXAMPLES", page_with_files(2)));
        click_row(&mut explorer, 0);
        let refresh = content_bounds(explorer.bounds, Theme::BLUE);
        let outcome = explorer.handle_event(
            Event::PointerButton {
                position: Point {
                    x: refresh.x + 62,
                    y: refresh.y + 10,
                },
                pressed: true,
            },
            Theme::BLUE,
        );
        assert_eq!(outcome.signal.unwrap().code, SIGNAL_REFRESH);
        assert!(!explorer.double_click_pending());

        click_row(&mut explorer, 0);
        let parent = explorer.handle_event(
            Event::Key {
                key: Key::Backspace,
                pressed: true,
            },
            Theme::BLUE,
        );
        assert_eq!(parent.signal.unwrap().code, SIGNAL_PARENT);
        assert!(!explorer.double_click_pending());

        click_row(&mut explorer, 0);
        assert!(
            explorer
                .handle_event(Event::Close { window: 1 }, Theme::BLUE)
                .close_requested
        );
        assert!(!explorer.double_click_pending());
    }

    #[test]
    fn independent_explorer_instances_keep_paths_and_selection_separate() {
        let mut a = Explorer::new();
        let mut b = Explorer::new();
        let mut first = Page::EMPTY;
        first.push(Entry::from_utf16(&[b'A' as u16], 0, true).unwrap());
        let mut second = Page::EMPTY;
        second.push(Entry::from_utf16(&[b'B' as u16], 0, true).unwrap());
        a.apply_page(b"A", first);
        b.apply_page(b"B", second);
        a.selected = Some(0);
        a.handle_event(
            Event::Key {
                key: Key::Enter,
                pressed: true,
            },
            Theme::BLUE,
        );
        assert_eq!(a.current_path(), b"A");
        assert_eq!(b.current_path(), b"B");
        assert_eq!(a.selected_entry().unwrap().name[0], b'A' as u16);
    }
    #[test]
    fn document_rejects_binary_and_invalid_utf8_and_keeps_lf_crlf() {
        let mut viewer = DocumentViewer::new();
        assert!(!viewer.set_document("bad.txt", b"A\0B"));
        assert!(!viewer.set_document("bad.txt", &[0xff]));
        let content = (0..40)
            .map(|line| format!("line {line:02}\r\n"))
            .collect::<String>();
        assert!(viewer.set_document("ok.txt", content.as_bytes()));
        assert!(
            viewer
                .handle_event(Event::Key {
                    key: Key::Down,
                    pressed: true
                })
                .view_invalidated
        );
        for _ in 0..80 {
            viewer.handle_event(Event::Key {
                key: Key::Down,
                pressed: true,
            });
        }
        let maximum = viewer.max_scroll();
        assert_eq!(viewer.scroll, maximum);
        assert!(
            !viewer
                .handle_event(Event::Key {
                    key: Key::Down,
                    pressed: true
                })
                .view_invalidated
        );
        assert!(!viewer.set_document("huge.txt", &[b'x'; DOCUMENT_CAPACITY + 1]));
    }

    #[test]
    fn document_viewer_requests_next_bounded_chunk_only_at_viewport_end() {
        let mut viewer = DocumentViewer::new();
        let mut first = [b'X'; DOCUMENT_CAPACITY];
        for index in (79..DOCUMENT_CAPACITY).step_by(80) {
            first[index] = b'\n';
        }
        assert!(viewer.set_file_chunk(
            "large.txt",
            b"EXAMPLES/LARGE.TXT",
            &first,
            (DOCUMENT_CAPACITY * 2) as u64,
            0,
        ));
        for _ in 0..256 {
            let outcome = viewer.handle_event(Event::Key {
                key: Key::Down,
                pressed: true,
            });
            if let Some(signal) = outcome.signal {
                assert_eq!(signal.code, SIGNAL_DOCUMENT_NEXT_CHUNK);
                assert_eq!(signal.value, DOCUMENT_CAPACITY as u64);
                let request = viewer
                    .read_request(signal.code, signal.value)
                    .expect("document request must remain bound to its viewer path");
                assert_eq!(
                    &request.path[..request.path_len as usize],
                    b"EXAMPLES/LARGE.TXT"
                );
                assert!(viewer.set_file_chunk(
                    "large.txt",
                    &request.path[..request.path_len as usize],
                    &[b'Y'; DOCUMENT_CAPACITY],
                    (DOCUMENT_CAPACITY * 2) as u64,
                    request.offset,
                ));
                assert_eq!(viewer.scroll, 0);
                assert!(
                    viewer
                        .read_request(SIGNAL_DOCUMENT_NEXT_CHUNK, (DOCUMENT_CAPACITY * 2) as u64)
                        .is_none()
                );
                return;
            }
        }
        panic!("viewer did not request the next file chunk at EOF of its buffer");
    }

    #[test]
    fn document_viewer_accepts_utf8_scalar_split_at_chunk_boundary() {
        let mut source = vec![b'A'; DOCUMENT_CAPACITY + 4];
        source[DOCUMENT_CAPACITY - 1..DOCUMENT_CAPACITY + 2].copy_from_slice("€".as_bytes());
        source[DOCUMENT_CAPACITY + 2] = b'Z';

        let file_len = source.len() as u64;
        let mut viewer = DocumentViewer::new();
        assert!(viewer.set_file_chunk(
            "utf8.txt",
            b"PAGINATION/MULTI/UTF8.TXT",
            &source[..DOCUMENT_CAPACITY - 1],
            file_len,
            0,
        ));
        for _ in 0..100 {
            viewer.handle_event(Event::Key {
                key: Key::Down,
                pressed: true,
            });
        }
        let outcome = viewer.handle_event(Event::Key {
            key: Key::Down,
            pressed: true,
        });
        let request = viewer
            .read_request(outcome.signal.unwrap().code, outcome.signal.unwrap().value)
            .unwrap();
        assert_eq!(request.offset, (DOCUMENT_CAPACITY - 1) as u64);
        assert!(viewer.apply_chunk(
            request,
            &source[DOCUMENT_CAPACITY - 1..],
            file_len,
            request.offset,
        ));
        assert_eq!(&viewer.text[..4], "€Z".as_bytes());
    }

    #[test]
    fn document_viewer_rejects_zero_progress_with_remaining_data_and_shows_error() {
        let mut viewer = DocumentViewer::new();
        let mut first = [b'A'; DOCUMENT_CAPACITY];
        for index in (215..first.len()).step_by(216) {
            first[index] = b'\n';
        }
        let file_len = (DOCUMENT_CAPACITY + 1) as u64;
        assert!(viewer.set_file_chunk(
            "incomplete.txt",
            b"PAGINATION/MULTI/INCOMPLETE.TXT",
            &first,
            file_len,
            0,
        ));

        viewer.scroll = viewer.max_scroll();
        let signal = viewer
            .handle_event(Event::Key {
                key: Key::Down,
                pressed: true,
            })
            .signal
            .expect("remaining file bytes must request another chunk");
        let request = viewer.read_request(signal.code, signal.value).unwrap();
        assert_eq!(request.offset, DOCUMENT_CAPACITY as u64);
        assert!(
            !viewer.apply_chunk(request, b"", file_len, request.offset),
            "a zero-byte response cannot leave a retryable viewer when file bytes remain"
        );
        assert!(!viewer.valid);

        let theme = Theme::BLUE;
        let full_bounds = Rect::new(8, 8, 520, 380);
        let client = content_bounds(full_bounds, theme);
        let width = 640usize;
        let height = 480usize;
        let stride = width * 3;
        let mut pixels = vec![0; stride * height];
        let mut surface = Surface::new(
            &mut pixels,
            width as u32,
            height as u32,
            stride,
            PixelFormat::Rgb888,
        )
        .unwrap();
        surface.clear(crate::renderer::Color::BLACK);
        viewer.render(&mut surface, client, theme);
        assert_eq!(
            pixel_rgb(surface.buffer(), stride, client.x, client.y),
            [theme.window.r, theme.window.g, theme.window.b]
        );
        let error_region = Rect::new(client.x + 8, client.y + 32, 40, 16);
        let error_pixels = (error_region.y..error_region.y + error_region.height as i32)
            .flat_map(|y| {
                (error_region.x..error_region.x + error_region.width as i32).map(move |x| (x, y))
            })
            .filter(|(x, y)| {
                pixel_rgb(surface.buffer(), stride, *x, *y)
                    != [theme.window.r, theme.window.g, theme.window.b]
            })
            .count();
        assert!(
            error_pixels > 0,
            "the invalid viewer must paint its controlled error message"
        );
    }

    #[test]
    fn document_viewer_streams_forward_backward_and_repeats_with_bounded_chunks() {
        let mut source = vec![b'X'; DOCUMENT_CAPACITY * 4 + 37];
        for index in (79..source.len()).step_by(80) {
            source[index] = b'\n';
        }
        // Put a multibyte scalar across the nominal boundary. The first read
        // backs up to its leading byte; the next starts there without loss.
        source[4094..4098].copy_from_slice(&[0xe2, 0x82, 0xac, b'Y']);

        let mut viewer = DocumentViewer::new();
        let file_len = source.len() as u64;
        assert!(viewer.set_file_chunk(
            "large.txt",
            b"EXAMPLES/LARGE.TXT",
            &source[..4094],
            file_len,
            0
        ));
        let request_forward = |viewer: &mut DocumentViewer| {
            viewer.scroll = viewer.max_scroll();
            let outcome = viewer.handle_event(Event::Key {
                key: Key::Down,
                pressed: true,
            });
            let signal = outcome
                .signal
                .expect("end of visible buffer requests next chunk");
            viewer.read_request(signal.code, signal.value).unwrap()
        };
        let first = request_forward(&mut viewer);
        assert_eq!(first.offset, 4094);
        assert!(viewer.apply_chunk(first, &source[4094..8190], file_len, 4094));
        assert_eq!(&viewer.text[..3], "€".as_bytes());

        let second = request_forward(&mut viewer);
        assert_eq!(second.offset, 8190);
        assert!(viewer.apply_chunk(second, &source[8190..12286], file_len, 8190));
        let third = request_forward(&mut viewer);
        assert_eq!(third.offset, 12286);
        assert!(viewer.apply_chunk(third, &source[12286..16382], file_len, 12286));

        viewer.scroll = 0;
        let back_to_second = viewer
            .handle_event(Event::Key {
                key: Key::Up,
                pressed: true,
            })
            .signal
            .unwrap();
        let request = viewer
            .read_request(back_to_second.code, back_to_second.value)
            .unwrap();
        assert_eq!(request.direction, DocumentChunkDirection::Backward);
        assert!(viewer.apply_chunk(request, &source[8190..12286], file_len, 8190));
        assert_eq!(viewer.file_offset, 8190);

        viewer.scroll = 0;
        let back_to_first = viewer
            .handle_event(Event::Key {
                key: Key::Up,
                pressed: true,
            })
            .signal
            .unwrap();
        let request = viewer
            .read_request(back_to_first.code, back_to_first.value)
            .unwrap();
        assert_eq!(request.offset, 8190);
        assert!(viewer.apply_chunk(request, &source[4094..8190], file_len, 4094));
        assert_eq!(viewer.file_offset, 4094);

        viewer.scroll = 0;
        let back_to_start = viewer
            .handle_event(Event::Key {
                key: Key::Up,
                pressed: true,
            })
            .signal
            .unwrap();
        let request = viewer
            .read_request(back_to_start.code, back_to_start.value)
            .unwrap();
        assert!(viewer.apply_chunk(request, &source[..4094], file_len, 0));
        assert_eq!(viewer.file_offset, 0);

        let again = request_forward(&mut viewer);
        assert!(viewer.apply_chunk(again, &source[4094..8190], file_len, 4094));
        assert_eq!(&viewer.text[..4096], &source[4094..8190]);
    }

    #[test]
    fn document_viewer_handles_crlf_boundary_eof_errors_and_independent_instances() {
        let file_len = 4098;
        let mut first = DocumentViewer::new();
        let mut second = DocumentViewer::new();
        let mut bytes = vec![b'a'; file_len];
        bytes[4095] = b'\r';
        bytes[4096] = b'\n';
        bytes[4097] = b'Z';
        assert!(first.set_file_chunk("one.txt", b"ONE.TXT", &bytes[..4096], file_len as u64, 0));
        assert!(second.set_file_chunk("two.txt", b"TWO.TXT", b"small\r\n", 7, 0));
        let next = first
            .read_request(SIGNAL_DOCUMENT_NEXT_CHUNK, 4096)
            .unwrap();
        assert!(first.apply_chunk(next, &bytes[4096..], file_len as u64, 4096));
        assert!(first.skip_initial_lf);
        assert!(
            first
                .read_request(SIGNAL_DOCUMENT_NEXT_CHUNK, file_len as u64)
                .is_none()
        );
        assert!(
            first
                .read_request(SIGNAL_DOCUMENT_PREVIOUS_CHUNK, 0)
                .is_none()
        );
        assert_eq!(&second.path[..second.path_len as usize], b"TWO.TXT");

        let stale = first
            .read_request(SIGNAL_DOCUMENT_PREVIOUS_CHUNK, 4096)
            .unwrap();
        first.show_read_error();
        assert!(!first.apply_chunk(stale, b"stale", file_len as u64, 4091));
        assert!(
            first
                .read_request(SIGNAL_DOCUMENT_PREVIOUS_CHUNK, 4096)
                .is_none()
        );

        let mut empty = DocumentViewer::new();
        assert!(empty.set_file_chunk("empty", b"EMPTY", b"", 0, 0));
        assert!(empty.read_request(SIGNAL_DOCUMENT_NEXT_CHUNK, 0).is_none());
    }

    #[test]
    fn explorer_and_viewer_render_safely_after_extreme_resizes() {
        let framebuffer = Rect::new(0, 0, 64, 48);
        let bounds = [
            Rect::new(0, 0, 1, 1),
            Rect::new(4, 3, 60, 28),
            Rect::new(-20, -12, 100, 90),
            Rect::new(8, 8, 800, 600),
            Rect::new(60, 44, 64, 64),
        ];
        let mut explorer = Explorer::new();
        let mut viewer = DocumentViewer::new();
        assert!(viewer.set_document("resize.txt", b"bounded resize content\n"));

        for bounds in bounds.into_iter().cycle().take(20) {
            let mut guarded = [0xA5; 16 + 64 * 48 * 3 + 16];
            {
                let framebuffer_bytes = &mut guarded[16..16 + 64 * 48 * 3];
                let mut surface = Surface::new(
                    framebuffer_bytes,
                    framebuffer.width,
                    framebuffer.height,
                    framebuffer.width as usize * 3,
                    PixelFormat::Rgb888,
                )
                .unwrap();
                explorer.set_bounds(bounds);
                viewer.set_bounds(bounds);
                explorer.render(&mut surface, bounds, Theme::BLUE);
                viewer.render(&mut surface, bounds, Theme::BLUE);
            }
            assert!(guarded[..16].iter().all(|byte| *byte == 0xA5));
            assert!(guarded[16 + 64 * 48 * 3..].iter().all(|byte| *byte == 0xA5));
        }
    }
}
