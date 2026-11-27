//! R6-only framebuffer and keyboard feasibility path; no permanent device API.
use bootloader_api::info::{FrameBufferInfo, PixelFormat};
use core::arch::asm;
use protoos_dos16::{Error, Machine};

#[cfg(feature = "r6-g0")]
const PAGE_SIZE: u64 = 4096;
const MAX_FRAMEBUFFER_BYTES: usize = 64 * 1024 * 1024;
const PIT_TICKS_PER_SECOND: u64 = 1_193_182;
const INPUT_TIMEOUT_SECONDS: u64 = 15;

#[derive(Clone, Copy)]
pub(super) struct Framebuffer {
    pub(super) start: u64,
    pub(super) info: FrameBufferInfo,
}

static mut FRAMEBUFFER: Option<Framebuffer> = None;

pub fn capture_framebuffer(start: u64, info: FrameBufferInfo) {
    unsafe {
        core::ptr::addr_of_mut!(FRAMEBUFFER).write_volatile(Some(Framebuffer { start, info }));
    }
}

pub(super) fn framebuffer() -> Option<Framebuffer> {
    unsafe { core::ptr::addr_of!(FRAMEBUFFER).read_volatile() }
}

pub fn run(_kernel_root: u64) -> ! {
    #[cfg(feature = "r6-g0")]
    run_g0();
    #[cfg(not(feature = "r6-g0"))]
    run_interactive();
}

#[cfg(feature = "r6-g0")]
fn run_g0() -> ! {
    crate::serial::line("R6|G0|BEGIN");
    let framebuffer = unsafe { core::ptr::addr_of!(FRAMEBUFFER).read_volatile() };
    let Some(framebuffer) = framebuffer else {
        crate::serial::line("R6|G0|FRAMEBUFFER|MISSING");
        crate::exit_qemu(0x11)
    };
    let info = framebuffer.info;
    let minimum_len = info
        .stride
        .checked_mul(info.bytes_per_pixel)
        .and_then(|row| row.checked_mul(info.height));
    if framebuffer.start == 0
        || info.width == 0
        || info.height == 0
        || info.width > info.stride
        || !(1..=4).contains(&info.bytes_per_pixel)
        || info.byte_len > MAX_FRAMEBUFFER_BYTES
        || minimum_len.is_none_or(|size| size > info.byte_len)
    {
        crate::serial::line("R6|G0|FRAMEBUFFER|INVALID_INFO");
        crate::exit_qemu(0x11)
    }
    let end = match framebuffer.start.checked_add(info.byte_len as u64) {
        Some(end) => end,
        None => {
            crate::serial::line("R6|G0|FRAMEBUFFER|RANGE_OVERFLOW");
            crate::exit_qemu(0x11)
        }
    };
    let first = framebuffer.start & !(PAGE_SIZE - 1);
    let last = (end - 1) & !(PAGE_SIZE - 1);
    let mut page = first;
    let mut pages = 0usize;
    loop {
        match super::paging::mapping_permissions(page) {
            Ok((true, false, true)) => {}
            _ => {
                crate::serial::line("R6|G0|FRAMEBUFFER|PERMISSIONS|FAIL");
                crate::exit_qemu(0x11)
            }
        }
        pages += 1;
        if page == last {
            break;
        }
        page = match page.checked_add(PAGE_SIZE) {
            Some(next) => next,
            None => {
                crate::serial::line("R6|G0|FRAMEBUFFER|RANGE_OVERFLOW");
                crate::exit_qemu(0x11)
            }
        };
    }
    let physical_start = match super::paging::physical_address(framebuffer.start) {
        Ok(physical) => physical,
        Err(_) => {
            crate::serial::line("R6|G0|FRAMEBUFFER|PHYSICAL_TRANSLATION|FAIL");
            crate::exit_qemu(0x11)
        }
    };
    crate::serial::hex("R6|G0|FRAMEBUFFER|PHYSICAL|", physical_start);
    if !super::memory::range_is_not_usable(physical_start, info.byte_len as u64) {
        crate::serial::line("R6|G0|FRAMEBUFFER|OWNERSHIP|FAIL");
        crate::exit_qemu(0x11)
    }

    // The virtual range and every page's effective permissions were checked
    // before this bounded write/readback. Restore the initial pixel bytes.
    let pixel = framebuffer.start as *mut u8;
    let mut original = [0u8; 4];
    let pattern = [0x35u8, 0xa7, 0x5c, 0xe1];
    for index in 0..info.bytes_per_pixel {
        unsafe { original[index] = pixel.add(index).read_volatile() };
    }
    for index in 0..info.bytes_per_pixel {
        unsafe { pixel.add(index).write_volatile(pattern[index]) };
    }
    let mut matches = true;
    for index in 0..info.bytes_per_pixel {
        matches &= unsafe { pixel.add(index).read_volatile() == pattern[index] };
    }
    for index in 0..info.bytes_per_pixel {
        unsafe { pixel.add(index).write_volatile(original[index]) };
    }
    if !matches {
        crate::serial::line("R6|G0|FRAMEBUFFER|WRITE_READBACK|FAIL");
        crate::exit_qemu(0x11)
    }
    crate::serial::hex("R6|G0|FRAMEBUFFER|WIDTH|", info.width as u64);
    crate::serial::hex("R6|G0|FRAMEBUFFER|HEIGHT|", info.height as u64);
    crate::serial::hex("R6|G0|FRAMEBUFFER|STRIDE|", info.stride as u64);
    crate::serial::hex("R6|G0|FRAMEBUFFER|BPP|", info.bytes_per_pixel as u64);
    crate::serial::hex("R6|G0|FRAMEBUFFER|BYTES|", info.byte_len as u64);
    crate::serial::hex("R6|G0|FRAMEBUFFER|PAGES|", pages as u64);
    let format = match info.pixel_format {
        PixelFormat::Rgb => 1,
        PixelFormat::Bgr => 2,
        PixelFormat::U8 => 3,
        PixelFormat::Unknown { .. } => 4,
        _ => 0xff,
    };
    crate::serial::hex("R6|G0|FRAMEBUFFER|FORMAT|", format);
    crate::serial::line("R6|G0|FRAMEBUFFER|SUPERVISOR|WRITABLE|NX|PASS");
    crate::serial::line("R6|G0|FRAMEBUFFER|OWNERSHIP|NOT_USABLE|PASS");
    crate::serial::line("R6|G0|FRAMEBUFFER|WRITE_READBACK|RESTORED|PASS");

    let status = unsafe { io_in8(0x64) };
    crate::serial::hex("R6|G0|PS2|STATUS|", status as u64);
    if status == 0xff {
        crate::serial::line("R6|G0|PS2|CONTROLLER|NOT_PRESENT");
        crate::exit_qemu(0x11)
    }
    crate::serial::line("R6|G0|PS2|CONTROLLER|PRESENT");
    crate::serial::line("R6|G0|PASS");
    crate::exit_qemu(0x10)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum DisplayError {
    InvalidInfo,
    UnsupportedPixelFormat,
    Bounds,
}

struct TextDisplay {
    framebuffer: Framebuffer,
    column: usize,
    row: usize,
}

impl TextDisplay {
    const SCALE: usize = 2;
    const CELL_WIDTH: usize = 12;
    const CELL_HEIGHT: usize = 16;

    fn new(framebuffer: Framebuffer) -> Result<Self, DisplayError> {
        let info = framebuffer.info;
        let required = info
            .stride
            .checked_mul(info.bytes_per_pixel)
            .and_then(|row| row.checked_mul(info.height))
            .ok_or(DisplayError::InvalidInfo)?;
        if framebuffer.start == 0
            || info.width == 0
            || info.height == 0
            || info.width > info.stride
            || !(1..=4).contains(&info.bytes_per_pixel)
            || info.byte_len > MAX_FRAMEBUFFER_BYTES
            || required > info.byte_len
        {
            return Err(DisplayError::InvalidInfo);
        }
        if let PixelFormat::Unknown {
            red_position,
            green_position,
            blue_position,
        } = info.pixel_format
        {
            let bits = info
                .bytes_per_pixel
                .checked_mul(8)
                .ok_or(DisplayError::InvalidInfo)?;
            if [red_position, green_position, blue_position]
                .iter()
                .any(|position| (*position as usize) + 8 > bits)
            {
                return Err(DisplayError::UnsupportedPixelFormat);
            }
        }
        let mut display = Self {
            framebuffer,
            column: 0,
            row: 0,
        };
        display.clear()?;
        Ok(display)
    }

    fn clear(&mut self) -> Result<(), DisplayError> {
        let info = self.framebuffer.info;
        for y in 0..info.height {
            for x in 0..info.width {
                self.pixel(x, y, (0, 0, 0))?;
            }
        }
        Ok(())
    }

    fn write_byte(&mut self, byte: u8) -> Result<(), Error> {
        match byte {
            b'\r' => self.column = 0,
            b'\n' => {
                self.row = self.row.checked_add(1).ok_or(Error::OutputTooLarge)?;
            }
            0x20..=0x7e => {
                if self.column + Self::CELL_WIDTH > self.framebuffer.info.width {
                    self.column = 0;
                    self.row = self.row.checked_add(1).ok_or(Error::OutputTooLarge)?;
                }
                let top = self
                    .row
                    .checked_mul(Self::CELL_HEIGHT)
                    .ok_or(Error::OutputTooLarge)?;
                if top + Self::CELL_HEIGHT > self.framebuffer.info.height {
                    return Err(Error::OutputTooLarge);
                }
                let glyph = glyph_5x7(byte);
                for y in 0..Self::CELL_HEIGHT {
                    for x in 0..Self::CELL_WIDTH {
                        let glyph_x = x / Self::SCALE;
                        let glyph_y = y / Self::SCALE;
                        let lit = glyph_x < 5
                            && glyph_y < 7
                            && glyph[glyph_y] & (1 << (4 - glyph_x)) != 0;
                        self.pixel(
                            self.column + x,
                            top + y,
                            if lit { (235, 242, 250) } else { (0, 0, 0) },
                        )
                        .map_err(|_| Error::OutputTooLarge)?;
                    }
                }
                self.column += Self::CELL_WIDTH;
            }
            _ => return Err(Error::UnsupportedInput(byte)),
        }
        Ok(())
    }

    fn pixel(&mut self, x: usize, y: usize, rgb: (u8, u8, u8)) -> Result<(), DisplayError> {
        let info = self.framebuffer.info;
        if x >= info.width || y >= info.height {
            return Err(DisplayError::Bounds);
        }
        let offset = y
            .checked_mul(info.stride)
            .and_then(|row| row.checked_add(x))
            .and_then(|pixel| pixel.checked_mul(info.bytes_per_pixel))
            .ok_or(DisplayError::Bounds)?;
        offset
            .checked_add(info.bytes_per_pixel)
            .filter(|end| *end <= info.byte_len)
            .ok_or(DisplayError::Bounds)?;
        let bytes = match info.pixel_format {
            PixelFormat::Rgb => [rgb.0, rgb.1, rgb.2, 0],
            PixelFormat::Bgr => [rgb.2, rgb.1, rgb.0, 0],
            PixelFormat::U8 => {
                let gray = ((rgb.0 as u16 * 3 + rgb.1 as u16 * 6 + rgb.2 as u16) / 10) as u8;
                [gray, gray, gray, 0]
            }
            PixelFormat::Unknown {
                red_position,
                green_position,
                blue_position,
            } => {
                let value = ((rgb.0 as u32) << red_position)
                    | ((rgb.1 as u32) << green_position)
                    | ((rgb.2 as u32) << blue_position);
                value.to_le_bytes()
            }
            _ => return Err(DisplayError::UnsupportedPixelFormat),
        };
        let target = (self.framebuffer.start as *mut u8).wrapping_add(offset);
        for index in 0..info.bytes_per_pixel {
            unsafe { target.add(index).write_volatile(bytes[index]) };
        }
        Ok(())
    }
}

fn glyph_5x7(byte: u8) -> [u8; 7] {
    match byte {
        b'A' => [0x0e, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11],
        b'B' => [0x1e, 0x11, 0x11, 0x1e, 0x11, 0x11, 0x1e],
        b'P' => [0x1e, 0x11, 0x11, 0x1e, 0x10, 0x10, 0x10],
        b'Y' => [0x11, 0x11, 0x0a, 0x04, 0x04, 0x04, 0x04],
        b'a' => [0x00, 0x0e, 0x01, 0x0f, 0x11, 0x0f, 0x00],
        b'd' => [0x01, 0x01, 0x0f, 0x11, 0x11, 0x0f, 0x00],
        b'e' => [0x00, 0x0e, 0x11, 0x1f, 0x10, 0x0e, 0x00],
        b'k' => [0x10, 0x10, 0x12, 0x14, 0x18, 0x14, 0x12],
        b'o' => [0x00, 0x0e, 0x11, 0x11, 0x11, 0x0e, 0x00],
        b'p' => [0x10, 0x10, 0x1e, 0x11, 0x11, 0x1e, 0x00],
        b'r' => [0x00, 0x16, 0x19, 0x10, 0x10, 0x10, 0x00],
        b's' => [0x00, 0x0f, 0x10, 0x0e, 0x01, 0x1e, 0x00],
        b'u' => [0x00, 0x11, 0x11, 0x11, 0x13, 0x0d, 0x00],
        b'y' => [0x00, 0x11, 0x11, 0x13, 0x0d, 0x01, 0x0e],
        b':' => [0x00, 0x04, 0x04, 0x00, 0x04, 0x04, 0x00],
        b' ' => [0; 7],
        _ => [0x1f, 0x11, 0x15, 0x11, 0x15, 0x11, 0x1f],
    }
}

fn run_interactive() -> ! {
    crate::serial::line("R6|START");
    let before = super::memory::counts();
    let framebuffer = unsafe { core::ptr::addr_of!(FRAMEBUFFER).read_volatile() };
    let Some(framebuffer) = framebuffer else {
        reject("FRAMEBUFFER_MISSING", before)
    };
    let mut display = match TextDisplay::new(framebuffer) {
        Ok(display) => display,
        Err(error) => {
            crate::serial::line(match error {
                DisplayError::InvalidInfo => "R6|DISPLAY|INVALID_INFO",
                DisplayError::UnsupportedPixelFormat => "R6|DISPLAY|UNSUPPORTED_PIXEL_FORMAT",
                DisplayError::Bounds => "R6|DISPLAY|BOUNDS",
            });
            reject("DISPLAY_INITIALIZATION", before)
        }
    };
    crate::serial::hex("R6|DISPLAY|WIDTH|", framebuffer.info.width as u64);
    crate::serial::hex("R6|DISPLAY|HEIGHT|", framebuffer.info.height as u64);
    crate::serial::line("R6|DISPLAY|CLEAR|PASS");

    let payload = match unsafe { super::m04::read_r3_payload() } {
        Ok(bytes) if !bytes.is_empty() => bytes,
        _ => reject("INPUT_REJECTED", before),
    };
    let machine = unsafe { &mut *core::ptr::addr_of_mut!(MACHINE) };
    if let Err(error) = machine.load_com(payload) {
        report_error(error, before);
    }
    if !machine.verify_loaded_com(payload) {
        reject("LOADED_BYTES_MISMATCH", before)
    }
    crate::serial::line("R6|DOS|LOAD|MATCH|PASS");

    let mut wait_announced = false;
    let result = machine.run_with_io(
        || {
            if !wait_announced {
                crate::serial::line("R6|DOS|WAITING_FOR_KEY|PS2");
                wait_announced = true;
            }
            read_ps2_character()
        },
        |byte| display.write_byte(byte),
    );
    let result = match result {
        Ok(result) => result,
        Err(error) => report_error(error, before),
    };
    let Some(key) = result.input_char else {
        reject("INPUT_RESULT_MISSING", before)
    };
    let mut expected = [0u8; 64];
    let prefix = b"Press a key: ";
    let response = b"You pressed: ";
    let mut used = 0usize;
    expected[used..used + prefix.len()].copy_from_slice(prefix);
    used += prefix.len();
    expected[used] = key;
    used += 1;
    expected[used..used + 2].copy_from_slice(b"\r\n");
    used += 2;
    expected[used..used + response.len()].copy_from_slice(response);
    used += response.len();
    expected[used] = key;
    used += 1;
    expected[used..used + 2].copy_from_slice(b"\r\n");
    used += 2;
    if result.exit_code != 0
        || result.ah09_calls != 2
        || result.ah01_calls != 1
        || result.ah02_calls != 5
        || result.instructions == 0
        || result.output_len != used
        || machine.output[..used] != expected[..used]
        || !matches!(key, 0x20..=0x7e)
    {
        reject("SPECIMEN_RESULT", before)
    }
    crate::serial::hex("R6|DOS|INPUT|PS2|CHAR|", key as u64);
    crate::serial::hex("R6|DOS|INSTRUCTIONS|", result.instructions as u64);
    crate::serial::hex("R6|DOS|AH09|COUNT|", result.ah09_calls as u64);
    crate::serial::hex("R6|DOS|AH01|COUNT|", result.ah01_calls as u64);
    crate::serial::hex("R6|DOS|AH02|COUNT|", result.ah02_calls as u64);
    crate::serial::line("R6|DOS|OUTPUT|BEGIN");
    if let Ok(text) = core::str::from_utf8(&machine.output[..result.output_len]) {
        crate::serial::line(text);
    }
    crate::serial::line("R6|DOS|OUTPUT|END");
    if super::memory::counts() != before {
        reject("RESOURCE_LEAK", before)
    }
    crate::serial::line("R6|DOS|RETURNED_TO_PROTOOS|PASS");
    crate::serial::line("R6|RESOURCE|CLEAN|PASS");
    crate::serial::line("R6|SCENARIO|PASS");
    hold_for_display_capture();
    crate::exit_qemu(0x10)
}

static mut MACHINE: Machine = Machine::new();

fn report_error(error: Error, before: (usize, usize, usize)) -> ! {
    let reason = match error {
        Error::Empty => "EMPTY",
        Error::TooLarge => "TOO_LARGE",
        Error::Truncated => "TRUNCATED",
        Error::BadEntry => "BAD_ENTRY",
        Error::FetchBounds => "FETCH_BOUNDS",
        Error::DataBounds => "DATA_BOUNDS",
        Error::StackBounds => "STACK_BOUNDS",
        Error::UnsupportedOpcode(_) => "OPCODE",
        Error::OutputTooLarge => "OUTPUT_TOO_LARGE",
        Error::UnsupportedInterrupt(_) => "INTERRUPT",
        Error::UnsupportedDosFunction(_) => "DOS_FUNCTION",
        Error::UnterminatedString => "UNTERMINATED_STRING",
        Error::InstructionBudget => "INSTRUCTION_BUDGET",
        Error::MissingTermination => "MISSING_TERMINATION",
        Error::InputTimeout => "INPUT_TIMEOUT",
        Error::UnsupportedInput(_) => "UNSUPPORTED_SCAN_CODE",
        Error::UnsupportedVideoMode(_) => "UNSUPPORTED_VIDEO_MODE",
        Error::UnsupportedVideoFunction(_) => "UNSUPPORTED_VIDEO_FUNCTION",
        Error::GraphicsPresentation => "GRAPHICS_PRESENTATION",
    };
    crate::serial::line("R6|DOS|REJECT|BEGIN");
    crate::serial::line(reason);
    crate::serial::line("R6|DOS|SUCCESS_MARKER|ABSENT");
    let clean = super::memory::counts() == before;
    crate::serial::line(if clean {
        "R6|RESOURCE|CLEAN|PASS"
    } else {
        "R6|RESOURCE|CLEAN|FAIL"
    });
    crate::serial::line("R6|SCENARIO|REJECT|PASS");
    crate::exit_qemu(0x11)
}

fn reject(reason: &str, before: (usize, usize, usize)) -> ! {
    crate::serial::line("R6|DOS|REJECT|BEGIN");
    crate::serial::line(reason);
    crate::serial::line("R6|DOS|SUCCESS_MARKER|ABSENT");
    let clean = super::memory::counts() == before;
    crate::serial::line(if clean {
        "R6|RESOURCE|CLEAN|PASS"
    } else {
        "R6|RESOURCE|CLEAN|FAIL"
    });
    crate::serial::line("R6|SCENARIO|REJECT|PASS");
    crate::exit_qemu(0x11)
}

fn read_ps2_character() -> Result<u8, Error> {
    read_ps2_character_with_policy(false)
}

fn read_ps2_character_with_policy(ignore_unsupported: bool) -> Result<u8, Error> {
    let mut shift = false;
    let mut caps = false;
    let mut previous_timer = pit_counter();
    let mut elapsed = 0u64;
    loop {
        let status = unsafe { io_in8(0x64) };
        if status & 0x01 != 0 {
            let code = unsafe { io_in8(0x60) };
            if code == 0xe0 || code == 0xe1 {
                if ignore_unsupported {
                    continue;
                }
                return Err(Error::UnsupportedInput(code));
            }
            let released = code & 0x80 != 0;
            match code & 0x7f {
                0x2a | 0x36 => shift = !released,
                0x3a if !released => caps = !caps,
                _scan if released => {}
                scan => match translate_set1(scan, shift, caps) {
                    Some(character) => return Ok(character),
                    None if ignore_unsupported => continue,
                    None => return Err(Error::UnsupportedInput(scan)),
                },
            }
        }
        let current_timer = pit_counter();
        elapsed = elapsed.wrapping_add(previous_timer.wrapping_sub(current_timer) as u64);
        previous_timer = current_timer;
        if elapsed >= PIT_TICKS_PER_SECOND * INPUT_TIMEOUT_SECONDS {
            return Err(Error::InputTimeout);
        }
        core::hint::spin_loop();
    }
}

pub(super) fn read_for_r7() -> Result<u8, Error> {
    read_ps2_character_with_policy(true)
}

fn translate_set1(scan: u8, shift: bool, caps: bool) -> Option<u8> {
    let letter = match scan {
        0x1e => b'a',
        0x30 => b'b',
        0x2e => b'c',
        0x20 => b'd',
        0x12 => b'e',
        0x21 => b'f',
        0x22 => b'g',
        0x23 => b'h',
        0x17 => b'i',
        0x24 => b'j',
        0x25 => b'k',
        0x26 => b'l',
        0x32 => b'm',
        0x31 => b'n',
        0x18 => b'o',
        0x19 => b'p',
        0x10 => b'q',
        0x13 => b'r',
        0x1f => b's',
        0x14 => b't',
        0x16 => b'u',
        0x2f => b'v',
        0x11 => b'w',
        0x2d => b'x',
        0x15 => b'y',
        0x2c => b'z',
        _ => 0,
    };
    if letter != 0 {
        return Some(if shift ^ caps {
            letter.to_ascii_uppercase()
        } else {
            letter
        });
    }
    let (plain, shifted) = match scan {
        0x01 => (0x1b, 0x1b),
        0x02 => (b'1', b'!'),
        0x03 => (b'2', b'@'),
        0x04 => (b'3', b'#'),
        0x05 => (b'4', b'$'),
        0x06 => (b'5', b'%'),
        0x07 => (b'6', b'^'),
        0x08 => (b'7', b'&'),
        0x09 => (b'8', b'*'),
        0x0a => (b'9', b'('),
        0x0b => (b'0', b')'),
        0x0c => (b'-', b'_'),
        0x0d => (b'=', b'+'),
        0x1a => (b'[', b'{'),
        0x1b => (b']', b'}'),
        0x2b => (b'\\', b'|'),
        0x27 => (b';', b':'),
        0x28 => (b'\'', b'"'),
        0x29 => (b'`', b'~'),
        0x33 => (b',', b'<'),
        0x34 => (b'.', b'>'),
        0x35 => (b'/', b'?'),
        0x39 => (b' ', b' '),
        0x1c => (b'\r', b'\r'),
        _ => return None,
    };
    Some(if shift { shifted } else { plain })
}

fn pit_counter() -> u16 {
    unsafe {
        io_out8(0x43, 0x00); // latch channel 0 without reprogramming it
        let low = io_in8(0x40);
        let high = io_in8(0x40);
        u16::from_le_bytes([low, high])
    }
}

fn hold_for_display_capture() {
    let mut previous = pit_counter();
    let mut elapsed = 0u64;
    let mut bounded_fallback = 100_000_000u32;
    while elapsed < PIT_TICKS_PER_SECOND * 2 && bounded_fallback != 0 {
        let current = pit_counter();
        elapsed = elapsed.wrapping_add(previous.wrapping_sub(current) as u64);
        previous = current;
        bounded_fallback -= 1;
        core::hint::spin_loop();
    }
}

unsafe fn io_out8(port: u16, value: u8) {
    unsafe {
        asm!("out dx, al", in("dx") port, in("al") value, options(nomem, nostack, preserves_flags));
    }
}

unsafe fn io_in8(port: u16) -> u8 {
    let value: u8;
    unsafe {
        asm!("in al, dx", in("dx") port, out("al") value, options(nomem, nostack, preserves_flags));
    }
    value
}
