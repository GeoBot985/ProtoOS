//! Bounded GUI-07 file and read-only document models. These are private
//! experimental application details, not a filesystem or application ABI.
use crate::{
    event::{Event, Key},
    geometry::{Point, Rect},
    renderer::Surface,
    runtime::{ApplicationOutcome, ApplicationSignal},
    theme::Theme,
};

pub const PAGE_CAPACITY: usize = 8;
pub const NAME_CAPACITY: usize = 260;
pub const PATH_CAPACITY: usize = 260;
pub const DOCUMENT_CAPACITY: usize = 4096;
pub const SIGNAL_DOCUMENT_NEXT_CHUNK: u16 = 80;
pub const SIGNAL_NAVIGATE: u16 = 70;
pub const SIGNAL_PARENT: u16 = 71;
pub const SIGNAL_REFRESH: u16 = 72;
pub const SIGNAL_OPEN: u16 = 73;
pub const SIGNAL_PAGE: u16 = 74;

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
        self.selected = None;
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
            } => ApplicationOutcome::request_close(),
            Event::Resize { bounds, .. } => {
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
                let selected = self.selected.unwrap_or(0) as usize;
                let next = selected
                    .saturating_sub(1)
                    .min(self.page.len.saturating_sub(1) as usize);
                let changed = self.selected != Some(next as u8) && self.page.len != 0;
                if changed {
                    self.selected = Some(next as u8);
                }
                ApplicationOutcome {
                    state_changed: changed,
                    view_invalidated: changed,
                    ..ApplicationOutcome::no_action()
                }
            }
            Event::Key {
                key: Key::Down,
                pressed: true,
            } => {
                let next = (self.selected.map_or(0, |index| index as usize + 1))
                    .min(self.page.len.saturating_sub(1) as usize);
                let changed = self.selected != Some(next as u8) && self.page.len != 0;
                if changed {
                    self.selected = Some(next as u8);
                }
                ApplicationOutcome {
                    state_changed: changed,
                    view_invalidated: changed,
                    ..ApplicationOutcome::no_action()
                }
            }
            Event::Key {
                key: Key::Backspace,
                pressed: true,
            } => self.request(SIGNAL_PARENT, 0),
            Event::Key {
                key: Key::Right,
                pressed: true,
            } => self.request(SIGNAL_PAGE, (self.page.page as u64).saturating_add(1)),
            Event::Key {
                key: Key::Left,
                pressed: true,
            } if self.page.page > 0 => self.request(SIGNAL_PAGE, self.page.page as u64 - 1),
            Event::Key {
                key: Key::Enter,
                pressed: true,
            } => self.activate_selection(),
            Event::PointerButton {
                position,
                pressed: true,
            } if self.toolbar_up(position, theme) => self.request(SIGNAL_PARENT, 0),
            Event::PointerButton {
                position,
                pressed: true,
            } if self.toolbar_refresh(position, theme) => self.request(SIGNAL_REFRESH, 0),
            Event::PointerButton {
                position,
                pressed: true,
            } if self.toolbar_page(position, theme, true) => {
                self.request(SIGNAL_PAGE, (self.page.page as u64).saturating_add(1))
            }
            Event::PointerButton {
                position,
                pressed: true,
            } if self.toolbar_page(position, theme, false) && self.page.page > 0 => {
                self.request(SIGNAL_PAGE, self.page.page as u64 - 1)
            }
            Event::PointerButton {
                position,
                pressed: true,
            } => {
                let row = self.row_at(position, theme);
                let Some(index) = row else {
                    self.selected = None;
                    return ApplicationOutcome {
                        view_invalidated: true,
                        ..ApplicationOutcome::no_action()
                    };
                };
                if self.selected == Some(index) {
                    self.activate_selection()
                } else {
                    self.selected = Some(index);
                    ApplicationOutcome {
                        state_changed: true,
                        view_invalidated: true,
                        ..ApplicationOutcome::no_action()
                    }
                }
            }
            _ => ApplicationOutcome::no_action(),
        }
    }

    fn activate_selection(&self) -> ApplicationOutcome {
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
        let top = content.y + 70;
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
        let content = content_bounds(bounds, theme);
        surface.fill_rect(content, theme.window);
        let path = core::str::from_utf8(self.current_path()).unwrap_or("/");
        surface.text(content.x + 8, content.y + 4, "Up", theme.text);
        surface.text(content.x + 60, content.y + 4, "Refresh", theme.text);
        surface.text(content.x + 166, content.y + 4, "< Prev", theme.text);
        surface.text(content.x + 220, content.y + 4, "Next >", theme.text);
        surface.text(content.x + 8, content.y + 36, "Location:", theme.text);
        surface.text(
            content.x + 86,
            content.y + 36,
            if path.is_empty() { "/" } else { path },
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
        if self.status == ExplorerStatus::Unavailable {
            surface.text(
                content.x + 12,
                content.y + 82,
                "Filesystem unavailable",
                theme.text,
            );
        } else if self.status == ExplorerStatus::Empty {
            surface.text(
                content.x + 12,
                content.y + 82,
                "This folder is empty",
                theme.text,
            );
        } else if self.status == ExplorerStatus::UnsupportedNameEncoding {
            surface.text(
                content.x + 12,
                content.y + 82,
                "Unsupported filename encoding",
                theme.text,
            );
        } else {
            for (index, entry) in self.page.entries[..self.page.len as usize]
                .iter()
                .enumerate()
            {
                let y = content.y + 70 + index as i32 * 24;
                if self.selected == Some(index as u8) {
                    surface.fill_rect(
                        Rect::new(content.x + 4, y, content.width.saturating_sub(8), 22),
                        theme.focus,
                    );
                }
                surface.text(
                    content.x + 10,
                    y + 3,
                    if entry.is_directory {
                        "[Folder]"
                    } else {
                        "[File]"
                    },
                    theme.text,
                );
                let mut name_bytes = [0u8; NAME_CAPACITY];
                let name = &entry.name[..entry.name_len as usize];
                let supported = name.iter().all(|unit| *unit <= 0x7f);
                for (output, unit) in name_bytes.iter_mut().zip(name) {
                    *output = if *unit <= 0x7f { *unit as u8 } else { b' ' };
                }
                let display_name = if supported {
                    core::str::from_utf8(&name_bytes[..entry.name_len as usize]).unwrap_or("?")
                } else {
                    "Unsupported filename encoding"
                };
                surface.text(content.x + 92, y + 3, display_name, theme.text);
                if !entry.is_directory {
                    let mut size = [0u8; 12];
                    let label = format_size(entry.size, &mut size);
                    surface.text(
                        content.x + content.width as i32 - 68,
                        y + 3,
                        label,
                        theme.text,
                    );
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
        let last = first.saturating_add(self.page.len as u32);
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

fn format_size(size: u32, buffer: &mut [u8; 12]) -> &str {
    let value = if size >= 1024 * 1024 {
        size / (1024 * 1024)
    } else {
        size / 1024
    };
    let suffix = if size >= 1024 * 1024 {
        b" MB" as &[u8]
    } else {
        b" KB" as &[u8]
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
    valid: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DocumentReadRequest {
    pub name: [u8; 64],
    pub name_len: u8,
    pub path: [u8; PATH_CAPACITY],
    pub path_len: u16,
    pub offset: u64,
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
            || file_offset.checked_add(text.len() as u64).is_none_or(|end| end > file_len)
            || core::str::from_utf8(text).is_err()
            || text
                .iter()
                .any(|b| *b == 0 || (*b < 0x20 && !matches!(*b, b'\n' | b'\r' | b'\t')))
        {
            self.valid = false;
            return false;
        }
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
        self.valid = true;
        true
    }

    pub fn read_request(&self, code: u16, value: u64) -> Option<DocumentReadRequest> {
        if code != SIGNAL_DOCUMENT_NEXT_CHUNK
            || self.path_len == 0
            || value != self.file_offset.checked_add(self.text_len as u64)?
            || value >= self.file_len
        {
            return None;
        }
        Some(DocumentReadRequest {
            name: self.name,
            name_len: self.name_len,
            path: self.path,
            path_len: self.path_len,
            offset: value,
        })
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
                let lines = core::str::from_utf8(&self.text[..self.text_len as usize])
                    .unwrap_or("")
                    .lines()
                    .count();
                let visible = self
                    .bounds
                    .height
                    .saturating_sub(92)
                    .checked_div(18)
                    .unwrap_or(0) as usize;
                self.scroll = self
                    .scroll
                    .saturating_add(1)
                    .min(lines.saturating_sub(visible) as u16);
                if self.scroll == previous
                    && self.file_offset.saturating_add(self.text_len as u64) < self.file_len
                {
                    return self.request(
                        SIGNAL_DOCUMENT_NEXT_CHUNK,
                        self.file_offset.saturating_add(self.text_len as u64),
                    );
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
                let old = self.scroll;
                self.scroll = self.scroll.saturating_sub(1);
                ApplicationOutcome {
                    state_changed: old != self.scroll,
                    view_invalidated: old != self.scroll,
                    ..ApplicationOutcome::no_action()
                }
            }
            _ => ApplicationOutcome::no_action(),
        }
    }
    pub fn render(&self, surface: &mut Surface<'_>, bounds: Rect, theme: Theme) {
        let content = content_bounds(bounds, theme);
        surface.fill_rect(content, theme.window);
        let name = core::str::from_utf8(&self.name[..self.name_len as usize]).unwrap_or("Document");
        surface.text(content.x + 8, content.y + 6, name, theme.text);
        surface.text(
            content.x + content.width as i32 - 90,
            content.y + 6,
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
        let mut line_index = 0u16;
        let mut y = content.y + 32;
        for line in text.lines() {
            if line_index >= self.scroll && y < content.y + content.height as i32 - 10 {
                surface.text(content.x + 8, y, line.trim_end_matches('\r'), theme.text);
                y += 18;
            }
            line_index = line_index.saturating_add(1);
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
        explorer.selected = Some(0);
        let child = explorer.request_for(SIGNAL_NAVIGATE, 0).unwrap();
        assert_eq!(&child.path[..child.path_len as usize], b"D");
        let mut nested = Page::EMPTY;
        nested.total = 0;
        assert!(explorer.apply_page(b"D", nested));
        let parent = explorer.request_for(SIGNAL_PARENT, 0).unwrap();
        assert_eq!(parent.path_len, 0);
        assert_eq!(parent.path[0], 0);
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
        let maximum = content.lines().count().saturating_sub(18) as u16;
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
            let outcome = viewer.handle_event(
                Event::Key {
                    key: Key::Down,
                    pressed: true,
                },
            );
            if let Some(signal) = outcome.signal {
                assert_eq!(signal.code, SIGNAL_DOCUMENT_NEXT_CHUNK);
                assert_eq!(signal.value, DOCUMENT_CAPACITY as u64);
                let request = viewer
                    .read_request(signal.code, signal.value)
                    .expect("document request must remain bound to its viewer path");
                assert_eq!(&request.path[..request.path_len as usize], b"EXAMPLES/LARGE.TXT");
                assert!(viewer.set_file_chunk(
                    "large.txt",
                    &request.path[..request.path_len as usize],
                    &[b'Y'; DOCUMENT_CAPACITY],
                    (DOCUMENT_CAPACITY * 2) as u64,
                    request.offset,
                ));
                assert_eq!(viewer.scroll, 0);
                assert!(viewer
                    .read_request(SIGNAL_DOCUMENT_NEXT_CHUNK, (DOCUMENT_CAPACITY * 2) as u64)
                    .is_none());
                return;
            }
        }
        panic!("viewer did not request the next file chunk at EOF of its buffer");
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
