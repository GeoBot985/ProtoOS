//! Bounded, disposable PE32 execution proof. This is not a Windows ABI.
use super::{exceptions, m04, memory, paging, r2};
use crate::frames::{Lease, PAGE_SIZE};
use protoos_pe32::{
    executable_file_range, IMAGE_BASE, MAX_PAGES, PERM_EXECUTE, PERM_READ, PERM_WRITE,
};

const PAGE: u64 = PAGE_SIZE;
const IMAGE_LIMIT: u64 = 0x4001_0000;
const STACK_GUARD: u64 = 0x4001_f000;
const STACK_BASE: u64 = 0x4002_0000;
const STACK_TOP: u64 = STACK_BASE + PAGE;
const PRESENT: u64 = 1;
const WRITABLE: u64 = 1 << 1;
const USER: u64 = 1 << 2;
const NX: u64 = 1 << 63;
const ADDRESS_MASK: u64 = 0x000f_ffff_ffff_f000;
const EXPECTED_RESULT: u32 = 0x07f9_afd5;
const MAX_RUN_PAGES: usize = MAX_PAGES + 1;

#[repr(C, align(4096))]
struct Table([u64; 512]);

static mut R3_ROOT: Table = Table([0; 512]);
static mut R3_PDPT: Table = Table([0; 512]);
static mut R3_PD: Table = Table([0; 512]);
static mut R3_PT: Table = Table([0; 512]);
static mut R3_ACTIVE: u8 = 0;
static mut R3_ENTRY: u32 = 0;
static mut R3_TRAP_EIP: u32 = 0;
static mut R3_RESULT: u32 = 0;
static mut R3_VECTOR: u64 = 0;
static mut R3_ERROR: u64 = 0;
static mut R3_RIP: u64 = 0;
static mut R3_CS: u64 = 0;
static mut R3_FLAGS: u64 = 0;
static mut R3_ESP: u64 = 0;
static mut R3_SS: u64 = 0;
static mut R3_CR2: u64 = 0;

#[derive(Clone, Copy)]
struct RunPages {
    leases: [Option<Lease>; MAX_RUN_PAGES],
    addresses: [u32; MAX_RUN_PAGES],
    mapped: [bool; MAX_RUN_PAGES],
    count: usize,
}

impl RunPages {
    const fn new() -> Self {
        Self {
            leases: [None; MAX_RUN_PAGES],
            addresses: [0; MAX_RUN_PAGES],
            mapped: [false; MAX_RUN_PAGES],
            count: 0,
        }
    }
}

pub fn active() -> bool {
    unsafe { core::ptr::addr_of!(R3_ACTIVE).read_volatile() == 1 }
}

pub fn dispatch(frame: *const u64) {
    let vector = unsafe { frame.add(15).read_volatile() };
    let error = unsafe { frame.add(16).read_volatile() };
    let rip = unsafe { frame.add(17).read_volatile() };
    let cs = unsafe { frame.add(18).read_volatile() };
    let flags = unsafe { frame.add(19).read_volatile() };
    let esp = unsafe { frame.add(20).read_volatile() };
    let ss = unsafe { frame.add(21).read_volatile() };
    let eax = unsafe { frame.add(14).read_volatile() as u32 };
    let cr2 = if vector == 14 {
        let value: u64;
        unsafe {
            core::arch::asm!("mov {}, cr2", out(reg) value, options(nomem, nostack, preserves_flags))
        };
        value
    } else {
        0
    };
    if !active()
        || cs as u16 != 0x3b
        || cs & 3 != 3
        || flags & (3 << 12) != 0
        || flags & 2 == 0
        || ss as u16 != 0x1b
        || !(STACK_BASE + 16..=STACK_TOP).contains(&esp)
    {
        fail("invalid compatibility trap frame");
    }
    if vector == 14 {
        // CPL3 read or write of the supervisor-only physical identity alias.
        let expected_error = if cfg!(feature = "r3-fault-write") {
            7
        } else {
            5
        };
        if !cfg!(any(feature = "r3-fault-read", feature = "r3-fault-write"))
            || error != expected_error
            || cr2 != 0x0000_2000
            || rip < unsafe { core::ptr::addr_of!(R3_ENTRY).read_volatile() } as u64
            || rip >= IMAGE_LIMIT
        {
            fail("unexpected PE32 page fault");
        }
    } else if vector == 132 {
        let trap_eip = unsafe { core::ptr::addr_of!(R3_TRAP_EIP).read_volatile() };
        if error != 0 || rip != trap_eip as u64 || cs as u16 != 0x3b {
            fail("completion trap did not originate at PE int 0x84");
        }
        unsafe {
            core::ptr::addr_of_mut!(R3_RESULT).write_volatile(eax);
        }
    } else {
        fail("unexpected PE32 exception vector");
    }
    unsafe {
        core::ptr::addr_of_mut!(R3_VECTOR).write_volatile(vector);
        core::ptr::addr_of_mut!(R3_ERROR).write_volatile(error);
        core::ptr::addr_of_mut!(R3_RIP).write_volatile(rip);
        core::ptr::addr_of_mut!(R3_CS).write_volatile(cs);
        core::ptr::addr_of_mut!(R3_FLAGS).write_volatile(flags);
        core::ptr::addr_of_mut!(R3_ESP).write_volatile(esp);
        core::ptr::addr_of_mut!(R3_SS).write_volatile(ss);
        core::ptr::addr_of_mut!(R3_CR2).write_volatile(cr2);
    }
}

pub fn run(kernel_root: u64) -> ! {
    crate::serial::line("R3|START");
    crate::serial::hex(
        "R3|RESOURCE|STAGING_LIMIT|",
        protoos_pe32::MAX_FILE_SIZE as u64,
    );
    crate::serial::hex(
        "R3|RESOURCE|STAGING_BUFFER_BYTES|",
        protoos_fwcfg::MAX_PAYLOAD as u64,
    );
    let baseline = memory::counts();
    let mut pages = RunPages::new();
    let payload = match unsafe { m04::read_r3_payload() } {
        Ok(bytes) if !bytes.is_empty() && bytes.len() <= protoos_pe32::MAX_FILE_SIZE => bytes,
        _ => reject("TRANSPORT", baseline, &mut pages, kernel_root),
    };
    let plan = match protoos_pe32::parse(payload) {
        Ok(plan) => plan,
        Err(error) => {
            crate::serial::hex("R3|REJECT|PARSER_CODE|", error as u64);
            let reason = if error == protoos_pe32::Error::Unsupported {
                "PE_UNSUPPORTED"
            } else {
                "PE_MALFORMED"
            };
            reject(reason, baseline, &mut pages, kernel_root)
        }
    };
    if plan.image_base != IMAGE_BASE
        || plan.image_size as u64 > IMAGE_LIMIT - IMAGE_BASE as u64
        || plan.page_count > MAX_PAGES
        || plan.entry < IMAGE_BASE
        || plan.entry as u64 >= IMAGE_LIMIT
    {
        reject("IMAGE_BOUNDS", baseline, &mut pages, kernel_root);
    }
    let trap = locate_completion(payload, &plan)
        .unwrap_or_else(|| fail("PE lacks unique completion trap"));
    unsafe {
        core::ptr::addr_of_mut!(R3_ENTRY).write_volatile(plan.entry);
        core::ptr::addr_of_mut!(R3_TRAP_EIP).write_volatile(trap + 2);
    }
    if let Err(reason) = prepare_tables() {
        fail(reason);
    }

    for page in plan.pages.iter().take(plan.page_count) {
        let va = plan
            .image_base
            .checked_add(page.rva)
            .unwrap_or_else(|| fail("PE page VA overflow"));
        let Some(lease) = acquire_page(&mut pages, va) else {
            reject("FRAME_ACQUIRE", baseline, &mut pages, kernel_root);
        };
        if cfg!(feature = "r3-fail-acquisition") {
            reject("FRAME_ACQUIRE", baseline, &mut pages, kernel_root);
        }
        if cfg!(feature = "r3-fail-copy") {
            reject("IMAGE_COPY", baseline, &mut pages, kernel_root);
        }
        if page.file_bytes != 0 {
            let start = page.file_offset as usize;
            let end = start
                .checked_add(page.file_bytes as usize)
                .filter(|end| *end <= payload.len())
                .unwrap_or_else(|| reject("COPY_BOUNDS", baseline, &mut pages, kernel_root));
            if unsafe { paging::copy_to_physical(lease.frame as u64 * PAGE, &payload[start..end]) }
                .is_err()
            {
                reject("IMAGE_COPY", baseline, &mut pages, kernel_root);
            }
        }
        if map_page(va as u64, lease, page.permissions).is_err() {
            reject("PAGE_MAPPING", baseline, &mut pages, kernel_root);
        }
        pages.mapped[pages.count - 1] = true;
        if cfg!(feature = "r3-fail-mapping") {
            reject("PAGE_MAPPING", baseline, &mut pages, kernel_root);
        }
    }
    let Some(stack) = acquire_page(&mut pages, STACK_BASE as u32) else {
        reject("STACK_ACQUIRE", baseline, &mut pages, kernel_root);
    };
    if map_page(STACK_BASE, stack, PERM_READ | PERM_WRITE).is_err() {
        reject("STACK_MAPPING", baseline, &mut pages, kernel_root);
    }
    pages.mapped[pages.count - 1] = true;
    if !validate_mappings(&plan, &pages) {
        reject("PERMISSION_VALIDATION", baseline, &mut pages, kernel_root);
    }
    let private_root = table_physical(core::ptr::addr_of!(R3_ROOT) as u64)
        .unwrap_or_else(|_| fail("R3 root translation failed"));
    let entry_bytes_verified =
        verify_mapped_code_bytes(payload, &plan, &pages, trap, private_root, kernel_root)
            .unwrap_or_else(|| {
                reject("IMAGE_BYTE_VERIFICATION", baseline, &mut pages, kernel_root)
            });
    crate::serial::hex("R3|PE|ENTRY|", plan.entry as u64);
    crate::serial::hex("R3|PE|COMPLETION_EIP|", trap as u64);
    crate::serial::hex("R3|PE|IMAGE_PAGES|", plan.page_count as u64);
    for index in 0..pages.count {
        crate::serial::hex("R3|MAP|PAGE_VA|", pages.addresses[index] as u64);
        crate::serial::hex(
            "R3|MAP|PAGE_FRAME|",
            pages.leases[index].map_or(0, |lease| lease.frame as u64),
        );
        let pte = unsafe {
            core::ptr::addr_of!(R3_PT.0)
                .cast::<u64>()
                .add(((pages.addresses[index] as u64 >> 12) & 0x1ff) as usize)
                .read_volatile()
        };
        crate::serial::hex("R3|MAP|PAGE_PTE|", pte);
    }
    let owned = memory::counts();
    crate::serial::hex("R3|RESOURCE|OWNED_DURING|", owned.1 as u64);
    crate::serial::hex("R3|RESOURCE|MAPPED_DURING|", owned.2 as u64);
    crate::serial::hex("R3|MAP|STACK|", STACK_BASE);
    crate::serial::line("R3|MAP|GUARD|UNMAPPED");
    crate::serial::line("R3|MAP|SUPERVISOR|PASS");
    crate::serial::line("R3|MAP|PERMISSIONS|PASS");
    crate::serial::line("R3|MAP|ENTRY-BYTES|MATCH");
    crate::serial::hex("R3|MAP|ENTRY-BYTES|COUNT|", entry_bytes_verified as u64);
    crate::serial::line("R3|MAP|TRAP-BYTES|CD84");
    crate::serial::line("R3|G2|LOAD-MAP|PASS");

    let before_execution = memory::counts();
    let supervisor_sentinel_before = unsafe { core::ptr::read_volatile(0x2000 as *const u32) };
    unsafe {
        core::ptr::addr_of_mut!(R3_ACTIVE).write_volatile(1);
        let snapshot = exceptions::install_r2_vectors();
        paging::activate(
            table_physical(core::ptr::addr_of!(R3_ROOT) as u64)
                .unwrap_or_else(|_| fail("R3 root translation failed")),
        );
        r2::enter_r3(plan.entry, STACK_TOP as u32);
        paging::activate(kernel_root);
        exceptions::restore_r2_vectors(snapshot);
        core::ptr::addr_of_mut!(R3_ACTIVE).write_volatile(0);
    }
    if !r2::compat_return_valid(kernel_root) {
        fail("R2 compatibility return did not restore kernel CPU state");
    }
    crate::serial::line("R3|KERNEL|CONTINUATION|PASS");
    if unsafe { core::ptr::read_volatile(0x2000 as *const u32) } != supervisor_sentinel_before {
        fail("compatibility guest modified the supervisor-only identity sentinel");
    }
    crate::serial::line("R3|SUPERVISOR|SENTINEL|INTACT|PASS");
    if memory::counts() != before_execution {
        fail("resource accounting changed during PE execution");
    }
    let vector = unsafe { core::ptr::addr_of!(R3_VECTOR).read_volatile() };
    let result = unsafe { core::ptr::addr_of!(R3_RESULT).read_volatile() };
    if cfg!(any(feature = "r3-fault-read", feature = "r3-fault-write")) {
        let expected = if cfg!(feature = "r3-fault-write") {
            7
        } else {
            5
        };
        if vector != 14 || unsafe { core::ptr::addr_of!(R3_ERROR).read_volatile() } != expected {
            fail("expected supervisor access fault was not captured");
        }
        crate::serial::hex("R3|FAULT|CR2|", unsafe {
            core::ptr::addr_of!(R3_CR2).read_volatile()
        });
        crate::serial::hex("R3|FAULT|ERROR|", expected);
        crate::serial::line("R3|G4|SUPERVISOR-ACCESS|REJECTED|PASS");
    } else if cfg!(feature = "r3-wrong-result") {
        if vector != 132 || result == EXPECTED_RESULT {
            fail("wrong-result mode did not reject result");
        }
        crate::serial::hex("R3|RESULT|REJECTED_VALUE|", result as u64);
        crate::serial::line("R3|G4|WRONG-RESULT|REJECTED|PASS");
    } else {
        if vector != 132 || result != EXPECTED_RESULT {
            fail("PE result or completion vector mismatch");
        }
        crate::serial::hex("R3|RESULT|", result as u64);
        crate::serial::line("R3|G3|PE32-CPL3-EXECUTION|PASS");
    }
    crate::serial::hex("R3|CPU|CS|", unsafe {
        core::ptr::addr_of!(R3_CS).read_volatile()
    });
    crate::serial::hex("R3|CPU|EIP|", unsafe {
        core::ptr::addr_of!(R3_RIP).read_volatile()
    });
    crate::serial::hex("R3|CPU|ESP|", unsafe {
        core::ptr::addr_of!(R3_ESP).read_volatile()
    });
    crate::serial::hex("R3|CPU|SS|", unsafe {
        core::ptr::addr_of!(R3_SS).read_volatile()
    });
    crate::serial::line("R3|CPU|CPL|3");
    cleanup(&mut pages, kernel_root);
    if memory::counts() != baseline {
        fail("frame accounting differs after R3 cleanup");
    }
    crate::serial::hex("R3|RESOURCE|OWNED_AFTER|", memory::counts().1 as u64);
    crate::serial::hex("R3|RESOURCE|MAPPED_AFTER|", memory::counts().2 as u64);
    crate::serial::line("R3|CLEANUP|PASS");
    crate::serial::line("R3|MODE|PASS");
    crate::exit_qemu(0x10)
}

fn verify_mapped_code_bytes(
    payload: &[u8],
    plan: &protoos_pe32::Plan,
    pages: &RunPages,
    trap_eip: u32,
    private_root: u64,
    kernel_root: u64,
) -> Option<usize> {
    let (entry_file_offset, entry_len) = executable_file_range(plan, plan.entry_rva, 8)?;
    let entry_file_end = entry_file_offset.checked_add(entry_len)?;
    let expected_entry = payload.get(entry_file_offset..entry_file_end)?;
    let entry_va = plan.image_base.checked_add(plan.entry_rva)?;
    if entry_va != plan.entry {
        return None;
    }
    let trap_rva = trap_eip.checked_sub(plan.image_base)?;
    let (trap_file_offset, trap_len) = executable_file_range(plan, trap_rva, 2)?;
    if trap_len != 2 {
        return None;
    }
    let trap_last = trap_eip.checked_add(1)?;
    let trap_file_end = trap_file_offset.checked_add(trap_len)?;
    let expected_trap = payload.get(trap_file_offset..trap_file_end)?;

    // Validate each exact page and permission from the kernel mapping before
    // switching roots or dereferencing any guest virtual code address.
    if !mapped_executable_file_range(plan, pages, plan.entry_rva, entry_len)
        || !mapped_executable_file_range(plan, pages, trap_rva, trap_len)
    {
        return None;
    }

    paging::activate(private_root);
    let mut entry_matches = true;
    for (offset, expected) in expected_entry.iter().enumerate() {
        let address = entry_va + offset as u32;
        if unsafe { core::ptr::read_volatile(address as *const u8) } != *expected {
            entry_matches = false;
            break;
        }
    }
    let mapped_trap = unsafe {
        [
            core::ptr::read_volatile(trap_eip as *const u8),
            core::ptr::read_volatile(trap_last as *const u8),
        ]
    };
    paging::activate(kernel_root);
    (entry_matches && expected_trap == &[0xcd, 0x84] && mapped_trap == [0xcd, 0x84])
        .then_some(entry_len)
}

fn mapped_executable_file_range(
    plan: &protoos_pe32::Plan,
    pages: &RunPages,
    start_rva: u32,
    length: usize,
) -> bool {
    let Ok(length) = u32::try_from(length) else {
        return false;
    };
    let Some(end_rva) = start_rva.checked_add(length) else {
        return false;
    };
    if length == 0 || end_rva > plan.image_size {
        return false;
    }

    let mut cursor = start_rva;
    while cursor < end_rva {
        let page_rva = cursor & !((PAGE_SIZE as u32) - 1);
        let Some(image_page) = plan
            .pages
            .iter()
            .take(plan.page_count)
            .find(|page| page.rva == page_rva)
        else {
            return false;
        };
        if image_page.permissions & PERM_EXECUTE == 0 {
            return false;
        }
        let page_offset = cursor - page_rva;
        let page_remaining = PAGE_SIZE as u32 - page_offset;
        let chunk = (end_rva - cursor).min(page_remaining);
        if page_offset
            .checked_add(chunk)
            .is_none_or(|last| last > image_page.file_bytes as u32)
        {
            return false;
        }

        let Some(address) = plan.image_base.checked_add(page_rva) else {
            return false;
        };
        let Some(index) = (0..pages.count)
            .find(|index| pages.addresses[*index] == address && pages.mapped[*index])
        else {
            return false;
        };
        let Some(lease) = pages.leases[index] else {
            return false;
        };
        let pte = unsafe {
            core::ptr::addr_of!(R3_PT.0)
                .cast::<u64>()
                .add(((address as u64 >> 12) & 0x1ff) as usize)
                .read_volatile()
        };
        if pte & (PRESENT | USER) != PRESENT | USER
            || pte & (WRITABLE | NX) != 0
            || pte & ADDRESS_MASK != lease.frame as u64 * PAGE
        {
            return false;
        }
        cursor += chunk;
    }
    true
}

fn prepare_tables() -> Result<(), &'static str> {
    let (root, pdpt, pd, pt) = unsafe {
        (
            core::ptr::addr_of_mut!(R3_ROOT.0).cast::<u64>(),
            core::ptr::addr_of_mut!(R3_PDPT.0).cast::<u64>(),
            core::ptr::addr_of_mut!(R3_PD.0).cast::<u64>(),
            core::ptr::addr_of_mut!(R3_PT.0).cast::<u64>(),
        )
    };
    for table in [root, pdpt, pd, pt] {
        unsafe {
            core::ptr::write_bytes(table, 0, 512);
        }
    }
    let root_pa = table_physical(root as u64)?;
    let pdpt_pa = table_physical(pdpt as u64)?;
    let pd_pa = table_physical(pd as u64)?;
    let pt_pa = table_physical(pt as u64)?;
    if [root_pa, pdpt_pa, pd_pa, pt_pa]
        .iter()
        .any(|pa| *pa >= 256 * 1024 * 1024)
        || [root_pa, pdpt_pa, pd_pa, pt_pa]
            .iter()
            .enumerate()
            .any(|(i, pa)| [root_pa, pdpt_pa, pd_pa, pt_pa][..i].contains(pa))
    {
        return Err("R3 static paging tables are aliased or outside bounded RAM");
    }
    paging::seed_supervisor_entries(root);
    unsafe {
        pdpt.add(0)
            .write_volatile(paging::supervisor_identity_pdpt_entry_zero()?);
        pdpt.add(1)
            .write_volatile(pd_pa | PRESENT | WRITABLE | USER);
        pd.write_volatile(pt_pa | PRESENT | WRITABLE | USER);
        root.write_volatile(pdpt_pa | PRESENT | WRITABLE | USER);
    }
    Ok(())
}

fn acquire_page(pages: &mut RunPages, va: u32) -> Option<Lease> {
    if pages.count >= MAX_RUN_PAGES {
        return None;
    }
    // The R3 probe is single-image and sequential, so reuse the existing
    // owner-1 lease slot without adding a new M-02 owner identity.
    let (lease, _, _) = memory::acquire(1).ok()?;
    pages.leases[pages.count] = Some(lease);
    pages.addresses[pages.count] = va;
    pages.count += 1;
    Some(lease)
}

fn map_page(va: u64, lease: Lease, permissions: u8) -> Result<(), ()> {
    if va & (PAGE - 1) != 0
        || !(IMAGE_BASE as u64..IMAGE_LIMIT).contains(&va) && va != STACK_BASE
        || permissions & !(PERM_READ | PERM_WRITE | PERM_EXECUTE) != 0
        || permissions & (PERM_WRITE | PERM_EXECUTE) == PERM_WRITE | PERM_EXECUTE
    {
        return Err(());
    }
    let index = ((va >> 12) & 0x1ff) as usize;
    let mut entry = lease.frame as u64 * PAGE | PRESENT | USER;
    if permissions & PERM_WRITE != 0 {
        entry |= WRITABLE;
    }
    if permissions & PERM_EXECUTE == 0 {
        entry |= NX;
    }
    let pt = unsafe { core::ptr::addr_of_mut!(R3_PT.0).cast::<u64>() };
    unsafe {
        pt.add(index).write_volatile(entry);
    }
    memory::mark_mapped(lease, true).map_err(|_| ())
}

fn validate_mappings(plan: &protoos_pe32::Plan, pages: &RunPages) -> bool {
    let (root, pdpt, pd, pt) = unsafe {
        (
            core::ptr::addr_of!(R3_ROOT.0).cast::<u64>(),
            core::ptr::addr_of!(R3_PDPT.0).cast::<u64>(),
            core::ptr::addr_of!(R3_PD.0).cast::<u64>(),
            core::ptr::addr_of!(R3_PT.0).cast::<u64>(),
        )
    };
    let root_entry = unsafe { root.read_volatile() };
    let pdpt0 = unsafe { pdpt.read_volatile() };
    let pdpt1 = unsafe { pdpt.add(1).read_volatile() };
    let pde = unsafe { pd.read_volatile() };
    let stack_pte = unsafe {
        pt.add(((STACK_BASE >> 12) & 0x1ff) as usize)
            .read_volatile()
    };
    if root_entry & (PRESENT | USER | WRITABLE) != PRESENT | USER | WRITABLE
        || pdpt0 & (PRESENT | USER) != PRESENT
        || pdpt1 & (PRESENT | USER | WRITABLE) != PRESENT | USER | WRITABLE
        || pde & (PRESENT | USER | WRITABLE) != PRESENT | USER | WRITABLE
        || stack_pte & (PRESENT | USER | WRITABLE | NX) != PRESENT | USER | WRITABLE | NX
        || unsafe { pdpt.add(2).read_volatile() } & PRESENT != 0
        || [2usize, 4, 6, 128]
            .iter()
            .any(|index| unsafe { root.add(*index).read_volatile() & USER != 0 })
        || unsafe {
            pt.add(((STACK_GUARD >> 12) & 0x1ff) as usize)
                .read_volatile()
        } & PRESENT
            != 0
    {
        return false;
    }
    for page in plan.pages.iter().take(plan.page_count) {
        let va = (plan.image_base + page.rva) as u64;
        let pte = unsafe { pt.add(((va >> 12) & 0x1ff) as usize).read_volatile() };
        let expected_permissions = (pte & WRITABLE != 0) == (page.permissions & PERM_WRITE != 0)
            && (pte & NX == 0) == (page.permissions & PERM_EXECUTE != 0)
            && pte & (PRESENT | USER) == PRESENT | USER;
        let no_wx = pte & WRITABLE == 0 || pte & NX != 0;
        let owned = (0..pages.count).any(|i| {
            pages.addresses[i] == va as u32
                && pages.leases[i].is_some_and(|l| pte & ADDRESS_MASK == l.frame as u64 * PAGE)
        });
        if !expected_permissions || !owned || !no_wx {
            return false;
        }
    }
    true
}

fn locate_completion(bytes: &[u8], plan: &protoos_pe32::Plan) -> Option<u32> {
    let mut found = None;
    for section in plan
        .sections
        .iter()
        .take(plan.section_count)
        .filter(|s| s.permissions & PERM_EXECUTE != 0)
    {
        let start = section.raw_offset as usize;
        let end = start
            .checked_add(section.raw_size as usize)?
            .min(bytes.len());
        for (offset, pair) in bytes.get(start..end)?.windows(2).enumerate() {
            if pair == [0xcd, 0x84] {
                if found.is_some() {
                    return None;
                }
                found = Some(
                    plan.image_base
                        .checked_add(section.virtual_address)?
                        .checked_add(offset as u32)?,
                );
            }
        }
    }
    found
}

fn table_physical(address: u64) -> Result<u64, &'static str> {
    Ok(paging::physical_address(address)? & ADDRESS_MASK)
}

fn cleanup(pages: &mut RunPages, kernel_root: u64) {
    paging::activate(kernel_root);
    let pt = unsafe { core::ptr::addr_of_mut!(R3_PT.0).cast::<u64>() };
    for index in (0..pages.count).rev() {
        if let Some(lease) = pages.leases[index] {
            let address = pages.addresses[index] as u64;
            unsafe {
                pt.add(((address >> 12) & 0x1ff) as usize).write_volatile(0);
            }
            if pages.mapped[index] && memory::mark_mapped(lease, false).is_err() {
                fail("R3 frame unmap accounting failed");
            }
            if memory::release(lease).is_err() {
                fail("R3 frame release failed");
            }
            pages.leases[index] = None;
            pages.mapped[index] = false;
        }
    }
    pages.count = 0;
}

fn reject(
    reason: &'static str,
    baseline: (usize, usize, usize),
    pages: &mut RunPages,
    kernel_root: u64,
) -> ! {
    cleanup(pages, kernel_root);
    if memory::counts() != baseline {
        fail("rejected PE leaked frames or mappings");
    }
    if !all_user_ptes_absent() {
        fail("rejected PE left a present user mapping");
    }
    crate::serial::line("R3|REJECT|SAFE|PASS");
    crate::serial::line("R3|REJECT|NO_USER_PTES|PASS");
    crate::serial::line(match reason {
        "PE_UNSUPPORTED" => "R3|REJECT|PE_UNSUPPORTED",
        "PE_MALFORMED" => "R3|REJECT|PE_MALFORMED",
        "FRAME_ACQUIRE" => "R3|REJECT|FRAME_ACQUIRE",
        "IMAGE_COPY" => "R3|REJECT|IMAGE_COPY",
        "PAGE_MAPPING" => "R3|REJECT|PAGE_MAPPING",
        _ => "R3|REJECT|OTHER",
    });
    if reason == "PE_UNSUPPORTED" {
        crate::serial::line("R3|G4|UNSUPPORTED-IMPORT|REJECTED|PASS");
    } else if reason == "PE_MALFORMED" {
        crate::serial::line("R3|G4|MALFORMED-PE|REJECTED|PASS");
    } else if cfg!(feature = "r3-fail-acquisition") {
        crate::serial::line("R3|G4|ROLLBACK|ACQUISITION|PASS");
    } else if cfg!(feature = "r3-fail-copy") {
        crate::serial::line("R3|G4|ROLLBACK|COPY|PASS");
    } else if cfg!(feature = "r3-fail-mapping") {
        crate::serial::line("R3|G4|ROLLBACK|MAPPING|PASS");
    }
    crate::serial::line("R3|MODE|PASS");
    crate::exit_qemu(0x10)
}

fn all_user_ptes_absent() -> bool {
    let pt = unsafe { core::ptr::addr_of!(R3_PT.0).cast::<u64>() };
    (0..512).all(|index| unsafe { pt.add(index).read_volatile() & PRESENT == 0 })
}

fn fail(reason: &'static str) -> ! {
    crate::serial::line("R3|FAIL|VALIDATION");
    crate::serial::line(reason);
    crate::exit_qemu(0x11)
}
