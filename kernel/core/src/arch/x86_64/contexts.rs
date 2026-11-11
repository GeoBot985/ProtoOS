//! Two fixed M-01 contexts with private user mappings and probe payloads.
use core::ptr;

use crate::frames::Lease;
use crate::paging;

const USER_BASE: u64 = 0x0000_0080_0000_0000; // PML4 slot 1.
const CONTEXT_REGION: u64 = 0x0100_0000;
const DATA_SENTINEL: u64 = 0xfeed_face_dead_beef;
const SUPERVISOR_SENTINEL: u64 = 0x5afe_cafe_0123_4567;
const PAGE_SIZE: u64 = 4096;
const PRESENT: u64 = 1;
const WRITABLE: u64 = 1 << 1;
const USER: u64 = 1 << 2;
const NX: u64 = 1 << 63;
const SCRATCH_OFFSET: u64 = 0x7000;

#[repr(C, align(4096))]
struct Page([u8; 4096]);

#[repr(C, align(4096))]
struct PageTable([u64; 512]);

static mut ROOT_A: PageTable = PageTable([0; 512]);
static mut PDPT_A: PageTable = PageTable([0; 512]);
static mut PD_A: PageTable = PageTable([0; 512]);
static mut PT_A: PageTable = PageTable([0; 512]);
static mut CODE_A: Page = Page([0; 4096]);
static mut DATA_A: Page = Page([0; 4096]);
static mut STACK_A: Page = Page([0; 4096]);

static mut ROOT_B: PageTable = PageTable([0; 512]);
static mut PDPT_B: PageTable = PageTable([0; 512]);
static mut PD_B: PageTable = PageTable([0; 512]);
static mut PT_B: PageTable = PageTable([0; 512]);
static mut CODE_B: Page = Page([0; 4096]);
static mut DATA_B: Page = Page([0; 4096]);
static mut STACK_B: Page = Page([0; 4096]);
static mut SUPERVISOR_PAGE: Page = Page([0; 4096]);

#[derive(Clone, Copy)]
pub struct Context {
    pub id: u8,
    pub root_physical: u64,
    pub entry: u64,
    pub stack_top: u64,
    pub code_pointer: *mut u8,
    pub data_pointer: *mut u64,
    pub data_virtual: u64,
    pub other_data_virtual: u64,
    pub supervisor_virtual: u64,
    pub code_physical: u64,
    pub data_physical: u64,
    pub stack_physical: u64,
    scratch_virtual: u64,
    page_table: *mut u64,
    pub reserved_frames: [u64; 8],
}

impl Context {
    pub fn scratch_virtual(&self) -> u64 {
        self.scratch_virtual
    }
}

#[derive(Clone, Copy)]
pub enum ScratchProtection {
    ReadWriteNx,
    ReadOnlyNx,
}

pub const SCRATCH_PRESENT: u64 = 1;
pub const SCRATCH_WRITABLE: u64 = 1 << 1;
pub const SCRATCH_USER: u64 = 1 << 2;
pub const SCRATCH_NX: u64 = 1 << 63;

#[derive(Clone, Copy)]
pub enum ProbeOperation {
    Read { expected: Option<u64> },
    Write { value: u64, verify: bool },
}

pub unsafe fn prepare() -> Result<[Context; 2], &'static str> {
    unsafe {
        (core::ptr::addr_of_mut!(SUPERVISOR_PAGE).cast::<u64>())
            .write_volatile(SUPERVISOR_SENTINEL);
    }
    let supervisor_virtual = page_phys(core::ptr::addr_of!(SUPERVISOR_PAGE) as u64)?;
    let a = unsafe {
        make_context(
            1,
            core::ptr::addr_of_mut!(ROOT_A),
            core::ptr::addr_of_mut!(PDPT_A),
            core::ptr::addr_of_mut!(PD_A),
            core::ptr::addr_of_mut!(PT_A),
            core::ptr::addr_of_mut!(CODE_A),
            core::ptr::addr_of_mut!(DATA_A),
            core::ptr::addr_of_mut!(STACK_A),
            supervisor_virtual,
        )?
    };
    let b = unsafe {
        make_context(
            2,
            core::ptr::addr_of_mut!(ROOT_B),
            core::ptr::addr_of_mut!(PDPT_B),
            core::ptr::addr_of_mut!(PD_B),
            core::ptr::addr_of_mut!(PT_B),
            core::ptr::addr_of_mut!(CODE_B),
            core::ptr::addr_of_mut!(DATA_B),
            core::ptr::addr_of_mut!(STACK_B),
            supervisor_virtual,
        )?
    };
    let frames = [
        a.code_physical,
        a.data_physical,
        a.stack_physical,
        b.code_physical,
        b.data_physical,
        b.stack_physical,
    ];
    for i in 0..frames.len() {
        for j in (i + 1)..frames.len() {
            if frames[i] == frames[j] {
                return Err("contexts share a supposedly private physical frame");
            }
        }
    }
    Ok([a, b])
}

unsafe fn make_context(
    id: u8,
    root: *mut PageTable,
    pdpt: *mut PageTable,
    pd: *mut PageTable,
    pt: *mut PageTable,
    code: *mut Page,
    data: *mut Page,
    stack: *mut Page,
    supervisor_virtual: u64,
) -> Result<Context, &'static str> {
    let root_entries = unsafe { (*root).0.as_mut_ptr() };
    let pdpt_entries = unsafe { (*pdpt).0.as_mut_ptr() };
    let pd_entries = unsafe { (*pd).0.as_mut_ptr() };
    let pt_entries = unsafe { (*pt).0.as_mut_ptr() };
    for table in [root_entries, pdpt_entries, pd_entries, pt_entries] {
        for i in 0..512 {
            unsafe {
                table.add(i).write_volatile(0);
            }
        }
    }
    paging::seed_supervisor_entries(root_entries);

    let region = USER_BASE + id as u64 * CONTEXT_REGION;
    let code_va = region + 0x1000;
    let data_va = region + 0x3000;
    let stack_va = region + 0x5000;
    let pd_index = ((code_va >> 21) & 0x1ff) as usize;
    if ((data_va >> 21) & 0x1ff) as usize != pd_index
        || ((stack_va >> 21) & 0x1ff) as usize != pd_index
    {
        return Err("context pages cross the fixed page-table region");
    }

    unsafe {
        ptr::write_bytes((*code).0.as_mut_ptr(), 0x90, PAGE_SIZE as usize);
        (data as *mut u64).write_volatile(DATA_SENTINEL);
        ptr::write_bytes((*stack).0.as_mut_ptr(), 0, PAGE_SIZE as usize);
    }

    let root_phys = page_phys(root.cast::<u8>() as u64)?;
    let pdpt_phys = page_phys(pdpt.cast::<u8>() as u64)?;
    let pd_phys = page_phys(pd.cast::<u8>() as u64)?;
    let pt_phys = page_phys(pt.cast::<u8>() as u64)?;
    let code_phys = page_phys(code.cast::<u8>() as u64)?;
    let data_phys = page_phys(data.cast::<u8>() as u64)?;
    let stack_phys = page_phys(stack.cast::<u8>() as u64)?;
    unsafe {
        root_entries
            .add(1)
            .write_volatile(pdpt_phys | PRESENT | WRITABLE | USER);
        pdpt_entries
            .add(0)
            .write_volatile(pd_phys | PRESENT | WRITABLE | USER);
        pd_entries
            .add(pd_index)
            .write_volatile(pt_phys | PRESENT | WRITABLE | USER);
        pt_entries
            .add(((code_va >> 12) & 0x1ff) as usize)
            .write_volatile(code_phys | PRESENT | USER);
        pt_entries
            .add(((data_va >> 12) & 0x1ff) as usize)
            .write_volatile(data_phys | PRESENT | WRITABLE | USER | NX);
        pt_entries
            .add(((stack_va >> 12) & 0x1ff) as usize)
            .write_volatile(stack_phys | PRESENT | WRITABLE | USER | NX);
    }

    let protected = unsafe {
        [0usize, 2, 3, 128]
            .iter()
            .all(|index| root_entries.add(*index).read_volatile() & USER == 0)
    };
    let user_walk = unsafe {
        root_entries.add(1).read_volatile() & USER != 0
            && pdpt_entries.read_volatile() & USER != 0
            && pd_entries.add(pd_index).read_volatile() & USER != 0
            && pt_entries
                .add(((code_va >> 12) & 0x1ff) as usize)
                .read_volatile()
                & (PRESENT | USER | WRITABLE | NX)
                == (PRESENT | USER)
            && pt_entries
                .add(((data_va >> 12) & 0x1ff) as usize)
                .read_volatile()
                & (PRESENT | USER | WRITABLE | NX)
                == (PRESENT | USER | WRITABLE | NX)
            && pt_entries
                .add(((stack_va >> 12) & 0x1ff) as usize)
                .read_volatile()
                & (PRESENT | USER | WRITABLE | NX)
                == (PRESENT | USER | WRITABLE | NX)
    };
    if !protected || !user_walk {
        return Err("context page-table permission validation failed");
    }

    let other_region = USER_BASE + (if id == 1 { 2 } else { 1 }) * CONTEXT_REGION;
    Ok(Context {
        id,
        root_physical: root_phys,
        entry: code_va,
        stack_top: stack_va + PAGE_SIZE,
        code_pointer: unsafe { (*code).0.as_mut_ptr() },
        data_pointer: data.cast::<u64>(),
        data_virtual: data_va,
        other_data_virtual: other_region + 0x3000,
        supervisor_virtual,
        scratch_virtual: region + SCRATCH_OFFSET,
        page_table: pt_entries,
        reserved_frames: [
            root_phys,
            pdpt_phys,
            pd_phys,
            pt_phys,
            code_phys,
            data_phys,
            stack_phys,
            supervisor_virtual,
        ],
        code_physical: code_phys,
        data_physical: data_phys,
        stack_physical: stack_phys,
    })
}

pub fn scratch_virtual(context: Context) -> u64 {
    context.scratch_virtual
}

pub fn clear_task_a_static_mappings(
    context: Context,
    kernel_root: u64,
) -> Result<(), &'static str> {
    if context.id != 1 {
        return Err("application mapping requires fixed task A");
    }
    let entries = unsafe { core::slice::from_raw_parts_mut(context.page_table, 512) };
    for (va, physical) in [
        (context.entry, context.code_physical),
        (context.data_virtual, context.data_physical),
        (context.stack_top - PAGE_SIZE, context.stack_physical),
    ] {
        let index = ((va >> 12) & 0x1ff) as usize;
        let pte = entries[index];
        if pte & PRESENT == 0 || pte & 0x000f_ffff_ffff_f000 != physical {
            return Err("task A static PTE changed unexpectedly");
        }
    }
    for va in [
        context.entry,
        context.data_virtual,
        context.stack_top - PAGE_SIZE,
    ] {
        let index = ((va >> 12) & 0x1ff) as usize;
        entries[index] = 0;
    }
    paging::activate(context.root_physical);
    unsafe {
        for va in [
            context.entry,
            context.data_virtual,
            context.stack_top - PAGE_SIZE,
        ] {
            core::arch::asm!("invlpg [{}]", in(reg) va, options(nostack, preserves_flags));
        }
    }
    paging::activate(kernel_root);
    Ok(())
}

pub fn task_a_static_mappings_restored(context: Context) -> bool {
    if context.id != 1 {
        return false;
    }
    [
        (context.entry, context.code_physical, PRESENT | USER),
        (
            context.data_virtual,
            context.data_physical,
            PRESENT | USER | WRITABLE | NX,
        ),
        (
            context.stack_top - PAGE_SIZE,
            context.stack_physical,
            PRESENT | USER | WRITABLE | NX,
        ),
    ]
    .iter()
    .all(|(va, physical, expected)| {
        let pte = unsafe {
            context
                .page_table
                .add(((va >> 12) & 0x1ff) as usize)
                .read_volatile()
        };
        pte & (PRESENT | USER | WRITABLE | NX) == *expected
            && pte & 0x000f_ffff_ffff_f000 == *physical
    })
}

pub fn validate_application_slots(
    context: Context,
    plan: &protoos_elf64::Plan,
    stack_va: u64,
    guard_va: u64,
) -> Result<(), &'static str> {
    if context.id != 1 {
        return Err("M-04 page-table context is not task A");
    }
    let code_va = context.entry;
    let data_va = context.data_virtual;
    let static_stack_va = context.stack_top - PAGE_SIZE;
    let check = |va: u64| -> Result<(), &'static str> {
        let pte = unsafe {
            context
                .page_table
                .add(((va >> 12) & 0x1ff) as usize)
                .read_volatile()
        };
        let expected = if va == code_va {
            Some(context.code_physical)
        } else if va == data_va {
            Some(context.data_physical)
        } else if va == static_stack_va {
            Some(context.stack_physical)
        } else {
            None
        };
        match expected {
            Some(frame) if pte & PRESENT != 0 && pte & 0x000f_ffff_ffff_f000 == frame => Ok(()),
            Some(_) => Err("task A static mapping changed before application load"),
            None if pte & PRESENT == 0 => Ok(()),
            None => Err("application target page table slot already occupied"),
        }
    };
    for segment in &plan.segments[..plan.segment_count] {
        let start = segment.vaddr & !(PAGE_SIZE - 1);
        let end = segment
            .vaddr
            .checked_add(segment.memsz)
            .and_then(|v| v.checked_add(PAGE_SIZE - 1))
            .ok_or("application range overflow")?
            & !(PAGE_SIZE - 1);
        let mut va = start;
        while va < end {
            if va == guard_va || va == stack_va {
                return Err("application segment overlaps stack or guard");
            }
            check(va)?;
            va = va
                .checked_add(PAGE_SIZE)
                .ok_or("application page iteration overflow")?;
        }
    }
    check(stack_va)?;
    let guard = unsafe {
        context
            .page_table
            .add(((guard_va >> 12) & 0x1ff) as usize)
            .read_volatile()
    };
    if guard & PRESENT != 0 {
        return Err("application guard page is mapped");
    }
    Ok(())
}

pub fn restore_task_a_static_mappings(
    context: Context,
    kernel_root: u64,
) -> Result<(), &'static str> {
    if context.id != 1 {
        return Err("application rollback context is not task A");
    }
    for (va, physical, flags) in [
        (context.entry, context.code_physical, PRESENT | USER),
        (
            context.data_virtual,
            context.data_physical,
            PRESENT | WRITABLE | USER | NX,
        ),
        (
            context.stack_top - PAGE_SIZE,
            context.stack_physical,
            PRESENT | WRITABLE | USER | NX,
        ),
    ] {
        let pte = unsafe { context.page_table.add(((va >> 12) & 0x1ff) as usize) };
        if unsafe { pte.read_volatile() } & PRESENT != 0 {
            return Err("rollback static mapping slot occupied");
        }
        unsafe {
            pte.write_volatile(physical | flags);
        }
    }
    paging::activate(context.root_physical);
    unsafe {
        for va in [
            context.entry,
            context.data_virtual,
            context.stack_top - PAGE_SIZE,
        ] {
            core::arch::asm!("invlpg [{}]", in(reg) va, options(nostack, preserves_flags));
        }
    }
    paging::activate(kernel_root);
    Ok(())
}

pub fn map_application_page(
    context: Context,
    va: u64,
    lease: Lease,
    flags: u32,
) -> Result<(), &'static str> {
    if context.id != 1
        || va & (PAGE_SIZE - 1) != 0
        || va < protoos_elf64::TASK_A_BASE
        || va >= protoos_elf64::TASK_A_END
    {
        return Err("application page outside task A fixed window");
    }
    if crate::arch::x86_64::memory::validate_map(lease).is_err() || lease.owner != context.id {
        return Err("application frame lease invalid");
    }
    if flags & !7 != 0 || flags & 3 == 3 {
        return Err("application leaf permissions invalid");
    }
    let index = ((va >> 12) & 0x1ff) as usize;
    let pte = unsafe { context.page_table.add(index) };
    if unsafe { pte.read_volatile() } & PRESENT != 0 {
        return Err("application PTE slot already occupied");
    }
    let mut value = lease.frame as u64 * PAGE_SIZE | PRESENT | USER;
    if flags & 2 != 0 {
        value |= WRITABLE;
    }
    if flags & 1 == 0 {
        value |= NX;
    }
    unsafe {
        pte.write_volatile(value);
    }
    Ok(())
}

/// Verify the final leaf mapping against the validated ELF permissions and frame lease.
pub fn validate_application_page(
    context: Context,
    va: u64,
    lease: Lease,
    flags: u32,
) -> Result<(), &'static str> {
    if context.id != 1
        || va & (PAGE_SIZE - 1) != 0
        || crate::arch::x86_64::memory::validate_live(lease).is_err()
        || lease.owner != context.id
        || flags & !7 != 0
        || flags & 3 == 3
    {
        return Err("application mapping validation input invalid");
    }
    let index = ((va >> 12) & 0x1ff) as usize;
    let value = unsafe { context.page_table.add(index).read_volatile() };
    let expected_frame = lease.frame as u64 * PAGE_SIZE;
    let expected_write = flags & 2 != 0;
    let expected_execute = flags & 1 != 0;
    if value & PRESENT == 0
        || value & 0x000f_ffff_ffff_f000 != expected_frame
        || value & USER == 0
        || (value & WRITABLE != 0) != expected_write
        || (value & NX == 0) != expected_execute
    {
        return Err("application leaf does not match validated permissions");
    }
    Ok(())
}

pub fn application_page_absent(context: Context, va: u64) -> Result<bool, &'static str> {
    if context.id != 1 || va & (PAGE_SIZE - 1) != 0 {
        return Err("application absence check input invalid");
    }
    let index = ((va >> 12) & 0x1ff) as usize;
    Ok(unsafe { context.page_table.add(index).read_volatile() } & PRESENT == 0)
}

pub fn unmap_application_page(
    context: Context,
    va: u64,
    lease: Lease,
    kernel_root: u64,
) -> Result<(), &'static str> {
    if context.id != 1
        || crate::arch::x86_64::memory::validate_live(lease).is_err()
        || lease.owner != context.id
    {
        return Err("application unmap lease invalid");
    }
    let index = ((va >> 12) & 0x1ff) as usize;
    let pte = unsafe { context.page_table.add(index) };
    let value = unsafe { pte.read_volatile() };
    if value & PRESENT == 0 || value & 0x000f_ffff_ffff_f000 != lease.frame as u64 * PAGE_SIZE {
        return Err("application PTE does not match lease");
    }
    unsafe {
        pte.write_volatile(0);
    }
    paging::activate(context.root_physical);
    unsafe {
        core::arch::asm!("invlpg [{}]", in(reg) va, options(nostack, preserves_flags));
    }
    paging::activate(kernel_root);
    Ok(())
}

pub fn map_scratch(
    context: Context,
    lease: Lease,
    protection: ScratchProtection,
) -> Result<(), &'static str> {
    let flags = match protection {
        ScratchProtection::ReadWriteNx => {
            SCRATCH_PRESENT | SCRATCH_WRITABLE | SCRATCH_USER | SCRATCH_NX
        }
        ScratchProtection::ReadOnlyNx => SCRATCH_PRESENT | SCRATCH_USER | SCRATCH_NX,
    };
    map_scratch_request(context, lease, context.scratch_virtual, flags)
}

/// Checked, private request path retained so malformed requests can be tested
/// for rejection atomicity. Only the one pre-reserved scratch page is accepted.
pub fn map_scratch_request(
    context: Context,
    lease: Lease,
    requested_va: u64,
    flags: u64,
) -> Result<(), &'static str> {
    if context.id != 1 && context.id != 2 {
        return Err("scratch mapping context is not one of the two fixed contexts");
    }
    if crate::arch::x86_64::memory::validate_map(lease).is_err() {
        return Err("scratch mapping lease is not currently allocatable");
    }
    if lease.owner != context.id || (lease.frame as u64 * PAGE_SIZE) & (PAGE_SIZE - 1) != 0 {
        return Err("scratch mapping owner or frame alignment invalid");
    }
    let expected_va = USER_BASE + context.id as u64 * CONTEXT_REGION + SCRATCH_OFFSET;
    if requested_va >= 0x0000_8000_0000_0000
        || requested_va & (PAGE_SIZE - 1) != 0
        || requested_va != expected_va
    {
        return Err("scratch mapping address invalid");
    }
    let valid_flags = flags == (SCRATCH_PRESENT | SCRATCH_USER | SCRATCH_NX)
        || flags == (SCRATCH_PRESENT | SCRATCH_WRITABLE | SCRATCH_USER | SCRATCH_NX);
    if !valid_flags {
        return Err("scratch mapping protection invalid");
    }
    let index = ((requested_va >> 12) & 0x1ff) as usize;
    let pte = unsafe { context.page_table.add(index) };
    if unsafe { pte.read_volatile() } & PRESENT != 0 {
        return Err("scratch page table slot occupied");
    }
    unsafe {
        pte.write_volatile(lease.frame as u64 * PAGE_SIZE | flags);
    }
    Ok(())
}

pub fn scratch_pte(context: Context) -> u64 {
    let index = ((context.scratch_virtual >> 12) & 0x1ff) as usize;
    unsafe { context.page_table.add(index).read_volatile() }
}

pub unsafe fn unmap_scratch(
    context: Context,
    lease: Lease,
    kernel_root: u64,
) -> Result<(), &'static str> {
    if crate::arch::x86_64::memory::validate_live(lease).is_err() {
        return Err("scratch unmap lease is not live");
    }
    if lease.owner != context.id {
        return Err("scratch unmap owner invalid");
    }
    let index = ((context.scratch_virtual >> 12) & 0x1ff) as usize;
    let pte = unsafe { context.page_table.add(index) };
    let value = unsafe { pte.read_volatile() };
    if value & PRESENT == 0 || value & 0x000f_ffff_ffff_f000 != lease.frame as u64 * PAGE_SIZE {
        return Err("scratch unmap lease does not match PTE");
    }
    unsafe {
        pte.write_volatile(0);
    }
    paging::activate(context.root_physical);
    unsafe {
        core::arch::asm!("invlpg [{}]", in(reg) context.scratch_virtual, options(nostack, preserves_flags));
    }
    paging::activate(kernel_root);
    Ok(())
}

pub unsafe fn prepare_probe(context: Context, test_id: u8, target: u64, operation: ProbeOperation) {
    let bytes = user_probe(test_id, target, operation);
    unsafe {
        ptr::write_bytes(context.code_pointer, 0x90, PAGE_SIZE as usize);
        ptr::copy_nonoverlapping(bytes.as_ptr(), context.code_pointer, bytes.len());
    }
}

pub unsafe fn read_data(context: Context) -> u64 {
    unsafe { context.data_pointer.read_volatile() }
}

pub unsafe fn supervisor_sentinel() -> u64 {
    unsafe { (core::ptr::addr_of!(SUPERVISOR_PAGE).cast::<u64>()).read_volatile() }
}

pub fn supervisor_sentinel_value() -> u64 {
    SUPERVISOR_SENTINEL
}

#[cfg(feature = "r2")]
pub fn supervisor_sentinel_physical() -> Result<u64, &'static str> {
    page_phys(core::ptr::addr_of!(SUPERVISOR_PAGE) as u64)
}
pub fn initial_data_value() -> u64 {
    DATA_SENTINEL
}

fn page_phys(virtual_address: u64) -> Result<u64, &'static str> {
    let physical = paging::physical_address(virtual_address)? & !0xfff;
    if physical & (PAGE_SIZE - 1) != 0 {
        return Err("context frame is not aligned");
    }
    Ok(physical)
}

fn user_probe(test_id: u8, target: u64, operation: ProbeOperation) -> [u8; 128] {
    let mut code = [0x90; 128];
    let mut cursor = 0usize;
    append(&mut code, &mut cursor, &[0xb8, test_id, 0, 0, 0]); // mov eax, test ID
    append(&mut code, &mut cursor, &[0xcd, 0x81]); // trusted probe announcement
    append(&mut code, &mut cursor, &[0x48, 0xb8]);
    append(&mut code, &mut cursor, &target.to_le_bytes()); // movabs rax, target
    let mut conditional: Option<usize> = None;
    match operation {
        ProbeOperation::Read { expected } => {
            append(&mut code, &mut cursor, &[0x48, 0x8b, 0x08]); // mov rcx, [rax]
            if let Some(expected) = expected {
                append(&mut code, &mut cursor, &[0x48, 0xbb]);
                append(&mut code, &mut cursor, &expected.to_le_bytes());
                append(&mut code, &mut cursor, &[0x48, 0x39, 0xd9]); // cmp rcx, rbx
                conditional = Some(cursor);
                append(&mut code, &mut cursor, &[0x75, 0]);
            }
        }
        ProbeOperation::Write { value, verify } => {
            append(&mut code, &mut cursor, &[0x48, 0xbb]);
            append(&mut code, &mut cursor, &value.to_le_bytes());
            append(&mut code, &mut cursor, &[0x48, 0x89, 0x18]); // mov [rax], rbx
            if verify {
                append(&mut code, &mut cursor, &[0x48, 0x8b, 0x08]);
                append(&mut code, &mut cursor, &[0x48, 0x39, 0xd9]);
                conditional = Some(cursor);
                append(&mut code, &mut cursor, &[0x75, 0]);
            }
        }
    }
    append(
        &mut code,
        &mut cursor,
        &[0xb8, 1, 0, 0, 0, 0xcd, 0x80, 0x0f, 0x0b],
    );
    if let Some(jump) = conditional {
        let failure = cursor;
        code[jump + 1] = (failure - (jump + 2)) as u8;
        append(
            &mut code,
            &mut cursor,
            &[0x31, 0xc0, 0xcd, 0x80, 0x0f, 0x0b],
        );
    }
    code
}

fn append(output: &mut [u8; 128], cursor: &mut usize, bytes: &[u8]) {
    output[*cursor..*cursor + bytes.len()].copy_from_slice(bytes);
    *cursor += bytes.len();
}
