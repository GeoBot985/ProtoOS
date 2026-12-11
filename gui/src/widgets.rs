//! Small, fixed-state reusable controls for the GUI experiments.
//!
//! These widgets borrow their content and keep interaction state in their
//! owning application. They allocate no memory and do not establish an ABI.

use crate::{
    event::{Event, Key},
    geometry::{Point, Rect},
    renderer::{Surface, TextSize},
    theme::Theme,
};

pub const LIST_VIEW_MAX_ITEMS: usize = 8;
pub const LIST_VIEW_ROW_HEIGHT: u32 = 18;
const TEXT_LINE_HEIGHT: u32 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WidgetEvent {
    None,
    Changed,
    Activated(usize),
}

/// Bounded single-selection list. Item labels are borrowed; selection and
/// scroll position are independent for each widget instance.
pub struct ListView<'a> {
    items: &'a [&'a str],
    selected: Option<usize>,
    first_visible: usize,
    pressed: Option<usize>,
}

impl<'a> ListView<'a> {
    pub fn new(items: &'a [&'a str]) -> Self {
        let count = items.len().min(LIST_VIEW_MAX_ITEMS);
        Self {
            items: &items[..count],
            selected: (count != 0).then_some(0),
            first_visible: 0,
            pressed: None,
        }
    }

    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    pub fn selected_label(&self) -> Option<&'a str> {
        self.selected
            .and_then(|index| self.items.get(index).copied())
    }

    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    pub fn first_visible(&self) -> usize {
        self.first_visible
    }

    pub fn handle_event(&mut self, event: Event, bounds: Rect) -> WidgetEvent {
        match event {
            Event::Key {
                key: Key::Up,
                pressed: true,
            } => self.move_selection(-1, bounds),
            Event::Key {
                key: Key::Down,
                pressed: true,
            } => self.move_selection(1, bounds),
            Event::Key {
                key: Key::Enter,
                pressed: true,
            } => self
                .selected
                .map_or(WidgetEvent::None, WidgetEvent::Activated),
            Event::PointerButton {
                position,
                pressed: true,
            } => {
                let Some(index) = self.item_at(position, bounds) else {
                    self.pressed = None;
                    return WidgetEvent::None;
                };
                self.pressed = Some(index);
                self.set_selected(index, bounds)
            }
            Event::PointerButton {
                position,
                pressed: false,
            } => {
                let pressed = self.pressed.take();
                match (pressed, self.item_at(position, bounds)) {
                    (Some(index), Some(released)) if index == released => {
                        WidgetEvent::Activated(index)
                    }
                    _ => WidgetEvent::None,
                }
            }
            Event::InputReset => {
                self.pressed = None;
                WidgetEvent::None
            }
            _ => WidgetEvent::None,
        }
    }

    pub fn render(&self, surface: &mut Surface<'_>, bounds: Rect, theme: Theme) {
        surface.fill_rect(bounds, theme.window);
        let visible = self.visible_rows(bounds);
        let end = self
            .first_visible
            .saturating_add(visible)
            .min(self.items.len());
        for index in self.first_visible..end {
            let row_y = bounds.y.saturating_add(
                ((index - self.first_visible) as u32 * LIST_VIEW_ROW_HEIGHT) as i32,
            );
            let row = Rect::new(bounds.x, row_y, bounds.width, LIST_VIEW_ROW_HEIGHT);
            if self.selected == Some(index) {
                surface.fill_rect(row, theme.focus);
            }
            let label = clip_chars(
                self.items[index],
                (bounds.width.saturating_sub(8) / TextSize::Compact.advance() as u32) as usize,
            );
            surface.text(
                bounds.x.saturating_add(4),
                row_y.saturating_add(5),
                label,
                theme.text,
            );
        }
        surface.stroke_rect(bounds, 1, theme.frame);
    }

    fn move_selection(&mut self, direction: i8, bounds: Rect) -> WidgetEvent {
        if self.items.is_empty() {
            return WidgetEvent::None;
        }
        let current = self.selected.unwrap_or(0);
        let next = if direction < 0 {
            current.saturating_sub(1)
        } else {
            current.saturating_add(1).min(self.items.len() - 1)
        };
        self.set_selected(next, bounds)
    }

    fn set_selected(&mut self, selected: usize, bounds: Rect) -> WidgetEvent {
        let selected = selected.min(self.items.len().saturating_sub(1));
        let changed = self.selected != Some(selected);
        self.selected = Some(selected);
        let visible = self.visible_rows(bounds).max(1);
        if selected < self.first_visible {
            self.first_visible = selected;
        } else if selected >= self.first_visible.saturating_add(visible) {
            self.first_visible = selected.saturating_sub(visible - 1);
        }
        if changed {
            WidgetEvent::Changed
        } else {
            WidgetEvent::None
        }
    }

    fn item_at(&self, point: Point, bounds: Rect) -> Option<usize> {
        if !bounds.contains(point) {
            return None;
        }
        let relative_y = (point.y as i64 - bounds.y as i64) as u32;
        let drawn_height = self.visible_rows(bounds) as u32 * LIST_VIEW_ROW_HEIGHT;
        if relative_y >= drawn_height {
            return None;
        }
        let row = (relative_y / LIST_VIEW_ROW_HEIGHT) as usize;
        let index = self.first_visible.checked_add(row)?;
        (index < self.items.len()).then_some(index)
    }

    fn visible_rows(&self, bounds: Rect) -> usize {
        (bounds.height / LIST_VIEW_ROW_HEIGHT).max(1) as usize
    }
}

/// Fixed-allocation text viewport for short, read-only documents. Scrolling is
/// line-based and bounded by the number of borrowed text lines.
pub struct TextViewport<'a> {
    text: &'a str,
    first_line: usize,
}

impl<'a> TextViewport<'a> {
    pub const fn new(text: &'a str) -> Self {
        Self {
            text,
            first_line: 0,
        }
    }

    pub fn set_text(&mut self, text: &'a str) -> bool {
        let changed = self.text != text;
        if changed {
            self.text = text;
            self.first_line = 0;
        }
        changed
    }

    pub fn first_line(&self) -> usize {
        self.first_line
    }

    pub fn text(&self) -> &'a str {
        self.text
    }

    pub fn handle_event(&mut self, event: Event, bounds: Rect) -> bool {
        let direction = match event {
            Event::Key {
                key: Key::Up,
                pressed: true,
            } => -1,
            Event::Key {
                key: Key::Down,
                pressed: true,
            } => 1,
            _ => return false,
        };
        let max_chars =
            (bounds.width.saturating_sub(8) / TextSize::Compact.advance() as u32) as usize;
        let visible_lines = self.visible_lines(bounds);
        if max_chars == 0 || visible_lines == 0 {
            return false;
        }
        let max_first = self.line_count(max_chars).saturating_sub(visible_lines);
        let clamped = self.first_line.min(max_first);
        let next = if direction < 0 {
            clamped.saturating_sub(1)
        } else {
            clamped.saturating_add(1).min(max_first)
        };
        let changed = next != self.first_line;
        self.first_line = next;
        changed
    }

    pub fn render(&self, surface: &mut Surface<'_>, bounds: Rect, theme: Theme) {
        surface.fill_rect(bounds, theme.window);
        surface.stroke_rect(bounds, 1, theme.frame);
        let text_bounds = Rect::new(
            bounds.x.saturating_add(4),
            bounds.y.saturating_add(4),
            bounds.width.saturating_sub(8),
            bounds.height.saturating_sub(8),
        );
        let max_chars = (text_bounds.width / TextSize::Compact.advance() as u32) as usize;
        if max_chars == 0 {
            return;
        }
        for (row, line) in WrappedLines::new(self.text, max_chars)
            .skip(self.first_line)
            .take(self.visible_lines(bounds))
            .enumerate()
        {
            let y = text_bounds
                .y
                .saturating_add((row as u32 * TEXT_LINE_HEIGHT) as i32);
            surface.text(text_bounds.x, y, clip_chars(line, max_chars), theme.text);
        }
    }

    fn line_count(&self, max_chars: usize) -> usize {
        WrappedLines::new(self.text, max_chars).count()
    }

    fn visible_lines(&self, bounds: Rect) -> usize {
        (bounds.height.saturating_sub(8) / TEXT_LINE_HEIGHT) as usize
    }
}

pub(crate) struct WrappedLines<'a> {
    remaining: &'a str,
    max_chars: usize,
    trailing_empty: bool,
    after_soft_wrap: bool,
}

impl<'a> WrappedLines<'a> {
    pub(crate) fn new(text: &'a str, max_chars: usize) -> Self {
        Self {
            remaining: text,
            max_chars,
            trailing_empty: false,
            after_soft_wrap: false,
        }
    }
}

fn is_soft_wrap_whitespace(ch: char) -> bool {
    ch.is_whitespace() && ch != '\n' && ch != '\r'
}

impl<'a> Iterator for WrappedLines<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<Self::Item> {
        if self.max_chars == 0 {
            return None;
        }
        if self.remaining.is_empty() {
            return core::mem::replace(&mut self.trailing_empty, false).then_some("");
        }

        // A soft-wrapped segment may have left its hard line terminator at
        // the start of `remaining`. That terminator ends the preceding
        // logical line; it must not become a new empty wrapped line.
        if self.after_soft_wrap {
            self.after_soft_wrap = false;
            if let Some(rest) = strip_line_ending(self.remaining) {
                self.remaining = rest;
                if rest.is_empty() {
                    return Some("");
                }
            }
        }
        if let Some(rest) = self.remaining.strip_prefix('\n') {
            self.remaining = rest;
            if rest.is_empty() {
                self.trailing_empty = true;
            }
            return Some("");
        }

        let current = self.remaining;
        let mut char_count = 0usize;
        let mut hard_break = None;
        let mut limit_end = current.len();
        for (index, ch) in current.char_indices() {
            if ch == '\n' {
                hard_break = Some(index);
                break;
            }
            if char_count == self.max_chars {
                limit_end = index;
                break;
            }
            char_count += 1;
        }

        if let Some(line_end) = hard_break {
            let line = current[..line_end]
                .strip_suffix('\r')
                .unwrap_or(&current[..line_end]);
            let next_start = line_end + 1;
            self.remaining = &current[next_start..];
            if self.remaining.is_empty() {
                self.trailing_empty = true;
            }
            return Some(line);
        }
        if limit_end == current.len() {
            self.remaining = "";
            return Some(current);
        }

        // Prefer a soft whitespace boundary in the visible-width candidate.
        // Hard line endings are never layout separators and remain in the
        // iterator state for the next call to process.
        let split = current[limit_end..]
            .chars()
            .next()
            .filter(|ch| is_soft_wrap_whitespace(*ch))
            .map(|_| limit_end)
            .or_else(|| {
                current[..limit_end]
                    .char_indices()
                    .filter_map(|(index, ch)| is_soft_wrap_whitespace(ch).then_some(index))
                    .last()
                    .filter(|index| *index > 0)
            })
            .unwrap_or(limit_end);
        let line = current[..split].trim_end_matches(is_soft_wrap_whitespace);
        let mut next_start = split;
        while next_start < current.len() {
            let ch = current[next_start..]
                .chars()
                .next()
                .expect("valid UTF-8 boundary");
            if !is_soft_wrap_whitespace(ch) {
                break;
            }
            next_start += ch.len_utf8();
        }
        self.remaining = &current[next_start..];
        self.after_soft_wrap = true;
        Some(line)
    }
}

fn strip_line_ending(text: &str) -> Option<&str> {
    text.strip_prefix("\r\n")
        .or_else(|| text.strip_prefix('\n'))
}

fn clip_chars(text: &str, max_chars: usize) -> &str {
    if text.chars().count() <= max_chars {
        return text;
    }
    let end = text
        .char_indices()
        .nth(max_chars)
        .map_or(text.len(), |(byte, _)| byte);
    &text[..end]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::{Color, PixelFormat};

    const ITEMS: [&str; 4] = ["First", "Second", "Third", "Fourth"];

    #[test]
    fn list_view_routes_keyboard_mouse_and_keeps_selection_visible() {
        let mut list = ListView::new(&ITEMS);
        let bounds = Rect::new(10, 10, 120, LIST_VIEW_ROW_HEIGHT * 2);
        assert_eq!(list.selected(), Some(0));
        assert_eq!(
            list.handle_event(
                Event::Key {
                    key: Key::Down,
                    pressed: true,
                },
                bounds,
            ),
            WidgetEvent::Changed
        );
        assert_eq!(
            list.handle_event(
                Event::Key {
                    key: Key::Enter,
                    pressed: true
                },
                bounds
            ),
            WidgetEvent::Activated(1)
        );
        list.handle_event(
            Event::Key {
                key: Key::Down,
                pressed: true,
            },
            bounds,
        );
        assert_eq!(list.first_visible(), 1);
        let point = Point { x: 12, y: 13 };
        assert_eq!(
            list.handle_event(
                Event::PointerButton {
                    position: point,
                    pressed: true
                },
                bounds
            ),
            WidgetEvent::Changed
        );
        assert_eq!(list.selected(), Some(1));
    }

    #[test]
    fn list_view_bounds_items_and_empty_selection() {
        let too_many = ["0", "1", "2", "3", "4", "5", "6", "7", "8"];
        let list = ListView::new(&too_many);
        assert_eq!(list.item_count(), LIST_VIEW_MAX_ITEMS);
        let empty = ListView::new(&[]);
        assert_eq!(empty.selected(), None);
    }

    #[test]
    fn text_viewport_scroll_is_clamped_and_set_text_resets_position() {
        let mut view = TextViewport::new("one\ntwo\nthree\nfour");
        let bounds = Rect::new(0, 0, 100, 28);
        assert!(view.handle_event(
            Event::Key {
                key: Key::Down,
                pressed: true,
            },
            bounds,
        ));
        assert_eq!(view.first_line(), 1);
        assert!(view.handle_event(
            Event::Key {
                key: Key::Down,
                pressed: true,
            },
            bounds,
        ));
        assert_eq!(view.first_line(), 2);
        assert!(!view.handle_event(
            Event::Key {
                key: Key::Down,
                pressed: true,
            },
            bounds,
        ));
        assert!(view.set_text("new\ntext"));
        assert_eq!(view.first_line(), 0);
    }

    #[test]
    fn text_viewport_prefers_word_boundaries_and_preserves_hard_lines() {
        let lines: std::vec::Vec<_> = WrappedLines::new("one two three\n\nlast\n", 7).collect();
        assert_eq!(lines, ["one two", "three", "", "last", ""]);
    }

    #[test]
    fn text_viewport_splits_only_overlong_words_at_unicode_boundaries() {
        let lines: std::vec::Vec<_> = WrappedLines::new("ABéCDEF\n超長い word", 4).collect();
        assert_eq!(lines, ["ABéC", "DEF", "超長い", "word"]);

        let lines: std::vec::Vec<_> = WrappedLines::new("abcdefgh", 3).collect();
        assert_eq!(lines, ["abc", "def", "gh"]);
    }

    #[test]
    fn text_wrapping_preserves_explicit_newlines_at_soft_wrap_boundaries() {
        let cases: &[(&str, usize, &[&str])] = &[
            ("abcd\nnext", 4, &["abcd", "next"]),
            ("abcd \nnext", 4, &["abcd", "next"]),
            ("abcd \n\nnext", 4, &["abcd", "", "next"]),
            ("abcd \r\n\nnext", 4, &["abcd", "", "next"]),
            ("a\n\n\nb", 4, &["a", "", "", "b"]),
            ("tail\n", 4, &["tail", ""]),
            ("\nlead", 4, &["", "lead"]),
            ("abcdefgh", 3, &["abc", "def", "gh"]),
            ("é🙂a", 2, &["é🙂", "a"]),
            (" \t \n", 4, &[" \t ", ""]),
            ("ab\tcd", 2, &["ab", "cd"]),
            ("xy", 0, &[]),
            ("xy", 1, &["x", "y"]),
            ("abcd next", 4, &["abcd", "next"]),
        ];

        for (text, width, expected) in cases {
            let actual: std::vec::Vec<_> = WrappedLines::new(text, *width).collect();
            assert_eq!(actual, *expected, "input={text:?}, width={width}");
        }
    }

    #[test]
    fn text_viewport_ignores_scroll_events_without_visible_text_area_and_clamps_after_resize() {
        let mut view = TextViewport::new("one\ntwo\nthree\nfour\nfive");
        let narrow = Rect::new(0, 0, 8, 28);
        assert!(!view.handle_event(
            Event::Key {
                key: Key::Down,
                pressed: true,
            },
            narrow,
        ));
        let short = Rect::new(0, 0, 80, 8);
        assert!(!view.handle_event(
            Event::Key {
                key: Key::Down,
                pressed: true,
            },
            short,
        ));
        assert_eq!(view.first_line(), 0);

        let small = Rect::new(0, 0, 80, 28);
        for _ in 0..3 {
            view.handle_event(
                Event::Key {
                    key: Key::Down,
                    pressed: true,
                },
                small,
            );
        }
        assert_eq!(view.first_line(), 3);
        assert!(view.handle_event(
            Event::Key {
                key: Key::Down,
                pressed: true,
            },
            Rect::new(0, 0, 80, 80),
        ));
        assert_eq!(view.first_line(), 0);
    }

    #[test]
    fn list_and_text_widgets_render_inside_the_supplied_surface() {
        let mut pixels = [0u8; 160 * 80 * 3];
        let mut surface = Surface::new(&mut pixels, 160, 80, 160 * 3, PixelFormat::Rgb888).unwrap();
        surface.clear(Color::BLACK);
        let list = ListView::new(&ITEMS);
        list.render(&mut surface, Rect::new(4, 4, 76, 40), Theme::BLUE);
        let view = TextViewport::new("SHORT\nTEXT");
        view.render(&mut surface, Rect::new(86, 4, 70, 40), Theme::CLASSIC);
        assert!(surface.buffer().iter().any(|byte| *byte != 0));
    }
}
