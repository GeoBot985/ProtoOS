//! Private R10 bounded LE inspection/loading plan. This is not a general LE ABI.

pub const PAGE_SIZE: usize = 4096;
pub const MAX_OBJECTS: usize = 2;
pub const MAX_PAGES: usize = 8;
pub const MAX_FIXUPS: usize = 16;
pub const MAX_IMAGE_BYTES: usize = 32 * 1024;
pub const OBJECT_SLOT_BYTES: u32 = 0x1_0000;
pub const IMAGE_BASE: u32 = 0x4000_0000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    Truncated,
    Signature,
    UnsupportedHeader,
    UnsupportedFeature,
    Capacity,
    Bounds,
    Overflow,
    Object,
    Overlap,
    Page,
    Entry,
    Relocation16,
    RelocationUnsupported,
    RelocationTarget,
    RelocationBounds,
    RelocationOverlap,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FixupKind {
    Offset32,
    Selector16,
}
impl FixupKind {
    pub const fn width(self) -> u32 {
        match self {
            Self::Offset32 => 4,
            Self::Selector16 => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Object {
    pub size: u32,
    pub preferred_base: u32,
    pub flags: u32,
    pub first_page: u8,
    pub pages: u8,
}
impl Object {
    const EMPTY: Self = Self {
        size: 0,
        preferred_base: 0,
        flags: 0,
        first_page: 0,
        pages: 0,
    };
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Page {
    pub file_offset: u32,
    pub object_offset: u32,
    pub logical_len: u32,
    pub initialized_len: u32,
    pub object: u8,
    pub kind: u8,
}
impl Page {
    const EMPTY: Self = Self {
        file_offset: 0,
        object_offset: 0,
        logical_len: 0,
        initialized_len: 0,
        object: 0,
        kind: 0,
    };
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Fixup {
    pub kind: FixupKind,
    pub source_object: u8,
    pub source_offset: u32,
    pub target_object: u8,
    pub target_offset: u32,
    pub logical_page: u8,
    pub page_object_offset: u32,
    pub source_offset_signed: i32,
    pub page_len: u32,
}
impl Fixup {
    const EMPTY: Self = Self {
        kind: FixupKind::Offset32,
        source_object: 0,
        source_offset: 0,
        target_object: 0,
        target_offset: 0,
        logical_page: 0,
        page_object_offset: 0,
        source_offset_signed: 0,
        page_len: 0,
    };
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Plan {
    pub objects: [Object; MAX_OBJECTS],
    pub object_count: usize,
    pub pages: [Page; MAX_PAGES],
    pub page_count: usize,
    pub fixups: [Fixup; MAX_FIXUPS],
    pub fixup_count: usize,
    /// Number of encoded records before verified page-crossing pairs are coalesced.
    pub fixup_record_count: usize,
    pub entry_object: u8,
    pub entry_offset: u32,
    pub entry_address: u32,
    pub initialized_bytes: usize,
    pub zero_bytes: usize,
}

fn span(data: &[u8], off: usize, len: usize) -> Result<&[u8], Error> {
    let end = off.checked_add(len).ok_or(Error::Overflow)?;
    data.get(off..end).ok_or(Error::Bounds)
}
fn u16le(d: &[u8], o: usize) -> Result<u16, Error> {
    Ok(u16::from_le_bytes(
        span(d, o, 2)?.try_into().map_err(|_| Error::Truncated)?,
    ))
}
fn u32le(d: &[u8], o: usize) -> Result<u32, Error> {
    Ok(u32::from_le_bytes(
        span(d, o, 4)?.try_into().map_err(|_| Error::Truncated)?,
    ))
}
fn add(a: usize, b: usize) -> Result<usize, Error> {
    a.checked_add(b).ok_or(Error::Overflow)
}

/// Parse only direct MZ->LE 80386 images with <=2 objects, <=8 pages and
/// internal OFFSET32 fixups. Every table and byte range is checked before use.
pub fn parse(data: &[u8]) -> Result<Plan, Error> {
    if data.len() < 64 {
        return Err(Error::Truncated);
    }
    if span(data, 0, 2)? != b"MZ" {
        return Err(Error::Signature);
    }
    let mz_pages = u16le(data, 4)? as usize;
    let last = u16le(data, 2)? as usize;
    let mz_size = if mz_pages == 0 {
        0
    } else {
        (mz_pages - 1).checked_mul(512).ok_or(Error::Overflow)? + if last == 0 { 512 } else { last }
    };
    let mz_header = (u16le(data, 8)? as usize)
        .checked_mul(16)
        .ok_or(Error::Overflow)?;
    if mz_size > data.len() || mz_header > mz_size {
        return Err(Error::Bounds);
    }
    let h = u32le(data, 0x3c)? as usize;
    if h < mz_header || span(data, h, 0xc4)?.get(0..4) != Some(&b"LE\0\0"[..]) {
        return Err(Error::Signature);
    }
    if u32le(data, h + 4)? != 0 || u16le(data, h + 8)? != 2 || span(data, h + 2, 2)? != [0, 0] {
        return Err(Error::UnsupportedHeader);
    }
    let module_flags = u32le(data, h + 0x10)?;
    let num_pages = u32le(data, h + 0x14)? as usize;
    let entry_obj = u32le(data, h + 0x18)? as usize;
    let entry_off = u32le(data, h + 0x1c)?;
    let page_size = u32le(data, h + 0x28)? as usize;
    let last_page = u32le(data, h + 0x2c)? as usize;
    let fixup_size = u32le(data, h + 0x30)? as usize;
    let object_table = u32le(data, h + 0x40)? as usize;
    let object_count = u32le(data, h + 0x44)? as usize;
    let page_map = u32le(data, h + 0x48)? as usize;
    let iter_pages = u32le(data, h + 0x4c)?;
    let resource_count = u32le(data, h + 0x54)?;
    let directives_count = u32le(data, h + 0x64)?;
    let fixpage = u32le(data, h + 0x68)? as usize;
    let fixrec = u32le(data, h + 0x6c)? as usize;
    let import_mod = u32le(data, h + 0x70)?;
    let import_count = u32le(data, h + 0x74)?;
    let import_proc = u32le(data, h + 0x78)?;
    let data_pages = u32le(data, h + 0x80)? as usize;
    let format_flags = u32le(data, h + 0x10)?;
    if module_flags != 0
        || iter_pages != 0
        || resource_count != 0
        || directives_count != 0
        || import_mod != 0
        || import_count != 0
        || import_proc != 0
        || u32le(data, h + 0x50)? != 0
        || u32le(data, h + 0x58)? != 0
        || u32le(data, h + 0x5c)? != 0
        || u32le(data, h + 0x60)? != 0
        || u32le(data, h + 0x7c)? != 0
        || u32le(data, h + 0x84)? != 0
        || u32le(data, h + 0x88)? != 0
        || u32le(data, h + 0x8c)? != 0
        || u32le(data, h + 0x98)? != 0
        || u32le(data, h + 0x9c)? != 0
        || format_flags != 0
    {
        return Err(Error::UnsupportedFeature);
    }
    if !(1..=MAX_OBJECTS).contains(&object_count)
        || num_pages == 0
        || num_pages > MAX_PAGES
        || page_size != PAGE_SIZE
        || last_page > page_size
    {
        return Err(Error::Capacity);
    }
    let mut plan = Plan {
        objects: [Object::EMPTY; MAX_OBJECTS],
        object_count,
        pages: [Page::EMPTY; MAX_PAGES],
        page_count: num_pages,
        fixups: [Fixup::EMPTY; MAX_FIXUPS],
        fixup_count: 0,
        fixup_record_count: 0,
        entry_object: entry_obj as u8,
        entry_offset: entry_off,
        entry_address: 0,
        initialized_bytes: 0,
        zero_bytes: 0,
    };
    let ot = add(h, object_table)?;
    let mt = add(h, page_map)?;
    let fp = add(h, fixpage)?;
    let fr = add(h, fixrec)?;
    let ot_len = object_count.checked_mul(24).ok_or(Error::Overflow)?;
    let mt_len = num_pages.checked_mul(4).ok_or(Error::Overflow)?;
    let fix_len = (num_pages + 1).checked_mul(4).ok_or(Error::Overflow)?;
    span(data, ot, ot_len)?;
    span(data, mt, mt_len)?;
    span(data, fp, fixup_size)?;
    if fp.checked_add(fix_len).ok_or(Error::Overflow)? != fr {
        return Err(Error::Bounds);
    }
    let ranges = [
        (h, h + 0xc4),
        (ot, ot + ot_len),
        (mt, mt + mt_len),
        (fp, fp + fixup_size),
    ];
    for i in 0..ranges.len() {
        for j in i + 1..ranges.len() {
            if ranges[i].0 < ranges[j].1 && ranges[j].0 < ranges[i].1 {
                return Err(Error::Overlap);
            }
        }
    }
    let mut next_page = 1usize;
    let mut total = 0usize;
    for i in 0..object_count {
        let o = ot + i * 24;
        let size = u32le(data, o)?;
        let base = u32le(data, o + 4)?;
        let flags = u32le(data, o + 8)?;
        let first = u32le(data, o + 12)? as usize;
        let pages = u32le(data, o + 16)? as usize;
        if size == 0
            || base == 0
            || first != next_page
            || pages == 0
            || first - 1 + pages > num_pages
            || u32le(data, o + 20)? != 0
            || flags & !7 != 0
            || flags & 1 == 0
            || (flags & 2 != 0 && flags & 4 != 0)
        {
            return Err(Error::Object);
        }
        let end = base.checked_add(size).ok_or(Error::Overflow)?;
        for prior in &plan.objects[..i] {
            let p_end = prior
                .preferred_base
                .checked_add(prior.size)
                .ok_or(Error::Overflow)?;
            if base < p_end && prior.preferred_base < end {
                return Err(Error::Overlap);
            }
        }
        total = total.checked_add(size as usize).ok_or(Error::Overflow)?;
        if total > MAX_IMAGE_BYTES {
            return Err(Error::Capacity);
        }
        plan.objects[i] = Object {
            size,
            preferred_base: base,
            flags,
            first_page: first as u8,
            pages: pages as u8,
        };
        next_page += pages;
    }
    if next_page != num_pages + 1 {
        return Err(Error::Object);
    }
    for (i, obj) in plan.objects[..object_count].iter().enumerate() {
        let mut left = obj.size as usize;
        for j in 0..obj.pages as usize {
            let n = left.min(page_size);
            left -= n;
            let p = mt + (obj.first_page as usize - 1 + j) * 4;
            let raw = span(data, p, 4)?;
            let physical = ((raw[0] as usize) << 16) | ((raw[1] as usize) << 8) | raw[2] as usize;
            let kind = raw[3];
            if kind != 0 && kind != 3 {
                return Err(Error::Page);
            }
            if (kind == 0 && !(1..=num_pages).contains(&physical)) || (kind == 3 && physical != 0) {
                return Err(Error::Page);
            }
            let init = if kind == 3 {
                0
            } else if physical == num_pages && last_page != 0 {
                n.min(last_page)
            } else {
                n
            };
            let file = if init == 0 {
                0
            } else {
                add(
                    data_pages,
                    (physical - 1)
                        .checked_mul(page_size)
                        .ok_or(Error::Overflow)?,
                )?
            };
            if init > 0 {
                span(data, file, init)?;
                let fe = add(file, init)?;
                for (a, b) in ranges {
                    if file < b && a < fe {
                        return Err(Error::Overlap);
                    }
                }
                let page_index = obj.first_page as usize - 1 + j;
                for prior in &plan.pages[..page_index] {
                    if prior.initialized_len != 0 {
                        let prior_start = prior.file_offset as usize;
                        let prior_end = prior_start + prior.initialized_len as usize;
                        if file < prior_end && prior_start < fe {
                            return Err(Error::Overlap);
                        }
                    }
                }
            }
            plan.pages[obj.first_page as usize - 1 + j] = Page {
                file_offset: file as u32,
                object_offset: (j * page_size) as u32,
                logical_len: n as u32,
                initialized_len: init as u32,
                object: (i + 1) as u8,
                kind,
            };
            plan.initialized_bytes += init;
            plan.zero_bytes += n - init;
        }
    }
    if entry_obj == 0 || entry_obj > object_count {
        return Err(Error::Entry);
    }
    let entry = &plan.objects[entry_obj - 1];
    if entry.flags & 4 == 0 || entry_off >= entry.size {
        return Err(Error::Entry);
    }
    let entry_page = entry.first_page as usize - 1 + (entry_off as usize / page_size);
    let page = &plan.pages[entry_page];
    if entry_off as usize % page_size >= page.initialized_len as usize {
        return Err(Error::Entry);
    }
    let local_base = IMAGE_BASE
        .checked_add(
            (entry_obj as u32 - 1)
                .checked_mul(OBJECT_SLOT_BYTES)
                .ok_or(Error::Overflow)?,
        )
        .ok_or(Error::Overflow)?;
    plan.entry_address = local_base.checked_add(entry_off).ok_or(Error::Overflow)?;
    // Fixup page offsets are contiguous and all records must be consumed.
    let offsets_bytes = (num_pages + 1).checked_mul(4).ok_or(Error::Overflow)?;
    let offsets = span(data, fp, offsets_bytes)?;
    if fp + offsets_bytes != fr {
        return Err(Error::Bounds);
    }
    let section_end = add(fp, fixup_size)?;
    span(data, fp, fixup_size)?;
    let mut previous = 0usize;
    let mut upper_page_crossings = 0usize;
    let mut verified_page_pairs = 0usize;
    for pi in 0..num_pages {
        let begin = u32::from_le_bytes(offsets[pi * 4..pi * 4 + 4].try_into().unwrap()) as usize;
        let end = u32::from_le_bytes(offsets[(pi + 1) * 4..(pi + 1) * 4 + 4].try_into().unwrap())
            as usize;
        if begin != previous || end < begin || add(fr, end)? > section_end {
            return Err(Error::Bounds);
        }
        previous = end;
        let mut cur = fr + begin;
        while cur < fr + end {
            let sf = *span(data, cur, 1)?.first().ok_or(Error::Truncated)?;
            let tf = *span(data, cur + 1, 1)?.first().ok_or(Error::Truncated)?;
            cur += 2;
            if sf & 0x0f == 5 {
                return Err(Error::Relocation16);
            }
            let (kind, has_target_offset) = match (sf, tf) {
                (0x07, 0x10) => (FixupKind::Offset32, true),
                (0x02, 0x00) => (FixupKind::Selector16, false),
                _ => return Err(Error::RelocationUnsupported),
            };
            let src = u16le(data, cur)? as usize;
            cur += 2;
            let target = *span(data, cur, 1)?.first().ok_or(Error::Truncated)? as usize;
            cur += 1;
            let target_off = if has_target_offset {
                let value = u32le(data, cur)?;
                cur += 4;
                value
            } else {
                0
            };
            if cur > fr + end {
                return Err(Error::Bounds);
            }
            let source_page = &plan.pages[pi];
            let signed = if src >= 0x8000 {
                src as i32 - 0x10000
            } else {
                src as i32
            };
            let effective = (source_page.object_offset as i64) + (signed as i64);
            let width = kind.width();
            if kind == FixupKind::Offset32
                && signed >= 0
                && signed as u32 + width > source_page.logical_len
            {
                upper_page_crossings += 1;
            }
            if effective < 0
                || effective as u64 + width as u64
                    > plan.objects[source_page.object as usize - 1].size as u64
            {
                return Err(Error::RelocationBounds);
            }
            if target == 0
                || target > object_count
                || (has_target_offset && target_off > plan.objects[target - 1].size)
            {
                return Err(Error::RelocationTarget);
            }
            if plan.fixup_record_count == MAX_FIXUPS {
                return Err(Error::Capacity);
            }
            plan.fixup_record_count += 1;
            let fx = Fixup {
                kind,
                source_object: source_page.object,
                source_offset: effective as u32,
                target_object: target as u8,
                target_offset: target_off,
                logical_page: (pi + 1) as u8,
                page_object_offset: source_page.object_offset,
                source_offset_signed: signed,
                page_len: source_page.logical_len,
            };
            if let Some(prior) = plan.fixups[..plan.fixup_count].iter().find(|p| {
                p.source_object == fx.source_object
                    && p.source_offset < fx.source_offset + fx.kind.width()
                    && fx.source_offset < p.source_offset + p.kind.width()
            }) {
                let (first, second) = if prior.logical_page < fx.logical_page {
                    (*prior, fx)
                } else {
                    (fx, *prior)
                };
                let split_pair = prior.kind == FixupKind::Offset32
                    && fx.kind == FixupKind::Offset32
                    && prior.source_offset == fx.source_offset
                    && prior.target_object == fx.target_object
                    && prior.target_offset == fx.target_offset
                    && first.logical_page.checked_add(1) == Some(second.logical_page)
                    && first.page_object_offset + first.page_len == second.page_object_offset
                    && first.source_offset_signed >= 0
                    && first.source_offset_signed as u32 + 4 > first.page_len
                    && second.source_offset_signed < 0;
                if !split_pair {
                    return Err(Error::RelocationOverlap);
                }
                verified_page_pairs += 1;
            }
            if !plan.fixups[..plan.fixup_count].iter().any(|p| {
                p.source_object == fx.source_object
                    && p.source_offset == fx.source_offset
                    && p.kind == fx.kind
            }) {
                plan.fixups[plan.fixup_count] = fx;
                plan.fixup_count += 1;
            }
        }
    }
    if offsets[0..4] != [0, 0, 0, 0] || previous as u32 != u32le(data, fp + num_pages * 4)? {
        return Err(Error::Bounds);
    }
    if upper_page_crossings != verified_page_pairs {
        return Err(Error::RelocationOverlap);
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    const FIXTURE: &[u8] = include_bytes!("../../../../../../specimens/retro-r10/synthetic.le");
    const GUI18_FIXTURE: &[u8] =
        include_bytes!("../../../../../../specimens/retro-gui18/synthetic.le");
    #[test]
    fn parses_bounded_specimen() {
        let p = parse(FIXTURE).unwrap();
        assert_eq!(p.object_count, 2);
        assert_eq!(p.page_count, 4);
        assert_eq!(p.fixup_count, 2);
        assert_eq!(p.fixup_record_count, 3);
        assert_eq!(p.fixups[0].kind, FixupKind::Offset32);
        assert_eq!(p.fixups[0].source_offset, 4094);
        assert_eq!(p.fixups[0].logical_page, 1);
        assert_eq!(p.fixups[0].source_offset_signed, 4094);
        assert_eq!(p.entry_address, IMAGE_BASE);
        assert_eq!(p.initialized_bytes, 8192);
        assert_eq!(p.zero_bytes, 8192);
    }
    #[test]
    fn rejects_truncation() {
        assert_eq!(parse(&FIXTURE[..FIXTURE.len() - 1]), Err(Error::Bounds));
    }
    #[test]
    fn rejects_offset16() {
        let mut b = FIXTURE.to_vec();
        let h = u32::from_le_bytes(b[0x3c..0x40].try_into().unwrap()) as usize;
        let rec = u32::from_le_bytes(b[h + 0x6c..h + 0x70].try_into().unwrap()) as usize + h;
        b[rec] = 5;
        assert_eq!(parse(&b), Err(Error::Relocation16));
    }
    #[test]
    fn rejects_overlap() {
        let mut b = FIXTURE.to_vec();
        let h = u32::from_le_bytes(b[0x3c..0x40].try_into().unwrap()) as usize;
        let ot = u32::from_le_bytes(b[h + 0x40..h + 0x44].try_into().unwrap()) as usize + h;
        let base = u32::from_le_bytes(b[ot + 4..ot + 8].try_into().unwrap());
        b[ot + 24 + 4..ot + 24 + 8].copy_from_slice(&base.to_le_bytes());
        assert_eq!(parse(&b), Err(Error::Overlap));
    }
    #[test]
    fn rejects_unknown_page_type() {
        let mut b = FIXTURE.to_vec();
        let h = u32::from_le_bytes(b[0x3c..0x40].try_into().unwrap()) as usize;
        let pm = u32::from_le_bytes(b[h + 0x48..h + 0x4c].try_into().unwrap()) as usize + h;
        b[pm + 3] = 9;
        assert_eq!(parse(&b), Err(Error::Page));
    }
    #[test]
    fn rejects_non_executable_entry() {
        let mut b = FIXTURE.to_vec();
        let h = u32::from_le_bytes(b[0x3c..0x40].try_into().unwrap()) as usize;
        let ot = u32::from_le_bytes(b[h + 0x40..h + 0x44].try_into().unwrap()) as usize + h;
        b[ot + 8..ot + 12].copy_from_slice(&3u32.to_le_bytes());
        assert_eq!(parse(&b), Err(Error::Entry));
    }
    #[test]
    fn rejects_bad_signature() {
        let mut b = FIXTURE.to_vec();
        b[64] = b'X';
        assert_eq!(parse(&b), Err(Error::Signature));
    }
    #[test]
    fn rejects_source_outside_object() {
        let mut b = FIXTURE.to_vec();
        let h = u32::from_le_bytes(b[0x3c..0x40].try_into().unwrap()) as usize;
        let rec = u32::from_le_bytes(b[h + 0x6c..h + 0x70].try_into().unwrap()) as usize + h;
        b[rec + 2..rec + 4].copy_from_slice(&0x7fffu16.to_le_bytes());
        assert_eq!(parse(&b), Err(Error::RelocationBounds));
    }
    #[test]
    fn rejects_target_outside_object() {
        let mut b = FIXTURE.to_vec();
        let h = u32::from_le_bytes(b[0x3c..0x40].try_into().unwrap()) as usize;
        let rec = u32::from_le_bytes(b[h + 0x6c..h + 0x70].try_into().unwrap()) as usize + h;
        b[rec + 5..rec + 9].copy_from_slice(&0x3000u32.to_le_bytes());
        assert_eq!(parse(&b), Err(Error::RelocationTarget));
    }
    #[test]
    fn rejects_allocation_limit() {
        let mut b = FIXTURE.to_vec();
        let h = u32::from_le_bytes(b[0x3c..0x40].try_into().unwrap()) as usize;
        let ot = u32::from_le_bytes(b[h + 0x40..h + 0x44].try_into().unwrap()) as usize + h;
        b[ot..ot + 4].copy_from_slice(&0x10000u32.to_le_bytes());
        assert_eq!(parse(&b), Err(Error::Capacity));
    }

    #[test]
    fn parses_gui18_cross_page_offset32_and_selector16() {
        let p = parse(GUI18_FIXTURE).unwrap();
        assert_eq!(p.object_count, 2);
        assert_eq!(p.page_count, 4);
        assert_eq!(p.fixup_record_count, 3);
        assert_eq!(p.fixup_count, 2);
        assert_eq!(p.initialized_bytes, 12288);
        assert_eq!(p.zero_bytes, 4096);
        let pointer = p.fixups[..p.fixup_count]
            .iter()
            .find(|f| f.kind == FixupKind::Offset32)
            .unwrap();
        assert_eq!((pointer.source_object, pointer.source_offset), (1, 4094));
        assert_eq!((pointer.target_object, pointer.target_offset), (2, 8));
        let selector = p.fixups[..p.fixup_count]
            .iter()
            .find(|f| f.kind == FixupKind::Selector16)
            .unwrap();
        assert_eq!((selector.source_object, selector.source_offset), (1, 1));
        assert_eq!(selector.target_object, 2);
        assert_eq!(selector.target_offset, 0);
    }

    #[test]
    fn rejects_missing_or_conflicting_cross_page_continuation() {
        let mut missing = GUI18_FIXTURE.to_vec();
        let h = u32::from_le_bytes(missing[0x3c..0x40].try_into().unwrap()) as usize;
        let fixpage =
            h + u32::from_le_bytes(missing[h + 0x68..h + 0x6c].try_into().unwrap()) as usize;
        let fixrec =
            h + u32::from_le_bytes(missing[h + 0x6c..h + 0x70].try_into().unwrap()) as usize;
        let second_page_start =
            u32::from_le_bytes(missing[fixpage + 4..fixpage + 8].try_into().unwrap()) as usize;
        for index in 2..=4 {
            missing[fixpage + index * 4..fixpage + index * 4 + 4]
                .copy_from_slice(&(second_page_start as u32).to_le_bytes());
        }
        missing[h + 0x30..h + 0x34].copy_from_slice(&34u32.to_le_bytes());
        assert_eq!(parse(&missing), Err(Error::RelocationOverlap));

        let mut conflicting = GUI18_FIXTURE.to_vec();
        conflicting[fixrec + second_page_start + 5..fixrec + second_page_start + 9]
            .copy_from_slice(&12u32.to_le_bytes());
        assert_eq!(parse(&conflicting), Err(Error::RelocationOverlap));
    }

    #[test]
    fn rejects_selector_target_outside_object_table() {
        let mut b = GUI18_FIXTURE.to_vec();
        let h = u32::from_le_bytes(b[0x3c..0x40].try_into().unwrap()) as usize;
        let rec = h + u32::from_le_bytes(b[h + 0x6c..h + 0x70].try_into().unwrap()) as usize;
        b[rec + 4] = 3;
        assert_eq!(parse(&b), Err(Error::RelocationTarget));
    }
}
