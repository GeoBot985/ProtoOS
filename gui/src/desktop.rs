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
const DOUBLE_CLICK_TICKS: u8 = 5; // Existing GUI PIT is 10 Hz: approximately 500 ms.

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
        let Some(instance) = self.runtime.instance_for_window(window) else { return false; };
        let Ok(NativeApplication::DosLab(application)) = self.runtime.application_mut(instance) else { return false; };
        if application.append_protected_output(bytes) == 0 { return false; }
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
            self.desktop_focus = false;
            self.pending_icon = None;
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
                progress,
                active,
                runtime,
            )
        })
    }
}
fn draw_interactive_scene(
    surface: &mut Surface<'_>,
    screen: Rect,
    theme_id: ThemeId,
    start: bool,
    menu_kind: Option<MenuKind>,
    menu_items: &[MenuItem],
    menu_selected: Option<usize>,
    menu_origin: Point,
    selected_icon: Option<DesktopIcon>,
    desktop_focus: bool,
    dialog: Option<Dialog>,
    display: DisplayMetadata,
    pointer: Point,
    capture: Capture,
    focus_slot: u8,
    focused: Option<WindowId>,
    windows: &[Window],
    taskbar: &[Option<Window>; WINDOW_CAPACITY],
    progress: u8,
    active: bool,
    runtime: &ApplicationRuntime<
        NativeApplication,
        16,
        APP_INSTANCE_CAPACITY,
        APP_EVENT_QUEUE_CAPACITY,
    >,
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
    for icon in DesktopIcon::ALL {
        draw_desktop_icon(
            surface,
            icon,
            icon.bounds(screen),
            selected_icon == Some(icon),
            desktop_focus,
            theme,
        );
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
        let state = taskbar_visual_state(*window, focused);
        draw_button(surface, bounds, task_title(*window), theme, state);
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
            progress,
            active,
            runtime,
        );
    }
    if let Some(kind) = menu_kind {
        let bounds = menu_bounds_for(screen, kind, menu_origin, menu_items.len());
        draw_menu(surface, bounds, menu_items, menu_selected, theme);
    } else if start {
        draw_start_menu(surface, screen, theme);
    }
    if let Some(dialog) = dialog {
        draw_dialog(surface, screen, dialog, display, theme);
    }
    draw_cursor(surface, pointer, theme);
}

fn draw_desktop_icon(
    surface: &mut Surface<'_>,
    icon: DesktopIcon,
    bounds: Rect,
    selected: bool,
    focused: bool,
    theme: Theme,
) {
    if selected {
        surface.fill_rect(bounds, theme.button_pressed);
        surface.stroke_rect(bounds, 1, theme.focus);
    } else if focused {
        surface.stroke_rect(bounds, 1, theme.button_hover);
    }
    let center_x = bounds.x + bounds.width as i32 / 2;
    let symbol = Rect::new(center_x - 13, bounds.y + 4, 26, 26);
    let color = match icon {
        DesktopIcon::Counter => theme.focus,
        DesktopIcon::Calculator => theme.title_active,
        DesktopIcon::TextEditor => theme.frame,
        DesktopIcon::NotesViewer => theme.title_inactive,
        DesktopIcon::FileExplorer => theme.focus,
        DesktopIcon::About => theme.button_hover,
    };
    match icon {
        DesktopIcon::Counter => {
            surface.fill_rect(symbol, color);
            surface.hline(symbol.x + 5, symbol.y + 12, 16, theme.window);
            surface.vline(symbol.x + 12, symbol.y + 5, 16, theme.window);
        }
        DesktopIcon::Calculator => {
            surface.fill_rect(symbol, color);
            for i in 0..2 {
                for j in 0..2 {
                    surface.fill_rect(
                        Rect::new(symbol.x + 5 + j * 8, symbol.y + 5 + i * 8, 4, 4),
                        theme.window,
                    );
                }
            }
        }
        DesktopIcon::TextEditor | DesktopIcon::NotesViewer => {
            surface.fill_rect(symbol, color);
            for line in 0..3 {
                surface.hline(symbol.x + 5, symbol.y + 7 + line * 6, 16, theme.window);
            }
        }
        DesktopIcon::FileExplorer => {
            surface.fill_rect(symbol, color);
            surface.stroke_rect(symbol, 1, theme.window);
            surface.hline(symbol.x + 2, symbol.y + 8, 22, theme.window);
        }
        DesktopIcon::About => {
            surface.fill_rect(symbol, color);
            surface.text(symbol.x + 10, symbol.y + 5, "i", theme.window);
        }
    }
    surface.text(bounds.x + 1, bounds.y + 36, icon.label(), theme.text);
}

fn menu_bounds_for(screen: Rect, kind: MenuKind, origin: Point, count: usize) -> Rect {
    let task_height = TASKBAR_HEIGHT.min(screen.height);
    let height = (count as u32)
        .saturating_mul(30)
        .saturating_add(14)
        .min(screen.height.saturating_sub(task_height));
    match kind {
        MenuKind::Start => Rect::new(
            screen.x.saturating_add(8),
            screen.y.saturating_add(
                screen
                    .height
                    .saturating_sub(task_height)
                    .saturating_sub(height) as i32,
            ),
            220.min(screen.width),
            height,
        ),
        MenuKind::Context => {
            let max_x = screen
                .x
                .saturating_add(screen.width.saturating_sub(220) as i32);
            let max_y = screen
                .y
                .saturating_add(screen.height.saturating_sub(height) as i32);
            Rect::new(
                origin.x.clamp(screen.x, max_x),
                origin.y.clamp(screen.y, max_y),
                220.min(screen.width),
                height,
            )
        }
    }
}

fn draw_menu(
    surface: &mut Surface<'_>,
    bounds: Rect,
    items: &[MenuItem],
    selected: Option<usize>,
    theme: Theme,
) {
    surface.fill_rect(bounds, theme.window);
    surface.stroke_rect(bounds, 2, theme.frame);
    for (index, item) in items.iter().enumerate() {
        let row = Rect::new(
            bounds.x + 6,
            bounds.y + 7 + index as i32 * 30,
            bounds.width.saturating_sub(12),
            28,
        );
        match item.kind {
            MenuItemKind::Separator => surface.hline(
                row.x + 2,
                row.y + 13,
                row.width.saturating_sub(4),
                theme.frame,
            ),
            MenuItemKind::Action(_) => draw_button(
                surface,
                row,
                item.label,
                theme,
                if !item.enabled {
                    VisualState::Disabled
                } else if selected == Some(index) {
                    VisualState::Hovered
                } else {
                    VisualState::Normal
                },
            ),
        }
    }
}

fn dialog_bounds(screen: Rect) -> Rect {
    let width = 420.min(screen.width);
    let height = 190.min(
        screen
            .height
            .saturating_sub(TASKBAR_HEIGHT.min(screen.height)),
    );
    Rect::new(
        screen
            .x
            .saturating_add(screen.width.saturating_sub(width) as i32 / 2),
        screen
            .y
            .saturating_add(screen.height.saturating_sub(height) as i32 / 2),
        width,
        height,
    )
}

fn dialog_buttons(bounds: Rect) -> (Rect, Rect) {
    let y = bounds
        .y
        .saturating_add(bounds.height as i32)
        .saturating_sub(42);
    let width = 88.min(bounds.width.saturating_sub(12) / 2);
    (
        Rect::new(bounds.x.saturating_add(6), y, width, 28),
        Rect::new(
            bounds
                .x
                .saturating_add(bounds.width as i32)
                .saturating_sub(width as i32 + 6),
            y,
            width,
            28,
        ),
    )
}

fn draw_dialog(
    surface: &mut Surface<'_>,
    screen: Rect,
    dialog: Dialog,
    display: DisplayMetadata,
    theme: Theme,
) {
    let bounds = dialog_bounds(screen);
    surface.fill_rect(
        Rect::new(bounds.x + 4, bounds.y + 4, bounds.width, bounds.height),
        Color::rgb(16, 20, 25),
    );
    draw_window_frame(surface, bounds, dialog.title, theme, true);
    let content = content_bounds(bounds, theme);
    surface.text(content.x + 12, content.y + 16, dialog.message, theme.text);
    if dialog.title == "Display Information" {
        draw_number_line(
            surface,
            content.x + 12,
            content.y + 40,
            "Resolution: ",
            display.width,
            " x ",
            display.height,
            theme.text,
        );
        draw_number_line(
            surface,
            content.x + 12,
            content.y + 58,
            "Stride bytes: ",
            display.stride_bytes,
            "",
            0,
            theme.text,
        );
        surface.text(
            content.x + 12,
            content.y + 76,
            display.pixel_format,
            theme.text,
        );
    }
    let (first, second) = dialog_buttons(bounds);
    draw_button(
        surface,
        first,
        if dialog.kind == DialogKind::Confirmation {
            "Yes"
        } else {
            "OK"
        },
        theme,
        if dialog.selected_button() == 0 {
            VisualState::Focused
        } else {
            VisualState::Normal
        },
    );
    if dialog.kind == DialogKind::Confirmation {
        draw_button(
            surface,
            second,
            "No",
            theme,
            if dialog.selected_button() == 1 {
                VisualState::Focused
            } else {
                VisualState::Normal
            },
        );
    }
}

fn draw_number_line(
    surface: &mut Surface<'_>,
    x: i32,
    y: i32,
    prefix: &str,
    first: u32,
    middle: &str,
    second: u32,
    color: Color,
) {
    let mut bytes = [0u8; 64];
    let mut len = 0;
    append_text(&mut bytes, &mut len, prefix);
    append_decimal(&mut bytes, &mut len, first);
    append_text(&mut bytes, &mut len, middle);
    if second != 0 {
        append_decimal(&mut bytes, &mut len, second);
    }
    let text = core::str::from_utf8(&bytes[..len]).unwrap_or("");
    surface.text(x, y, text, color);
}

fn append_text(output: &mut [u8], len: &mut usize, text: &str) {
    for byte in text.bytes() {
        if *len < output.len() {
            output[*len] = byte;
            *len += 1;
        }
    }
}

fn append_decimal(output: &mut [u8], len: &mut usize, value: u32) {
    let mut digits = [0u8; 10];
    let mut value = value;
    let mut index = digits.len();
    loop {
        index -= 1;
        digits[index] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    for digit in &digits[index..] {
        if *len < output.len() {
            output[*len] = *digit;
            *len += 1;
        }
    }
}

fn draw_managed_window(
    surface: &mut Surface<'_>,
    w: Window,
    theme: Theme,
    focus_slot: u8,
    capture: Capture,
    is_focused: bool,
    progress: u8,
    active: bool,
    runtime: &ApplicationRuntime<
        NativeApplication,
        16,
        APP_INSTANCE_CAPACITY,
        APP_EVENT_QUEUE_CAPACITY,
    >,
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
        ABOUT => {
            surface.text(content.x + 14, content.y + 18, "PROTOOS DESKTOP", theme.text);
            surface.text(
                content.x + 14,
                content.y + 40,
                "Portable operating system project",
                theme.text,
            );
            surface.text(
                content.x + 14,
                content.y + 64,
                "Early x86-64 QEMU desktop",
                theme.text,
            );
            surface.text(
                content.x + 14,
                content.y + 88,
                "Storage and apps are experimental",
                theme.text,
            );
        }
        _ => {
            if let Some(instance) = runtime.instance_for_window(w.id) {
                let _ = runtime.render_content(instance, surface, content, theme);
            }
        }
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
    let rows = crate::applications::BUILTIN_APPLICATIONS.len() as u32;
    let height = rows
        .saturating_mul(30)
        .saturating_add(14)
        .min(screen.height.saturating_sub(TASKBAR_HEIGHT));
    Rect::new(
        screen.x + 8,
        screen.y + screen.height.saturating_sub(TASKBAR_HEIGHT) as i32 - height as i32,
        220,
        height,
    )
}
#[cfg(test)]
fn start_menu_item(screen: Rect, p: Point) -> Option<usize> {
    let menu = start_menu_bounds(screen);
    if !menu.contains(p) {
        return None;
    }
    let row = (p.y - menu.y - 6) / 30;
    (0..crate::applications::BUILTIN_APPLICATIONS.len() as i32)
        .contains(&row)
        .then_some(row as usize)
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
fn task_title(window: Window) -> &'static str {
    window.title
}

fn taskbar_visual_state(window: Window, focused: Option<WindowId>) -> VisualState {
    if window.state == WindowState::Minimized {
        VisualState::Disabled
    } else if focused == Some(window.id) {
        VisualState::Focused
    } else {
        VisualState::Normal
    }
}

fn choose_window_bounds(screen: Rect, existing: &[Option<Window>]) -> Rect {
    let width = 380u32.min(screen.width.saturating_sub(32)).max(220);
    let height = 280u32
        .min(screen.height.saturating_sub(TASKBAR_HEIGHT + 16))
        .max(150);
    let left = screen.x.saturating_add(16);
    let right = screen
        .x
        .saturating_add(screen.width.saturating_sub(width).min(i32::MAX as u32) as i32)
        .saturating_sub(16);
    let center = screen
        .x
        .saturating_add((screen.width.saturating_sub(width) / 2) as i32);
    let top = screen.y.saturating_add(16);
    let lower = screen
        .y
        .saturating_add(screen.height.saturating_sub(TASKBAR_HEIGHT + height + 16) as i32)
        .max(top);
    let candidates = [
        Rect::new(center, top, width, height),
        Rect::new(left, top, width, height),
        Rect::new(right, top, width, height),
        Rect::new(center, lower, width, height),
        Rect::new(left, lower, width, height),
        Rect::new(right, lower, width, height),
    ];
    let mut best = candidates[0];
    let mut best_overlap = u64::MAX;
    for candidate in candidates {
        let overlap = existing
            .iter()
            .flatten()
            .filter(|window| window.visible && window.state != WindowState::Minimized)
            .filter_map(|window| candidate.intersection(window.bounds))
            .map(|intersection| intersection.width as u64 * intersection.height as u64)
            .sum();
        if overlap < best_overlap {
            best = candidate;
            best_overlap = overlap;
        }
    }
    best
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
    use crate::applications::NOTES_VIEWER_APP_ID;
    use crate::renderer::{PixelFormat, Surface};
    use crate::runtime::RuntimeApplication;

    #[test]
    fn file_explorer_registry_bridge_keeps_instances_independent_and_opens_owned_documents() {
        let mut desktop = InteractiveDesktop::new(Rect::new(0, 0, 800, 600));
        let first = match desktop.start_menu_action(7) {
            DesktopNotice::AppOpened(window) => window,
            other => panic!("File Explorer launch failed: {other:?}"),
        };
        let request = desktop
            .file_explorer_request(first, crate::file_explorer::SIGNAL_REFRESH, 0)
            .unwrap();
        assert_eq!(request.path_len, 0);
        let mut page = crate::file_explorer::Page::EMPTY;
        page.total = 1;
        page.push(crate::file_explorer::Entry::from_utf16(&[b'D' as u16], 0, true).unwrap());
        assert!(desktop.apply_file_explorer_page(first, b"", page));
        let second = match desktop.launch_application(8) {
            DesktopNotice::AppOpened(window) => window,
            other => panic!("second File Explorer launch failed: {other:?}"),
        };
        assert!(desktop.apply_file_explorer_page(
            second,
            b"OTHER",
            crate::file_explorer::Page::EMPTY
        ));
        let first_app = desktop
            .runtime
            .application(desktop.runtime.instance_for_window(first).unwrap())
            .unwrap();
        let second_app = desktop
            .runtime
            .application(desktop.runtime.instance_for_window(second).unwrap())
            .unwrap();
        match first_app {
            NativeApplication::FileExplorer(app) => assert_eq!(app.current_path(), b""),
            _ => panic!("first instance type mismatch"),
        }
        match second_app {
            NativeApplication::FileExplorer(app) => assert_eq!(app.current_path(), b"OTHER"),
            _ => panic!("second instance type mismatch"),
        }
        let viewer = desktop
            .open_readonly_document("actual.txt", b"contents\r\n")
            .unwrap();
        let viewer_app = desktop
            .runtime
            .application(desktop.runtime.instance_for_window(viewer).unwrap())
            .unwrap();
        assert!(matches!(viewer_app, NativeApplication::DocumentViewer(_)));
    }

    #[test]
    fn explorer_pending_double_click_is_cancelled_when_desktop_focus_is_lost() {
        let screen = Rect::new(0, 0, 800, 600);
        let mut desktop = InteractiveDesktop::new(screen);
        let window = match desktop.start_menu_action(7) {
            DesktopNotice::AppOpened(window) => window,
            other => panic!("File Explorer launch failed: {other:?}"),
        };
        let mut page = crate::file_explorer::Page::EMPTY;
        page.total = 1;
        page.push(crate::file_explorer::Entry::from_utf16(&[b'A' as u16], 1, false).unwrap());
        assert!(desktop.apply_file_explorer_page(window, b"", page));
        let bounds = desktop.windows.get(window).unwrap().bounds;
        let row = Point {
            x: bounds.x + 20,
            y: bounds.y + Theme::BLUE.title_height as i32 + 74,
        };
        let _ = click(&mut desktop, row);
        assert!(desktop.double_click_pending());
        let outside = Point { x: 790, y: 590 };
        desktop.handle(Event::PointerButton {
            position: outside,
            pressed: true,
        });
        assert!(!desktop.double_click_pending());
        for _ in 0..DOUBLE_CLICK_TICKS {
            desktop.advance_double_click_tick();
        }
        assert!(!desktop.double_click_pending());
    }

    #[test]
    fn gui07_document_open_rejects_full_runtime_without_losing_explorers() {
        let mut desktop = InteractiveDesktop::new(Rect::new(0, 0, 800, 600));
        let mut windows = [WindowId(0); APP_INSTANCE_CAPACITY];
        for (index, slot) in windows.iter_mut().enumerate() {
            let window = match desktop.launch_application(8) {
                DesktopNotice::AppOpened(window) => window,
                other => panic!("Explorer {index} failed before capacity: {other:?}"),
            };
            *slot = window;
            let path: &[u8] = if index % 2 == 0 { b"LEFT" } else { b"RIGHT" };
            assert!(desktop.apply_file_explorer_page(
                window,
                path,
                crate::file_explorer::Page::EMPTY
            ));
        }

        assert_eq!(desktop.runtime.active_instances(), APP_INSTANCE_CAPACITY);
        let open_windows = desktop.windows.windows().count();
        assert_eq!(open_windows, APP_INSTANCE_CAPACITY + 2);
        assert_eq!(desktop.open_readonly_document("full.txt", b"bounded"), None);
        assert_eq!(desktop.runtime.active_instances(), APP_INSTANCE_CAPACITY);
        assert_eq!(desktop.windows.windows().count(), open_windows);
        for (index, window) in windows.iter().enumerate() {
            let instance = desktop.runtime.instance_for_window(*window).unwrap();
            let NativeApplication::FileExplorer(explorer) =
                desktop.runtime.application(instance).unwrap()
            else {
                panic!("Explorer {index} changed application type after rejected open");
            };
            let expected_path: &[u8] = if index % 2 == 0 { b"LEFT" } else { b"RIGHT" };
            assert_eq!(explorer.current_path(), expected_path);
        }

        desktop.close_window(windows[0]).unwrap();
        let recovered = desktop
            .open_readonly_document("recovered.txt", b"bounded")
            .expect("closing an Explorer must release capacity for a viewer");
        assert!(matches!(
            desktop
                .runtime
                .application(desktop.runtime.instance_for_window(recovered).unwrap())
                .unwrap(),
            NativeApplication::DocumentViewer(_)
        ));
        assert_eq!(desktop.runtime.active_instances(), APP_INSTANCE_CAPACITY);
    }

    #[test]
    fn taskbar_distinguishes_focused_inactive_and_minimized_windows() {
        let screen = Rect::new(0, 0, 640, 480);
        let mut windows = WindowManager::<4>::new(screen);
        windows
            .open(WindowId(40), "First", Rect::new(20, 20, 200, 120))
            .unwrap();
        windows
            .open(WindowId(41), "Second", Rect::new(40, 40, 200, 120))
            .unwrap();
        let focused = windows
            .windows()
            .find(|window| window.id == WindowId(41))
            .unwrap();
        let inactive = windows
            .windows()
            .find(|window| window.id == WindowId(40))
            .unwrap();
        assert_eq!(
            taskbar_visual_state(focused, windows.focused()),
            VisualState::Focused
        );
        assert_eq!(
            taskbar_visual_state(inactive, windows.focused()),
            VisualState::Normal
        );
        windows.minimize(WindowId(40)).unwrap();
        let minimized = windows
            .windows()
            .find(|window| window.id == WindowId(40))
            .unwrap();
        assert_eq!(
            taskbar_visual_state(minimized, windows.focused()),
            VisualState::Disabled
        );
    }

    #[test]
    fn new_windows_choose_the_least_overlapping_deterministic_position() {
        let screen = Rect::new(0, 0, 1280, 720);
        let mut windows = WindowManager::<4>::new(screen);
        windows
            .open(WindowId(40), "Center", Rect::new(450, 16, 380, 280))
            .unwrap();
        let existing = [windows.windows().next()];
        let placed = choose_window_bounds(screen, &existing);
        assert_eq!(placed, Rect::new(16, 16, 380, 280));
        assert_eq!(
            placed.intersection(windows.windows().next().unwrap().bounds),
            None
        );
        assert_eq!(choose_window_bounds(screen, &existing), placed);
    }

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
    fn notes_viewer_launches_from_the_shared_registry_and_owns_independent_instances() {
        let mut desktop = InteractiveDesktop::new(Rect::new(0, 0, 800, 600));
        assert_eq!(
            start_menu_item(
                Rect::new(0, 0, 800, 600),
                Point {
                    x: 20,
                    y: start_menu_bounds(Rect::new(0, 0, 800, 600)).y + 6 + 6 * 30 + 10,
                },
            ),
            Some(6)
        );
        let first = match desktop.start_menu_action(6) {
            DesktopNotice::AppOpened(window) => window,
            other => panic!("Notes Viewer launch failed: {other:?}"),
        };
        let second = match desktop.start_menu_action(6) {
            DesktopNotice::AppOpened(window) => window,
            other => panic!("second Notes Viewer launch failed: {other:?}"),
        };
        assert_ne!(first, second);
        assert_eq!(desktop.runtime.active_instances(), 2);
        let first_instance = desktop.runtime.instance_for_window(first).unwrap();
        let second_instance = desktop.runtime.instance_for_window(second).unwrap();
        assert_eq!(desktop.runtime.application_id(first_instance), Ok(7));
        assert_eq!(desktop.runtime.application_id(second_instance), Ok(7));
        assert!(matches!(
            desktop.runtime.application(first_instance),
            Ok(NativeApplication::Notes(_))
        ));
        assert!(matches!(
            desktop.runtime.application(second_instance),
            Ok(NativeApplication::Notes(_))
        ));

        let original = desktop.windows.get(second).unwrap().bounds;
        let corner = Point {
            x: original.x + original.width as i32 - 6,
            y: original.y + original.height as i32 - 6,
        };
        desktop.handle(Event::PointerButton {
            position: corner,
            pressed: true,
        });
        desktop.handle(Event::PointerMove(Point {
            x: corner.x,
            y: corner.y - 140,
        }));
        desktop.handle(Event::PointerButton {
            position: Point {
                x: corner.x,
                y: corner.y - 140,
            },
            pressed: false,
        });
        let resized = desktop.windows.get(second).unwrap().bounds;
        assert!(resized.height < original.height);
        assert_eq!(
            desktop
                .runtime
                .application(second_instance)
                .unwrap()
                .bounds(),
            resized
        );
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
    fn runtime_desktop_routes_mixed_app_input_and_cleans_only_the_closed_instance() {
        let screen = Rect::new(0, 0, 800, 600);
        let mut desktop = InteractiveDesktop::new(screen);
        let counter = match desktop.launch_application(COUNTER_APP_ID) {
            DesktopNotice::AppOpened(window) => window,
            other => panic!("counter launch failed: {other:?}"),
        };
        let calculator = match desktop.launch_application(CALCULATOR_APP_ID) {
            DesktopNotice::AppOpened(window) => window,
            other => panic!("calculator launch failed: {other:?}"),
        };
        let editor = match desktop.launch_application(EDITOR_APP_ID) {
            DesktopNotice::AppOpened(window) => window,
            other => panic!("editor launch failed: {other:?}"),
        };
        assert_eq!(desktop.runtime.active_instances(), 3);
        let counter_instance = desktop.runtime.instance_for_window(counter).unwrap();
        let calculator_instance = desktop.runtime.instance_for_window(calculator).unwrap();
        let editor_instance = desktop.runtime.instance_for_window(editor).unwrap();
        assert_eq!(
            desktop.runtime.application_id(counter_instance),
            Ok(COUNTER_APP_ID)
        );
        assert_eq!(
            desktop.runtime.application_id(calculator_instance),
            Ok(CALCULATOR_APP_ID)
        );
        assert_eq!(
            desktop.runtime.application_id(editor_instance),
            Ok(EDITOR_APP_ID)
        );

        desktop.windows.focus(editor).unwrap();
        let editor_window = desktop.windows.get(editor).unwrap();
        let content = content_bounds(editor_window.bounds, Theme::get(desktop.theme));
        let input = Point {
            x: content.x + 20,
            y: content.y + 42,
        };
        desktop.handle(Event::PointerButton {
            position: input,
            pressed: true,
        });
        desktop.handle(Event::PointerButton {
            position: input,
            pressed: false,
        });
        desktop.handle(Event::Key {
            key: Key::Character('Q'),
            pressed: true,
        });
        assert!(matches!(
            desktop.runtime.application(editor_instance),
            Ok(NativeApplication::Editor(app)) if app.text() == "Q"
        ));

        desktop.windows.focus(calculator).unwrap();
        desktop.handle(Event::Key {
            key: Key::Character('R'),
            pressed: true,
        });
        assert!(matches!(
            desktop.runtime.application(editor_instance),
            Ok(NativeApplication::Editor(app)) if app.text() == "Q"
        ));

        desktop
            .runtime
            .post_event(calculator_instance, Event::InputReset)
            .unwrap();
        assert_eq!(
            desktop.close_window(calculator),
            Some(DesktopNotice::WindowClosed(calculator))
        );
        assert_eq!(desktop.runtime.active_instances(), 2);
        assert_eq!(desktop.runtime.instance_for_window(calculator), None);
        assert_eq!(
            desktop.runtime.application_id(calculator_instance),
            Err(crate::runtime::RuntimeError::StaleInstance)
        );
        assert_eq!(
            desktop.runtime.instance_for_window(counter),
            Some(counter_instance)
        );
        assert_eq!(
            desktop.runtime.instance_for_window(editor),
            Some(editor_instance)
        );
        assert!(desktop.windows.get(calculator).is_none());
    }

    #[test]
    fn launch_rolls_back_on_window_capacity_and_association_failure() {
        let screen = Rect::new(0, 0, 800, 600);
        let mut full = InteractiveDesktop::new(screen);
        for id in 10..32 {
            full.windows
                .open(
                    WindowId(id),
                    "Capacity fixture",
                    Rect::new(10, 10, 200, 120),
                )
                .unwrap();
        }
        assert_eq!(full.windows.windows().count(), WINDOW_CAPACITY);
        assert_eq!(
            full.launch_application(COUNTER_APP_ID),
            DesktopNotice::AppLaunchFailed(COUNTER_APP_ID)
        );
        assert_eq!(full.runtime.active_instances(), 0);
        assert_eq!(full.windows.windows().count(), WINDOW_CAPACITY);

        let mut association = InteractiveDesktop::new(screen);
        let original_focus = association.focused();
        let occupied_id = WindowId(0x700);
        let original = association.runtime.create_instance(COUNTER_APP_ID).unwrap();
        association
            .runtime
            .associate_window(original, occupied_id)
            .unwrap();
        let rejected = association
            .runtime
            .create_instance(CALCULATOR_APP_ID)
            .unwrap();
        assert_eq!(
            association.attach_application_window(CALCULATOR_APP_ID, rejected, occupied_id),
            DesktopNotice::AppLaunchFailed(CALCULATOR_APP_ID)
        );
        assert_eq!(association.windows.get(occupied_id), None);
        assert_eq!(association.runtime.active_instances(), 1);
        assert_eq!(
            association.runtime.instance_for_window(occupied_id),
            Some(original)
        );
        assert_eq!(association.focused(), original_focus);
    }

    #[test]
    fn six_instances_fill_remaining_window_capacity_and_one_hundred_cycles_release() {
        let screen = Rect::new(0, 0, 800, 600);
        let mut desktop = InteractiveDesktop::new(screen);
        assert_eq!(
            desktop.open_shell_window(ABOUT),
            DesktopNotice::AppOpened(ABOUT)
        );
        let app_ids = [
            COUNTER_APP_ID,
            CALCULATOR_APP_ID,
            EDITOR_APP_ID,
            NOTES_VIEWER_APP_ID,
        ];
        let mut opened = [WindowId(0); APP_INSTANCE_CAPACITY];
        for index in 0..APP_INSTANCE_CAPACITY {
            let app_id = app_ids[index % app_ids.len()];
            let window = match desktop.launch_application(app_id) {
                DesktopNotice::AppOpened(window) => window,
                other => panic!("launch {index} failed: {other:?}"),
            };
            opened[index] = window;
        }
        assert_eq!(desktop.runtime.active_instances(), APP_INSTANCE_CAPACITY);
        assert_eq!(desktop.windows.windows().count(), WINDOW_CAPACITY);
        assert_eq!(
            desktop.launch_application(COUNTER_APP_ID),
            DesktopNotice::AppLaunchFailed(COUNTER_APP_ID)
        );
        for window in opened {
            assert!(desktop.close_window(window).is_some());
        }
        assert_eq!(desktop.runtime.active_instances(), 0);
        assert_eq!(desktop.windows.windows().count(), SHELL_WINDOW_CAPACITY);

        let mut previous_instance = None;
        for cycle in 0..100 {
            let app_id = app_ids[cycle % app_ids.len()];
            let window = match desktop.launch_application(app_id) {
                DesktopNotice::AppOpened(window) => window,
                other => panic!("repeated launch failed: {other:?}"),
            };
            let instance = desktop.runtime.instance_for_window(window).unwrap();
            if let Some(previous) = previous_instance {
                assert_ne!(
                    instance, previous,
                    "a reused runtime slot must advance generation"
                );
                assert_eq!(
                    desktop.runtime.application_id(previous),
                    Err(crate::runtime::RuntimeError::StaleInstance)
                );
            }
            assert_eq!(desktop.runtime.pending_events(instance), Ok(0));
            for _ in 0..APP_EVENT_QUEUE_CAPACITY {
                desktop
                    .runtime
                    .post_event(instance, Event::InputReset)
                    .unwrap();
            }
            assert_eq!(
                desktop.runtime.pending_events(instance),
                Ok(APP_EVENT_QUEUE_CAPACITY)
            );
            assert_eq!(
                desktop.runtime.post_event(instance, Event::InputReset),
                Err(crate::runtime::RuntimeError::EventQueueFull)
            );
            assert_eq!(
                desktop.close_window(window),
                Some(DesktopNotice::WindowClosed(window))
            );
            assert_eq!(desktop.runtime.active_instances(), 0);
            assert_eq!(desktop.runtime.instance_for_window(window), None);
            assert_eq!(
                desktop.runtime.pending_events(instance),
                Err(crate::runtime::RuntimeError::StaleInstance)
            );
            previous_instance = Some(instance);
        }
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
        let window = match desktop.handle(Event::PointerButton {
            position: item,
            pressed: true,
        }) {
            Some(DesktopNotice::AppOpened(window)) => window,
            other => panic!("counter launch failed: {other:?}"),
        };
        desktop.handle(Event::PointerButton {
            position: item,
            pressed: false,
        });
        let instance = desktop.runtime.instance_for_window(window).unwrap();
        let bounds = match desktop.runtime.application(instance).unwrap() {
            NativeApplication::Counter(counter) => counter.button_bounds(Theme::get(desktop.theme)),
            _ => panic!("counter window associated with another application"),
        };
        let point = Point {
            x: bounds.x + bounds.width as i32 / 2,
            y: bounds.y + bounds.height as i32 / 2,
        };
        desktop.handle(Event::PointerButton {
            position: point,
            pressed: true,
        });
        assert!(matches!(
            desktop.handle(Event::PointerButton {
                position: point,
                pressed: false
            }),
            Some(DesktopNotice::ApplicationSignal {
                window: found_window,
                application: 6,
                code: 2,
                value: 1,
            }) if found_window == window
        ));
        desktop.handle(Event::PointerButton {
            position: point,
            pressed: true,
        });
        assert!(matches!(
            desktop.handle(Event::PointerButton {
                position: point,
                pressed: false
            }),
            Some(DesktopNotice::ApplicationSignal { value: 2, .. })
        ));
    }

    #[test]
    fn counter_increment_bounds_match_gui_acceptance_display_geometry() {
        let mut desktop = InteractiveDesktop::new(Rect::new(0, 0, 1280, 720));
        desktop.theme = ThemeId::Classic;
        assert_eq!(
            crate::applications::BUILTIN_APPLICATIONS.len(),
            if cfg!(feature = "dos-console") {
                12
            } else if cfg!(feature = "dos-hello") {
                9
            } else {
                8
            }
        );
        assert_eq!(
            crate::applications::BUILTIN_APPLICATIONS[5].id,
            COUNTER_APP_ID
        );
        let window = match desktop.launch_application(COUNTER_APP_ID) {
            DesktopNotice::AppOpened(window) => window,
            other => panic!("counter launch failed: {other:?}"),
        };
        assert_eq!(
            desktop.windows.get(window).unwrap().bounds,
            Rect::new(16, 384, 380, 280)
        );
        let instance = desktop.runtime.instance_for_window(window).unwrap();
        let bounds = match desktop.runtime.application(instance).unwrap() {
            NativeApplication::Counter(counter) => counter.button_bounds(Theme::get(desktop.theme)),
            _ => panic!("counter window associated with another application"),
        };
        assert_eq!(bounds, Rect::new(117, 580, 52, 30));
        let blue_bounds = match desktop.runtime.application(instance).unwrap() {
            NativeApplication::Counter(counter) => counter.button_bounds(Theme::BLUE),
            _ => unreachable!(),
        };
        assert_eq!(blue_bounds, Rect::new(118, 582, 52, 30));
    }

    #[cfg(feature = "dos-hello")]
    #[test]
    fn dos_hello_runs_the_fixture_in_a_managed_window_and_relaunches_cleanly() {
        let _guard = crate::dos_execution::test_guard();
        let mut desktop = InteractiveDesktop::new(Rect::new(0, 0, 1280, 720));
        let first = match desktop.start_menu_action(8) {
            DesktopNotice::AppOpened(window) => window,
            other => panic!("DOS Hello launch failed: {other:?}"),
        };
        assert_eq!(desktop.windows.get(first).unwrap().title, "DOS — Hello.COM");
        let result = desktop.dos_hello_result(first).unwrap();
        assert_eq!(
            result.status,
            crate::dos_execution::ExecutionStatus::Completed
        );
        assert_eq!(
            &result.output[..result.output_len],
            crate::dos_execution::DOS_HELLO_OUTPUT
        );
        assert_eq!(result.exit_code, Some(42));
        assert!(result.fixture_loaded);

        assert_eq!(
            desktop.handle(Event::Close { window: first.0 }),
            Some(DesktopNotice::WindowClosed(first))
        );
        let second = match desktop.start_menu_action(8) {
            DesktopNotice::AppOpened(window) => window,
            other => panic!("DOS Hello relaunch failed: {other:?}"),
        };
        assert_ne!(first, second);
        let result = desktop.dos_hello_result(second).unwrap();
        assert_eq!(
            result.status,
            crate::dos_execution::ExecutionStatus::Completed
        );
        assert_eq!(result.instructions, 9);
        assert_eq!(result.exit_code, Some(42));
        assert_eq!(desktop.runtime.active_instances(), 1);
    }

    #[cfg(feature = "dos-console")]
    #[test]
    fn dos_console_waits_routes_input_only_to_focus_and_cancels_on_close() {
        let _guard = crate::dos_execution::test_guard();
        let mut desktop = InteractiveDesktop::new(Rect::new(0, 0, 1280, 720));
        let console = match desktop.start_menu_action(9) {
            DesktopNotice::AppOpened(window) => window,
            other => panic!("DOS Console launch failed: {other:?}"),
        };
        assert_eq!(
            desktop.dos_console_session(console).unwrap().status(),
            crate::dos_execution::SessionStatus::Running
        );
        assert_eq!(
            desktop.advance_dos_session().unwrap().1,
            crate::dos_execution::SessionStatus::WaitingForInput
        );
        assert!(crate::dos_execution::workspace_active());

        let calculator = match desktop.launch_application(CALCULATOR_APP_ID) {
            DesktopNotice::AppOpened(window) => window,
            other => panic!("Calculator launch failed: {other:?}"),
        };
        desktop.handle(Event::Key {
            key: Key::Character('X'),
            pressed: true,
        });
        assert_eq!(
            desktop
                .dos_console_session(console)
                .unwrap()
                .accepted_input(),
            0
        );
        desktop.windows.focus(console).unwrap();
        desktop.handle(Event::Key {
            key: Key::Character('A'),
            pressed: true,
        });
        assert_eq!(
            desktop
                .dos_console_session(console)
                .unwrap()
                .accepted_input(),
            1
        );
        assert_eq!(
            desktop.dos_console_session(console).unwrap().queued_input(),
            1
        );
        desktop.windows.focus(calculator).unwrap();

        desktop.close_window(console);
        assert!(!crate::dos_execution::workspace_active());
        let replacement = crate::dos_execution::DosConsoleSession::new();
        assert!(replacement.active());
        drop(replacement);
        assert!(!crate::dos_execution::workspace_active());
    }

    #[cfg(feature = "dos-console")]
    #[test]
    fn dos_vga_is_managed_routes_focus_keys_and_cancels_on_close() {
        let _guard = crate::dos_execution::test_guard();
        let mut desktop = InteractiveDesktop::new(Rect::new(0, 0, 1280, 720));
        let window = match desktop.launch_application(crate::applications::DOS_VGA_APP_ID) {
            DesktopNotice::AppOpened(window) => window,
            other => panic!("DOS VGA launch failed: {other:?}"),
        };
        assert_eq!(
            desktop
                .windows()
                .find(|item| item.id == window)
                .unwrap()
                .title,
            "DOS — VGA Demo.COM"
        );
        assert_eq!(
            crate::applications::definition(crate::applications::DOS_VGA_APP_ID)
                .unwrap()
                .menu_label,
            "DOS VGA Demo"
        );
        assert!(desktop.dos_vga_session(window).unwrap().active());
        desktop.handle(Event::Key {
            key: Key::Character('D'),
            pressed: true,
        });
        assert_eq!(desktop.dos_vga_session(window).unwrap().accepted_input(), 1);
        assert!(crate::dos_execution::workspace_active());
        desktop.close_window(window);
        assert!(!crate::dos_execution::workspace_active());
    }

    #[cfg(feature = "dos-console")]
    #[test]
    fn dos_compatibility_lab_launches_catalog_runs_and_reuses_after_expected_failure() {
        use crate::dos_execution::{ExpectationResult, ObservedOutcome, SessionStatus};
        let _guard = crate::dos_execution::test_guard();
        let mut desktop = InteractiveDesktop::new(Rect::new(0, 0, 1280, 720));
        let lab = match desktop.start_menu_action(11) {
            DesktopNotice::AppOpened(window) => window,
            other => panic!("DOS Compatibility Lab launch failed: {other:?}"),
        };
        assert_eq!(
            desktop
                .windows()
                .find(|window| window.id == lab)
                .unwrap()
                .title,
            "DOS Compatibility Lab"
        );
        assert_eq!(crate::dos_catalog::CATALOG.len(), 6);
        assert!(desktop.dos_lab_session(lab).is_none());

        let lab_bounds = desktop
            .windows()
            .find(|window| window.id == lab)
            .unwrap()
            .bounds;
        desktop.handle(Event::PointerButton {
            position: Point {
                x: lab_bounds.x + 2 + 250,
                y: lab_bounds.y + 32 + 15,
            },
            pressed: true,
        });
        assert!(crate::dos_execution::workspace_active());
        for _ in 0..8 {
            if desktop.advance_dos_session().is_none() {
                break;
            }
        }
        let hello = desktop.dos_lab_session(lab).unwrap();
        assert_eq!(hello.status(), SessionStatus::Completed);
        assert_eq!(hello.output(), b"Hello from ProtoOS DOS\r\n");
        assert_eq!(hello.exit_code(), Some(42));
        assert_eq!(hello.expectation(), ExpectationResult::Pass);
        assert!(!crate::dos_execution::workspace_active());

        for _ in 0..3 {
            desktop.handle(Event::Key {
                key: Key::Down,
                pressed: true,
            });
        }
        desktop.handle(Event::Key {
            key: Key::Enter,
            pressed: true,
        });
        assert_eq!(
            desktop.advance_dos_session().unwrap().1,
            SessionStatus::Error
        );
        let negative = desktop.dos_lab_session(lab).unwrap();
        assert_eq!(negative.observed(), ObservedOutcome::UnsupportedOpcode);
        assert_eq!(negative.expectation(), ExpectationResult::ExpectedFailure);
        assert_eq!(negative.diagnostic().opcode, Some(0x0f));
        assert!(!crate::dos_execution::workspace_active());

        for _ in 0..3 {
            desktop.handle(Event::Key {
                key: Key::Up,
                pressed: true,
            });
        }
        desktop.handle(Event::Key {
            key: Key::Enter,
            pressed: true,
        });
        for _ in 0..8 {
            if desktop.advance_dos_session().is_none() {
                break;
            }
        }
        assert_eq!(desktop.dos_lab_session(lab).unwrap().exit_code(), Some(42));
        assert!(!crate::dos_execution::workspace_active());
    }

    #[cfg(feature = "dos-console")]
    #[test]
    fn protected_dos_lab_instances_receive_distinct_visible_bounds() {
        let mut desktop = InteractiveDesktop::new(Rect::new(0, 0, 1280, 720));
        let first = desktop
            .open_application_by_id(crate::applications::DOS_LAB_APP_ID)
            .expect("first DOS Lab instance should open");
        let second = desktop
            .open_application_by_id(crate::applications::DOS_LAB_APP_ID)
            .expect("second DOS Lab instance should open");
        let first_bounds = desktop
            .windows()
            .find(|window| window.id == first)
            .unwrap()
            .bounds;
        let second_bounds = desktop
            .windows()
            .find(|window| window.id == second)
            .unwrap()
            .bounds;

        assert_eq!(second_bounds.x - first_bounds.x, 32);
        assert_eq!(second_bounds.y - first_bounds.y, 32);
        assert!(first_bounds.intersection(second_bounds).is_some());
        desktop.close_window(second);
        assert!(desktop.windows().any(|window| window.id == first));
        assert!(desktop.runtime.instance_for_window(first).is_some());
    }

    fn click(desktop: &mut InteractiveDesktop, position: Point) -> Option<DesktopNotice> {
        let pressed = desktop.handle(Event::PointerButton {
            position,
            pressed: true,
        });
        let released = desktop.handle(Event::PointerButton {
            position,
            pressed: false,
        });
        pressed.or(released)
    }

    #[test]
    fn icon_click_selects_second_click_launches_and_keyboard_enter_activates() {
        let screen = Rect::new(0, 0, 1280, 720);
        let mut desktop = InteractiveDesktop::new(screen);
        let counter = DesktopIcon::Counter.bounds(screen);
        let point = Point {
            x: counter.x + 8,
            y: counter.y + 8,
        };
        assert!(matches!(
            click(&mut desktop, point),
            Some(DesktopNotice::IconSelected(DesktopIcon::Counter))
        ));
        assert_eq!(desktop.selected_icon(), Some(DesktopIcon::Counter));
        assert!(desktop.double_click_pending());
        assert!(matches!(
            click(&mut desktop, point),
            Some(DesktopNotice::AppOpened(_))
        ));
        assert!(!desktop.double_click_pending());
        assert_eq!(desktop.runtime.active_instances(), 1);

        let mut keyboard = InteractiveDesktop::new(screen);
        keyboard.handle(Event::PointerButton {
            position: point,
            pressed: true,
        });
        keyboard.handle(Event::Key {
            key: Key::Enter,
            pressed: true,
        });
        assert_eq!(keyboard.runtime.active_instances(), 1);
        assert_eq!(
            keyboard.runtime.application_id(
                keyboard
                    .runtime
                    .instance_for_window(keyboard.focused().unwrap())
                    .unwrap()
            ),
            Ok(COUNTER_APP_ID)
        );
    }

    #[test]
    fn icon_timeout_is_bounded_and_empty_desktop_clears_selection() {
        let screen = Rect::new(0, 0, 1280, 720);
        let mut desktop = InteractiveDesktop::new(screen);
        let bounds = DesktopIcon::Calculator.bounds(screen);
        let point = Point {
            x: bounds.x + 4,
            y: bounds.y + 4,
        };
        click(&mut desktop, point);
        for _ in 0..DOUBLE_CLICK_TICKS {
            desktop.advance_double_click_tick();
        }
        assert!(!desktop.double_click_pending());
        assert_eq!(desktop.runtime.active_instances(), 0);
        assert_eq!(click(&mut desktop, Point { x: 1000, y: 600 }), None);
        assert_eq!(desktop.selected_icon(), None);
    }

    #[test]
    fn reusable_start_and_context_menus_route_mouse_keyboard_and_clamp_to_edges() {
        let screen = Rect::new(0, 0, 800, 600);
        let mut desktop = InteractiveDesktop::new(screen);
        let start = start_button(screen);
        click(
            &mut desktop,
            Point {
                x: start.x + 10,
                y: start.y + 10,
            },
        );
        assert!(desktop.start_menu);
        desktop.handle(Event::Key {
            key: Key::Down,
            pressed: true,
        });
        desktop.handle(Event::Key {
            key: Key::Down,
            pressed: true,
        });
        desktop.handle(Event::Key {
            key: Key::Enter,
            pressed: true,
        });
        assert_eq!(desktop.runtime.active_instances(), 1);
        assert!(!desktop.start_menu);

        let edge = Point { x: 799, y: 559 };
        assert!(matches!(
            desktop.handle(Event::PointerContext { position: edge }),
            Some(DesktopNotice::MenuOpened)
        ));
        let bounds = desktop.menu_bounds();
        assert!(bounds.x >= screen.x && bounds.y >= screen.y);
        assert!(bounds.x as i64 + bounds.width as i64 <= screen.width as i64);
        assert!(bounds.y as i64 + bounds.height as i64 <= screen.height as i64);
        desktop.handle(Event::Key {
            key: Key::Down,
            pressed: true,
        });
        desktop.handle(Event::Key {
            key: Key::Down,
            pressed: true,
        });
        desktop.handle(Event::Key {
            key: Key::Down,
            pressed: true,
        });
        assert!(matches!(
            desktop.handle(Event::Key {
                key: Key::Enter,
                pressed: true
            }),
            Some(DesktopNotice::DialogOpened)
        ));
        assert!(desktop.modal_dialog().is_some());
    }

    #[test]
    fn outside_menu_click_only_dismisses_and_the_next_click_is_delivered() {
        let screen = Rect::new(0, 0, 1280, 720);
        let mut desktop = InteractiveDesktop::new(screen);
        let counter_window = match desktop.launch_application(COUNTER_APP_ID) {
            DesktopNotice::AppOpened(window) => window,
            other => panic!("counter launch failed: {other:?}"),
        };
        let counter_instance = desktop.runtime.instance_for_window(counter_window).unwrap();
        let counter_button = match desktop.runtime.application(counter_instance).unwrap() {
            NativeApplication::Counter(counter) => counter.button_bounds(Theme::get(desktop.theme)),
            _ => panic!("counter window associated with another application"),
        };
        let counter_control = Point {
            x: counter_button.x + counter_button.width as i32 / 2,
            y: counter_button.y + counter_button.height as i32 / 2,
        };
        let shortcut = DesktopIcon::Counter.bounds(screen);
        let shortcut_point = Point {
            x: shortcut.x + 8,
            y: shortcut.y + 8,
        };
        let other_window_bounds = desktop.windows.get(SETTINGS).unwrap().bounds;
        let other_window_title = Point {
            x: other_window_bounds.x + 100,
            y: other_window_bounds.y + 10,
        };
        let start = start_button(screen);
        let taskbar_start = Point {
            x: start.x + 10,
            y: start.y + 10,
        };
        let empty_desktop = Point { x: 1100, y: 120 };

        // Empty desktop, shortcut, app control, taskbar and another window
        // must all remain untouched by the click that dismisses the menu.
        let outside_targets = [
            empty_desktop,
            shortcut_point,
            counter_control,
            taskbar_start,
            other_window_title,
        ];
        for (index, target) in outside_targets.into_iter().enumerate() {
            let expected_notice = if index == 2 {
                // Place a context menu well away from the counter control;
                // its dismissal is checked against the same application path.
                assert_eq!(
                    desktop.handle(Event::PointerContext {
                        position: Point { x: 1100, y: 100 }
                    }),
                    Some(DesktopNotice::MenuOpened)
                );
                DesktopNotice::MenuClosed
            } else {
                desktop.open_start_menu();
                DesktopNotice::StartMenuClosed
            };
            let focused_before = desktop.focused();
            let windows_before = desktop.windows().count();
            assert!(
                !desktop.menu_bounds().contains(target),
                "target {index} inside menu"
            );
            assert_eq!(
                desktop.handle(Event::PointerButton {
                    position: target,
                    pressed: true,
                }),
                Some(expected_notice),
                "outside target {index} must only dismiss the menu"
            );
            assert!(!desktop.start_menu);
            assert_eq!(desktop.capture, Capture::None);
            assert_eq!(desktop.focused(), focused_before);
            assert_eq!(desktop.windows().count(), windows_before);
            assert_eq!(desktop.runtime.active_instances(), 1);
            assert!(matches!(
                desktop.runtime.application(counter_instance),
                Ok(NativeApplication::Counter(counter))
                    if counter.value() == if index > 2 { 1 } else { 0 }
            ));
            assert_eq!(
                desktop.handle(Event::PointerButton {
                    position: target,
                    pressed: false,
                }),
                None,
                "release after dismissal must not be forwarded"
            );
            if index == 2 {
                assert_eq!(desktop.focused(), Some(counter_window));
                desktop.handle(Event::PointerButton {
                    position: counter_control,
                    pressed: true,
                });
                let next_app_click = desktop.handle(Event::PointerButton {
                    position: counter_control,
                    pressed: false,
                });
                assert!(
                    matches!(
                        next_app_click,
                        Some(DesktopNotice::ApplicationSignal {
                            window,
                            application: COUNTER_APP_ID,
                            value: 1,
                            ..
                        }) if window == counter_window
                    ),
                    "independent app click result: {next_app_click:?}"
                );
            }
        }

        // Dismissal never incremented the application; only the independent
        // click above did.
        assert!(matches!(
            desktop.runtime.application(counter_instance),
            Ok(NativeApplication::Counter(counter)) if counter.value() == 1
        ));

        desktop.open_start_menu();
        assert_eq!(
            desktop.handle(Event::Key {
                key: Key::Escape,
                pressed: true,
            }),
            Some(DesktopNotice::StartMenuClosed)
        );

        // A context menu has the same one-click dismissal rule.
        let context_origin = Point { x: 1000, y: 500 };
        assert_eq!(
            desktop.handle(Event::PointerContext {
                position: context_origin
            }),
            Some(DesktopNotice::MenuOpened)
        );
        let context_focus_before = desktop.focused();
        let dismissal_target = Point { x: 1000, y: 120 };
        assert!(!desktop.menu_bounds().contains(dismissal_target));
        assert_eq!(
            desktop.handle(Event::PointerButton {
                position: dismissal_target,
                pressed: true,
            }),
            Some(DesktopNotice::MenuClosed)
        );
        assert_eq!(desktop.focused(), context_focus_before);
        assert_eq!(desktop.capture, Capture::None);
        assert_eq!(
            desktop.handle(Event::PointerButton {
                position: dismissal_target,
                pressed: false,
            }),
            None
        );
    }

    #[test]
    fn modal_dialog_blocks_owner_input_restores_live_focus_and_closes_with_owner() {
        let screen = Rect::new(0, 0, 800, 600);
        let mut desktop = InteractiveDesktop::new(screen);
        let window = match desktop.launch_application(CALCULATOR_APP_ID) {
            DesktopNotice::AppOpened(id) => id,
            other => panic!("{other:?}"),
        };
        let instance = desktop.runtime.instance_for_window(window).unwrap();
        assert!(desktop.open_dialog(Dialog::new(
            DialogKind::Information,
            "About ProtoOS",
            "Modal test",
            Some(window),
            Some(window)
        )));
        assert_eq!(
            desktop.handle(Event::Key {
                key: Key::Character('7'),
                pressed: true
            }),
            None
        );
        assert_eq!(desktop.runtime.pending_events(instance), Ok(0));
        assert_eq!(
            desktop.handle(Event::Key {
                key: Key::Enter,
                pressed: true
            }),
            Some(DesktopNotice::DialogClosed(DialogResult::Accepted))
        );
        assert_eq!(desktop.focused(), Some(window));

        assert!(desktop.open_dialog(Dialog::new(
            DialogKind::Information,
            "About ProtoOS",
            "Owner test",
            Some(window),
            Some(window)
        )));
        desktop.close_window(window);
        assert!(desktop.modal_dialog().is_none());
        assert_ne!(desktop.focused(), Some(window));
    }

    #[test]
    fn display_dialog_renders_in_both_themes_and_exposes_measured_metadata() {
        let screen = Rect::new(0, 0, 640, 480);
        let display = DisplayMetadata {
            width: 640,
            height: 480,
            stride_bytes: 1920,
            pixel_format: "RGB888",
        };
        let dialog = Dialog::new(
            DialogKind::Information,
            "Display Information",
            "Current framebuffer details",
            None,
            None,
        );
        let mut blue = vec![0u8; 640 * 480 * 3];
        let mut classic = vec![0u8; 640 * 480 * 3];
        let mut b = Surface::new(
            &mut blue,
            640,
            480,
            1920,
            crate::renderer::PixelFormat::Rgb888,
        )
        .unwrap();
        let mut c = Surface::new(
            &mut classic,
            640,
            480,
            1920,
            crate::renderer::PixelFormat::Rgb888,
        )
        .unwrap();
        draw_dialog(&mut b, screen, dialog, display, Theme::get(ThemeId::Blue));
        draw_dialog(
            &mut c,
            screen,
            dialog,
            display,
            Theme::get(ThemeId::Classic),
        );
        assert_ne!(b.buffer(), c.buffer());
        assert_eq!(display.width, 640);
        assert_eq!(display.stride_bytes, 1920);
    }
}
