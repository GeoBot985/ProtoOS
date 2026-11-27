//! Feature-gated R6-style framebuffer adapter for the GUI experiment.
//! This module is not a permanent display interface or a scheduler/input service.
use bootloader_api::info::{FrameBufferInfo, PixelFormat as BootPixelFormat};
use core::arch::asm;
use protoos_gui::{
    renderer::{PixelFormat, Surface},
    shell::{DesktopState, render_desktop},
    theme::ThemeId,
};

const PAGE: u64 = 4096;
const MAX_FRAMEBUFFER_BYTES: usize = 64 * 1024 * 1024;
static mut FRAMEBUFFER: Option<(u64, FrameBufferInfo)> = None;

pub fn capture_framebuffer(start: u64, info: FrameBufferInfo) {
    unsafe {
        core::ptr::addr_of_mut!(FRAMEBUFFER).write_volatile(Some((start, info)));
    }
}

pub fn run(_kernel_root: u64) -> ! {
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
    // The bootloader pointer is used only after its whole range, ownership and
    // post-CR3 permissions were validated by the existing page-table path.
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
    let theme = if info.width >= 1024 && info.height >= 768 {
        ThemeId::Blue
    } else {
        ThemeId::Classic
    };
    let stats = render_desktop(
        &mut surface,
        DesktopState {
            theme,
            ..DesktopState::default()
        },
    );
    crate::serial::hex("GUI|DISPLAY|WIDTH|", info.width as u64);
    crate::serial::hex("GUI|DISPLAY|HEIGHT|", info.height as u64);
    crate::serial::hex("GUI|DISPLAY|STRIDE_BYTES|", stride_bytes as u64);
    crate::serial::hex("GUI|DISPLAY|BYTES_PER_PIXEL|", info.bytes_per_pixel as u64);
    crate::serial::hex("GUI|DISPLAY|BUFFER_BYTES|", info.byte_len as u64);
    crate::serial::hex(
        "GUI|RENDER|FULL_SCREEN_REPAINTS|",
        stats.full_screen_repaints as u64,
    );
    crate::serial::hex("GUI|RENDER|DAMAGE_REPAINTS|", stats.damage_repaints as u64);
    crate::serial::hex("GUI|RENDER|IDLE_REPAINTS|", stats.idle_repaints as u64);
    crate::serial::line("GUI|FRAMEBUFFER|SUPERVISOR|WRITABLE|NX|PASS");
    crate::serial::line("GUI|DESKTOP|READY|PASS");
    // This milestone has no native blocking input wait/event scheduler. Park the
    // vCPU after the one-shot paint; hosted tests exercise event dispatch.
    loop {
        unsafe {
            asm!("cli; hlt", options(nomem, nostack));
        }
    }
}
fn fail(reason: &str) -> ! {
    crate::serial::line("GUI|FAIL|BEGIN");
    crate::serial::line(reason);
    crate::serial::line("GUI|DESKTOP|FAIL");
    crate::exit_qemu(0x11)
}
