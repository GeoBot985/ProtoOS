//! Bounded, disposable PE32 execution proof. This is not a Windows ABI.
use super::{exceptions, m04, memory, paging, r2};
use crate::frames::{Lease, PAGE_SIZE};
use protoos_pe32::{
    IMAGE_BASE, MAX_PAGES, PERM_EXECUTE, PERM_READ, PERM_WRITE, executable_file_range,
};

const PAGE: u64 = PAGE_SIZE;
const IMAGE_LIMIT: u64 = 0x4001_0000;
const STACK_GUARD: u64 = 0x4001_f000;
const STACK_BASE: u64 = 0x4002_0000;
const STACK_TOP: u64 = STACK_BASE + PAGE;
const THUNK_PAGE: u32 = 0x4001_0000;
const GET_TICK_COUNT: u32 = THUNK_PAGE;
const EXIT_PROCESS: u32 = THUNK_PAGE + 0x10;
const GET_TICK_COUNT_VALUE: u32 = 0x1234_5678;
const PRESENT: u64 = 1;
const WRITABLE: u64 = 1 << 1;
const USER: u64 = 1 << 2;
const NX: u64 = 1 << 63;
const ADDRESS_MASK: u64 = 0x000f_ffff_ffff_f000;
const EXPECTED_RESULT: u32 = 0x4823_96a6;
const MAX_RUN_PAGES: usize = MAX_PAGES + 2;

#[repr(C, align(4096))]
struct Table([u64; 512]);

static mut R4_ROOT: Table = Table([0; 512]);
static mut R4_PDPT: Table = Table([0; 512]);
static mut R4_PD: Table = Table([0; 512]);
static mut R4_PT: Table = Table([0; 512]);
static mut R4_ACTIVE: u8 = 0;
static mut R4_ENTRY: u32 = 0;
static mut R4_TRAP_EIP: u32 = 0;
static mut R4_RESULT: u32 = 0;
static mut R4_VECTOR: u64 = 0;
static mut R4_ERROR: u64 = 0;
static mut R4_RIP: u64 = 0;
static mut R4_CS: u64 = 0;
static mut R4_FLAGS: u64 = 0;
static mut R4_ESP: u64 = 0;
static mut R4_SS: u64 = 0;
static mut R4_CR2: u64 = 0;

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
    unsafe { core::ptr::addr_of!(R4_ACTIVE).read_volatile() == 1 }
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
        if !cfg!(feature = "r4-fault-read")
            || error != 5
            || cr2 != 0x0000_2000
            || rip < unsafe { core::ptr::addr_of!(R4_ENTRY).read_volatile() } as u64
            || rip >= IMAGE_LIMIT
        {
            fail("unexpected PE32 page fault");
        }
    } else if vector == 132 {
        if error != 0 {
            fail("completion trap carried an error code");
        }
        unsafe {
            core::ptr::addr_of_mut!(R4_RESULT).write_volatile(eax);
        }
    } else {
        fail("unexpected PE32 exception vector");
    }
    unsafe {
        core::ptr::addr_of_mut!(R4_VECTOR).write_volatile(vector);
        core::ptr::addr_of_mut!(R4_ERROR).write_volatile(error);
        core::ptr::addr_of_mut!(R4_RIP).write_volatile(rip);
        core::ptr::addr_of_mut!(R4_CS).write_volatile(cs);
        core::ptr::addr_of_mut!(R4_FLAGS).write_volatile(flags);
        core::ptr::addr_of_mut!(R4_ESP).write_volatile(esp);
        core::ptr::addr_of_mut!(R4_SS).write_volatile(ss);
        core::ptr::addr_of_mut!(R4_CR2).write_volatile(cr2);
    }
}

pub fn run(kernel_root: u64) -> ! {
    crate::serial::line("R4|START");
    crate::serial::hex(
        "R4|RESOURCE|STAGING_LIMIT|",
        protoos_pe32::MAX_FILE_SIZE as u64,
    );
    crate::serial::hex(
        "R4|RESOURCE|STAGING_BUFFER_BYTES|",
        protoos_fwcfg::MAX_PAYLOAD as u64,
    );
    crate::serial::hex(
        "R4|RESOURCE|IMPORT_PLAN_BYTES|",
        core::mem::size_of::<protoos_pe32::R4Plan>() as u64,
    );
    crate::serial::hex(
        "R4|RESOURCE|IMPORTS_BYTES|",
        core::mem::size_of::<protoos_pe32::Imports>() as u64,
    );
    crate::serial::hex("R4|RESOURCE|THUNK_CODE_BYTES|", 12);
    crate::serial::hex("R4|RESOURCE|MAX_RUN_FRAMES|", MAX_RUN_PAGES as u64);
    let baseline = memory::counts();
    let mut pages = RunPages::new();
    let payload = match unsafe { m04::read_r3_payload() } {
        Ok(bytes) if !bytes.is_empty() && bytes.len() <= protoos_pe32::MAX_FILE_SIZE => bytes,
        _ => reject("TRANSPORT", baseline, &mut pages, kernel_root),
    };
    let r4_plan = match protoos_pe32::parse_r4(payload) {
        Ok(plan) => plan,
        Err(error) => {
            crate::serial::hex("R4|REJECT|PARSER_CODE|", error as u64);
            let reason = if error == protoos_pe32::Error::Unsupported {
                "PE_UNSUPPORTED"
            } else {
                "PE_MALFORMED"
            };
            reject(reason, baseline, &mut pages, kernel_root)
        }
    };
    let plan = &r4_plan.image;
    if plan.image_base != IMAGE_BASE
        || plan.image_size as u64 > IMAGE_LIMIT - IMAGE_BASE as u64
        || plan.page_count > MAX_PAGES
        || plan.entry < IMAGE_BASE
        || plan.entry as u64 >= IMAGE_LIMIT
    {
        reject("IMAGE_BOUNDS", baseline, &mut pages, kernel_root);
    }
    unsafe {
        core::ptr::addr_of_mut!(R4_ENTRY).write_volatile(plan.entry);
        core::ptr::addr_of_mut!(R4_TRAP_EIP).write_volatile(EXIT_PROCESS + 6);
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
        if cfg!(feature = "r4-fail-acquisition") {
            reject("FRAME_ACQUIRE", baseline, &mut pages, kernel_root);
        }
        if cfg!(feature = "r4-fail-copy") {
            reject("IMAGE_COPY", baseline, &mut pages, kernel_root);
        }
        let mut contents = [0u8; PAGE as usize];
        if page.file_bytes != 0 {
            let start = page.file_offset as usize;
            let end = start
                .checked_add(page.file_bytes as usize)
                .filter(|end| *end <= payload.len())
                .unwrap_or_else(|| reject("COPY_BOUNDS", baseline, &mut pages, kernel_root));
            contents[..end - start].copy_from_slice(&payload[start..end]);
        }
        for binding in r4_plan.imports.bindings {
            let slot_rva = binding.iat_rva;
            if slot_rva >= page.rva && slot_rva < page.rva + PAGE_SIZE as u32 {
                let offset = (slot_rva - page.rva) as usize;
                if offset
                    .checked_add(4)
                    .is_none_or(|end| end > page.file_bytes as usize)
                {
                    reject("IAT_DESTINATION", baseline, &mut pages, kernel_root);
                }
                contents[offset..offset + 4].copy_from_slice(&binding.patch_value.to_le_bytes());
                crate::serial::hex("R4|IAT|SLOT|", binding.iat_va as u64);
                crate::serial::hex("R4|IAT|ORIGINAL|", binding.original_iat_value as u64);
                crate::serial::hex("R4|IAT|PATCHED|", binding.patch_value as u64);
            }
        }
        if unsafe { paging::copy_to_physical(lease.frame as u64 * PAGE, &contents) }.is_err() {
            reject("IMAGE_COPY", baseline, &mut pages, kernel_root);
        }
    }
    let Some(stack) = acquire_page(&mut pages, STACK_BASE as u32) else {
        reject("STACK_ACQUIRE", baseline, &mut pages, kernel_root);
    };
    let Some(thunk) = acquire_page(&mut pages, THUNK_PAGE) else {
        reject("THUNK_ACQUIRE", baseline, &mut pages, kernel_root);
    };
    let mut thunk_contents = [0u8; PAGE as usize];
    thunk_contents[..6].copy_from_slice(&[0xb8, 0x78, 0x56, 0x34, 0x12, 0xc3]);
    thunk_contents[0x10..0x16].copy_from_slice(&[0x8b, 0x44, 0x24, 0x04, 0xcd, 0x84]);
    if unsafe { paging::copy_to_physical(thunk.frame as u64 * PAGE, &thunk_contents) }.is_err() {
        reject("THUNK_COPY", baseline, &mut pages, kernel_root);
    }
    if cfg!(feature = "r4-fail-binding") {
        reject("BINDING", baseline, &mut pages, kernel_root);
    }
    for page in plan.pages.iter().take(plan.page_count) {
        let va = plan.image_base + page.rva;
        let index = (0..pages.count)
            .find(|i| pages.addresses[*i] == va)
            .unwrap_or_else(|| reject("PAGE_MAPPING", baseline, &mut pages, kernel_root));
        let lease = pages.leases[index].unwrap_or_else(|| fail("missing image lease"));
        if map_page(va as u64, lease, page.permissions).is_err() {
            reject("PAGE_MAPPING", baseline, &mut pages, kernel_root);
        }
        pages.mapped[index] = true;
    }
    if map_page(STACK_BASE, stack, PERM_READ | PERM_WRITE).is_err() {
        reject("STACK_MAPPING", baseline, &mut pages, kernel_root);
    }
    let stack_index = (0..pages.count)
        .find(|i| pages.addresses[*i] == STACK_BASE as u32)
        .unwrap_or_else(|| fail("missing stack lease"));
    pages.mapped[stack_index] = true;
    if cfg!(feature = "r4-fail-mapping") {
        reject("PAGE_MAPPING", baseline, &mut pages, kernel_root);
    }
    if map_page(THUNK_PAGE as u64, thunk, PERM_READ | PERM_EXECUTE).is_err() {
        reject("THUNK_MAPPING", baseline, &mut pages, kernel_root);
    }
    let thunk_index = (0..pages.count)
        .find(|i| pages.addresses[*i] == THUNK_PAGE)
        .unwrap_or_else(|| fail("missing thunk lease"));
    pages.mapped[thunk_index] = true;
    if cfg!(feature = "r4-fail-permissions") {
        reject("PERMISSION_VALIDATION", baseline, &mut pages, kernel_root);
    }
    if !validate_mappings(&plan, &pages) {
        reject("PERMISSION_VALIDATION", baseline, &mut pages, kernel_root);
    }
    let private_root = table_physical(core::ptr::addr_of!(R4_ROOT) as u64)
        .unwrap_or_else(|_| fail("R4 root translation failed"));
    let entry_bytes_verified = verify_r4_mapped_bytes(
        payload,
        plan,
        &r4_plan.imports,
        &pages,
        private_root,
        kernel_root,
    )
    .unwrap_or_else(|| reject("IMAGE_BYTE_VERIFICATION", baseline, &mut pages, kernel_root));
    crate::serial::line("R4|IMPORT|DLL|KERNEL32.DLL");
    for binding in r4_plan.imports.bindings {
        crate::serial::line(match binding.function {
            protoos_pe32::ImportedFunction::GetTickCount => "R4|IMPORT|FUNCTION|GetTickCount",
            protoos_pe32::ImportedFunction::ExitProcess => "R4|IMPORT|FUNCTION|ExitProcess",
        });
        let label = match binding.function {
            protoos_pe32::ImportedFunction::GetTickCount => "R4|IAT|GetTickCount|",
            protoos_pe32::ImportedFunction::ExitProcess => "R4|IAT|ExitProcess|",
        };
        crate::serial::hex(label, binding.iat_va as u64);
    }
    crate::serial::hex("R4|PE|ENTRY|", plan.entry as u64);
    crate::serial::hex("R4|THUNK|GETTICKCOUNT|", GET_TICK_COUNT as u64);
    crate::serial::hex("R4|THUNK|EXITPROCESS|", EXIT_PROCESS as u64);
    crate::serial::hex("R4|PE|IMAGE_PAGES|", plan.page_count as u64);
    for index in 0..pages.count {
        crate::serial::hex("R4|MAP|PAGE_VA|", pages.addresses[index] as u64);
        crate::serial::hex(
            "R4|MAP|PAGE_FRAME|",
            pages.leases[index].map_or(0, |lease| lease.frame as u64),
        );
        let pte = unsafe {
            core::ptr::addr_of!(R4_PT.0)
                .cast::<u64>()
                .add(((pages.addresses[index] as u64 >> 12) & 0x1ff) as usize)
                .read_volatile()
        };
        crate::serial::hex("R4|MAP|PAGE_PTE|", pte);
    }
    let owned = memory::counts();
    crate::serial::hex("R4|RESOURCE|OWNED_DURING|", owned.1 as u64);
    crate::serial::hex("R4|RESOURCE|MAPPED_DURING|", owned.2 as u64);
    crate::serial::hex("R4|MAP|STACK|", STACK_BASE);
    crate::serial::line("R4|MAP|GUARD|UNMAPPED");
    crate::serial::line("R4|MAP|SUPERVISOR|PASS");
    crate::serial::line("R4|MAP|PERMISSIONS|PASS");
    crate::serial::line("R4|MAP|ENTRY-BYTES|MATCH");
    crate::serial::hex("R4|MAP|ENTRY-BYTES|COUNT|", entry_bytes_verified as u64);
    crate::serial::line("R4|THUNK|RX|PASS");
    crate::serial::line("R4|THUNK|BYTES|PASS");
    crate::serial::line("R4|IAT|PATCHED|PASS");
    crate::serial::line("R4|G2|LOAD-MAP|PASS");

    let before_execution = memory::counts();
    let supervisor_sentinel_before = unsafe { core::ptr::read_volatile(0x2000 as *const u32) };
    unsafe {
        core::ptr::addr_of_mut!(R4_ACTIVE).write_volatile(1);
        let snapshot = exceptions::install_r2_vectors();
        paging::activate(
            table_physical(core::ptr::addr_of!(R4_ROOT) as u64)
                .unwrap_or_else(|_| fail("R4 root translation failed")),
        );
        r2::enter_r4(plan.entry, STACK_TOP as u32);
        paging::activate(kernel_root);
        exceptions::restore_r2_vectors(snapshot);
        core::ptr::addr_of_mut!(R4_ACTIVE).write_volatile(0);
    }
    if !r2::compat_return_valid(kernel_root) {
        fail("R2 compatibility return did not restore kernel CPU state");
    }
    crate::serial::line("R4|KERNEL|CONTINUATION|PASS");
    if unsafe { core::ptr::read_volatile(0x2000 as *const u32) } != supervisor_sentinel_before {
        fail("compatibility guest modified the supervisor-only identity sentinel");
    }
    crate::serial::line("R4|SUPERVISOR|SENTINEL|INTACT|PASS");
    if memory::counts() != before_execution {
        fail("resource accounting changed during PE execution");
    }
    let vector = unsafe { core::ptr::addr_of!(R4_VECTOR).read_volatile() };
    let result = unsafe { core::ptr::addr_of!(R4_RESULT).read_volatile() };
    if cfg!(feature = "r4-fault-read") {
        if vector != 14 || unsafe { core::ptr::addr_of!(R4_ERROR).read_volatile() } != 5 {
            fail("expected supervisor access fault was not captured");
        }
        crate::serial::hex("R4|FAULT|CR2|", unsafe {
            core::ptr::addr_of!(R4_CR2).read_volatile()
        });
        crate::serial::hex("R4|FAULT|ERROR|", 5);
        crate::serial::line("R4|G4|SUPERVISOR-ACCESS|REJECTED|PASS");
    } else if cfg!(feature = "r4-invalid-origin") {
        let expected_origin = unsafe { core::ptr::addr_of!(R4_TRAP_EIP).read_volatile() } as u64;
        if vector != 132
            || result != EXPECTED_RESULT
            || unsafe { core::ptr::addr_of!(R4_RIP).read_volatile() } == expected_origin
        {
            fail("invalid-origin mode reached approved ExitProcess trap");
        }
        crate::serial::hex("R4|RESULT|INVALID-ORIGIN|", result as u64);
        crate::serial::line("R4|G4|COMPLETION-ORIGIN|REJECTED|PASS");
    } else if cfg!(feature = "r4-wrong-result") {
        if vector != 132 || result == EXPECTED_RESULT {
            fail("wrong-result mode did not reject result");
        }
        crate::serial::hex("R4|RESULT|REJECTED_VALUE|", result as u64);
        crate::serial::line("R4|G4|WRONG-RESULT|REJECTED|PASS");
    } else {
        let expected_origin = unsafe { core::ptr::addr_of!(R4_TRAP_EIP).read_volatile() } as u64;
        if vector != 132
            || unsafe { core::ptr::addr_of!(R4_RIP).read_volatile() } != expected_origin
            || result != EXPECTED_RESULT
        {
            fail("PE result or completion vector mismatch");
        }
        crate::serial::hex("R4|RESULT|", result as u64);
        crate::serial::line("R4|G3|PE32-IMPORT-CALLS|PASS");
    }
    crate::serial::hex("R4|CPU|CS|", unsafe {
        core::ptr::addr_of!(R4_CS).read_volatile()
    });
    crate::serial::hex("R4|CPU|EIP|", unsafe {
        core::ptr::addr_of!(R4_RIP).read_volatile()
    });
    crate::serial::hex("R4|CPU|ESP|", unsafe {
        core::ptr::addr_of!(R4_ESP).read_volatile()
    });
    crate::serial::hex("R4|CPU|SS|", unsafe {
        core::ptr::addr_of!(R4_SS).read_volatile()
    });
    crate::serial::hex("R4|CPU|VECTOR|", vector);
    crate::serial::hex("R4|CPU|ERROR|", unsafe {
        core::ptr::addr_of!(R4_ERROR).read_volatile()
    });
    crate::serial::hex("R4|CPU|CR2|", unsafe {
        core::ptr::addr_of!(R4_CR2).read_volatile()
    });
    crate::serial::line("R4|CPU|CPL|3");
    crate::serial::hex("R4|CPU|TICK_RETURN|", GET_TICK_COUNT_VALUE as u64);
    cleanup(&mut pages, kernel_root);
    if memory::counts() != baseline {
        fail("frame accounting differs after R4 cleanup");
    }
    crate::serial::hex("R4|RESOURCE|OWNED_AFTER|", memory::counts().1 as u64);
    crate::serial::hex("R4|RESOURCE|MAPPED_AFTER|", memory::counts().2 as u64);
    crate::serial::line("R4|CLEANUP|PASS");
    crate::serial::line("R4|MODE|PASS");
    crate::exit_qemu(0x10)
}

fn verify_r4_mapped_bytes(
    payload: &[u8],
    plan: &protoos_pe32::Plan,
    imports: &protoos_pe32::Imports,
    pages: &RunPages,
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
    // Validate each exact page and permission from the kernel mapping before
    // switching roots or dereferencing a user virtual address.
    if !mapped_executable_file_range(plan, pages, plan.entry_rva, entry_len) {
        return None;
    }
    let thunk_index = (0..pages.count).find(|i| pages.addresses[*i] == THUNK_PAGE)?;
    let thunk_lease = pages.leases[thunk_index]?;
    let thunk_pte = unsafe {
        core::ptr::addr_of!(R4_PT.0)
            .cast::<u64>()
            .add(((THUNK_PAGE as u64 >> 12) & 0x1ff) as usize)
            .read_volatile()
    };
    if !pages.mapped[thunk_index]
        || thunk_pte & (PRESENT | USER | WRITABLE | NX) != PRESENT | USER
        || thunk_pte & ADDRESS_MASK != thunk_lease.frame as u64 * PAGE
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
    let mapped_thunk = unsafe {
        [
            core::ptr::read_volatile(GET_TICK_COUNT as *const u8),
            core::ptr::read_volatile((GET_TICK_COUNT + 1) as *const u8),
            core::ptr::read_volatile((GET_TICK_COUNT + 2) as *const u8),
            core::ptr::read_volatile((GET_TICK_COUNT + 3) as *const u8),
            core::ptr::read_volatile((GET_TICK_COUNT + 4) as *const u8),
            core::ptr::read_volatile((GET_TICK_COUNT + 5) as *const u8),
            core::ptr::read_volatile((EXIT_PROCESS + 0) as *const u8),
            core::ptr::read_volatile((EXIT_PROCESS + 1) as *const u8),
            core::ptr::read_volatile((EXIT_PROCESS + 2) as *const u8),
            core::ptr::read_volatile((EXIT_PROCESS + 3) as *const u8),
            core::ptr::read_volatile((EXIT_PROCESS + 4) as *const u8),
            core::ptr::read_volatile((EXIT_PROCESS + 5) as *const u8),
        ]
    };
    let mut patched_iat_valid = true;
    for binding in imports.bindings {
        let value = unsafe { core::ptr::read_volatile(binding.iat_va as *const u32) };
        if value != binding.patch_value {
            patched_iat_valid = false;
        }
    }
    paging::activate(kernel_root);
    (entry_matches
        && patched_iat_valid
        && mapped_thunk
            == [
                0xb8, 0x78, 0x56, 0x34, 0x12, 0xc3, 0x8b, 0x44, 0x24, 0x04, 0xcd, 0x84,
            ])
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
            core::ptr::addr_of!(R4_PT.0)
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
            core::ptr::addr_of_mut!(R4_ROOT.0).cast::<u64>(),
            core::ptr::addr_of_mut!(R4_PDPT.0).cast::<u64>(),
            core::ptr::addr_of_mut!(R4_PD.0).cast::<u64>(),
            core::ptr::addr_of_mut!(R4_PT.0).cast::<u64>(),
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
        return Err("R4 static paging tables are aliased or outside bounded RAM");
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
    // The R4 probe is single-image and sequential, so reuse the existing
    // owner-1 lease slot without adding a new M-02 owner identity.
    let (lease, _, _) = memory::acquire(1).ok()?;
    pages.leases[pages.count] = Some(lease);
    pages.addresses[pages.count] = va;
    pages.count += 1;
    Some(lease)
}

fn map_page(va: u64, lease: Lease, permissions: u8) -> Result<(), ()> {
    if va & (PAGE - 1) != 0
        || !(IMAGE_BASE as u64..IMAGE_LIMIT).contains(&va)
            && va != STACK_BASE
            && va != THUNK_PAGE as u64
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
    let pt = unsafe { core::ptr::addr_of_mut!(R4_PT.0).cast::<u64>() };
    unsafe {
        pt.add(index).write_volatile(entry);
    }
    memory::mark_mapped(lease, true).map_err(|_| ())
}

fn validate_mappings(plan: &protoos_pe32::Plan, pages: &RunPages) -> bool {
    let (root, pdpt, pd, pt) = unsafe {
        (
            core::ptr::addr_of!(R4_ROOT.0).cast::<u64>(),
            core::ptr::addr_of!(R4_PDPT.0).cast::<u64>(),
            core::ptr::addr_of!(R4_PD.0).cast::<u64>(),
            core::ptr::addr_of!(R4_PT.0).cast::<u64>(),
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
    let stack_owned = (0..pages.count).any(|i| {
        pages.addresses[i] == STACK_BASE as u32
            && pages.mapped[i]
            && pages.leases[i].is_some_and(|l| stack_pte & ADDRESS_MASK == l.frame as u64 * PAGE)
    });
    let thunk_pte = unsafe {
        pt.add(((THUNK_PAGE as u64 >> 12) & 0x1ff) as usize)
            .read_volatile()
    };
    let thunk_owned = (0..pages.count).any(|i| {
        pages.addresses[i] == THUNK_PAGE
            && pages.mapped[i]
            && pages.leases[i].is_some_and(|l| thunk_pte & ADDRESS_MASK == l.frame as u64 * PAGE)
    });
    if root_entry & (PRESENT | USER | WRITABLE) != PRESENT | USER | WRITABLE
        || pdpt0 & (PRESENT | USER) != PRESENT
        || pdpt1 & (PRESENT | USER | WRITABLE) != PRESENT | USER | WRITABLE
        || pde & (PRESENT | USER | WRITABLE) != PRESENT | USER | WRITABLE
        || stack_pte & (PRESENT | USER | WRITABLE | NX) != PRESENT | USER | WRITABLE | NX
        || !stack_owned
        || thunk_pte & (PRESENT | USER | WRITABLE | NX) != PRESENT | USER
        || !thunk_owned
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
    pages.count == plan.page_count + 2
}

fn table_physical(address: u64) -> Result<u64, &'static str> {
    Ok(paging::physical_address(address)? & ADDRESS_MASK)
}

fn cleanup(pages: &mut RunPages, kernel_root: u64) {
    paging::activate(kernel_root);
    let pt = unsafe { core::ptr::addr_of_mut!(R4_PT.0).cast::<u64>() };
    for index in (0..pages.count).rev() {
        if let Some(lease) = pages.leases[index] {
            let address = pages.addresses[index] as u64;
            unsafe {
                pt.add(((address >> 12) & 0x1ff) as usize).write_volatile(0);
            }
            if pages.mapped[index] && memory::mark_mapped(lease, false).is_err() {
                fail("R4 frame unmap accounting failed");
            }
            if memory::release(lease).is_err() {
                fail("R4 frame release failed");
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
    crate::serial::hex("R4|RESOURCE|OWNED_AFTER|", memory::counts().1 as u64);
    crate::serial::hex("R4|RESOURCE|MAPPED_AFTER|", memory::counts().2 as u64);
    if !all_user_ptes_absent() {
        fail("rejected PE left a present user mapping");
    }
    crate::serial::line("R4|REJECT|SAFE|PASS");
    crate::serial::line("R4|REJECT|NO_USER_PTES|PASS");
    crate::serial::line(match reason {
        "PE_UNSUPPORTED" => "R4|REJECT|PE_UNSUPPORTED",
        "PE_MALFORMED" => "R4|REJECT|PE_MALFORMED",
        "FRAME_ACQUIRE" => "R4|REJECT|FRAME_ACQUIRE",
        "IMAGE_COPY" => "R4|REJECT|IMAGE_COPY",
        "PAGE_MAPPING" => "R4|REJECT|PAGE_MAPPING",
        "IAT_DESTINATION" => "R4|REJECT|IAT_DESTINATION",
        "BINDING" => "R4|REJECT|BINDING",
        "PERMISSION_VALIDATION" => "R4|REJECT|PERMISSION_VALIDATION",
        _ => "R4|REJECT|OTHER",
    });
    if reason == "PE_UNSUPPORTED" {
        crate::serial::line("R4|G4|UNSUPPORTED-IMPORT|REJECTED|PASS");
    } else if reason == "PE_MALFORMED" {
        crate::serial::line("R4|G4|MALFORMED-PE|REJECTED|PASS");
    } else if cfg!(feature = "r4-fail-acquisition") {
        crate::serial::line("R4|G4|ROLLBACK|ACQUISITION|PASS");
    } else if cfg!(feature = "r4-fail-copy") {
        crate::serial::line("R4|G4|ROLLBACK|COPY|PASS");
    } else if cfg!(feature = "r4-fail-mapping") {
        crate::serial::line("R4|G4|ROLLBACK|MAPPING|PASS");
    } else if cfg!(feature = "r4-fail-binding") {
        crate::serial::line("R4|G4|ROLLBACK|BINDING|PASS");
    } else if cfg!(feature = "r4-fail-permissions") {
        crate::serial::line("R4|G4|ROLLBACK|PERMISSIONS|PASS");
    }
    crate::serial::line("R4|MODE|PASS");
    crate::exit_qemu(0x10)
}

fn all_user_ptes_absent() -> bool {
    let pt = unsafe { core::ptr::addr_of!(R4_PT.0).cast::<u64>() };
    (0..512).all(|index| unsafe { pt.add(index).read_volatile() & PRESENT == 0 })
}

fn fail(reason: &'static str) -> ! {
    crate::serial::line("R4|FAIL|VALIDATION");
    crate::serial::line(reason);
    crate::exit_qemu(0x11)
}
