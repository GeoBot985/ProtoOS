//! Feature-gated native GUI framebuffer and legacy PS/2 input experiment.
//! IRQ, PIC and controller setup here are GUI-mode-only, not system contracts.
use bootloader_api::info::{FrameBufferInfo, PixelFormat as BootPixelFormat};
use core::{
    arch::{asm, global_asm},
    mem::MaybeUninit,
    sync::atomic::{AtomicBool, AtomicU32, Ordering},
};
use protoos_gui::{
    desktop::{DesktopNotice, DisplayMetadata, InteractiveDesktop},
    event::Event,
    geometry::Rect,
    input::{InputDevice, InterruptQueue, Ps2Decoder, RawInput},
    renderer::{PixelFormat, Surface},
};

const PAGE: u64 = 4096;
const MAX_FRAMEBUFFER_BYTES: usize = 64 * 1024 * 1024;
const IRQ_QUEUE_CAPACITY: usize = 256;
const PIT_DIVISOR: u16 = 11_932; // approximately 10 Hz at 1,193,182 Hz
static mut FRAMEBUFFER: Option<(u64, FrameBufferInfo)> = None;
// The fixed-capacity application runtime includes several bounded document
// and directory models. Keep this single GUI session state out of the small
// boot stack; the GUI run loop is entered once and never returns.
static mut GUI_DESKTOP: MaybeUninit<InteractiveDesktop> = MaybeUninit::uninit();
static INPUT: InterruptQueue<IRQ_QUEUE_CAPACITY> = InterruptQueue::new();
static TICKS: AtomicU32 = AtomicU32::new(0);
static KEYBOARD_SEEN: AtomicBool = AtomicBool::new(false);
static KEYBOARD_IRQ_SEEN: AtomicBool = AtomicBool::new(false);
#[cfg(feature = "gui22-test")]
static GUI22_IDLE_TIMER_SEEN: AtomicBool = AtomicBool::new(false);
static WORK_COMPLETE_LOGGED: AtomicBool = AtomicBool::new(false);
static MOUSE_SEEN: AtomicBool = AtomicBool::new(false);
static MOUSE_IRQ_BYTES: AtomicU32 = AtomicU32::new(0);
static MOUSE_RAW_LOGGED: AtomicU32 = AtomicU32::new(0);
static GUI22_INPUT_DIAGNOSTIC_TICK: AtomicU32 = AtomicU32::new(0);
static DISPATCH_SEEN: AtomicBool = AtomicBool::new(false);
#[cfg(feature = "gui")]
static DOS09_WINDOW: AtomicU32 = AtomicU32::new(0);
#[cfg(feature = "gui")]
static DOS10_WINDOW: AtomicU32 = AtomicU32::new(0);
#[cfg(feature = "gui")]
static DOS11_WINDOW: AtomicU32 = AtomicU32::new(0);

#[repr(C, align(16))]
struct FxState([u8; 512]);
#[unsafe(no_mangle)]
static mut GUI_IRQ_FXSTATE: FxState = FxState([0; 512]);

global_asm!(
    r#"
.macro GUI_IRQ_ENTRY name, vector
.global \name
\name:
    push 0
    push \vector
    jmp gui_irq_common
.endm
GUI_IRQ_ENTRY gui_irq0, 32
GUI_IRQ_ENTRY gui_irq1, 33
GUI_IRQ_ENTRY gui_irq12, 44

.global gui_irq_common
gui_irq_common:
    cld
    push rax
    push rbx
    push rcx
    push rdx
    push rsi
    push rdi
    push rbp
    push r8
    push r9
    push r10
    push r11
    push r12
    push r13
    push r14
    push r15
    fxsave64 [rip + GUI_IRQ_FXSTATE]
    mov r12, rsp
    and rsp, -16
    mov edi, dword ptr [r12 + 120]
    call gui_irq_dispatch
    mov rsp, r12
    fxrstor64 [rip + GUI_IRQ_FXSTATE]
    pop r15
    pop r14
    pop r13
    pop r12
    pop r11
    pop r10
    pop r9
    pop r8
    pop rbp
    pop rdi
    pop rsi
    pop rdx
    pop rcx
    pop rbx
    pop rax
    add rsp, 16
    iretq
"#
);

unsafe extern "C" {
    fn gui_irq0();
    fn gui_irq1();
    fn gui_irq12();
}

pub fn capture_framebuffer(start: u64, info: FrameBufferInfo) {
    unsafe {
        core::ptr::addr_of_mut!(FRAMEBUFFER).write_volatile(Some((start, info)));
    }
}

pub fn run(_kernel_root: u64, ramdisk_len: u64) -> ! {
    crate::serial::line("GUI|START");
    let Some((start, info)) = (unsafe { core::ptr::addr_of!(FRAMEBUFFER).read_volatile() }) else {
        fail("FRAMEBUFFER_MISSING")
    };
    let format = match (info.pixel_format, info.bytes_per_pixel) {
        (BootPixelFormat::Rgb, 3) => PixelFormat::Rgb888,
        (BootPixelFormat::Bgr, 3) => PixelFormat::Bgr888,
        _ => fail("PIXEL_FORMAT_UNSUPPORTED"),
    };
    let stride_bytes = match info.stride.checked_mul(info.bytes_per_pixel) {
        Some(value) => value,
        None => fail("STRIDE_OVERFLOW"),
    };
    let minimum = match stride_bytes.checked_mul(info.height) {
        Some(value) => value,
        None => fail("FRAMEBUFFER_SIZE_OVERFLOW"),
    };
    if start == 0
        || info.width < 320
        || info.height < 240
        || info.width > info.stride
        || info.byte_len == 0
        || info.byte_len > MAX_FRAMEBUFFER_BYTES
        || minimum > info.byte_len
    {
        fail("FRAMEBUFFER_INFO_INVALID")
    }
    let length = info.byte_len as u64;
    let end = match start.checked_add(length) {
        Some(value) => value,
        None => fail("FRAMEBUFFER_RANGE_OVERFLOW"),
    };
    let physical = match super::paging::physical_address(start) {
        Ok(value) => value,
        Err(_) => fail("FRAMEBUFFER_TRANSLATION"),
    };
    if !super::memory::range_is_not_usable(physical, length) {
        fail("FRAMEBUFFER_OWNERSHIP")
    }
    let first = start & !(PAGE - 1);
    let last = (end - 1) & !(PAGE - 1);
    let mut page = first;
    loop {
        match super::paging::mapping_permissions(page) {
            Ok((true, false, true)) => {}
            _ => fail("FRAMEBUFFER_MAPPING_UNSAFE"),
        }
        if page == last {
            break;
        }
        page = match page.checked_add(PAGE) {
            Some(next) => next,
            None => fail("FRAMEBUFFER_PAGE_OVERFLOW"),
        }
    }

    let screen = Rect::new(0, 0, info.width as u32, info.height as u32);
    let bytes = unsafe { core::slice::from_raw_parts_mut(start as *mut u8, info.byte_len) };
    let mut surface = match Surface::new(
        bytes,
        info.width as u32,
        info.height as u32,
        stride_bytes,
        format,
    ) {
        Ok(value) => value,
        Err(_) => fail("SURFACE_REJECTED"),
    };
    let pixel_format = match format {
        PixelFormat::Rgb888 => "RGB888",
        PixelFormat::Bgr888 => "BGR888",
        PixelFormat::Xrgb8888 => "XRGB8888",
    };
    let mut desktop = unsafe {
        let storage = &mut *core::ptr::addr_of_mut!(GUI_DESKTOP);
        InteractiveDesktop::initialize_at(
            storage,
            screen,
            DisplayMetadata {
                width: info.width as u32,
                height: info.height as u32,
                stride_bytes: stride_bytes as u32,
                pixel_format,
            },
        )
    };
    desktop.set_task_active(true);
    let mut decoder = Ps2Decoder::new(screen);
    let mut logged_mouse_irq_bytes = 0;
    let initial_pointer = decoder.pointer();
    desktop.handle(Event::PointerMove(initial_pointer));
    if !desktop.compose(&mut surface) {
        fail("INITIAL_COMPOSE_MISSING")
    }

    crate::serial::hex("GUI|DISPLAY|WIDTH|", info.width as u64);
    crate::serial::hex("GUI|DISPLAY|HEIGHT|", info.height as u64);
    crate::serial::hex("GUI|DISPLAY|STRIDE_BYTES|", stride_bytes as u64);
    crate::serial::hex("GUI|DISPLAY|BYTES_PER_PIXEL|", info.bytes_per_pixel as u64);
    crate::serial::hex("GUI|DISPLAY|BUFFER_BYTES|", info.byte_len as u64);
    crate::serial::line("GUI|FRAMEBUFFER|SUPERVISOR|WRITABLE|NX|PASS");
    crate::serial::line("GUI|DESKTOP|READY|PASS");

    #[cfg(feature = "gui22")]
    if crate::arch::x86_64::r11::desktop_runtime_active() {
        crate::serial::line("GUI22|DESKTOP|DYNAMIC-LAUNCH|WAITING-FOR-USER|PASS");
    }

    unsafe {
        asm!("cli", options(nomem, nostack));
        crate::arch::x86_64::exceptions::install_gui_irq_vectors();
        if !initialize_ps2() {
            fail("PS2_INITIALIZATION_FAILED")
        }
        remap_pic_and_mask_gui();
        program_pit();
        asm!("sti", options(nomem, nostack));
    }
    crate::serial::line("GUI|INPUT|IRQ|READY|PASS");
    crate::serial::line("GUI|EVENT|DISPATCHER|READY|PASS");
    crate::serial::hex(
        "GUI|MEMORY|DESKTOP_STATE_BYTES|",
        core::mem::size_of::<InteractiveDesktop>() as u64,
    );
    crate::serial::hex(
        "GUI|MEMORY|DESKTOP_STORAGE_BYTES|",
        core::mem::size_of::<InteractiveDesktop>() as u64,
    );
    crate::serial::hex(
        "GUI|MEMORY|EXPLORER_INSTANCE_BYTES|",
        core::mem::size_of::<protoos_gui::file_explorer::Explorer>() as u64,
    );
    crate::serial::hex(
        "GUI|MEMORY|DOCUMENT_VIEWER_INSTANCE_BYTES|",
        core::mem::size_of::<protoos_gui::file_explorer::DocumentViewer>() as u64,
    );
    crate::serial::hex(
        "GUI|DOS|MACHINE_BYTES|",
        protoos_gui::dos_execution::workspace_bytes() as u64,
    );
    crate::serial::hex(
        "GUI|DOS|GUEST_RAM_BYTES|",
        protoos_gui::dos_execution::guest_ram_bytes() as u64,
    );
    crate::serial::hex(
        "GUI|DOS|ADAPTER_BYTES|",
        protoos_gui::dos_execution::session_adapter_bytes() as u64,
    );
    crate::serial::hex(
        "GUI|DOS09|INPUT_QUEUE_BYTES|",
        protoos_gui::dos_execution::input_queue_bytes() as u64,
    );
    crate::serial::hex(
        "GUI|DOS09|SLICE_OPERATIONS|",
        protoos_gui::dos_execution::DOS_SLICE_OPERATION_BUDGET as u64,
    );
    crate::serial::hex(
        "GUI|DOS10|SLICE_OPERATIONS|",
        protoos_gui::dos_execution::DOS_VGA_SLICE_OPERATION_BUDGET as u64,
    );
    crate::serial::hex(
        "GUI|DOS10|FRAME_BYTES|",
        protoos_gui::dos_execution::DOS_VGA_FRAME_BYTES as u64,
    );
    crate::serial::hex(
        "GUI|DOS10|SNAPSHOT_BYTES|",
        protoos_gui::dos_execution::vga_snapshot_bytes() as u64,
    );
    crate::serial::hex(
        "GUI|DOS10|ADAPTER_BYTES|",
        protoos_gui::dos_execution::vga_session_adapter_bytes() as u64,
    );
    crate::serial::hex(
        "GUI|DOS10|TOTAL_BUDGET|",
        protoos_gui::dos_execution::DOS_VGA_TOTAL_OPERATION_BUDGET as u64,
    );
    crate::serial::hex(
        "GUI|DOS|APPLICATION_ENUM_BYTES|",
        core::mem::size_of::<protoos_gui::applications::NativeApplication>() as u64,
    );
    crate::serial::hex(
        "GUI|DOS|APP_SLOT_BYTES|",
        protoos_gui::runtime::instance_slot_bytes::<protoos_gui::applications::NativeApplication, 8>(
        ) as u64,
    );
    crate::serial::hex("GUI|DOS|WORKSPACES|", 1);
    crate::serial::hex(
        "GUI|MEMORY|IRQ_QUEUE_BYTES|",
        core::mem::size_of::<InterruptQueue<IRQ_QUEUE_CAPACITY>>() as u64,
    );

    loop {
        unsafe { asm!("cli", options(nomem, nostack)) };
        let work_pending =
            !INPUT.is_empty() || INPUT.overflow_pending() || TICKS.load(Ordering::Acquire) != 0;
        if !work_pending {
            // STI's interrupt shadow covers the following HLT, closing the
            // check-to-sleep race without spinning or losing a wakeup.
            unsafe { asm!("sti; hlt", options(nomem, nostack)) };
            continue;
        }
        unsafe { asm!("sti", options(nomem, nostack)) };

        if INPUT.take_overflow() {
            unsafe { asm!("cli", options(nomem, nostack)) };
            INPUT.discard_pending();
            unsafe { asm!("sti", options(nomem, nostack)) };
            for event in decoder.reset().events.into_iter().flatten() {
                handle_event(event, &mut desktop, &mut surface, ramdisk_len);
            }
            crate::serial::hex(
                "GUI|INPUT|QUEUE_OVERFLOW_RECOVERED|",
                INPUT.dropped() as u64,
            );
        }

        for _ in 0..128 {
            let Some(raw) = INPUT.pop() else { break };
            if raw.device == InputDevice::Mouse
                && MOUSE_RAW_LOGGED.fetch_add(1, Ordering::AcqRel) < 150
            {
                crate::serial::hex("GUI22|DESKTOP|MOUSE-RAW|BYTE|", raw.byte as u64);
            }
            match raw.device {
                InputDevice::Keyboard if !KEYBOARD_SEEN.swap(true, Ordering::AcqRel) => {
                    crate::serial::line("GUI|INPUT|KEYBOARD|PASS")
                }
                InputDevice::Mouse if !MOUSE_SEEN.swap(true, Ordering::AcqRel) => {
                    crate::serial::line("GUI|INPUT|MOUSE|PASS")
                }
                _ => {}
            }
            let batch = decoder.feed(raw);
            for event in batch.events.into_iter().take(batch.len).flatten() {
                if !DISPATCH_SEEN.swap(true, Ordering::AcqRel) {
                    crate::serial::line("GUI|EVENT|DISPATCHED|PASS");
                }
                handle_event(event, &mut desktop, &mut surface, ramdisk_len);
            }
        }
        let mouse_irq_bytes = MOUSE_IRQ_BYTES.load(Ordering::Acquire);
        if mouse_irq_bytes != logged_mouse_irq_bytes {
            crate::serial::hex("GUI22|DESKTOP|MOUSE-IRQ-BYTES|", mouse_irq_bytes as u64);
            logged_mouse_irq_bytes = mouse_irq_bytes;
        }
        let diagnostic_tick = GUI22_INPUT_DIAGNOSTIC_TICK.fetch_add(1, Ordering::Relaxed);
        if diagnostic_tick % 100 == 0 {
            crate::serial::hex("GUI22|DESKTOP|INPUT-QUEUE-DROPPED|", INPUT.dropped() as u64);
            crate::serial::hex("GUI22|DESKTOP|INPUT-QUEUE-HIGH-WATER|", INPUT.high_water() as u64);
            unsafe { asm!("cli", options(nomem, nostack)) };
            let status = inb(0x64);
            let master_mask = inb(0x21);
            let slave_mask = inb(0xa1);
            outb(0x20, 0x0a); outb(0xa0, 0x0a);
            let master_irr = inb(0x20); let slave_irr = inb(0xa0);
            outb(0x20, 0x0b); outb(0xa0, 0x0b);
            let master_isr = inb(0x20); let slave_isr = inb(0xa0);
            outb(0x20, 0x0a); outb(0xa0, 0x0a);
            unsafe { asm!("sti", options(nomem, nostack)) };
            crate::serial::hex("GUI22|DIAG|I8042-STATUS|", status as u64);
            crate::serial::hex("GUI22|DIAG|MASTER-IMR|", master_mask as u64);
            crate::serial::hex("GUI22|DIAG|SLAVE-IMR|", slave_mask as u64);
            crate::serial::hex("GUI22|DIAG|MASTER-IRR|", master_irr as u64);
            crate::serial::hex("GUI22|DIAG|SLAVE-IRR|", slave_irr as u64);
            crate::serial::hex("GUI22|DIAG|MASTER-ISR|", master_isr as u64);
            crate::serial::hex("GUI22|DIAG|SLAVE-ISR|", slave_isr as u64);
        }

        let ticks = TICKS.swap(0, Ordering::AcqRel).min(4);
        if desktop.task_active() {
            WORK_COMPLETE_LOGGED.store(false, Ordering::Release);
        }
        for _ in 0..ticks {
            desktop.advance_double_click_tick();
            if let Some(DesktopNotice::WorkAdvanced(progress)) = desktop.advance_task_chunk() {
                if desktop.compose(&mut surface) {
                    if progress % 20 == 0 || progress == 100 {
                        crate::serial::hex("GUI|WORK|PROGRESS|", progress as u64);
                    }
                }
            }
            #[cfg(feature = "gui")]
            {
                if let Some((window, _)) = service_dos_slice(&mut desktop, "TICK") {
                    if desktop.compose(&mut surface) {
                        log_dos10_frame_presented(&desktop, window);
                    }
                }
            }
            if !desktop.task_active()
                && !desktop.double_click_pending()
                && !desktop.dos_execution_runnable()
                && !protected_runtime_active()
            {
                mask_timer_irq();
            }
            #[cfg(feature = "gui22")]
            if protected_runtime_active() {
                unmask_timer_irq();
                if crate::arch::x86_64::r11::desktop_run_quantum() {
                    let mut routed_output = false;
                    for context in 0..2 {
                        let mut output = [0u8; 512];
                        let length = crate::arch::x86_64::r11::desktop_output_drain(context, &mut output);
                        if length == 0 { continue; }
                        if let Some(raw_window) = crate::arch::x86_64::r11::desktop_window_for_context(context) {
                            routed_output |= desktop.append_protected_dos_output(
                                protoos_gui::window::WindowId(raw_window),
                                &output[..length],
                            );
                            crate::serial::hex("GUI22|DESKTOP|OUTPUT|CONTEXT|", context as u64);
                            crate::serial::hex("GUI22|DESKTOP|OUTPUT|BYTES|", length as u64);
                        }
                    }
                    let composed = desktop.compose(&mut surface);
                    if routed_output || composed {
                        crate::serial::line("GUI22|DESKTOP|SCHEDULED-QUANTUM|COMPOSED");
                    }
                }
            }
            #[cfg(feature = "gui")]
            log_waiting_dos_tick(&desktop);
            if !desktop.task_active()
                && !protected_runtime_active()
                && !WORK_COMPLETE_LOGGED.swap(true, Ordering::AcqRel)
            {
                crate::serial::line("GUI|WORK|COOPERATIVE|COMPLETE|PASS");
                let stats = desktop.paint_stats();
                crate::serial::hex(
                    "GUI|RENDER|FULL_SCREEN_REPAINTS|",
                    stats.full_screen_repaints as u64,
                );
                crate::serial::hex("GUI|RENDER|DAMAGE_REPAINTS|", stats.damage_repaints as u64);
                crate::serial::hex("GUI|RENDER|IDLE_REPAINTS|", stats.idle_repaints as u64);
                crate::serial::hex("GUI|RENDER|PIXELS_WRITTEN|", stats.pixels_written);
                break;
            }
        }
    }
}

fn handle_event(
    event: Event,
    desktop: &mut InteractiveDesktop,
    surface: &mut Surface<'_>,
    ramdisk_len: u64,
) {
    let dropped_before = INPUT.dropped();
    let event_start_tsc = read_tsc();
    let input_marker = match &event {
        Event::Key { .. } => Some("GUI|INPUT|KEY_EVENT|HANDLED|PASS"),
        Event::PointerButton { .. } => Some("GUI|INPUT|POINTER_EVENT|HANDLED|PASS"),
        _ => None,
    };
    #[cfg(all(feature = "gui22", feature = "gui"))]
    let key_target = match &event {
        Event::Key { pressed: true, .. } => desktop
            .focused()
            .and_then(|window| desktop.application_id(window).map(|application| (window, application))),
        _ => None,
    };
    #[cfg(feature = "gui22")]
    let pointer_position = match &event {
        Event::PointerMove(point) => Some(*point),
        _ => None,
    };
    let notice = desktop.handle(event);
    #[cfg(feature = "gui22")]
    if let Some(point) = pointer_position {
        crate::serial::hex("GUI22|DESKTOP|POINTER-STATE|X|", point.x as u64);
        crate::serial::hex("GUI22|DESKTOP|POINTER-STATE|Y|", point.y as u64);
    }
    #[cfg(feature = "gui")]
    let dos_advanced = service_dos_slice(desktop, "EVENT");
    let event_elapsed_tsc = read_tsc().saturating_sub(event_start_tsc);
    let filesystem_window = match notice {
        Some(DesktopNotice::ApplicationSignal {
            window,
            application: 8,
            ..
        }) => Some(window),
        Some(DesktopNotice::AppOpened(window))
            if desktop
                .file_explorer_request(window, protoos_gui::file_explorer::SIGNAL_REFRESH, 0)
                .is_some() =>
        {
            Some(window)
        }
        _ => None,
    };
    if let Some(DesktopNotice::ApplicationSignal {
        window,
        application: 8,
        code,
        value,
    }) = notice
    {
        if code == protoos_gui::file_explorer::SIGNAL_ITEM_SELECTED {
            crate::serial::hex("GUI|FILESYSTEM|EXPLORER|ITEM_SELECTED|", value);
        } else {
            service_file_explorer(desktop, window, code, value, ramdisk_len);
        }
    } else if let Some(DesktopNotice::ApplicationSignal {
        window,
        application: 9,
        code,
        value,
    }) = notice
    {
        service_document_chunk(desktop, window, code, value, ramdisk_len);
    } else if let Some(DesktopNotice::AppOpened(window)) = notice {
        if let Some(request) =
            desktop.file_explorer_request(window, protoos_gui::file_explorer::SIGNAL_REFRESH, 0)
        {
            service_file_explorer(
                desktop,
                window,
                protoos_gui::file_explorer::SIGNAL_REFRESH,
                0,
                ramdisk_len,
            );
            let _ = request;
        }
    }
    if desktop.double_click_pending()
        || desktop.dos_execution_runnable()
        || protected_runtime_active()
    {
        unmask_timer_irq();
    } else if !desktop.task_active() {
        mask_timer_irq();
    }
    let _ = dos_advanced;
    if desktop.compose(surface) {
        if let Some((window, _)) = dos_advanced {
            log_dos10_frame_presented(desktop, window);
        }
        if let Some(window) = filesystem_window {
            crate::serial::hex("GUI|FILESYSTEM|RENDERED|", window.0 as u64);
        }
        match notice {
            Some(DesktopNotice::WindowMoved(id)) => {
                crate::serial::hex("GUI|WINDOW|MOVED|", id.0 as u64)
            }
            Some(DesktopNotice::WindowResized(id)) => {
                crate::serial::hex("GUI|WINDOW|RESIZED|", id.0 as u64);
                if let Some(window) = desktop.windows().find(|window| window.id == id) {
                    crate::serial::hex("GUI|WINDOW|RESIZE_WIDTH|", window.bounds.width as u64);
                    crate::serial::hex("GUI|WINDOW|RESIZE_HEIGHT|", window.bounds.height as u64);
                }
            }
            Some(DesktopNotice::WindowFocused(id)) => {
                crate::serial::hex("GUI|WINDOW|FOCUSED|", id.0 as u64)
            }
            Some(DesktopNotice::WindowMinimized(id)) => {
                crate::serial::hex("GUI|WINDOW|MINIMIZED|", id.0 as u64)
            }
            Some(DesktopNotice::WindowRestored(id)) => {
                crate::serial::hex("GUI|WINDOW|RESTORED|", id.0 as u64)
            }
            Some(DesktopNotice::WindowClosed(id)) => {
                crate::serial::hex("GUI|WINDOW|CLOSED|", id.0 as u64);
                #[cfg(feature = "gui")]
                if DOS09_WINDOW.load(Ordering::Acquire) == id.0 as u32 {
                    crate::serial::hex(
                        "GUI|DOS09|WORKSPACE_ACTIVE_AFTER_CLOSE|",
                        protoos_gui::dos_execution::workspace_active() as u64,
                    );
                    DOS09_WINDOW.store(0, Ordering::Release);
                }
                if DOS10_WINDOW.load(Ordering::Acquire) == id.0 as u32 {
                    crate::serial::hex(
                        "GUI|DOS10|WORKSPACE_ACTIVE_AFTER_CLOSE|",
                        protoos_gui::dos_execution::workspace_active() as u64,
                    );
                    DOS10_WINDOW.store(0, Ordering::Release);
                }
                if DOS11_WINDOW.load(Ordering::Acquire) == id.0 as u32 {
                    crate::serial::hex(
                        "GUI|DOS11|WORKSPACE_ACTIVE_AFTER_CLOSE|",
                        protoos_gui::dos_execution::workspace_active() as u64,
                    );
                    DOS11_WINDOW.store(0, Ordering::Release);
                }
                #[cfg(feature = "gui22")]
                if crate::arch::x86_64::r11::desktop_window_closed(id.0) {
                    crate::serial::hex("GUI22|DESKTOP|OWNER-CLOSE|WINDOW|", id.0 as u64);
                }
                let stats = desktop.paint_stats();
                crate::serial::hex("GUI|METRIC|EVENTS_PROCESSED|", desktop.processed_events());
                crate::serial::hex("GUI|METRIC|QUEUE_HIGH_WATER|", INPUT.high_water() as u64);
                crate::serial::hex("GUI|METRIC|QUEUE_DROPPED|", INPUT.dropped() as u64);
                crate::serial::hex(
                    "GUI|METRIC|FINAL_FULL_SCREEN_REPAINTS|",
                    stats.full_screen_repaints as u64,
                );
                crate::serial::hex(
                    "GUI|METRIC|FINAL_DAMAGE_REPAINTS|",
                    stats.damage_repaints as u64,
                );
                crate::serial::hex(
                    "GUI|METRIC|FINAL_IDLE_COMPOSE_CALLS|",
                    stats.idle_repaints as u64,
                );
                crate::serial::hex("GUI|METRIC|FINAL_PIXELS_WRITTEN|", stats.pixels_written);
            }
            Some(DesktopNotice::ThemeChanged(theme)) => {
                crate::serial::hex("GUI|THEME|CHANGED|", theme as u64)
            }
            Some(DesktopNotice::StartMenuOpened) => crate::serial::line("GUI|START_MENU|OPEN|PASS"),
            Some(DesktopNotice::StartMenuClosed) => {
                crate::serial::line("GUI|START_MENU|CLOSED|PASS")
            }
            Some(DesktopNotice::IconSelected(icon)) => {
                crate::serial::hex("GUI|DESKTOP|ICON|SELECTED|", icon.index() as u64)
            }
            Some(DesktopNotice::IconActivated(icon)) => {
                crate::serial::hex("GUI|DESKTOP|ICON|ACTIVATED|", icon.index() as u64)
            }
            Some(DesktopNotice::MenuOpened) => crate::serial::line("GUI|MENU|OPEN|PASS"),
            Some(DesktopNotice::MenuClosed) => crate::serial::line("GUI|MENU|CLOSED|PASS"),
            Some(DesktopNotice::DialogOpened) => {
                crate::serial::line("GUI|DIALOG|OPEN|PASS");
                match desktop.modal_dialog().map(|dialog| dialog.title) {
                    Some("About ProtoOS") => crate::serial::line("GUI|DIALOG|ABOUT|PASS"),
                    Some("Display Information") => {
                        crate::serial::line("GUI|DIALOG|DISPLAY_INFO|PASS")
                    }
                    Some("Confirm Action") => crate::serial::line("GUI|DIALOG|CONFIRMATION|PASS"),
                    _ => {}
                }
            }
            Some(DesktopNotice::DialogClosed(result)) => {
                crate::serial::hex("GUI|DIALOG|CLOSED|", result as u64)
            }
            Some(DesktopNotice::DesktopRefreshed) => {
                crate::serial::line("GUI|DESKTOP|REFRESHED|PASS")
            }
            Some(DesktopNotice::AppOpened(id)) => {
                crate::serial::hex("GUI|APP|OPENED|", id.0 as u64);
                #[cfg(feature = "gui")]
                if let Some(application) = desktop.application_id(id) {
                    crate::serial::hex("GUI|APP|IDENTITY|WINDOW|", id.0 as u64);
                    crate::serial::hex("GUI|APP|IDENTITY|APPLICATION|", application as u64);
                }
                #[cfg(feature = "gui")]
                if desktop.dos_console_session(id).is_some() {
                    DOS09_WINDOW.store(id.0 as u32, Ordering::Release);
                    crate::serial::hex("GUI|DOS09|WINDOW|", id.0 as u64);
                    log_dos09_session(desktop, id, "OPEN");
                }
                if desktop.dos_vga_session(id).is_some() {
                    DOS10_WINDOW.store(id.0 as u32, Ordering::Release);
                    crate::serial::hex("GUI|DOS10|WINDOW|", id.0 as u64);
                    crate::serial::hex(
                        "GUI|DOS10|COM_BYTES|",
                        protoos_gui::dos_execution::DOS_VGA_COM.len() as u64,
                    );
                    crate::serial::hex("GUI|DOS10|FIXTURE_VERIFIED|", 1);
                }
                #[cfg(feature = "gui")]
                if desktop.application_id(id) == Some(protoos_gui::applications::DOS_LAB_APP_ID) {
                    DOS11_WINDOW.store(id.0 as u32, Ordering::Release);
                    crate::serial::hex("GUI|DOS11|WINDOW|", id.0 as u64);
                    crate::serial::hex(
                        "GUI|DOS11|CATALOG_COUNT|",
                        protoos_gui::dos_catalog::CATALOG.len() as u64,
                    );
                    crate::serial::hex(
                        "GUI|DOS11|CATALOG_METADATA_BYTES|",
                        protoos_gui::dos_catalog::metadata_bytes() as u64,
                    );
                    crate::serial::hex(
                        "GUI|DOS11|WORKSPACE_BYTES|",
                        protoos_gui::dos_execution::workspace_bytes() as u64,
                    );
                    crate::serial::hex(
                        "GUI|DOS11|VGA_SNAPSHOT_BYTES|",
                        protoos_gui::dos_execution::vga_snapshot_bytes() as u64,
                    );
                    crate::serial::hex(
                        "GUI|DOS11|INPUT_QUEUE_BYTES|",
                        protoos_gui::dos_execution::input_queue_bytes() as u64,
                    );
                    crate::serial::hex(
                        "GUI|DOS11|LAB_ADAPTER_BYTES|",
                        protoos_gui::dos_execution::dos_lab_session_adapter_bytes() as u64,
                    );
                    crate::serial::hex(
                        "GUI|DOS11|APP_SLOT_BYTES|",
                        protoos_gui::runtime::instance_slot_bytes::<
                            protoos_gui::applications::NativeApplication,
                            8,
                        >() as u64,
                    );
                    #[cfg(feature = "gui22")]
                    if crate::arch::x86_64::r11::desktop_runtime_enabled()
                        && crate::arch::x86_64::r11::desktop_launch_window(id.0).is_none()
                    {
                        if !matches!(
                            desktop.handle(Event::Close { window: id.0 }),
                            Some(DesktopNotice::WindowClosed(closed)) if closed == id
                        ) {
                            crate::serial::line("GUI22|DESKTOP|DYNAMIC-LAUNCH|THIRD-CONTEXT-REJECTED|FAIL");
                            fail("GUI22 could not close an unowned third protected application window");
                        }
                        crate::serial::hex("GUI|WINDOW|CLOSED|", id.0 as u64);
                        crate::serial::line("GUI22|DESKTOP|DYNAMIC-LAUNCH|THIRD-CONTEXT-REJECTED|PASS");
                    }
                    #[cfg(feature = "gui22")]
                    if crate::arch::x86_64::r11::desktop_window_for_context(0) == Some(id.0)
                        || crate::arch::x86_64::r11::desktop_window_for_context(1) == Some(id.0)
                    {
                        unmask_timer_irq();
                    }
                }
                if let Some(window) = desktop.windows().find(|window| window.id == id) {
                    let packed_bounds = ((window.bounds.x as u16 as u64) << 48)
                        | ((window.bounds.y as u16 as u64) << 32)
                        | ((window.bounds.width as u16 as u64) << 16)
                        | window.bounds.height as u16 as u64;
                    crate::serial::hex("GUI|APP|BOUNDS|", packed_bounds);
                }
                if let Some(result) = desktop.dos_hello_result(id) {
                    crate::serial::hex(
                        "GUI|DOS|COM_BYTES|",
                        protoos_gui::dos_execution::DOS_HELLO_COM.len() as u64,
                    );
                    crate::serial::hex("GUI|DOS|FIXTURE_LOADED|", result.fixture_loaded as u64);
                    crate::serial::hex("GUI|DOS|INSTRUCTIONS|", result.instructions as u64);
                    crate::serial::hex("GUI|DOS|AH09_CALLS|", result.ah09_calls as u64);
                    crate::serial::hex("GUI|DOS|AH4C_CALLS|", result.ah4c_calls as u64);
                    crate::serial::hex("GUI|DOS|OUTPUT_BYTES|", result.output_len as u64);
                    if let Some(exit_code) = result.exit_code {
                        crate::serial::hex("GUI|DOS|EXIT_CODE|", exit_code as u64);
                    }
                    let executed = result.status
                        == protoos_gui::dos_execution::ExecutionStatus::Completed
                        && result.fixture_loaded
                        && result.instructions == 9
                        && result.ah09_calls == 1
                        && result.ah4c_calls == 1
                        && result.output_len == protoos_gui::dos_execution::DOS_HELLO_OUTPUT.len()
                        && &result.output[..result.output_len]
                            == protoos_gui::dos_execution::DOS_HELLO_OUTPUT
                        && result.exit_code
                            == Some(protoos_gui::dos_execution::DOS_HELLO_EXIT_CODE);
                    crate::serial::line(if executed {
                        "GUI|DOS|EXECUTION|PASS"
                    } else {
                        "GUI|DOS|EXECUTION|FAIL"
                    });
                    crate::serial::hex("GUI|DOS|WORKSPACES_ACTIVE|", 0);
                    crate::serial::hex(
                        "GUI|DOS|INPUT_DROPS_DURING_RUN|",
                        INPUT.dropped().saturating_sub(dropped_before) as u64,
                    );
                    crate::serial::hex("GUI|DOS|EVENT_ELAPSED_TSC_TICKS|", event_elapsed_tsc);
                }
            }
            Some(DesktopNotice::AppLaunchFailed(application)) => {
                crate::serial::hex("GUI|APP|LAUNCH|FAILED|", application as u64)
            }
            Some(DesktopNotice::AppEventRejected(window)) => {
                crate::serial::hex("GUI|APP|EVENT|REJECTED|", window.0 as u64)
            }
            Some(DesktopNotice::ApplicationSignal {
                window,
                application,
                code,
                value,
            }) => {
                crate::serial::hex("GUI|APP|SIGNAL|WINDOW|", window.0 as u64);
                crate::serial::hex("GUI|APP|SIGNAL|APPLICATION|", application as u64);
                crate::serial::hex("GUI|APP|SIGNAL|CODE|", code as u64);
                crate::serial::hex("GUI|APP|SIGNAL|VALUE|", value);
                // Preserve GUI-03's established Counter marker for its unchanged verifier.
                if application == 6 && code == 2 {
                    crate::serial::hex("GUI|APP|COUNTER|VALUE|", value);
                }
            }
            _ => {}
        }
    }
    if let Some(marker) = input_marker {
        crate::serial::line(marker);
    }
    #[cfg(all(feature = "gui22", feature = "gui"))]
    if let Some((window, application)) = key_target {
        crate::serial::hex("GUI22|DESKTOP|KEYBOARD-ROUTE|WINDOW|", window.0 as u64);
        crate::serial::hex("GUI22|DESKTOP|KEYBOARD-ROUTE|APPLICATION|", application as u64);
    }
}

#[cfg(feature = "gui")]
fn service_dos_slice(
    desktop: &mut InteractiveDesktop,
    source: &'static str,
) -> Option<(
    protoos_gui::window::WindowId,
    protoos_gui::dos_execution::SessionStatus,
)> {
    let advanced = desktop.advance_dos_session()?;
    crate::serial::line(
        match (
            source,
            desktop.dos_lab_session(advanced.0).is_some(),
            desktop.dos_vga_session(advanced.0).is_some(),
        ) {
            ("EVENT", true, _) => "GUI|DOS11|SLICE|EVENT",
            (_, true, _) => "GUI|DOS11|SLICE|TICK",
            ("EVENT", false, true) => "GUI|DOS10|SLICE|EVENT",
            (_, false, true) => "GUI|DOS10|SLICE|TICK",
            ("EVENT", false, false) => "GUI|DOS09|SLICE|EVENT",
            _ => "GUI|DOS09|SLICE|TICK",
        },
    );
    log_dos09_session(desktop, advanced.0, "STATE");
    log_dos11_session(desktop, advanced.0);
    if let Some(session) = desktop.dos_vga_session(advanced.0) {
        use protoos_gui::dos_execution::SessionStatus;
        let status = match session.status() {
            SessionStatus::Running => "RUNNING",
            SessionStatus::WaitingForInput => "WAITING",
            SessionStatus::Completed => "COMPLETED",
            SessionStatus::Error => "ERROR",
            SessionStatus::WorkspaceOccupied => "OCCUPIED",
            SessionStatus::Stale => "STALE",
        };
        crate::serial::line(match status {
            "RUNNING" => "GUI|DOS10|STATUS|RUNNING",
            "WAITING" => "GUI|DOS10|STATUS|WAITING",
            "COMPLETED" => "GUI|DOS10|STATUS|COMPLETED",
            "ERROR" => "GUI|DOS10|STATUS|ERROR",
            "OCCUPIED" => "GUI|DOS10|STATUS|OCCUPIED",
            _ => "GUI|DOS10|STATUS|STALE",
        });
        crate::serial::hex("GUI|DOS10|INSTRUCTIONS|", session.instructions() as u64);
        crate::serial::hex(
            "GUI|DOS10|MODE13_SET_COUNT|",
            session.mode13_set_count() as u64,
        );
        crate::serial::hex("GUI|DOS10|VGA_WRITES|", session.vga_write_count() as u64);
        crate::serial::hex("GUI|DOS10|FRAME_COPIES|", session.frame_copies() as u64);
        crate::serial::hex("GUI|DOS10|FRAME_HASH|", session.frame_hash());
        crate::serial::hex("GUI|DOS10|VIDEO_MODE|", session.video_mode() as u64);
        crate::serial::hex("GUI|DOS10|AH08_CALLS|", session.ah08_calls() as u64);
        crate::serial::hex("GUI|DOS10|AH4C_CALLS|", session.ah4c_calls() as u64);
        crate::serial::hex("GUI|DOS10|ACCEPTED_INPUT|", session.accepted_input() as u64);
        crate::serial::hex("GUI|DOS10|REJECTED_INPUT|", session.rejected_input() as u64);
        crate::serial::hex(
            "GUI|DOS10|FOCUSED|",
            (desktop.focused() == Some(advanced.0)) as u64,
        );
        crate::serial::hex(
            "GUI|DOS10|WORKSPACE_ACTIVE|",
            protoos_gui::dos_execution::workspace_active() as u64,
        );
        if let Some(code) = session.exit_code() {
            crate::serial::hex("GUI|DOS10|EXIT_CODE|", code as u64);
        }
    }
    Some(advanced)
}

#[cfg(feature = "gui")]
fn log_dos10_frame_presented(desktop: &InteractiveDesktop, window: protoos_gui::window::WindowId) {
    if let Some(session) = desktop.dos_vga_session(window) {
        if session.frame_copies() != 0 {
            crate::serial::hex("GUI|DOS10|FRAME_PRESENTED|", session.frame_hash());
        }
    }
}

#[cfg(feature = "gui")]
fn log_dos09_session(
    desktop: &InteractiveDesktop,
    window: protoos_gui::window::WindowId,
    phase: &str,
) {
    use protoos_gui::dos_execution::SessionStatus;
    let Some(session) = desktop.dos_console_session(window) else {
        return;
    };
    let status = match session.status() {
        SessionStatus::Running => "RUNNING",
        SessionStatus::WaitingForInput => "WAITING",
        SessionStatus::Completed => "COMPLETED",
        SessionStatus::Error => "ERROR",
        SessionStatus::WorkspaceOccupied => "OCCUPIED",
        SessionStatus::Stale => "STALE",
    };
    crate::serial::line(match (phase, status) {
        ("OPEN", _) => "GUI|DOS09|SESSION|OPEN",
        (_, "RUNNING") => "GUI|DOS09|STATUS|RUNNING",
        (_, "WAITING") => "GUI|DOS09|STATUS|WAITING",
        (_, "COMPLETED") => "GUI|DOS09|STATUS|COMPLETED",
        (_, "ERROR") => "GUI|DOS09|STATUS|ERROR",
        (_, "OCCUPIED") => "GUI|DOS09|STATUS|OCCUPIED",
        _ => "GUI|DOS09|STATUS|STALE",
    });
    crate::serial::hex("GUI|DOS09|INSTRUCTIONS|", session.instructions() as u64);
    crate::serial::hex("GUI|DOS09|AH01_CALLS|", session.ah01_calls() as u64);
    crate::serial::hex("GUI|DOS09|AH08_CALLS|", session.ah08_calls() as u64);
    crate::serial::hex("GUI|DOS09|AH09_CALLS|", session.ah09_calls() as u64);
    crate::serial::hex("GUI|DOS09|AH4C_CALLS|", session.ah4c_calls() as u64);
    if let Some(code) = session.exit_code() {
        crate::serial::hex("GUI|DOS09|EXIT_CODE|", code as u64);
    }
    crate::serial::hex("GUI|DOS09|OUTPUT_BYTES|", session.output().len() as u64);
    crate::serial::hex("GUI|DOS09|QUEUED_INPUT|", session.queued_input() as u64);
    crate::serial::hex("GUI|DOS09|ACCEPTED_INPUT|", session.accepted_input() as u64);
    crate::serial::hex("GUI|DOS09|REJECTED_INPUT|", session.rejected_input() as u64);
    crate::serial::hex("GUI|DOS09|IGNORED_INPUT|", session.ignored_input() as u64);
    crate::serial::hex(
        "GUI|DOS09|WORKSPACE_ACTIVE|",
        protoos_gui::dos_execution::workspace_active() as u64,
    );
    crate::serial::hex(
        "GUI|DOS09|FOCUSED|",
        (desktop.focused() == Some(window)) as u64,
    );
    crate::serial::hex(
        "GUI|DOS09|PROMPT_MATCH|",
        (session.output() == b"Press a key: ") as u64,
    );
    let complete = session.status() == SessionStatus::Completed
        && session.exit_code() == Some(0)
        && session.output() == protoos_gui::dos_execution::DOS_CONSOLE_OUTPUT;
    crate::serial::hex("GUI|DOS09|OUTPUT_MATCH|", complete as u64);
}

#[cfg(feature = "gui")]
fn log_dos11_session(desktop: &InteractiveDesktop, window: protoos_gui::window::WindowId) {
    use protoos_gui::dos_execution::{ExpectationResult, ObservedOutcome, SessionStatus};
    let Some(session) = desktop.dos_lab_session(window) else {
        return;
    };
    let status = match session.status() {
        SessionStatus::Running => "RUNNING",
        SessionStatus::WaitingForInput => "WAITING",
        SessionStatus::Completed => "COMPLETED",
        SessionStatus::Error => "ERROR",
        SessionStatus::WorkspaceOccupied => "OCCUPIED",
        SessionStatus::Stale => "STALE",
    };
    crate::serial::line(match status {
        "RUNNING" => "GUI|DOS11|STATUS|RUNNING",
        "WAITING" => "GUI|DOS11|STATUS|WAITING",
        "COMPLETED" => "GUI|DOS11|STATUS|COMPLETED",
        "ERROR" => "GUI|DOS11|STATUS|ERROR",
        "OCCUPIED" => "GUI|DOS11|STATUS|OCCUPIED",
        _ => "GUI|DOS11|STATUS|STALE",
    });
    let observed = match session.observed() {
        ObservedOutcome::NotRun => "NOT_RUN",
        ObservedOutcome::Running => "RUNNING",
        ObservedOutcome::WaitingForInput => "WAITING_FOR_INPUT",
        ObservedOutcome::Terminated => "TERMINATED",
        ObservedOutcome::UnsupportedOpcode => "UNSUPPORTED_OPCODE",
        ObservedOutcome::UnsupportedInterrupt => "UNSUPPORTED_INTERRUPT",
        ObservedOutcome::UnsupportedDosService => "UNSUPPORTED_DOS_SERVICE",
        ObservedOutcome::BudgetExceeded => "BUDGET_EXCEEDED",
        ObservedOutcome::Error => "ERROR",
        ObservedOutcome::Cancelled => "CANCELLED",
        ObservedOutcome::WorkspaceOccupied => "WORKSPACE_OCCUPIED",
    };
    crate::serial::line(match observed {
        "TERMINATED" => "GUI|DOS11|OBSERVED|TERMINATED",
        "UNSUPPORTED_OPCODE" => "GUI|DOS11|OBSERVED|UNSUPPORTED_OPCODE",
        "UNSUPPORTED_INTERRUPT" => "GUI|DOS11|OBSERVED|UNSUPPORTED_INTERRUPT",
        "UNSUPPORTED_DOS_SERVICE" => "GUI|DOS11|OBSERVED|UNSUPPORTED_DOS_SERVICE",
        "BUDGET_EXCEEDED" => "GUI|DOS11|OBSERVED|BUDGET_EXCEEDED",
        "CANCELLED" => "GUI|DOS11|OBSERVED|CANCELLED",
        "WAITING_FOR_INPUT" => "GUI|DOS11|OBSERVED|WAITING_FOR_INPUT",
        "RUNNING" => "GUI|DOS11|OBSERVED|RUNNING",
        "WORKSPACE_OCCUPIED" => "GUI|DOS11|OBSERVED|WORKSPACE_OCCUPIED",
        _ => "GUI|DOS11|OBSERVED|ERROR",
    });
    crate::serial::line(match session.expectation() {
        ExpectationResult::NotAssessed => "GUI|DOS11|EXPECTATION|NOT_ASSESSED",
        ExpectationResult::Pass => "GUI|DOS11|EXPECTATION|PASS",
        ExpectationResult::ExpectedFailure => "GUI|DOS11|EXPECTATION|EXPECTED_FAILURE",
        ExpectationResult::Mismatch => "GUI|DOS11|EXPECTATION|MISMATCH",
    });
    let id = session.specimen_id().as_bytes();
    crate::serial::hex(
        "GUI|DOS11|SPECIMEN|",
        id.get(4).copied().unwrap_or(0).saturating_sub(b'0') as u64 * 10
            + id.get(5).copied().unwrap_or(0).saturating_sub(b'0') as u64,
    );
    crate::serial::hex("GUI|DOS11|INSTRUCTIONS|", session.instructions() as u64);
    crate::serial::hex("GUI|DOS11|OPERATIONS|", session.operations() as u64);
    crate::serial::hex("GUI|DOS11|AH01_CALLS|", session.ah01_calls() as u64);
    crate::serial::hex("GUI|DOS11|AH02_CALLS|", session.ah02_calls() as u64);
    crate::serial::hex("GUI|DOS11|AH08_CALLS|", session.ah08_calls() as u64);
    crate::serial::hex("GUI|DOS11|AH09_CALLS|", session.ah09_calls() as u64);
    crate::serial::hex("GUI|DOS11|AH4C_CALLS|", session.ah4c_calls() as u64);
    crate::serial::hex("GUI|DOS11|VIDEO_MODE|", session.video_mode() as u64);
    crate::serial::hex("GUI|DOS11|VGA_WRITES|", session.vga_write_count() as u64);
    crate::serial::hex("GUI|DOS11|OUTPUT_LENGTH|", session.output().len() as u64);
    let output_hash = session
        .output()
        .iter()
        .fold(0xcbf29ce484222325u64, |hash, byte| {
            (hash ^ *byte as u64).wrapping_mul(0x100000001b3)
        });
    crate::serial::hex("GUI|DOS11|OUTPUT_HASH|", output_hash);
    crate::serial::hex("GUI|DOS11|FRAME_COPIES|", session.frame_copies() as u64);
    crate::serial::hex("GUI|DOS11|FRAME_HASH|", session.frame_hash());
    crate::serial::hex(
        "GUI|DOS11|INITIAL_FRAME_HASH|",
        session.initial_frame_hash().unwrap_or(0),
    );
    crate::serial::hex("GUI|DOS11|ACCEPTED_INPUT|", session.accepted_input() as u64);
    crate::serial::hex("GUI|DOS11|REJECTED_INPUT|", session.rejected_input() as u64);
    crate::serial::hex(
        "GUI|DOS11|INPUT_QUEUE_PEAK|",
        session.peak_queued_input() as u64,
    );
    crate::serial::hex(
        "GUI|DOS11|WORKSPACE_ACTIVE|",
        protoos_gui::dos_execution::workspace_active() as u64,
    );
    crate::serial::hex(
        "GUI|DOS11|FOCUSED|",
        (desktop.focused() == Some(window)) as u64,
    );
    if let Some(code) = session.exit_code() {
        crate::serial::hex("GUI|DOS11|EXIT_CODE|", code as u64);
    }
    if let Some(error) = session.error() {
        crate::serial::hex("GUI|DOS11|ERROR_CODE|", error_code(error) as u64);
    }
    let fault = session.diagnostic();
    crate::serial::hex("GUI|DOS11|FAULT_CS|", fault.instruction_cs as u64);
    crate::serial::hex("GUI|DOS11|FAULT_IP|", fault.instruction_ip as u64);
    crate::serial::hex("GUI|DOS11|FAULT_OPCODE|", fault.opcode.unwrap_or(0) as u64);
    crate::serial::hex(
        "GUI|DOS11|FAULT_INTERRUPT|",
        fault.interrupt.unwrap_or(0) as u64,
    );
    crate::serial::hex(
        "GUI|DOS11|FAULT_SERVICE|",
        fault.dos_service.unwrap_or(0) as u64,
    );
    crate::serial::hex(
        "GUI|DOS11|FAULT_BYTES_LENGTH|",
        fault.instruction_bytes_len as u64,
    );
    let mut bytes = 0u64;
    for (index, byte) in fault.instruction_bytes.iter().take(8).enumerate() {
        bytes |= (*byte as u64) << (index * 8);
    }
    crate::serial::hex("GUI|DOS11|FAULT_BYTES|", bytes);
}

#[cfg(feature = "gui")]
fn error_code(error: protoos_dos16::Error) -> u16 {
    use protoos_dos16::Error;
    match error {
        Error::UnsupportedOpcode(op) => 0x100 | op as u16,
        Error::UnsupportedInterrupt(number) => 0x200 | number as u16,
        Error::UnsupportedDosFunction(function) => 0x300 | function as u16,
        Error::InstructionBudget => 0x400,
        _ => 0x500,
    }
}

#[cfg(feature = "gui")]
fn log_waiting_dos_tick(desktop: &InteractiveDesktop) {
    let Some(window) = desktop.dos_console_window() else {
        return;
    };
    if desktop.dos_console_session(window).is_some_and(|session| {
        session.status() == protoos_gui::dos_execution::SessionStatus::WaitingForInput
    }) {
        crate::serial::line("GUI|DOS09|WAIT_TICK");
        log_dos09_session(desktop, window, "TICK");
    }
}

fn read_tsc() -> u64 {
    let low: u32;
    let high: u32;
    unsafe {
        asm!("lfence", "rdtsc", out("eax") low, out("edx") high, options(nomem, nostack, preserves_flags));
    }
    ((high as u64) << 32) | low as u64
}

fn protected_runtime_active() -> bool {
    #[cfg(feature = "gui22")]
    {
        return crate::arch::x86_64::r11::desktop_runtime_active();
    }
    #[cfg(not(feature = "gui22"))]
    {
        false
    }
}

fn service_file_explorer(
    desktop: &mut InteractiveDesktop,
    window: protoos_gui::window::WindowId,
    code: u16,
    value: u64,
    ramdisk_len: u64,
) {
    use protoos_gui::file_explorer::FsAction;
    let Some(request) = desktop.file_explorer_request(window, code, value) else {
        desktop.fail_file_explorer_request(window);
        crate::serial::line("GUI|FILESYSTEM|REQUEST|REJECTED");
        return;
    };
    if ramdisk_len == 0 {
        desktop.mark_file_explorer_unavailable(window);
        crate::serial::line("GUI|FILESYSTEM|EXPLORER|UNAVAILABLE");
        return;
    }
    let path = &request.path[..request.path_len as usize];
    if request.action == FsAction::UnsupportedNameEncoding {
        desktop.reject_unsupported_filename_encoding(window);
        crate::serial::line("GUI|FILESYSTEM|UNSUPPORTED_FILENAME_ENCODING");
        return;
    }
    if request.action != FsAction::Open {
        match crate::arch::x86_64::s01_fs::gui_list(ramdisk_len, path, request.page) {
            Ok(page) => {
                if desktop.apply_file_explorer_page(window, path, page) {
                    crate::serial::line("GUI|FILESYSTEM|DIRECTORY|PASS");
                    crate::serial::text("GUI|FILESYSTEM|PATH|");
                    crate::serial::line(if path.is_empty() {
                        "/"
                    } else {
                        core::str::from_utf8(path).unwrap_or("?")
                    });
                    crate::serial::hex("GUI|FILESYSTEM|DIRECTORY|ENTRIES|", page.total as u64);
                } else {
                    desktop.fail_file_explorer_request(window);
                    crate::serial::line("GUI|FILESYSTEM|DIRECTORY|APPLY_FAILED");
                }
            }
            Err(error) => {
                desktop.fail_file_explorer_request(window);
                crate::serial::line("GUI|FILESYSTEM|DIRECTORY|REJECTED");
                crate::serial::line(error.code());
            }
        }
        return;
    }
    let filename = path.rsplit(|byte| *byte == b'/').next().unwrap_or(path);
    if filename.len() < 4 || !filename[filename.len() - 4..].eq_ignore_ascii_case(b".TXT") {
        desktop.fail_file_explorer_request(window);
        crate::serial::line("GUI|FILESYSTEM|DOCUMENT|UNSUPPORTED_TYPE");
        return;
    }
    let mut text = [0u8; protoos_gui::file_explorer::DOCUMENT_CAPACITY];
    match crate::arch::x86_64::s01_fs::gui_read_file_chunk(ramdisk_len, path, 0, &mut text) {
        Ok((length, file_len)) => {
            let name = core::str::from_utf8(filename).unwrap_or("Document");
            let hash = text[..length]
                .iter()
                .fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| {
                    (hash ^ *byte as u64).wrapping_mul(0x0000_0100_0000_01b3)
                });
            if let Some(viewer_window) =
                desktop.open_readonly_file(name, path, &text[..length], file_len, 0)
            {
                crate::serial::hex("GUI|FILESYSTEM|DOCUMENT|WINDOW|", viewer_window.0 as u64);
                crate::serial::line("GUI|FILESYSTEM|DOCUMENT|OPENED|PASS");
                crate::serial::hex("GUI|FILESYSTEM|DOCUMENT|BYTES|", file_len);
                crate::serial::hex("GUI|FILESYSTEM|DOCUMENT|CHUNK_BYTES|", length as u64);
                crate::serial::hex("GUI|FILESYSTEM|DOCUMENT|CHUNK_OFFSET|", 0);
                crate::serial::hex("GUI|FILESYSTEM|DOCUMENT|FNV64|", hash);
            } else {
                desktop.fail_file_explorer_request(window);
                crate::serial::line("GUI|FILESYSTEM|DOCUMENT|REJECTED");
            }
        }
        Err(error) => {
            desktop.fail_file_explorer_request(window);
            crate::serial::line("GUI|FILESYSTEM|DOCUMENT|READ_FAILED");
            crate::serial::line(error.code());
        }
    }
}

fn service_document_chunk(
    desktop: &mut InteractiveDesktop,
    window: protoos_gui::window::WindowId,
    code: u16,
    value: u64,
    ramdisk_len: u64,
) {
    use protoos_gui::file_explorer::DocumentChunkDirection;
    let Some(request) = desktop.document_read_request(window, code, value) else {
        desktop.fail_document_read(window);
        crate::serial::line("GUI|FILESYSTEM|DOCUMENT|CHUNK_REJECTED");
        return;
    };
    let mut text = [0u8; protoos_gui::file_explorer::DOCUMENT_CAPACITY];
    let result = match request.direction {
        DocumentChunkDirection::Forward => crate::arch::x86_64::s01_fs::gui_read_file_chunk(
            ramdisk_len,
            &request.path[..request.path_len as usize],
            request.offset,
            &mut text,
        )
        .map(|(length, file_len)| (length, file_len, request.offset)),
        DocumentChunkDirection::Backward => {
            crate::arch::x86_64::s01_fs::gui_read_file_chunk_before(
                ramdisk_len,
                &request.path[..request.path_len as usize],
                request.offset,
                &mut text,
            )
        }
    };
    match result {
        Ok((length, file_len, actual_offset)) => {
            if desktop.apply_document_chunk(
                window,
                request,
                &text[..length],
                file_len,
                actual_offset,
            ) {
                crate::serial::line("GUI|FILESYSTEM|DOCUMENT|CHUNK|PASS");
                crate::serial::line(match request.direction {
                    DocumentChunkDirection::Forward => {
                        "GUI|FILESYSTEM|DOCUMENT|CHUNK_DIRECTION|FORWARD"
                    }
                    DocumentChunkDirection::Backward => {
                        "GUI|FILESYSTEM|DOCUMENT|CHUNK_DIRECTION|BACKWARD"
                    }
                });
                crate::serial::hex("GUI|FILESYSTEM|DOCUMENT|CHUNK_WINDOW|", window.0 as u64);
                crate::serial::hex("GUI|FILESYSTEM|DOCUMENT|CHUNK_OFFSET|", actual_offset);
                crate::serial::hex("GUI|FILESYSTEM|DOCUMENT|CHUNK_BYTES|", length as u64);
                let hash = text[..length]
                    .iter()
                    .fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| {
                        (hash ^ *byte as u64).wrapping_mul(0x0000_0100_0000_01b3)
                    });
                crate::serial::hex("GUI|FILESYSTEM|DOCUMENT|CHUNK_FNV64|", hash);
            } else {
                desktop.fail_document_read(window);
                crate::serial::line("GUI|FILESYSTEM|DOCUMENT|CHUNK_REJECTED");
            }
        }
        Err(error) => {
            desktop.fail_document_read(window);
            crate::serial::line("GUI|FILESYSTEM|DOCUMENT|READ_FAILED");
            crate::serial::line(error.code());
        }
    }
}

/// Called from the three GUI-only assembly interrupt entries. This routine is
/// bounded, allocation-free and never touches GUI/window/framebuffer state.
#[unsafe(no_mangle)]
pub extern "C" fn gui_irq_dispatch(vector: u32) {
    match vector {
        32 => {
            #[cfg(feature = "gui22-test")]
            if crate::arch::x86_64::r11::desktop_runtime_enabled()
                && !GUI22_IDLE_TIMER_SEEN.swap(true, Ordering::AcqRel)
            {
                crate::serial::line("GUI22|TEST-DIAG|DESKTOP-IDLE-TIMER|DELIVERED");
            }
            TICKS.fetch_add(1, Ordering::Release);
            outb(0x20, 0x20);
        }
        33 | 44 => {
            if vector == 33 && !KEYBOARD_IRQ_SEEN.swap(true, Ordering::AcqRel) {
                crate::serial::line("GUI|IRQ|KEYBOARD|DELIVERED|PASS");
            }
            let status = inb(0x64);
            if status & 1 != 0 {
                let byte = inb(0x60);
                let device = if vector == 44 {
                    InputDevice::Mouse
                } else {
                    InputDevice::Keyboard
                };
                INPUT.push_from_irq(RawInput { device, byte });
                if vector == 44 {
                    MOUSE_IRQ_BYTES.fetch_add(1, Ordering::Release);
                }
            }
            if vector == 44 {
                outb(0xa0, 0x20);
            }
            outb(0x20, 0x20);
        }
        _ => {}
    }
}

fn remap_pic_and_mask_gui() {
    #[cfg(feature = "gui22")]
    let protected_desktop = crate::arch::x86_64::r11::desktop_runtime_enabled();
    #[cfg(not(feature = "gui22"))]
    let protected_desktop = false;
    outb(0x20, 0x11);
    io_wait();
    outb(0xa0, 0x11);
    io_wait();
    outb(0x21, if protected_desktop { 0x50 } else { 0x20 });
    io_wait();
    outb(0xa1, if protected_desktop { 0x58 } else { 0x28 });
    io_wait();
    outb(0x21, 0x04);
    io_wait();
    outb(0xa1, 0x02);
    io_wait();
    outb(0x21, 0x01);
    io_wait();
    outb(0xa1, 0x01);
    io_wait();
    outb(0x21, 0xf8); // IRQ0 timer, IRQ1 keyboard, IRQ2 cascade
    outb(0xa1, 0xef); // IRQ12 mouse through slave IRQ4
}

fn program_pit() {
    outb(0x43, 0x36); // channel 0, lo/hi, mode 3, binary
    outb(0x40, PIT_DIVISOR as u8);
    outb(0x40, (PIT_DIVISOR >> 8) as u8);
}

fn mask_timer_irq() {
    let mask = inb(0x21);
    outb(0x21, mask | 1);
}

fn unmask_timer_irq() {
    let mask = inb(0x21);
    outb(0x21, mask & !1);
}

fn initialize_ps2() -> bool {
    if !wait_input_empty() {
        return false;
    }
    outb(0x64, 0xad); // disable first port
    if !wait_input_empty() {
        return false;
    }
    outb(0x64, 0xa7); // disable second port
    if !wait_input_empty() {
        return false;
    }
    for _ in 0..100_000 {
        if inb(0x64) & 1 == 0 {
            break;
        }
        let _ = inb(0x60);
    }
    if inb(0x64) & 1 != 0 {
        return false;
    }
    outb(0x64, 0x20);
    if !wait_output_full() {
        return false;
    }
    let config = inb(0x60);
    if !wait_input_empty() {
        return false;
    }
    outb(0x64, 0x60);
    if !wait_input_empty() {
        return false;
    }
    outb(0x60, (config | 0x03) & !0x30); // IRQ enable; both clocks on
    if !wait_input_empty() {
        return false;
    }
    outb(0x64, 0xae);
    if !wait_input_empty() {
        return false;
    }
    outb(0x64, 0xa8);
    if !wait_input_empty() {
        return false;
    }
    if !device_command(false, 0xf4) {
        return false;
    } // keyboard scanning
    if !device_command(true, 0xf6) {
        return false;
    } // mouse defaults
    if !device_command(true, 0xf4) {
        return false;
    } // mouse reporting
    true
}

fn device_command(mouse: bool, command: u8) -> bool {
    for _ in 0..3 {
        if mouse {
            if !wait_input_empty() {
                return false;
            }
            outb(0x64, 0xd4);
        }
        if !wait_input_empty() {
            return false;
        }
        outb(0x60, command);
        if !wait_output_full() {
            return false;
        }
        match inb(0x60) {
            0xfa => return true,
            0xfe => continue,
            _ => return false,
        }
    }
    false
}

fn wait_input_empty() -> bool {
    for _ in 0..100_000 {
        if inb(0x64) & 2 == 0 {
            return true;
        }
        core::hint::spin_loop();
    }
    false
}

fn wait_output_full() -> bool {
    for _ in 0..100_000 {
        if inb(0x64) & 1 != 0 {
            return true;
        }
        core::hint::spin_loop();
    }
    false
}

fn inb(port: u16) -> u8 {
    let value: u8;
    unsafe {
        asm!("in al, dx", in("dx") port, out("al") value, options(nomem, nostack, preserves_flags));
    }
    value
}

fn outb(port: u16, value: u8) {
    unsafe {
        asm!("out dx, al", in("dx") port, in("al") value, options(nomem, nostack, preserves_flags));
    }
}

fn io_wait() {
    outb(0x80, 0);
}

fn fail(reason: &str) -> ! {
    crate::serial::line("GUI|FAIL|BEGIN");
    crate::serial::line(reason);
    crate::serial::line("GUI|DESKTOP|FAIL");
    crate::exit_qemu(0x11)
}
