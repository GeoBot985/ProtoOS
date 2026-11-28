//! Small hosted convenience API layered over the experimental retained toolkit.
//! The hosted runtime renders to an in-memory surface and accepts semantic test
//! events; it does not create a native Windows/Linux window or define an OS ABI.
use crate::{
    app::{Action, AppError, Application, Widget},
    event::Event,
    geometry::Rect,
    renderer::{PixelFormat, Surface},
    theme::Theme,
};

const WIDGETS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppAction {
    Quit,
    Command(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunResult {
    pub actions: [Option<AppAction>; WIDGETS],
    pub action_count: usize,
    pub events_processed: usize,
    pub redraws: usize,
    pub frame_checksum: u64,
    pub quit_requested: bool,
}

/// Builder for a basic application. UI construction stays fixed-capacity and
/// reports overflow from `run` instead of allocating per widget.
pub struct App<'a> {
    identity: &'a str,
    title: &'a str,
    widgets: [Widget<'a>; WIDGETS],
    actions: [Option<AppAction>; WIDGETS],
    count: usize,
    error: Option<AppError>,
}

impl<'a> App<'a> {
    pub fn new(identity: &'a str) -> Self {
        Self {
            identity,
            title: "ProtoOS Application",
            widgets: [Widget::Empty; WIDGETS],
            actions: [None; WIDGETS],
            count: 0,
            error: None,
        }
    }

    pub fn window(mut self, title: &'a str) -> Self {
        self.title = title;
        self
    }

    pub fn label(mut self, text: &'a str) -> Self {
        self.push(Widget::Label(text), None);
        self
    }

    pub fn button(mut self, label: &'a str, action: AppAction) -> Self {
        let id = self.count as u16;
        self.push(Widget::Button { id, label }, Some(action));
        self
    }

    pub fn text_input(mut self, placeholder: &'a str) -> Self {
        let id = self.count as u16;
        self.push(Widget::TextInput { id, placeholder }, None);
        self
    }

    fn push(&mut self, widget: Widget<'a>, action: Option<AppAction>) {
        if self.count == WIDGETS {
            self.error = Some(AppError::TooManyWidgets);
            return;
        }
        self.widgets[self.count] = widget;
        self.actions[self.count] = action;
        self.count += 1;
    }

    /// Run the hosted reference lifecycle once: create, render, dispatch the
    /// supplied event stream, repaint when dirty, then return semantic actions.
    /// The default `run` renders an initial frame; platform event waiting belongs
    /// to a host runtime adapter and is deliberately outside this crate API.
    pub fn run(self) -> Result<RunResult, AppError> {
        self.run_with_events(core::iter::empty())
    }

    pub fn run_with_events(
        self,
        events: impl IntoIterator<Item = Event>,
    ) -> Result<RunResult, AppError> {
        if let Some(error) = self.error {
            return Err(error);
        }
        let bounds = Rect::new(32, 32, 480, 320);
        let mut application = Application::<WIDGETS>::new(self.identity, self.title, bounds)?;
        for widget in self.widgets[..self.count].iter().copied() {
            match widget {
                Widget::Empty => {}
                Widget::Label(text) => application.label(text)?,
                Widget::Button { id, label } => application.button(id, label)?,
                Widget::TextInput { id, placeholder } => application.text_input(id, placeholder)?,
                Widget::Canvas(draw) => application.canvas(draw)?,
            }
        }

        let mut pixels = vec![0u8; bounds.width as usize * bounds.height as usize * 3];
        let mut actions = [None; WIDGETS];
        let mut action_count = 0;
        let mut events_processed: usize = 0;
        let mut redraws: usize = 0;
        {
            let mut surface = Surface::new(
                &mut pixels,
                bounds.width,
                bounds.height,
                bounds.width as usize * 3,
                PixelFormat::Rgb888,
            )
            .map_err(|_| AppError::InvalidBounds)?;
            application.render(&mut surface, Theme::CLASSIC);
            redraws += 1;
            for event in events {
                events_processed = events_processed.saturating_add(1);
                if let Some(action) = application.handle(event, Theme::CLASSIC) {
                    let semantic = match action {
                        Action::Activate(id) => self.actions.get(id as usize).copied().flatten(),
                        Action::CloseRequested => Some(AppAction::Quit),
                        Action::TextChanged(_) => None,
                    };
                    if let Some(semantic) = semantic {
                        if action_count < actions.len() {
                            actions[action_count] = Some(semantic);
                            action_count += 1;
                        }
                    }
                }
                if application.take_redraw() {
                    application.render(&mut surface, Theme::CLASSIC);
                    redraws += 1;
                }
            }
        }
        let frame_checksum = pixels.iter().fold(0xcbf29ce484222325u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        });
        Ok(RunResult {
            actions,
            action_count,
            events_processed,
            redraws,
            frame_checksum,
            quit_requested: actions[..action_count]
                .iter()
                .any(|action| *action == Some(AppAction::Quit)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::Key;

    #[test]
    fn hello_application_runs_and_returns_semantic_action_without_framebuffer_code() {
        // This is the complete ordinary application UI construction surface.
        let result = App::new("org.protoos.hello")
            .window("Hello ProtoOS")
            .label("Welcome!")
            .button("Close", AppAction::Quit)
            .run_with_events([
                Event::Key {
                    key: Key::Tab,
                    pressed: true,
                },
                Event::Key {
                    key: Key::Enter,
                    pressed: true,
                },
            ])
            .unwrap();
        assert_eq!(result.action_count, 1);
        assert_eq!(result.actions[0], Some(AppAction::Quit));
        assert!(result.quit_requested);
        assert!(result.redraws >= 1);
        assert_ne!(result.frame_checksum, 0);
    }

    #[test]
    fn hosted_run_rejects_capacity_overflow() {
        let mut app = App::new("org.protoos.too-many");
        for _ in 0..9 {
            app = app.label("one");
        }
        assert_eq!(app.run(), Err(AppError::TooManyWidgets));
    }
}
