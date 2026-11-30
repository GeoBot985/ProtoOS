use crate::renderer::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeId {
    Classic,
    Blue,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisualState {
    Normal,
    Hovered,
    Pressed,
    Disabled,
    Focused,
}
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub id: ThemeId,
    pub name: &'static str,
    pub desktop: Color,
    pub window: Color,
    pub frame: Color,
    pub title_active: Color,
    pub title_inactive: Color,
    pub text: Color,
    pub button: Color,
    pub button_hover: Color,
    pub button_pressed: Color,
    pub button_disabled: Color,
    pub focus: Color,
    pub taskbar: Color,
    pub title_height: u32,
    pub border_width: u32,
    pub spacing: u32,
}
impl Theme {
    pub const CLASSIC: Self = Self {
        id: ThemeId::Classic,
        name: "ProtoOS Classic",
        desktop: Color::rgb(37, 89, 112),
        window: Color::rgb(232, 232, 226),
        frame: Color::rgb(55, 62, 66),
        title_active: Color::rgb(43, 88, 123),
        title_inactive: Color::rgb(111, 122, 127),
        text: Color::rgb(25, 30, 32),
        button: Color::rgb(210, 216, 215),
        button_hover: Color::rgb(227, 234, 232),
        button_pressed: Color::rgb(170, 184, 181),
        button_disabled: Color::rgb(196, 198, 196),
        focus: Color::rgb(202, 104, 32),
        taskbar: Color::rgb(38, 51, 57),
        title_height: 30,
        border_width: 2,
        spacing: 8,
    };
    pub const BLUE: Self = Self {
        id: ThemeId::Blue,
        name: "ProtoOS Blue",
        desktop: Color::rgb(33, 111, 157),
        window: Color::rgb(245, 248, 250),
        frame: Color::rgb(30, 76, 111),
        title_active: Color::rgb(32, 122, 190),
        title_inactive: Color::rgb(117, 160, 185),
        text: Color::rgb(20, 43, 57),
        button: Color::rgb(203, 228, 244),
        button_hover: Color::rgb(224, 241, 251),
        button_pressed: Color::rgb(150, 199, 226),
        button_disabled: Color::rgb(205, 213, 218),
        focus: Color::rgb(239, 173, 60),
        taskbar: Color::rgb(31, 80, 114),
        title_height: 34,
        border_width: 2,
        spacing: 10,
    };
    pub const fn get(id: ThemeId) -> Self {
        match id {
            ThemeId::Classic => Self::CLASSIC,
            ThemeId::Blue => Self::BLUE,
        }
    }
    pub const fn button_fill(self, state: VisualState) -> Color {
        match state {
            VisualState::Normal | VisualState::Focused => self.button,
            VisualState::Hovered => self.button_hover,
            VisualState::Pressed => self.button_pressed,
            VisualState::Disabled => self.button_disabled,
        }
    }
    pub const fn label_foreground(self, _state: VisualState) -> Color {
        self.text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn themes_are_visually_distinct_and_have_state_fallbacks() {
        assert_ne!(Theme::CLASSIC.desktop, Theme::BLUE.desktop);
        assert_eq!(
            Theme::CLASSIC.button_fill(VisualState::Disabled),
            Theme::CLASSIC.button_disabled
        );
        assert_eq!(
            Theme::BLUE.label_foreground(VisualState::Hovered),
            Theme::BLUE.text
        );
    }
}
