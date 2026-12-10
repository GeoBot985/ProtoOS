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
    pub desktop_text: Color,
    pub shadow: Color,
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
        desktop: Color::rgb(24, 48, 72),
        window: Color::rgb(245, 247, 250),
        frame: Color::rgb(75, 91, 108),
        desktop_text: Color::rgb(238, 245, 251),
        shadow: Color::rgb(10, 22, 35),
        title_active: Color::rgb(32, 82, 132),
        title_inactive: Color::rgb(105, 119, 134),
        text: Color::rgb(28, 38, 50),
        button: Color::rgb(218, 226, 234),
        button_hover: Color::rgb(237, 243, 248),
        button_pressed: Color::rgb(184, 204, 222),
        button_disabled: Color::rgb(207, 215, 222),
        focus: Color::rgb(224, 126, 42),
        taskbar: Color::rgb(20, 31, 46),
        title_height: 30,
        border_width: 2,
        spacing: 8,
    };
    pub const BLUE: Self = Self {
        id: ThemeId::Blue,
        name: "ProtoOS Blue",
        desktop: Color::rgb(57, 119, 174),
        window: Color::rgb(250, 252, 255),
        frame: Color::rgb(72, 105, 138),
        desktop_text: Color::rgb(248, 252, 255),
        shadow: Color::rgb(31, 67, 102),
        title_active: Color::rgb(36, 111, 174),
        title_inactive: Color::rgb(121, 157, 188),
        text: Color::rgb(24, 48, 68),
        button: Color::rgb(215, 232, 246),
        button_hover: Color::rgb(239, 248, 255),
        button_pressed: Color::rgb(170, 207, 235),
        button_disabled: Color::rgb(214, 225, 234),
        focus: Color::rgb(224, 143, 48),
        taskbar: Color::rgb(23, 61, 96),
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
