//! S-01 guest integration for the shared parser. Unsafe code is limited to
//! reading sectors through the supervisor-only RO/NX ramdisk alias.
#[cfg(feature = "gui")]
use core::sync::atomic::{AtomicU64, Ordering};
use protoos_fat_ro::{BlockRead, Error, FatKind, Selection, Volume};
#[cfg(feature = "gui")]
use protoos_gui::file_explorer::{Entry as GuiEntry, PAGE_CAPACITY, Page as GuiPage};

const RAMDISK_BASE: u64 = 0x0000_0200_0000_0000;
const SECTOR: usize = 512;
#[cfg(feature = "gui21")]
static mut GUI21_RAMDISK_LEN: u64 = 0;
#[cfg(feature = "gui")]
static GUI_READ_OPERATIONS: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "gui")]
static GUI_READ_BYTES: AtomicU64 = AtomicU64::new(0);

#[cfg(feature = "gui")]
fn log_gui_read_metrics() {
    crate::serial::hex(
        "GUI|FILESYSTEM|READ_OPERATIONS|",
        GUI_READ_OPERATIONS.load(Ordering::Relaxed),
    );
    crate::serial::hex(
        "GUI|FILESYSTEM|READ_BYTES|",
        GUI_READ_BYTES.load(Ordering::Relaxed),
    );
}

struct RamDisk {
    base: *const u8,
    byte_len: u64,
}

impl BlockRead for RamDisk {
    fn sector_size(&self) -> u32 {
        SECTOR as u32
    }
    fn sector_count(&self) -> u64 {
        self.byte_len / SECTOR as u64
    }

    fn read_blocks(&mut self, lba: u64, count: u32, output: &mut [u8]) -> Result<(), Error> {
        let byte_count = (count as usize)
            .checked_mul(SECTOR)
            .ok_or(Error::Overflow)?;
        let start = lba.checked_mul(SECTOR as u64).ok_or(Error::Overflow)?;
        let end = start
            .checked_add(byte_count as u64)
            .ok_or(Error::Overflow)?;
        if output.len() != byte_count || end > self.byte_len {
            return Err(Error::OutOfRange);
        }
        #[cfg(feature = "gui")]
        {
            GUI_READ_OPERATIONS.fetch_add(1, Ordering::Relaxed);
            GUI_READ_BYTES.fetch_add(byte_count as u64, Ordering::Relaxed);
        }
        unsafe {
            core::ptr::copy_nonoverlapping(
                self.base.add(start as usize),
                output.as_mut_ptr(),
                byte_count,
            );
        }
        Ok(())
    }
}

pub fn run(length: u64) -> ! {
    if length == 0 || length % SECTOR as u64 != 0 {
        fail("invalid-ramdisk-sector-bounds");
    }
    let mut disk = RamDisk {
        base: RAMDISK_BASE as *const u8,
        byte_len: length,
    };
    let selection = if cfg!(any(feature = "s01-mbr", feature = "s01-mbr-negative")) {
        Selection::MbrPrimary(0)
    } else {
        Selection::Raw
    };
    let negative = cfg!(any(feature = "s01-negative", feature = "s01-mbr-negative"));
    let mut volume = match Volume::mount(&mut disk, selection) {
        Ok(volume) => volume,
        Err(error) => {
            if negative {
                emit_rejection(error);
                crate::serial::line("S01|FS|NEGATIVE|PASS");
                crate::exit_qemu(0x10)
            }
            fail_error("mount", error)
        }
    };
    if negative {
        let mut scratch = [0u16; 260];
        let mut file = match volume.open_file("BIG.BIN", &mut scratch) {
            Ok(file) => file,
            Err(error) => {
                emit_rejection(error);
                crate::serial::line("S01|FS|NEGATIVE|PASS");
                crate::exit_qemu(0x10)
            }
        };
        let mut block = [0u8; 1024];
        match file.read(&mut block) {
            Ok(_) => fail("corruption-was-not-rejected-during-read"),
            Err(error) => {
                emit_rejection(error);
                crate::serial::line("S01|FS|NEGATIVE|PASS");
                crate::exit_qemu(0x10)
            }
        }
    }

    let geometry = volume.geometry();
    match geometry.kind {
        FatKind::Fat16 => crate::serial::line("S01|FS|GEOMETRY|FAT16|PASS"),
        FatKind::Fat32 => crate::serial::line("S01|FS|GEOMETRY|FAT32|PASS"),
    }
    if geometry.bytes_per_sector != 512 || geometry.cluster_count < 4085 {
        fail("unsupported-mounted-geometry");
    }
    let mut scratch = [0u16; 260];
    let mut root_has_big = false;
    let mut root_has_dir = false;
    let mut root_has_empty = false;
    let root_count = volume
        .enumerate_directory("", &mut scratch, |name, entry| {
            root_has_big |= name_is(name, "BIG.BIN") && !entry.is_directory;
            root_has_dir |= name_is(name, "DIR") && entry.is_directory;
            root_has_empty |= name_is(name, "EMPTY.BIN") && entry.size == 0;
            true
        })
        .unwrap_or_else(|error| fail_error("root-enumeration", error));
    if root_count < 4 || !root_has_big || !root_has_dir || !root_has_empty {
        fail("root-enumeration-contents");
    }
    crate::serial::line("S01|FS|ROOT_ENUM|PASS");

    let mut nested_has_lfn = false;
    let nested_count = volume
        .enumerate_directory("DIR/SUB", &mut scratch, |name, entry| {
            nested_has_lfn |= name_is(name, "Long Name.txt") && !entry.is_directory;
            true
        })
        .unwrap_or_else(|error| fail_error("nested-enumeration", error));
    if nested_count != 1 || !nested_has_lfn {
        fail("nested-enumeration-contents");
    }
    crate::serial::line("S01|FS|NESTED_ENUM|PASS");

    if volume.enumerate_directory("MISSING", &mut scratch, |_, _| true) != Err(Error::NotFound)
        || volume.open_file("MISSING.BIN", &mut scratch).err() != Some(Error::NotFound)
        || volume.enumerate_directory("BIG.BIN", &mut scratch, |_, _| true)
            != Err(Error::NotDirectory)
    {
        fail("missing-path-or-not-directory-semantics");
    }
    crate::serial::line("S01|FS|MISSING_PATH|PASS");

    let mut nested = volume
        .open_file("DIR/SUB/Long Name.txt", &mut scratch)
        .unwrap_or_else(|error| fail_error("nested-lfn-open", error));
    let expected = b"ProtoOS S-01 nested LFN fixture\r\n";
    let mut nested_output = [0u8; 64];
    let read = nested
        .read(&mut nested_output)
        .unwrap_or_else(|error| fail_error("nested-lfn-read", error));
    if &nested_output[..read] != expected
        || nested.read(&mut nested_output).unwrap_or(usize::MAX) != 0
    {
        fail("nested-lfn-content");
    }
    drop(nested);
    crate::serial::line("S01|FS|NESTED_LFN|PASS");

    let mut empty = volume
        .open_file("EMPTY.BIN", &mut scratch)
        .unwrap_or_else(|error| fail_error("empty-open", error));
    if !empty.is_empty() || empty.read(&mut nested_output).unwrap_or(usize::MAX) != 0 {
        fail("empty-file-semantics");
    }
    drop(empty);
    crate::serial::line("S01|FS|EMPTY_FILE|PASS");

    let mut big = volume
        .open_file("BIG.BIN", &mut scratch)
        .unwrap_or_else(|error| fail_error("fragmented-file-open", error));
    let expected_size = match geometry.kind {
        FatKind::Fat16 => 3_500_000u64,
        FatKind::Fat32 => 30 * 1024 * 1024,
    };
    if big.len() != expected_size {
        fail("fragmented-file-size");
    }
    let mut payload_offset = 0u64;
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mut payload = [0u8; 4096];
    loop {
        let count = big
            .read(&mut payload)
            .unwrap_or_else(|error| fail_error("fragmented-file-read", error));
        if count == 0 {
            break;
        }
        for (index, byte) in payload[..count].iter().enumerate() {
            let absolute = payload_offset + index as u64;
            let expected_byte = ((absolute * 29 + 7) & 0xff) as u8;
            if *byte != expected_byte {
                fail("fragmented-file-content");
            }
            hash = (hash ^ *byte as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
        payload_offset += count as u64;
    }
    if payload_offset != expected_size {
        fail("fragmented-file-eof");
    }
    crate::serial::hex("S01|FS|BIG_FILE|BYTES|", payload_offset);
    crate::serial::hex("S01|FS|BIG_FILE|FNV64|", hash);
    crate::serial::line("S01|FS|FRAGMENTED_READ|PASS");
    crate::serial::line("S01|FS|READ_ONLY|PASS");
    crate::serial::line("S01|FS|PASS");
    crate::exit_qemu(0x10)
}

/// GUI-07 combined-boot probe. The optional filesystem is validated and read
/// through the same S-01 parser before the desktop enters its normal event loop.
/// This proves transport coexistence and validates a small sample access before
/// the desktop begins servicing user-originated filesystem requests.
#[cfg(feature = "gui")]
pub fn run_gui(length: u64) {
    if length == 0 {
        crate::serial::line("GUI|FILESYSTEM|UNAVAILABLE|NO_RAMDISK");
        return;
    }
    if length % SECTOR as u64 != 0 || length > 64 * 1024 * 1024 {
        crate::serial::line("GUI|FILESYSTEM|FAIL|RAMDISK_BOUNDS");
        crate::exit_qemu(0x11)
    }
    let mut disk = RamDisk {
        base: RAMDISK_BASE as *const u8,
        byte_len: length,
    };
    let mut volume = match Volume::mount(&mut disk, Selection::Raw) {
        Ok(volume) => volume,
        Err(error) => {
            crate::serial::line("GUI|FILESYSTEM|UNAVAILABLE|MOUNT_REJECTED");
            crate::serial::line(error.code());
            return;
        }
    };
    let kind = match volume.geometry().kind {
        FatKind::Fat16 => "FAT16",
        FatKind::Fat32 => "FAT32",
    };
    crate::serial::line("GUI|FILESYSTEM|MOUNTED");
    crate::serial::line(kind);
    let mut scratch = [0u16; 260];
    let count = match volume.enumerate_directory("", &mut scratch, |name, entry| {
        crate::serial::text("GUI|FILESYSTEM|ROOT|");
        for unit in name {
            if *unit <= 0x7f {
                let byte = [*unit as u8];
                crate::serial::text(core::str::from_utf8(&byte).unwrap_or("?"));
            } else {
                crate::serial::text("?");
            }
        }
        crate::serial::line(if entry.is_directory { "|DIR" } else { "|FILE" });
        true
    }) {
        Ok(count) => count,
        Err(error) => {
            crate::serial::line("GUI|FILESYSTEM|UNAVAILABLE|ROOT_REJECTED");
            crate::serial::line(error.code());
            return;
        }
    };
    crate::serial::hex("GUI|FILESYSTEM|ROOT_COUNT|", count as u64);
    let mut file = match volume.open_file("README.TXT", &mut scratch) {
        Ok(file) => file,
        Err(error) => {
            crate::serial::line("GUI|FILESYSTEM|UNAVAILABLE|SAMPLE_MISSING");
            crate::serial::line(error.code());
            return;
        }
    };
    let mut content = [0u8; 128];
    let read = match file.read(&mut content) {
        Ok(read) => read,
        Err(error) => {
            crate::serial::line("GUI|FILESYSTEM|UNAVAILABLE|SAMPLE_READ_FAILED");
            crate::serial::line(error.code());
            return;
        }
    };
    crate::serial::hex("GUI|FILESYSTEM|SAMPLE_BYTES|", read as u64);
    crate::serial::line("GUI|FILESYSTEM|S01_PARSER|PASS");
    log_gui_read_metrics();
}

/// Perform one bounded directory-page read through the S-01 parser.
#[cfg(feature = "gui")]
pub fn gui_list(length: u64, path: &[u8], requested_page: u16) -> Result<GuiPage, Error> {
    let path = core::str::from_utf8(path).map_err(|_| Error::UnsupportedNameEncoding)?;
    if !path.is_ascii() {
        return Err(Error::UnsupportedNameEncoding);
    }
    let mut disk = checked_gui_disk(length)?;
    let mut volume = Volume::mount(&mut disk, Selection::Raw)?;
    let mut scratch = [0u16; 260];
    let mut page = GuiPage {
        page: requested_page,
        ..GuiPage::EMPTY
    };
    let start = requested_page as usize * PAGE_CAPACITY;
    let end = start.checked_add(PAGE_CAPACITY).ok_or(Error::Overflow)?;
    let mut index = 0usize;
    volume.enumerate_directory(path, &mut scratch, |name, entry| {
        if index >= start && index < end {
            if let Some(converted) = GuiEntry::from_utf16(name, entry.size, entry.is_directory) {
                let _ = page.push(converted);
            }
        }
        index = index.saturating_add(1);
        true
    })?;
    page.total = u32::try_from(index).map_err(|_| Error::Overflow)?;
    if start > index {
        return Err(Error::OutOfRange);
    }
    log_gui_read_metrics();
    Ok(page)
}

/// Read one bounded UTF-8 chunk from a read-only file. A trailing incomplete
/// code point is deferred only when more file bytes remain; an incomplete
/// scalar at physical EOF is rejected so the viewer cannot retry without
/// making progress.
#[cfg(feature = "gui")]
pub fn gui_read_file_chunk(
    length: u64,
    path: &[u8],
    offset: u64,
    output: &mut [u8],
) -> Result<(usize, u64), Error> {
    let path = core::str::from_utf8(path).map_err(|_| Error::UnsupportedNameEncoding)?;
    if !path.is_ascii() {
        return Err(Error::UnsupportedNameEncoding);
    }
    let mut disk = checked_gui_disk(length)?;
    let mut volume = Volume::mount(&mut disk, Selection::Raw)?;
    let mut scratch = [0u16; 260];
    let mut file = volume.open_file(path, &mut scratch)?;
    let file_len = file.len();
    file.seek(offset)?;
    let read = file.read(output)?;
    let valid = match core::str::from_utf8(&output[..read]) {
        Ok(_) => read,
        Err(error) if error.error_len().is_none() && offset + (read as u64) < file_len => {
            error.valid_up_to()
        }
        Err(_) => return Err(Error::UnsupportedNameEncoding),
    };
    log_gui_read_metrics();
    Ok((valid, file_len))
}

/// Reconstruct the prior UTF-8-safe chunk boundary with at most four bounded
/// reads. The search is limited to the suffix lengths an incomplete UTF-8
/// scalar can leave behind; it retains no document history or filesystem cache.
#[cfg(feature = "gui")]
pub fn gui_read_file_chunk_before(
    length: u64,
    path: &[u8],
    end_offset: u64,
    output: &mut [u8],
) -> Result<(usize, u64, u64), Error> {
    let path = core::str::from_utf8(path).map_err(|_| Error::UnsupportedNameEncoding)?;
    if !path.is_ascii() || output.is_empty() || end_offset == 0 {
        return Err(Error::OutOfRange);
    }
    let mut disk = checked_gui_disk(length)?;
    let mut volume = Volume::mount(&mut disk, Selection::Raw)?;
    let mut scratch = [0u16; 260];
    let mut file = volume.open_file(path, &mut scratch)?;
    let file_len = file.len();
    if end_offset > file_len {
        return Err(Error::OutOfRange);
    }
    let earliest = end_offset.saturating_sub(output.len() as u64);
    let latest = earliest.saturating_add(3).min(end_offset - 1);
    for candidate in earliest..=latest {
        file.seek(candidate)?;
        let remaining = end_offset.checked_sub(candidate).ok_or(Error::OutOfRange)?;
        let read_len = (remaining.min(output.len() as u64)) as usize;
        if read_len == 0 {
            return Err(Error::OutOfRange);
        }
        let read = file.read(&mut output[..read_len])?;
        let valid = match core::str::from_utf8(&output[..read]) {
            Ok(_) => read,
            Err(error) if error.error_len().is_none() && candidate + (read as u64) < file_len => {
                error.valid_up_to()
            }
            // The earliest candidate can point at a UTF-8 continuation byte.
            // Try the next bounded candidate; malformed data after a valid
            // prefix is a real file error and must not be skipped.
            Err(error) if error.valid_up_to() == 0 => continue,
            Err(_) => return Err(Error::UnsupportedNameEncoding),
        };
        if valid != 0 && candidate.checked_add(valid as u64) == Some(end_offset) {
            log_gui_read_metrics();
            return Ok((valid, file_len, candidate));
        }
    }
    Err(Error::OutOfRange)
}

#[cfg(feature = "gui")]
pub fn gui_read_file(length: u64, path: &[u8], output: &mut [u8]) -> Result<usize, Error> {
    let (read, file_len) = gui_read_file_chunk(length, path, 0, output)?;
    if file_len > output.len() as u64 {
        return Err(Error::FileTooLarge);
    }
    Ok(read)
}

#[cfg(any(feature = "gui", feature = "gui21"))]
fn checked_gui_disk(length: u64) -> Result<RamDisk, Error> {
    if length == 0 || length % SECTOR as u64 != 0 || length > 64 * 1024 * 1024 {
        return Err(Error::OutOfRange);
    }
    Ok(RamDisk {
        base: RAMDISK_BASE as *const u8,
        byte_len: length,
    })
}

/// Supply the bootloader's already validated read-only S-01 image length to
/// the GUI-21 R11 experiment. This is not a general storage API.
#[cfg(feature = "gui21")]
pub fn configure_gui21_ramdisk(length: u64) {
    unsafe { core::ptr::addr_of_mut!(GUI21_RAMDISK_LEN).write_volatile(length) };
}

#[cfg(feature = "gui21")]
pub fn gui21_ramdisk_len() -> u64 {
    unsafe { core::ptr::addr_of!(GUI21_RAMDISK_LEN).read_volatile() }
}

/// Mount through the shared S-01 parser, then reopen and seek a bounded file
/// for one DOS read. The caller owns the application-visible offset/handle.
#[cfg(feature = "gui21")]
pub fn gui21_read_file_at(
    path: &str,
    offset: u64,
    output: &mut [u8],
) -> Result<(usize, u64), Error> {
    let length = gui21_ramdisk_len();
    let mut disk = checked_gui_disk(length)?;
    let mut volume = Volume::mount(&mut disk, Selection::Raw)?;
    let mut scratch = [0u16; 260];
    let mut file = volume.open_file(path, &mut scratch)?;
    let file_len = file.len();
    file.seek(offset)?;
    let read = file.read(output)?;
    Ok((read, file_len))
}

fn emit_rejection(error: Error) {
    crate::serial::line("S01|FS|REJECT|IDENTIFIED|PASS");
    crate::serial::line(error.code());
}

fn name_is(name: &[u16], expected: &str) -> bool {
    name.len() == expected.len()
        && name
            .iter()
            .zip(expected.bytes())
            .all(|(actual, expected)| *actual == expected as u16)
}

fn fail_error(context: &'static str, error: Error) -> ! {
    crate::serial::line("S01|FS|FAIL");
    crate::serial::line(context);
    crate::serial::line(error.code());
    crate::exit_qemu(0x11)
}

fn fail(reason: &'static str) -> ! {
    crate::serial::line("S01|FS|FAIL");
    crate::serial::line(reason);
    crate::exit_qemu(0x11)
}
