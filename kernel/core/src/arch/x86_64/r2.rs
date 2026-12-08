//! Disposable R2-only compatibility-mode proof. This is not a process ABI.
use core::arch::asm;

use super::{contexts, exceptions, paging};

const PAGE: u64 = 4096;
const PRESENT: u64 = 1;
const WRITABLE: u64 = 1 << 1;
const USER: u64 = 1 << 2;
const NX: u64 = 1 << 63;
const COMPAT_CODE: u16 = 0x3b;
const USER_DATA_SELECTOR: u16 = 0x1b;
const CODE_VA: u64 = 0x4000_1000;
const STACK_VA: u64 = 0x4000_5000;
const EXPECTED: u32 = 0x1459_9ee3;
const MODE_POSITIVE: u32 = 0;
const MODE_READ_FAULT: u32 = 1;
const MODE_WRITE_FAULT: u32 = 2;
const MODE_WRONG_RESULT: u32 = 3;

#[repr(C, align(4096))]
struct Page([u8; 4096]);

#[repr(C, align(4096))]
struct Table([u64; 512]);

static mut R2_ROOT: Table = Table([0; 512]);
static mut R2_PDPT: Table = Table([0; 512]);
static mut R2_PD: Table = Table([0; 512]);
static mut R2_PT: Table = Table([0; 512]);
static mut R2_CODE: Page = Page([0; 4096]);
static mut R2_DATA: Page = Page([0; 4096]);
static mut R2_STACK: Page = Page([0; 4096]);

#[unsafe(no_mangle)]
pub static mut R2_ACTIVE_KERNEL_RSP: u64 = 0;
static mut R2_ACTIVE: u8 = 0;
static mut R2_LAST_VECTOR: u64 = 0;
static mut R2_LAST_ERROR: u64 = 0;
static mut R2_LAST_RIP: u64 = 0;
static mut R2_LAST_CS: u64 = 0;
static mut R2_LAST_FLAGS: u64 = 0;
static mut R2_LAST_ESP: u64 = 0;
static mut R2_LAST_SS: u64 = 0;
static mut R2_LAST_CR2: u64 = 0;
static mut R2_LAST_EAX: u32 = 0;

/// Reuse R2's established compatibility-mode transition for the R3 image.
#[cfg(feature = "r3")]
pub unsafe fn enter_r3(entry: u32, stack: u32) {
    unsafe {
        core::ptr::addr_of_mut!(R2_ACTIVE).write_volatile(1);
    }
    unsafe {
        exceptions::enter_r2_compat32(entry, stack, COMPAT_CODE);
    }
    unsafe {
        core::ptr::addr_of_mut!(R2_ACTIVE).write_volatile(0);
    }
}

/// Enter one bounded R11 LE image through the existing compatibility-mode
/// transition. This remains a private Retro experiment path, not an ABI.
#[cfg(feature = "r11")]
pub unsafe fn enter_r11(entry: u32, stack: u32) {
    unsafe { core::ptr::addr_of_mut!(R2_ACTIVE).write_volatile(1) };
    unsafe { exceptions::enter_r2_compat32(entry, stack, COMPAT_CODE) };
    unsafe { core::ptr::addr_of_mut!(R2_ACTIVE).write_volatile(0) };
}

#[cfg(feature = "gui22")]
pub unsafe fn enter_r11_preemptible(entry: u32, stack: u32) {
    unsafe { core::ptr::addr_of_mut!(R2_ACTIVE).write_volatile(1) };
    unsafe { exceptions::enter_gui22_compat32_preemptible(entry, stack, COMPAT_CODE) };
    unsafe { core::ptr::addr_of_mut!(R2_ACTIVE).write_volatile(0) };
}

#[cfg(feature = "gui22")]
pub unsafe fn resume_r11(frame: *const u64, xstate: *const u8, segments: *const u16) {
    unsafe { exceptions::resume_r2_compat32(frame, xstate, segments) }
}

#[cfg(any(feature = "r3", feature = "r4", feature = "r11"))]
pub fn compat_return_valid(expected_cr3: u64) -> bool {
    let cs: u16;
    let ds: u16;
    let es: u16;
    let ss: u16;
    let flags: u64;
    let cr3: u64;
    unsafe {
        asm!(
            "mov {cs:x}, cs", "mov {ds:x}, ds", "mov {es:x}, es", "mov {ss:x}, ss",
            "pushfq", "pop {flags}", "mov {cr3}, cr3",
            cs = out(reg) cs, ds = out(reg) ds, es = out(reg) es, ss = out(reg) ss,
            flags = out(reg) flags, cr3 = out(reg) cr3
        );
    }
    let saved_ds = unsafe { core::ptr::addr_of!(exceptions::R2_SAVED_DS).read_volatile() };
    let saved_es = unsafe { core::ptr::addr_of!(exceptions::R2_SAVED_ES).read_volatile() };
    let saved_ss = unsafe { core::ptr::addr_of!(exceptions::R2_SAVED_SS).read_volatile() };
    let saved_flags = unsafe { core::ptr::addr_of!(exceptions::R2_SAVED_RFLAGS).read_volatile() };
    let restored_flags =
        unsafe { core::ptr::addr_of!(exceptions::R2_RESTORED_RFLAGS).read_volatile() };
    let (cr0, _, efer) = super::boot::cpu_state();
    cs == 0x08
        && ds == saved_ds
        && es == saved_es
        && ss == saved_ss
        && flags & (3 << 12) == 0
        && flags & 2 != 0
        && restored_flags == saved_flags
        && cr3 & 0x000f_ffff_ffff_f000 == expected_cr3 & 0x000f_ffff_ffff_f000
        && cr0 & (1 << 31) != 0
        && efer & (1 << 10) != 0
        && unsafe { core::ptr::addr_of!(R2_ACTIVE_KERNEL_RSP).read_volatile() } != 0
}

/// Reuse the existing bounded R2 compatibility transition for the isolated R4 image.
#[cfg(feature = "r4")]
pub unsafe fn enter_r4(entry: u32, stack: u32) {
    unsafe { core::ptr::addr_of_mut!(R2_ACTIVE).write_volatile(1) };
    unsafe { exceptions::enter_r2_compat32(entry, stack, COMPAT_CODE) };
    unsafe { core::ptr::addr_of_mut!(R2_ACTIVE).write_volatile(0) };
}

unsafe extern "C" {
    fn r2_isr14();
    fn r2_isr132();
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Positive,
    ReadFault,
    WriteFault,
    InvalidSelector,
    InvalidEntry,
    WrongResult,
}

impl Mode {
    fn current() -> Self {
        if cfg!(feature = "r2-fault-read") {
            Self::ReadFault
        } else if cfg!(feature = "r2-fault-write") {
            Self::WriteFault
        } else if cfg!(feature = "r2-invalid-selector") {
            Self::InvalidSelector
        } else if cfg!(feature = "r2-invalid-entry") {
            Self::InvalidEntry
        } else if cfg!(feature = "r2-wrong-result") {
            Self::WrongResult
        } else {
            Self::Positive
        }
    }
}

pub fn run(user_contexts: [contexts::Context; 2], kernel_root: u64) -> ! {
    let mode = Mode::current();
    crate::serial::line(match mode {
        Mode::Positive => "R2|MODE|positive|START",
        Mode::ReadFault => "R2|MODE|fault-read|START",
        Mode::WriteFault => "R2|MODE|fault-write|START",
        Mode::InvalidSelector => "R2|MODE|invalid-selector|START",
        Mode::InvalidEntry => "R2|MODE|invalid-entry|START",
        Mode::WrongResult => "R2|MODE|wrong-result|START",
    });
    match prepare(mode) {
        Ok((r2_root, denied_target)) => {
            if !exceptions::r2_compat_descriptor_valid() {
                fail("R2 code/data descriptors do not have required compatibility semantics");
            }
            crate::serial::line("R2|G0|DESCRIPTOR-MAP|PASS");
            if matches!(mode, Mode::InvalidSelector | Mode::InvalidEntry) {
                let state_before = capture_kernel_state();
                let (selector, entry) = match mode {
                    Mode::InvalidSelector => (0x23, CODE_VA as u32),
                    _ => (COMPAT_CODE, 0x4000_0000),
                };
                if validate_entry(selector, entry, (STACK_VA + PAGE) as u32).is_ok() {
                    fail("invalid entry unexpectedly accepted");
                }
                crate::serial::line(if mode == Mode::InvalidSelector {
                    "R2|G2|INVALID-SELECTOR|REJECTED|PASS"
                } else {
                    "R2|G2|INVALID-ENTRY|REJECTED|PASS"
                });
                verify_rejected_entry_state(state_before, user_contexts, kernel_root);
                crate::serial::line("R2|INTEGRITY|KERNEL-SIBLING|PASS");
                crate::serial::line("R2|MODE|PASS");
                crate::exit_qemu(0x10);
            }

            let prior_a = unsafe { contexts::read_data(user_contexts[0]) };
            let prior_b = unsafe { contexts::read_data(user_contexts[1]) };
            let prior_supervisor = unsafe { contexts::supervisor_sentinel() };
            crate::serial::hex("R2|G2|TARGET|SUPERVISOR-ALIAS|", denied_target);
            let snapshot = unsafe { exceptions::install_r2_vectors(false, false, false) };
            unsafe { core::ptr::addr_of_mut!(R2_ACTIVE).write_volatile(1) };
            paging::activate(r2_root);
            unsafe {
                exceptions::enter_r2_compat32(
                    CODE_VA as u32,
                    (STACK_VA + PAGE) as u32,
                    COMPAT_CODE,
                );
            }
            unsafe { core::ptr::addr_of_mut!(R2_ACTIVE).write_volatile(0) };
            paging::activate(kernel_root);
            unsafe { exceptions::restore_r2_vectors(snapshot) };
            unsafe { core::ptr::addr_of_mut!(R2_ACTIVE_KERNEL_RSP).write_volatile(0) };

            let cs = unsafe { core::ptr::addr_of!(R2_LAST_CS).read_volatile() };
            let vector = unsafe { core::ptr::addr_of!(R2_LAST_VECTOR).read_volatile() };
            let error = unsafe { core::ptr::addr_of!(R2_LAST_ERROR).read_volatile() };
            let cr2 = unsafe { core::ptr::addr_of!(R2_LAST_CR2).read_volatile() };
            let eax = unsafe { core::ptr::addr_of!(R2_LAST_EAX).read_volatile() };

            if mode == Mode::Positive {
                if vector != 132 || cs as u16 != COMPAT_CODE || eax != EXPECTED {
                    crate::serial::hex("R2|DEBUG|VECTOR|", vector);
                    crate::serial::hex("R2|DEBUG|CS|", cs);
                    crate::serial::hex("R2|DEBUG|ERROR|", error);
                    crate::serial::hex("R2|DEBUG|EAX|", eax as u64);
                    crate::serial::hex("R2|DEBUG|CR2|", cr2);
                    fail("compatibility result/selector mismatch");
                }
                let observed_cs = unsafe {
                    core::ptr::addr_of!(R2_DATA.0)
                        .cast::<u32>()
                        .add(2)
                        .read_volatile()
                };
                if observed_cs != COMPAT_CODE as u32 {
                    fail("32-bit specimen did not observe its compatibility selector");
                }
                crate::serial::hex("R2|G1|CS|", cs);
                crate::serial::line("R2|G1|CPL|3");
                crate::serial::hex("R2|G1|EIP|", unsafe {
                    core::ptr::addr_of!(R2_LAST_RIP).read_volatile()
                });
                crate::serial::hex("R2|G1|ESP|", unsafe {
                    core::ptr::addr_of!(R2_LAST_ESP).read_volatile()
                });
                crate::serial::hex("R2|G1|SS|", unsafe {
                    core::ptr::addr_of!(R2_LAST_SS).read_volatile()
                });
                crate::serial::hex("R2|G1|RFLAGS|", unsafe {
                    core::ptr::addr_of!(R2_LAST_FLAGS).read_volatile()
                });
                crate::serial::hex("R2|G1|RESULT|", eax as u64);
                crate::serial::line("R2|G1|COMPAT32-CPL3-RETURN|PASS");
            } else if mode == Mode::WrongResult {
                if vector != 132 || cs as u16 != COMPAT_CODE || eax == EXPECTED {
                    fail("wrong-result negative specimen did not produce wrong result");
                }
                crate::serial::hex("R2|G2|WRONG-RESULT|OBSERVED|", eax as u64);
                crate::serial::line("R2|G2|WRONG-RESULT|REJECTED|PASS");
            } else {
                let expected_error = if mode == Mode::ReadFault { 5 } else { 7 };
                if vector != 14
                    || cs as u16 != COMPAT_CODE
                    || error != expected_error
                    || cr2 != denied_target
                {
                    fail("CPL3 access fault provenance mismatch");
                }
                crate::serial::hex("R2|G2|FAULT|VECTOR|", vector);
                crate::serial::hex("R2|G2|FAULT|CS|", cs);
                crate::serial::hex("R2|G2|FAULT|CR2|", cr2);
                crate::serial::hex("R2|G2|FAULT|ERROR|", error);
                crate::serial::line(if mode == Mode::ReadFault {
                    "R2|G2|SUPERVISOR-READ|DENIED|PASS"
                } else {
                    "R2|G2|SUPERVISOR-WRITE|DENIED|PASS"
                });
            }

            if unsafe { contexts::read_data(user_contexts[0]) } != prior_a
                || unsafe { contexts::read_data(user_contexts[1]) } != prior_b
                || unsafe { contexts::supervisor_sentinel() } != prior_supervisor
            {
                fail("kernel or sibling sentinel changed");
            }
            verify_kernel_continuation(user_contexts, kernel_root);
            crate::serial::line("R2|INTEGRITY|KERNEL-SIBLING|PASS");
            crate::serial::line("R2|MODE|PASS");
            crate::exit_qemu(0x10);
        }
        Err(reason) => {
            crate::serial::line("R2|FAIL|SETUP");
            crate::serial::line(reason);
            crate::exit_qemu(0x11);
        }
    }
}

fn prepare(mode: Mode) -> Result<(u64, u64), &'static str> {
    let root = unsafe { core::ptr::addr_of_mut!(R2_ROOT.0).cast::<u64>() };
    let pdpt = unsafe { core::ptr::addr_of_mut!(R2_PDPT.0).cast::<u64>() };
    let pd = unsafe { core::ptr::addr_of_mut!(R2_PD.0).cast::<u64>() };
    let pt = unsafe { core::ptr::addr_of_mut!(R2_PT.0).cast::<u64>() };
    for table in [root, pdpt, pd, pt] {
        unsafe { core::ptr::write_bytes(table, 0, 512) };
    }
    unsafe {
        core::ptr::write_bytes(
            core::ptr::addr_of_mut!(R2_CODE.0).cast::<u8>(),
            0,
            PAGE as usize,
        );
        core::ptr::write_bytes(
            core::ptr::addr_of_mut!(R2_DATA.0).cast::<u8>(),
            0,
            PAGE as usize,
        );
        core::ptr::write_bytes(
            core::ptr::addr_of_mut!(R2_STACK.0).cast::<u8>(),
            0,
            PAGE as usize,
        );
        core::ptr::copy_nonoverlapping(
            include_bytes!("../../../../fixtures/r2-compat32.bin").as_ptr(),
            core::ptr::addr_of_mut!(R2_CODE.0).cast::<u8>(),
            include_bytes!("../../../../fixtures/r2-compat32.bin").len(),
        );
    }
    let code_phys = paging::physical_address(core::ptr::addr_of!(R2_CODE) as u64)? & !0xfff;
    let data_phys = paging::physical_address(core::ptr::addr_of!(R2_DATA) as u64)? & !0xfff;
    let stack_phys = paging::physical_address(core::ptr::addr_of!(R2_STACK) as u64)? & !0xfff;
    let root_phys = paging::physical_address(core::ptr::addr_of!(R2_ROOT) as u64)? & !0xfff;
    let pdpt_phys = paging::physical_address(core::ptr::addr_of!(R2_PDPT) as u64)? & !0xfff;
    let pd_phys = paging::physical_address(core::ptr::addr_of!(R2_PD) as u64)? & !0xfff;
    let pt_phys = paging::physical_address(core::ptr::addr_of!(R2_PT) as u64)? & !0xfff;
    let physicals = [
        code_phys, data_phys, stack_phys, root_phys, pdpt_phys, pd_phys, pt_phys,
    ];
    if physicals.iter().any(|pa| *pa >= 256 * 1024 * 1024)
        || physicals
            .iter()
            .enumerate()
            .any(|(i, pa)| physicals[..i].contains(pa))
    {
        return Err("R2 static frames are outside bounded RAM or aliased");
    }
    paging::seed_supervisor_entries(root);
    unsafe {
        pdpt.add(0)
            .write_volatile(paging::supervisor_identity_pdpt_entry_zero()?);
        pdpt.add(1)
            .write_volatile(pd_phys | PRESENT | WRITABLE | USER);
        pd.write_volatile(pt_phys | PRESENT | WRITABLE | USER);
        pt.add(1).write_volatile(code_phys | PRESENT | USER);
        pt.add(3)
            .write_volatile(data_phys | PRESENT | WRITABLE | USER | NX);
        pt.add(5)
            .write_volatile(stack_phys | PRESENT | WRITABLE | USER | NX);
        root.add(0)
            .write_volatile(pdpt_phys | PRESENT | WRITABLE | USER);
    }
    let mode_value = match mode {
        Mode::ReadFault => MODE_READ_FAULT,
        Mode::WriteFault => MODE_WRITE_FAULT,
        Mode::WrongResult => MODE_WRONG_RESULT,
        _ => MODE_POSITIVE,
    };
    let target = contexts::supervisor_sentinel_physical()?;
    if target >= 256 * 1024 * 1024 || target > u32::MAX as u64 {
        return Err("supervisor identity alias target is outside 32-bit RAM");
    }
    unsafe {
        core::ptr::addr_of_mut!(R2_DATA.0)
            .cast::<u32>()
            .add(4)
            .write_volatile(mode_value);
        core::ptr::addr_of_mut!(R2_DATA.0)
            .cast::<u32>()
            .add(5)
            .write_volatile(target as u32);
    }
    if !validate_mappings(root, pdpt, pd, pt, code_phys, data_phys, stack_phys) {
        return Err("R2 page-table permission or alias validation failed");
    }
    Ok((root_phys, target))
}

fn validate_mappings(
    root: *mut u64,
    pdpt: *mut u64,
    pd: *mut u64,
    pt: *mut u64,
    code: u64,
    data: u64,
    stack: u64,
) -> bool {
    let root0 = unsafe { root.read_volatile() };
    let pdpt0 = unsafe { pdpt.read_volatile() };
    let pdpt1 = unsafe { pdpt.add(1).read_volatile() };
    let pde = unsafe { pd.read_volatile() };
    let code_pte = unsafe { pt.add(1).read_volatile() };
    let data_pte = unsafe { pt.add(3).read_volatile() };
    let stack_pte = unsafe { pt.add(5).read_volatile() };
    let guard_pte = unsafe { pt.add(6).read_volatile() };
    root0 & (PRESENT | USER) == PRESENT | USER
        && pdpt0 & (PRESENT | USER) == PRESENT
        && pdpt1 & (PRESENT | USER | WRITABLE) == PRESENT | USER | WRITABLE
        && pde & (PRESENT | USER | WRITABLE) == PRESENT | USER | WRITABLE
        && code_pte & (PRESENT | USER | WRITABLE | NX) == PRESENT | USER
        && code_pte & 0x000f_ffff_ffff_f000 == code
        && data_pte & (PRESENT | USER | WRITABLE | NX) == PRESENT | USER | WRITABLE | NX
        && data_pte & 0x000f_ffff_ffff_f000 == data
        && stack_pte & (PRESENT | USER | WRITABLE | NX) == PRESENT | USER | WRITABLE | NX
        && stack_pte & 0x000f_ffff_ffff_f000 == stack
        && guard_pte & PRESENT == 0
        && [2usize, 4, 6, 128]
            .iter()
            .all(|index| unsafe { root.add(*index).read_volatile() } & USER == 0)
        && (2..512).all(|index| unsafe { pdpt.add(index).read_volatile() & PRESENT == 0 })
}

fn validate_entry(selector: u16, entry: u32, stack: u32) -> Result<(), &'static str> {
    if selector != COMPAT_CODE || (entry as u64) != CODE_VA || stack != (STACK_VA + PAGE) as u32 {
        return Err("compatibility selector, EIP, or ESP rejected by bounds check");
    }
    if CODE_VA >= u32::MAX as u64 || STACK_VA + PAGE > u32::MAX as u64 {
        return Err("compatibility entry/stack exceeds 32-bit linear address space");
    }
    Ok(())
}

fn verify_kernel_continuation(user_contexts: [contexts::Context; 2], kernel_root: u64) {
    let cs: u16;
    let ds: u16;
    let es: u16;
    let ss: u16;
    unsafe {
        asm!(
            "mov {cs:x}, cs", "mov {ds:x}, ds", "mov {es:x}, es", "mov {ss:x}, ss",
            cs = out(reg) cs, ds = out(reg) ds, es = out(reg) es, ss = out(reg) ss,
            options(nomem, nostack, preserves_flags)
        )
    };
    let (cr0, _, efer) = super::boot::cpu_state();
    let saved_ds = unsafe { core::ptr::addr_of!(super::exceptions::R2_SAVED_DS).read_volatile() };
    let saved_es = unsafe { core::ptr::addr_of!(super::exceptions::R2_SAVED_ES).read_volatile() };
    let saved_ss = unsafe { core::ptr::addr_of!(super::exceptions::R2_SAVED_SS).read_volatile() };
    let saved_flags =
        unsafe { core::ptr::addr_of!(super::exceptions::R2_SAVED_RFLAGS).read_volatile() };
    let restored_flags =
        unsafe { core::ptr::addr_of!(super::exceptions::R2_RESTORED_RFLAGS).read_volatile() };
    if cs & 3 != 0
        || cs != 0x08
        || ds != saved_ds
        || es != saved_es
        || ss != saved_ss
        || cr0 & (1 << 31) == 0
        || efer & (1 << 10) == 0
        || saved_flags != restored_flags
    {
        fail("post-return kernel privilege or long-mode state incorrect");
    }
    crate::serial::hex("R2|CPU|POST-CS|", cs as u64);
    crate::serial::hex("R2|CPU|POST-DS|", ds as u64);
    crate::serial::hex("R2|CPU|POST-ES|", es as u64);
    crate::serial::hex("R2|CPU|POST-SS|", ss as u64);
    crate::serial::hex("R2|CPU|POST-RFLAGS|", restored_flags);
    crate::serial::hex("R2|CPU|POST-CR0|", cr0);
    crate::serial::hex("R2|CPU|POST-EFER|", efer);
    crate::serial::line("R2|CPU|RESTORED|PASS");
    verify_64bit_cpl3_continuation(user_contexts, kernel_root);
}

#[derive(Clone, Copy)]
struct KernelState {
    cs: u16,
    ds: u16,
    es: u16,
    ss: u16,
    rflags: u64,
    cr0: u64,
    efer: u64,
    cr3: u64,
}

fn capture_kernel_state() -> KernelState {
    let cs: u16;
    let ds: u16;
    let es: u16;
    let ss: u16;
    let rflags: u64;
    let cr3: u64;
    unsafe {
        asm!(
            "mov {cs:x}, cs", "mov {ds:x}, ds", "mov {es:x}, es", "mov {ss:x}, ss",
            cs = out(reg) cs, ds = out(reg) ds, es = out(reg) es, ss = out(reg) ss,
            options(nomem, nostack, preserves_flags)
        );
        asm!("pushfq", "pop {}", out(reg) rflags, options(nomem, preserves_flags));
        asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack, preserves_flags));
    }
    let (cr0, _, efer) = super::boot::cpu_state();
    KernelState {
        cs,
        ds,
        es,
        ss,
        rflags,
        cr0,
        efer,
        cr3,
    }
}

fn verify_rejected_entry_state(
    before: KernelState,
    user_contexts: [contexts::Context; 2],
    kernel_root: u64,
) {
    let after = capture_kernel_state();
    if before.cs != 0x08
        || before.cs & 3 != 0
        || before.cr3 != kernel_root
        || before.cr0 & (1 << 31) == 0
        || before.efer & (1 << 10) == 0
        || after.cs != before.cs
        || after.ds != before.ds
        || after.es != before.es
        || after.ss != before.ss
        || after.cr0 != before.cr0
        || after.efer != before.efer
        || after.cr3 != before.cr3
        || after.rflags & 2 == 0
        || after.rflags & (3 << 12) != 0
    {
        fail("rejected compatibility entry changed or invalidated kernel CPU state");
    }
    crate::serial::hex("R2|CPU|POST-CS|", after.cs as u64);
    crate::serial::hex("R2|CPU|POST-DS|", after.ds as u64);
    crate::serial::hex("R2|CPU|POST-ES|", after.es as u64);
    crate::serial::hex("R2|CPU|POST-SS|", after.ss as u64);
    crate::serial::hex("R2|CPU|POST-RFLAGS|", after.rflags);
    crate::serial::hex("R2|CPU|POST-CR0|", after.cr0);
    crate::serial::hex("R2|CPU|POST-EFER|", after.efer);
    crate::serial::hex("R2|CPU|POST-CR3|", after.cr3);
    crate::serial::line("R2|CPU|REJECTED-STATE|PASS");
    verify_64bit_cpl3_continuation(user_contexts, kernel_root);
}

fn verify_64bit_cpl3_continuation(user_contexts: [contexts::Context; 2], kernel_root: u64) {
    let a_value = unsafe { contexts::read_data(user_contexts[0]) };
    let b_value = unsafe { contexts::read_data(user_contexts[1]) };
    unsafe {
        contexts::prepare_probe(
            user_contexts[0],
            13,
            user_contexts[0].data_virtual,
            contexts::ProbeOperation::Read {
                expected: Some(a_value),
            },
        );
    }
    paging::activate(user_contexts[0].root_physical);
    let outcome = unsafe {
        exceptions::enter_user(
            user_contexts[0].id,
            13,
            0,
            0,
            user_contexts[0].entry,
            user_contexts[0].stack_top,
        )
    };
    paging::activate(kernel_root);
    if !outcome.completed
        || unsafe { contexts::read_data(user_contexts[0]) } != a_value
        || unsafe { contexts::read_data(user_contexts[1]) } != b_value
        || unsafe { contexts::supervisor_sentinel() } != contexts::supervisor_sentinel_value()
    {
        fail("unchanged 64-bit CPL3 continuation failed");
    }
    crate::serial::line("R2|REGRESSION|64BIT-CPL3|PASS");
}

fn fail(reason: &'static str) -> ! {
    crate::serial::line("R2|FAIL|VALIDATION");
    crate::serial::line(reason);
    crate::exit_qemu(0x11)
}

#[unsafe(no_mangle)]
extern "C" fn r2_exception_dispatch(frame: *mut u64) -> u64 {
    #[cfg(feature = "gui22-test")]
    if super::r11::desktop_runtime_enabled() {
        static mut DESKTOP_DISPATCH_DIAG_COUNT: u32 = 0;
        let count = unsafe {
            let p = core::ptr::addr_of_mut!(DESKTOP_DISPATCH_DIAG_COUNT);
            let count = p.read_volatile();
            p.write_volatile(count.saturating_add(1));
            count
        };
        if count < 12 {
            crate::serial::hex("GUI22|TEST-DIAG|R2-DISPATCH|VECTOR|", unsafe { frame.add(15).read_volatile() });
            crate::serial::hex("GUI22|TEST-DIAG|R2-DISPATCH|RIP|", unsafe { frame.add(17).read_volatile() });
            crate::serial::hex("GUI22|TEST-DIAG|R2-DISPATCH|CS|", unsafe { frame.add(18).read_volatile() });
            crate::serial::hex("GUI22|TEST-DIAG|R2-DISPATCH|FLAGS|", unsafe { frame.add(19).read_volatile() });
            crate::serial::hex("GUI22|TEST-DIAG|R2-DISPATCH|ACTIVE|", super::r11::active() as u64);
        }
    }
    #[cfg(feature = "r11")]
    if super::r11::active() {
        let result = super::r11::dispatch(frame) as u64;
        #[cfg(feature = "gui22-test")]
        if super::r11::desktop_runtime_enabled() {
            crate::serial::hex("GUI22|TEST-DIAG|R2-ACTIVE|VECTOR|", unsafe { frame.add(15).read_volatile() });
            crate::serial::hex("GUI22|TEST-DIAG|R2-ACTIVE|EIP|", unsafe { frame.add(17).read_volatile() });
            crate::serial::hex("GUI22|TEST-DIAG|R2-ACTIVE|EAX|", unsafe { frame.add(14).read_volatile() });
            crate::serial::hex("GUI22|TEST-DIAG|R2-ACTIVE|TIMER-ENABLED|", super::r11::user_interrupts_enabled() as u64);
            crate::serial::hex("GUI22|TEST-DIAG|R2-DISPATCH|RESULT|", result);
        }
        return result;
    }
    #[cfg(all(feature = "gui22", feature = "gui"))]
    if super::r11::desktop_runtime_enabled() {
        let vector = unsafe { frame.add(15).read_volatile() } as u32;
        if matches!(vector, 32 | 33 | 44) {
            // Desktop protected scheduling arms the same bounded PIT source
            // between guest quanta. Route those interrupts back to the GUI
            // input/tick queue while no protected context owns execution.
            super::gui::gui_irq_dispatch(vector);
            // Use the kernel interrupt frame's own iret path; the R2 fallback
            // continuation is valid only while an R2/R11 guest is suspended.
            return 4;
        }
    }
    #[cfg(feature = "r8")]
    if super::r8::active() {
        super::r8::dispatch(frame);
        return 0;
    }
    #[cfg(feature = "r4")]
    if super::r4::active() {
        super::r4::dispatch(frame);
        return 0;
    }
    #[cfg(feature = "r3")]
    if super::r3::active() {
        super::r3::dispatch(frame);
        return 0;
    }
    let vector = unsafe { frame.add(15).read_volatile() };
    let error = unsafe { frame.add(16).read_volatile() };
    let rip = unsafe { frame.add(17).read_volatile() };
    let cs = unsafe { frame.add(18).read_volatile() };
    let flags = unsafe { frame.add(19).read_volatile() };
    let rsp = unsafe { frame.add(20).read_volatile() };
    let ss = unsafe { frame.add(21).read_volatile() };
    if unsafe { core::ptr::addr_of!(R2_ACTIVE).read_volatile() } != 1
        || cs as u16 != COMPAT_CODE
        || cs & 3 != 3
        || (flags & (3 << 12)) != 0
        || flags & 2 == 0
        || ss as u16 != USER_DATA_SELECTOR
        || rsp < STACK_VA + 16
        || rsp > STACK_VA + PAGE
        || rip < CODE_VA
        || rip >= CODE_VA + include_bytes!("../../../../fixtures/r2-compat32.bin").len() as u64
    {
        fail("unexpected R2 trap frame or privilege level");
    }
    unsafe {
        core::ptr::addr_of_mut!(R2_LAST_VECTOR).write_volatile(vector);
        core::ptr::addr_of_mut!(R2_LAST_ERROR).write_volatile(error);
        core::ptr::addr_of_mut!(R2_LAST_RIP).write_volatile(rip);
        core::ptr::addr_of_mut!(R2_LAST_CS).write_volatile(cs);
        core::ptr::addr_of_mut!(R2_LAST_FLAGS).write_volatile(flags);
        core::ptr::addr_of_mut!(R2_LAST_ESP).write_volatile(rsp);
        core::ptr::addr_of_mut!(R2_LAST_SS).write_volatile(ss);
        core::ptr::addr_of_mut!(R2_LAST_EAX).write_volatile(frame.add(14).read_volatile() as u32);
    }
    if vector == 14 {
        let cr2: u64;
        unsafe { asm!("mov {}, cr2", out(reg) cr2, options(nomem, nostack, preserves_flags)) };
        unsafe { core::ptr::addr_of_mut!(R2_LAST_CR2).write_volatile(cr2) };
        return 0;
    }
    if vector != 132 || error != 0 {
        fail("unexpected R2 vector or completion error code");
    }
    0
}
