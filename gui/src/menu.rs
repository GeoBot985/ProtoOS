//! Fixed-capacity menu state shared by the desktop shell's Start and context menus.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuItemKind {
    Action(u8),
    Separator,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuItem {
    pub label: &'static str,
    pub kind: MenuItemKind,
    pub enabled: bool,
}

impl MenuItem {
    pub const EMPTY: Self = Self {
        label: "",
        kind: MenuItemKind::Separator,
        enabled: false,
    };
    pub const fn action(label: &'static str, action: u8) -> Self {
        Self {
            label,
            kind: MenuItemKind::Action(action),
            enabled: true,
        }
    }
    pub const fn disabled(label: &'static str, action: u8) -> Self {
        Self {
            label,
            kind: MenuItemKind::Action(action),
            enabled: false,
        }
    }
    pub const fn separator() -> Self {
        Self::EMPTY
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuError {
    Capacity,
}

/// Small menu interaction model. The owner supplies the bounded item slice and
/// maps action ids to its own policy; this type never launches applications.
pub struct MenuModel<const N: usize> {
    items: [MenuItem; N],
    len: usize,
    selected: Option<usize>,
    open: bool,
}

impl<const N: usize> MenuModel<N> {
    pub const fn new() -> Self {
        Self {
            items: [MenuItem::EMPTY; N],
            len: 0,
            selected: None,
            open: false,
        }
    }
    pub fn open(&mut self, items: &[MenuItem]) -> Result<(), MenuError> {
        if items.len() > N {
            return Err(MenuError::Capacity);
        }
        self.items = [MenuItem::EMPTY; N];
        self.items[..items.len()].copy_from_slice(items);
        self.len = items.len();
        self.selected = None;
        self.open = true;
        Ok(())
    }
    pub fn close(&mut self) {
        self.open = false;
        self.selected = None;
    }
    pub const fn is_open(&self) -> bool {
        self.open
    }
    pub const fn selected(&self) -> Option<usize> {
        self.selected
    }
    pub fn items(&self) -> &[MenuItem] {
        &self.items[..self.len]
    }
    pub fn hover(&mut self, index: usize) -> bool {
        if !self.open {
            return false;
        }
        if !self.selectable(index) {
            self.selected = None;
            return false;
        }
        self.selected = Some(index);
        true
    }
    pub fn move_selection(&mut self, delta: i8) {
        if !self.open || self.len == 0 {
            return;
        }
        let mut index = self
            .selected
            .unwrap_or(if delta < 0 { 0 } else { self.len - 1 });
        for _ in 0..self.len {
            index = if delta < 0 {
                (index + self.len - 1) % self.len
            } else {
                (index + 1) % self.len
            };
            if self.selectable(index) {
                self.selected = Some(index);
                return;
            }
        }
        self.selected = None;
    }
    pub fn activate(&self) -> Option<u8> {
        if !self.open {
            return None;
        }
        match self.items.get(self.selected?)? {
            MenuItem {
                kind: MenuItemKind::Action(id),
                enabled: true,
                ..
            } => Some(*id),
            _ => None,
        }
    }
    fn selectable(&self, index: usize) -> bool {
        self.items
            .get(index)
            .is_some_and(|item| item.enabled && matches!(item.kind, MenuItemKind::Action(_)))
    }
}

impl<const N: usize> Default for MenuModel<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn navigation_skips_disabled_and_separator_and_wraps() {
        let mut menu = MenuModel::<4>::new();
        menu.open(&[
            MenuItem::action("A", 1),
            MenuItem::disabled("B", 2),
            MenuItem::separator(),
            MenuItem::action("C", 3),
        ])
        .unwrap();
        menu.move_selection(1);
        assert_eq!(menu.selected(), Some(0));
        menu.move_selection(1);
        assert_eq!(menu.selected(), Some(3));
        assert_eq!(menu.activate(), Some(3));
        menu.move_selection(1);
        assert_eq!(menu.selected(), Some(0));
        menu.close();
        assert_eq!(menu.activate(), None);
    }
    #[test]
    fn capacity_rejection_does_not_open_or_corrupt_menu() {
        let mut menu = MenuModel::<1>::new();
        assert_eq!(
            menu.open(&[MenuItem::action("A", 1), MenuItem::action("B", 2)]),
            Err(MenuError::Capacity)
        );
        assert!(!menu.is_open());
        assert!(menu.items().is_empty());
    }
    #[test]
    fn hovering_a_disabled_row_clears_the_previous_action() {
        let mut menu = MenuModel::<2>::new();
        menu.open(&[
            MenuItem::action("Run", 1),
            MenuItem::disabled("Unavailable", 2),
        ])
        .unwrap();
        assert!(menu.hover(0));
        assert!(!menu.hover(1));
        assert_eq!(menu.selected(), None);
        assert_eq!(menu.activate(), None);
    }
}
