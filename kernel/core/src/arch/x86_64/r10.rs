//! Isolated R10 LE image mapping experiment. It never transfers control to the image.
pub mod le32;

use crate::{
    arch::x86_64::{memory, paging},
    frames::{Lease, PAGE_SIZE},
};
#[cfg(not(feature = "r11"))]
use le32::PAGE_SIZE as LE_PAGE;
use le32::{
    FixupKind, IMAGE_BASE, MAX_FIXUPS, MAX_IMAGE_BYTES, MAX_OBJECTS, MAX_PAGES, OBJECT_SLOT_BYTES,
    Plan,
};

const PRESENT: u64 = 1;
const WRITABLE: u64 = 2;
const USER: u64 = 4;
const NX: u64 = 1 << 63;
#[repr(C, align(4096))]
struct Table([u64; 512]);
static mut ROOTS: [Table; 2] = [const { Table([0; 512]) }; 2];
static mut PDPTS: [Table; 2] = [const { Table([0; 512]) }; 2];
static mut PDS: [Table; 2] = [const { Table([0; 512]) }; 2];
static mut PTS: [Table; 2] = [const { Table([0; 512]) }; 2];
static mut STAGING: [[u8; MAX_IMAGE_BYTES]; MAX_OBJECTS] = [[0; MAX_IMAGE_BYTES]; MAX_OBJECTS];
#[cfg(feature = "gui22")]
static mut PEER_STAGING: [[u8; MAX_IMAGE_BYTES]; MAX_OBJECTS] = [[0; MAX_IMAGE_BYTES]; MAX_OBJECTS];
const R11_STACK_VA: u32 = IMAGE_BASE + 0x2_0000;
const R11_STACK_SLOT: usize = (R11_STACK_VA >> 12) as usize & 0x1ff;
// Bounded experimental heap in the already-owned 2 MiB R11 user leaf table.
// The backing frames are still acquired on demand from the native allocator.
#[cfg(feature = "r11")]
pub const R11_DYNAMIC_BASE: u32 = IMAGE_BASE + 0x3_0000;
#[cfg(feature = "r11")]
pub const R11_DYNAMIC_END: u32 = IMAGE_BASE + 0x20_0000;

fn context_index() -> usize {
    #[cfg(feature = "gui22")]
    {
        return super::r11::active_context_id();
    }
    #[cfg(not(feature = "gui22"))]
    {
        0
    }
}

fn root_table() -> *mut u64 {
    unsafe {
        core::ptr::addr_of_mut!(ROOTS)
            .cast::<Table>()
            .add(context_index())
            .cast::<u64>()
    }
}
fn pdpt_table() -> *mut u64 {
    unsafe {
        core::ptr::addr_of_mut!(PDPTS)
            .cast::<Table>()
            .add(context_index())
            .cast::<u64>()
    }
}
fn pd_table() -> *mut u64 {
    unsafe {
        core::ptr::addr_of_mut!(PDS)
            .cast::<Table>()
            .add(context_index())
            .cast::<u64>()
    }
}
fn pt_table() -> *mut u64 {
    unsafe {
        core::ptr::addr_of_mut!(PTS)
            .cast::<Table>()
            .add(context_index())
            .cast::<u64>()
    }
}

pub fn run(kernel_root: u64, ramdisk_len: u64) -> ! {
    loop {
        #[cfg(feature = "gui22")]
        {
            static mut EXECUTION_ORDINAL: u8 = 0;
            let ordinal = unsafe {
                let count = &mut *core::ptr::addr_of_mut!(EXECUTION_ORDINAL);
                *count = count.saturating_add(1);
                *count
            };
            if ordinal > 2 {
                crate::serial::line("GUI22|LIFECYCLE|TWO-EXECUTIONS|PASS");
                crate::exit_qemu(0x10)
            }
            if !super::r11::select_context((ordinal - 1) as usize) {
                fail("GUI-22 execution context selection failed")
            }
            crate::serial::hex("GUI22|LIFECYCLE|EXECUTION|", ordinal as u64);
        }
        #[cfg(not(feature = "r11"))]
        crate::serial::line("R10|START");
        #[cfg(feature = "r11")]
        crate::serial::line("R11|START");
        let input = match unsafe { super::m04::read_r3_payload() } {
            Ok(bytes) => bytes,
            Err(_) => fail("fw_cfg test image unavailable"),
        };
        #[cfg(not(feature = "r11"))]
        crate::serial::hex("R10|INPUT|BYTES|", input.len() as u64);
        #[cfg(feature = "r11")]
        crate::serial::hex("R11|INPUT|BYTES|", input.len() as u64);
        let plan = match le32::parse(input) {
            Ok(p) => p,
            Err(e) => reject(e),
        };
        #[cfg(not(feature = "r11"))]
        crate::serial::line("R10|LE|SUPPORTED-SUBSET|PASS");
        #[cfg(feature = "r11")]
        crate::serial::line("R11|LE|SUPPORTED-SUBSET|PASS");
        crate::serial::hex("R10|OBJECTS|COUNT|", plan.object_count as u64);
        crate::serial::hex(
            "R10|RESOURCE|STAGING-BYTES|",
            core::mem::size_of::<[[u8; MAX_IMAGE_BYTES]; MAX_OBJECTS]>() as u64,
        );
        crate::serial::hex("R10|PAGES|COUNT|", plan.page_count as u64);
        crate::serial::hex("R10|FIXUPS|COUNT|", plan.fixup_count as u64);
        crate::serial::hex("R10|FIXUPS|RECORDS|", plan.fixup_record_count as u64);

        // All fallible address translation for the private root is completed
        // before acquiring image frames, so a table setup error cannot leak them.
        let root = root_table();
        let pdpt = pdpt_table();
        let pd = pd_table();
        let pt = pt_table();
        for t in [root, pdpt, pd, pt] {
            unsafe { core::ptr::write_bytes(t, 0, 512) }
        }
        let table_phys = [
            physical(unsafe {
                core::ptr::addr_of!(ROOTS)
                    .cast::<Table>()
                    .add(context_index())
            } as u64),
            physical(unsafe {
                core::ptr::addr_of!(PDPTS)
                    .cast::<Table>()
                    .add(context_index())
            } as u64),
            physical(unsafe {
                core::ptr::addr_of!(PDS)
                    .cast::<Table>()
                    .add(context_index())
            } as u64),
            physical(unsafe {
                core::ptr::addr_of!(PTS)
                    .cast::<Table>()
                    .add(context_index())
            } as u64),
        ];
        paging::seed_supervisor_entries(root);
        #[cfg(feature = "r11")]
        unsafe {
            pdpt.write_volatile(match paging::supervisor_identity_pdpt_entry_zero() {
                Ok(entry) => entry,
                Err(_) => fail("R11 supervisor identity mapping unavailable"),
            });
        }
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
            #[cfg(feature = "gui22")]
            let frame_owner = super::r11::active_context_id() as u8 + 1;
            #[cfg(not(feature = "gui22"))]
            let frame_owner = 1;
            let lease = match memory::acquire(frame_owner) {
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
        #[cfg(feature = "r11")]
        if super::r11::seed_test_pointer(&plan, core::ptr::addr_of_mut!(STAGING)).is_err() {
            cleanup(&leases, kernel_root);
            fail("R11 supervisor-sentinel test setup failed")
        }
        crate::serial::line("R10|COPY|INITIALIZED|PASS");
        let expected_initialized = if cfg!(feature = "gui18") { 12288 } else { 8192 };
        let expected_zero = if cfg!(feature = "gui18") { 4096 } else { 8192 };
        if plan.initialized_bytes != expected_initialized || plan.zero_bytes != expected_zero {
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
        let mut patches = [(0u8, 0u32, 0u32, FixupKind::Offset32); MAX_FIXUPS];
        let mut patch_count = 0usize;
        for f in &plan.fixups[..plan.fixup_count] {
            let value = match f.kind {
                FixupKind::Offset32 => match IMAGE_BASE
                    .checked_add(
                        (f.target_object as u32 - 1)
                            .checked_mul(OBJECT_SLOT_BYTES)
                            .unwrap_or(u32::MAX),
                    )
                    .and_then(|base| base.checked_add(f.target_offset))
                {
                    Some(v) => v,
                    None => {
                        cleanup(&leases, kernel_root);
                        fail("relocation address overflow")
                    }
                },
                FixupKind::Selector16 => {
                    #[cfg(feature = "r11")]
                    {
                        match super::r11::selector_for_object(f.target_object) {
                            Some(selector) => selector as u32,
                            None => {
                                cleanup(&leases, kernel_root);
                                fail("selector relocation target has no feature-local assignment")
                            }
                        }
                    }
                    #[cfg(not(feature = "r11"))]
                    {
                        cleanup(&leases, kernel_root);
                        fail("selector relocation is available only in the R11 experiment")
                    }
                }
            };
            patches[patch_count] = (f.source_object, f.source_offset, value, f.kind);
            patch_count += 1;
        }
        for &(obj, off, value, kind) in &patches[..patch_count] {
            let start = off as usize;
            let bytes = value.to_le_bytes();
            let width = kind.width() as usize;
            unsafe {
                core::ptr::copy_nonoverlapping(
                    bytes.as_ptr(),
                    core::ptr::addr_of_mut!(STAGING[obj as usize - 1])
                        .cast::<u8>()
                        .add(start),
                    width,
                )
            }
        }
        crate::serial::line("R10|RELOCATIONS|APPLIED|PASS");

        for i in 0..plan.page_count {
            let page = plan.pages[i];
            let object = &plan.objects[page.object as usize - 1];
            let va =
                IMAGE_BASE + ((page.object as u32 - 1) * OBJECT_SLOT_BYTES) + page.object_offset;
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
        #[cfg(all(feature = "gui22", feature = "gui22-test-yield-100"))]
        let yield_count = 100;
        #[cfg(all(
            feature = "gui22",
            feature = "gui22-test",
            not(feature = "gui22-test-yield-100")
        ))]
        let yield_count = unsafe {
            core::ptr::addr_of!(STAGING[1])
                .cast::<u8>()
                .add(176)
                .cast::<u32>()
                .read_unaligned()
        };
        #[cfg(all(feature = "gui22", feature = "gui22-test-yield-100"))]
        let preemption_kind = 0;
        #[cfg(all(
            feature = "gui22",
            feature = "gui22-test",
            not(feature = "gui22-test-yield-100")
        ))]
        let preemption_kind = unsafe {
            core::ptr::addr_of!(STAGING[1])
                .cast::<u8>()
                .add(180)
                .cast::<u32>()
                .read_unaligned()
        };
        #[cfg(not(all(feature = "gui22", feature = "gui22-test")))]
        let yield_count = 0;
        #[cfg(not(all(feature = "gui22", feature = "gui22-test")))]
        let preemption_kind = 0;
        #[cfg(feature = "r11")]
        super::r11::run_mapped(
            plan,
            &leases,
            kernel_root,
            root_phys,
            before,
            yield_count,
            preemption_kind,
        );
        #[cfg(feature = "gui22")]
        {
            paging::activate(kernel_root);
            crate::serial::line("GUI22|LIFECYCLE|KERNEL-CONTINUATION|PASS");
            if yield_count > 0 || preemption_kind > 0 {
                #[cfg(feature = "gui")]
                super::gui::run(kernel_root, ramdisk_len);
                #[cfg(not(feature = "gui"))]
                crate::serial::line("GUI22|LIFECYCLE|TWO-EXECUTIONS|PASS");
                #[cfg(not(feature = "gui"))]
                crate::exit_qemu(0x10)
            }
            // `run_mapped` returns only after validating the CPL3 terminal trap,
            // reclaiming DPMI resources, and releasing the image and stack frames.
            // The enclosing loop starts a fresh load after complete reclamation.
            continue;
        }
        #[cfg(not(feature = "r11"))]
        paging::activate(root_phys);
        #[cfg(not(feature = "r11"))]
        let entry = plan.entry_address as *const u8;
        #[cfg(not(feature = "r11"))]
        let entry_ok = unsafe { core::slice::from_raw_parts(entry, 8) } == b"R10-NOEX";
        #[cfg(not(feature = "r11"))]
        let mut relocated = patch_count == 2
            && patches[..patch_count].contains(&(1, 4094, IMAGE_BASE + OBJECT_SLOT_BYTES + 8))
            && patches[..patch_count].contains(&(2, 20, IMAGE_BASE + OBJECT_SLOT_BYTES + 40));
        #[cfg(not(feature = "r11"))]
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
        #[cfg(not(feature = "r11"))]
        let zero_va = IMAGE_BASE + OBJECT_SLOT_BYTES + LE_PAGE as u32;
        #[cfg(not(feature = "r11"))]
        let zero_ok = unsafe { core::slice::from_raw_parts(zero_va as *const u8, LE_PAGE) }
            .iter()
            .all(|b| *b == 0);
        paging::activate(kernel_root);
        #[cfg(not(feature = "r11"))]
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
}

/// Adds the R11 user stack to the already validated private R10 map.
#[cfg(feature = "r11")]
pub fn map_r11_stack(lease: Lease) -> Result<(), &'static str> {
    let pt = unsafe { pt_table() };
    let leaf = unsafe { pt.add(R11_STACK_SLOT) };
    if unsafe { leaf.read_volatile() } & PRESENT != 0 {
        return Err("R11 stack slot is already mapped");
    }
    memory::validate_map(lease).map_err(|_| "R11 stack lease is not available for mapping")?;
    let pte = lease.frame as u64 * PAGE_SIZE | PRESENT | USER | WRITABLE | NX;
    unsafe { leaf.write_volatile(pte) };
    if memory::mark_mapped(lease, true).is_err() {
        unsafe { leaf.write_volatile(0) };
        return Err("R11 stack lease mapping ownership update failed");
    }
    Ok(())
}

/// Creates the second private GUI-22 image mapping while the first image is
/// still live. Image contents are copied to independently leased frames and
/// the child page-table tree is rebuilt with private table frames in static
/// kernel storage. The caller owns the returned image/stack leases.
#[cfg(feature = "gui22")]
pub fn prepare_gui22_peer(
    plan: &Plan,
    source_leases: &[Option<Lease>; MAX_PAGES],
) -> Result<(u64, [Option<Lease>; MAX_PAGES], Lease), &'static str> {
    if context_index() != 0 {
        return Err("GUI-22 peer cloning must start from context zero");
    }
    let source_pt = unsafe { pt_table() as *const u64 };
    let source_root = unsafe { root_table() as *const u64 };
    let source_pdpt = unsafe { pdpt_table() as *const u64 };
    let source_pd = unsafe { pd_table() as *const u64 };
    let destination_root = unsafe { core::ptr::addr_of_mut!(ROOTS).cast::<Table>().add(1) };
    let destination_pdpt = unsafe { core::ptr::addr_of_mut!(PDPTS).cast::<Table>().add(1) };
    let destination_pd = unsafe { core::ptr::addr_of_mut!(PDS).cast::<Table>().add(1) };
    let destination_pt = unsafe { core::ptr::addr_of_mut!(PTS).cast::<Table>().add(1) };
    unsafe {
        core::ptr::copy_nonoverlapping(source_root, destination_root.cast::<u64>(), 512);
        core::ptr::copy_nonoverlapping(source_pdpt, destination_pdpt.cast::<u64>(), 512);
        core::ptr::copy_nonoverlapping(source_pd, destination_pd.cast::<u64>(), 512);
        core::ptr::copy_nonoverlapping(source_pt, destination_pt.cast::<u64>(), 512);
    }
    let table_physical = [
        physical(destination_root as u64),
        physical(destination_pdpt as u64),
        physical(destination_pd as u64),
        physical(destination_pt as u64),
    ];
    for physical in table_physical {
        if physical == 0 {
            return Err("GUI-22 peer page-table physical address unavailable");
        }
    }
    // GUI-22's bounded image lies under PML4[0]/PDPT[1]/PD[0].
    unsafe {
        destination_root
            .cast::<u64>()
            .write_volatile(table_physical[1] | PRESENT | WRITABLE | USER);
        destination_pdpt
            .cast::<u64>()
            .add(1)
            .write_volatile(table_physical[2] | PRESENT | WRITABLE | USER);
        destination_pd
            .cast::<u64>()
            .write_volatile(table_physical[3] | PRESENT | WRITABLE | USER);
    }
    // The source may already own DPMI pages at its first yield. Never inherit
    // either its stack mapping or any dynamic arena PTE into the peer context.
    let target_pt = destination_pt.cast::<u64>();
    unsafe {
        target_pt.add(R11_STACK_SLOT).write_volatile(0);
        let first_dynamic = ((R11_DYNAMIC_BASE >> 12) & 0x1ff) as usize;
        let end_dynamic = ((R11_DYNAMIC_END >> 12) & 0x1ff) as usize;
        for slot in first_dynamic..end_dynamic {
            target_pt.add(slot).write_volatile(0);
        }
    }
    let root_phys = table_physical[0];
    let mut peer_leases: [Option<Lease>; MAX_PAGES] = [None; MAX_PAGES];
    let source_pt = source_pt;
    unsafe {
        core::ptr::copy_nonoverlapping(
            core::ptr::addr_of!(STAGING).cast::<u8>(),
            core::ptr::addr_of_mut!(PEER_STAGING).cast::<u8>(),
            core::mem::size_of::<[[u8; MAX_IMAGE_BYTES]; MAX_OBJECTS]>(),
        );
    }
    for index in 0..plan.page_count {
        let Some(source) = source_leases[index] else {
            rollback_gui22_peer(plan, target_pt, &peer_leases);
            return Err("GUI-22 source image lease missing");
        };
        let source_va = IMAGE_BASE
            + ((plan.pages[index].object as u32 - 1) * OBJECT_SLOT_BYTES)
            + plan.pages[index].object_offset;
        let slot = ((source_va >> 12) & 0x1ff) as usize;
        let old_pte = unsafe { source_pt.add(slot).read_volatile() };
        if old_pte & PRESENT == 0
            || old_pte & 0x000f_ffff_ffff_f000 != source.frame as u64 * PAGE_SIZE
        {
            rollback_gui22_peer(plan, target_pt, &peer_leases);
            return Err("GUI-22 source image PTE did not match its lease");
        }
        let (lease, _, _) = match memory::acquire(2) {
            Ok(value) => value,
            Err(_) => {
                rollback_gui22_peer(plan, target_pt, &peer_leases);
                return Err("GUI-22 peer image frame acquisition failed");
            }
        };
        let destination_physical = lease.frame as u64 * PAGE_SIZE;
        let page = plan.pages[index];
        let object_index = page.object as usize - 1;
        let offset = page.object_offset as usize;
        let bytes = unsafe {
            core::slice::from_raw_parts(
                core::ptr::addr_of!(PEER_STAGING[object_index])
                    .cast::<u8>()
                    .add(offset),
                page.logical_len as usize,
            )
        };
        if unsafe { paging::copy_to_physical(destination_physical, bytes) }.is_err() {
            let _ = memory::release(lease);
            rollback_gui22_peer(plan, target_pt, &peer_leases);
            return Err("GUI-22 peer image frame copy failed");
        }
        let pte = (old_pte & !0x000f_ffff_ffff_f000) | destination_physical;
        unsafe { target_pt.add(slot).write_volatile(pte) };
        if memory::mark_mapped(lease, true).is_err() {
            unsafe { target_pt.add(slot).write_volatile(0) };
            let _ = memory::release(lease);
            rollback_gui22_peer(plan, target_pt, &peer_leases);
            return Err("GUI-22 peer image mapping accounting failed");
        }
        peer_leases[index] = Some(lease);
    }
    if !super::r11::select_context(1) {
        rollback_gui22_peer(plan, target_pt, &peer_leases);
        return Err("GUI-22 peer context selection failed");
    }
    let (stack, _, _) = match memory::acquire(2) {
        Ok(value) => value,
        Err(_) => {
            rollback_gui22_peer(plan, target_pt, &peer_leases);
            return Err("GUI-22 peer stack frame acquisition failed");
        }
    };
    if map_r11_stack(stack).is_err() {
        let _ = memory::release(stack);
        rollback_gui22_peer(plan, target_pt, &peer_leases);
        return Err("GUI-22 peer stack mapping failed");
    }
    Ok((root_phys, peer_leases, stack))
}

/// Rebuild one GUI-22 task slot from the validated, relocated kernel staging
/// image. This is used after a desktop-launched application has terminated and
/// its fixed slot has completed full cleanup.
#[cfg(all(feature = "gui22", feature = "gui"))]
pub fn prepare_gui22_fresh(
    plan: &Plan,
    context: usize,
    kernel_root: u64,
) -> Result<(u64, [Option<Lease>; MAX_PAGES], Lease), &'static str> {
    if context >= 2 || !super::r11::select_context(context) {
        return Err("GUI-22 fresh launch selected an invalid slot");
    }
    let root = root_table();
    let pdpt = pdpt_table();
    let pd = pd_table();
    let pt = pt_table();
    for table in [root, pdpt, pd, pt] {
        unsafe { core::ptr::write_bytes(table, 0, 512) };
    }
    let table_phys = [
        physical(unsafe { core::ptr::addr_of!(ROOTS).cast::<Table>().add(context) as u64 }),
        physical(unsafe { core::ptr::addr_of!(PDPTS).cast::<Table>().add(context) as u64 }),
        physical(unsafe { core::ptr::addr_of!(PDS).cast::<Table>().add(context) as u64 }),
        physical(unsafe { core::ptr::addr_of!(PTS).cast::<Table>().add(context) as u64 }),
    ];
    if table_phys.contains(&0) {
        return Err("GUI-22 fresh page-table physical address unavailable");
    }
    paging::seed_supervisor_entries(root);
    unsafe {
        pdpt.write_volatile(
            paging::supervisor_identity_pdpt_entry_zero()
                .map_err(|_| "GUI-22 supervisor identity map unavailable")?,
        );
        root.write_volatile(table_phys[1] | PRESENT | WRITABLE | USER);
        pdpt.add(1)
            .write_volatile(table_phys[2] | PRESENT | WRITABLE | USER);
        pd.write_volatile(table_phys[3] | PRESENT | WRITABLE | USER);
    }
    let root_phys = table_phys[0];
    let mut leases = [None; MAX_PAGES];
    for index in 0..plan.page_count {
        let lease = match memory::acquire(context as u8 + 1) {
            Ok((lease, _, _)) => lease,
            Err(_) => {
                rollback_gui22_fresh(plan, pt, &leases, None, kernel_root, root_phys);
                return Err("GUI-22 fresh launch image-frame acquisition failed");
            }
        };
        leases[index] = Some(lease);
        let page = plan.pages[index];
        let object = plan.objects[page.object as usize - 1];
        let va = IMAGE_BASE + ((page.object as u32 - 1) * OBJECT_SLOT_BYTES) + page.object_offset;
        let slot = ((va >> 12) & 0x1ff) as usize;
        let offset = page.object_offset as usize;
        let bytes = unsafe {
            core::slice::from_raw_parts(
                core::ptr::addr_of!(STAGING[page.object as usize - 1])
                    .cast::<u8>()
                    .add(offset),
                page.logical_len as usize,
            )
        };
        let phys = lease.frame as u64 * PAGE_SIZE;
        if unsafe { paging::copy_to_physical(phys, bytes) }.is_err() {
            rollback_gui22_fresh(plan, pt, &leases, None, kernel_root, root_phys);
            return Err("GUI-22 fresh launch image copy failed");
        }
        let mut pte = phys | PRESENT | USER;
        if object.flags & 2 != 0 {
            pte |= WRITABLE;
        }
        if object.flags & 4 == 0 {
            pte |= NX;
        }
        unsafe {
            pt.add(slot).write_volatile(pte);
        }
        if memory::mark_mapped(lease, true).is_err() {
            unsafe {
                pt.add(slot).write_volatile(0);
            }
            let _ = memory::release(lease);
            leases[index] = None;
            rollback_gui22_fresh(plan, pt, &leases, None, kernel_root, root_phys);
            return Err("GUI-22 fresh launch mapping ownership failed");
        }
    }
    let stack = match memory::acquire(context as u8 + 1) {
        Ok((stack, _, _)) => stack,
        Err(_) => {
            rollback_gui22_fresh(plan, pt, &leases, None, kernel_root, root_phys);
            return Err("GUI-22 fresh launch stack acquisition failed");
        }
    };
    if map_r11_stack(stack).is_err() {
        let _ = memory::release(stack);
        rollback_gui22_fresh(plan, pt, &leases, None, kernel_root, root_phys);
        return Err("GUI-22 fresh launch stack mapping failed");
    }
    let actual_root = unsafe { core::ptr::addr_of!(ROOTS).cast::<Table>().add(context) as u64 };
    if actual_root == 0 || kernel_root == 0 {
        rollback_gui22_fresh(plan, pt, &leases, Some(stack), kernel_root, root_phys);
        return Err("GUI-22 fresh launch root validation failed");
    }
    Ok((root_phys, leases, stack))
}

#[cfg(all(feature = "gui22", feature = "gui"))]
fn rollback_gui22_fresh(
    plan: &Plan,
    pt: *mut u64,
    leases: &[Option<Lease>; MAX_PAGES],
    stack: Option<Lease>,
    kernel_root: u64,
    root_phys: u64,
) {
    paging::activate(root_phys);
    for index in (0..plan.page_count).rev() {
        let Some(lease) = leases[index] else { continue };
        let page = plan.pages[index];
        let va = IMAGE_BASE + ((page.object as u32 - 1) * OBJECT_SLOT_BYTES) + page.object_offset;
        let slot = ((va >> 12) & 0x1ff) as usize;
        unsafe {
            pt.add(slot).write_volatile(0);
        }
        let _ = memory::mark_mapped(lease, false);
        let _ = memory::release(lease);
    }
    if let Some(stack) = stack {
        let slot = ((R11_STACK_VA >> 12) & 0x1ff) as usize;
        unsafe {
            pt.add(slot).write_volatile(0);
        }
        let _ = memory::mark_mapped(stack, false);
        let _ = memory::release(stack);
    }
    paging::activate(kernel_root);
}

#[cfg(feature = "gui22")]
fn rollback_gui22_peer(plan: &Plan, peer_pt: *mut u64, peer_leases: &[Option<Lease>; MAX_PAGES]) {
    for index in (0..plan.page_count).rev() {
        let Some(lease) = peer_leases[index] else {
            continue;
        };
        let va = IMAGE_BASE
            + ((plan.pages[index].object as u32 - 1) * OBJECT_SLOT_BYTES)
            + plan.pages[index].object_offset;
        let slot = ((va >> 12) & 0x1ff) as usize;
        unsafe { peer_pt.add(slot).write_volatile(0) };
        if memory::mark_mapped(lease, false).is_err() || memory::release(lease).is_err() {
            panic!("GUI-22 peer image rollback failed after validated lease acquisition");
        }
    }
}

/// Map one freshly acquired frame into the bounded dynamic R11 user window.
/// This changes a leaf entry only; the containing page table belongs to R11.
#[cfg(feature = "r11")]
pub fn map_r11_dynamic_page(va: u32, lease: Lease) -> Result<(), &'static str> {
    if va < R11_DYNAMIC_BASE || va >= R11_DYNAMIC_END || va & 0xfff != 0 {
        return Err("dynamic user address outside bounded R11 arena");
    }
    memory::validate_map(lease).map_err(|_| "dynamic frame lease is not mappable")?;
    let pt = unsafe { pt_table() };
    let leaf = unsafe { pt.add(((va >> 12) & 0x1ff) as usize) };
    if unsafe { leaf.read_volatile() } & PRESENT != 0 {
        return Err("dynamic user address already mapped");
    }
    unsafe {
        leaf.write_volatile((lease.frame as u64 * PAGE_SIZE) | PRESENT | USER | WRITABLE | NX)
    };
    if memory::mark_mapped(lease, true).is_err() {
        unsafe { leaf.write_volatile(0) };
        return Err("dynamic frame mapping ownership update failed");
    }
    unsafe {
        core::arch::asm!("invlpg [{}]", in(reg) va as u64, options(nostack, preserves_flags))
    };
    Ok(())
}

/// Unmap and invalidate before returning the backing frame to the allocator.
#[cfg(feature = "r11")]
pub fn unmap_r11_dynamic_page(va: u32, lease: Lease) -> Result<(), &'static str> {
    if va < R11_DYNAMIC_BASE || va >= R11_DYNAMIC_END || va & 0xfff != 0 {
        return Err("dynamic user address outside bounded R11 arena");
    }
    memory::validate_live(lease).map_err(|_| "dynamic frame lease is not live")?;
    let pt = unsafe { pt_table() };
    let leaf = unsafe { pt.add(((va >> 12) & 0x1ff) as usize) };
    let old = unsafe { leaf.read_volatile() };
    let expected = (lease.frame as u64 * PAGE_SIZE) | PRESENT | USER | WRITABLE | NX;
    // Hardware sets Accessed and Dirty when CPL3 touches a live mapping. Those
    // architecturally maintained bits do not change which frame is leased.
    if old & !((1 << 5) | (1 << 6)) != expected {
        return Err("dynamic mapping does not match owned frame lease");
    }
    unsafe { leaf.write_volatile(0) };
    unsafe {
        core::arch::asm!("invlpg [{}]", in(reg) va as u64, options(nostack, preserves_flags))
    };
    memory::mark_mapped(lease, false).map_err(|_| "dynamic frame unmap accounting failed")?;
    memory::release(lease).map_err(|_| "dynamic frame release failed")
}

#[cfg(feature = "r11")]
pub fn r11_stack_pte() -> u64 {
    let pt = unsafe { pt_table() as *const u64 };
    unsafe { pt.add(R11_STACK_SLOT).read_volatile() }
}

#[cfg(feature = "r11")]
pub fn r11_leaf_pte(va: u32) -> u64 {
    let pt = unsafe { pt_table() as *const u64 };
    unsafe { pt.add(((va >> 12) & 0x1ff) as usize).read_volatile() }
}

#[cfg(feature = "r11")]
pub fn r11_dynamic_page_matches(va: u32, lease: Lease) -> bool {
    if va < R11_DYNAMIC_BASE
        || va >= R11_DYNAMIC_END
        || va & 0xfff != 0
        || memory::validate_unmap(lease).is_err()
    {
        return false;
    }
    let pt = unsafe { pt_table() as *const u64 };
    let leaf = unsafe { pt.add(((va >> 12) & 0x1ff) as usize).read_volatile() };
    let expected = (lease.frame as u64 * PAGE_SIZE) | PRESENT | USER | WRITABLE | NX;
    leaf & !((1 << 5) | (1 << 6)) == expected
}

#[cfg(feature = "r11")]
pub fn r11_supervisor_pdpt_zero() -> u64 {
    let pdpt = unsafe { pdpt_table() as *const u64 };
    unsafe { pdpt.read_volatile() }
}

/// Tear down the feature-local user mappings while their root is active,
/// invalidate translations, restore the kernel root, then release leases.
#[cfg(feature = "r11")]
pub fn cleanup_r11(
    plan: &Plan,
    leases: &[Option<Lease>; MAX_PAGES],
    stack: Lease,
    kernel_root: u64,
    root_phys: u64,
) -> Result<(), &'static str> {
    paging::activate(root_phys);
    let pt = unsafe { pt_table() };
    for page in &plan.pages[..plan.page_count] {
        let va = IMAGE_BASE + ((page.object as u32 - 1) * OBJECT_SLOT_BYTES) + page.object_offset;
        let slot = ((va >> 12) & 0x1ff) as usize;
        let leaf = unsafe { pt.add(slot) };
        if unsafe { leaf.read_volatile() } & PRESENT == 0 {
            return Err("R11 image mapping disappeared before cleanup");
        }
        unsafe { leaf.write_volatile(0) };
        unsafe {
            core::arch::asm!("invlpg [{}]", in(reg) va as u64, options(nostack, preserves_flags))
        };
    }
    let stack_leaf = unsafe { pt.add(R11_STACK_SLOT) };
    if unsafe { stack_leaf.read_volatile() } & PRESENT == 0 {
        return Err("R11 stack mapping disappeared before cleanup");
    }
    unsafe { stack_leaf.write_volatile(0) };
    unsafe {
        core::arch::asm!("invlpg [{}]", in(reg) R11_STACK_VA as u64, options(nostack, preserves_flags))
    };
    paging::activate(kernel_root);

    let mut release_failed = false;
    for lease in leases
        .iter()
        .flatten()
        .copied()
        .chain(core::iter::once(stack))
    {
        if memory::mark_mapped(lease, false).is_err() {
            release_failed = true;
            continue;
        }
        if memory::release(lease).is_err() {
            release_failed = true;
        }
    }
    if release_failed {
        Err("R11 failed to return one or more unmapped frame leases")
    } else {
        Ok(())
    }
}

#[cfg(feature = "r11")]
pub fn cleanup_r11_images(
    plan: &Plan,
    leases: &[Option<Lease>; MAX_PAGES],
    kernel_root: u64,
    root_phys: u64,
) -> Result<(), &'static str> {
    paging::activate(root_phys);
    let pt = unsafe { pt_table() };
    for page in &plan.pages[..plan.page_count] {
        let va = IMAGE_BASE + ((page.object as u32 - 1) * OBJECT_SLOT_BYTES) + page.object_offset;
        let leaf = unsafe { pt.add(((va >> 12) & 0x1ff) as usize) };
        if unsafe { leaf.read_volatile() } & PRESENT == 0 {
            return Err("R11 image mapping disappeared before rollback");
        }
        unsafe { leaf.write_volatile(0) };
        unsafe {
            core::arch::asm!("invlpg [{}]", in(reg) va as u64, options(nostack, preserves_flags))
        };
    }
    paging::activate(kernel_root);
    let mut release_failed = false;
    for lease in leases.iter().flatten().copied() {
        if memory::mark_mapped(lease, false).is_err() {
            release_failed = true;
            continue;
        }
        if memory::release(lease).is_err() {
            release_failed = true;
        }
    }
    if release_failed {
        Err("R11 image rollback could not return every frame lease")
    } else {
        Ok(())
    }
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
            || (cfg!(feature = "r11")
                && (pdpt.read_volatile() & PRESENT == 0 || pdpt.read_volatile() & USER != 0))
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
    let pt = unsafe { pt_table() };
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
    #[cfg(not(feature = "r11"))]
    crate::serial::line("R10|IMAGE|REJECTED");
    #[cfg(feature = "r11")]
    crate::serial::line("R11|IMAGE|REJECTED");
    #[cfg(not(feature = "r11"))]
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
    #[cfg(feature = "r11")]
    crate::serial::line(match text {
        "SIGNATURE" => "R11|ERROR|SIGNATURE",
        "TRUNCATED" => "R11|ERROR|TRUNCATED",
        "HEADER" => "R11|ERROR|HEADER",
        "UNSUPPORTED-FEATURE" => "R11|ERROR|UNSUPPORTED-FEATURE",
        "LIMIT" => "R11|ERROR|LIMIT",
        "BOUNDS" => "R11|ERROR|BOUNDS",
        "OVERFLOW" => "R11|ERROR|OVERFLOW",
        "OBJECT" => "R11|ERROR|OBJECT",
        "OVERLAP" => "R11|ERROR|OVERLAP",
        "PAGE" => "R11|ERROR|PAGE",
        "ENTRY" => "R11|ERROR|ENTRY",
        "OFFSET16-UNSUPPORTED" => "R11|ERROR|OFFSET16-UNSUPPORTED",
        "RELOCATION-UNSUPPORTED" => "R11|ERROR|RELOCATION-UNSUPPORTED",
        "RELOCATION-TARGET" => "R11|ERROR|RELOCATION-TARGET",
        "RELOCATION-DESTINATION" => "R11|ERROR|RELOCATION-DESTINATION",
        _ => "R11|ERROR|RELOCATION-OVERLAP",
    });
    #[cfg(not(feature = "r11"))]
    crate::serial::line("R10|REJECT|NO-ALLOCATION|PASS");
    #[cfg(feature = "r11")]
    crate::serial::line("R11|REJECT|NO-ALLOCATION|PASS");
    #[cfg(not(feature = "r11"))]
    crate::serial::line("R10|RESULT|PASS");
    #[cfg(feature = "r11")]
    crate::serial::line("R11|RESULT|PASS");
    crate::exit_qemu(0x10)
}
fn fail(_: &'static str) -> ! {
    crate::serial::line("R10|FAIL|VALIDATION");
    crate::exit_qemu(0x11)
}
