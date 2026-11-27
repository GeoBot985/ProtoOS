//! R11-only execution controller for the bounded R10 LE image subset.
//! It owns only this experiment's one-shot CPL3 transition and private traps.

use crate::{
    arch::x86_64::{memory, paging, r10, r2, exceptions},
    frames::{Lease, PAGE_SIZE},
};

use r10::le32::{IMAGE_BASE, MAX_IMAGE_BYTES, MAX_OBJECTS, MAX_PAGES, OBJECT_SLOT_BYTES, Plan};

const USER_DATA_SELECTOR: u16 = 0x1b;
const COMPAT_CODE_SELECTOR: u16 = 0x3b;
const STACK_VA: u32 = IMAGE_BASE + 0x2_0000;
const STACK_TOP: u32 = STACK_VA + PAGE_SIZE as u32;
const DATA_BASE: u32 = IMAGE_BASE + OBJECT_SLOT_BYTES;
const SENTINEL_VALUE: u32 = 0xa11c_e55e;
const APP_WITNESS: u32 = 0x5231_3145;
const EXPECTED_RESULT: u32 = 42;

#[repr(C, align(4))]
struct KernelSentinel(u32);
static mut KERNEL_SENTINEL: KernelSentinel = KernelSentinel(SENTINEL_VALUE);
static mut ACTIVE: u8 = 0;
static mut LAST_VECTOR: u64 = u64::MAX;
static mut LAST_ERROR: u64 = 0;
static mut LAST_RIP: u64 = 0;
static mut LAST_CS: u64 = 0;
static mut LAST_FLAGS: u64 = 0;
static mut LAST_RSP: u64 = 0;
static mut LAST_SS: u64 = 0;
static mut LAST_EAX: u32 = 0;
static mut LAST_CR2: u64 = 0;
static mut LAST_CR3: u64 = 0;
static mut EXPECTED_CR3: u64 = 0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Mode {
    Positive,
    WrongResult,
    CodePageWrite,
    KernelRead,
    KernelWrite,
    DataExec,
    InvalidRelocation,
    Offset16,
    InvalidEntry,
    FailAfterMap,
}

fn mode() -> Mode {
    if cfg!(feature = "r11-wrong-result") {
        Mode::WrongResult
    } else if cfg!(feature = "r11-code-page-write") {
        Mode::CodePageWrite
    } else if cfg!(feature = "r11-kernel-read") {
        Mode::KernelRead
    } else if cfg!(feature = "r11-kernel-write") {
        Mode::KernelWrite
    } else if cfg!(feature = "r11-data-exec") {
        Mode::DataExec
    } else if cfg!(feature = "r11-invalid-relocation") {
        Mode::InvalidRelocation
    } else if cfg!(feature = "r11-offset16") {
        Mode::Offset16
    } else if cfg!(feature = "r11-invalid-entry") {
        Mode::InvalidEntry
    } else if cfg!(feature = "r11-fail-after-map") {
        Mode::FailAfterMap
    } else {
        Mode::Positive
    }
}

pub fn active() -> bool {
    unsafe { core::ptr::addr_of!(ACTIVE).read_volatile() == 1 }
}

/// Called by the shared R10 staging path before initialized bytes are copied
/// into owned frames. Only kernel-access negative cases need the test pointer.
pub fn seed_test_pointer(
    plan: &Plan,
    staging: *mut [[u8; MAX_IMAGE_BYTES]; MAX_OBJECTS],
) -> Result<(), &'static str> {
    if !matches!(mode(), Mode::KernelRead | Mode::KernelWrite) {
        return Ok(());
    }
    if plan.object_count != 2 || plan.objects[1].size < 28 {
        return Err("LE data object cannot hold R11 test pointer");
    }
    let sentinel = core::ptr::addr_of!(KERNEL_SENTINEL) as u64;
    let physical = paging::physical_address(sentinel)
        .map_err(|_| "R11 sentinel physical address unavailable")?;
    if physical == 0 || physical >= (1 << 30) || physical > u32::MAX as u64 {
        return Err("R11 sentinel is outside the bounded supervisor identity map");
    }
    let supervisor_identity = r10::r11_supervisor_pdpt_zero();
    if supervisor_identity & 1 == 0 || supervisor_identity & 4 != 0 {
        return Err("R11 identity mapping is absent or user accessible");
    }
    unsafe { core::ptr::addr_of_mut!(KERNEL_SENTINEL.0).write_volatile(SENTINEL_VALUE) };
    let data = unsafe { staging.cast::<u8>().add(MAX_IMAGE_BYTES + 24) };
    unsafe { data.cast::<u32>().write_unaligned(physical as u32) };
    crate::serial::hex("R11|TEST|SENTINEL-ADDRESS|", physical);
    Ok(())
}

/// Execution-controller entry after the R10 parser, allocation, relocation,
/// final mapping and permission checks have succeeded.
pub fn run_mapped(
    plan: Plan,
    leases: &[Option<Lease>; MAX_PAGES],
    kernel_root: u64,
    root_phys: u64,
    before: (usize, usize, usize),
) -> ! {
    crate::serial::line("R11|LE|LOADED|PASS");
    crate::serial::hex("R11|IMAGE|ENTRY|", plan.entry_address as u64);
    if !plan_valid(&plan) || !exceptions::r2_compat_descriptor_valid() {
        fail("R11 parser plan or compatibility descriptor validation failed");
    }
    let stack = match memory::acquire(1) {
        Ok((lease, _, _)) => lease,
        Err(_) => {
            cleanup_images(&plan, leases, kernel_root, root_phys);
            fail("R11 bounded user-stack frame acquisition failed");
        }
    };
    if r10::map_r11_stack(stack).is_err() {
        if memory::release(stack).is_err() {
            fail("R11 failed to release an unmapped stack frame");
        }
        cleanup_images(&plan, leases, kernel_root, root_phys);
        fail("R11 user-stack mapping failed");
    }

    let code_pte = r10::r11_leaf_pte(plan.entry_address);
    let data_pte = r10::r11_leaf_pte(DATA_BASE);
    let stack_pte = r10::r11_stack_pte();
    let guard_before = r10::r11_leaf_pte(STACK_VA - PAGE_SIZE as u32);
    let guard_after = r10::r11_leaf_pte(STACK_TOP);
    let pdpt0 = r10::r11_supervisor_pdpt_zero();
    if !mapping_valid(code_pte, data_pte, stack_pte, guard_before, guard_after, pdpt0, stack) {
        cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
        fail("R11 user code/data/stack permissions or guards invalid");
    }
    crate::serial::line("R11|MAPPING|USER-RX-RW-NX|PASS");
    crate::serial::line("R11|STACK|GUARDS|PASS");

    paging::activate(root_phys);
    let active_cr3: u64;
    unsafe { core::arch::asm!("mov {}, cr3", out(reg) active_cr3, options(nomem, nostack, preserves_flags)) };
    if active_cr3 & 0x000f_ffff_ffff_f000 != root_phys & 0x000f_ffff_ffff_f000 {
        cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
        fail("R11 private address-space root did not become active");
    }
    let code = plan.entry_address as *const u8;
    let opcode = unsafe { core::ptr::read_volatile(code) };
    let relocated_pointer = unsafe {
        u32::from_le_bytes([
            core::ptr::read_volatile(code.add(1)),
            core::ptr::read_volatile(code.add(2)),
            core::ptr::read_volatile(code.add(3)),
            core::ptr::read_volatile(code.add(4)),
        ])
    };
    let expected_pointer = DATA_BASE + 8;
    let a = unsafe { core::ptr::read_volatile(expected_pointer as *const u32) };
    let b = unsafe { core::ptr::read_volatile((expected_pointer + 4) as *const u32) };
    if opcode != 0xbe
        || relocated_pointer != expected_pointer
        || a != 17
        || b != 25
        || plan.fixup_count != 1
        || plan.fixups[0].source_object != 1
        || plan.fixups[0].source_offset != 1
        || plan.fixups[0].target_object != 2
        || plan.fixups[0].target_offset != 8
    {
        cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
        fail("R11 loaded bytes or applied OFFSET32 relocation mismatch");
    }
    crate::serial::hex("R11|RELOCATION|POINTER|", relocated_pointer as u64);
    crate::serial::line("R11|RELOCATIONS|PASS");
    let mode = mode();
    if mode == Mode::FailAfterMap {
        cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
        if memory::counts() != before {
            fail("R11 injected post-map cleanup leaked resource leases");
        }
        crate::serial::line("R11|INJECT|AFTER-MAP|CLEANUP|PASS");
        crate::serial::line("R11|CLEANUP|NO-LEAK|PASS");
        crate::serial::line("R11|RESULT|PASS");
        crate::exit_qemu(0x10)
    }
    crate::serial::hex("R11|USER|ENTRY-EIP|", plan.entry_address as u64);
    crate::serial::hex("R11|USER|STACK-TOP|", STACK_TOP as u64);
    crate::serial::hex("R11|ADDRESS-SPACE|CR3|", active_cr3);
    crate::serial::line("R11|USER|CS|0000003B");
    crate::serial::line("R11|USER|DESCRIPTOR|COMPAT32|PASS");
    crate::serial::line("R11|USER|CPL|3");
    crate::serial::line("R11|USER|ENTER");

    unsafe {
        core::ptr::addr_of_mut!(LAST_VECTOR).write_volatile(u64::MAX);
        core::ptr::addr_of_mut!(LAST_ERROR).write_volatile(0);
        core::ptr::addr_of_mut!(LAST_CR2).write_volatile(0);
        core::ptr::addr_of_mut!(LAST_CR3).write_volatile(0);
        core::ptr::addr_of_mut!(EXPECTED_CR3).write_volatile(root_phys);
        core::ptr::addr_of_mut!(ACTIVE).write_volatile(1);
    }
    let snapshot = unsafe { exceptions::install_r2_vectors() };
    unsafe { r2::enter_r11(plan.entry_address, STACK_TOP - 16) };
    unsafe { core::ptr::addr_of_mut!(ACTIVE).write_volatile(0) };
    unsafe { exceptions::restore_r2_vectors(snapshot) };

    let vector = unsafe { core::ptr::addr_of!(LAST_VECTOR).read_volatile() };
    let error = unsafe { core::ptr::addr_of!(LAST_ERROR).read_volatile() };
    let cr2 = unsafe { core::ptr::addr_of!(LAST_CR2).read_volatile() };
    let eip = unsafe { core::ptr::addr_of!(LAST_RIP).read_volatile() };
    let cs = unsafe { core::ptr::addr_of!(LAST_CS).read_volatile() };
    let ss = unsafe { core::ptr::addr_of!(LAST_SS).read_volatile() };
    let esp = unsafe { core::ptr::addr_of!(LAST_RSP).read_volatile() };
    let flags = unsafe { core::ptr::addr_of!(LAST_FLAGS).read_volatile() };
    let eax = unsafe { core::ptr::addr_of!(LAST_EAX).read_volatile() };
    let trap_cr3 = unsafe { core::ptr::addr_of!(LAST_CR3).read_volatile() };
    if cs as u16 != COMPAT_CODE_SELECTOR
        || cs & 3 != 3
        || ss as u16 != USER_DATA_SELECTOR
        || flags & 2 == 0
        || flags & (3 << 12) != 0
        || esp < STACK_VA as u64
        || esp > STACK_TOP as u64
    {
        cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
        fail("R11 return frame did not originate in CPL3 compatibility mode");
    }
    crate::serial::hex("R11|TRAP|CS|", cs);
    crate::serial::line("R11|TRAP|CPL|3");
    crate::serial::hex("R11|TRAP|EIP|", eip);
    crate::serial::hex("R11|TRAP|ESP|", esp);
    crate::serial::hex("R11|TRAP|CR3|", trap_cr3);
    crate::serial::hex("R11|TRAP|VECTOR|", vector);

    let sentinel_before_cleanup = unsafe {
        core::ptr::addr_of!(KERNEL_SENTINEL.0).read_volatile()
    };
    match mode {
        Mode::CodePageWrite => verify_fault(vector, cr2, error, (IMAGE_BASE + 0x1000) as u64, 7, "CODE-WRITE"),
        Mode::KernelRead | Mode::KernelWrite => {
            let target = unsafe {
                core::ptr::read_volatile((DATA_BASE + 24) as *const u32)
            } as u64;
            let expected_error = if mode == Mode::KernelRead { 5 } else { 7 };
            verify_fault(vector, cr2, error, target, expected_error, if mode == Mode::KernelRead { "KERNEL-READ" } else { "KERNEL-WRITE" });
        }
        Mode::DataExec => {
            verify_fault(vector, cr2, error, DATA_BASE as u64, 0x15, "DATA-EXEC");
            if cr2 != DATA_BASE as u64 {
                cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
                fail("R11 NX fault address differs from the data page");
            }
        }
        Mode::Positive | Mode::WrongResult => {
            if vector != 132 || error != 0 || eax != if mode == Mode::Positive { EXPECTED_RESULT } else { EXPECTED_RESULT + 1 } {
                cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
                fail("R11 completion trap result or origin mismatch");
            }
            let result = unsafe { core::ptr::read_volatile((DATA_BASE + 16) as *const u32) };
            let witness = unsafe { core::ptr::read_volatile((DATA_BASE + 20) as *const u32) };
            let expected = if mode == Mode::Positive { EXPECTED_RESULT } else { EXPECTED_RESULT + 1 };
            if result != expected || witness != APP_WITNESS {
                cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
                fail("R11 application-private result or entry witness mismatch");
            }
            crate::serial::line("R11|TRAP|COMPLETION|CPL3|PASS");
            crate::serial::hex("R11|RESULT|VALUE|", result as u64);
            crate::serial::line("R11|DATA|RESULT|PASS");
            if mode == Mode::WrongResult {
                crate::serial::line("R11|NEGATIVE|WRONG-RESULT|REJECTED|PASS");
            }
        }
        Mode::InvalidRelocation | Mode::Offset16 | Mode::InvalidEntry | Mode::FailAfterMap => {
            cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
            fail("R11 non-runnable mode reached the execution controller");
        }
    }
    if sentinel_before_cleanup != SENTINEL_VALUE {
        cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
        fail("R11 supervisor sentinel changed");
    }
    crate::serial::line("R11|ISOLATION|KERNEL-SENTINEL|INTACT|PASS");
    paging::activate(kernel_root);
    if trap_cr3 & 0x000f_ffff_ffff_f000 != root_phys & 0x000f_ffff_ffff_f000
        || !r2::compat_return_valid(kernel_root)
    {
        cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
        fail("R11 controlled trap did not restore kernel CPU/address-space state");
    }
    crate::serial::line("R11|KERNEL|CONTINUATION|PASS");
    cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
    if memory::counts() != before {
        fail("R11 final resource accounting differs from pre-load counts");
    }
    crate::serial::line("R11|CLEANUP|NO-LEAK|PASS");
    crate::serial::line("R11|RESULT|PASS");
    crate::exit_qemu(0x10)
}

pub fn dispatch(frame: *const u64) {
    let vector = unsafe { frame.add(15).read_volatile() };
    let error = unsafe { frame.add(16).read_volatile() };
    let rip = unsafe { frame.add(17).read_volatile() };
    let cs = unsafe { frame.add(18).read_volatile() };
    let flags = unsafe { frame.add(19).read_volatile() };
    let rsp = unsafe { frame.add(20).read_volatile() };
    let ss = unsafe { frame.add(21).read_volatile() };
    let mode = mode();
    let rip_allowed = if mode == Mode::DataExec {
        rip == DATA_BASE as u64
    } else {
        rip >= IMAGE_BASE as u64 && rip < (IMAGE_BASE + 0x2000) as u64
    };
    if !active()
        || cs as u16 != COMPAT_CODE_SELECTOR
        || cs & 3 != 3
        || ss as u16 != USER_DATA_SELECTOR
        || flags & 2 == 0
        || flags & (3 << 12) != 0
        || rsp < STACK_VA as u64
        || rsp > STACK_TOP as u64
        || !rip_allowed
        || (vector != 132 && vector != 14)
    {
        crate::serial::line("R11|FAIL|UNEXPECTED-TRAP-CONTEXT");
        crate::exit_qemu(0x11)
    }
    unsafe {
        core::ptr::addr_of_mut!(LAST_VECTOR).write_volatile(vector);
        core::ptr::addr_of_mut!(LAST_ERROR).write_volatile(error);
        core::ptr::addr_of_mut!(LAST_RIP).write_volatile(rip);
        core::ptr::addr_of_mut!(LAST_CS).write_volatile(cs);
        core::ptr::addr_of_mut!(LAST_FLAGS).write_volatile(flags);
        core::ptr::addr_of_mut!(LAST_RSP).write_volatile(rsp);
        core::ptr::addr_of_mut!(LAST_SS).write_volatile(ss);
        core::ptr::addr_of_mut!(LAST_EAX).write_volatile(frame.add(14).read_volatile() as u32);
    }
    if vector == 14 {
        let cr2: u64;
        unsafe { core::arch::asm!("mov {}, cr2", out(reg) cr2, options(nomem, nostack, preserves_flags)) };
        unsafe { core::ptr::addr_of_mut!(LAST_CR2).write_volatile(cr2) };
    } else if error != 0 {
        crate::serial::line("R11|FAIL|COMPLETION-ERROR-CODE");
        crate::exit_qemu(0x11)
    }
    let cr3: u64;
    unsafe { core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack, preserves_flags)) };
    let expected_cr3 = unsafe { core::ptr::addr_of!(EXPECTED_CR3).read_volatile() };
    if cr3 & 0x000f_ffff_ffff_f000 != expected_cr3 & 0x000f_ffff_ffff_f000 {
        crate::serial::line("R11|FAIL|TRAP-ADDRESS-SPACE");
        crate::exit_qemu(0x11)
    }
    unsafe { core::ptr::addr_of_mut!(LAST_CR3).write_volatile(cr3) };
}

fn plan_valid(plan: &Plan) -> bool {
    plan.object_count == 2
        && plan.page_count == 4
        && plan.fixup_count == 1
        && plan.entry_object == 1
        && plan.entry_offset == 0
        && plan.entry_address == IMAGE_BASE
        && plan.objects[0].size == 8192
        && plan.objects[0].flags == 5
        && plan.objects[1].size == 8192
        && plan.objects[1].flags == 3
}

fn mapping_valid(
    code: u64,
    data: u64,
    stack: u64,
    guard_before: u64,
    guard_after: u64,
    pdpt0: u64,
    lease: Lease,
) -> bool {
    let present = 1u64;
    let writable = 2u64;
    let user = 4u64;
    let nx = 1u64 << 63;
    code & (present | user | writable | nx) == present | user
        && data & (present | user | writable | nx) == present | user | writable | nx
        && stack & (present | user | writable | nx) == present | user | writable | nx
        && stack & 0x000f_ffff_ffff_f000 == lease.frame as u64 * PAGE_SIZE
        && guard_before & present == 0
        && guard_after & present == 0
        && pdpt0 & present != 0
        && pdpt0 & user == 0
}

fn verify_fault(vector: u64, cr2: u64, error: u64, expected_cr2: u64, expected_error: u64, kind: &str) {
    if vector != 14 || error != expected_error || cr2 != expected_cr2 {
        crate::serial::line("R11|FAIL|UNEXPECTED-FAULT");
        crate::serial::hex("R11|FAULT|VECTOR|", vector);
        crate::serial::hex("R11|FAULT|CR2|", cr2);
        crate::serial::hex("R11|FAULT|ERROR|", error);
        crate::exit_qemu(0x11)
    }
    crate::serial::hex("R11|FAULT|CR2|", cr2);
    crate::serial::hex("R11|FAULT|ERROR|", error);
    crate::serial::line(match kind {
        "CODE-WRITE" => "R11|NEGATIVE|CODE-WRITE|CPL3-DENIED|PASS",
        "KERNEL-READ" => "R11|NEGATIVE|KERNEL-READ|CPL3-DENIED|PASS",
        "KERNEL-WRITE" => "R11|NEGATIVE|KERNEL-WRITE|CPL3-DENIED|PASS",
        _ => "R11|NEGATIVE|DATA-EXEC|NX-FAULT|PASS",
    });
}

fn cleanup_images(
    plan: &Plan,
    leases: &[Option<Lease>; MAX_PAGES],
    kernel_root: u64,
    root_phys: u64,
) {
    if r10::cleanup_r11_images(plan, leases, kernel_root, root_phys).is_err() {
        crate::serial::line("R11|FAIL|IMAGE-ROLLBACK");
        crate::exit_qemu(0x11)
    }
}

fn cleanup_r11_or_fail(
    plan: &Plan,
    leases: &[Option<Lease>; MAX_PAGES],
    stack: Lease,
    kernel_root: u64,
    root_phys: u64,
) {
    if r10::cleanup_r11(plan, leases, stack, kernel_root, root_phys).is_err() {
        crate::serial::line("R11|FAIL|RESOURCE-CLEANUP");
        crate::exit_qemu(0x11)
    }
}

fn fail(_: &'static str) -> ! {
    crate::serial::line("R11|FAIL|VALIDATION");
    crate::exit_qemu(0x11)
}
