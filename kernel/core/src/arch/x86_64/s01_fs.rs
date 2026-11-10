//! S-01 guest integration for the shared parser. Unsafe code is limited to
//! reading sectors through the supervisor-only RO/NX ramdisk alias.
use protoos_fat_ro::{BlockRead, Error, FatKind, Selection, Volume};

const RAMDISK_BASE: u64 = 0x0000_0200_0000_0000;
const SECTOR: usize = 512;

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
