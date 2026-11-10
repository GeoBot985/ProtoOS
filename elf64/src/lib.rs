#![no_std]

pub const MAX_FILE: usize = 64 * 1024;
pub const MAX_SEGMENTS: usize = 4;
pub const MAX_LOAD_PAGES: usize = 16;
pub const PAGE: u64 = 4096;
pub const TASK_A_BASE: u64 = 0x0000_0080_0100_0000;
pub const TASK_A_END: u64 = TASK_A_BASE + 0x20_0000;

pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    let mut state = [
        0x6a09e667u32,
        0xbb67ae85,
        0x3c6ef372,
        0xa54ff53a,
        0x510e527f,
        0x9b05688c,
        0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut offset = 0usize;
    while offset + 64 <= bytes.len() {
        compress(&mut state, &bytes[offset..offset + 64]);
        offset += 64;
    }
    let mut tail = [0u8; 128];
    let remaining = &bytes[offset..];
    tail[..remaining.len()].copy_from_slice(remaining);
    tail[remaining.len()] = 0x80;
    let blocks = if remaining.len() < 56 { 1 } else { 2 };
    let bit_length = (bytes.len() as u64).wrapping_mul(8).to_be_bytes();
    let end = blocks * 64;
    tail[end - 8..end].copy_from_slice(&bit_length);
    for block in tail[..end].chunks_exact(64) {
        compress(&mut state, block);
    }
    let mut output = [0u8; 32];
    for (chunk, word) in output.chunks_exact_mut(4).zip(state) {
        chunk.copy_from_slice(&word.to_be_bytes());
    }
    output
}

fn compress(state: &mut [u32; 8], block: &[u8]) {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut w = [0u32; 64];
    for (i, chunk) in block.chunks_exact(4).take(16).enumerate() {
        w[i] = u32::from_be_bytes(chunk.try_into().unwrap());
    }
    for i in 16..64 {
        let x = w[i - 15];
        let y = w[i - 2];
        let s0 = x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3);
        let s1 = y.rotate_right(17) ^ y.rotate_right(19) ^ (y >> 10);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for i in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ (!e & g);
        let t1 = h
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(K[i])
            .wrapping_add(w[i]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let t2 = s0.wrapping_add(maj);
        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = b;
        b = a;
        a = t1.wrapping_add(t2);
    }
    for (slot, value) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
        *slot = slot.wrapping_add(value);
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    Truncated,
    TooLarge,
    Header,
    Unsupported,
    Bounds,
    Layout,
    Overlap,
    Permissions,
    Entry,
    Capacity,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Segment {
    pub offset: u64,
    pub vaddr: u64,
    pub filesz: u64,
    pub memsz: u64,
    pub flags: u32,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Plan {
    pub entry: u64,
    pub segments: [Segment; MAX_SEGMENTS],
    pub segment_count: usize,
    pub page_count: usize,
}
const EMPTY: Segment = Segment {
    offset: 0,
    vaddr: 0,
    filesz: 0,
    memsz: 0,
    flags: 0,
};

fn u16le(b: &[u8], o: usize) -> Result<u16, Error> {
    let s = b.get(o..o + 2).ok_or(Error::Truncated)?;
    Ok(u16::from_le_bytes([s[0], s[1]]))
}
fn u32le(b: &[u8], o: usize) -> Result<u32, Error> {
    let s = b.get(o..o + 4).ok_or(Error::Truncated)?;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}
fn u64le(b: &[u8], o: usize) -> Result<u64, Error> {
    let s = b.get(o..o + 8).ok_or(Error::Truncated)?;
    Ok(u64::from_le_bytes(
        s.try_into().map_err(|_| Error::Truncated)?,
    ))
}
fn range_end(start: u64, len: u64) -> Result<u64, Error> {
    start.checked_add(len).ok_or(Error::Bounds)
}

/// Parse the bounded fixed-address ELF64 subset used by M-04. Section tables are ignored.
pub fn parse(bytes: &[u8]) -> Result<Plan, Error> {
    if bytes.len() > MAX_FILE {
        return Err(Error::TooLarge);
    }
    if bytes.len() < 64 {
        return Err(Error::Truncated);
    }
    if &bytes[..4] != b"\x7fELF" {
        return Err(Error::Header);
    }
    if bytes[4] != 2 || bytes[5] != 1 || bytes[6] != 1 {
        return Err(Error::Unsupported);
    }
    if u16le(bytes, 16)? != 2 || u16le(bytes, 18)? != 62 || u32le(bytes, 20)? != 1 {
        return Err(Error::Unsupported);
    }
    if u16le(bytes, 52)? != 64 {
        return Err(Error::Header);
    }
    let entry = u64le(bytes, 24)?;
    let phoff = usize::try_from(u64le(bytes, 32)?).map_err(|_| Error::Bounds)?;
    let phentsize = u16le(bytes, 54)? as usize;
    let phnum = u16le(bytes, 56)? as usize;
    if phentsize != 56 || phnum == 0 || phnum > 32 {
        return Err(Error::Header);
    }
    let table_len = phentsize.checked_mul(phnum).ok_or(Error::Bounds)?;
    let table_end = phoff.checked_add(table_len).ok_or(Error::Bounds)?;
    if phoff < 64 || table_end > bytes.len() {
        return Err(Error::Bounds);
    }
    let mut plan = Plan {
        entry,
        segments: [EMPTY; MAX_SEGMENTS],
        segment_count: 0,
        page_count: 0,
    };
    let mut page_ranges = [(0u64, 0u64); MAX_SEGMENTS];
    let mut entry_matches = 0;
    for n in 0..phnum {
        let p = phoff + n * phentsize;
        let kind = u32le(bytes, p)?;
        if kind == 0 {
            continue;
        }
        if kind == 0x6474_e551 {
            let flags = u32le(bytes, p + 4)?;
            if flags & !7 != 0 || flags & 1 != 0 {
                return Err(Error::Permissions);
            }
            continue;
        }
        if kind != 1 {
            return Err(Error::Unsupported);
        }
        if plan.segment_count == MAX_SEGMENTS {
            return Err(Error::Capacity);
        }
        let flags = u32le(bytes, p + 4)?;
        let offset = u64le(bytes, p + 8)?;
        let vaddr = u64le(bytes, p + 16)?;
        let filesz = u64le(bytes, p + 32)?;
        let memsz = u64le(bytes, p + 40)?;
        let align = u64le(bytes, p + 48)?;
        if flags & !7 != 0 || flags & 3 == 3 {
            return Err(Error::Permissions);
        }
        if memsz == 0 || filesz > memsz {
            return Err(Error::Layout);
        }
        let file_end = range_end(offset, filesz)?;
        if file_end > bytes.len() as u64 {
            return Err(Error::Bounds);
        }
        let mem_end = range_end(vaddr, memsz)?;
        if offset % PAGE != 0
            || vaddr % PAGE != 0
            || (align != PAGE && align != 1)
            || (align > 1 && offset % align != vaddr % align)
        {
            return Err(Error::Layout);
        }
        let page_end = mem_end.checked_add(PAGE - 1).ok_or(Error::Bounds)? & !(PAGE - 1);
        if vaddr < TASK_A_BASE || mem_end > TASK_A_END - 2 * PAGE || page_end <= vaddr {
            return Err(Error::Layout);
        }
        let page_start = vaddr & !(PAGE - 1);
        let pages = ((page_end - page_start) / PAGE) as usize;
        if pages == 0 {
            return Err(Error::Layout);
        }
        for &(s, e) in &page_ranges[..plan.segment_count] {
            if page_start < e && s < page_end {
                return Err(Error::Overlap);
            }
        }
        plan.page_count = plan.page_count.checked_add(pages).ok_or(Error::Capacity)?;
        if plan.page_count > MAX_LOAD_PAGES {
            return Err(Error::Capacity);
        }
        if flags & 1 != 0 && entry >= vaddr && entry < range_end(vaddr, filesz)? {
            entry_matches += 1
        }
        plan.segments[plan.segment_count] = Segment {
            offset,
            vaddr,
            filesz,
            memsz,
            flags,
        };
        page_ranges[plan.segment_count] = (page_start, page_end);
        plan.segment_count += 1;
    }
    if plan.segment_count == 0 {
        return Err(Error::Layout);
    }
    if entry < TASK_A_BASE || entry >= TASK_A_END || entry_matches != 1 {
        return Err(Error::Entry);
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::vec;
    use std::vec::Vec;
    fn fixture() -> Vec<u8> {
        let mut b = vec![0u8; 0x2000];
        b[..16].copy_from_slice(b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0");
        b[16..18].copy_from_slice(&2u16.to_le_bytes());
        b[18..20].copy_from_slice(&62u16.to_le_bytes());
        b[20..24].copy_from_slice(&1u32.to_le_bytes());
        b[24..32].copy_from_slice(&(TASK_A_BASE + 0x1000).to_le_bytes());
        b[32..40].copy_from_slice(&64u64.to_le_bytes());
        b[52..54].copy_from_slice(&64u16.to_le_bytes());
        b[54..56].copy_from_slice(&56u16.to_le_bytes());
        b[56..58].copy_from_slice(&1u16.to_le_bytes());
        let p = 64;
        b[p..p + 4].copy_from_slice(&1u32.to_le_bytes());
        b[p + 4..p + 8].copy_from_slice(&5u32.to_le_bytes());
        b[p + 8..p + 16].copy_from_slice(&0x1000u64.to_le_bytes());
        b[p + 16..p + 24].copy_from_slice(&(TASK_A_BASE + 0x1000).to_le_bytes());
        b[p + 32..p + 40].copy_from_slice(&16u64.to_le_bytes());
        b[p + 40..p + 48].copy_from_slice(&4096u64.to_le_bytes());
        b[p + 48..p + 56].copy_from_slice(&4096u64.to_le_bytes());
        b
    }
    fn put16(b: &mut [u8], o: usize, v: u16) {
        b[o..o + 2].copy_from_slice(&v.to_le_bytes());
    }
    fn put32(b: &mut [u8], o: usize, v: u32) {
        b[o..o + 4].copy_from_slice(&v.to_le_bytes());
    }
    fn put64(b: &mut [u8], o: usize, v: u64) {
        b[o..o + 8].copy_from_slice(&v.to_le_bytes());
    }
    #[test]
    fn accepts_simple_exec() {
        let p = parse(&fixture()).unwrap();
        assert_eq!(p.entry, TASK_A_BASE + 0x1000);
        assert_eq!(p.page_count, 1);
    }
    #[test]
    fn sha256_known_vectors() {
        assert_eq!(
            sha256(b""),
            [
                0xe3, 0xb0, 0xc4, 0x42, 0x98, 0xfc, 0x1c, 0x14, 0x9a, 0xfb, 0xf4, 0xc8, 0x99, 0x6f,
                0xb9, 0x24, 0x27, 0xae, 0x41, 0xe4, 0x64, 0x9b, 0x93, 0x4c, 0xa4, 0x95, 0x99, 0x1b,
                0x78, 0x52, 0xb8, 0x55
            ]
        );
        assert_eq!(
            sha256(b"abc"),
            [
                0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae,
                0x22, 0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61,
                0xf2, 0x00, 0x15, 0xad
            ]
        );
    }
    #[test]
    fn rejects_truncated_header() {
        assert_eq!(parse(&[0; 8]), Err(Error::Truncated));
    }
    #[test]
    fn rejects_bad_magic() {
        let mut b = fixture();
        b[0] = 0;
        assert_eq!(parse(&b), Err(Error::Header));
    }
    #[test]
    fn rejects_bad_machine() {
        let mut b = fixture();
        b[18] = 3;
        assert_eq!(parse(&b), Err(Error::Unsupported));
    }
    #[test]
    fn rejects_out_of_file_segment() {
        let mut b = fixture();
        b[64 + 8..64 + 16].copy_from_slice(&0x1fffu64.to_le_bytes());
        assert_eq!(parse(&b), Err(Error::Bounds));
    }
    #[test]
    fn rejects_wx() {
        let mut b = fixture();
        b[64 + 4..64 + 8].copy_from_slice(&7u32.to_le_bytes());
        assert_eq!(parse(&b), Err(Error::Permissions));
    }
    #[test]
    fn rejects_wrong_class() {
        let mut b = fixture();
        b[4] = 1;
        assert_eq!(parse(&b), Err(Error::Unsupported));
    }
    #[test]
    fn rejects_wrong_endianness() {
        let mut b = fixture();
        b[5] = 2;
        assert_eq!(parse(&b), Err(Error::Unsupported));
    }
    #[test]
    fn rejects_ident_version() {
        let mut b = fixture();
        b[6] = 0;
        assert_eq!(parse(&b), Err(Error::Unsupported));
    }
    #[test]
    fn rejects_non_exec_type() {
        let mut b = fixture();
        put16(&mut b, 16, 3);
        assert_eq!(parse(&b), Err(Error::Unsupported));
    }
    #[test]
    fn rejects_bad_header_size() {
        let mut b = fixture();
        put16(&mut b, 52, 63);
        assert_eq!(parse(&b), Err(Error::Header));
    }
    #[test]
    fn rejects_bad_phdr_size() {
        let mut b = fixture();
        put16(&mut b, 54, 48);
        assert_eq!(parse(&b), Err(Error::Header));
    }
    #[test]
    fn rejects_phdr_table_outside_input() {
        let mut b = fixture();
        put64(&mut b, 32, u64::MAX - 7);
        assert_eq!(parse(&b), Err(Error::Bounds));
    }
    #[test]
    fn rejects_excess_phdr_count() {
        let mut b = fixture();
        put16(&mut b, 56, 33);
        assert_eq!(parse(&b), Err(Error::Header));
    }
    #[test]
    fn rejects_file_larger_than_limit() {
        let mut b = fixture();
        b.resize(MAX_FILE + 1, 0);
        assert_eq!(parse(&b), Err(Error::TooLarge));
    }
    #[test]
    fn rejects_filesz_larger_than_memsz() {
        let mut b = fixture();
        put64(&mut b, 64 + 40, 8);
        assert_eq!(parse(&b), Err(Error::Layout));
    }
    #[test]
    fn accepts_zero_file_backed_bss_segment() {
        let mut b = fixture();
        put16(&mut b, 56, 2);
        let p = 64 + 56;
        put32(&mut b, p, 1);
        put32(&mut b, p + 4, 6);
        put64(&mut b, p + 8, 0x2000);
        put64(&mut b, p + 16, TASK_A_BASE + 0x2000);
        put64(&mut b, p + 32, 0);
        put64(&mut b, p + 40, 8);
        put64(&mut b, p + 48, PAGE);
        let plan = parse(&b).unwrap();
        assert_eq!(plan.segment_count, 2);
        assert_eq!(plan.page_count, 2);
        assert_eq!(plan.segments[1].filesz, 0);
        assert_eq!(plan.segments[1].memsz, 8);
    }
    #[test]
    fn rejects_empty_load_segment() {
        let mut b = fixture();
        put64(&mut b, 64 + 40, 0);
        assert_eq!(parse(&b), Err(Error::Layout));
    }
    #[test]
    fn rejects_unsupported_alignment() {
        let mut b = fixture();
        put64(&mut b, 64 + 48, 2048);
        assert_eq!(parse(&b), Err(Error::Layout));
    }
    #[test]
    fn rejects_segment_vaddr_overflow() {
        let mut b = fixture();
        put64(&mut b, 64 + 16, u64::MAX - 4095);
        assert_eq!(parse(&b), Err(Error::Bounds));
    }
    #[test]
    fn rejects_segment_outside_task_window() {
        let mut b = fixture();
        put64(&mut b, 64 + 16, TASK_A_END);
        assert_eq!(parse(&b), Err(Error::Layout));
    }
    #[test]
    fn rejects_non_file_backed_entry() {
        let mut b = fixture();
        put64(&mut b, 24, TASK_A_BASE + 0x1100);
        assert_eq!(parse(&b), Err(Error::Entry));
    }
    #[test]
    fn ignores_section_metadata() {
        let mut b = fixture();
        put64(&mut b, 40, u64::MAX);
        put16(&mut b, 58, 1);
        assert!(parse(&b).is_ok());
    }
    #[test]
    fn rejects_interp_header() {
        let mut b = fixture();
        put32(&mut b, 64, 3);
        assert_eq!(parse(&b), Err(Error::Unsupported));
    }
    #[test]
    fn rejects_dynamic_tls_and_phdr_headers() {
        for kind in [2u32, 7, 6] {
            let mut b = fixture();
            put32(&mut b, 64, kind);
            assert_eq!(parse(&b), Err(Error::Unsupported), "program header {kind}");
        }
    }
    #[test]
    fn rejects_file_offset_addition_overflow() {
        let mut b = fixture();
        put64(&mut b, 64 + 8, u64::MAX - 7);
        assert_eq!(parse(&b), Err(Error::Bounds));
    }
    #[test]
    fn rejects_executable_stack() {
        let mut b = fixture();
        put32(&mut b, 64, 0x6474_e551);
        put32(&mut b, 68, 7);
        assert_eq!(parse(&b), Err(Error::Permissions));
    }
    #[test]
    fn rejects_unknown_stack_permission_bits() {
        let mut b = fixture();
        put32(&mut b, 64, 0x6474_e551);
        put32(&mut b, 68, 8);
        assert_eq!(parse(&b), Err(Error::Permissions));
    }
    #[test]
    fn rejects_load_that_overlaps_guard_stack() {
        let mut b = fixture();
        put64(&mut b, 64 + 16, TASK_A_END - 2 * PAGE);
        assert_eq!(parse(&b), Err(Error::Layout));
    }
    #[test]
    fn rejects_overlapping_page_ranges() {
        let mut b = fixture();
        b.resize(0x3000, 0);
        put16(&mut b, 56, 2);
        let p = 64 + 56;
        put32(&mut b, p, 1);
        put32(&mut b, p + 4, 4);
        put64(&mut b, p + 8, 0x2000);
        put64(&mut b, p + 16, TASK_A_BASE + 0x1000);
        put64(&mut b, p + 32, 1);
        put64(&mut b, p + 40, PAGE);
        put64(&mut b, p + 48, PAGE);
        assert_eq!(parse(&b), Err(Error::Overlap));
    }
    #[test]
    fn rejects_more_than_four_load_segments() {
        let mut b = fixture();
        b.resize(0x8000, 0);
        put16(&mut b, 56, 5);
        for i in 1..5 {
            let p = 64 + i * 56;
            put32(&mut b, p, 1);
            put32(&mut b, p + 4, 4);
            put64(&mut b, p + 8, 0x2000 + (i as u64) * PAGE);
            put64(&mut b, p + 16, TASK_A_BASE + 0x2000 + (i as u64) * PAGE);
            put64(&mut b, p + 32, 1);
            put64(&mut b, p + 40, PAGE);
            put64(&mut b, p + 48, PAGE);
        }
        assert_eq!(parse(&b), Err(Error::Capacity));
    }
    #[test]
    fn rejects_more_than_sixteen_pages() {
        let mut b = fixture();
        put64(&mut b, 64 + 40, 17 * PAGE);
        assert_eq!(parse(&b), Err(Error::Capacity));
    }
}
