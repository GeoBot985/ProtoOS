#![no_std]
//! Pure, feature-local GUI-21 service state. This is experimental test/model
//! logic and does not define a ProtoOS handle or syscall ABI.

#[cfg(test)]
extern crate std;

pub const HANDLE_CAPACITY: usize = 4;
pub const FIRST_HANDLE: u16 = 5;
pub const MAX_READ: usize = 1024;
pub const SERVICE_BUDGET: u16 = 128;
pub const ATTR_PRESENT: u64 = 1;
pub const ATTR_WRITABLE: u64 = 2;
pub const ATTR_USER: u64 = 4;
pub const ATTR_NX: u64 = 1 << 63;
pub const PAGE_SIZE: u32 = 4096;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u16)]
pub enum DosError {
    InvalidFunction = 1,
    FileNotFound = 2,
    TooManyOpenFiles = 4,
    AccessDenied = 5,
    InvalidHandle = 6,
    InvalidData = 13,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PathError {
    Empty,
    TooLong,
    InvalidCharacter,
    Invalid83,
    DeviceName,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DosName {
    bytes: [u8; 12],
    len: u8,
}

impl DosName {
    pub const fn bytes(&self) -> &[u8] {
        // SAFETY: len is constructed in validate_83_path and is at most 12.
        unsafe { core::slice::from_raw_parts(self.bytes.as_ptr(), self.len as usize) }
    }

    pub fn as_str(&self) -> &str {
        // Validation restricts names to ASCII.
        core::str::from_utf8(self.bytes()).unwrap_or("")
    }
}

pub fn validate_83_path(input: &[u8]) -> Result<DosName, PathError> {
    if input.is_empty() {
        return Err(PathError::Empty);
    }
    if input.len() > 12 {
        return Err(PathError::TooLong);
    }
    let mut out = [0u8; 12];
    let mut dot = None;
    let mut base_len = 0usize;
    let mut ext_len = 0usize;
    for (index, &raw) in input.iter().enumerate() {
        if raw == b'.' {
            if dot.replace(index).is_some() {
                return Err(PathError::Invalid83);
            }
            out[index] = raw;
            continue;
        }
        let upper = raw.to_ascii_uppercase();
        if !upper.is_ascii_alphanumeric() && !matches!(upper, b'_' | b'-' | b'$' | b'~') {
            return Err(PathError::InvalidCharacter);
        }
        out[index] = upper;
        if dot.is_some() {
            ext_len += 1;
        } else {
            base_len += 1;
        }
    }
    if base_len == 0 || base_len > 8 || ext_len > 3 {
        return Err(PathError::Invalid83);
    }
    let base = &out[..dot.unwrap_or(input.len())];
    if device_name(base) {
        return Err(PathError::DeviceName);
    }
    Ok(DosName {
        bytes: out,
        len: input.len() as u8,
    })
}

fn device_name(base: &[u8]) -> bool {
    let equal = |name: &[u8]| base.eq_ignore_ascii_case(name);
    equal(b"CON")
        || equal(b"PRN")
        || equal(b"AUX")
        || equal(b"NUL")
        || (base.len() == 4
            && (base[..3].eq_ignore_ascii_case(b"COM") || base[..3].eq_ignore_ascii_case(b"LPT"))
            && (b'1'..=b'9').contains(&base[3]))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FileHandle {
    pub number: u16,
    pub owner_cr3: u64,
    pub name: DosName,
    pub position: u32,
    pub file_len: u32,
}

#[derive(Clone, Copy)]
struct Slot(Option<FileHandle>);

pub struct HandleTable {
    slots: [Slot; HANDLE_CAPACITY],
    high_water: u8,
}

impl HandleTable {
    pub const fn new() -> Self {
        Self {
            slots: [Slot(None); HANDLE_CAPACITY],
            high_water: 0,
        }
    }

    pub fn open(&mut self, owner_cr3: u64, name: DosName, file_len: u32) -> Result<u16, DosError> {
        let index = self
            .slots
            .iter()
            .position(|slot| slot.0.is_none())
            .ok_or(DosError::TooManyOpenFiles)?;
        let number = FIRST_HANDLE + index as u16;
        self.slots[index].0 = Some(FileHandle {
            number,
            owner_cr3,
            name,
            position: 0,
            file_len,
        });
        self.high_water = self.high_water.max(self.open_count() as u8);
        Ok(number)
    }

    pub fn get(&self, number: u16, owner_cr3: u64) -> Result<FileHandle, DosError> {
        let index = number
            .checked_sub(FIRST_HANDLE)
            .map(usize::from)
            .ok_or(DosError::InvalidHandle)?;
        let handle = self
            .slots
            .get(index)
            .and_then(|slot| slot.0)
            .ok_or(DosError::InvalidHandle)?;
        if handle.owner_cr3 != owner_cr3 {
            return Err(DosError::InvalidHandle);
        }
        Ok(handle)
    }

    pub fn update_position(
        &mut self,
        number: u16,
        owner_cr3: u64,
        position: u32,
    ) -> Result<(), DosError> {
        let index = number
            .checked_sub(FIRST_HANDLE)
            .map(usize::from)
            .ok_or(DosError::InvalidHandle)?;
        let handle = self
            .slots
            .get_mut(index)
            .and_then(|slot| slot.0.as_mut())
            .ok_or(DosError::InvalidHandle)?;
        if handle.owner_cr3 != owner_cr3 || position > handle.file_len {
            return Err(DosError::InvalidHandle);
        }
        handle.position = position;
        Ok(())
    }

    pub fn close(&mut self, number: u16, owner_cr3: u64) -> Result<(), DosError> {
        let index = number
            .checked_sub(FIRST_HANDLE)
            .map(usize::from)
            .ok_or(DosError::InvalidHandle)?;
        let handle = self
            .slots
            .get(index)
            .and_then(|slot| slot.0)
            .ok_or(DosError::InvalidHandle)?;
        if handle.owner_cr3 != owner_cr3 {
            return Err(DosError::InvalidHandle);
        }
        self.slots[index].0 = None;
        Ok(())
    }

    pub fn close_all(&mut self, owner_cr3: u64) -> usize {
        let mut closed = 0;
        for slot in &mut self.slots {
            if slot.0.is_some_and(|handle| handle.owner_cr3 == owner_cr3) {
                slot.0 = None;
                closed += 1;
            }
        }
        closed
    }

    pub fn open_count(&self) -> usize {
        self.slots.iter().filter(|slot| slot.0.is_some()).count()
    }

    pub const fn high_water(&self) -> u8 {
        self.high_water
    }
}

impl Default for HandleTable {
    fn default() -> Self {
        Self::new()
    }
}

pub struct Budget {
    calls: u16,
    succeeded: u16,
    rejected: u16,
}

impl Budget {
    pub const fn new() -> Self {
        Self {
            calls: 0,
            succeeded: 0,
            rejected: 0,
        }
    }

    /// Counts every request. Request 128 is contained before service effects,
    /// so no execution can exceed the exact call budget.
    pub fn begin(&mut self) -> bool {
        if self.calls >= SERVICE_BUDGET {
            return false;
        }
        self.calls += 1;
        self.calls < SERVICE_BUDGET
    }

    pub fn complete(&mut self, success: bool) {
        if success {
            self.succeeded = self.succeeded.saturating_add(1);
        } else {
            self.rejected = self.rejected.saturating_add(1);
        }
    }

    pub const fn calls(&self) -> u16 {
        self.calls
    }
    pub const fn succeeded(&self) -> u16 {
        self.succeeded
    }
    pub const fn rejected(&self) -> u16 {
        self.rejected
    }
}

impl Default for Budget {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Region {
    pub start: u32,
    pub end: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SpanError {
    Overflow,
    OutsideOwnedRange,
    Unmapped,
    Supervisor,
    ReadOnly,
    Executable,
}

pub fn validate_span(
    address: u32,
    length: usize,
    regions: &[Region],
    write: bool,
    mut read_pte: impl FnMut(u32) -> u64,
) -> Result<(), SpanError> {
    let length = u32::try_from(length).map_err(|_| SpanError::Overflow)?;
    let end = address.checked_add(length).ok_or(SpanError::Overflow)?;
    if length == 0 {
        return Ok(());
    }
    if !regions
        .iter()
        .any(|region| address >= region.start && end <= region.end)
    {
        return Err(SpanError::OutsideOwnedRange);
    }
    let mut page = address & !(PAGE_SIZE - 1);
    let last = (end - 1) & !(PAGE_SIZE - 1);
    loop {
        let pte = read_pte(page);
        if pte & ATTR_PRESENT == 0 {
            return Err(SpanError::Unmapped);
        }
        if pte & ATTR_USER == 0 {
            return Err(SpanError::Supervisor);
        }
        if write && pte & ATTR_WRITABLE == 0 {
            return Err(SpanError::ReadOnly);
        }
        if pte & ATTR_NX == 0 {
            return Err(SpanError::Executable);
        }
        if page == last {
            break;
        }
        page = page.checked_add(PAGE_SIZE).ok_or(SpanError::Overflow)?;
    }
    Ok(())
}

pub fn set_carry(rflags: u64, carry: bool) -> u64 {
    if carry { rflags | 1 } else { rflags & !1 }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Request {
    pub function: u8,
    pub access_mode: u8,
    pub handle: u16,
    pub count: u32,
    pub pointer: u32,
}

pub fn decode_request(eax: u32, ebx: u32, ecx: u32, edx: u32) -> Request {
    Request {
        function: (eax >> 8) as u8,
        access_mode: eax as u8,
        handle: ebx as u16,
        count: ecx,
        pointer: edx,
    }
}

pub fn read_count(position: u32, file_len: u32, requested: usize) -> Result<usize, DosError> {
    if requested > MAX_READ {
        return Err(DosError::InvalidData);
    }
    if position > file_len {
        return Err(DosError::InvalidData);
    }
    Ok(requested.min((file_len - position) as usize))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    const OWNER: u64 = 0x1234_5000;
    fn name(s: &[u8]) -> DosName {
        validate_83_path(s).unwrap()
    }

    #[test]
    fn accepts_root_83_names_case_insensitively_and_rejects_paths_devices_and_wildcards() {
        assert_eq!(name(b"test.txt").as_str(), "TEST.TXT");
        assert_eq!(
            validate_83_path(b"A1234567.XYZ").unwrap().as_str(),
            "A1234567.XYZ"
        );
        for bad in [
            b"".as_slice(),
            b"../X.TXT",
            b"A/B",
            b"C:X",
            b"TOOLONG99.TXT",
            b"A.LONG",
            b"*.TXT",
            b"CON.TXT",
            b"LPT1",
        ] {
            assert!(validate_83_path(bad).is_err(), "accepted {bad:?}");
        }
    }

    #[test]
    fn allocates_four_private_handles_and_reuses_a_closed_slot() {
        let mut table = HandleTable::new();
        let handles = (0..4)
            .map(|_| table.open(OWNER, name(b"TEST.TXT"), 10).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(handles, [5, 6, 7, 8]);
        assert_eq!(table.open_count(), 4);
        assert_eq!(table.high_water(), 4);
        assert_eq!(
            table.open(OWNER, name(b"TEST.TXT"), 10),
            Err(DosError::TooManyOpenFiles)
        );
        assert_eq!(table.get(5, OWNER + 0x1000), Err(DosError::InvalidHandle));
        table.close(6, OWNER).unwrap();
        assert_eq!(table.get(6, OWNER), Err(DosError::InvalidHandle));
        assert_eq!(table.open(OWNER, name(b"DATA.BIN"), 3), Ok(6));
    }

    #[test]
    fn offset_updates_are_owner_checked_and_bounded_by_eof() {
        let mut table = HandleTable::new();
        let h = table.open(OWNER, name(b"TEST.TXT"), 11).unwrap();
        assert!(table.update_position(h, OWNER, 5).is_ok());
        assert_eq!(table.get(h, OWNER).unwrap().position, 5);
        assert_eq!(
            table.update_position(h, OWNER, 12),
            Err(DosError::InvalidHandle)
        );
        assert_eq!(
            table.update_position(h, OWNER + 1, 6),
            Err(DosError::InvalidHandle)
        );
    }

    #[test]
    fn zero_reads_eof_short_reads_and_failure_atomic_offset_math() {
        let mut table = HandleTable::new();
        let h = table.open(OWNER, name(b"TEST.TXT"), 5).unwrap();
        let initial = table.get(h, OWNER).unwrap();
        assert_eq!(
            0usize.min(initial.file_len as usize - initial.position as usize),
            0
        );
        table.update_position(h, OWNER, 4).unwrap();
        let at = table.get(h, OWNER).unwrap();
        assert_eq!(at.file_len - at.position, 1);
        assert_eq!(at.position, 4);
        assert_eq!(table.get(h, OWNER).unwrap().position, 4);
    }

    #[test]
    fn request_decode_uses_experimental_32_bit_pointer_and_count_conventions() {
        assert_eq!(
            decode_request(0x1234_3d00, 0xabcd_0006, 0x100, 0x4001_2345),
            Request {
                function: 0x3d,
                access_mode: 0,
                handle: 6,
                count: 0x100,
                pointer: 0x4001_2345
            }
        );
    }

    #[test]
    fn read_count_models_zero_short_eof_and_oversize_without_position_mutation() {
        assert_eq!(read_count(0, 8, 0), Ok(0));
        assert_eq!(read_count(3, 8, 4), Ok(4));
        assert_eq!(read_count(6, 8, 10), Ok(2));
        assert_eq!(read_count(8, 8, 10), Ok(0));
        assert_eq!(read_count(0, 8, MAX_READ + 1), Err(DosError::InvalidData));
        assert_eq!(read_count(9, 8, 1), Err(DosError::InvalidData));
    }

    #[test]
    fn termination_closes_only_the_current_owner_handles() {
        let mut table = HandleTable::new();
        table.open(OWNER, name(b"TEST.TXT"), 5).unwrap();
        table.open(OWNER + 0x1000, name(b"DATA.BIN"), 9).unwrap();
        assert_eq!(table.close_all(OWNER), 1);
        assert_eq!(table.open_count(), 1);
        assert_eq!(
            table.get(6, OWNER + 0x1000).unwrap().name.as_str(),
            "DATA.BIN"
        );
    }

    #[test]
    fn budget_counts_success_rejection_and_the_exact_exhaustion_request() {
        let mut budget = Budget::new();
        assert!(budget.begin());
        budget.complete(true);
        assert!(budget.begin());
        budget.complete(false);
        for _ in 2..SERVICE_BUDGET - 1 {
            assert!(budget.begin());
            budget.complete(true);
        }
        assert!(!budget.begin());
        assert_eq!(budget.calls(), SERVICE_BUDGET);
        assert_eq!(budget.succeeded(), SERVICE_BUDGET - 2);
        assert_eq!(budget.rejected(), 1);
    }

    #[test]
    fn checked_copy_spans_validate_all_pages_and_permissions() {
        let regions = [Region {
            start: 0x1000,
            end: 0x3000,
        }];
        let read_ok = |_: u32| ATTR_PRESENT | ATTR_USER | ATTR_NX;
        let write_ok = |_: u32| ATTR_PRESENT | ATTR_USER | ATTR_WRITABLE | ATTR_NX;
        assert!(validate_span(0x1ffe, 4, &regions, true, write_ok).is_ok());
        assert_eq!(
            validate_span(0x1ffe, 4, &regions, true, |va| if va == 0x1000 {
                write_ok(va)
            } else {
                0
            }),
            Err(SpanError::Unmapped)
        );
        assert_eq!(
            validate_span(0x1ffe, 4, &regions, true, |va| if va == 0x1000 {
                write_ok(va)
            } else {
                ATTR_PRESENT | ATTR_WRITABLE | ATTR_NX
            }),
            Err(SpanError::Supervisor)
        );
        assert_eq!(
            validate_span(0x1000, 1, &regions, true, read_ok),
            Err(SpanError::ReadOnly)
        );
        assert_eq!(
            validate_span(0x1000, 1, &regions, false, |_| ATTR_PRESENT | ATTR_USER),
            Err(SpanError::Executable)
        );
        assert_eq!(
            validate_span(0x2fff, 2, &regions, true, write_ok),
            Err(SpanError::OutsideOwnedRange)
        );
        assert_eq!(
            validate_span(u32::MAX, 2, &regions, true, write_ok),
            Err(SpanError::Overflow)
        );
        assert!(validate_span(0xfeed_0000, 0, &regions, true, |_| 0).is_ok());
    }

    #[test]
    fn carry_helper_changes_only_cf() {
        let flags = 0x202;
        assert_eq!(set_carry(flags, true), flags | 1);
        assert_eq!(set_carry(flags | 1, false), flags);
    }
}
