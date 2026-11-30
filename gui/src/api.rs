//! Small hosted convenience API layered over the experimental retained toolkit.
//! The hosted runtime renders to an in-memory surface and accepts semantic test
//! events; it does not create a native Windows/Linux window or define an OS ABI.
use crate::{
    app::{Action, AppError, Application, Widget},
    applications::ApplicationDefinition,
    event::Event,
    geometry::Rect,
    renderer::{PixelFormat, Surface},
    runtime::{
        ApplicationCapabilities, ApplicationFailure, ApplicationOutcome, ApplicationRuntime,
        RuntimeApplication, RuntimeDefinition, RuntimeError,
    },
    theme::Theme,
    window::{
        DisplayBounds, GeometryPolicy, GeometryStore, WindowKey, WindowPlacement, WindowState,
    },
};

const WIDGETS: usize = 8;
const HOSTED_APPLICATION_ID: u16 = u16::MAX;
const HOSTED_APPLICATION_DEFINITION: ApplicationDefinition = ApplicationDefinition {
    id: HOSTED_APPLICATION_ID,
    identity: "org.protoos.hosted-runner",
    title: "ProtoOS Hosted Application",
    menu_label: "Hosted Application",
};

struct HostedApplication<'a> {
    view: Application<'a, WIDGETS>,
}

impl RuntimeApplication for HostedApplication<'_> {
    fn handle_event(
        &mut self,
        event: Event,
        theme: Theme,
    ) -> Result<ApplicationOutcome, ApplicationFailure> {
        let action = self.view.handle(event, theme);
        let view_invalidated = self.view.take_redraw();
        Ok(ApplicationOutcome {
            state_changed: action.is_some(),
            view_invalidated,
            title_changed: None,
            close_requested: action == Some(Action::CloseRequested),
            action,
            signal: None,
        })
    }

    fn set_content_bounds(&mut self, bounds: Rect) {
        self.view.set_bounds(bounds);
    }

    fn render_content(&self, surface: &mut Surface<'_>, _bounds: Rect, theme: Theme) {
        self.view.render(surface, theme);
    }

    fn bounds(&self) -> Rect {
        self.view.bounds
    }
}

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
    pub final_bounds: Rect,
}

/// Builder for a basic application. UI construction stays fixed-capacity and
/// reports overflow from `run` instead of allocating per widget.
pub struct App<'a> {
    identity: &'static str,
    title: &'a str,
    role: &'static str,
    bounds: Rect,
    widgets: [Widget<'a>; WIDGETS],
    actions: [Option<AppAction>; WIDGETS],
    count: usize,
    error: Option<AppError>,
}

impl<'a> App<'a> {
    /// Construct a hosted app from the same built-in definition registry used
    /// by the native desktop shell.
    pub fn from_definition(id: u16) -> Result<Self, AppError> {
        let definition = crate::applications::definition(id).ok_or(AppError::UnknownApplication)?;
        Ok(Self::new(definition.identity).window(definition.title))
    }

    pub fn new(identity: &'static str) -> Self {
        Self {
            identity,
            title: "ProtoOS Application",
            role: "main",
            bounds: Rect::new(32, 32, 480, 320),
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

    /// Select a stable window role and initial placement. Normal applications
    /// can omit both; the host runtime remembers final geometry automatically.
    pub fn role(mut self, role: &'static str) -> Self {
        self.role = role;
        self
    }

    pub fn default_geometry(mut self, bounds: Rect) -> Self {
        self.bounds = bounds;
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
        let bounds = self.bounds;
        self.run_at_bounds(bounds, events)
    }

    /// Run through a hosted window runtime that restores and saves geometry
    /// around the ordinary application lifecycle.
    pub fn run_with_runtime<const N: usize>(
        self,
        runtime: &mut WindowGeometryRuntime<N>,
        events: impl IntoIterator<Item = Event>,
    ) -> Result<RunResult, AppError> {
        if let Some(error) = self.error {
            return Err(error);
        }
        let key = WindowKey {
            application: self.identity,
            role: self.role,
        };
        let default = WindowPlacement {
            bounds: self.bounds,
            state: WindowState::Normal,
            display_id: runtime.display.id,
        };
        let placement = runtime
            .geometry
            .restore(
                key,
                default,
                runtime.display,
                runtime.policy,
                Theme::CLASSIC.title_height,
            )
            .ok_or(AppError::InvalidBounds)?;
        let result = self.run_at_bounds(placement.bounds, events)?;
        runtime
            .geometry
            .save(
                key,
                WindowPlacement {
                    bounds: result.final_bounds,
                    state: WindowState::Normal,
                    display_id: runtime.display.id,
                },
                runtime.policy,
            )
            .map_err(|_| AppError::GeometryCapacity)?;
        Ok(result)
    }

    fn run_at_bounds(
        self,
        bounds: Rect,
        events: impl IntoIterator<Item = Event>,
    ) -> Result<RunResult, AppError> {
        if let Some(error) = self.error {
            return Err(error);
        }
        let mut application = Application::<WIDGETS>::new(self.identity, self.title, bounds)?;
        for widget in self.widgets[..self.count].iter().copied() {
            match widget {
                Widget::Empty => {}
                Widget::Label(text) => application.label(text)?,
                Widget::DynamicLabel { id } => application.dynamic_label(id, "")?,
                Widget::Button { id, label } => application.button(id, label)?,
                Widget::GridButton {
                    id,
                    label,
                    column,
                    row,
                } => application.grid_button(id, label, column, row)?,
                Widget::TextInput { id, placeholder } => application.text_input(id, placeholder)?,
                Widget::Canvas(draw) => application.canvas(draw)?,
            }
        }

        let runtime_definition = crate::applications::BUILTIN_APPLICATIONS
            .iter()
            .copied()
            .find(|definition| definition.identity == self.identity)
            .unwrap_or(HOSTED_APPLICATION_DEFINITION);
        let runtime_application_id = runtime_definition.id;
        let mut runtime = ApplicationRuntime::<HostedApplication<'a>, 1, 1, 1>::new();
        runtime
            .register(RuntimeDefinition::externally_constructed(
                runtime_definition,
                ApplicationCapabilities::INPUT
                    .union(ApplicationCapabilities::RENDER_CONTENT)
                    .union(ApplicationCapabilities::REQUEST_CLOSE),
            ))
            .map_err(map_runtime_error)?;
        let instance = runtime
            .create_instance_with(
                runtime_application_id,
                HostedApplication { view: application },
            )
            .map_err(map_runtime_error)?;

        let mut pixels = vec![0u8; bounds.width as usize * bounds.height as usize * 3];
        let mut actions = [None; WIDGETS];
        let mut action_count = 0;
        let mut events_processed: usize = 0;
        let mut redraws: usize = 0;
        let mut final_bounds = bounds;
        {
            let mut surface = Surface::new(
                &mut pixels,
                bounds.width,
                bounds.height,
                bounds.width as usize * 3,
                PixelFormat::Rgb888,
            )
            .map_err(|_| AppError::InvalidBounds)?;
            runtime
                .render_content(
                    instance,
                    &mut surface,
                    runtime
                        .application(instance)
                        .map_err(map_runtime_error)?
                        .bounds(),
                    Theme::CLASSIC,
                )
                .map_err(map_runtime_error)?;
            redraws += 1;
            for event in events {
                events_processed = events_processed.saturating_add(1);
                runtime
                    .post_event(instance, event)
                    .map_err(map_runtime_error)?;
                let Some(dispatch) = runtime
                    .dispatch_next(instance, Theme::CLASSIC)
                    .map_err(map_runtime_error)?
                else {
                    continue;
                };
                if let Some(action) = dispatch.outcome.action {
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
                final_bounds = runtime
                    .application(instance)
                    .map_err(map_runtime_error)?
                    .bounds();
                if dispatch.outcome.view_invalidated {
                    runtime
                        .render_content(instance, &mut surface, final_bounds, Theme::CLASSIC)
                        .map_err(map_runtime_error)?;
                    redraws += 1;
                }
            }
        }
        runtime
            .close_instance(instance)
            .map_err(map_runtime_error)?;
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
            final_bounds,
        })
    }
}

fn map_runtime_error(_error: RuntimeError) -> AppError {
    AppError::RuntimeFailure
}

/// Temporary in-memory hosted window state. It models application/role geometry
/// ownership without introducing filesystem persistence or a native ABI.
pub struct WindowGeometryRuntime<const N: usize = 16> {
    geometry: GeometryStore<N>,
    display: DisplayBounds,
    policy: GeometryPolicy,
}

impl<const N: usize> WindowGeometryRuntime<N> {
    pub const fn new(display: DisplayBounds, policy: GeometryPolicy) -> Self {
        Self {
            geometry: GeometryStore::new(),
            display,
            policy,
        }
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

    #[test]
    fn hosted_and_native_counter_resolve_the_same_registered_definition() {
        let definition = crate::applications::definition(6).unwrap();
        assert_eq!(definition.identity, "org.protoos.counter");
        let result = App::from_definition(6)
            .unwrap()
            .label("Count: 0")
            .button("Increment", AppAction::Command(2))
            .run_with_events([
                Event::PointerButton {
                    position: crate::geometry::Point { x: 50, y: 220 },
                    pressed: true,
                },
                Event::PointerButton {
                    position: crate::geometry::Point { x: 50, y: 220 },
                    pressed: false,
                },
            ])
            .unwrap();
        assert_eq!(result.actions[0], Some(AppAction::Command(2)));
        assert_eq!(result.action_count, 1);
        assert!(matches!(
            App::from_definition(99),
            Err(AppError::UnknownApplication)
        ));
    }

    #[test]
    fn hosted_runtime_remembers_geometry_by_application_and_role() {
        let display = DisplayBounds {
            id: 7,
            bounds: Rect::new(0, 0, 800, 600),
        };
        let mut runtime =
            WindowGeometryRuntime::<4>::new(display, GeometryPolicy::RememberPositionAndSize);
        let editor_bounds = Rect::new(80, 70, 400, 280);
        let resized = Rect::new(240, 180, 500, 350);
        let editor = App::new("org.protoos.notes")
            .role("editor")
            .window("Notes")
            .default_geometry(editor_bounds)
            .run_with_runtime(
                &mut runtime,
                [Event::Resize {
                    window: 0,
                    bounds: resized,
                }],
            )
            .unwrap();
        assert_eq!(editor.final_bounds, resized);

        let settings_bounds = Rect::new(12, 14, 300, 220);
        let settings = App::new("org.protoos.notes")
            .role("settings")
            .window("Settings")
            .default_geometry(settings_bounds)
            .run_with_runtime(&mut runtime, [])
            .unwrap();
        assert_eq!(settings.final_bounds, settings_bounds);

        let reopened = App::new("org.protoos.notes")
            .role("editor")
            .window("Notes")
            .default_geometry(editor_bounds)
            .run_with_runtime(&mut runtime, [])
            .unwrap();
        assert_eq!(reopened.final_bounds, resized);
    }
}
