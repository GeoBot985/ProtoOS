//! R7-only DOS Mode 13h model and native framebuffer presentation.
use bootloader_api::info::{FrameBufferInfo, PixelFormat};
use protoos_dos16::{Error, Machine, VGA_MEMORY_SIZE, VGA_VISIBLE_BYTES};

const WIDTH: usize = 320;
const HEIGHT: usize = 200;
const SQUARE_COLOR: u8 = 12;
const INPUT_TIMEOUT_LABEL: &str = "R7|DOS|INPUT|TIMEOUT";

struct GraphicsDisplay {
    start: u64,
    info: FrameBufferInfo,
    area_x: usize,
    area_y: usize,
    area_width: usize,
    area_height: usize,
}

impl GraphicsDisplay {
    fn new(start: u64, info: FrameBufferInfo) -> Result<Self, Error> {
        let required = info
            .stride
            .checked_mul(info.bytes_per_pixel)
            .and_then(|row| row.checked_mul(info.height))
            .ok_or(Error::GraphicsPresentation)?;
        if start == 0
            || info.width == 0
            || info.height == 0
            || info.width > info.stride
            || !(1..=4).contains(&info.bytes_per_pixel)
            || info.byte_len > 64 * 1024 * 1024
            || required > info.byte_len
        {
            return Err(Error::GraphicsPresentation);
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
                .ok_or(Error::GraphicsPresentation)?;
            if [red_position, green_position, blue_position]
                .iter()
                .any(|position| (*position as usize) + 8 > bits)
            {
                return Err(Error::GraphicsPresentation);
            }
        }

        // Fit a centered 4:3 display rectangle. The 320x200 logical mode is
        // corrected for the classic non-square Mode 13h pixel aspect.
        let width_at_height = info
            .height
            .checked_mul(4)
            .ok_or(Error::GraphicsPresentation)?
            / 3;
        let (area_width, area_height) = if width_at_height <= info.width {
            (width_at_height, info.height)
        } else {
            let area_width = info.width;
            (
                area_width,
                area_width
                    .checked_mul(3)
                    .ok_or(Error::GraphicsPresentation)?
                    / 4,
            )
        };
        if area_width == 0 || area_height == 0 {
            return Err(Error::GraphicsPresentation);
        }
        let mut display = Self {
            start,
            info,
            area_x: (info.width - area_width) / 2,
            area_y: (info.height - area_height) / 2,
            area_width,
            area_height,
        };
        display.clear_black()?;
        Ok(display)
    }

    fn clear_black(&mut self) -> Result<(), Error> {
        for y in 0..self.info.height {
            for x in 0..self.info.width {
                self.pixel(x, y, (0, 0, 0))?;
            }
        }
        Ok(())
    }

    fn present(&mut self, vga: &[u8]) -> Result<(), Error> {
        if vga.len() != VGA_MEMORY_SIZE || vga.len() < VGA_VISIBLE_BYTES {
            return Err(Error::GraphicsPresentation);
        }
        for y in 0..self.area_height {
            let source_y =
                y.checked_mul(HEIGHT).ok_or(Error::GraphicsPresentation)? / self.area_height;
            for x in 0..self.area_width {
                let source_x =
                    x.checked_mul(WIDTH).ok_or(Error::GraphicsPresentation)? / self.area_width;
                let source = source_y * WIDTH + source_x;
                self.pixel(self.area_x + x, self.area_y + y, palette_rgb(vga[source]))?;
            }
        }
        Ok(())
    }

    fn pixel(&mut self, x: usize, y: usize, rgb: (u8, u8, u8)) -> Result<(), Error> {
        let info = self.info;
        if x >= info.width || y >= info.height {
            return Err(Error::GraphicsPresentation);
        }
        let offset = y
            .checked_mul(info.stride)
            .and_then(|row| row.checked_add(x))
            .and_then(|pixel| pixel.checked_mul(info.bytes_per_pixel))
            .ok_or(Error::GraphicsPresentation)?;
        offset
            .checked_add(info.bytes_per_pixel)
            .filter(|end| *end <= info.byte_len)
            .ok_or(Error::GraphicsPresentation)?;
        let packed = match info.pixel_format {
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
            } => (((rgb.0 as u32) << red_position)
                | ((rgb.1 as u32) << green_position)
                | ((rgb.2 as u32) << blue_position))
                .to_le_bytes(),
            _ => return Err(Error::GraphicsPresentation),
        };
        let target = (self.start as *mut u8).wrapping_add(offset);
        for index in 0..info.bytes_per_pixel {
            unsafe { target.add(index).write_volatile(packed[index]) };
        }
        Ok(())
    }
}

fn palette_rgb(index: u8) -> (u8, u8, u8) {
    const EGA: [[u8; 3]; 16] = [
        [0, 0, 0],
        [0, 0, 42],
        [0, 42, 0],
        [0, 42, 42],
        [42, 0, 0],
        [42, 0, 42],
        [42, 21, 0],
        [42, 42, 42],
        [21, 21, 21],
        [21, 21, 63],
        [21, 63, 21],
        [21, 63, 63],
        [63, 21, 21],
        [63, 21, 63],
        [63, 63, 21],
        [63, 63, 63],
    ];
    let six_bit = if index < 16 {
        EGA[index as usize]
    } else if index < 232 {
        const LEVEL: [u8; 6] = [0, 12, 24, 36, 48, 63];
        let cube = (index - 16) as usize;
        [LEVEL[cube / 36], LEVEL[(cube / 6) % 6], LEVEL[cube % 6]]
    } else {
        let gray = ((index - 232) as u16 * 63 / 23) as u8;
        [gray; 3]
    };
    let expand = |channel: u8| ((channel as u16 * 255 + 31) / 63) as u8;
    (expand(six_bit[0]), expand(six_bit[1]), expand(six_bit[2]))
}

static mut MACHINE: Machine = Machine::new();

pub fn run(_kernel_root: u64) -> ! {
    crate::serial::line("R7|START");
    let before = super::memory::counts();
    let Some(framebuffer) = super::r6::framebuffer() else {
        reject("FRAMEBUFFER_MISSING", before)
    };
    let mut display = match GraphicsDisplay::new(framebuffer.start, framebuffer.info) {
        Ok(display) => display,
        Err(error) => fail(error, before),
    };
    crate::serial::hex("R7|DISPLAY|WIDTH|", framebuffer.info.width as u64);
    crate::serial::hex("R7|DISPLAY|HEIGHT|", framebuffer.info.height as u64);
    crate::serial::hex("R7|DISPLAY|MODE13_AREA_WIDTH|", display.area_width as u64);
    crate::serial::hex("R7|DISPLAY|MODE13_AREA_HEIGHT|", display.area_height as u64);
    crate::serial::line("R7|DISPLAY|BLACK|PASS");

    let payload = match unsafe { super::m04::read_r3_payload() } {
        Ok(bytes) if !bytes.is_empty() => bytes,
        Err(super::m04::Failure::Firmware) => reject("FWCFG_SIGNATURE_REJECTED", before),
        Err(super::m04::Failure::Directory(error)) => {
            let reason = match error {
                protoos_fwcfg::Error::Truncated => "FWCFG_DIRECTORY_TRUNCATED",
                protoos_fwcfg::Error::TooMany => "FWCFG_DIRECTORY_TOO_MANY",
                protoos_fwcfg::Error::Arithmetic => "FWCFG_DIRECTORY_ARITHMETIC",
                protoos_fwcfg::Error::InvalidName => "FWCFG_DIRECTORY_INVALID_NAME",
                protoos_fwcfg::Error::Missing => "FWCFG_PAYLOAD_MISSING",
                protoos_fwcfg::Error::Duplicate => "FWCFG_PAYLOAD_DUPLICATE",
                protoos_fwcfg::Error::Selector => "FWCFG_PAYLOAD_SELECTOR",
                protoos_fwcfg::Error::Size => "FWCFG_PAYLOAD_SIZE",
            };
            reject(reason, before)
        }
        Err(_) => reject("COM_INPUT_REJECTED", before),
        Ok(_) => reject("COM_INPUT_EMPTY", before),
    };
    let machine = unsafe { &mut *core::ptr::addr_of_mut!(MACHINE) };
    machine.set_budget(250_000);
    if let Err(error) = machine.load_com(payload) {
        fail(error, before)
    }
    if !machine.verify_loaded_com(payload) {
        reject("COM_LOAD_MISMATCH", before)
    }
    crate::serial::line("R7|DOS|COM_LOAD|MATCH|PASS");

    let mut waits = 0u64;
    let mut frames = 0u64;
    let result = machine.run_with_graphics_io(
        || {
            waits += 1;
            crate::serial::hex("R7|INPUT|WAIT|", waits);
            let key = super::r6::read_for_r7();
            if let Ok(key) = key {
                crate::serial::hex("R7|INPUT|KEY|", key as u64);
            } else if key == Err(Error::InputTimeout) {
                crate::serial::line(INPUT_TIMEOUT_LABEL);
            } else if let Err(Error::UnsupportedInput(code)) = key {
                crate::serial::hex("R7|INPUT|UNSUPPORTED_SCAN_CODE|", code as u64);
            }
            key
        },
        |_| Ok(()),
        |vga| {
            display.present(vga)?;
            let (min_x, max_x, min_y, max_y, count) = sprite_bounds(vga);
            let hash = fnv1a(vga);
            crate::serial::hex("R7|FRAME|INDEX|", frames);
            crate::serial::hex("R7|FRAME|X_MIN|", min_x as u64);
            crate::serial::hex("R7|FRAME|X_MAX|", max_x as u64);
            crate::serial::hex("R7|FRAME|Y_MIN|", min_y as u64);
            crate::serial::hex("R7|FRAME|Y_MAX|", max_y as u64);
            crate::serial::hex("R7|FRAME|SPRITE_PIXELS|", count as u64);
            crate::serial::hex("R7|FRAME|VRAM_FNV1A64|", hash);
            frames += 1;
            if count != 16 * 16 || min_x > max_x || min_y > max_y {
                return Err(Error::GraphicsPresentation);
            }
            Ok(())
        },
    );
    let result = match result {
        Ok(result) => result,
        Err(error) => fail(error, before),
    };

    if result.exit_code != 0
        || result.input_char != Some(0x1b)
        || result.video_mode != 0x03
        || result.mode13_set_count != 1
        || result.ah08_calls < 3
        || result.vga_write_count < VGA_VISIBLE_BYTES as u32 + 16 * 16
        || frames < 3
    {
        reject("GUEST_RESULT_INVALID", before)
    }
    if super::memory::counts() != before {
        reject("RESOURCE_LEAK", before)
    }
    crate::serial::hex("R7|DOS|INSTRUCTIONS|", result.instructions as u64);
    crate::serial::line("R7|BIOS|MODE13|SELECTED|PASS");
    crate::serial::hex("R7|DOS|AH08_CALLS|", result.ah08_calls as u64);
    crate::serial::hex("R7|DOS|VGA_WRITES|", result.vga_write_count as u64);
    crate::serial::hex("R7|DOS|FRAME_COUNT|", frames);
    crate::serial::line("R7|DOS|ESCAPE_EXIT|PASS");
    crate::serial::line("R7|DOS|RETURNED_TO_PROTOOS|PASS");
    crate::serial::line("R7|RESOURCE|CLEAN|PASS");
    crate::serial::line("R7|SCENARIO|PASS");
    crate::exit_qemu(0x10)
}

fn sprite_bounds(vga: &[u8]) -> (usize, usize, usize, usize, usize) {
    let mut min_x = WIDTH;
    let mut max_x = 0usize;
    let mut min_y = HEIGHT;
    let mut max_y = 0usize;
    let mut count = 0usize;
    for (index, pixel) in vga[..VGA_VISIBLE_BYTES].iter().enumerate() {
        if *pixel == SQUARE_COLOR {
            let x = index % WIDTH;
            let y = index / WIDTH;
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
            count += 1;
        }
    }
    (min_x, max_x, min_y, max_y, count)
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325u64, |hash, byte| {
        (hash ^ *byte as u64).wrapping_mul(0x100000001b3)
    })
}

fn fail(error: Error, before: (usize, usize, usize)) -> ! {
    match error {
        Error::UnsupportedVideoMode(mode) => {
            crate::serial::line("R7|DOS|REJECT|BEGIN");
            crate::serial::hex("R7|DOS|UNSUPPORTED_VIDEO_MODE|", mode as u64);
            crate::serial::line("R7|DOS|SUCCESS_MARKER|ABSENT");
            crate::serial::line(if super::memory::counts() == before {
                "R7|RESOURCE|CLEAN|PASS"
            } else {
                "R7|RESOURCE|CLEAN|FAIL"
            });
            crate::serial::line("R7|SCENARIO|REJECT|PASS");
            crate::exit_qemu(0x11)
        }
        other => {
            crate::serial::line("R7|DOS|FAIL|BEGIN");
            crate::serial::line(match other {
                Error::GraphicsPresentation => "GRAPHICS_PRESENTATION",
                Error::UnsupportedVideoFunction(_) => "UNSUPPORTED_VIDEO_FUNCTION",
                Error::UnsupportedInterrupt(_) => "UNSUPPORTED_INTERRUPT",
                Error::UnsupportedDosFunction(_) => "UNSUPPORTED_DOS_FUNCTION",
                Error::InputTimeout => "INPUT_TIMEOUT",
                Error::UnsupportedInput(_) => "UNSUPPORTED_INPUT",
                Error::InstructionBudget => "INSTRUCTION_BUDGET",
                Error::DataBounds => "DATA_BOUNDS",
                _ => "GUEST_RUNTIME_ERROR",
            });
            crate::serial::line("R7|DOS|SUCCESS_MARKER|ABSENT");
            crate::serial::line(if super::memory::counts() == before {
                "R7|RESOURCE|CLEAN|PASS"
            } else {
                "R7|RESOURCE|CLEAN|FAIL"
            });
            crate::serial::line("R7|SCENARIO|FAIL");
            crate::exit_qemu(0x11)
        }
    }
}

fn reject(reason: &str, before: (usize, usize, usize)) -> ! {
    crate::serial::line("R7|DOS|REJECT|BEGIN");
    crate::serial::line(reason);
    crate::serial::line("R7|DOS|SUCCESS_MARKER|ABSENT");
    crate::serial::line(if super::memory::counts() == before {
        "R7|RESOURCE|CLEAN|PASS"
    } else {
        "R7|RESOURCE|CLEAN|FAIL"
    });
    crate::serial::line("R7|SCENARIO|REJECT|PASS");
    crate::exit_qemu(0x11)
}
