//! Fixed desktop shortcut set and screen-relative hit geometry.

use crate::geometry::{Point, Rect};

pub const ICON_CAPACITY: usize = 6;
pub const ICON_ROW_HEIGHT: u32 = 78;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DesktopIcon {
    Counter,
    Calculator,
    TextEditor,
    NotesViewer,
    FileExplorer,
    About,
}
impl DesktopIcon {
    pub const ALL: [Self; ICON_CAPACITY] = [
        Self::Counter,
        Self::Calculator,
        Self::TextEditor,
        Self::NotesViewer,
        Self::FileExplorer,
        Self::About,
    ];
    pub const fn label(self) -> &'static str {
        match self {
            Self::Counter => "Counter",
            Self::Calculator => "Calculator",
            Self::TextEditor => "Text Editor",
            Self::NotesViewer => "Notes Viewer",
            Self::FileExplorer => "File Explorer",
            Self::About => "About ProtoOS",
        }
    }
    pub const fn application_id(self) -> Option<u16> {
        match self {
            Self::Counter => Some(6),
            Self::Calculator => Some(3),
            Self::TextEditor => Some(4),
            Self::NotesViewer => Some(7),
            Self::FileExplorer => Some(8),
            Self::About => None,
        }
    }
    pub const fn bounds(self, screen: Rect) -> Rect {
        let index = match self {
            Self::Counter => 0,
            Self::Calculator => 1,
            Self::TextEditor => 2,
            Self::NotesViewer => 3,
            Self::FileExplorer => 4,
            Self::About => 5,
        };
        if screen.height.saturating_sub(40) >= ICON_ROW_HEIGHT * ICON_CAPACITY as u32 + 24 {
            let x = screen
                .x
                .saturating_add(screen.width.saturating_sub(110) as i32);
            Rect::new(
                x,
                screen
                    .y
                    .saturating_add(12 + index as i32 * ICON_ROW_HEIGHT as i32),
                106,
                70,
            )
        } else {
            let column = index / 3;
            let row = index % 3;
            let x = screen
                .x
                .saturating_add(screen.width.saturating_sub(110 + column as u32 * 102) as i32);
            Rect::new(x, screen.y.saturating_add(10 + row as i32 * 70), 100, 66)
        }
    }
    pub fn hit_test(screen: Rect, point: Point) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|icon| icon.bounds(screen).contains(point))
    }
    pub const fn index(self) -> usize {
        match self {
            Self::Counter => 0,
            Self::Calculator => 1,
            Self::TextEditor => 2,
            Self::NotesViewer => 3,
            Self::FileExplorer => 4,
            Self::About => 5,
        }
    }
    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::Counter),
            1 => Some(Self::Calculator),
            2 => Some(Self::TextEditor),
            3 => Some(Self::NotesViewer),
            4 => Some(Self::FileExplorer),
            5 => Some(Self::About),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_icons_have_distinct_bounds_and_hit_regions() {
        let screen = Rect::new(0, 0, 1280, 720);
        for (index, icon) in DesktopIcon::ALL.into_iter().enumerate() {
            let bounds = icon.bounds(screen);
            assert_eq!(
                DesktopIcon::hit_test(
                    screen,
                    Point {
                        x: bounds.x + 4,
                        y: bounds.y + 4
                    }
                ),
                Some(icon)
            );
            if index > 0 {
                assert!(
                    !DesktopIcon::ALL[index - 1]
                        .bounds(screen)
                        .intersection(bounds)
                        .is_some()
                );
            }
        }
        assert_eq!(
            DesktopIcon::hit_test(screen, Point { x: 400, y: 500 }),
            None
        );
    }
    #[test]
    fn icon_capacity_and_bounds_are_fixed_on_small_displays() {
        assert_eq!(DesktopIcon::ALL.len(), ICON_CAPACITY);
        let screen = Rect::new(0, 0, 320, 240);
        assert!(DesktopIcon::About.bounds(screen).y > screen.y);
    }
}
