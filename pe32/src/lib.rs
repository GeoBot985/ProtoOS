#![cfg_attr(not(feature = "std"), no_std)]
#![forbid(unsafe_code)]

pub const IMAGE_BASE: u32 = 0x4000_0000;
pub const IMAGE_LIMIT: u32 = 0x4001_0000;
pub const PAGE_SIZE: u32 = 4096;
pub const MAX_FILE_SIZE: usize = 64 * 1024;
pub const MAX_IMAGE_SIZE: u32 = 64 * 1024;
pub const MAX_SECTIONS: usize = 4;
pub const MAX_PAGES: usize = (MAX_IMAGE_SIZE / PAGE_SIZE) as usize;

pub const PERM_READ: u8 = 1;
pub const PERM_WRITE: u8 = 2;
pub const PERM_EXECUTE: u8 = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    Malformed,
    Unsupported,
    Bounds,
    Permissions,
    Overlap,
    Capacity,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Section {
    pub virtual_address: u32,
    pub virtual_size: u32,
    pub raw_offset: u32,
    pub raw_size: u32,
    pub mapped_size: u32,
    pub permissions: u8,
}

impl Section {
    const EMPTY: Self = Self {
        virtual_address: 0,
        virtual_size: 0,
        raw_offset: 0,
        raw_size: 0,
        mapped_size: 0,
        permissions: 0,
    };
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Page {
    pub rva: u32,
    pub permissions: u8,
    pub file_offset: u32,
    pub file_bytes: u16,
}

impl Page {
    const EMPTY: Self = Self {
        rva: 0,
        permissions: 0,
        file_offset: 0,
        file_bytes: 0,
    };
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Plan {
    pub image_base: u32,
    pub image_size: u32,
    pub headers_size: u32,
    pub entry_rva: u32,
    pub entry: u32,
    pub sections: [Section; MAX_SECTIONS],
    pub section_count: usize,
    pub pages: [Page; MAX_PAGES],
    pub page_count: usize,
}

/// The only Win32-style functions accepted by the bounded R4 experiment.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ImportedFunction {
    GetTickCount,
    ExitProcess,
}

/// One name-validated import and its immutable IAT binding target.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ImportBinding {
    pub function: ImportedFunction,
    pub lookup_rva: u32,
    pub iat_rva: u32,
    pub iat_va: u32,
    pub name_file_offset: u32,
    pub original_iat_value: u32,
    pub patch_value: u32,
}

impl ImportBinding {
    const EMPTY: Self = Self {
        function: ImportedFunction::GetTickCount,
        lookup_rva: 0,
        iat_rva: 0,
        iat_va: 0,
        name_file_offset: 0,
        original_iat_value: 0,
        patch_value: 0,
    };
}

/// Fixed-size R4 import result. Binding order reflects the PE thunk order;
/// callers must resolve by `function`, never by slot position.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Imports {
    pub directory_rva: u32,
    pub directory_size: u32,
    pub dll_name_file_offset: u32,
    pub bindings: [ImportBinding; 2],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct R4Plan {
    pub image: Plan,
    pub imports: Imports,
}

const R4_THUNK_PAGE: u32 = 0x4001_0000;
const R4_GET_TICK_COUNT: u32 = R4_THUNK_PAGE;
const R4_EXIT_PROCESS: u32 = R4_THUNK_PAGE + 0x10;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct DataDirectory {
    rva: u32,
    size: u32,
}

impl DataDirectory {
    const EMPTY: Self = Self { rva: 0, size: 0 };

    fn is_empty(self) -> bool {
        self.rva == 0 && self.size == 0
    }
}

#[derive(Clone, Copy)]
struct RvaSpan {
    start: u32,
    end: u32,
}

impl RvaSpan {
    fn new(start: u32, length: u32) -> Result<Self, Error> {
        let end = start.checked_add(length).ok_or(Error::Bounds)?;
        if length == 0 {
            return Err(Error::Malformed);
        }
        Ok(Self { start, end })
    }

    fn overlaps(self, other: Self) -> bool {
        self.start < other.end && other.start < self.end
    }
}

/// Return the file offset and bounded length of an executable section range.
///
/// This helper is for the temporary R3 mapped-byte verification path. It only
/// returns bytes that the validated PE plan identifies as file-backed in one
/// executable section; callers must separately validate the mapped pages
/// before dereferencing the corresponding guest virtual addresses.
pub fn executable_file_range(plan: &Plan, rva: u32, maximum: usize) -> Option<(usize, usize)> {
    let maximum = u32::try_from(maximum).ok()?;
    if maximum == 0 {
        return None;
    }
    let section = plan.sections[..plan.section_count].iter().find(|section| {
        section.permissions & PERM_EXECUTE != 0
            && rva >= section.virtual_address
            && section
                .virtual_address
                .checked_add(section.raw_size)
                .is_some_and(|end| rva < end)
    })?;
    let section_offset = rva.checked_sub(section.virtual_address)?;
    let available = section.raw_size.checked_sub(section_offset)?;
    let length = available.min(maximum);
    if length == 0 {
        return None;
    }
    let file_offset = section.raw_offset.checked_add(section_offset)?;
    Some((usize::try_from(file_offset).ok()?, length as usize))
}

fn range_end(offset: usize, size: usize, limit: usize) -> Result<usize, Error> {
    let end = offset.checked_add(size).ok_or(Error::Bounds)?;
    if end > limit {
        return Err(Error::Bounds);
    }
    Ok(end)
}

fn u16_at(bytes: &[u8], offset: usize) -> Result<u16, Error> {
    range_end(offset, 2, bytes.len())?;
    Ok(u16::from_le_bytes([bytes[offset], bytes[offset + 1]]))
}

fn u32_at(bytes: &[u8], offset: usize) -> Result<u32, Error> {
    range_end(offset, 4, bytes.len())?;
    Ok(u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ]))
}

fn align_up(value: u32, alignment: u32) -> Result<u32, Error> {
    value
        .checked_add(alignment.checked_sub(1).ok_or(Error::Malformed)?)
        .map(|v| v & !(alignment - 1))
        .ok_or(Error::Bounds)
}

fn directory_nonempty(
    bytes: &[u8],
    optional: usize,
    optional_size: usize,
    index: u32,
) -> Result<bool, Error> {
    let available = optional_size.checked_sub(96).ok_or(Error::Malformed)? / 8;
    let count_offset = optional.checked_add(92).ok_or(Error::Bounds)?;
    let count = u32_at(bytes, count_offset)? as usize;
    if count > available || count > 16 {
        return Err(Error::Malformed);
    }
    if index as usize >= count {
        return Ok(false);
    }
    let entry = optional
        .checked_add(96)
        .and_then(|v| {
            (index as usize)
                .checked_mul(8)
                .and_then(|i| v.checked_add(i))
        })
        .ok_or(Error::Bounds)?;
    let size_entry = entry.checked_add(4).ok_or(Error::Bounds)?;
    Ok(u32_at(bytes, entry)? != 0 || u32_at(bytes, size_entry)? != 0)
}

fn directory_entry(
    bytes: &[u8],
    optional: usize,
    optional_size: usize,
    index: u32,
) -> Result<DataDirectory, Error> {
    let available = optional_size.checked_sub(96).ok_or(Error::Malformed)? / 8;
    let count_offset = optional.checked_add(92).ok_or(Error::Bounds)?;
    let count = u32_at(bytes, count_offset)? as usize;
    if count > available || count > 16 {
        return Err(Error::Malformed);
    }
    if index as usize >= count {
        return Ok(DataDirectory::EMPTY);
    }
    let entry = optional
        .checked_add(96)
        .and_then(|value| {
            (index as usize)
                .checked_mul(8)
                .and_then(|i| value.checked_add(i))
        })
        .ok_or(Error::Bounds)?;
    let size_entry = entry.checked_add(4).ok_or(Error::Bounds)?;
    Ok(DataDirectory {
        rva: u32_at(bytes, entry)?,
        size: u32_at(bytes, size_entry)?,
    })
}

fn parse_image(
    bytes: &[u8],
    allow_r4_imports: bool,
) -> Result<(Plan, DataDirectory, DataDirectory), Error> {
    if bytes.len() > MAX_FILE_SIZE {
        return Err(Error::Capacity);
    }
    if bytes.len() < 64 || &bytes[0..2] != b"MZ" {
        return Err(Error::Malformed);
    }
    let pe_offset = usize::try_from(u32_at(bytes, 0x3c)?).map_err(|_| Error::Bounds)?;
    if range_end(pe_offset, 24, bytes.len())? > bytes.len()
        || &bytes[pe_offset..pe_offset + 4] != b"PE\0\0"
    {
        return Err(Error::Malformed);
    }
    let coff = pe_offset + 4;
    let machine = u16_at(bytes, coff)?;
    let section_count = u16_at(bytes, coff + 2)? as usize;
    let optional_size = u16_at(bytes, coff + 16)? as usize;
    let characteristics = u16_at(bytes, coff + 18)?;
    if machine != 0x014c || section_count == 0 || section_count > MAX_SECTIONS {
        return Err(Error::Unsupported);
    }
    if characteristics & 0x0002 == 0 || characteristics & 0x2000 != 0 {
        return Err(Error::Unsupported);
    }
    if optional_size < 224 {
        return Err(Error::Malformed);
    }
    let optional = coff.checked_add(20).ok_or(Error::Bounds)?;
    let optional_end = range_end(optional, optional_size, bytes.len())?;
    if u16_at(bytes, optional)? != 0x010b {
        return Err(Error::Unsupported);
    }
    let entry_rva = u32_at(bytes, optional + 16)?;
    let image_base = u32_at(bytes, optional + 28)?;
    let section_alignment = u32_at(bytes, optional + 32)?;
    let file_alignment = u32_at(bytes, optional + 36)?;
    let image_size = u32_at(bytes, optional + 56)?;
    let headers_size = u32_at(bytes, optional + 60)?;
    if image_base != IMAGE_BASE || image_base.checked_add(MAX_IMAGE_SIZE) != Some(IMAGE_LIMIT) {
        return Err(Error::Unsupported);
    }
    if section_alignment != PAGE_SIZE
        || file_alignment != 512
        || image_size == 0
        || image_size > MAX_IMAGE_SIZE
        || image_size % PAGE_SIZE != 0
    {
        return Err(Error::Malformed);
    }
    if headers_size == 0 || headers_size % file_alignment != 0 || headers_size > image_size {
        return Err(Error::Malformed);
    }
    let headers_end = usize::try_from(headers_size).map_err(|_| Error::Bounds)?;
    if headers_end > bytes.len() {
        return Err(Error::Bounds);
    }
    let section_table = optional_end;
    let table_bytes = section_count.checked_mul(40).ok_or(Error::Bounds)?;
    let table_end = range_end(section_table, table_bytes, bytes.len())?;
    if table_end > headers_end {
        return Err(Error::Malformed);
    }
    let import_directory = directory_entry(bytes, optional, optional_size, 1)?;
    let iat_directory = directory_entry(bytes, optional, optional_size, 12)?;
    // R3 remains strict. R4 opts into only the import and IAT directories;
    // relocation, TLS, bound/delay imports, and CLR metadata remain unsupported.
    for directory in [1, 5, 9, 11, 12, 13, 14] {
        if directory_nonempty(bytes, optional, optional_size, directory)?
            && !(allow_r4_imports && matches!(directory, 1 | 12))
        {
            return Err(Error::Unsupported);
        }
    }

    let mut plan = Plan {
        image_base,
        image_size,
        headers_size,
        entry_rva,
        entry: image_base.checked_add(entry_rva).ok_or(Error::Bounds)?,
        sections: [Section::EMPTY; MAX_SECTIONS],
        section_count,
        pages: [Page::EMPTY; MAX_PAGES],
        page_count: 0,
    };
    let header_pages = align_up(headers_size, PAGE_SIZE)? / PAGE_SIZE;
    if header_pages as usize > MAX_PAGES {
        return Err(Error::Capacity);
    }
    for page in 0..header_pages {
        let start = page.checked_mul(PAGE_SIZE).ok_or(Error::Bounds)?;
        let remaining = headers_size.checked_sub(start).ok_or(Error::Bounds)?;
        let copy = remaining.min(PAGE_SIZE);
        plan.pages[plan.page_count] = Page {
            rva: start,
            permissions: PERM_READ,
            file_offset: start,
            file_bytes: u16::try_from(copy).map_err(|_| Error::Bounds)?,
        };
        plan.page_count += 1;
    }
    let mut entry_in_executable_file_bytes = false;
    for index in 0..section_count {
        let sh = section_table
            .checked_add(index.checked_mul(40).ok_or(Error::Bounds)?)
            .ok_or(Error::Bounds)?;
        let virtual_size = u32_at(bytes, sh + 8)?;
        let virtual_address = u32_at(bytes, sh + 12)?;
        let raw_size = u32_at(bytes, sh + 16)?;
        let raw_offset = u32_at(bytes, sh + 20)?;
        let flags = u32_at(bytes, sh + 36)?;
        let permissions = ((flags & 0x4000_0000 != 0) as u8) * PERM_READ
            | ((flags & 0x8000_0000 != 0) as u8) * PERM_WRITE
            | ((flags & 0x2000_0000 != 0) as u8) * PERM_EXECUTE;
        if permissions == 0
            || permissions & (PERM_WRITE | PERM_EXECUTE) == (PERM_WRITE | PERM_EXECUTE)
        {
            return Err(Error::Permissions);
        }
        if virtual_address % section_alignment != 0
            || virtual_address < align_up(headers_size, PAGE_SIZE)?
        {
            return Err(Error::Malformed);
        }
        let mapped_size = virtual_size.max(raw_size);
        if mapped_size == 0 {
            return Err(Error::Malformed);
        }
        let section_end = virtual_address
            .checked_add(mapped_size)
            .ok_or(Error::Bounds)?;
        if section_end > image_size || section_end > MAX_IMAGE_SIZE {
            return Err(Error::Bounds);
        }
        if raw_size > 0 {
            if raw_offset % file_alignment != 0
                || raw_size % file_alignment != 0
                || raw_offset < headers_size
            {
                return Err(Error::Malformed);
            }
            range_end(raw_offset as usize, raw_size as usize, bytes.len())?;
        } else if raw_offset != 0 {
            return Err(Error::Malformed);
        }
        plan.sections[index] = Section {
            virtual_address,
            virtual_size,
            raw_offset,
            raw_size,
            mapped_size,
            permissions,
        };
        let page_end = align_up(section_end, PAGE_SIZE)?;
        let mut rva = virtual_address;
        while rva < page_end {
            if plan.page_count >= MAX_PAGES {
                return Err(Error::Capacity);
            }
            if let Some(existing) = plan.pages[..plan.page_count]
                .iter()
                .find(|page| page.rva == rva)
            {
                return Err(if existing.permissions != permissions {
                    Error::Permissions
                } else {
                    Error::Overlap
                });
            }
            let offset_in_section = rva.checked_sub(virtual_address).ok_or(Error::Bounds)?;
            let file_bytes = raw_size.saturating_sub(offset_in_section).min(PAGE_SIZE);
            let file_offset = if file_bytes == 0 {
                0
            } else {
                raw_offset
                    .checked_add(offset_in_section)
                    .ok_or(Error::Bounds)?
            };
            plan.pages[plan.page_count] = Page {
                rva,
                permissions,
                file_offset,
                file_bytes: u16::try_from(file_bytes).map_err(|_| Error::Bounds)?,
            };
            plan.page_count += 1;
            rva = rva.checked_add(PAGE_SIZE).ok_or(Error::Bounds)?;
        }
        if entry_rva >= virtual_address
            && entry_rva < virtual_address.checked_add(raw_size).ok_or(Error::Bounds)?
            && permissions & PERM_EXECUTE != 0
        {
            entry_in_executable_file_bytes = true;
        }
    }
    if entry_rva == 0 || entry_rva >= image_size || !entry_in_executable_file_bytes {
        return Err(Error::Permissions);
    }
    Ok((plan, import_directory, iat_directory))
}

/// Strict R3 PE32 parser. Nonempty import and IAT directories remain rejected.
pub fn parse(bytes: &[u8]) -> Result<Plan, Error> {
    parse_image(bytes, false).map(|(plan, _, _)| plan)
}

/// Parse the narrowly supported R4 import subset without changing R3 policy.
pub fn parse_r4(bytes: &[u8]) -> Result<R4Plan, Error> {
    let (image, import_directory, iat_directory) = parse_image(bytes, true)?;
    let imports = parse_imports(bytes, &image, import_directory, iat_directory)?;
    Ok(R4Plan { image, imports })
}

fn file_backed_rva_range(
    bytes: &[u8],
    plan: &Plan,
    rva: u32,
    length: u32,
) -> Result<(usize, Section), Error> {
    let end = rva.checked_add(length).ok_or(Error::Bounds)?;
    if length == 0 {
        return Err(Error::Malformed);
    }
    let section = plan.sections[..plan.section_count]
        .iter()
        .copied()
        .find(|section| {
            let Some(section_end) = section.virtual_address.checked_add(section.raw_size) else {
                return false;
            };
            rva >= section.virtual_address && end <= section_end
        })
        .ok_or(Error::Bounds)?;
    let offset = section
        .raw_offset
        .checked_add(
            rva.checked_sub(section.virtual_address)
                .ok_or(Error::Bounds)?,
        )
        .ok_or(Error::Bounds)?;
    let offset = usize::try_from(offset).map_err(|_| Error::Bounds)?;
    let length = usize::try_from(length).map_err(|_| Error::Bounds)?;
    range_end(offset, length, bytes.len())?;
    Ok((offset, section))
}

fn bounded_ascii_string(
    bytes: &[u8],
    plan: &Plan,
    rva: u32,
    maximum_length: usize,
) -> Result<(usize, usize, Section), Error> {
    let section = plan.sections[..plan.section_count]
        .iter()
        .copied()
        .find(|section| {
            rva >= section.virtual_address
                && section
                    .virtual_address
                    .checked_add(section.raw_size)
                    .is_some_and(|end| rva < end)
        })
        .ok_or(Error::Bounds)?;
    let remaining = section
        .virtual_address
        .checked_add(section.raw_size)
        .and_then(|end| end.checked_sub(rva))
        .ok_or(Error::Bounds)?;
    let offset = section
        .raw_offset
        .checked_add(
            rva.checked_sub(section.virtual_address)
                .ok_or(Error::Bounds)?,
        )
        .ok_or(Error::Bounds)?;
    let remaining = usize::try_from(remaining).map_err(|_| Error::Bounds)?;
    let offset = usize::try_from(offset).map_err(|_| Error::Bounds)?;
    let scan = remaining.min(maximum_length.checked_add(1).ok_or(Error::Bounds)?);
    let end = range_end(offset, scan, bytes.len())?;
    let contents = bytes.get(offset..end).ok_or(Error::Bounds)?;
    let terminator = contents
        .iter()
        .position(|byte| *byte == 0)
        .ok_or(Error::Malformed)?;
    if terminator == 0 {
        return Err(Error::Malformed);
    }
    if contents[..terminator].iter().any(|byte| !byte.is_ascii()) {
        return Err(Error::Unsupported);
    }
    if terminator > maximum_length {
        return Err(Error::Capacity);
    }
    Ok((offset, terminator, section))
}

fn register_import_span(
    spans: &mut [RvaSpan; 6],
    used: &mut usize,
    span: RvaSpan,
) -> Result<(), Error> {
    if spans[..*used]
        .iter()
        .any(|existing| existing.overlaps(span))
    {
        return Err(Error::Overlap);
    }
    let slot = spans.get_mut(*used).ok_or(Error::Capacity)?;
    *slot = span;
    *used += 1;
    Ok(())
}

fn ascii_eq_ignore_case(left: &[u8], right: &[u8]) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .all(|(a, b)| a.to_ascii_uppercase() == b.to_ascii_uppercase())
}

fn parse_imports(
    bytes: &[u8],
    image: &Plan,
    import_directory: DataDirectory,
    iat_directory: DataDirectory,
) -> Result<Imports, Error> {
    if import_directory.is_empty()
        || import_directory.rva == 0
        || import_directory.size != 40
        || import_directory.rva & 3 != 0
    {
        return Err(Error::Malformed);
    }
    let (descriptor_offset, descriptor_section) =
        file_backed_rva_range(bytes, image, import_directory.rva, import_directory.size)?;
    if descriptor_section.permissions & PERM_READ == 0
        || descriptor_section.permissions & PERM_EXECUTE != 0
    {
        return Err(Error::Permissions);
    }

    let original_first_thunk = u32_at(bytes, descriptor_offset)?;
    let timestamp = u32_at(
        bytes,
        descriptor_offset.checked_add(4).ok_or(Error::Bounds)?,
    )?;
    let forwarder_chain = u32_at(
        bytes,
        descriptor_offset.checked_add(8).ok_or(Error::Bounds)?,
    )?;
    let dll_name_rva = u32_at(
        bytes,
        descriptor_offset.checked_add(12).ok_or(Error::Bounds)?,
    )?;
    let first_thunk = u32_at(
        bytes,
        descriptor_offset.checked_add(16).ok_or(Error::Bounds)?,
    )?;
    let terminator_start = descriptor_offset.checked_add(20).ok_or(Error::Bounds)?;
    let terminator_end = descriptor_offset.checked_add(40).ok_or(Error::Bounds)?;
    if bytes
        .get(terminator_start..terminator_end)
        .ok_or(Error::Bounds)?
        .iter()
        .any(|byte| *byte != 0)
    {
        return Err(Error::Malformed);
    }
    if timestamp != 0 || forwarder_chain != 0 {
        return Err(Error::Unsupported);
    }
    if original_first_thunk == 0 || first_thunk == 0 || original_first_thunk & 3 != 0 {
        return Err(Error::Malformed);
    }
    if first_thunk & 3 != 0 {
        return Err(Error::Malformed);
    }

    let (dll_name_offset, dll_name_length, dll_section) =
        bounded_ascii_string(bytes, image, dll_name_rva, 64)?;
    if dll_section.permissions & PERM_READ == 0 || dll_section.permissions & PERM_EXECUTE != 0 {
        return Err(Error::Permissions);
    }
    let dll_name_end = dll_name_offset
        .checked_add(dll_name_length)
        .ok_or(Error::Bounds)?;
    let dll_name = bytes
        .get(dll_name_offset..dll_name_end)
        .ok_or(Error::Bounds)?;
    if !ascii_eq_ignore_case(dll_name, b"KERNEL32.DLL") {
        return Err(Error::Unsupported);
    }

    let iat_rvas = [
        first_thunk,
        first_thunk.checked_add(4).ok_or(Error::Bounds)?,
        first_thunk.checked_add(8).ok_or(Error::Bounds)?,
    ];
    let (lookup_offset, lookup_section) =
        file_backed_rva_range(bytes, image, original_first_thunk, 12)?;
    let (iat_offset, iat_section) = file_backed_rva_range(bytes, image, first_thunk, 12)?;
    if lookup_section.permissions & PERM_READ == 0
        || lookup_section.permissions & PERM_EXECUTE != 0
        || iat_section.permissions & PERM_READ == 0
        || iat_section.permissions & PERM_EXECUTE != 0
    {
        return Err(Error::Permissions);
    }
    // PE producers differ on whether the IAT directory size includes the
    // terminating null thunk. Both forms cover the two four-byte slots.
    if iat_directory.is_empty()
        || iat_directory.rva != first_thunk
        || !matches!(iat_directory.size, 8 | 12)
    {
        return Err(Error::Malformed);
    }

    let mut spans = [RvaSpan { start: 0, end: 0 }; 6];
    let mut span_count = 0;
    register_import_span(
        &mut spans,
        &mut span_count,
        RvaSpan::new(import_directory.rva, import_directory.size)?,
    )?;
    register_import_span(
        &mut spans,
        &mut span_count,
        RvaSpan::new(original_first_thunk, 12)?,
    )?;
    register_import_span(&mut spans, &mut span_count, RvaSpan::new(first_thunk, 12)?)?;
    let dll_span_length = u32::try_from(dll_name_length.checked_add(1).ok_or(Error::Bounds)?)
        .map_err(|_| Error::Bounds)?;
    register_import_span(
        &mut spans,
        &mut span_count,
        RvaSpan::new(dll_name_rva, dll_span_length)?,
    )?;

    let mut bindings = [ImportBinding::EMPTY; 2];
    for index in 0usize..2 {
        let slot_delta = index.checked_mul(4).ok_or(Error::Bounds)?;
        let lookup_slot = lookup_offset.checked_add(slot_delta).ok_or(Error::Bounds)?;
        let iat_file_slot = iat_offset.checked_add(slot_delta).ok_or(Error::Bounds)?;
        let lookup = u32_at(bytes, lookup_slot)?;
        let iat_value = u32_at(bytes, iat_file_slot)?;
        if lookup == 0 || iat_value != lookup {
            return Err(Error::Malformed);
        }
        if lookup & 0x8000_0000 != 0 {
            return Err(Error::Unsupported);
        }
        if lookup >= image.image_size {
            return Err(Error::Bounds);
        }
        if lookup & 1 != 0 {
            return Err(Error::Malformed);
        }
        let (hint_offset, hint_section) = file_backed_rva_range(bytes, image, lookup, 2)?;
        if hint_section.permissions & PERM_READ == 0 || hint_section.permissions & PERM_EXECUTE != 0
        {
            return Err(Error::Permissions);
        }
        let name_rva = lookup.checked_add(2).ok_or(Error::Bounds)?;
        let (name_offset, name_length, name_section) =
            bounded_ascii_string(bytes, image, name_rva, 64)?;
        if name_section.permissions & PERM_READ == 0 || name_section.permissions & PERM_EXECUTE != 0
        {
            return Err(Error::Permissions);
        }
        let name_end = name_offset.checked_add(name_length).ok_or(Error::Bounds)?;
        let name = bytes.get(name_offset..name_end).ok_or(Error::Bounds)?;
        let function = if name == b"GetTickCount" {
            ImportedFunction::GetTickCount
        } else if name == b"ExitProcess" {
            ImportedFunction::ExitProcess
        } else {
            return Err(Error::Unsupported);
        };
        if bindings[..index]
            .iter()
            .any(|binding| binding.function == function)
        {
            return Err(Error::Unsupported);
        }
        let hint_and_name_length = 2usize
            .checked_add(name_length)
            .and_then(|length| length.checked_add(1))
            .ok_or(Error::Bounds)?;
        let hint_name_span = u32::try_from(hint_and_name_length).map_err(|_| Error::Bounds)?;
        register_import_span(
            &mut spans,
            &mut span_count,
            RvaSpan::new(lookup, hint_name_span)?,
        )?;
        if hint_offset != name_offset.checked_sub(2).ok_or(Error::Bounds)? {
            return Err(Error::Malformed);
        }
        let iat_slot = iat_rvas[index];
        if iat_slot & 3 != 0 || iat_slot & (PAGE_SIZE - 1) > PAGE_SIZE - 4 {
            return Err(Error::Malformed);
        }
        let patch_value = match function {
            ImportedFunction::GetTickCount => R4_GET_TICK_COUNT,
            ImportedFunction::ExitProcess => R4_EXIT_PROCESS,
        };
        bindings[index] = ImportBinding {
            function,
            lookup_rva: lookup,
            iat_rva: iat_slot,
            iat_va: image
                .image_base
                .checked_add(iat_slot)
                .ok_or(Error::Bounds)?,
            name_file_offset: u32::try_from(name_offset).map_err(|_| Error::Bounds)?,
            original_iat_value: iat_value,
            patch_value,
        };
    }
    let lookup_terminator = lookup_offset.checked_add(8).ok_or(Error::Bounds)?;
    let iat_terminator = iat_offset.checked_add(8).ok_or(Error::Bounds)?;
    if u32_at(bytes, lookup_terminator)? != 0 || u32_at(bytes, iat_terminator)? != 0 {
        return Err(Error::Malformed);
    }
    if !bindings
        .iter()
        .any(|binding| binding.function == ImportedFunction::GetTickCount)
        || !bindings
            .iter()
            .any(|binding| binding.function == ImportedFunction::ExitProcess)
    {
        return Err(Error::Unsupported);
    }

    Ok(Imports {
        directory_rva: import_directory.rva,
        directory_size: import_directory.size,
        dll_name_file_offset: u32::try_from(dll_name_offset).map_err(|_| Error::Bounds)?,
        bindings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn specimen() -> [u8; 2048] {
        let mut b = [0u8; 2048];
        b[0..2].copy_from_slice(b"MZ");
        put32(&mut b, 0x3c, 0x80);
        b[0x80..0x84].copy_from_slice(b"PE\0\0");
        put16(&mut b, 0x84, 0x014c);
        put16(&mut b, 0x86, 3);
        put16(&mut b, 0x94, 224);
        put16(&mut b, 0x96, 0x0102); // executable, 32-bit, relocations stripped
        let o = 0x98;
        put16(&mut b, o, 0x010b);
        put32(&mut b, o + 16, 0x1000);
        put32(&mut b, o + 28, IMAGE_BASE);
        put32(&mut b, o + 32, 4096);
        put32(&mut b, o + 36, 512);
        put32(&mut b, o + 56, 0x4000);
        put32(&mut b, o + 60, 512);
        put32(&mut b, o + 92, 16);
        let sh = o + 224;
        section(&mut b, sh, 0x1000, 512, 512, 0x6000_0020);
        section(&mut b, sh + 40, 0x2000, 4096, 0, 0xc000_0080);
        section(&mut b, sh + 80, 0x3000, 512, 512, 0x4000_0040);
        b[0x400] = 0xc3;
        b[0x600] = 0x5a;
        b
    }

    fn import_specimen() -> [u8; 2048] {
        let mut b = specimen();
        let optional = 0x98;
        put32(&mut b, optional + 96 + 8, 0x3000);
        put32(&mut b, optional + 96 + 12, 40);
        put32(&mut b, optional + 96 + 12 * 8, 0x3050);
        put32(&mut b, optional + 96 + 12 * 8 + 4, 12);

        // One descriptor and its zero terminator.
        put32(&mut b, 0x600, 0x3040); // OriginalFirstThunk
        put32(&mut b, 0x60c, 0x3028); // DLL name
        put32(&mut b, 0x610, 0x3050); // FirstThunk
        b[0x628..0x635].copy_from_slice(b"KERNEL32.DLL\0");

        // The on-disk IAT contains the same unresolved name RVAs as the ILT.
        for offset in [0x640, 0x650] {
            put32(&mut b, offset, 0x3060);
            put32(&mut b, offset + 4, 0x3070);
            put32(&mut b, offset + 8, 0);
        }
        put16(&mut b, 0x660, 0);
        b[0x662..0x66f].copy_from_slice(b"GetTickCount\0");
        put16(&mut b, 0x670, 0);
        b[0x672..0x67e].copy_from_slice(b"ExitProcess\0");
        b
    }

    fn section(b: &mut [u8], at: usize, va: u32, vs: u32, raw: u32, flags: u32) {
        put32(b, at + 8, vs);
        put32(b, at + 12, va);
        put32(b, at + 16, raw);
        put32(
            b,
            at + 20,
            if raw == 0 {
                0
            } else if va == 0x1000 {
                0x400
            } else {
                0x600
            },
        );
        put32(b, at + 36, flags);
    }

    fn put16(b: &mut [u8], at: usize, v: u16) {
        b[at..at + 2].copy_from_slice(&v.to_le_bytes());
    }
    fn put32(b: &mut [u8], at: usize, v: u32) {
        b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }

    #[test]
    fn accepts_bounded_pe32_image_with_headers_code_data_and_bss() {
        let p = parse(&specimen()).unwrap();
        assert_eq!(p.image_base, IMAGE_BASE);
        assert_eq!(p.entry, IMAGE_BASE + 0x1000);
        assert_eq!(p.section_count, 3);
        assert_eq!(p.page_count, 4);
        assert_eq!(p.pages[0].permissions, PERM_READ);
        assert_eq!(p.pages[1].permissions, PERM_READ | PERM_EXECUTE);
        assert_eq!(p.pages[2].permissions, PERM_READ | PERM_WRITE);
        assert_eq!(p.pages[2].file_bytes, 0);
        assert_eq!(p.pages[3].file_bytes, 512);
    }

    fn page_boundary_specimen(entry_rva: u32) -> Vec<u8> {
        let mut b = vec![0u8; 0x1400];
        b[0..2].copy_from_slice(b"MZ");
        put32(&mut b, 0x3c, 0x80);
        b[0x80..0x84].copy_from_slice(b"PE\0\0");
        put16(&mut b, 0x84, 0x014c);
        put16(&mut b, 0x86, 2);
        put16(&mut b, 0x94, 224);
        put16(&mut b, 0x96, 0x0102);
        let o = 0x98;
        put16(&mut b, o, 0x010b);
        put32(&mut b, o + 16, entry_rva);
        put32(&mut b, o + 28, IMAGE_BASE);
        put32(&mut b, o + 32, PAGE_SIZE);
        put32(&mut b, o + 36, 512);
        put32(&mut b, o + 56, 0x4000);
        put32(&mut b, o + 60, 512);
        put32(&mut b, o + 92, 16);
        let sh = o + 224;
        section_at(
            &mut b,
            sh,
            b".text",
            0x1000,
            0x1000,
            0x1000,
            0x200,
            0x6000_0020,
        );
        section_at(
            &mut b,
            sh + 40,
            b".run",
            0x200,
            0x3000,
            0x200,
            0x1200,
            0x6000_0020,
        );
        b
    }

    fn section_at(
        b: &mut [u8],
        at: usize,
        name: &[u8],
        virtual_size: u32,
        virtual_address: u32,
        raw_size: u32,
        raw_offset: u32,
        flags: u32,
    ) {
        b[at..at + name.len()].copy_from_slice(name);
        put32(b, at + 8, virtual_size);
        put32(b, at + 12, virtual_address);
        put32(b, at + 16, raw_size);
        put32(b, at + 20, raw_offset);
        put32(b, at + 36, flags);
    }

    #[test]
    fn rejects_truncation_and_bad_signatures() {
        let good = specimen();
        for end in [
            0, 1, 63, 64, 0x80, 0x83, 0x98, 0x100, 0x1c0, 0x200, 0x278, 0x2a0,
        ] {
            assert!(
                parse(&good[..end]).is_err(),
                "accepted truncation at {end:#x}"
            );
        }
        let mut b = good;
        b[0] = 0;
        assert_eq!(parse(&b), Err(Error::Malformed));
        let mut b = specimen();
        b[0x80] = 0;
        assert_eq!(parse(&b), Err(Error::Malformed));
    }

    #[test]
    fn executable_byte_range_is_bounded_to_file_backed_section() {
        let ordinary = parse(&specimen()).unwrap();
        assert_eq!(
            executable_file_range(&ordinary, ordinary.entry_rva, 8),
            Some((0x400, 8))
        );

        let final_byte = parse(&page_boundary_specimen(0x1fff)).unwrap();
        assert_eq!(
            executable_file_range(&final_byte, final_byte.entry_rva, 8),
            Some((0x11ff, 1))
        );

        let boundary = parse(&page_boundary_specimen(0x1ffe)).unwrap();
        assert_eq!(
            executable_file_range(&boundary, boundary.entry_rva, 8),
            Some((0x11fe, 2))
        );
        assert!(
            boundary.pages[..boundary.page_count]
                .iter()
                .any(|page| page.rva == 0x1000)
        );
        assert!(
            !boundary.pages[..boundary.page_count]
                .iter()
                .any(|page| page.rva == 0x2000)
        );
        assert!(
            boundary.pages[..boundary.page_count]
                .iter()
                .any(|page| page.rva == 0x3000)
        );
    }

    #[test]
    fn truncated_file_backed_executable_bytes_are_rejected() {
        let full = page_boundary_specimen(0x1ffe);
        let truncated = &full[..0x11ff];
        assert_eq!(parse(truncated), Err(Error::Bounds));
    }

    #[test]
    fn rejects_invalid_optional_and_section_table_bounds() {
        let mut b = specimen();
        put16(&mut b, 0x94, 96);
        assert_eq!(parse(&b), Err(Error::Malformed));
        let mut b = specimen();
        put16(&mut b, 0x86, 0);
        assert_eq!(parse(&b), Err(Error::Unsupported));
        let mut b = specimen();
        put32(&mut b, 0x98 + 92, 17);
        assert_eq!(parse(&b), Err(Error::Malformed));
        let mut b = specimen();
        put16(&mut b, 0x94, 0xffff);
        assert_eq!(parse(&b), Err(Error::Bounds));
        let mut b = specimen();
        put32(&mut b, 0x98 + 60, 0x180);
        assert_eq!(parse(&b), Err(Error::Malformed));
        let oversized = [0u8; MAX_FILE_SIZE + 1];
        assert_eq!(parse(&oversized), Err(Error::Capacity));
    }

    #[test]
    fn rejects_machine_pe32_plus_and_dll() {
        let mut b = specimen();
        put16(&mut b, 0x84, 0x8664);
        assert_eq!(parse(&b), Err(Error::Unsupported));
        let mut b = specimen();
        put16(&mut b, 0x98, 0x020b);
        assert_eq!(parse(&b), Err(Error::Unsupported));
        let mut b = specimen();
        put16(&mut b, 0x96, 0x2102);
        assert_eq!(parse(&b), Err(Error::Unsupported));
    }

    #[test]
    fn rejects_sections_out_of_bounds_alignment_overlap_and_wx() {
        let mut b = specimen();
        put16(&mut b, 0x86, 5);
        assert_eq!(parse(&b), Err(Error::Unsupported));
        let mut b = specimen();
        put32(&mut b, 0x98 + 32, 2048);
        assert_eq!(parse(&b), Err(Error::Malformed));
        let mut b = specimen();
        put32(&mut b, 0x98 + 224 + 40 + 12, 0x1000);
        assert_eq!(parse(&b), Err(Error::Permissions));
        let mut b = specimen();
        put32(&mut b, 0x98 + 224 + 40 + 12, 0x1000);
        put32(&mut b, 0x98 + 224 + 40 + 36, 0x6000_0020);
        assert_eq!(parse(&b), Err(Error::Overlap));
        let mut b = specimen();
        put32(&mut b, 0x98 + 224 + 40 + 12, 0x1000);
        put32(&mut b, 0x98 + 224 + 40 + 36, 0xc000_0080);
        assert_eq!(parse(&b), Err(Error::Permissions));
        let mut b = specimen();
        put32(&mut b, 0x98 + 224 + 36, 0xe000_0020);
        assert_eq!(parse(&b), Err(Error::Permissions));
        let mut b = specimen();
        put32(&mut b, 0x98 + 224 + 12, u32::MAX - 0xfff);
        assert_eq!(parse(&b), Err(Error::Bounds));
        let mut b = specimen();
        put32(&mut b, 0x98 + 224 + 20, u32::MAX - 0x1ff);
        assert_eq!(parse(&b), Err(Error::Bounds));
        let mut b = specimen();
        put32(&mut b, 0x98 + 224 + 20, 0x401);
        assert_eq!(parse(&b), Err(Error::Malformed));
        let mut b = specimen();
        put32(&mut b, 0x98 + 224 + 12, 0x1001);
        assert_eq!(parse(&b), Err(Error::Malformed));
    }

    #[test]
    fn rejects_bad_entry_and_unsupported_runtime_directories() {
        let mut b = specimen();
        put32(&mut b, 0x98 + 16, 0x3000);
        assert_eq!(parse(&b), Err(Error::Permissions));
        for index in [1usize, 5, 9, 11, 12, 13, 14] {
            let mut b = specimen();
            put32(&mut b, 0x98 + 96 + index * 8, 1);
            assert_eq!(parse(&b), Err(Error::Unsupported), "directory {index}");
        }
    }

    #[test]
    fn r4_accepts_only_the_named_kernel32_import_subset_and_r3_stays_strict() {
        let bytes = import_specimen();
        assert_eq!(parse(&bytes), Err(Error::Unsupported));
        let plan = parse_r4(&bytes).unwrap();
        assert_eq!(plan.image.entry, IMAGE_BASE + 0x1000);
        assert_eq!(plan.imports.directory_rva, 0x3000);
        assert_eq!(plan.imports.directory_size, 40);
        assert_eq!(plan.imports.dll_name_file_offset, 0x628);
        assert_eq!(
            plan.imports.bindings[0].function,
            ImportedFunction::GetTickCount
        );
        assert_eq!(plan.imports.bindings[0].lookup_rva, 0x3060);
        assert_eq!(plan.imports.bindings[0].iat_rva, 0x3050);
        assert_eq!(plan.imports.bindings[0].iat_va, IMAGE_BASE + 0x3050);
        assert_eq!(plan.imports.bindings[0].name_file_offset, 0x662);
        assert_eq!(plan.imports.bindings[0].original_iat_value, 0x3060);
        assert_eq!(plan.imports.bindings[0].patch_value, R4_GET_TICK_COUNT);
        assert_eq!(
            plan.imports.bindings[1].function,
            ImportedFunction::ExitProcess
        );
        assert_eq!(plan.imports.bindings[1].lookup_rva, 0x3070);
        assert_eq!(plan.imports.bindings[1].iat_rva, 0x3054);
        assert_eq!(plan.imports.bindings[1].name_file_offset, 0x672);
        assert_eq!(plan.imports.bindings[1].original_iat_value, 0x3070);
        assert_eq!(plan.imports.bindings[1].patch_value, R4_EXIT_PROCESS);
    }

    #[test]
    fn r4_resolves_import_order_by_function_name() {
        let mut bytes = import_specimen();
        for offset in [0x640, 0x650] {
            put32(&mut bytes, offset, 0x3070);
            put32(&mut bytes, offset + 4, 0x3060);
        }
        let plan = parse_r4(&bytes).unwrap();
        assert_eq!(
            plan.imports.bindings[0].function,
            ImportedFunction::ExitProcess
        );
        assert_eq!(plan.imports.bindings[0].patch_value, R4_EXIT_PROCESS);
        assert_eq!(
            plan.imports.bindings[1].function,
            ImportedFunction::GetTickCount
        );
        assert_eq!(plan.imports.bindings[1].patch_value, R4_GET_TICK_COUNT);
    }

    #[test]
    fn r4_accepts_ascii_case_variation_of_dll_and_a_second_iat_location() {
        let mut bytes = import_specimen();
        bytes[0x628..0x635].copy_from_slice(b"kernel32.dll\0");
        put32(&mut bytes, 0x610, 0x3080);
        put32(&mut bytes, 0x680, 0x3060);
        put32(&mut bytes, 0x684, 0x3070);
        put32(&mut bytes, 0x688, 0);
        put32(&mut bytes, 0x98 + 96 + 12 * 8, 0x3080);
        let plan = parse_r4(&bytes).unwrap();
        assert_eq!(plan.imports.bindings[0].iat_rva, 0x3080);
        assert_eq!(plan.imports.bindings[0].iat_va, IMAGE_BASE + 0x3080);
        assert_eq!(plan.imports.bindings[1].iat_rva, 0x3084);
    }

    #[test]
    fn r4_accepts_iat_directory_size_with_or_without_null_thunk() {
        let mut bytes = import_specimen();
        put32(&mut bytes, 0x98 + 96 + 12 * 8 + 4, 8);
        assert!(parse_r4(&bytes).is_ok());
        put32(&mut bytes, 0x98 + 96 + 12 * 8 + 4, 12);
        assert!(parse_r4(&bytes).is_ok());
        put32(&mut bytes, 0x98 + 96 + 12 * 8 + 4, 7);
        assert_eq!(parse_r4(&bytes), Err(Error::Malformed));
    }

    #[test]
    fn r4_rejects_unsupported_dll_function_ordinal_and_duplicate_imports() {
        let mut bytes = import_specimen();
        bytes[0x628] = b'X';
        assert_eq!(parse_r4(&bytes), Err(Error::Unsupported));

        let mut bytes = import_specimen();
        bytes[0x662..0x66f].copy_from_slice(b"GetVersion\0\0\0");
        assert_eq!(parse_r4(&bytes), Err(Error::Unsupported));

        let mut bytes = import_specimen();
        put32(&mut bytes, 0x640, 0x8000_0001);
        put32(&mut bytes, 0x650, 0x8000_0001);
        assert_eq!(parse_r4(&bytes), Err(Error::Unsupported));

        let mut bytes = import_specimen();
        put32(&mut bytes, 0x644, 0x3060);
        put32(&mut bytes, 0x654, 0x3060);
        assert_eq!(parse_r4(&bytes), Err(Error::Unsupported));
    }

    #[test]
    fn r4_rejects_truncated_unterminated_and_non_file_backed_metadata() {
        let bytes = import_specimen();
        assert_eq!(parse_r4(&bytes[..0x67d]), Err(Error::Bounds));

        let mut bytes = import_specimen();
        put32(&mut bytes, 0x98 + 96 + 12, 20);
        assert_eq!(parse_r4(&bytes), Err(Error::Malformed));

        let mut bytes = import_specimen();
        put32(&mut bytes, 0x614, 1); // second descriptor is not the terminator
        assert_eq!(parse_r4(&bytes), Err(Error::Malformed));

        let mut bytes = import_specimen();
        put32(&mut bytes, 0x640 + 8, 0x3060); // no ILT terminator after two names
        assert_eq!(parse_r4(&bytes), Err(Error::Malformed));

        let mut bytes = import_specimen();
        put32(&mut bytes, 0x60c, 0x2000); // virtual-only BSS is not file-backed
        assert_eq!(parse_r4(&bytes), Err(Error::Bounds));

        let mut bytes = import_specimen();
        put32(&mut bytes, 0x98 + 96 + 8, 0x2000); // import descriptors in BSS
        assert_eq!(parse_r4(&bytes), Err(Error::Bounds));

        let mut bytes = import_specimen();
        put32(&mut bytes, 0x60c, 0x30f0);
        bytes[0x6f0..0x731].fill(b'K');
        assert_eq!(parse_r4(&bytes), Err(Error::Malformed));

        let mut bytes = import_specimen();
        put32(&mut bytes, 0x640, 0x30e0);
        put32(&mut bytes, 0x650, 0x30e0);
        bytes[0x6e2..0x723].fill(b'G');
        assert_eq!(parse_r4(&bytes), Err(Error::Malformed));
    }

    #[test]
    fn r4_rejects_unsafe_iat_permissions_alignment_overlap_and_directories() {
        let mut bytes = import_specimen();
        put32(&mut bytes, 0x640, 0x3061); // import-by-name records require WORD alignment
        put32(&mut bytes, 0x650, 0x3061);
        assert_eq!(parse_r4(&bytes), Err(Error::Malformed));

        let mut bytes = import_specimen();
        put32(&mut bytes, 0x610, 0x1000);
        put32(&mut bytes, 0x98 + 96 + 12 * 8, 0x1000);
        put32(&mut bytes, 0x400, 0x3060);
        put32(&mut bytes, 0x404, 0x3070);
        put32(&mut bytes, 0x408, 0);
        assert_eq!(parse_r4(&bytes), Err(Error::Permissions));

        let mut bytes = import_specimen();
        put32(&mut bytes, 0x610, 0x3051);
        put32(&mut bytes, 0x98 + 96 + 12 * 8, 0x3051);
        assert_eq!(parse_r4(&bytes), Err(Error::Malformed));

        let mut bytes = import_specimen();
        put32(&mut bytes, 0x610, 0x3000); // IAT aliases the descriptor array
        put32(&mut bytes, 0x98 + 96 + 12 * 8, 0x3000);
        assert!(parse_r4(&bytes).is_err());

        let mut bytes = import_specimen();
        put32(&mut bytes, 0x98 + 96 + 12 * 8 + 4, 7);
        assert_eq!(parse_r4(&bytes), Err(Error::Malformed));

        let mut bytes = import_specimen();
        put32(&mut bytes, 0x98 + 96 + 13 * 8, 1); // delay imports remain unsupported
        assert_eq!(parse_r4(&bytes), Err(Error::Unsupported));
    }

    #[test]
    fn rejects_wrong_fixed_base_and_out_of_window_image() {
        let mut b = specimen();
        put32(&mut b, 0x98 + 28, IMAGE_BASE + 0x1000);
        assert_eq!(parse(&b), Err(Error::Unsupported));
        let mut b = specimen();
        put32(&mut b, 0x98 + 56, 0x11000);
        assert_eq!(parse(&b), Err(Error::Malformed));
    }

    #[test]
    fn rejects_image_larger_than_transport_bound() {
        let mut b = specimen();
        put32(&mut b, 0x98 + 56, 0x11000);
        assert_eq!(parse(&b), Err(Error::Malformed));
    }
}
