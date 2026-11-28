use crate::{
    app::{draw_button, draw_window_frame},
    applications::{CalculatorApplication, CounterApplication, TextEditorApplication, definition},
    event::{Event, Key},
    geometry::{Point, Rect},
    renderer::{Color, Surface},
    theme::{Theme, ThemeId, VisualState},
    window::{Window, WindowId, WindowManager, WindowState},
};

pub const WELCOME: WindowId = WindowId(1);
pub const SETTINGS: WindowId = WindowId(2);
pub const CALCULATOR: WindowId = WindowId(3);
pub const EDITOR: WindowId = WindowId(4);
pub const ABOUT: WindowId = WindowId(5);
pub const COUNTER: WindowId = WindowId(6);
const WINDOW_CAPACITY: usize = 24;
const TASKBAR_HEIGHT: u32 = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DesktopNotice {
    PointerMoved,
    InputReset,
    WindowFocused(WindowId),
    WindowMoved(WindowId),
    WindowResized(WindowId),
    WindowClosed(WindowId),
    WindowMinimized(WindowId),
    WindowRestored(WindowId),
    StartMenuOpened,
    StartMenuClosed,
    AppOpened(WindowId),
    ThemeChanged(ThemeId),
    ButtonActivated(WindowId, u8),
    WorkAdvanced(u8),
    CounterIncremented(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ControlKind {
    Close,
    Minimize,
    Maximize,
    Theme,
    LaunchCalculator,
    Editor,
    CalcDigit(u8),
    CalcAdd,
    CalcEquals,
    CalcClear,
    CounterIncrement,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Control {
    window: WindowId,
    kind: ControlKind,
    bounds: Rect,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Capture {
    None,
    Move { window: WindowId, dx: i32, dy: i32 },
    Resize { window: WindowId },
    Press(Control),
}

/// Feature-neutral retained state for the GUI-03 desktop. WindowManager is the
/// only source of window bounds, focus, stacking, visibility and lifecycle.
pub struct InteractiveDesktop {
    screen: Rect,
    windows: WindowManager<WINDOW_CAPACITY>,
    compositor: crate::shell::Compositor<32>,
    theme: ThemeId,
    start_menu: bool,
    pointer: Point,
    capture: Capture,
    left_down: bool,
    focus_slot: u8,
    editor: TextEditorApplication,
    calculator: CalculatorApplication,
    counter: CounterApplication,
    task_progress: u8,
    task_active: bool,
    processed_events: u64,
    changed_events: u64,
}

impl InteractiveDesktop {
    pub fn new(screen: Rect) -> Self {
        let mut windows = WindowManager::<WINDOW_CAPACITY>::new(screen);
        let usable_h = screen.height.saturating_sub(TASKBAR_HEIGHT);
        let scale_x = screen.width as u64;
        let scale_y = usable_h as u64;
        let welcome = Rect::new(
            screen.x.saturating_add((48u64 * scale_x / 1024) as i32),
            screen.y.saturating_add((45u64 * scale_y / 728) as i32),
            (520u64 * scale_x / 1024).max(240) as u32,
            (350u64 * scale_y / 728).max(160) as u32,
        );
        let settings = Rect::new(
            screen.x.saturating_add((420u64 * scale_x / 1024) as i32),
            screen.y.saturating_add((220u64 * scale_y / 728) as i32),
            (360u64 * scale_x / 1024).max(240) as u32,
            (240u64 * scale_y / 728).max(150) as u32,
        );
        let _ = windows.open(WELCOME, "ProtoOS Welcome", welcome);
        let _ = windows.open(SETTINGS, "Quick Settings", settings);
        let counter =
            CounterApplication::new(Rect::new(screen.x + 90, screen.y + 70, 360, 280)).unwrap();
        let mut compositor = crate::shell::Compositor::<32>::new(screen);
        compositor.invalidate_all();
        Self {
            screen,
            windows,
            compositor,
            theme: ThemeId::Blue,
            start_menu: false,
            pointer: Point {
                x: screen.x.saturating_add((screen.width / 2) as i32),
                y: screen.y.saturating_add((screen.height / 2) as i32),
            },
            capture: Capture::None,
            left_down: false,
            focus_slot: 0,
            editor: TextEditorApplication::new(),
            calculator: CalculatorApplication::new(),
            counter,
            task_progress: 0,
            task_active: false,
            processed_events: 0,
            changed_events: 0,
        }
    }

    pub fn theme(&self) -> ThemeId {
        self.theme
    }
    pub fn pointer(&self) -> Point {
        self.pointer
    }
    pub fn windows(&self) -> impl Iterator<Item = Window> + '_ {
        self.windows.windows()
    }
    pub fn focused(&self) -> Option<WindowId> {
        self.windows.focused()
    }
    pub fn processed_events(&self) -> u64 {
        self.processed_events
    }
    pub fn changed_events(&self) -> u64 {
        self.changed_events
    }
    pub fn task_progress(&self) -> u8 {
        self.task_progress
    }
    pub fn task_active(&self) -> bool {
        self.task_active
    }
    pub fn paint_stats(&self) -> crate::shell::PaintStats {
        self.compositor.stats()
    }
    pub fn set_task_active(&mut self, active: bool) {
        self.task_active = active;
        if let Some(window) = self.windows.get(WELCOME) {
            self.invalidate(window.bounds);
        }
    }

    pub fn handle(&mut self, event: Event) -> Option<DesktopNotice> {
        self.processed_events = self.processed_events.saturating_add(1);
        let notice = match event {
            Event::InputReset => {
                self.capture = Capture::None;
                self.left_down = false;
                self.invalidate(cursor_bounds(self.pointer));
                Some(DesktopNotice::InputReset)
            }
            Event::PointerMove(position) => self.pointer_move(position),
            Event::PointerButton {
                position,
                pressed: true,
            } => {
                self.left_down = true;
                self.pointer_move(position);
                self.pointer_down(position)
            }
            Event::PointerButton {
                position,
                pressed: false,
            } => {
                self.left_down = false;
                self.pointer_move(position);
                self.pointer_up(position)
            }
            Event::Key { key, pressed: true } => self.key_down(key),
            Event::Key { .. } => None,
            Event::Resize { window, bounds } => {
                let id = WindowId(window);
                if self.windows.resize(id, bounds.width, bounds.height).is_ok() {
                    Some(DesktopNotice::WindowResized(id))
                } else {
                    None
                }
            }
            Event::Close { window } => self.close_window(WindowId(window)),
            Event::Task(_) => None,
        };
        if notice.is_some() {
            self.changed_events = self.changed_events.saturating_add(1);
        }
        if let Some(window) = self.windows.get(COUNTER) {
            self.counter.set_bounds(window.bounds);
        }
        self.sync_window_damage();
        notice
    }

    fn pointer_move(&mut self, requested: Point) -> Option<DesktopNotice> {
        let next = clamp_point(requested, self.screen);
        let old = self.pointer;
        self.pointer = next;
        if old != next {
            self.invalidate(cursor_bounds(old));
            self.invalidate(cursor_bounds(next));
        }
        match self.capture {
            Capture::Move { window, dx, dy } if self.left_down => {
                if self
                    .windows
                    .move_to(window, next.x.saturating_sub(dx), next.y.saturating_sub(dy))
                    .is_ok()
                {
                    Some(DesktopNotice::WindowMoved(window))
                } else {
                    None
                }
            }
            Capture::Resize { window } if self.left_down => {
                if let Some(w) = self.windows.get(window) {
                    let width =
                        (next.x as i64 - w.bounds.x as i64).clamp(160, u32::MAX as i64) as u32;
                    let height =
                        (next.y as i64 - w.bounds.y as i64).clamp(96, u32::MAX as i64) as u32;
                    if self.windows.resize(window, width, height).is_ok() {
                        return Some(DesktopNotice::WindowResized(window));
                    }
                }
                None
            }
            _ => {
                if old != next {
                    Some(DesktopNotice::PointerMoved)
                } else {
                    None
                }
            }
        }
    }

    fn pointer_down(&mut self, p: Point) -> Option<DesktopNotice> {
        if start_button(self.screen).contains(p) {
            self.start_menu = !self.start_menu;
            self.capture = Capture::None;
            self.invalidate(start_button(self.screen));
            self.invalidate(start_menu_bounds(self.screen));
            return Some(if self.start_menu {
                DesktopNotice::StartMenuOpened
            } else {
                DesktopNotice::StartMenuClosed
            });
        }
        if self.start_menu {
            if let Some(index) = start_menu_item(self.screen, p) {
                self.start_menu = false;
                self.invalidate(start_menu_bounds(self.screen));
                return Some(self.start_menu_action(index));
            }
            self.start_menu = false;
            self.invalidate(start_menu_bounds(self.screen));
        }
        if let Some(id) = taskbar_window(self.screen, p, self.windows.windows()) {
            if let Some(w) = self.windows.get(id) {
                let result = if w.state == WindowState::Minimized {
                    self.windows.restore(id)
                } else if self.windows.focused() == Some(id) {
                    self.windows.minimize(id)
                } else {
                    self.windows.focus(id)
                };
                if result.is_ok() {
                    self.capture = Capture::None;
                    self.invalidate(taskbar_bounds(self.screen));
                    return Some(if self.windows.get(id).is_some_and(|now| now.visible) {
                        DesktopNotice::WindowRestored(id)
                    } else {
                        DesktopNotice::WindowMinimized(id)
                    });
                }
            }
        }
        if let Some(id) = self.windows.hit_test(p) {
            let _ = self.windows.focus(id);
            let Some(window) = self.windows.get(id) else {
                return None;
            };
            if let Some(control) = self.control_at(window, p) {
                self.capture = Capture::Press(control);
                self.invalidate(control.bounds);
                return Some(DesktopNotice::WindowFocused(id));
            }
            if resize_corner(window.bounds).contains(p) {
                self.capture = Capture::Resize { window: id };
                return Some(DesktopNotice::WindowFocused(id));
            }
            if title_bounds(window.bounds, Theme::get(self.theme)).contains(p) {
                self.capture = Capture::Move {
                    window: id,
                    dx: p.x.saturating_sub(window.bounds.x),
                    dy: p.y.saturating_sub(window.bounds.y),
                };
                return Some(DesktopNotice::WindowFocused(id));
            }
            self.focus_slot = 0;
            return Some(DesktopNotice::WindowFocused(id));
        }
        self.capture = Capture::None;
        self.focus_slot = 0;
        None
    }

    fn pointer_up(&mut self, p: Point) -> Option<DesktopNotice> {
        let capture = core::mem::replace(&mut self.capture, Capture::None);
        match capture {
            Capture::Press(control)
                if control.bounds.contains(p)
                    && self.windows.get(control.window).is_some_and(|w| w.visible) =>
            {
                self.invalidate(control.bounds);
                self.activate_control(control)
            }
            Capture::Move { window, .. } => Some(DesktopNotice::WindowMoved(window)),
            Capture::Resize { window } => Some(DesktopNotice::WindowResized(window)),
            _ => None,
        }
    }

    fn control_at(&self, window: Window, p: Point) -> Option<Control> {
        let theme = Theme::get(self.theme);
        for (kind, bounds) in title_controls(window.bounds).into_iter().flatten() {
            if bounds.contains(p) {
                return Some(Control {
                    window: window.id,
                    kind,
                    bounds,
                });
            }
        }
        let content = content_bounds(window.bounds, theme);
        let button = match window.id {
            SETTINGS => Some((
                ControlKind::Theme,
                Rect::new(content.x + 14, content.y + 42, content.width.min(190), 30),
            )),
            WELCOME => Some((
                ControlKind::LaunchCalculator,
                Rect::new(
                    content.x + 16,
                    content.y + content.height.saturating_sub(46) as i32,
                    150,
                    30,
                ),
            )),
            EDITOR => Some((
                ControlKind::Editor,
                Rect::new(
                    content.x + 12,
                    content.y + 16,
                    content.width.saturating_sub(24),
                    32,
                ),
            )),
            CALCULATOR => calculator_controls(content)
                .into_iter()
                .flatten()
                .find(|(_, b)| b.contains(p)),
            COUNTER => {
                let bounds = self.counter.button_bounds(theme);
                Some((ControlKind::CounterIncrement, bounds))
            }
            _ => None,
        };
        button
            .filter(|(_, bounds)| bounds.contains(p))
            .map(|(kind, bounds)| Control {
                window: window.id,
                kind,
                bounds,
            })
    }

    fn activate_control(&mut self, control: Control) -> Option<DesktopNotice> {
        match control.kind {
            ControlKind::Close => self.close_window(control.window),
            ControlKind::Minimize => {
                self.windows.minimize(control.window).ok()?;
                self.invalidate(taskbar_bounds(self.screen));
                Some(DesktopNotice::WindowMinimized(control.window))
            }
            ControlKind::Maximize => {
                let old = self.windows.get(control.window)?;
                if old.state == WindowState::Maximized {
                    self.windows.restore(control.window).ok()?;
                } else {
                    self.windows.maximize(control.window).ok()?;
                }
                Some(DesktopNotice::WindowRestored(control.window))
            }
            ControlKind::Theme => {
                self.theme = if self.theme == ThemeId::Blue {
                    ThemeId::Classic
                } else {
                    ThemeId::Blue
                };
                self.invalidate_all();
                Some(DesktopNotice::ThemeChanged(self.theme))
            }
            ControlKind::LaunchCalculator => Some(self.open_demo(CALCULATOR)),
            ControlKind::Editor => {
                self.focus_slot = 0;
                self.invalidate(control.bounds);
                Some(DesktopNotice::ButtonActivated(control.window, 2))
            }
            ControlKind::CalcDigit(digit) => {
                self.calculator.digit(digit);
                self.invalidate_focused();
                Some(DesktopNotice::ButtonActivated(control.window, digit))
            }
            ControlKind::CalcAdd => {
                self.calculator.add();
                self.invalidate_focused();
                Some(DesktopNotice::ButtonActivated(control.window, 10))
            }
            ControlKind::CalcEquals => {
                self.calculator.equals();
                self.invalidate_focused();
                Some(DesktopNotice::ButtonActivated(control.window, 11))
            }
            ControlKind::CalcClear => {
                self.calculator.clear();
                self.invalidate_focused();
                Some(DesktopNotice::ButtonActivated(control.window, 12))
            }
            ControlKind::CounterIncrement => {
                let bounds = control.bounds;
                let position = Point {
                    x: bounds.x + (bounds.width / 2) as i32,
                    y: bounds.y + (bounds.height / 2) as i32,
                };
                let _ = self
                    .counter
                    .activate(position, true, Theme::get(self.theme));
                if self
                    .counter
                    .activate(position, false, Theme::get(self.theme))
                    == Some(crate::app::Action::Activate(2))
                {
                    self.invalidate_focused();
                    Some(DesktopNotice::CounterIncremented(self.counter.value()))
                } else {
                    None
                }
            }
        }
    }

    fn close_window(&mut self, id: WindowId) -> Option<DesktopNotice> {
        self.windows.close(id).ok()?;
        if self.capture_window() == Some(id) {
            self.capture = Capture::None;
            self.left_down = false;
        }
        self.invalidate(taskbar_bounds(self.screen));
        Some(DesktopNotice::WindowClosed(id))
    }
    fn capture_window(&self) -> Option<WindowId> {
        match self.capture {
            Capture::Move { window, .. } | Capture::Resize { window } => Some(window),
            Capture::Press(c) => Some(c.window),
            Capture::None => None,
        }
    }
    fn open_demo(&mut self, id: WindowId) -> DesktopNotice {
        if let Some(window) = self.windows.get(id) {
            if window.state == WindowState::Minimized {
                let _ = self.windows.restore(id);
            } else {
                let _ = self.windows.focus(id);
            }
        } else {
            let (title, bounds) = self.demo_spec(id);
            let _ = self.windows.open(id, title, bounds);
        }
        self.invalidate(taskbar_bounds(self.screen));
        DesktopNotice::AppOpened(id)
    }
    fn demo_spec(&self, id: WindowId) -> (&'static str, Rect) {
        let offset = self.windows.windows().count() as i32 * 24;
        let bounds = Rect::new(
            self.screen.x + 90 + offset,
            self.screen.y + 70 + offset,
            (380u32).min(self.screen.width.saturating_sub(32)).max(220),
            (280u32).min(self.screen.height.saturating_sub(56)).max(150),
        );
        let title = definition(id.0)
            .map(|app| app.title)
            .unwrap_or("ProtoOS Window");
        (title, bounds)
    }
    fn start_menu_action(&mut self, item: usize) -> DesktopNotice {
        let id = crate::applications::BUILTIN_APPLICATIONS
            .get(item)
            .map(|app| WindowId(app.id))
            .unwrap_or(ABOUT);
        self.open_demo(id)
    }
    fn key_down(&mut self, key: Key) -> Option<DesktopNotice> {
        if key == Key::Escape && self.start_menu {
            self.start_menu = false;
            self.invalidate(start_menu_bounds(self.screen));
            return Some(DesktopNotice::StartMenuClosed);
        }
        if key == Key::Tab {
            if let Some(window) = self.windows.focused().and_then(|id| self.windows.get(id)) {
                let count = self
                    .keyboard_controls(window)
                    .iter()
                    .flatten()
                    .count()
                    .max(1) as u8;
                self.focus_slot = self.focus_slot.wrapping_add(1) % count;
                self.invalidate(window.bounds);
            }
            return None;
        }
        if key == Key::Enter {
            if let Some(window) = self.windows.focused().and_then(|id| self.windows.get(id)) {
                let controls = self.keyboard_controls(window);
                if let Some(control) = controls.get(self.focus_slot as usize).copied().flatten() {
                    return self.activate_control(control);
                }
            }
        }
        if self.windows.focused() == Some(EDITOR) {
            let changed = match key {
                Key::Backspace => self.editor.backspace(),
                Key::Character(c) => self.editor.type_ascii(c),
                _ => false,
            };
            if changed {
                self.invalidate_focused();
            }
        }
        None
    }
    fn keyboard_controls(&self, window: Window) -> [Option<Control>; 13] {
        let mut controls = [None; 13];
        match window.id {
            SETTINGS => {
                controls[0] = Some(Control {
                    window: window.id,
                    kind: ControlKind::Theme,
                    bounds: Rect::new(
                        content_bounds(window.bounds, Theme::get(self.theme)).x + 14,
                        content_bounds(window.bounds, Theme::get(self.theme)).y + 42,
                        190,
                        30,
                    ),
                });
            }
            WELCOME => {
                controls[0] = Some(Control {
                    window: window.id,
                    kind: ControlKind::LaunchCalculator,
                    bounds: Rect::new(
                        window.bounds.x + 20,
                        window.bounds.y + window.bounds.height as i32 - 60,
                        150,
                        30,
                    ),
                });
            }
            CALCULATOR => {
                return calculator_controls(content_bounds(window.bounds, Theme::get(self.theme)))
                    .map(|entry| {
                        entry.map(|(kind, bounds)| Control {
                            window: window.id,
                            kind,
                            bounds,
                        })
                    });
            }
            COUNTER => {
                controls[0] = Some(Control {
                    window: window.id,
                    kind: ControlKind::CounterIncrement,
                    bounds: self.counter.button_bounds(Theme::get(self.theme)),
                });
            }
            _ => {}
        }
        controls
    }
    fn invalidate_focused(&mut self) {
        if let Some(w) = self.windows.focused().and_then(|id| self.windows.get(id)) {
            self.invalidate(w.bounds);
        }
    }
    fn invalidate(&mut self, rect: Rect) {
        self.compositor.invalidate(rect);
    }
    fn invalidate_all(&mut self) {
        self.compositor.invalidate_all();
    }
    fn sync_window_damage(&mut self) {
        let wm = &mut self.windows;
        let comp = &mut self.compositor;
        let damage = wm.take_damage();
        for rect in damage.regions().iter().copied() {
            comp.invalidate(rect);
        }
        damage.clear();
    }

    /// Advances exactly one bounded task chunk. Native code calls this only
    /// after the GUI-only timer interrupt while the demonstration is active.
    pub fn advance_task_chunk(&mut self) -> Option<DesktopNotice> {
        if !self.task_active {
            return None;
        }
        self.task_progress = self.task_progress.saturating_add(2).min(100);
        if self.task_progress >= 100 {
            self.task_active = false;
        }
        if let Some(window) = self.windows.get(WELCOME) {
            self.invalidate(window.bounds);
        }
        Some(DesktopNotice::WorkAdvanced(self.task_progress))
    }

    pub fn compose(&mut self, surface: &mut Surface<'_>) -> bool {
        self.sync_window_damage();
        // Use a local fixed array because scene painting borrows model state immutably.
        if let Some(window) = self.windows.get(COUNTER) {
            self.counter.set_bounds(window.bounds);
        }
        let mut visible = [Window::EMPTY; WINDOW_CAPACITY];
        let len = self.windows.ordered_visible(&mut visible);
        let theme = self.theme;
        let screen = self.screen;
        let start = self.start_menu;
        let pointer = self.pointer;
        let capture = self.capture;
        let focus_slot = self.focus_slot;
        let editor = &self.editor;
        let calc = &self.calculator;
        let progress = self.task_progress;
        let active = self.task_active;
        let counter = &self.counter;
        let focused = self.windows.focused();
        let taskbar: [Option<Window>; WINDOW_CAPACITY] =
            core::array::from_fn(|i| self.windows.windows().nth(i));
        self.compositor.compose_if_dirty(surface, |surface| {
            draw_interactive_scene(
                surface,
                screen,
                theme,
                start,
                pointer,
                capture,
                focus_slot,
                focused,
                &visible[..len],
                &taskbar,
                editor,
                calc,
                progress,
                active,
                counter,
            )
        })
    }
}
fn draw_interactive_scene(
    surface: &mut Surface<'_>,
    screen: Rect,
    theme_id: ThemeId,
    start: bool,
    pointer: Point,
    capture: Capture,
    focus_slot: u8,
    focused: Option<WindowId>,
    windows: &[Window],
    taskbar: &[Option<Window>; WINDOW_CAPACITY],
    editor: &TextEditorApplication,
    calc: &CalculatorApplication,
    progress: u8,
    active: bool,
    counter: &CounterApplication,
) {
    let theme = Theme::get(theme_id);
    surface.fill_rect(screen, theme.desktop);
    for n in 0..8 {
        let y = screen.y as i64 + screen.height as i64 * 5 / 8 + n * 7;
        if y <= i32::MAX as i64 {
            surface.hline(
                screen.x,
                y as i32,
                screen.width,
                Color::rgb(
                    theme.desktop.r.saturating_add((n * 2) as u8),
                    theme.desktop.g.saturating_add((n * 2) as u8),
                    theme.desktop.b.saturating_add((n * 2) as u8),
                ),
            );
        }
    }
    let task_y = screen
        .y
        .saturating_add(screen.height.saturating_sub(TASKBAR_HEIGHT) as i32);
    surface.fill_rect(
        Rect::new(
            screen.x,
            task_y,
            screen.width,
            TASKBAR_HEIGHT.min(screen.height),
        ),
        theme.taskbar,
    );
    draw_button(
        surface,
        start_button(screen),
        "ProtoOS",
        theme,
        if start {
            VisualState::Pressed
        } else {
            VisualState::Normal
        },
    );
    let mut task_x = screen.x + 112;
    for window in taskbar.iter().flatten() {
        let bounds = Rect::new(task_x, task_y + 5, 112, 30);
        let state = if window.state == WindowState::Minimized {
            VisualState::Disabled
        } else if window.id.0 == 0 {
            VisualState::Normal
        } else {
            VisualState::Normal
        };
        draw_button(surface, bounds, task_title(window.id), theme, state);
        task_x = task_x.saturating_add(116);
        if task_x > screen.x.saturating_add(screen.width as i32 - 116) {
            break;
        }
    }
    for window in windows {
        draw_managed_window(
            surface,
            *window,
            theme,
            focus_slot,
            capture,
            focused == Some(window.id),
            editor,
            calc,
            progress,
            active,
            counter,
        );
    }
    if start {
        draw_start_menu(surface, screen, theme);
    }
    draw_cursor(surface, pointer, theme);
}

fn draw_managed_window(
    surface: &mut Surface<'_>,
    w: Window,
    theme: Theme,
    focus_slot: u8,
    capture: Capture,
    is_focused: bool,
    editor: &TextEditorApplication,
    calc: &CalculatorApplication,
    progress: u8,
    active: bool,
    counter: &CounterApplication,
) {
    draw_window_frame(surface, w.bounds, w.title, theme, is_focused);
    for (kind, bounds) in title_controls(w.bounds).into_iter().flatten() {
        let label = match kind {
            ControlKind::Minimize => "_",
            ControlKind::Maximize => "[]",
            ControlKind::Close => "X",
            _ => continue,
        };
        draw_button(
            surface,
            bounds,
            label,
            theme,
            control_state(capture, w.id, kind, false),
        );
    }
    let content = content_bounds(w.bounds, theme);
    match w.id {
        WELCOME => {
            surface.text(
                content.x + 16,
                content.y + 20,
                "WELCOME TO PROTOOS",
                theme.text,
            );
            surface.text(
                content.x + 16,
                content.y + 42,
                "ONE SHARED GUI FOUNDATION",
                theme.text,
            );
            let b = Rect::new(
                content.x + 16,
                content.y + content.height.saturating_sub(46) as i32,
                150,
                30,
            );
            draw_button(
                surface,
                b,
                "Open Calculator",
                theme,
                control_state(
                    capture,
                    w.id,
                    ControlKind::LaunchCalculator,
                    focus_slot == 0,
                ),
            );
        }
        SETTINGS => {
            surface.text(content.x + 14, content.y + 20, "APPEARANCE", theme.text);
            let b = Rect::new(content.x + 14, content.y + 42, content.width.min(190), 30);
            draw_button(
                surface,
                b,
                "Switch Theme",
                theme,
                control_state(capture, w.id, ControlKind::Theme, focus_slot == 0),
            );
            surface.text(content.x + 14, content.y + 88, theme.name, theme.text);
            surface.text(
                content.x + 14,
                content.y + 112,
                "Shared controls, saved window state",
                theme.text,
            );
        }
        CALCULATOR => {
            surface.fill_rect(
                Rect::new(
                    content.x + 10,
                    content.y + 10,
                    content.width.saturating_sub(20),
                    28,
                ),
                Color::WHITE,
            );
            let (digits, len) = decimal_bytes(calc.value());
            let value = core::str::from_utf8(&digits[..len]).unwrap_or("0");
            surface.text(content.x + 16, content.y + 19, value, theme.text);
            let controls = calculator_controls(content);
            for (i, item) in controls.iter().flatten().enumerate() {
                let label = match item.0 {
                    ControlKind::CalcDigit(d) => digit_label(d),
                    ControlKind::CalcAdd => "+",
                    ControlKind::CalcEquals => "=",
                    ControlKind::CalcClear => "C",
                    _ => "?",
                };
                draw_button(
                    surface,
                    item.1,
                    label,
                    theme,
                    control_state(capture, w.id, item.0, focus_slot as usize == i),
                );
            }
        }
        EDITOR => {
            surface.text(
                content.x + 12,
                content.y + 12,
                "Type here (ASCII demo)",
                theme.text,
            );
            let field = Rect::new(
                content.x + 12,
                content.y + 30,
                content.width.saturating_sub(24),
                30,
            );
            surface.fill_rect(field, Color::WHITE);
            surface.stroke_rect(field, 1, theme.frame);
            surface.text(field.x + 5, field.y + 10, editor.text(), theme.text);
        }
        ABOUT => {
            surface.text(content.x + 14, content.y + 18, "PROTOOS GUI-03", theme.text);
            surface.text(
                content.x + 14,
                content.y + 40,
                "Interactive native desktop experiment",
                theme.text,
            );
            surface.text(
                content.x + 14,
                content.y + 64,
                "No permanent ABI or process model",
                theme.text,
            );
        }
        COUNTER => counter.render_content(surface, content, theme),
        _ => {}
    }
    if active && w.id == WELCOME {
        let bar = Rect::new(
            content.x + 16,
            content.y + 80,
            content.width.saturating_sub(32),
            18,
        );
        surface.stroke_rect(bar, 1, theme.frame);
        surface.fill_rect(
            Rect::new(
                bar.x + 1,
                bar.y + 1,
                (bar.width.saturating_sub(2) as u64 * progress as u64 / 100) as u32,
                bar.height.saturating_sub(2),
            ),
            theme.focus,
        );
        surface.text(bar.x, bar.y + 22, "COOPERATIVE DEMO TASK", theme.text);
    }
}

fn control_state(
    capture: Capture,
    window: WindowId,
    kind: ControlKind,
    focused: bool,
) -> VisualState {
    match capture {
        Capture::Press(c) if c.window == window && c.kind == kind => VisualState::Pressed,
        _ if focused => VisualState::Focused,
        _ => VisualState::Normal,
    }
}
fn title_controls(bounds: Rect) -> [Option<(ControlKind, Rect)>; 3] {
    let y = bounds.y.saturating_add(4);
    let right = bounds
        .x
        .saturating_add(bounds.width.min(i32::MAX as u32) as i32);
    [
        Some((ControlKind::Minimize, Rect::new(right - 68, y, 18, 18))),
        Some((ControlKind::Maximize, Rect::new(right - 46, y, 18, 18))),
        Some((ControlKind::Close, Rect::new(right - 24, y, 18, 18))),
    ]
}
fn title_bounds(bounds: Rect, theme: Theme) -> Rect {
    Rect::new(
        bounds.x + theme.border_width as i32,
        bounds.y + theme.border_width as i32,
        bounds.width.saturating_sub(theme.border_width * 2),
        theme.title_height,
    )
}
fn content_bounds(bounds: Rect, theme: Theme) -> Rect {
    let b = theme.border_width as i32;
    Rect::new(
        bounds.x + b,
        bounds.y + theme.title_height as i32 + b,
        bounds.width.saturating_sub(theme.border_width * 2),
        bounds
            .height
            .saturating_sub(theme.title_height + theme.border_width),
    )
}
fn resize_corner(bounds: Rect) -> Rect {
    Rect::new(
        bounds
            .x
            .saturating_add(bounds.width as i32)
            .saturating_sub(12),
        bounds
            .y
            .saturating_add(bounds.height as i32)
            .saturating_sub(12),
        12,
        12,
    )
}
fn start_button(screen: Rect) -> Rect {
    Rect::new(
        screen.x + 8,
        screen.y + screen.height.saturating_sub(TASKBAR_HEIGHT) as i32 + 5,
        92,
        30,
    )
}
fn taskbar_bounds(screen: Rect) -> Rect {
    Rect::new(
        screen.x,
        screen.y + screen.height.saturating_sub(TASKBAR_HEIGHT) as i32,
        screen.width,
        TASKBAR_HEIGHT.min(screen.height),
    )
}
fn start_menu_bounds(screen: Rect) -> Rect {
    Rect::new(
        screen.x + 8,
        screen.y + screen.height.saturating_sub(TASKBAR_HEIGHT) as i32 - 194,
        220,
        194,
    )
}
fn start_menu_item(screen: Rect, p: Point) -> Option<usize> {
    let menu = start_menu_bounds(screen);
    if !menu.contains(p) {
        return None;
    }
    let row = (p.y - menu.y - 6) / 30;
    (0..6).contains(&row).then_some(row as usize)
}
fn draw_start_menu(surface: &mut Surface<'_>, screen: Rect, theme: Theme) {
    let menu = start_menu_bounds(screen);
    surface.fill_rect(menu, theme.window);
    surface.stroke_rect(menu, 2, theme.frame);
    for (i, app) in crate::applications::BUILTIN_APPLICATIONS.iter().enumerate() {
        let b = Rect::new(menu.x + 6, menu.y + 6 + i as i32 * 30, menu.width - 12, 28);
        draw_button(surface, b, app.menu_label, theme, VisualState::Normal);
    }
}
fn taskbar_window(
    screen: Rect,
    p: Point,
    windows: impl Iterator<Item = Window>,
) -> Option<WindowId> {
    let task_y = screen.y + screen.height.saturating_sub(TASKBAR_HEIGHT) as i32 + 5;
    let mut x = screen.x + 112;
    for w in windows {
        let rect = Rect::new(x, task_y, 112, 30);
        if rect.contains(p) {
            return Some(w.id);
        }
        x += 116;
    }
    None
}
fn task_title(id: WindowId) -> &'static str {
    definition(id.0)
        .map(|app| app.menu_label)
        .unwrap_or("Window")
}
fn calculator_controls(content: Rect) -> [Option<(ControlKind, Rect)>; 13] {
    let width = content.width.saturating_sub(20).min(240);
    let cell = (width / 4).max(40);
    let h = 28u32;
    let top = content.y + 44;
    let mut out = [None; 13];
    for n in 0..10 {
        let row = n / 4;
        let col = n % 4;
        let d = if n == 9 { 0 } else { (n + 1) as u8 };
        let x = content.x + 10 + col as i32 * cell as i32;
        let y = top + row as i32 * (h as i32 + 4);
        let bounds = Rect::new(x, y, cell.saturating_sub(4), h);
        out[n] = Some((ControlKind::CalcDigit(d), bounds));
    }
    out[10] = Some((
        ControlKind::CalcAdd,
        Rect::new(
            content.x + 10 + 2 * cell as i32,
            top + 2 * (h as i32 + 4),
            cell.saturating_sub(4),
            h,
        ),
    ));
    out[11] = Some((
        ControlKind::CalcEquals,
        Rect::new(
            content.x + 10 + 3 * cell as i32,
            top + 2 * (h as i32 + 4),
            cell.saturating_sub(4),
            h,
        ),
    ));
    out[12] = Some((
        ControlKind::CalcClear,
        Rect::new(
            content.x + 10,
            top + 3 * (h as i32 + 4),
            cell.saturating_sub(4),
            h,
        ),
    ));
    out
}
fn digit_label(d: u8) -> &'static str {
    match d {
        0 => "0",
        1 => "1",
        2 => "2",
        3 => "3",
        4 => "4",
        5 => "5",
        6 => "6",
        7 => "7",
        8 => "8",
        _ => "9",
    }
}
fn decimal_bytes(value: i32) -> ([u8; 12], usize) {
    let mut out = [0u8; 12];
    let mut n = value.unsigned_abs();
    let mut at = out.len();
    if n == 0 {
        at -= 1;
        out[at] = b'0';
    }
    while n > 0 && at > 0 {
        at -= 1;
        out[at] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    if value < 0 && at > 0 {
        at -= 1;
        out[at] = b'-';
    }
    let len = out.len() - at;
    out.copy_within(at.., 0);
    (out, len)
}
fn cursor_bounds(p: Point) -> Rect {
    Rect::new(p.x, p.y, 16, 21)
}
fn clamp_point(p: Point, screen: Rect) -> Point {
    Point {
        x: (p.x as i64).clamp(
            screen.x as i64,
            (screen.x as i64 + screen.width.saturating_sub(1) as i64).max(screen.x as i64),
        ) as i32,
        y: (p.y as i64).clamp(
            screen.y as i64,
            (screen.y as i64 + screen.height.saturating_sub(1) as i64).max(screen.y as i64),
        ) as i32,
    }
}
fn draw_cursor(surface: &mut Surface<'_>, p: Point, theme: Theme) {
    for (i, width) in [1u32, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2]
        .iter()
        .enumerate()
    {
        surface.vline(p.x + i as i32, p.y, *width, Color::BLACK);
        if *width > 2 {
            surface.vline(p.x + i as i32 + 1, p.y + 1, *width - 2, Color::WHITE);
        }
    }
    let _ = theme;
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::{PixelFormat, Surface};
    #[test]
    fn desktop_window_manager_drives_drag_focus_close_damage_and_theme() {
        let screen = Rect::new(0, 0, 640, 480);
        let mut d = InteractiveDesktop::new(screen);
        let mut bytes = vec![0; 640 * 480 * 3];
        let mut s = Surface::new(&mut bytes, 640, 480, 640 * 3, PixelFormat::Rgb888).unwrap();
        assert!(d.compose(&mut s));
        assert!(!d.compose(&mut s));
        let before = d.windows.get(WELCOME).unwrap().bounds;
        d.handle(Event::PointerButton {
            position: Point {
                x: before.x + 80,
                y: before.y + 12,
            },
            pressed: true,
        });
        d.handle(Event::PointerMove(Point {
            x: before.x + 130,
            y: before.y + 60,
        }));
        d.handle(Event::PointerButton {
            position: Point {
                x: before.x + 130,
                y: before.y + 60,
            },
            pressed: false,
        });
        let moved = d.windows.get(WELCOME).unwrap().bounds;
        assert_eq!(moved.x, before.x + 50);
        assert_eq!(moved.y, before.y + 48);
        assert!(d.compose(&mut s));
        assert!(!d.compose(&mut s));
        let minimize = title_controls(moved)[0].unwrap().1;
        d.handle(Event::PointerButton {
            position: Point {
                x: minimize.x + 2,
                y: minimize.y + 2,
            },
            pressed: true,
        });
        d.handle(Event::PointerButton {
            position: Point {
                x: minimize.x + 2,
                y: minimize.y + 2,
            },
            pressed: false,
        });
        assert_eq!(
            d.windows.get(WELCOME).unwrap().state,
            WindowState::Minimized
        );
        let taskbar = Rect::new(112, 445, 112, 30);
        d.handle(Event::PointerButton {
            position: Point {
                x: taskbar.x + 4,
                y: taskbar.y + 4,
            },
            pressed: true,
        });
        d.handle(Event::PointerButton {
            position: Point {
                x: taskbar.x + 4,
                y: taskbar.y + 4,
            },
            pressed: false,
        });
        assert_eq!(d.windows.get(WELCOME).unwrap().state, WindowState::Normal);
        let maximize = title_controls(moved)[1].unwrap().1;
        d.handle(Event::PointerButton {
            position: Point {
                x: maximize.x + 2,
                y: maximize.y + 2,
            },
            pressed: true,
        });
        d.handle(Event::PointerButton {
            position: Point {
                x: maximize.x + 2,
                y: maximize.y + 2,
            },
            pressed: false,
        });
        assert_eq!(
            d.windows.get(WELCOME).unwrap().state,
            WindowState::Maximized
        );
        let restore = title_controls(screen)[1].unwrap().1;
        d.handle(Event::PointerButton {
            position: Point {
                x: restore.x + 2,
                y: restore.y + 2,
            },
            pressed: true,
        });
        d.handle(Event::PointerButton {
            position: Point {
                x: restore.x + 2,
                y: restore.y + 2,
            },
            pressed: false,
        });
        assert_eq!(d.windows.get(WELCOME).unwrap().bounds, moved);
        let close = title_controls(moved)[2].unwrap().1;
        d.handle(Event::PointerButton {
            position: Point {
                x: close.x + 2,
                y: close.y + 2,
            },
            pressed: true,
        });
        d.handle(Event::PointerButton {
            position: Point {
                x: close.x + 2,
                y: close.y + 2,
            },
            pressed: false,
        });
        assert!(d.windows.get(WELCOME).is_none());
    }
    #[test]
    fn start_menu_theme_switch_and_taskbar_restore_are_stateful() {
        let screen = Rect::new(0, 0, 640, 480);
        let mut d = InteractiveDesktop::new(screen);
        let start = start_button(screen);
        d.handle(Event::PointerButton {
            position: Point {
                x: start.x + 4,
                y: start.y + 4,
            },
            pressed: true,
        });
        d.handle(Event::PointerButton {
            position: Point {
                x: start.x + 4,
                y: start.y + 4,
            },
            pressed: false,
        });
        assert!(d.start_menu);
        let item = Rect::new(10, start_menu_bounds(screen).y + 6 + 3 * 30 + 4, 150, 20);
        d.handle(Event::PointerButton {
            position: Point {
                x: item.x,
                y: item.y,
            },
            pressed: true,
        });
        d.handle(Event::PointerButton {
            position: Point {
                x: item.x,
                y: item.y,
            },
            pressed: false,
        });
        assert_eq!(d.focused(), Some(SETTINGS));
        let settings = d.windows.get(SETTINGS).unwrap();
        let switch = Rect::new(
            content_bounds(settings.bounds, Theme::get(d.theme)).x + 14,
            content_bounds(settings.bounds, Theme::get(d.theme)).y + 42,
            190,
            30,
        );
        d.handle(Event::PointerButton {
            position: Point {
                x: switch.x + 4,
                y: switch.y + 4,
            },
            pressed: true,
        });
        d.handle(Event::PointerButton {
            position: Point {
                x: switch.x + 4,
                y: switch.y + 4,
            },
            pressed: false,
        });
        assert_eq!(d.theme, ThemeId::Classic);
        assert!(!d.start_menu);
        d.windows.minimize(SETTINGS).unwrap();
        d.handle(Event::PointerButton {
            position: Point { x: 250, y: 445 },
            pressed: true,
        });
        d.handle(Event::PointerButton {
            position: Point { x: 250, y: 445 },
            pressed: false,
        });
        assert!(d.windows.get(SETTINGS).unwrap().visible);
    }

    #[test]
    fn twenty_window_desktop_stress_repaints_exposed_stacks_and_removes_lifecycle_state() {
        let screen = Rect::new(0, 0, 800, 600);
        let mut desktop = InteractiveDesktop::new(screen);
        for raw in 100..118 {
            desktop
                .windows
                .open(WindowId(raw), "Stress", Rect::new(80, 70, 360, 260))
                .unwrap();
        }
        assert_eq!(desktop.windows.windows().count(), 20);
        assert_eq!(
            desktop.windows.hit_test(Point { x: 100, y: 100 }),
            Some(WindowId(117))
        );
        let mut pixels = vec![0u8; screen.width as usize * screen.height as usize * 3];
        let mut surface = Surface::new(
            &mut pixels,
            screen.width,
            screen.height,
            screen.width as usize * 3,
            crate::renderer::PixelFormat::Rgb888,
        )
        .unwrap();
        assert!(desktop.compose(&mut surface));
        desktop.windows.move_to(WindowId(117), 500, 400).unwrap();
        assert_eq!(
            desktop.windows.hit_test(Point { x: 100, y: 100 }),
            Some(WindowId(116))
        );
        assert!(desktop.compose(&mut surface));
        desktop.windows.close(WindowId(117)).unwrap();
        assert_eq!(desktop.windows.focused(), Some(WindowId(116)));
        assert_eq!(desktop.windows.windows().count(), 19);
        assert!(desktop.compose(&mut surface));
        assert!(desktop.paint_stats().damage_repaints > 0);
    }

    #[test]
    fn closing_focused_non_overlapping_window_repaints_promoted_title_bar_only() {
        let screen = Rect::new(0, 0, 800, 600);
        let mut desktop = InteractiveDesktop::new(screen);
        desktop.windows.close(WELCOME).unwrap();
        desktop.windows.close(SETTINGS).unwrap();
        let mut pixels = vec![0u8; screen.width as usize * screen.height as usize * 3];
        let mut surface = Surface::new(
            &mut pixels,
            screen.width,
            screen.height,
            screen.width as usize * 3,
            PixelFormat::Rgb888,
        )
        .unwrap();
        assert!(desktop.compose(&mut surface));
        let initial_full_repaints = desktop.paint_stats().full_screen_repaints;

        let first = Rect::new(40, 40, 220, 160);
        let second = Rect::new(360, 40, 220, 160);
        desktop.windows.open(WindowId(100), "First", first).unwrap();
        desktop
            .windows
            .open(WindowId(101), "Second", second)
            .unwrap();
        assert!(desktop.compose(&mut surface));

        // This title-bar pixel is clear of the label and window controls.
        let first_title_pixel = (48usize * screen.width as usize + 170) * 3;
        assert_eq!(
            &surface.buffer()[first_title_pixel..first_title_pixel + 3],
            &[
                Theme::BLUE.title_inactive.r,
                Theme::BLUE.title_inactive.g,
                Theme::BLUE.title_inactive.b
            ]
        );
        let before_close = desktop.paint_stats();
        desktop.windows.close(WindowId(101)).unwrap();
        assert_eq!(desktop.focused(), Some(WindowId(100)));
        assert!(desktop.compose(&mut surface));
        assert_eq!(
            &surface.buffer()[first_title_pixel..first_title_pixel + 3],
            &[
                Theme::BLUE.title_active.r,
                Theme::BLUE.title_active.g,
                Theme::BLUE.title_active.b
            ]
        );
        let after_close = desktop.paint_stats();
        assert_eq!(after_close.full_screen_repaints, initial_full_repaints);
        assert_eq!(
            after_close.full_screen_repaints,
            before_close.full_screen_repaints
        );
        assert!(after_close.damage_repaints > before_close.damage_repaints);
    }

    #[test]
    fn native_desktop_counter_uses_the_common_application_event_model() {
        let screen = Rect::new(0, 0, 800, 600);
        let mut desktop = InteractiveDesktop::new(screen);
        let start = start_button(screen);
        for pressed in [true, false] {
            desktop.handle(Event::PointerButton {
                position: Point {
                    x: start.x + 10,
                    y: start.y + 10,
                },
                pressed,
            });
        }
        let item = Point {
            x: 30,
            y: start_menu_bounds(screen).y + 6 + 5 * 30 + 14,
        };
        assert_eq!(
            desktop.handle(Event::PointerButton {
                position: item,
                pressed: true,
            }),
            Some(DesktopNotice::AppOpened(COUNTER))
        );
        desktop.handle(Event::PointerButton {
            position: item,
            pressed: false,
        });
        let bounds = desktop.counter.button_bounds(Theme::get(desktop.theme));
        let point = Point {
            x: bounds.x + bounds.width as i32 / 2,
            y: bounds.y + bounds.height as i32 / 2,
        };
        desktop.handle(Event::PointerButton {
            position: point,
            pressed: true,
        });
        assert_eq!(
            desktop.handle(Event::PointerButton {
                position: point,
                pressed: false
            }),
            Some(DesktopNotice::CounterIncremented(1))
        );
        desktop.handle(Event::PointerButton {
            position: point,
            pressed: true,
        });
        assert_eq!(
            desktop.handle(Event::PointerButton {
                position: point,
                pressed: false
            }),
            Some(DesktopNotice::CounterIncremented(2))
        );
    }
}
