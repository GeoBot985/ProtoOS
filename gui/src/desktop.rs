mod view;
use view::*;

use crate::{
    app::{draw_button, draw_window_frame},
    applications::{
        NativeApplication, create_calculator_instance, create_counter_instance,
        create_document_viewer_instance, create_editor_instance, create_file_explorer_instance,
        create_notes_instance, definition,
    },
    dialog::{Dialog, DialogKind, DialogResult, DialogSlot},
    event::{Event, Key},
    geometry::{Point, Rect},
    icon::DesktopIcon,
    menu::{MenuItem, MenuItemKind, MenuModel},
    renderer::{Color, Surface},
    runtime::{ApplicationCapabilities, ApplicationRuntime, InstanceId, RuntimeDefinition},
    theme::{Theme, ThemeId, VisualState},
    window::{Window, WindowId, WindowManager, WindowState},
};

pub const WELCOME: WindowId = WindowId(1);
pub const SETTINGS: WindowId = WindowId(2);
pub const ABOUT: WindowId = WindowId(5);
pub const CALCULATOR_APP_ID: u16 = 3;
pub const EDITOR_APP_ID: u16 = 4;
pub const COUNTER_APP_ID: u16 = 6;
const WINDOW_CAPACITY: usize = 24;
const SHELL_WINDOW_CAPACITY: usize = 3;
const APP_INSTANCE_CAPACITY: usize = WINDOW_CAPACITY - SHELL_WINDOW_CAPACITY;
const APP_EVENT_QUEUE_CAPACITY: usize = 8;
const TASKBAR_HEIGHT: u32 = 40;
const FIRST_APP_WINDOW_ID: u32 = 0x100;
const MENU_CAPACITY: usize = 12;
const DOUBLE_CLICK_TICKS: u8 = 8; // Existing GUI PIT is 10 Hz: approximately 800 ms.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisplayMetadata {
    pub width: u32,
    pub height: u32,
    pub stride_bytes: u32,
    pub pixel_format: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuKind {
    Start,
    Context,
}
const CONTEXT_ITEMS: [MenuItem; 4] = [
    MenuItem::action("Refresh Desktop", 0),
    MenuItem::action("About ProtoOS", 1),
    MenuItem::action("Display Information", 2),
    MenuItem::action("Confirm Action", 3),
];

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
    IconSelected(DesktopIcon),
    IconActivated(DesktopIcon),
    MenuOpened,
    MenuClosed,
    DialogOpened,
    DialogClosed(DialogResult),
    DesktopRefreshed,
    AppOpened(WindowId),
    AppLaunchFailed(u16),
    AppEventRejected(WindowId),
    ApplicationSignal {
        window: WindowId,
        application: u16,
        code: u16,
        value: u64,
    },
    ThemeChanged(ThemeId),
    ButtonActivated(WindowId, u8),
    WorkAdvanced(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ControlKind {
    Close,
    Minimize,
    Maximize,
    Theme,
    LaunchCalculator,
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
    Move {
        window: WindowId,
        dx: i32,
        dy: i32,
    },
    Resize {
        window: WindowId,
    },
    Press(Control),
    Application {
        window: WindowId,
        instance: InstanceId,
    },
}

/// Feature-neutral desktop state. WindowManager owns global window policy;
/// ApplicationRuntime is the only window-to-application-instance authority.
pub struct InteractiveDesktop {
    screen: Rect,
    windows: WindowManager<WINDOW_CAPACITY>,
    compositor: crate::shell::Compositor<32>,
    theme: ThemeId,
    start_menu: bool,
    menu: MenuModel<MENU_CAPACITY>,
    menu_kind: Option<MenuKind>,
    menu_origin: Point,
    selected_icon: Option<DesktopIcon>,
    desktop_focus: bool,
    pending_icon: Option<(DesktopIcon, u8)>,
    dialog: DialogSlot,
    display: DisplayMetadata,
    shift_down: bool,
    pointer: Point,
    capture: Capture,
    left_down: bool,
    focus_slot: u8,
    taskbar_offset: usize,
    runtime:
        ApplicationRuntime<NativeApplication, 16, APP_INSTANCE_CAPACITY, APP_EVENT_QUEUE_CAPACITY>,
    next_app_window_id: u32,
    task_progress: u8,
    task_active: bool,
    processed_events: u64,
    changed_events: u64,
}

impl InteractiveDesktop {
    pub fn new(screen: Rect) -> Self {
        Self::new_with_display(
            screen,
            DisplayMetadata {
                width: screen.width,
                height: screen.height,
                stride_bytes: 0,
                pixel_format: "Unknown",
            },
        )
    }

    pub fn new_with_display(screen: Rect, display: DisplayMetadata) -> Self {
        let mut storage = core::mem::MaybeUninit::<Self>::uninit();
        unsafe { Self::initialize_at(&mut storage, screen, display) };
        unsafe { storage.assume_init() }
    }

    /// Initialize a desktop at its final address so the fixed-capacity
    /// application runtime is not copied through a large temporary stack
    /// value by the native kernel entry path.
    ///
    /// # Safety
    /// `storage` must be an uninitialized, exclusively borrowed desktop slot.
    pub unsafe fn initialize_at(
        storage: &mut core::mem::MaybeUninit<Self>,
        screen: Rect,
        display: DisplayMetadata,
    ) -> &mut Self {
        let destination = storage.as_mut_ptr();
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
        let mut compositor = crate::shell::Compositor::<32>::new(screen);
        compositor.invalidate_all();
        unsafe {
            core::ptr::addr_of_mut!((*destination).screen).write(screen);
            core::ptr::addr_of_mut!((*destination).windows).write(windows);
            core::ptr::addr_of_mut!((*destination).compositor).write(compositor);
            core::ptr::addr_of_mut!((*destination).theme).write(ThemeId::Blue);
            core::ptr::addr_of_mut!((*destination).start_menu).write(false);
            core::ptr::addr_of_mut!((*destination).menu).write(MenuModel::new());
            core::ptr::addr_of_mut!((*destination).menu_kind).write(None);
            core::ptr::addr_of_mut!((*destination).menu_origin).write(Point {
                x: screen.x,
                y: screen.y,
            });
            core::ptr::addr_of_mut!((*destination).selected_icon).write(None);
            core::ptr::addr_of_mut!((*destination).desktop_focus).write(false);
            core::ptr::addr_of_mut!((*destination).pending_icon).write(None);
            core::ptr::addr_of_mut!((*destination).dialog).write(DialogSlot::new());
            core::ptr::addr_of_mut!((*destination).display).write(display);
            core::ptr::addr_of_mut!((*destination).shift_down).write(false);
            core::ptr::addr_of_mut!((*destination).pointer).write(Point {
                x: screen.x.saturating_add((screen.width / 2) as i32),
                y: screen.y.saturating_add((screen.height / 2) as i32),
            });
            core::ptr::addr_of_mut!((*destination).capture).write(Capture::None);
            core::ptr::addr_of_mut!((*destination).left_down).write(false);
            core::ptr::addr_of_mut!((*destination).focus_slot).write(0);
            core::ptr::addr_of_mut!((*destination).taskbar_offset).write(0);
            let runtime_storage = core::ptr::addr_of_mut!((*destination).runtime)
                .cast::<core::mem::MaybeUninit<
                ApplicationRuntime<
                    NativeApplication,
                    16,
                    APP_INSTANCE_CAPACITY,
                    APP_EVENT_QUEUE_CAPACITY,
                >,
            >>();
            ApplicationRuntime::initialize_at(&mut *runtime_storage);
            core::ptr::addr_of_mut!((*destination).next_app_window_id).write(FIRST_APP_WINDOW_ID);
            core::ptr::addr_of_mut!((*destination).task_progress).write(0);
            core::ptr::addr_of_mut!((*destination).task_active).write(false);
            core::ptr::addr_of_mut!((*destination).processed_events).write(0);
            core::ptr::addr_of_mut!((*destination).changed_events).write(0);
        }
        let desktop = unsafe { &mut *destination };
        let capabilities = ApplicationCapabilities::INPUT
            .union(ApplicationCapabilities::RENDER_CONTENT)
            .union(ApplicationCapabilities::REQUEST_CLOSE);
        for (id, factory) in [
            (COUNTER_APP_ID, create_counter_instance as fn() -> _),
            (CALCULATOR_APP_ID, create_calculator_instance as fn() -> _),
            (EDITOR_APP_ID, create_editor_instance as fn() -> _),
            (7, create_notes_instance as fn() -> _),
            (8, create_file_explorer_instance as fn() -> _),
            (9, create_document_viewer_instance as fn() -> _),
        ] {
            desktop
                .runtime
                .register(RuntimeDefinition::new(
                    definition(id).unwrap(),
                    capabilities,
                    factory,
                ))
                .expect("GUI application registry capacity matches definitions");
        }
        #[cfg(feature = "dos-hello")]
        desktop
            .runtime
            .register(RuntimeDefinition::new(
                definition(crate::applications::DOS_HELLO_APP_ID).unwrap(),
                capabilities,
                crate::applications::create_dos_hello_instance,
            ))
            .expect("DOS Hello fits the GUI application registry");
        #[cfg(feature = "dos-console")]
        desktop
            .runtime
            .register(RuntimeDefinition::new(
                definition(crate::applications::DOS_CONSOLE_APP_ID).unwrap(),
                capabilities,
                crate::applications::create_dos_console_instance,
            ))
            .expect("DOS Console fits the GUI application registry");
        #[cfg(feature = "dos-console")]
        desktop
            .runtime
            .register(RuntimeDefinition::new(
                definition(crate::applications::DOS_VGA_APP_ID).unwrap(),
                capabilities,
                crate::applications::create_dos_vga_instance,
            ))
            .expect("DOS VGA fits the GUI application registry");
        #[cfg(feature = "dos-console")]
        desktop
            .runtime
            .register(RuntimeDefinition::new(
                definition(crate::applications::DOS_LAB_APP_ID).unwrap(),
                capabilities,
                crate::applications::create_dos_lab_instance,
            ))
            .expect("DOS Compatibility Lab fits the GUI application registry");
        desktop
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

    /// Create a native application window by its registered id. The kernel
    /// GUI bridge uses this only after protected-runtime preparation succeeds,
    /// so the window becomes the owner handle for that execution context.
    pub fn open_application_by_id(&mut self, application_id: u16) -> Option<WindowId> {
        match self.launch_application(application_id) {
            DesktopNotice::AppOpened(window) => Some(window),
            _ => None,
        }
    }

    #[cfg(feature = "dos-console")]
    pub fn application_id(&self, window: WindowId) -> Option<u16> {
        let instance = self.runtime.instance_for_window(window)?;
        self.runtime.application_id(instance).ok()
    }

    /// GUI-07 private bridge used by the kernel event loop to perform one
    /// serialized read-only FAT request for the selected application window.
    pub fn file_explorer_request(
        &self,
        window: WindowId,
        code: u16,
        value: u64,
    ) -> Option<crate::file_explorer::FsRequest> {
        let instance = self.runtime.instance_for_window(window)?;
        match self.runtime.application(instance).ok()? {
            NativeApplication::FileExplorer(explorer) => explorer.request_for(code, value),
            _ => None,
        }
    }

    #[cfg(feature = "dos-hello")]
    pub fn dos_hello_result(
        &self,
        window: WindowId,
    ) -> Option<crate::dos_execution::ExecutionResult> {
        let instance = self.runtime.instance_for_window(window)?;
        match self.runtime.application(instance).ok()? {
            NativeApplication::DosHello(application) => Some(application.result()),
            _ => None,
        }
    }

    #[cfg(feature = "dos-console")]
    pub fn dos_console_window(&self) -> Option<WindowId> {
        let mut first = None;
        self.windows
            .windows()
            .find_map(|window| {
                let instance = self.runtime.instance_for_window(window.id)?;
                if self.runtime.application_id(instance).ok()?
                    != crate::applications::DOS_CONSOLE_APP_ID
                {
                    return None;
                }
                first.get_or_insert(window.id);
                self.dos_console_session(window.id)
                    .is_some_and(crate::dos_execution::DosConsoleSession::active)
                    .then_some(window.id)
            })
            .or(first)
    }

    #[cfg(feature = "dos-console")]
    pub fn dos_console_session(
        &self,
        window: WindowId,
    ) -> Option<&crate::dos_execution::DosConsoleSession> {
        let instance = self.runtime.instance_for_window(window)?;
        match self.runtime.application(instance).ok()? {
            NativeApplication::DosConsole(application) => Some(application.session()),
            _ => None,
        }
    }

    #[cfg(feature = "dos-console")]
    pub fn dos_execution_runnable(&self) -> bool {
        self.windows.windows().any(|window| {
            self.dos_console_session(window.id)
                .is_some_and(crate::dos_execution::DosConsoleSession::work_eligible)
                || self
                    .dos_vga_session(window.id)
                    .is_some_and(crate::dos_execution::DosVgaSession::work_eligible)
                || self
                    .dos_lab_session(window.id)
                    .is_some_and(crate::dos_execution::DosLabSession::work_eligible)
        })
    }

    #[cfg(feature = "dos-console")]
    pub fn dos_vga_session(
        &self,
        window: WindowId,
    ) -> Option<&crate::dos_execution::DosVgaSession> {
        let instance = self.runtime.instance_for_window(window)?;
        match self.runtime.application(instance).ok()? {
            NativeApplication::DosVga(application) => Some(application.session()),
            _ => None,
        }
    }

    #[cfg(feature = "dos-console")]
    pub fn dos_lab_session(
        &self,
        window: WindowId,
    ) -> Option<&crate::dos_execution::DosLabSession> {
        let instance = self.runtime.instance_for_window(window)?;
        match self.runtime.application(instance).ok()? {
            NativeApplication::DosLab(application) => application.session(),
            _ => None,
        }
    }

    #[cfg(feature = "dos-console")]
    pub fn append_protected_dos_output(&mut self, window: WindowId, bytes: &[u8]) -> bool {
        let Some(instance) = self.runtime.instance_for_window(window) else {
            return false;
        };
        let Ok(NativeApplication::DosLab(application)) = self.runtime.application_mut(instance)
        else {
            return false;
        };
        if application.append_protected_output(bytes) == 0 {
            return false;
        }
        if let Some(state) = self.windows.get(window) {
            self.invalidate(content_bounds(state.bounds, Theme::get(self.theme)));
        }
        true
    }

    /// Advance at most one bounded slice for the first runnable console.
    #[cfg(feature = "dos-console")]
    pub fn advance_dos_session(
        &mut self,
    ) -> Option<(WindowId, crate::dos_execution::SessionStatus)> {
        let window = self.windows.windows().find_map(|window| {
            (self
                .dos_vga_session(window.id)
                .is_some_and(crate::dos_execution::DosVgaSession::work_eligible)
                || self
                    .dos_console_session(window.id)
                    .is_some_and(crate::dos_execution::DosConsoleSession::work_eligible)
                || self
                    .dos_lab_session(window.id)
                    .is_some_and(crate::dos_execution::DosLabSession::work_eligible))
            .then_some(window.id)
        })?;
        let instance = self.runtime.instance_for_window(window)?;
        let application = self.runtime.application_mut(instance).ok()?;
        let (status, visible_changed) = match application {
            NativeApplication::DosConsole(console) if console.session().work_eligible() => {
                let old_status = console.session().status();
                let old_output_len = console.session().output().len();
                let status = console.session_mut().advance();
                (
                    status,
                    status != old_status || console.session().output().len() != old_output_len,
                )
            }
            NativeApplication::DosVga(vga) if vga.session().work_eligible() => {
                let old_status = vga.session().status();
                let old_copies = vga.session().frame_copies();
                let status = vga.session_mut().advance();
                (
                    status,
                    status != old_status || vga.session().frame_copies() != old_copies,
                )
            }
            NativeApplication::DosLab(lab)
                if lab
                    .session()
                    .is_some_and(crate::dos_execution::DosLabSession::work_eligible) =>
            {
                let old_status = lab
                    .session()
                    .map(crate::dos_execution::DosLabSession::status);
                let old_operations = lab
                    .session()
                    .map(crate::dos_execution::DosLabSession::operations);
                let status = lab.advance_session()?;
                (
                    status,
                    Some(status) != old_status
                        || lab
                            .session()
                            .map(crate::dos_execution::DosLabSession::operations)
                            != old_operations,
                )
            }
            _ => return None,
        };
        if visible_changed {
            if let Some(state) = self.windows.get(window) {
                self.invalidate(content_bounds(state.bounds, Theme::get(self.theme)));
            }
        }
        Some((window, status))
    }

    pub fn apply_file_explorer_page(
        &mut self,
        window: WindowId,
        path: &[u8],
        page: crate::file_explorer::Page,
    ) -> bool {
        let Some(instance) = self.runtime.instance_for_window(window) else {
            return false;
        };
        let Ok(NativeApplication::FileExplorer(explorer)) = self.runtime.application_mut(instance)
        else {
            return false;
        };
        if !explorer.apply_page(path, page) {
            return false;
        }
        if let Some(window_state) = self.windows.get(window) {
            self.invalidate(content_bounds(window_state.bounds, Theme::get(self.theme)));
        }
        true
    }

    pub fn fail_file_explorer_request(&mut self, window: WindowId) {
        let Some(instance) = self.runtime.instance_for_window(window) else {
            return;
        };
        if let Ok(NativeApplication::FileExplorer(explorer)) =
            self.runtime.application_mut(instance)
        {
            explorer.show_error();
            if let Some(window_state) = self.windows.get(window) {
                self.invalidate(content_bounds(window_state.bounds, Theme::get(self.theme)));
            }
        }
    }

    pub fn mark_file_explorer_unavailable(&mut self, window: WindowId) {
        let Some(instance) = self.runtime.instance_for_window(window) else {
            return;
        };
        if let Ok(NativeApplication::FileExplorer(explorer)) =
            self.runtime.application_mut(instance)
        {
            explorer.show_unavailable();
            if let Some(window_state) = self.windows.get(window) {
                self.invalidate(content_bounds(window_state.bounds, Theme::get(self.theme)));
            }
        }
    }

    pub fn reject_unsupported_filename_encoding(&mut self, window: WindowId) {
        let Some(instance) = self.runtime.instance_for_window(window) else {
            return;
        };
        if let Ok(NativeApplication::FileExplorer(explorer)) =
            self.runtime.application_mut(instance)
        {
            explorer.show_unsupported_name_encoding();
            if let Some(window_state) = self.windows.get(window) {
                self.invalidate(content_bounds(window_state.bounds, Theme::get(self.theme)));
            }
        }
    }

    pub fn open_readonly_document(&mut self, name: &str, bytes: &[u8]) -> Option<WindowId> {
        let DesktopNotice::AppOpened(window) = self.launch_application(9) else {
            return None;
        };
        let instance = self.runtime.instance_for_window(window)?;
        let Ok(NativeApplication::DocumentViewer(viewer)) = self.runtime.application_mut(instance)
        else {
            return None;
        };
        if !viewer.set_document(name, bytes) {
            let _ = self.close_window(window);
            return None;
        }
        Some(window)
    }

    pub fn open_readonly_file(
        &mut self,
        name: &str,
        path: &[u8],
        first_chunk: &[u8],
        file_len: u64,
        file_offset: u64,
    ) -> Option<WindowId> {
        let DesktopNotice::AppOpened(window) = self.launch_application(9) else {
            return None;
        };
        let instance = self.runtime.instance_for_window(window)?;
        let Ok(NativeApplication::DocumentViewer(viewer)) = self.runtime.application_mut(instance)
        else {
            return None;
        };
        if !viewer.set_file_chunk(name, path, first_chunk, file_len, file_offset) {
            let _ = self.close_window(window);
            return None;
        }
        Some(window)
    }

    pub fn document_read_request(
        &self,
        window: WindowId,
        code: u16,
        value: u64,
    ) -> Option<crate::file_explorer::DocumentReadRequest> {
        let instance = self.runtime.instance_for_window(window)?;
        let NativeApplication::DocumentViewer(viewer) = self.runtime.application(instance).ok()?
        else {
            return None;
        };
        viewer.read_request(code, value)
    }

    pub fn apply_document_chunk(
        &mut self,
        window: WindowId,
        request: crate::file_explorer::DocumentReadRequest,
        bytes: &[u8],
        file_len: u64,
        file_offset: u64,
    ) -> bool {
        let Some(instance) = self.runtime.instance_for_window(window) else {
            return false;
        };
        let Ok(NativeApplication::DocumentViewer(viewer)) = self.runtime.application_mut(instance)
        else {
            return false;
        };
        if !viewer.apply_chunk(request, bytes, file_len, file_offset) {
            return false;
        }
        if let Some(window_state) = self.windows.get(window) {
            self.invalidate(content_bounds(window_state.bounds, Theme::get(self.theme)));
        }
        true
    }

    pub fn fail_document_read(&mut self, window: WindowId) {
        let Some(instance) = self.runtime.instance_for_window(window) else {
            return;
        };
        if let Ok(NativeApplication::DocumentViewer(viewer)) =
            self.runtime.application_mut(instance)
        {
            viewer.show_read_error();
            if let Some(window_state) = self.windows.get(window) {
                self.invalidate(content_bounds(window_state.bounds, Theme::get(self.theme)));
            }
        }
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
    pub fn selected_icon(&self) -> Option<DesktopIcon> {
        self.selected_icon
    }
    pub fn modal_dialog(&self) -> Option<Dialog> {
        self.dialog.get()
    }
    pub fn double_click_pending(&self) -> bool {
        self.pending_icon.is_some()
            || self.windows.windows().any(|window| {
                self.runtime
                    .instance_for_window(window.id)
                    .and_then(|instance| self.runtime.application(instance).ok())
                    .is_some_and(|application| match application {
                        NativeApplication::FileExplorer(explorer) => {
                            explorer.double_click_pending()
                        }
                        _ => false,
                    })
            })
    }
    pub fn advance_double_click_tick(&mut self) {
        if let Some((icon, remaining)) = self.pending_icon {
            if remaining <= 1 {
                self.pending_icon = None;
            } else {
                self.pending_icon = Some((icon, remaining - 1));
            }
        }
        for window in self.windows.windows() {
            let Some(instance) = self.runtime.instance_for_window(window.id) else {
                continue;
            };
            if let Ok(NativeApplication::FileExplorer(explorer)) =
                self.runtime.application_mut(instance)
            {
                explorer.advance_double_click_tick();
            }
        }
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
                let captured = match self.capture {
                    Capture::Application { window, instance } => Some((window, instance)),
                    _ => self.windows.focused().and_then(|window| {
                        self.runtime
                            .instance_for_window(window)
                            .map(|instance| (window, instance))
                    }),
                };
                if let Some((window, instance)) = captured {
                    let _ = self.dispatch_application_event(window, instance, Event::InputReset);
                }
                self.capture = Capture::None;
                self.left_down = false;
                self.invalidate(cursor_bounds(self.pointer));
                Some(DesktopNotice::InputReset)
            }
            Event::PointerMove(position) => self.pointer_move(position),
            Event::PointerContext { position } => self.pointer_context(position),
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
            Event::Key { key, pressed } => self.key_event(key, pressed),
            Event::Resize { window, bounds } => {
                let id = WindowId(window);
                if self.windows.resize(id, bounds.width, bounds.height).is_ok() {
                    if let Some(instance) = self.runtime.instance_for_window(id) {
                        if let Some(window) = self.windows.get(id) {
                            let _ = self.runtime.set_content_bounds(instance, window.bounds);
                        }
                    }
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
        self.sync_window_damage();
        notice
    }

    fn pointer_move(&mut self, requested: Point) -> Option<DesktopNotice> {
        let next = clamp_point(requested, self.screen);
        let old = self.pointer;
        self.pointer = next;
        if self.menu_kind.is_some() {
            let old_selection = self.menu.selected();
            if let Some(index) = self.menu_hit(next) {
                self.menu.hover(index);
            }
            if old_selection != self.menu.selected() {
                self.invalidate(self.menu_bounds());
            }
        }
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
                        if let (Some(instance), Some(resized)) = (
                            self.runtime.instance_for_window(window),
                            self.windows.get(window),
                        ) {
                            let _ = self.runtime.set_content_bounds(instance, resized.bounds);
                        }
                        return Some(DesktopNotice::WindowResized(window));
                    }
                }
                None
            }
            Capture::Application { window, instance } if self.left_down => {
                self.dispatch_application_event(window, instance, Event::PointerMove(next))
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

    fn reset_window_application_input(&mut self, window: WindowId) {
        if let Some(instance) = self.runtime.instance_for_window(window) {
            let _ = self.dispatch_application_event(window, instance, Event::InputReset);
        }
    }

    fn pointer_down(&mut self, p: Point) -> Option<DesktopNotice> {
        let old_focus = self.windows.focused().and_then(|window| {
            self.runtime
                .instance_for_window(window)
                .map(|instance| (window, instance))
        });
        let target_instance = self
            .windows
            .hit_test(p)
            .and_then(|window| self.runtime.instance_for_window(window));
        if let Some((window, instance)) = old_focus {
            if Some(instance) != target_instance {
                let _ = self.dispatch_application_event(window, instance, Event::InputReset);
            }
        }
        if self.dialog.get().is_some() {
            return self.dialog_pointer_down(p);
        }
        if self.menu_kind.is_some() {
            if let Some(index) = self.menu_hit(p) {
                self.menu.hover(index);
                let action = self.menu.activate();
                let kind = self.menu_kind.unwrap_or(MenuKind::Start);
                self.dismiss_menu();
                return action.map(|id| self.activate_menu_action(kind, id));
            }
            let kind = self.menu_kind.unwrap_or(MenuKind::Start);
            self.dismiss_menu();
            // The first outside click belongs to menu dismissal. Do not let
            // it leak through to a desktop icon, taskbar button, window, or
            // application control underneath the menu.
            self.capture = Capture::None;
            return Some(if kind == MenuKind::Start {
                DesktopNotice::StartMenuClosed
            } else {
                DesktopNotice::MenuClosed
            });
        }
        if start_button(self.screen).contains(p) {
            self.clear_icon_selection();
            if self.start_menu {
                self.dismiss_menu();
            } else {
                self.open_start_menu();
            }
            self.capture = Capture::None;
            self.invalidate(start_button(self.screen));
            self.invalidate(start_menu_bounds(self.screen));
            return Some(if self.start_menu {
                DesktopNotice::StartMenuOpened
            } else {
                DesktopNotice::StartMenuClosed
            });
        }
        let taskbar_count = self.windows.windows().count();
        let taskbar_page = taskbar_capacity(self.screen);
        let taskbar_max_offset = taskbar_count.saturating_sub(taskbar_page);
        self.taskbar_offset = self.taskbar_offset.min(taskbar_max_offset);
        if taskbar_count > taskbar_page && taskbar_page > 0 {
            if taskbar_previous_button(self.screen).contains(p) {
                if self.taskbar_offset > 0 {
                    self.taskbar_offset = self.taskbar_offset.saturating_sub(taskbar_page);
                    self.invalidate(taskbar_bounds(self.screen));
                }
                return None;
            }
            if taskbar_next_button(self.screen).contains(p) {
                if self.taskbar_offset < taskbar_max_offset {
                    self.taskbar_offset =
                        (self.taskbar_offset + taskbar_page).min(taskbar_max_offset);
                    self.invalidate(taskbar_bounds(self.screen));
                }
                return None;
            }
        }
        if let Some(id) =
            taskbar_window(self.screen, p, self.windows.windows(), self.taskbar_offset)
        {
            self.clear_icon_selection();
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
            self.clear_icon_selection();
            self.desktop_focus = false;
            let _ = self.windows.focus(id);
            let Some(window) = self.windows.get(id) else {
                return None;
            };
            if let Some(control) = self.control_at(window, p) {
                self.reset_window_application_input(id);
                self.capture = Capture::Press(control);
                self.invalidate(control.bounds);
                return Some(DesktopNotice::WindowFocused(id));
            }
            if resize_corner(window.bounds).contains(p) {
                self.reset_window_application_input(id);
                self.capture = Capture::Resize { window: id };
                return Some(DesktopNotice::WindowFocused(id));
            }
            if title_bounds(window.bounds, Theme::get(self.theme)).contains(p) {
                self.reset_window_application_input(id);
                self.capture = Capture::Move {
                    window: id,
                    dx: p.x.saturating_sub(window.bounds.x),
                    dy: p.y.saturating_sub(window.bounds.y),
                };
                return Some(DesktopNotice::WindowFocused(id));
            }
            self.focus_slot = 0;
            if let Some(instance) = self.runtime.instance_for_window(id) {
                self.capture = Capture::Application {
                    window: id,
                    instance,
                };
                let notice = self.dispatch_application_event(
                    id,
                    instance,
                    Event::PointerButton {
                        position: p,
                        pressed: true,
                    },
                );
                return notice.or(Some(DesktopNotice::WindowFocused(id)));
            }
            return Some(DesktopNotice::WindowFocused(id));
        }
        self.capture = Capture::None;
        self.focus_slot = 0;
        self.desktop_focus = true;
        if let Some(icon) = DesktopIcon::hit_test(self.screen, p) {
            if self
                .pending_icon
                .is_some_and(|(pending, ticks)| pending == icon && ticks > 0)
            {
                self.pending_icon = None;
                self.selected_icon = Some(icon);
                self.desktop_focus = true;
                self.invalidate(icon.bounds(self.screen));
                return Some(self.activate_icon(icon));
            }
            if self.selected_icon != Some(icon) {
                if let Some(old) = self.selected_icon {
                    self.invalidate(old.bounds(self.screen));
                }
                self.selected_icon = Some(icon);
                self.invalidate(icon.bounds(self.screen));
            }
            self.pending_icon = Some((icon, DOUBLE_CLICK_TICKS));
            return Some(DesktopNotice::IconSelected(icon));
        }
        if let Some(old) = self.selected_icon.take() {
            self.invalidate(old.bounds(self.screen));
        }
        self.pending_icon = None;
        None
    }

    fn pointer_context(&mut self, p: Point) -> Option<DesktopNotice> {
        self.pointer = clamp_point(p, self.screen);
        self.invalidate(cursor_bounds(self.pointer));
        if self.dialog.get().is_some() {
            return None;
        }
        if self.windows.hit_test(p).is_some() || DesktopIcon::hit_test(self.screen, p).is_some() {
            self.dismiss_menu();
            return None;
        }
        if self.menu_kind.is_some() {
            self.dismiss_menu();
        }
        self.menu_kind = Some(MenuKind::Context);
        self.menu_origin = self.pointer;
        let _ = self.menu.open(&CONTEXT_ITEMS);
        self.invalidate(self.menu_bounds());
        Some(DesktopNotice::MenuOpened)
    }

    fn activate_icon(&mut self, icon: DesktopIcon) -> DesktopNotice {
        if let Some(id) = icon.application_id() {
            self.launch_application(id)
        } else {
            self.open_dialog(Dialog::new(
                DialogKind::Information,
                "About ProtoOS",
                "A small, portable operating system desktop experiment.",
                self.windows.focused(),
                self.windows.focused(),
            ));
            DesktopNotice::IconActivated(icon)
        }
    }

    fn clear_icon_selection(&mut self) {
        self.pending_icon = None;
        if let Some(icon) = self.selected_icon.take() {
            self.invalidate(icon.bounds(self.screen));
        }
    }

    fn open_start_menu(&mut self) {
        let items: [MenuItem; MENU_CAPACITY] = core::array::from_fn(|index| {
            crate::applications::BUILTIN_APPLICATIONS
                .get(index)
                .map(|app| MenuItem::action(app.menu_label, index as u8))
                .unwrap_or(MenuItem::EMPTY)
        });
        let _ = self
            .menu
            .open(&items[..crate::applications::BUILTIN_APPLICATIONS.len()]);
        self.menu_kind = Some(MenuKind::Start);
        self.start_menu = true;
        let menu = self.menu_bounds();
        self.invalidate(menu);
    }

    fn dismiss_menu(&mut self) {
        if self.menu_kind.is_some() {
            let old = self.menu_bounds();
            self.menu_kind = None;
            self.menu.close();
            self.start_menu = false;
            self.invalidate(old);
            self.invalidate(start_button(self.screen));
        }
    }

    fn menu_items(&self) -> &[MenuItem] {
        self.menu.items()
    }

    fn menu_bounds(&self) -> Rect {
        let count = self.menu_items().len() as u32;
        let height = count
            .saturating_mul(30)
            .saturating_add(14)
            .min(self.screen.height.saturating_sub(TASKBAR_HEIGHT));
        match self.menu_kind {
            Some(MenuKind::Start) => Rect::new(
                self.screen.x.saturating_add(8),
                self.screen.y.saturating_add(
                    self.screen
                        .height
                        .saturating_sub(TASKBAR_HEIGHT)
                        .saturating_sub(height) as i32,
                ),
                220.min(self.screen.width),
                height,
            ),
            Some(MenuKind::Context) => {
                let x = self.menu_origin.x.clamp(
                    self.screen.x,
                    self.screen
                        .x
                        .saturating_add(self.screen.width.saturating_sub(220) as i32),
                );
                let y = self.menu_origin.y.clamp(
                    self.screen.y,
                    self.screen
                        .y
                        .saturating_add(self.screen.height.saturating_sub(height) as i32),
                );
                Rect::new(x, y, 220.min(self.screen.width), height)
            }
            None => Rect::new(0, 0, 0, 0),
        }
    }

    fn menu_hit(&self, p: Point) -> Option<usize> {
        let bounds = self.menu_bounds();
        if !bounds.contains(p) {
            return None;
        }
        let row = (p.y as i64 - bounds.y as i64 - 7) / 30;
        (row >= 0 && (row as usize) < self.menu_items().len()).then_some(row as usize)
    }

    fn activate_menu_action(&mut self, kind: MenuKind, action: u8) -> DesktopNotice {
        match kind {
            MenuKind::Start => self.start_menu_action(action as usize),
            MenuKind::Context => match action {
                0 => {
                    self.invalidate_all();
                    DesktopNotice::DesktopRefreshed
                }
                1 => {
                    self.open_dialog(Dialog::new(
                        DialogKind::Information,
                        "About ProtoOS",
                        "A small, portable operating system desktop experiment.",
                        None,
                        self.windows.focused(),
                    ));
                    DesktopNotice::DialogOpened
                }
                2 => {
                    self.open_dialog(Dialog::new(
                        DialogKind::Information,
                        "Display Information",
                        "Current framebuffer details",
                        None,
                        self.windows.focused(),
                    ));
                    DesktopNotice::DialogOpened
                }
                _ => {
                    self.open_dialog(Dialog::new(
                        DialogKind::Confirmation,
                        "Confirm Action",
                        "Demonstration only: continue?",
                        None,
                        self.windows.focused(),
                    ));
                    DesktopNotice::DialogOpened
                }
            },
        }
    }

    fn open_dialog(&mut self, dialog: Dialog) -> bool {
        self.dismiss_menu();
        self.capture = Capture::None;
        if self.dialog.open(dialog).is_ok() {
            self.invalidate_all();
            true
        } else {
            false
        }
    }

    fn close_dialog(&mut self, result: DialogResult) -> DesktopNotice {
        if let Some(dialog) = self.dialog.close() {
            if let Some(id) = dialog
                .restore_focus
                .filter(|id| self.windows.get(*id).is_some_and(|window| window.visible))
            {
                let _ = self.windows.focus(id);
            }
            self.invalidate_all();
        }
        DesktopNotice::DialogClosed(result)
    }

    fn dialog_pointer_down(&mut self, p: Point) -> Option<DesktopNotice> {
        let bounds = dialog_bounds(self.screen);
        if !bounds.contains(p) {
            return None;
        }
        if let Some(dialog) = self.dialog.get() {
            let (first, second) = dialog_buttons(bounds);
            if first.contains(p) {
                return Some(self.close_dialog(DialogResult::Accepted));
            }
            if dialog.kind == DialogKind::Confirmation && second.contains(p) {
                return Some(self.close_dialog(DialogResult::Rejected));
            }
        }
        None
    }

    fn key_dialog(&mut self, key: Key) -> Option<DesktopNotice> {
        let mut dialog = self.dialog.get()?;
        match key {
            Key::Tab | Key::Left | Key::Right => {
                dialog.toggle_button();
                self.dialog = DialogSlot::new();
                let _ = self.dialog.open(dialog);
                self.invalidate(dialog_bounds(self.screen));
                None
            }
            Key::Enter => Some(self.close_dialog(dialog.result())),
            Key::Escape if dialog.kind != DialogKind::Error => {
                Some(self.close_dialog(DialogResult::Rejected))
            }
            _ => None,
        }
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
            Capture::Application { window, instance } => self.dispatch_application_event(
                window,
                instance,
                Event::PointerButton {
                    position: p,
                    pressed: false,
                },
            ),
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
            ControlKind::LaunchCalculator => Some(self.launch_application(CALCULATOR_APP_ID)),
        }
    }

    fn close_window(&mut self, id: WindowId) -> Option<DesktopNotice> {
        if self.dialog.close_owned_by(id).is_some() {
            self.invalidate_all();
        }
        let instance = self.runtime.instance_for_window(id);
        let manager_result = self.windows.close(id);
        if let Some(instance) = instance {
            let _ = self.runtime.close_instance(instance);
        }
        if self.capture_window() == Some(id) {
            self.capture = Capture::None;
            self.left_down = false;
        }
        if manager_result.is_err() {
            return None;
        }
        self.invalidate(taskbar_bounds(self.screen));
        Some(DesktopNotice::WindowClosed(id))
    }
    fn capture_window(&self) -> Option<WindowId> {
        match self.capture {
            Capture::Move { window, .. }
            | Capture::Resize { window }
            | Capture::Application { window, .. } => Some(window),
            Capture::Press(c) => Some(c.window),
            Capture::None => None,
        }
    }
    fn open_shell_window(&mut self, id: WindowId) -> DesktopNotice {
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

    fn launch_application(&mut self, application_id: u16) -> DesktopNotice {
        let Ok(instance) = self.runtime.create_instance(application_id) else {
            return DesktopNotice::AppLaunchFailed(application_id);
        };
        let Some(window_id) = self.allocate_app_window_id() else {
            let _ = self.runtime.close_instance(instance);
            return DesktopNotice::AppLaunchFailed(application_id);
        };
        self.attach_application_window(application_id, instance, window_id)
    }

    fn attach_application_window(
        &mut self,
        application_id: u16,
        instance: InstanceId,
        window_id: WindowId,
    ) -> DesktopNotice {
        let Some(definition) = definition(application_id) else {
            let _ = self.runtime.close_instance(instance);
            return DesktopNotice::AppLaunchFailed(application_id);
        };
        let bounds = if matches!(application_id, 8 | 9 | 12 | 13) {
            let width = (self.screen.width * 7 / 10).clamp(220, 760);
            let height = (self.screen.height * 7 / 10).clamp(160, 560);
            // Keep multiple protected DOS Lab instances independently
            // visible so each execution context has a distinct desktop owner
            // window and can be closed without covering its peer.
            #[cfg(feature = "dos-console")]
            let dos_lab_offset = if application_id == crate::applications::DOS_LAB_APP_ID {
                self.windows
                    .windows()
                    .filter_map(|window| {
                        let existing = self.runtime.instance_for_window(window.id)?;
                        self.runtime.application_id(existing).ok()
                    })
                    .filter(|existing_id| *existing_id == application_id)
                    .count()
                    .min(i32::MAX as usize) as i32
                    * 32
            } else {
                0
            };
            #[cfg(not(feature = "dos-console"))]
            let dos_lab_offset = 0;
            Rect::new(
                self.screen.x
                    + (self.screen.width.saturating_sub(width) / 2) as i32
                    + dos_lab_offset,
                self.screen.y
                    + (self.screen.height.saturating_sub(height) / 2) as i32
                    + dos_lab_offset,
                width,
                height,
            )
        } else {
            self.demo_bounds()
        };
        if self
            .windows
            .open(window_id, definition.title, bounds)
            .is_err()
        {
            let _ = self.runtime.close_instance(instance);
            return DesktopNotice::AppLaunchFailed(application_id);
        }
        if self.runtime.associate_window(instance, window_id).is_err() {
            let _ = self.windows.close(window_id);
            let _ = self.runtime.close_instance(instance);
            return DesktopNotice::AppLaunchFailed(application_id);
        }
        let Some(window) = self.windows.get(window_id) else {
            let _ = self.runtime.dissociate_window(instance);
            let _ = self.runtime.close_instance(instance);
            return DesktopNotice::AppLaunchFailed(application_id);
        };
        if self
            .runtime
            .set_content_bounds(instance, window.bounds)
            .is_err()
            || self.windows.focus(window_id).is_err()
        {
            let _ = self.windows.close(window_id);
            let _ = self.runtime.close_instance(instance);
            return DesktopNotice::AppLaunchFailed(application_id);
        }
        self.invalidate(taskbar_bounds(self.screen));
        DesktopNotice::AppOpened(window_id)
    }

    fn allocate_app_window_id(&mut self) -> Option<WindowId> {
        while self.next_app_window_id <= u16::MAX as u32 {
            let candidate = WindowId(self.next_app_window_id as u16);
            self.next_app_window_id += 1;
            if self.windows.get(candidate).is_none()
                && self.runtime.instance_for_window(candidate).is_none()
            {
                return Some(candidate);
            }
        }
        None
    }

    fn demo_bounds(&self) -> Rect {
        let mut existing = [None; WINDOW_CAPACITY];
        for (slot, window) in self.windows.windows().enumerate() {
            existing[slot] = Some(window);
        }
        choose_window_bounds(self.screen, &existing)
    }

    fn demo_spec(&self, id: WindowId) -> (&'static str, Rect) {
        let title = definition(id.0)
            .map(|app| app.title)
            .unwrap_or("ProtoOS Window");
        (title, self.demo_bounds())
    }
    fn start_menu_action(&mut self, item: usize) -> DesktopNotice {
        let id = crate::applications::BUILTIN_APPLICATIONS
            .get(item)
            .map(|app| WindowId(app.id))
            .unwrap_or(ABOUT);
        match id.0 {
            1 | 2 | 5 => self.open_shell_window(id),
            application_id => self.launch_application(application_id),
        }
    }
    fn key_event(&mut self, key: Key, pressed: bool) -> Option<DesktopNotice> {
        if key == Key::Shift {
            self.shift_down = pressed;
        }
        if self.dialog.get().is_some() {
            return if pressed { self.key_dialog(key) } else { None };
        }
        if let Some(kind) = self.menu_kind {
            if !pressed {
                return None;
            }
            match key {
                Key::Escape => {
                    self.dismiss_menu();
                    return Some(if kind == MenuKind::Start {
                        DesktopNotice::StartMenuClosed
                    } else {
                        DesktopNotice::MenuClosed
                    });
                }
                Key::Up => {
                    let old = self.menu.selected();
                    self.menu.move_selection(-1);
                    if old != self.menu.selected() {
                        self.invalidate(self.menu_bounds());
                    }
                    return None;
                }
                Key::Down => {
                    let old = self.menu.selected();
                    self.menu.move_selection(1);
                    if old != self.menu.selected() {
                        self.invalidate(self.menu_bounds());
                    }
                    return None;
                }
                Key::Enter => {
                    let action = self.menu.activate();
                    self.dismiss_menu();
                    return action.map(|id| self.activate_menu_action(kind, id));
                }
                _ => return None,
            }
        }
        if self.desktop_focus {
            if !pressed {
                return None;
            }
            match key {
                Key::Escape => {
                    self.pending_icon = None;
                    if let Some(old) = self.selected_icon.take() {
                        self.invalidate(old.bounds(self.screen));
                    }
                    return None;
                }
                Key::Up | Key::Left | Key::Down | Key::Right => {
                    let old = self.selected_icon;
                    let current = old.map_or(0, DesktopIcon::index);
                    let next = if matches!(key, Key::Up | Key::Left) {
                        (current + 4) % 5
                    } else {
                        (current + 1) % 5
                    };
                    self.pending_icon = None;
                    self.selected_icon = DesktopIcon::from_index(next);
                    if old != self.selected_icon {
                        if let Some(icon) = old {
                            self.invalidate(icon.bounds(self.screen));
                        }
                        if let Some(icon) = self.selected_icon {
                            self.invalidate(icon.bounds(self.screen));
                        }
                    }
                    return None;
                }
                Key::Enter => return self.selected_icon.map(|icon| self.activate_icon(icon)),
                Key::Tab => {
                    self.desktop_focus = false;
                    if let Some(window) = self.windows.focused() {
                        let _ = self.windows.focus(window);
                        self.invalidate(taskbar_bounds(self.screen));
                    }
                    return None;
                }
                _ => return None,
            }
        }
        let Some(focused) = self.windows.focused() else {
            if pressed && matches!(key, Key::Up | Key::Down | Key::Left | Key::Right) {
                self.desktop_focus = true;
                self.selected_icon = Some(DesktopIcon::Counter);
                self.invalidate(DesktopIcon::Counter.bounds(self.screen));
            }
            return None;
        };
        if let Some(instance) = self.runtime.instance_for_window(focused) {
            return self.dispatch_application_event(focused, instance, Event::Key { key, pressed });
        }
        if !pressed {
            return None;
        }
        if key == Key::Tab {
            if let Some(window) = self.windows.get(focused) {
                let count = self
                    .keyboard_controls(window)
                    .iter()
                    .flatten()
                    .count()
                    .max(1) as u8;
                self.focus_slot = if self.shift_down {
                    self.focus_slot.wrapping_add(count).wrapping_sub(1) % count
                } else {
                    self.focus_slot.wrapping_add(1) % count
                };
                self.invalidate(window.bounds);
            }
            return None;
        }
        if key == Key::Enter {
            if let Some(window) = self.windows.get(focused) {
                let controls = self.keyboard_controls(window);
                if let Some(control) = controls.get(self.focus_slot as usize).copied().flatten() {
                    return self.activate_control(control);
                }
            }
        }
        None
    }

    fn dispatch_application_event(
        &mut self,
        window: WindowId,
        instance: InstanceId,
        event: Event,
    ) -> Option<DesktopNotice> {
        if self.runtime.instance_for_window(window) != Some(instance) {
            return Some(DesktopNotice::AppEventRejected(window));
        }
        if self.runtime.post_event(instance, event).is_err() {
            return Some(DesktopNotice::AppEventRejected(window));
        }
        let theme = Theme::get(self.theme);
        let dispatch = match self.runtime.dispatch_next(instance, theme) {
            Ok(Some(dispatch)) => dispatch,
            Ok(None) => return None,
            Err(_) => return Some(DesktopNotice::AppEventRejected(window)),
        };
        if dispatch.outcome.view_invalidated {
            if let Some(window_state) = self.windows.get(window) {
                self.invalidate(content_bounds(window_state.bounds, theme));
            }
        }
        if dispatch.outcome.close_requested {
            return self.close_window(window);
        }
        dispatch
            .outcome
            .signal
            .map(|signal| DesktopNotice::ApplicationSignal {
                window,
                application: self.runtime.application_id(instance).unwrap_or(0),
                code: signal.code,
                value: signal.value,
            })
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
            _ => {}
        }
        controls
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
        let mut visible = [Window::EMPTY; WINDOW_CAPACITY];
        let len = self.windows.ordered_visible(&mut visible);
        let theme = self.theme;
        let screen = self.screen;
        let start = self.start_menu;
        let menu_kind = self.menu_kind;
        let menu_len = self.menu.items().len();
        let mut menu_items = [MenuItem::EMPTY; MENU_CAPACITY];
        menu_items[..menu_len].copy_from_slice(self.menu.items());
        let menu_selected = self.menu.selected();
        let menu_origin = self.menu_origin;
        let selected_icon = self.selected_icon;
        let desktop_focus = self.desktop_focus;
        let dialog = self.dialog.get();
        let display = self.display;
        let pointer = self.pointer;
        let capture = self.capture;
        let focus_slot = self.focus_slot;
        let taskbar_offset = self.taskbar_offset;
        let progress = self.task_progress;
        let active = self.task_active;
        let runtime = &self.runtime;
        let focused = self.windows.focused();
        let taskbar: [Option<Window>; WINDOW_CAPACITY] =
            core::array::from_fn(|i| self.windows.windows().nth(i));
        self.compositor.compose_if_dirty(surface, |surface| {
            draw_interactive_scene(
                surface,
                screen,
                theme,
                start,
                menu_kind,
                &menu_items[..menu_len],
                menu_selected,
                menu_origin,
                selected_icon,
                desktop_focus,
                dialog,
                display,
                pointer,
                capture,
                focus_slot,
                focused,
                &visible[..len],
                &taskbar,
                taskbar_offset,
                progress,
                active,
                runtime,
            )
        })
    }
}
#[cfg(test)]
mod tests;
