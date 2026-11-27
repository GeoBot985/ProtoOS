//! Isolated R10 LE image mapping experiment. It never transfers control to the image.
pub mod le32;

use crate::{
    arch::x86_64::{memory, paging},
    frames::{Lease, PAGE_SIZE},
};
use le32::{
    IMAGE_BASE, MAX_FIXUPS, MAX_IMAGE_BYTES, MAX_OBJECTS, MAX_PAGES, OBJECT_SLOT_BYTES,
    PAGE_SIZE as LE_PAGE, Plan,
};

const PRESENT: u64 = 1;
const WRITABLE: u64 = 2;
const USER: u64 = 4;
const NX: u64 = 1 << 63;
#[repr(C, align(4096))]
struct Table([u64; 512]);
static mut ROOT: Table = Table([0; 512]);
static mut PDPT: Table = Table([0; 512]);
static mut PD: Table = Table([0; 512]);
static mut PT: Table = Table([0; 512]);
static mut STAGING: [[u8; MAX_IMAGE_BYTES]; MAX_OBJECTS] = [[0; MAX_IMAGE_BYTES]; MAX_OBJECTS];

pub fn run(kernel_root: u64) -> ! {
    crate::serial::line("R10|START");
    let input = match unsafe { super::m04::read_r3_payload() } {
        Ok(bytes) => bytes,
        Err(_) => fail("fw_cfg test image unavailable"),
    };
    crate::serial::hex("R10|INPUT|BYTES|", input.len() as u64);
    let plan = match le32::parse(input) {
        Ok(p) => p,
        Err(e) => reject(e),
    };
    crate::serial::line("R10|LE|SUPPORTED-SUBSET|PASS");
    crate::serial::hex("R10|OBJECTS|COUNT|", plan.object_count as u64);
    crate::serial::hex(
        "R10|RESOURCE|STAGING-BYTES|",
        core::mem::size_of::<[[u8; MAX_IMAGE_BYTES]; MAX_OBJECTS]>() as u64,
    );
    crate::serial::hex("R10|PAGES|COUNT|", plan.page_count as u64);
    crate::serial::hex("R10|FIXUPS|COUNT|", plan.fixup_count as u64);

    // All fallible address translation for the private root is completed
    // before acquiring image frames, so a table setup error cannot leak them.
    let root = unsafe { core::ptr::addr_of_mut!(ROOT.0).cast::<u64>() };
    let pdpt = unsafe { core::ptr::addr_of_mut!(PDPT.0).cast::<u64>() };
    let pd = unsafe { core::ptr::addr_of_mut!(PD.0).cast::<u64>() };
    let pt = unsafe { core::ptr::addr_of_mut!(PT.0).cast::<u64>() };
    for t in [root, pdpt, pd, pt] {
        unsafe { core::ptr::write_bytes(t, 0, 512) }
    }
    let table_phys = [
        physical(core::ptr::addr_of!(ROOT) as u64),
        physical(core::ptr::addr_of!(PDPT) as u64),
        physical(core::ptr::addr_of!(PD) as u64),
        physical(core::ptr::addr_of!(PT) as u64),
    ];
    paging::seed_supervisor_entries(root);
    unsafe {
        root.write_volatile(table_phys[1] | PRESENT | WRITABLE | USER);
        pdpt.add(1)
            .write_volatile(table_phys[2] | PRESENT | WRITABLE | USER);
        pd.write_volatile(table_phys[3] | PRESENT | WRITABLE | USER);
    }
    let root_phys = table_phys[0];

    let before = memory::counts();
    let mut leases: [Option<Lease>; MAX_PAGES] = [None; MAX_PAGES];
    for i in 0..plan.page_count {
        let lease = match memory::acquire(1) {
            Ok((l, _, _)) => l,
            Err(_) => {
                cleanup(&leases, kernel_root);
                fail("bounded image frame acquisition failed")
            }
        };
        leases[i] = Some(lease);
    }
    crate::serial::line("R10|OBJECTS|ALLOCATED|PASS");
    unsafe {
        core::ptr::write_bytes(
            core::ptr::addr_of_mut!(STAGING).cast::<u8>(),
            0,
            core::mem::size_of::<[[u8; MAX_IMAGE_BYTES]; MAX_OBJECTS]>(),
        )
    };
    for page in &plan.pages[..plan.page_count] {
        if page.initialized_len == 0 {
            continue;
        }
        let start = page.file_offset as usize;
        let end = match start.checked_add(page.initialized_len as usize) {
            Some(v) => v,
            None => {
                cleanup(&leases, kernel_root);
                fail("page source overflow")
            }
        };
        let source = match input.get(start..end) {
            Some(v) => v,
            None => {
                cleanup(&leases, kernel_root);
                fail("page source out of bounds after plan")
            }
        };
        let obj = page.object as usize - 1;
        let target = page.object_offset as usize;
        unsafe {
            core::ptr::copy_nonoverlapping(
                source.as_ptr(),
                core::ptr::addr_of_mut!(STAGING[obj])
                    .cast::<u8>()
                    .add(target),
                source.len(),
            )
        };
    }
    crate::serial::line("R10|COPY|INITIALIZED|PASS");
    if plan.initialized_bytes != 8192 || plan.zero_bytes != 8192 {
        cleanup(&leases, kernel_root);
        fail("specimen initialized/zero counts differ")
    }
    for page in &plan.pages[..plan.page_count] {
        let obj = page.object as usize - 1;
        let start = page.object_offset as usize;
        let end = start + page.logical_len as usize;
        let bytes = unsafe {
            core::slice::from_raw_parts(
                core::ptr::addr_of!(STAGING[obj]).cast::<u8>().add(start),
                page.logical_len as usize,
            )
        };
        if page.kind == 3 || page.initialized_len < page.logical_len {
            if bytes[page.initialized_len as usize..]
                .iter()
                .any(|b| *b != 0)
            {
                cleanup(&leases, kernel_root);
                fail("LE zero-fill mismatch")
            }
        }
        if end > MAX_IMAGE_BYTES {
            cleanup(&leases, kernel_root);
            fail("object staging bounds exceeded")
        }
    }
    crate::serial::hex(
        "R10|MEMORY|INITIALIZED-BYTES|",
        plan.initialized_bytes as u64,
    );
    crate::serial::hex("R10|MEMORY|ZERO-BYTES|", plan.zero_bytes as u64);
    crate::serial::line("R10|ZERO-FILL|PASS");

    // Parser has validated every fixup and overlap before the first patch.
    let mut patches = [(0u8, 0u32, 0u32); MAX_FIXUPS];
    let mut patch_count = 0usize;
    for f in &plan.fixups[..plan.fixup_count] {
        let runtime = IMAGE_BASE
            .checked_add(
                (f.target_object as u32 - 1)
                    .checked_mul(OBJECT_SLOT_BYTES)
                    .unwrap_or(u32::MAX),
            )
            .and_then(|b| b.checked_add(f.target_offset));
        let value = match runtime {
            Some(v) => v,
            None => {
                cleanup(&leases, kernel_root);
                fail("relocation address overflow")
            }
        };
        patches[patch_count] = (f.source_object, f.source_offset, value);
        patch_count += 1;
    }
    for &(obj, off, value) in &patches[..patch_count] {
        let start = off as usize;
        let bytes = value.to_le_bytes();
        unsafe {
            core::ptr::copy_nonoverlapping(
                bytes.as_ptr(),
                core::ptr::addr_of_mut!(STAGING[obj as usize - 1])
                    .cast::<u8>()
                    .add(start),
                4,
            )
        }
    }
    crate::serial::line("R10|RELOCATIONS|APPLIED|PASS");

    for i in 0..plan.page_count {
        let page = plan.pages[i];
        let object = &plan.objects[page.object as usize - 1];
        let va = IMAGE_BASE + ((page.object as u32 - 1) * OBJECT_SLOT_BYTES) + page.object_offset;
        let slot = ((va >> 12) & 0x1ff) as usize;
        let lease = leases[i].unwrap();
        let phys = lease.frame as u64 * PAGE_SIZE;
        let mut pte = phys | PRESENT | USER;
        if object.flags & 2 != 0 {
            pte |= WRITABLE
        }
        if object.flags & 4 == 0 {
            pte |= NX
        }
        let obj_idx = page.object as usize - 1;
        let off = page.object_offset as usize;
        let bytes = unsafe {
            core::slice::from_raw_parts(
                core::ptr::addr_of!(STAGING[obj_idx]).cast::<u8>().add(off),
                page.logical_len as usize,
            )
        };
        if unsafe { paging::copy_to_physical(phys, bytes) }.is_err() {
            cleanup(&leases, kernel_root);
            fail("leased frame copy failed")
        }
        unsafe { pt.add(slot).write_volatile(pte) };
        if memory::mark_mapped(lease, true).is_err() {
            cleanup(&leases, kernel_root);
            fail("frame mapping ownership update failed")
        }
        crate::serial::hex("R10|MAP|VIRTUAL|", va as u64);
        crate::serial::hex("R10|MAP|LEAF-PTE|", pte);
    }
    if cfg!(feature = "r10-fail-after-acquire") {
        cleanup(&leases, kernel_root);
        if memory::counts() != before {
            fail("injected mapped-image cleanup leaked frames")
        }
        crate::serial::line("R10|NEGATIVE|CLEANUP|NO-LEAK|PASS");
        crate::serial::line("R10|RESULT|PASS");
        crate::exit_qemu(0x10)
    }
    if !permissions_valid(root, pdpt, pd, pt, &plan, &leases) {
        cleanup(&leases, kernel_root);
        fail("final effective user mapping permissions invalid")
    }
    crate::serial::line("R10|MAPPING|PRIVATE-USER-RANGE|PASS");
    crate::serial::line("R10|PERMISSIONS|CODE-RX-DATA-RW-NX|PASS");
    paging::activate(root_phys);
    let entry = plan.entry_address as *const u8;
    let entry_ok = unsafe { core::slice::from_raw_parts(entry, 8) } == b"R10-NOEX";
    let mut relocated = patch_count == 2
        && patches[..patch_count].contains(&(1, 4094, IMAGE_BASE + OBJECT_SLOT_BYTES + 8))
        && patches[..patch_count].contains(&(2, 20, IMAGE_BASE + OBJECT_SLOT_BYTES + 40));
    for &(obj, off, value) in &patches[..patch_count] {
        let va = IMAGE_BASE + ((obj as u32 - 1) * OBJECT_SLOT_BYTES) + off;
        let bytes = va as *const u8;
        let actual = unsafe {
            u32::from_le_bytes([
                core::ptr::read_volatile(bytes),
                core::ptr::read_volatile(bytes.add(1)),
                core::ptr::read_volatile(bytes.add(2)),
                core::ptr::read_volatile(bytes.add(3)),
            ])
        };
        if actual != value {
            relocated = false
        }
    }
    let zero_va = IMAGE_BASE + OBJECT_SLOT_BYTES + LE_PAGE as u32;
    let zero_ok = unsafe { core::slice::from_raw_parts(zero_va as *const u8, LE_PAGE) }
        .iter()
        .all(|b| *b == 0);
    paging::activate(kernel_root);
    if !entry_ok || !relocated || !zero_ok {
        cleanup(&leases, kernel_root);
        fail("mapped image content verification failed")
    }
    crate::serial::line("R10|RELOCATIONS|VERIFIED|PASS");
    crate::serial::line("R10|ENTRY|VALIDATED-NOT-EXECUTED|PASS");
    crate::serial::line("R10|APP|EXECUTION|NOT-STARTED");
    cleanup(&leases, kernel_root);
    if memory::counts() != before {
        fail("successful image cleanup accounting mismatch")
    }
    crate::serial::line("R10|CLEANUP|NO-LEAK|PASS");
    crate::serial::line("R10|RESULT|PASS");
    crate::exit_qemu(0x10)
}

fn permissions_valid(
    root: *mut u64,
    pdpt: *mut u64,
    pd: *mut u64,
    pt: *mut u64,
    plan: &Plan,
    leases: &[Option<Lease>; MAX_PAGES],
) -> bool {
    if unsafe {
        root.read_volatile() & (PRESENT | WRITABLE | USER) != PRESENT | WRITABLE | USER
            || root.add(2).read_volatile() & USER != 0
            || root.add(128).read_volatile() & USER != 0
            || pdpt.add(1).read_volatile() & (PRESENT | WRITABLE | USER)
                != PRESENT | WRITABLE | USER
            || pd.read_volatile() & (PRESENT | WRITABLE | USER) != PRESENT | WRITABLE | USER
    } {
        return false;
    }
    for i in 0..plan.page_count {
        let page = plan.pages[i];
        let obj = plan.objects[page.object as usize - 1];
        let va = IMAGE_BASE + ((page.object as u32 - 1) * OBJECT_SLOT_BYTES) + page.object_offset;
        let p = unsafe { pt.add(((va >> 12) & 0x1ff) as usize).read_volatile() };
        if p & PRESENT == 0
            || p & USER == 0
            || p & 0x000f_ffff_ffff_f000 != leases[i].unwrap().frame as u64 * PAGE_SIZE
            || ((p & WRITABLE != 0) != (obj.flags & 2 != 0))
            || ((p & NX == 0) != (obj.flags & 4 != 0))
        {
            return false;
        }
    }
    (0..512).all(|i| {
        [0usize, 1, 16, 17].contains(&i) || unsafe { pt.add(i).read_volatile() } & PRESENT == 0
    })
}
fn cleanup(leases: &[Option<Lease>; MAX_PAGES], kernel_root: u64) {
    let pt = unsafe { core::ptr::addr_of_mut!(PT.0).cast::<u64>() };
    paging::activate(kernel_root);
    unsafe { core::ptr::write_bytes(pt, 0, 512) };
    for item in leases.iter() {
        if let Some(l) = item {
            let _ = memory::mark_mapped(*l, false);
            let _ = memory::release(*l);
        }
    }
}
fn physical(va: u64) -> u64 {
    match paging::physical_address(va) {
        Ok(p) => p & !0xfff,
        Err(_) => fail("R10 table has no physical mapping"),
    }
}
fn reject(e: le32::Error) -> ! {
    let text = match e {
        le32::Error::Truncated => "TRUNCATED",
        le32::Error::Signature => "SIGNATURE",
        le32::Error::UnsupportedHeader => "HEADER",
        le32::Error::UnsupportedFeature => "UNSUPPORTED-FEATURE",
        le32::Error::Capacity => "LIMIT",
        le32::Error::Bounds => "BOUNDS",
        le32::Error::Overflow => "OVERFLOW",
        le32::Error::Object => "OBJECT",
        le32::Error::Overlap => "OVERLAP",
        le32::Error::Page => "PAGE",
        le32::Error::Entry => "ENTRY",
        le32::Error::Relocation16 => "OFFSET16-UNSUPPORTED",
        le32::Error::RelocationUnsupported => "RELOCATION-UNSUPPORTED",
        le32::Error::RelocationTarget => "RELOCATION-TARGET",
        le32::Error::RelocationBounds => "RELOCATION-DESTINATION",
        le32::Error::RelocationOverlap => "RELOCATION-OVERLAP",
    };
    crate::serial::line("R10|IMAGE|REJECTED");
    crate::serial::line(match text {
        "SIGNATURE" => "R10|ERROR|SIGNATURE",
        "TRUNCATED" => "R10|ERROR|TRUNCATED",
        "HEADER" => "R10|ERROR|HEADER",
        "UNSUPPORTED-FEATURE" => "R10|ERROR|UNSUPPORTED-FEATURE",
        "LIMIT" => "R10|ERROR|LIMIT",
        "BOUNDS" => "R10|ERROR|BOUNDS",
        "OVERFLOW" => "R10|ERROR|OVERFLOW",
        "OBJECT" => "R10|ERROR|OBJECT",
        "OVERLAP" => "R10|ERROR|OVERLAP",
        "PAGE" => "R10|ERROR|PAGE",
        "ENTRY" => "R10|ERROR|ENTRY",
        "OFFSET16-UNSUPPORTED" => "R10|ERROR|OFFSET16-UNSUPPORTED",
        "RELOCATION-UNSUPPORTED" => "R10|ERROR|RELOCATION-UNSUPPORTED",
        "RELOCATION-TARGET" => "R10|ERROR|RELOCATION-TARGET",
        "RELOCATION-DESTINATION" => "R10|ERROR|RELOCATION-DESTINATION",
        _ => "R10|ERROR|RELOCATION-OVERLAP",
    });
    crate::serial::line("R10|REJECT|NO-ALLOCATION|PASS");
    crate::serial::line("R10|RESULT|PASS");
    crate::exit_qemu(0x10)
}
fn fail(_: &'static str) -> ! {
    crate::serial::line("R10|FAIL|VALIDATION");
    crate::exit_qemu(0x11)
}
