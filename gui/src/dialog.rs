//! Bounded, reusable modal dialog state. Window ownership stays in the shell.

use crate::window::WindowId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogKind {
    Information,
    Confirmation,
    Error,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogResult {
    Accepted,
    Rejected,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogError {
    AlreadyOpen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dialog {
    pub kind: DialogKind,
    pub title: &'static str,
    pub message: &'static str,
    pub owner: Option<WindowId>,
    pub restore_focus: Option<WindowId>,
    button: u8,
}

impl Dialog {
    pub const fn new(
        kind: DialogKind,
        title: &'static str,
        message: &'static str,
        owner: Option<WindowId>,
        restore_focus: Option<WindowId>,
    ) -> Self {
        Self {
            kind,
            title,
            message,
            owner,
            restore_focus,
            button: 0,
        }
    }
    pub const fn selected_button(self) -> u8 {
        self.button
    }
    pub fn toggle_button(&mut self) {
        if self.kind == DialogKind::Confirmation {
            self.button ^= 1;
        }
    }
    pub const fn result(self) -> DialogResult {
        if self.button == 0 {
            DialogResult::Accepted
        } else {
            DialogResult::Rejected
        }
    }
}

/// GUI-06 intentionally supports one active modal dialog. A second request is
/// rejected explicitly, avoiding a hidden unbounded or ambiguous dialog stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DialogSlot(Option<Dialog>);
impl DialogSlot {
    pub const fn new() -> Self {
        Self(None)
    }
    pub const fn get(&self) -> Option<Dialog> {
        self.0
    }
    pub fn open(&mut self, dialog: Dialog) -> Result<(), DialogError> {
        if self.0.is_some() {
            return Err(DialogError::AlreadyOpen);
        }
        self.0 = Some(dialog);
        Ok(())
    }
    pub fn close(&mut self) -> Option<Dialog> {
        self.0.take()
    }
    pub fn close_owned_by(&mut self, owner: WindowId) -> Option<Dialog> {
        if self.0.is_some_and(|dialog| dialog.owner == Some(owner)) {
            self.close()
        } else {
            None
        }
    }
}
impl Default for DialogSlot {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dialog_capacity_owner_close_and_result_are_bounded() {
        let mut slot = DialogSlot::new();
        let dialog = Dialog::new(
            DialogKind::Confirmation,
            "Confirm",
            "Continue?",
            Some(WindowId(4)),
            Some(WindowId(4)),
        );
        slot.open(dialog).unwrap();
        assert_eq!(slot.open(dialog), Err(DialogError::AlreadyOpen));
        assert!(slot.close_owned_by(WindowId(5)).is_none());
        slot.get().unwrap();
        let mut active = slot.get().unwrap();
        assert_eq!(active.result(), DialogResult::Accepted);
        active.toggle_button();
        assert_eq!(active.result(), DialogResult::Rejected);
        assert!(slot.close_owned_by(WindowId(4)).is_some());
        assert!(slot.get().is_none());
    }
}
