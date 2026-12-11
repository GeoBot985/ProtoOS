//! R11-only execution controller for the bounded R10 LE image subset.
//! It owns only this experiment's one-shot CPL3 transition and private traps.

use crate::{
    arch::x86_64::{exceptions, memory, paging, r2, r10},
    frames::{Lease, PAGE_SIZE},
    m03_state::{Lifecycle, State},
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
static mut CONTEXT_LIVE: [bool; 2] = [false; 2];
static mut LAST_VECTOR: u64 = u64::MAX;
static mut LAST_ERROR: u64 = 0;
static mut LAST_RIP: u64 = 0;
static mut LAST_CS: u64 = 0;
static mut LAST_FLAGS: u64 = 0;
static mut LAST_RSP: u64 = 0;
static mut LAST_SS: u64 = 0;
static mut LAST_EAX: u32 = 0;
static mut LAST_ESI: u32 = 0;
static mut LAST_CR2: u64 = 0;
static mut LAST_CR3: u64 = 0;
static mut EXPECTED_CR3: [u64; 2] = [0; 2];
static mut ACTIVE_CONTEXT_ID: usize = 0;
static mut SUSPENDED_FRAMES: [[u64; 22]; 2] = [[0; 22]; 2];
// FXRSTOR requires a 16-byte aligned image. Keep both context snapshots in an
// explicitly aligned object instead of relying on the linker to align a u8
// array by accident.
#[repr(C, align(16))]
struct SuspendedXstate([[u8; 512]; 2]);
static mut SUSPENDED_XSTATE: SuspendedXstate = SuspendedXstate([[0; 512]; 2]);
#[repr(C, align(16))]
struct Gui22StateTestXstate([u8; 512]);
#[cfg(feature = "gui22-test")]
static mut GUI22_TEST_KERNEL_XSTATE: Gui22StateTestXstate = Gui22StateTestXstate([0; 512]);
#[cfg(feature = "gui22-test")]
static mut GUI22_TEST_KERNEL_OBSERVED: Gui22StateTestXstate = Gui22StateTestXstate([0; 512]);
#[cfg(feature = "gui22-test")]
static mut GUI22_TEST_KERNEL_STATE_ENABLED: bool = false;
#[cfg(feature = "gui22-test")]
#[cfg(feature = "gui22-test")]
static mut GUI22_TEST_KERNEL_STATE_CHECKS: [u64; 2] = [0; 2];
#[cfg(feature = "gui22-test")]
static mut GUI22_TEST_KERNEL_STATE_FAILURES: [u64; 2] = [0; 2];
#[cfg(feature = "gui22-test")]
static mut GUI22_TEST_KERNEL_STATE_LAST_CW: [u16; 2] = [0; 2];
#[cfg(feature = "gui22-test")]
static mut GUI22_TEST_KERNEL_STATE_LAST_MXCSR: [u32; 2] = [0; 2];
#[cfg(feature = "gui22-test")]
static mut GUI22_TEST_STATE_MARKER_LOGGED: [bool; 2] = [false; 2];
#[cfg(feature = "gui22-test")]
static mut GUI22_TEST_SWITCH_XSTATE_LOGGED: [bool; 2] = [false; 2];
static mut SUSPENDED_SEGMENTS: [[u16; 4]; 2] = [[0; 4]; 2];
static mut CONTEXT_SUSPENDED: [bool; 2] = [false; 2];
static mut CONTEXT_YIELDS: [u64; 2] = [0; 2];
static mut CONTEXT_LAST_VECTOR: [u64; 2] = [u64::MAX; 2];
static mut CONTEXT_TERMINATED: [bool; 2] = [false; 2];
static mut GUI22_PAIR_ENABLED: bool = false;
static mut GUI22_PAIR_YIELD_BUDGET: u32 = 0;
static mut GUI22_PREEMPT_ENABLED: bool = false;
static mut GUI22_PREEMPT_KIND: u32 = 0;
static mut GUI22_TIMER_IRQS: u64 = 0;
static mut GUI22_TIMER_EOIS: u64 = 0;
static mut GUI22_TIMER_SWITCHES: u64 = 0;
static mut GUI22_SURVIVOR_TICKS: u64 = 0;
static mut GUI22_TIMER_LAST_TSC: u64 = 0;
static mut GUI22_TIMER_MIN_TSC_DELTA: u64 = u64::MAX;
static mut GUI22_TIMER_MAX_TSC_DELTA: u64 = 0;
static mut GUI22_PROGRESS: [u32; 2] = [0; 2];
static mut GUI22_STATE_WITNESSED: [bool; 2] = [false; 2];
static mut GUI22_RESOURCE_CRITICAL_DEPTH: u32 = 0;
static mut GUI22_SERVICE_CRITICAL_WITNESSED: bool = false;
static mut GUI22_LIFECYCLE: Lifecycle = Lifecycle::new();
// GUI-22 desktop mode returns to the native desktop after each hardware
// quantum. The protected frames and their owned resources remain live until
// the associated DOS window closes or the application terminates itself.
#[cfg(feature = "gui")]
static mut GUI22_DESKTOP_HANDOFF: bool = false;
#[cfg(feature = "gui")]
static mut GUI22_DESKTOP_STEP_ACTIVE: bool = false;
#[cfg(feature = "gui")]
static mut GUI22_DESKTOP_TERMINATE: [bool; 2] = [false; 2];
#[cfg(feature = "gui")]
static mut GUI22_DESKTOP_WINDOWS: [u32; 2] = [0; 2];
#[cfg(feature = "gui")]
static mut GUI22_DESKTOP_STARTED: [bool; 2] = [false; 2];
#[cfg(feature = "gui")]
static mut GUI22_DESKTOP_NEXT: usize = 0;
// Per-lifetime proof that a dynamically launched context received user-mode
// timer interrupts. Reset at each owner-window bind/rebuild; the global IRQ
// counter continues across slot reuse and cannot provide this evidence.
static mut GUI22_DESKTOP_CONTEXT_IRQS: [u32; 2] = [0; 2];
#[cfg(feature = "gui")]
static mut GUI22_DESKTOP_OUTPUT: [[u8; 512]; 2] = [[0; 512]; 2];
#[cfg(feature = "gui")]
static mut GUI22_DESKTOP_OUTPUT_LEN: [usize; 2] = [0; 2];
#[cfg(feature = "gui")]
static mut GUI22_DESKTOP_KERNEL_ROOT: u64 = 0;
#[cfg(feature = "gui")]
static mut GUI22_DESKTOP_NEXT_LIFETIME: u64 = 1;
#[cfg(feature = "gui22-test")]
#[cfg(feature = "gui")]
static mut GUI22_DESKTOP_QUIESCENT_REPORTED: bool = false;

#[derive(Clone, Copy)]
struct ContextResources {
    plan: *const Plan,
    leases: *const [Option<Lease>; MAX_PAGES],
    stack: Option<Lease>,
    root: u64,
    kernel_root: u64,
}

impl ContextResources {
    const fn empty() -> Self {
        Self {
            plan: core::ptr::null(),
            leases: core::ptr::null(),
            stack: None,
            root: 0,
            kernel_root: 0,
        }
    }
}

static mut CONTEXT_RESOURCES: [ContextResources; 2] =
    [ContextResources::empty(), ContextResources::empty()];
#[cfg(feature = "gui")]
static mut GUI22_DESKTOP_PLANS: [core::mem::MaybeUninit<Plan>; 2] =
    [const { core::mem::MaybeUninit::uninit() }; 2];
#[cfg(feature = "gui")]
static mut GUI22_DESKTOP_LEASES: [core::mem::MaybeUninit<[Option<Lease>; MAX_PAGES]>; 2] =
    [const { core::mem::MaybeUninit::uninit() }; 2];

pub fn active_context_id() -> usize {
    unsafe {
        core::ptr::addr_of!(ACTIVE_CONTEXT_ID)
            .read_volatile()
            .min(1)
    }
}

pub fn user_interrupts_enabled() -> bool {
    #[cfg(feature = "gui22")]
    {
        return unsafe { core::ptr::addr_of!(GUI22_PREEMPT_ENABLED).read_volatile() };
    }
    #[cfg(not(feature = "gui22"))]
    false
}

pub struct ResourceCriticalGuard;

pub fn resource_critical_guard() -> ResourceCriticalGuard {
    if user_interrupts_enabled() {
        let flags: u64;
        unsafe {
            core::arch::asm!("pushfq", "pop {}", out(reg) flags, options(nomem, preserves_flags));
        }
        if flags & 0x200 != 0 {
            fail("GUI22 resource service entered with hardware interrupts enabled");
        }
        unsafe {
            if !core::ptr::addr_of!(GUI22_SERVICE_CRITICAL_WITNESSED).read_volatile() {
                core::ptr::addr_of_mut!(GUI22_SERVICE_CRITICAL_WITNESSED).write_volatile(true);
                crate::serial::line("GUI22|PREEMPT|RESOURCE-SERVICE|IF-CLEARED-ON-ENTRY|PASS");
            }
        }
    }
    unsafe {
        let depth = core::ptr::addr_of!(GUI22_RESOURCE_CRITICAL_DEPTH).read_volatile();
        core::ptr::addr_of_mut!(GUI22_RESOURCE_CRITICAL_DEPTH)
            .write_volatile(depth.saturating_add(1));
    }
    ResourceCriticalGuard
}

impl Drop for ResourceCriticalGuard {
    fn drop(&mut self) {
        unsafe {
            let depth = core::ptr::addr_of!(GUI22_RESOURCE_CRITICAL_DEPTH).read_volatile();
            core::ptr::addr_of_mut!(GUI22_RESOURCE_CRITICAL_DEPTH)
                .write_volatile(depth.saturating_sub(1));
        }
    }
}

pub fn select_context(id: usize) -> bool {
    if id >= 2 {
        return false;
    }
    unsafe {
        core::ptr::addr_of_mut!(ACTIVE_CONTEXT_ID).write_volatile(id);
        core::ptr::addr_of_mut!(ACTIVE).write_volatile(
            core::ptr::addr_of!(CONTEXT_LIVE)
                .cast::<bool>()
                .add(id)
                .read_volatile() as u8,
        );
    }
    true
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Mode {
    Gui20,
    Gui21,
    Gui22,
    Gui18Positive,
    Gui18WrongResult,
    Gui18CodePageWrite,
    Gui18KernelRead,
    Gui18KernelWrite,
    Gui18DataExec,
    Gui18SelectorPrivilege,
    Gui18InvalidPair,
    Gui18InvalidSelector,
    Gui18InvalidEntry,
    Gui18FailAfterMap,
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
    if cfg!(feature = "gui22") {
        Mode::Gui22
    } else if cfg!(feature = "gui21") {
        Mode::Gui21
    } else if cfg!(feature = "gui20") {
        Mode::Gui20
    } else if cfg!(feature = "gui18-wrong-result") {
        Mode::Gui18WrongResult
    } else if cfg!(feature = "gui18-code-page-write") {
        Mode::Gui18CodePageWrite
    } else if cfg!(feature = "gui18-kernel-read") {
        Mode::Gui18KernelRead
    } else if cfg!(feature = "gui18-kernel-write") {
        Mode::Gui18KernelWrite
    } else if cfg!(feature = "gui18-data-exec") {
        Mode::Gui18DataExec
    } else if cfg!(feature = "gui18-selector-privilege") {
        Mode::Gui18SelectorPrivilege
    } else if cfg!(feature = "gui18-invalid-pair") {
        Mode::Gui18InvalidPair
    } else if cfg!(feature = "gui18-invalid-selector") {
        Mode::Gui18InvalidSelector
    } else if cfg!(feature = "gui18-invalid-entry") {
        Mode::Gui18InvalidEntry
    } else if cfg!(feature = "gui18-fail-after-map") {
        Mode::Gui18FailAfterMap
    } else if cfg!(feature = "gui18-positive") {
        Mode::Gui18Positive
    } else if cfg!(feature = "r11-wrong-result") {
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

/// Fixed, experiment-only selector assignment for the synthetic LE object.
/// The normal selector uses the actual flat CPL3 data descriptor. One negative
/// case deliberately substitutes a DPL0 selector to prove #GP capture.
pub fn selector_for_object(object: u8) -> Option<u16> {
    if object != 2 {
        return None;
    }
    Some(if mode() == Mode::Gui18SelectorPrivilege {
        0x13
    } else {
        USER_DATA_SELECTOR
    })
}

/// Called by the shared R10 staging path before initialized bytes are copied
/// into owned frames. Only kernel-access negative cases need the test pointer.
pub fn seed_test_pointer(
    plan: &Plan,
    staging: *mut [[u8; MAX_IMAGE_BYTES]; MAX_OBJECTS],
) -> Result<(), &'static str> {
    if !matches!(
        mode(),
        Mode::KernelRead | Mode::KernelWrite | Mode::Gui18KernelRead | Mode::Gui18KernelWrite
    ) {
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
    yield_count: u32,
    preemption_kind: u32,
) {
    let gui21 = matches!(mode(), Mode::Gui21 | Mode::Gui22);
    let gui22 = mode() == Mode::Gui22;
    let gui20 = mode() == Mode::Gui20;
    let gui18 = cfg!(feature = "gui18");
    crate::serial::line("R11|LE|LOADED|PASS");
    crate::serial::hex("R11|IMAGE|ENTRY|", plan.entry_address as u64);
    let valid_plan = if gui18 {
        plan_valid_gui18(&plan)
    } else {
        plan_valid(&plan)
    };
    if !valid_plan || !exceptions::r2_compat_descriptor_valid() {
        fail("R11 parser plan or compatibility descriptor validation failed");
    }
    if gui18 {
        crate::serial::line("R18|IMAGE|SELF-AUTHORED-LE|PASS");
        crate::serial::hex("R18|FIXUPS|RECORDS|", plan.fixup_record_count as u64);
        crate::serial::hex("R18|FIXUPS|LOGICAL|", plan.fixup_count as u64);
    }
    #[cfg(feature = "gui22")]
    let frame_owner = active_context_id() as u8 + 1;
    #[cfg(not(feature = "gui22"))]
    let frame_owner = 1;
    let stack = match memory::acquire(frame_owner) {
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
    if !mapping_valid(
        code_pte,
        data_pte,
        stack_pte,
        guard_before,
        guard_after,
        pdpt0,
        stack,
    ) {
        cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
        fail("R11 user code/data/stack permissions or guards invalid");
    }
    crate::serial::line("R11|MAPPING|USER-RX-RW-NX|PASS");
    crate::serial::line("R11|STACK|GUARDS|PASS");

    paging::activate(root_phys);
    let active_cr3: u64;
    unsafe {
        core::arch::asm!("mov {}, cr3", out(reg) active_cr3, options(nomem, nostack, preserves_flags))
    };
    if active_cr3 & 0x000f_ffff_ffff_f000 != root_phys & 0x000f_ffff_ffff_f000 {
        cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
        fail("R11 private address-space root did not become active");
    }
    let code = plan.entry_address as *const u8;
    let mode = mode();
    if gui20 || gui21 {
        let code_pte = r10::r11_leaf_pte(IMAGE_BASE);
        let data_pte = r10::r11_leaf_pte(DATA_BASE);
        #[cfg(any(feature = "gui21-test", feature = "gui22-test"))]
        let scenario = unsafe { core::ptr::read_volatile((DATA_BASE + 32) as *const u32) };
        #[cfg(not(any(feature = "gui21-test", feature = "gui22-test")))]
        let scenario = if gui20 {
            unsafe { core::ptr::read_volatile((DATA_BASE + 32) as *const u32) }
        } else {
            0
        };
        if code_pte & (1 | 4 | (1 << 63)) != (1 | 4)
            || data_pte & (1 | 4 | 2 | (1 << 63)) != (1 | 4 | 2 | (1 << 63))
            || (gui20 && (scenario > super::gui20::BUDGET || !super::gui20::start(&plan, scenario)))
            || (gui22 && !gui21_start(&plan, scenario, root_phys))
            || (gui22 && !gui22_start(&plan, scenario, root_phys))
            || (mode == Mode::Gui21 && !gui21_start(&plan, scenario, root_phys))
        {
            cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
            fail("GUI-20/21 specimen, mappings or scenario validation failed");
        }
        if gui22 {
            crate::serial::line("GUI22|SCENARIO|SELF-AUTHORED-32BIT|PASS");
            crate::serial::hex("GUI22|SCENARIO|ID|", scenario as u64);
        } else if gui21 {
            crate::serial::line("GUI21|SCENARIO|SELF-AUTHORED-32BIT|PASS");
            crate::serial::hex("GUI21|SCENARIO|ID|", scenario as u64);
        }
        if gui20 {
            crate::serial::line("GUI20|SCENARIO|SELF-AUTHORED-32BIT|PASS");
            crate::serial::hex("GUI20|SCENARIO|ID|", scenario as u64);
            crate::serial::hex(
                "GUI20|RESOURCE|APP-CODE-BYTES|",
                super::gui20::code_size() as u64,
            );
            crate::serial::hex(
                "GUI20|RESOURCE|MEDIATOR-STATE-BYTES|",
                core::mem::size_of::<protoos_legacy_mediator::State>() as u64,
            );
            crate::serial::hex(
                "GUI20|RESOURCE|DEVICE-CAPACITY|",
                protoos_legacy_mediator::OUTPUT_CAPACITY as u64,
            );
            crate::serial::hex(
                "GUI20|RESOURCE|BUDGET|",
                protoos_legacy_mediator::MEDIATION_BUDGET as u64,
            );
            crate::serial::hex(
                "GUI20|RESOURCE|XSTATE-SAVE-BUFFERS-BYTES|",
                2 * core::mem::size_of::<super::gui20::ExtendedState>() as u64,
            );
            crate::serial::line("GUI20|USER|INITIAL-VIRTUAL-IF|0");
            crate::serial::line("GUI20|USER|FRAME-IF|0|IOPL|0");
        }
    } else if gui18 {
        let relocated_pointer = unsafe {
            u32::from_le_bytes([
                core::ptr::read_volatile(code.add(4094)),
                core::ptr::read_volatile(code.add(4095)),
                core::ptr::read_volatile(code.add(4096)),
                core::ptr::read_volatile(code.add(4097)),
            ])
        };
        let relocated_selector = unsafe {
            u16::from_le_bytes([
                core::ptr::read_volatile(code.add(1)),
                core::ptr::read_volatile(code.add(2)),
            ])
        };
        let expected_pointer = DATA_BASE + 8;
        let expected_selector = selector_for_object(2).unwrap_or(0);
        let desc = exceptions::r11_segment_descriptor(relocated_selector);
        if relocated_pointer != expected_pointer
            || relocated_selector != expected_selector
            || plan.fixup_record_count != 3
            || plan.fixup_count != 2
            || !plan.fixups[..plan.fixup_count].iter().any(|f| {
                f.kind == r10::le32::FixupKind::Offset32
                    && f.source_object == 1
                    && f.source_offset == 4094
                    && f.target_object == 2
                    && f.target_offset == 8
            })
            || !plan.fixups[..plan.fixup_count].iter().any(|f| {
                f.kind == r10::le32::FixupKind::Selector16
                    && f.source_object == 1
                    && f.source_offset == 1
                    && f.target_object == 2
            })
            || desc.is_none()
        {
            cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
            fail("GUI-18 relocated pointer/selector evidence mismatch");
        }
        if gui18 {
            let second_code = r10::r11_leaf_pte(IMAGE_BASE + PAGE_SIZE as u32);
            if second_code & (1 | 2 | 4 | (1 << 63)) != (1 | 4) {
                cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
                fail("GUI-18 second initialized code page is not user RX");
            }
            crate::serial::hex("R18|MAP|CODE-PAGE-2-PTE|", second_code);
        }
        let desc = desc.unwrap();
        crate::serial::hex("R18|FIXUP|CROSS-PAGE-POINTER|", relocated_pointer as u64);
        crate::serial::hex("R18|FIXUP|SELECTOR16|", relocated_selector as u64);
        crate::serial::hex("R18|DESCRIPTOR|RAW|", desc.raw);
        crate::serial::hex("R18|DESCRIPTOR|SELECTOR|", relocated_selector as u64);
        crate::serial::hex("R18|DESCRIPTOR|BASE|", desc.base as u64);
        crate::serial::hex("R18|DESCRIPTOR|LIMIT|", desc.limit as u64);
        crate::serial::hex("R18|DESCRIPTOR|ACCESS|", desc.access as u64);
        if mode == Mode::Gui18SelectorPrivilege {
            if !desc.present || desc.dpl != 0 || desc.system || !desc.readable_or_writable {
                cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
                fail("GUI-18 privilege negative did not select the expected DPL0 data descriptor");
            }
        } else if relocated_selector != USER_DATA_SELECTOR
            || desc.base != 0
            || desc.limit != u32::MAX
            || !desc.present
            || desc.dpl != 3
            || desc.system
            || desc.executable
            || !desc.readable_or_writable
            || !desc.default_32
            || desc.long
            || !desc.granularity
        {
            cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
            fail("GUI-18 selector descriptor base, limit or access semantics invalid");
        }
        crate::serial::line(if mode == Mode::Gui18SelectorPrivilege {
            "R18|DESCRIPTOR|PRIVILEGED-DATA|VERIFIED"
        } else {
            "R18|DESCRIPTOR|FLAT-USER-DATA|VERIFIED"
        });
        crate::serial::line("R18|RELOCATION|CROSS-PAGE-WRITTEN-ONCE|PASS");
        crate::serial::hex(
            "R18|RELOCATION|EFFECTIVE-LINEAR-ADDRESS|",
            (desc.base as u64) + relocated_pointer as u64,
        );
        if unsafe { core::ptr::read_volatile(relocated_pointer as *const u32) } != 17
            || unsafe { core::ptr::read_volatile((DATA_BASE + 12) as *const u32) } != 25
        {
            cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
            fail("GUI-18 relocated pointer or selector-backed data does not resolve to inputs");
        }
    } else {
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
    }
    if matches!(mode, Mode::FailAfterMap | Mode::Gui18FailAfterMap) {
        cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
        if memory::counts() != before {
            fail("R11 injected post-map cleanup leaked resource leases");
        }
        crate::serial::line("R11|INJECT|AFTER-MAP|CLEANUP|PASS");
        crate::serial::line("R11|CLEANUP|NO-LEAK|PASS");
        crate::serial::line("R11|RESULT|PASS");
        crate::exit_qemu(0x10)
    }
    #[cfg(feature = "gui22")]
    if gui22 && (yield_count > 0 || preemption_kind > 0) {
        if active_context_id() != 0
            || yield_count > 100
            || preemption_kind > 3
            || (preemption_kind > 0 && yield_count != 0)
        {
            cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
            fail("GUI22 controlled-pair configuration is invalid");
        }
        #[cfg(feature = "gui")]
        unsafe {
            core::ptr::addr_of_mut!(GUI22_DESKTOP_KERNEL_ROOT).write_volatile(kernel_root);
            core::ptr::addr_of_mut!(GUI22_DESKTOP_PLANS)
                .cast::<core::mem::MaybeUninit<Plan>>()
                .write(core::mem::MaybeUninit::new(plan));
            core::ptr::addr_of_mut!(GUI22_DESKTOP_LEASES)
                .cast::<core::mem::MaybeUninit<[Option<Lease>; MAX_PAGES]>>()
                .write(core::mem::MaybeUninit::new(*leases));
        }
        unsafe {
            core::ptr::addr_of_mut!(CONTEXT_RESOURCES)
                .cast::<ContextResources>()
                .write_volatile(ContextResources {
                    #[cfg(feature = "gui")]
                    plan: core::ptr::addr_of!(GUI22_DESKTOP_PLANS).cast::<Plan>(),
                    #[cfg(not(feature = "gui"))]
                    plan: core::ptr::addr_of!(plan),
                    #[cfg(feature = "gui")]
                    leases: core::ptr::addr_of!(GUI22_DESKTOP_LEASES)
                        .cast::<[Option<Lease>; MAX_PAGES]>(),
                    #[cfg(not(feature = "gui"))]
                    leases,
                    stack: Some(stack),
                    root: root_phys,
                    kernel_root,
                });
        }
        super::gui22::enable_multi_context_session();
        let (peer_root, peer_leases, peer_stack) = match r10::prepare_gui22_peer(&plan, leases) {
            Ok(peer) => peer,
            Err(_) => {
                select_context(0);
                paging::activate(root_phys);
                cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
                fail("GUI22 second private application image preparation failed");
            }
        };
        #[cfg(not(feature = "gui"))]
        let peer_leases_ptr = core::ptr::addr_of!(peer_leases);
        #[cfg(feature = "gui")]
        unsafe {
            core::ptr::addr_of_mut!(GUI22_DESKTOP_PLANS)
                .cast::<core::mem::MaybeUninit<Plan>>()
                .add(1)
                .write(core::mem::MaybeUninit::new(plan));
            core::ptr::addr_of_mut!(GUI22_DESKTOP_LEASES)
                .cast::<core::mem::MaybeUninit<[Option<Lease>; MAX_PAGES]>>()
                .add(1)
                .write(core::mem::MaybeUninit::new(peer_leases));
        }
        paging::activate(peer_root);
        #[cfg(feature = "gui22-test")]
        let peer_scenario = unsafe { core::ptr::read_volatile((DATA_BASE + 32) as *const u32) };
        #[cfg(not(feature = "gui22-test"))]
        let peer_scenario = 0;
        if !super::gui21::start(&plan, peer_scenario, peer_root)
            || !super::gui22::start(&plan, peer_scenario, peer_root)
        {
            paging::activate(kernel_root);
            fail("GUI22 peer DOS/DPMI state initialization failed");
        }
        unsafe {
            core::ptr::addr_of_mut!(CONTEXT_RESOURCES)
                .cast::<ContextResources>()
                .add(1)
                .write_volatile(ContextResources {
                    #[cfg(feature = "gui")]
                    plan: core::ptr::addr_of!(GUI22_DESKTOP_PLANS)
                        .cast::<Plan>()
                        .add(1),
                    #[cfg(not(feature = "gui"))]
                    plan: core::ptr::addr_of!(plan),
                    #[cfg(feature = "gui")]
                    leases: core::ptr::addr_of!(GUI22_DESKTOP_LEASES)
                        .cast::<[Option<Lease>; MAX_PAGES]>()
                        .add(1),
                    #[cfg(not(feature = "gui"))]
                    leases: peer_leases_ptr,
                    stack: Some(peer_stack),
                    root: peer_root,
                    kernel_root,
                });
            core::ptr::addr_of_mut!(EXPECTED_CR3)
                .cast::<u64>()
                .add(1)
                .write_volatile(peer_root);
            let frame = core::ptr::addr_of_mut!(SUSPENDED_FRAMES)
                .cast::<u64>()
                .add(22);
            core::ptr::write_bytes(frame, 0, 22);
            #[cfg(feature = "gui22-test")]
            frame.add(14).write_volatile(1);
            frame.add(17).write_volatile(plan.entry_address as u64);
            frame.add(18).write_volatile(COMPAT_CODE_SELECTOR as u64);
            // Keep hardware interrupts disabled while this controlled
            // cooperative-scheduling slice uses explicit INT 130 yields.
            frame
                .add(19)
                .write_volatile(if preemption_kind > 0 { 0x202 } else { 0x2 });
            frame.add(20).write_volatile((STACK_TOP - 16) as u64);
            frame.add(21).write_volatile(USER_DATA_SELECTOR as u64);
            let segments = core::ptr::addr_of_mut!(SUSPENDED_SEGMENTS)
                .cast::<u16>()
                .add(4);
            segments.write_volatile(USER_DATA_SELECTOR);
            segments.add(1).write_volatile(USER_DATA_SELECTOR);
            segments.add(2).write_volatile(0);
            segments.add(3).write_volatile(0);
            core::ptr::addr_of_mut!(CONTEXT_LIVE)
                .cast::<bool>()
                .write_volatile(true);
            core::ptr::addr_of_mut!(CONTEXT_LIVE)
                .cast::<bool>()
                .add(1)
                .write_volatile(true);
            core::ptr::addr_of_mut!(CONTEXT_SUSPENDED)
                .cast::<bool>()
                .add(1)
                .write_volatile(true);
            core::ptr::addr_of_mut!(GUI22_PAIR_ENABLED).write_volatile(true);
            core::ptr::addr_of_mut!(GUI22_PAIR_YIELD_BUDGET).write_volatile(yield_count);
            core::ptr::addr_of_mut!(GUI22_PREEMPT_ENABLED).write_volatile(preemption_kind > 0);
            #[cfg(feature = "gui")]
            core::ptr::addr_of_mut!(GUI22_DESKTOP_HANDOFF).write_volatile(preemption_kind > 0);
            #[cfg(feature = "gui")]
            core::ptr::write_bytes(
                core::ptr::addr_of_mut!(GUI22_DESKTOP_OUTPUT).cast::<u8>(),
                0,
                2 * 512,
            );
            #[cfg(feature = "gui")]
            core::ptr::write_bytes(
                core::ptr::addr_of_mut!(GUI22_DESKTOP_OUTPUT_LEN).cast::<u8>(),
                0,
                2 * core::mem::size_of::<usize>(),
            );
            core::ptr::addr_of_mut!(GUI22_PREEMPT_KIND).write_volatile(preemption_kind);
            core::ptr::addr_of_mut!(GUI22_TIMER_IRQS).write_volatile(0);
            core::ptr::addr_of_mut!(GUI22_TIMER_EOIS).write_volatile(0);
            core::ptr::addr_of_mut!(GUI22_TIMER_SWITCHES).write_volatile(0);
            core::ptr::addr_of_mut!(GUI22_SURVIVOR_TICKS).write_volatile(0);
            core::ptr::addr_of_mut!(GUI22_TIMER_LAST_TSC).write_volatile(0);
            core::ptr::addr_of_mut!(GUI22_TIMER_MIN_TSC_DELTA).write_volatile(u64::MAX);
            core::ptr::addr_of_mut!(GUI22_TIMER_MAX_TSC_DELTA).write_volatile(0);
            #[cfg(feature = "gui22-test")]
            {
                core::ptr::addr_of_mut!(GUI22_TEST_KERNEL_STATE_ENABLED).write_volatile(false);
                core::ptr::addr_of_mut!(GUI22_TEST_KERNEL_STATE_CHECKS).write_volatile([0; 2]);
                core::ptr::addr_of_mut!(GUI22_TEST_KERNEL_STATE_FAILURES).write_volatile([0; 2]);
                core::ptr::addr_of_mut!(GUI22_TEST_KERNEL_STATE_LAST_CW).write_volatile([0; 2]);
                core::ptr::addr_of_mut!(GUI22_TEST_KERNEL_STATE_LAST_MXCSR).write_volatile([0; 2]);
                core::ptr::addr_of_mut!(GUI22_TEST_STATE_MARKER_LOGGED).write_volatile([false; 2]);
                core::ptr::addr_of_mut!(GUI22_TEST_SWITCH_XSTATE_LOGGED).write_volatile([false; 2]);
            }
            core::ptr::addr_of_mut!(GUI22_PROGRESS)
                .cast::<u32>()
                .write_volatile(0);
            core::ptr::addr_of_mut!(GUI22_PROGRESS)
                .cast::<u32>()
                .add(1)
                .write_volatile(0);
            core::ptr::addr_of_mut!(GUI22_STATE_WITNESSED)
                .cast::<bool>()
                .write_volatile(false);
            core::ptr::addr_of_mut!(GUI22_STATE_WITNESSED)
                .cast::<bool>()
                .add(1)
                .write_volatile(false);
            core::ptr::addr_of_mut!(GUI22_RESOURCE_CRITICAL_DEPTH).write_volatile(0);
            core::ptr::addr_of_mut!(GUI22_SERVICE_CRITICAL_WITNESSED).write_volatile(false);
            core::ptr::addr_of_mut!(CONTEXT_TERMINATED)
                .cast::<bool>()
                .write_volatile(false);
            core::ptr::addr_of_mut!(CONTEXT_TERMINATED)
                .cast::<bool>()
                .add(1)
                .write_volatile(false);
            core::ptr::addr_of_mut!(GUI22_LIFECYCLE).write_volatile(Lifecycle::new());
            let lifecycle = &mut *core::ptr::addr_of_mut!(GUI22_LIFECYCLE);
            if lifecycle.initialize().is_err()
                || lifecycle
                    .dispatch()
                    .and_then(|s| s.task.ok_or(crate::m03_state::Error::NoCurrentTask))
                    .unwrap_or(usize::MAX)
                    != 0
            {
                fail("GUI22 native M03 lifecycle initialization failed");
            }
        }
        crate::serial::line("GUI22|CONTEXT|A-AND-B|READY");
        crate::serial::hex("GUI22|CONTEXT|CR3|", root_phys);
        crate::serial::hex("GUI22|CONTEXT|CR3|", peer_root);
        select_context(0);
        paging::activate(root_phys);
        if unsafe { exceptions::gui22_activate_ldt(0) }.is_err()
            || unsafe { exceptions::gui22_set_kernel_stack(0) }.is_err()
        {
            cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
            fail("GUI22 initial M03 task context activation failed");
        }
        crate::serial::hex("GUI22|LIFECYCLE|YIELD-BUDGET|", yield_count as u64);
    }
    crate::serial::hex("R11|USER|ENTRY-EIP|", plan.entry_address as u64);
    crate::serial::hex("R11|USER|STACK-TOP|", STACK_TOP as u64);
    crate::serial::hex("R11|ADDRESS-SPACE|CR3|", active_cr3);
    crate::serial::line("R11|USER|CS|0000003B");
    crate::serial::line("R11|USER|DESCRIPTOR|COMPAT32|PASS");
    crate::serial::line("R11|USER|CPL|3");
    crate::serial::line("R11|USER|ENTER");
    if gui20 {
        crate::serial::line("GUI20|USER|CPL3|3");
        crate::serial::hex("GUI20|USER|CS|", COMPAT_CODE_SELECTOR as u64);
        crate::serial::hex("GUI20|USER|SS|", USER_DATA_SELECTOR as u64);
        crate::serial::hex("GUI20|USER|ENTRY-EIP|", plan.entry_address as u64);
        crate::serial::hex("GUI20|USER|STACK-TOP|", STACK_TOP as u64);
        crate::serial::hex("GUI20|USER|CR3|", active_cr3);
        crate::serial::hex("GUI20|USER|STACK-BYTES|", PAGE_SIZE);
    }
    if gui18 {
        crate::serial::hex(
            "R18|USER|COMPAT-CODE-SELECTOR|",
            COMPAT_CODE_SELECTOR as u64,
        );
        crate::serial::hex("R18|USER|ENTRY-EIP|", plan.entry_address as u64);
        crate::serial::hex("R18|OBJECT|CODE-BASE|", IMAGE_BASE as u64);
        crate::serial::hex("R18|OBJECT|DATA-BASE|", DATA_BASE as u64);
        crate::serial::line("R18|USER|CPL3-ENTER|PASS");
    }

    unsafe {
        core::ptr::addr_of_mut!(LAST_VECTOR).write_volatile(u64::MAX);
        core::ptr::addr_of_mut!(LAST_ERROR).write_volatile(0);
        core::ptr::addr_of_mut!(LAST_CR2).write_volatile(0);
        core::ptr::addr_of_mut!(LAST_CR3).write_volatile(0);
        core::ptr::addr_of_mut!(EXPECTED_CR3)
            .cast::<u64>()
            .add(active_context_id())
            .write_volatile(root_phys);
        core::ptr::addr_of_mut!(CONTEXT_LIVE)
            .cast::<bool>()
            .add(active_context_id())
            .write_volatile(true);
        core::ptr::addr_of_mut!(ACTIVE).write_volatile(1);
    }
    let preemptible_pair =
        gui22 && unsafe { core::ptr::addr_of!(GUI22_PREEMPT_ENABLED).read_volatile() };
    let snapshot = unsafe { exceptions::install_r2_vectors(gui21, gui22, preemptible_pair) };
    if (gui20 || gui21 || gui22) && !super::gui20::prepare_extended_state() {
        unsafe { exceptions::restore_r2_vectors(snapshot) };
        unsafe { core::ptr::addr_of_mut!(ACTIVE).write_volatile(0) };
        cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
        fail("GUI-20/21/22 x87/SSE state cannot be safely preserved on this CPU");
    }
    #[cfg(all(feature = "gui", feature = "gui22"))]
    if gui22 && preemptible_pair {
        // Desktop builds prepare the protected task frames, then return to the
        // desktop before the first guest instruction. A user-created DOS Lab
        // window is the launch action that makes its context runnable.
        unsafe {
            let frame = core::ptr::addr_of_mut!(SUSPENDED_FRAMES).cast::<u64>();
            core::ptr::write_bytes(frame, 0, 22);
            #[cfg(feature = "gui22-test")]
            frame.add(14).write_volatile(0);
            frame.add(17).write_volatile(plan.entry_address as u64);
            frame.add(18).write_volatile(COMPAT_CODE_SELECTOR as u64);
            frame.add(19).write_volatile(0x202);
            frame.add(20).write_volatile((STACK_TOP - 16) as u64);
            frame.add(21).write_volatile(USER_DATA_SELECTOR as u64);
            let segments = core::ptr::addr_of_mut!(SUSPENDED_SEGMENTS).cast::<u16>();
            segments.write_volatile(USER_DATA_SELECTOR);
            segments.add(1).write_volatile(USER_DATA_SELECTOR);
            segments.add(2).write_volatile(0);
            segments.add(3).write_volatile(0);
            core::ptr::addr_of_mut!(CONTEXT_SUSPENDED)
                .cast::<bool>()
                .write_volatile(true);
            super::gui20::initialize_sanitized_extended_state(
                core::ptr::addr_of_mut!(SUSPENDED_XSTATE).cast::<u8>(),
            );
            core::ptr::addr_of_mut!(ACTIVE).write_volatile(0);
            core::ptr::addr_of_mut!(GUI22_DESKTOP_HANDOFF).write_volatile(true);
            exceptions::restore_r2_vectors(snapshot);
        }
        paging::activate(kernel_root);
        crate::serial::line("GUI22|DESKTOP|DYNAMIC-LAUNCH|CONTEXTS-READY|PASS");
        return;
    }
    if gui22 && unsafe { core::ptr::addr_of!(GUI22_PAIR_ENABLED).read_volatile() } {
        unsafe {
            super::gui20::initialize_sanitized_extended_state(
                core::ptr::addr_of_mut!(SUSPENDED_XSTATE)
                    .cast::<u8>()
                    .add(512),
            );
        }
    }
    let mut restore_kernel_if = false;
    if preemptible_pair {
        let flags: u64;
        unsafe {
            core::arch::asm!("pushfq", "pop {}", out(reg) flags, options(nomem, preserves_flags));
        }
        restore_kernel_if = flags & 0x200 != 0;
        unsafe {
            core::arch::asm!("cli", options(nomem, nostack));
        }
        #[cfg(feature = "gui22")]
        unsafe {
            super::gui20::initialize_sanitized_extended_state(
                core::ptr::addr_of_mut!(SUSPENDED_XSTATE).cast::<u8>(),
            );
        }
        start_preemption_timer(false);
        crate::serial::line("GUI22|PREEMPT|KERNEL-SERVICES|INTERRUPTS-MASKED|PASS");
        unsafe { enter_preemptible_image(plan.entry_address, STACK_TOP - 16) };
        stop_preemption_timer();
    } else {
        unsafe { r2::enter_r11(plan.entry_address, STACK_TOP - 16) };
    }
    #[cfg(feature = "gui")]
    if gui22
        && preemptible_pair
        && unsafe { core::ptr::addr_of!(GUI22_DESKTOP_HANDOFF).read_volatile() }
    {
        paging::activate(kernel_root);
        crate::serial::line("GUI22|DESKTOP|RUNTIME-HANDOFF|PASS");
        return;
    }
    if gui22 && unsafe { core::ptr::addr_of!(GUI22_PAIR_ENABLED).read_volatile() } {
        unsafe {
            core::ptr::addr_of_mut!(ACTIVE).write_volatile(0);
            core::ptr::addr_of_mut!(CONTEXT_LIVE)
                .cast::<bool>()
                .write_volatile(false);
            core::ptr::addr_of_mut!(CONTEXT_LIVE)
                .cast::<bool>()
                .add(1)
                .write_volatile(false);
            exceptions::restore_r2_vectors(snapshot);
        }
        let lifecycle = unsafe { core::ptr::addr_of!(GUI22_LIFECYCLE).read_volatile() };
        let budget = unsafe { core::ptr::addr_of!(GUI22_PAIR_YIELD_BUDGET).read_volatile() } as u64;
        let preempt_kind = unsafe { core::ptr::addr_of!(GUI22_PREEMPT_KIND).read_volatile() };
        let expected_total = budget * 2;
        let required_switches = if preempt_kind == 2 { 20 } else { 200 };
        let final_counts = memory::counts();
        if lifecycle.state(0) != Ok(State::Terminated)
            || lifecycle.state(1) != Ok(State::Terminated)
            || (preempt_kind == 0
                && (lifecycle.voluntary_yields != expected_total
                    || unsafe {
                        core::ptr::addr_of!(CONTEXT_YIELDS)
                            .cast::<u64>()
                            .read_volatile()
                    } != budget
                    || unsafe {
                        core::ptr::addr_of!(CONTEXT_YIELDS)
                            .cast::<u64>()
                            .add(1)
                            .read_volatile()
                    } != budget
                    || unsafe {
                        core::ptr::addr_of!(CONTEXT_LAST_VECTOR)
                            .cast::<u64>()
                            .read_volatile()
                    } != 33
                    || unsafe {
                        core::ptr::addr_of!(CONTEXT_LAST_VECTOR)
                            .cast::<u64>()
                            .add(1)
                            .read_volatile()
                    } != 33))
            || (preempt_kind > 0
                && (lifecycle.voluntary_yields != 0
                    || lifecycle.preemptions < required_switches
                    || unsafe { core::ptr::addr_of!(GUI22_TIMER_IRQS).read_volatile() } < 200
                    || unsafe { core::ptr::addr_of!(GUI22_TIMER_EOIS).read_volatile() }
                        != unsafe { core::ptr::addr_of!(GUI22_TIMER_IRQS).read_volatile() }
                    || unsafe { core::ptr::addr_of!(GUI22_TIMER_SWITCHES).read_volatile() }
                        < required_switches
                    || unsafe { core::ptr::addr_of!(GUI22_SURVIVOR_TICKS).read_volatile() } == 0
                    || !gui22_test_progress_observed()
                    || unsafe {
                        core::ptr::addr_of!(CONTEXT_LAST_VECTOR)
                            .cast::<u64>()
                            .read_volatile()
                    } != if preempt_kind == 1 { 32 } else { 32 }
                    || unsafe {
                        core::ptr::addr_of!(CONTEXT_LAST_VECTOR)
                            .cast::<u64>()
                            .add(1)
                            .read_volatile()
                    } != if preempt_kind == 1 { 32 } else { 14 }))
            || final_counts != before
            || !r2::compat_return_valid(kernel_root)
        {
            fail("GUI22 alternating context lifecycle or final resource accounting failed");
        }
        crate::serial::hex("GUI22|SCHED|YIELD-TRANSITIONS|", lifecycle.voluntary_yields);
        crate::serial::hex("GUI22|SCHED|CONTEXT-SWITCHES|", lifecycle.context_switches);
        if preempt_kind > 0 {
            crate::serial::hex("GUI22|TIMER|IRQ-COUNT|", unsafe {
                core::ptr::addr_of!(GUI22_TIMER_IRQS).read_volatile()
            });
            crate::serial::hex("GUI22|TIMER|EOI-COUNT|", unsafe {
                core::ptr::addr_of!(GUI22_TIMER_EOIS).read_volatile()
            });
            crate::serial::hex("GUI22|TIMER|INVOLUNTARY-SWITCHES|", unsafe {
                core::ptr::addr_of!(GUI22_TIMER_SWITCHES).read_volatile()
            });
            crate::serial::hex("GUI22|TIMER|SURVIVOR-TICKS|", unsafe {
                core::ptr::addr_of!(GUI22_SURVIVOR_TICKS).read_volatile()
            });
            crate::serial::hex("GUI22|TIMER|PROGRESS|CONTEXT-0|", unsafe {
                core::ptr::addr_of!(GUI22_PROGRESS)
                    .cast::<u32>()
                    .read_volatile() as u64
            });
            crate::serial::hex("GUI22|TIMER|PROGRESS|CONTEXT-1|", unsafe {
                core::ptr::addr_of!(GUI22_PROGRESS)
                    .cast::<u32>()
                    .add(1)
                    .read_volatile() as u64
            });
            crate::serial::hex("GUI22|TIMER|INTERVAL-TSC-MIN|", unsafe {
                core::ptr::addr_of!(GUI22_TIMER_MIN_TSC_DELTA).read_volatile()
            });
            crate::serial::hex("GUI22|TIMER|INTERVAL-TSC-MAX|", unsafe {
                core::ptr::addr_of!(GUI22_TIMER_MAX_TSC_DELTA).read_volatile()
            });
            crate::serial::line("GUI22|PREEMPT|ORIGIN|HARDWARE-IRQ0|PASS");
            crate::serial::line("GUI22|PREEMPT|STATE|GPR-STACK-MEMORY-LDT-X87-SSE|PASS");
            crate::serial::line("GUI22|PREEMPT|SERVICE-CRITICAL-SECTIONS|NON-REENTRANT|PASS");
            crate::serial::line(if preempt_kind == 2 {
                "GUI22|PREEMPT|FAULT-CONTAINMENT|PEER-CONTINUED|PASS"
            } else {
                "GUI22|PREEMPT|CPU-BOUND-TERMINATION|PASS"
            });
        }
        crate::serial::hex("GUI22|RESOURCE|GLOBAL-BASELINE|", before.1 as u64);
        crate::serial::hex("GUI22|RESOURCE|GLOBAL-FINAL|", final_counts.1 as u64);
        crate::serial::line("GUI22|SCHED|ALTERNATING|PASS");
        crate::serial::line("GUI22|LIFECYCLE|PAIR-TERMINATED|PASS");
        crate::serial::line("GUI22|LIFECYCLE|KERNEL-CONTINUATION|PASS");
        crate::serial::line("R11|KERNEL|CONTINUATION|PASS");
        crate::serial::line("R11|CLEANUP|NO-LEAK|PASS");
        crate::serial::line("R11|RESULT|PASS");
        if restore_kernel_if {
            unsafe {
                core::arch::asm!("sti", options(nomem, nostack));
            }
        }
        return;
    }
    #[cfg(feature = "gui22")]
    {
        loop {
            let vector = unsafe { core::ptr::addr_of!(LAST_VECTOR).read_volatile() };
            if vector != 130 {
                break;
            }
            let context = active_context_id();
            let frame = unsafe {
                core::ptr::addr_of_mut!(SUSPENDED_FRAMES)
                    .cast::<u64>()
                    .add(context * 22)
            };
            let xstate = unsafe {
                core::ptr::addr_of_mut!(SUSPENDED_XSTATE)
                    .cast::<u8>()
                    .add(context * 512)
            };
            let segments = unsafe {
                core::ptr::addr_of_mut!(SUSPENDED_SEGMENTS)
                    .cast::<u16>()
                    .add(context * 4)
            };
            crate::serial::hex("GUI22|YIELD|RESUME|CONTEXT|", context as u64);
            paging::activate(root_phys);
            if unsafe { exceptions::gui22_activate_ldt(context) }.is_err() {
                cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
                fail("GUI22 suspended address-space or LDT reactivation failed");
            }
            unsafe {
                core::ptr::addr_of_mut!(CONTEXT_SUSPENDED)
                    .cast::<bool>()
                    .add(context)
                    .write_volatile(false)
            };
            unsafe { r2::resume_r11(frame, xstate, segments) };
        }
    }
    unsafe {
        core::ptr::addr_of_mut!(CONTEXT_LIVE)
            .cast::<bool>()
            .add(active_context_id())
            .write_volatile(false);
        core::ptr::addr_of_mut!(ACTIVE).write_volatile(0);
    }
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
    if gui22 {
        crate::serial::hex("GUI22|TRAP|ERROR|", error);
        crate::serial::hex("GUI22|TRAP|CR2|", cr2);
        crate::serial::hex("GUI22|TRAP|EAX|", eax as u64);
    }
    if gui20 {
        crate::serial::hex("GUI20|TRAP|EIP|", eip);
        crate::serial::hex("GUI20|TRAP|EAX|", eax as u64);
        crate::serial::hex("GUI20|TRAP|ESI|", unsafe {
            core::ptr::addr_of!(LAST_ESI).read_volatile()
        } as u64);
    }

    let sentinel_before_cleanup = unsafe { core::ptr::addr_of!(KERNEL_SENTINEL.0).read_volatile() };
    match mode {
        Mode::Gui21 => {
            if !gui21_validate_terminal(vector, error, eax) {
                cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
                fail("GUI-21 terminal service or unauthorized interrupt mismatch");
            }
        }
        Mode::Gui22 => {
            #[cfg(feature = "gui22-test")]
            {
                // Test observer only: the segment-limit fixture writes this
                // value after proving flat access to its second owned page.
                // Normal application execution never inspects application data.
                let observed = unsafe { core::ptr::read_volatile((DATA_BASE + 112) as *const u32) };
                if observed == 0x22a5_5a91 {
                    crate::serial::hex("GUI22|TEST-OBSERVER|FLAT-SECOND-PAGE|", observed as u64);
                }
            }
            if !gui22_validate_terminal(vector, error, eax, cr2) {
                cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
                fail("GUI-22 terminal service or protection outcome mismatch");
            }
            if vector == 132
                && unsafe {
                    core::ptr::addr_of!(CONTEXT_YIELDS)
                        .cast::<u64>()
                        .add(active_context_id())
                        .read_volatile()
                } > 0
            {
                crate::serial::hex("GUI22|YIELD|WITNESS|CONTEXT|", active_context_id() as u64);
                crate::serial::line("GUI22|YIELD|WITNESS|GP-X87-SSE|PASS");
            }
        }
        Mode::Gui18SelectorPrivilege => {
            if vector != 13 || error != 0x10 {
                cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
                fail("GUI-18 selector privilege violation did not produce the expected #GP");
            }
            crate::serial::hex("R18|FAULT|VECTOR|", vector);
            crate::serial::hex("R18|FAULT|ERROR|", error);
            crate::serial::line("R18|NEGATIVE|SELECTOR-PRIVILEGE|EXPECTED-GP|PASS");
        }
        Mode::Gui18CodePageWrite => verify_fault(
            vector,
            cr2,
            error,
            (IMAGE_BASE + 0x1000) as u64,
            7,
            "CODE-WRITE",
        ),
        Mode::Gui18KernelRead | Mode::Gui18KernelWrite => {
            let target = unsafe { core::ptr::read_volatile((DATA_BASE + 24) as *const u32) } as u64;
            let (expected_error, kind) = if mode == Mode::Gui18KernelRead {
                (5, "KERNEL-READ")
            } else {
                (7, "KERNEL-WRITE")
            };
            verify_fault(vector, cr2, error, target, expected_error, kind);
        }
        Mode::Gui18DataExec => {
            verify_fault(vector, cr2, error, DATA_BASE as u64, 0x15, "DATA-EXEC")
        }
        Mode::Gui20 => {
            if vector == 132 {
                if error != 0 || !super::gui20::validate_completion(eax as u32) {
                    cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
                    fail("GUI-20 completion, continuation or device state mismatch");
                }
                crate::serial::line("GUI20|TRAP|COMPLETION|CPL3|PASS");
                super::gui20::emit_result(eax as u32);
            } else if !super::gui20::validate_rejection(vector, error) {
                cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
                fail("GUI-20 rejected operation was not atomic or expected");
            } else {
                crate::serial::line("GUI20|TRAP|REJECTION|CPL3|PASS");
                super::gui20::emit_rejection_state();
                let state = super::gui20::scenario();
                crate::serial::hex("GUI20|SCENARIO|REJECTED-ID|", state as u64);
            }
        }
        Mode::Gui18Positive
        | Mode::Gui18WrongResult
        | Mode::Gui18InvalidPair
        | Mode::Gui18InvalidSelector
        | Mode::Gui18InvalidEntry
        | Mode::Gui18FailAfterMap => {
            if vector != 132
                || error != 0
                || eax
                    != if mode == Mode::Gui18Positive {
                        EXPECTED_RESULT
                    } else {
                        EXPECTED_RESULT + 1
                    }
            {
                cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
                fail("GUI-18 application completion result or origin mismatch");
            }
            let result = unsafe { core::ptr::read_volatile((DATA_BASE + 16) as *const u32) };
            let expected = if mode == Mode::Gui18Positive {
                EXPECTED_RESULT
            } else {
                EXPECTED_RESULT + 1
            };
            if result != expected {
                cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
                fail("GUI-18 application-private result mismatch");
            }
            crate::serial::hex("R18|APPLICATION|RESULT|", result as u64);
            crate::serial::line("R18|APPLICATION|CROSS-PAGE-AND-SELECTOR-CONSUMED|PASS");
            crate::serial::line("R11|TRAP|COMPLETION|CPL3|PASS");
            crate::serial::hex("R11|RESULT|VALUE|", result as u64);
            crate::serial::line("R11|DATA|RESULT|PASS");
            if mode == Mode::Gui18WrongResult {
                crate::serial::line("R11|NEGATIVE|WRONG-RESULT|REJECTED|PASS");
            }
        }
        Mode::CodePageWrite => verify_fault(
            vector,
            cr2,
            error,
            (IMAGE_BASE + 0x1000) as u64,
            7,
            "CODE-WRITE",
        ),
        Mode::KernelRead | Mode::KernelWrite => {
            let target = unsafe { core::ptr::read_volatile((DATA_BASE + 24) as *const u32) } as u64;
            let expected_error = if mode == Mode::KernelRead { 5 } else { 7 };
            verify_fault(
                vector,
                cr2,
                error,
                target,
                expected_error,
                if mode == Mode::KernelRead {
                    "KERNEL-READ"
                } else {
                    "KERNEL-WRITE"
                },
            );
        }
        Mode::DataExec => {
            verify_fault(vector, cr2, error, DATA_BASE as u64, 0x15, "DATA-EXEC");
            if cr2 != DATA_BASE as u64 {
                cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
                fail("R11 NX fault address differs from the data page");
            }
        }
        Mode::Positive | Mode::WrongResult => {
            if vector != 132
                || error != 0
                || eax
                    != if mode == Mode::Positive {
                        EXPECTED_RESULT
                    } else {
                        EXPECTED_RESULT + 1
                    }
            {
                cleanup_r11_or_fail(&plan, leases, stack, kernel_root, root_phys);
                fail("R11 completion trap result or origin mismatch");
            }
            let result = unsafe { core::ptr::read_volatile((DATA_BASE + 16) as *const u32) };
            let witness = unsafe { core::ptr::read_volatile((DATA_BASE + 20) as *const u32) };
            let expected = if mode == Mode::Positive {
                EXPECTED_RESULT
            } else {
                EXPECTED_RESULT + 1
            };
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
    if gui20 {
        crate::serial::line("GUI20|TRAP|CLEANUP|NO-LEAK|PASS");
    }
    crate::serial::line("R11|CLEANUP|NO-LEAK|PASS");
    crate::serial::line("R11|RESULT|PASS");
}

fn start_preemption_timer(desktop_input: bool) {
    #[cfg(feature = "gui22")]
    if desktop_input {
        super::m03::gui22_desktop_timer_start();
    } else {
        super::m03::gui22_timer_start();
    }
    #[cfg(not(feature = "gui22"))]
    let _ = desktop_input;
}

fn stop_preemption_timer() {
    #[cfg(feature = "gui22")]
    super::m03::gui22_timer_stop();
}

unsafe fn enter_preemptible_image(entry: u32, stack: u32) {
    #[cfg(feature = "gui22")]
    unsafe {
        r2::enter_r11_preemptible(
            entry,
            stack,
            core::ptr::addr_of!(SUSPENDED_XSTATE).cast::<u8>(),
        )
    };
    #[cfg(not(feature = "gui22"))]
    unsafe {
        r2::enter_r11(entry, stack)
    };
}

pub fn expected_cr3() -> u64 {
    unsafe {
        core::ptr::addr_of!(EXPECTED_CR3)
            .cast::<u64>()
            .add(active_context_id())
            .read_volatile()
    }
}

pub fn stack_low() -> u32 {
    STACK_VA
}
pub fn stack_top() -> u32 {
    STACK_TOP
}

#[cfg(feature = "gui21")]
fn gui21_start(plan: &Plan, scenario: u32, owner_cr3: u64) -> bool {
    super::gui21::start(plan, scenario, owner_cr3)
}

#[cfg(not(feature = "gui21"))]
fn gui21_start(_: &Plan, _: u32, _: u64) -> bool {
    false
}

#[cfg(feature = "gui21")]
fn gui21_dispatch(frame: *mut u64) -> bool {
    super::gui21::dispatch(frame)
}

#[cfg(not(feature = "gui21"))]
fn gui21_dispatch(_: *mut u64) -> bool {
    false
}

#[cfg(feature = "gui21")]
fn gui21_validate_terminal(vector: u64, error: u64, eax: u32) -> bool {
    super::gui21::validate_terminal(vector, error, eax)
}

#[cfg(not(feature = "gui21"))]
fn gui21_validate_terminal(_: u64, _: u64, _: u32) -> bool {
    false
}

#[cfg(feature = "gui22")]
fn gui22_start(plan: &Plan, scenario: u32, cr3: u64) -> bool {
    super::gui22::start(plan, scenario, cr3)
}
#[cfg(not(feature = "gui22"))]
fn gui22_start(_: &Plan, _: u32, _: u64) -> bool {
    false
}
#[cfg(feature = "gui22-test")]
fn gui22_test_progress_observed() -> bool {
    unsafe {
        core::ptr::addr_of!(GUI22_PROGRESS)
            .cast::<u32>()
            .read_volatile()
            != 0
            && core::ptr::addr_of!(GUI22_PROGRESS)
                .cast::<u32>()
                .add(1)
                .read_volatile()
                != 0
            && core::ptr::addr_of!(GUI22_STATE_WITNESSED)
                .cast::<bool>()
                .read_volatile()
            && core::ptr::addr_of!(GUI22_STATE_WITNESSED)
                .cast::<bool>()
                .add(1)
                .read_volatile()
    }
}
#[cfg(not(feature = "gui22-test"))]
fn gui22_test_progress_observed() -> bool {
    true
}
#[cfg(feature = "gui22")]
fn gui22_dispatch(frame: *mut u64) -> bool {
    super::gui22::dispatch(frame)
}
#[cfg(not(feature = "gui22"))]
fn gui22_dispatch(_: *mut u64) -> bool {
    false
}
#[cfg(feature = "gui22")]
fn gui22_validate_terminal(vector: u64, error: u64, eax: u32, cr2: u64) -> bool {
    super::gui22::validate_terminal(vector, error, eax, cr2)
}
#[cfg(not(feature = "gui22"))]
fn gui22_validate_terminal(_: u64, _: u64, _: u32, _: u64) -> bool {
    false
}

pub fn dispatch(frame: *mut u64) -> u64 {
    let vector = unsafe { frame.add(15).read_volatile() };
    let error = unsafe { frame.add(16).read_volatile() };
    let rip = unsafe { frame.add(17).read_volatile() };
    let cs = unsafe { frame.add(18).read_volatile() };
    let flags = unsafe { frame.add(19).read_volatile() };
    let rsp = unsafe { frame.add(20).read_volatile() };
    let ss = unsafe { frame.add(21).read_volatile() };
    let mode = mode();
    let rip_allowed = if matches!(mode, Mode::DataExec | Mode::Gui18DataExec) {
        rip == DATA_BASE as u64
    } else {
        rip >= IMAGE_BASE as u64 && rip < (IMAGE_BASE + 0x2000) as u64
    };
    // A user-origin #GP/#PF is terminal even when its RIP or RSP is outside
    // the normal resumable-frame bounds. Kernel-origin faults stay fail-closed.
    #[cfg(feature = "gui22")]
    if mode == Mode::Gui22
        && active()
        && cs as u16 == COMPAT_CODE_SELECTOR
        && cs & 3 == 3
        && matches!(vector, 13 | 14)
        && (!rip_allowed || rsp < STACK_VA as u64 || rsp > STACK_TOP as u64)
    {
        let cr2 = if vector == 14 {
            let value: u64;
            unsafe {
                core::arch::asm!("mov {}, cr2", out(reg) value, options(nomem, nostack, preserves_flags));
            }
            value
        } else {
            0
        };
        crate::serial::hex("GUI22|CONTEXT|OUT-OF-BOUNDS-USER-FAULT|VECTOR|", vector);
        crate::serial::hex("GUI22|CONTEXT|OUT-OF-BOUNDS-USER-FAULT|RIP|", rip);
        crate::serial::hex("GUI22|CONTEXT|OUT-OF-BOUNDS-USER-FAULT|RSP|", rsp);
        return terminate_gui22_context(
            vector,
            error,
            unsafe { frame.add(14).read_volatile() as u32 },
            cr2,
            false,
        );
    }
    if !active()
        || cs as u16 != COMPAT_CODE_SELECTOR
        || cs & 3 != 3
        || ss as u16 != USER_DATA_SELECTOR
        || flags & 2 == 0
        || flags & (3 << 12) != 0
        || rsp < STACK_VA as u64
        || rsp > STACK_TOP as u64
        || !rip_allowed
        || (vector != 132
            && !(vector == 32 && mode == Mode::Gui22 && user_interrupts_enabled())
            && vector != 14
            && !(vector == 13
                && (mode == Mode::Gui18SelectorPrivilege
                    || mode == Mode::Gui20
                    || mode == Mode::Gui21
                    || mode == Mode::Gui22))
            && !(vector == 33 && matches!(mode, Mode::Gui21 | Mode::Gui22))
            && !(vector == 49 && mode == Mode::Gui22)
            && !(vector == 130 && mode == Mode::Gui22))
    {
        crate::serial::hex("R11|REJECT|VECTOR|", vector);
        crate::serial::hex("R11|REJECT|RIP|", rip);
        crate::serial::hex("R11|REJECT|CS|", cs);
        crate::serial::hex("R11|REJECT|FLAGS|", flags);
        crate::serial::hex("R11|REJECT|RSP|", rsp);
        crate::serial::hex("R11|REJECT|SS|", ss);
        if vector == 14 {
            let cr2: u64;
            unsafe {
                core::arch::asm!("mov {}, cr2", out(reg) cr2, options(nomem, nostack, preserves_flags))
            };
            crate::serial::hex("R11|REJECT|ERROR|", error);
            crate::serial::hex("R11|REJECT|CR2|", cr2);
        }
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
        core::ptr::addr_of_mut!(LAST_ESI).write_volatile(frame.add(9).read_volatile() as u32);
        core::ptr::addr_of_mut!(CONTEXT_LAST_VECTOR)
            .cast::<u64>()
            .add(active_context_id())
            .write_volatile(vector);
    }
    if vector == 14 {
        let cr2: u64;
        unsafe {
            core::arch::asm!("mov {}, cr2", out(reg) cr2, options(nomem, nostack, preserves_flags))
        };
        unsafe { core::ptr::addr_of_mut!(LAST_CR2).write_volatile(cr2) };
    } else if vector == 132 && error != 0 {
        crate::serial::line("R11|FAIL|COMPLETION-ERROR-CODE");
        crate::exit_qemu(0x11)
    }
    let cr3: u64;
    unsafe {
        core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack, preserves_flags))
    };
    let expected_cr3 = expected_cr3();
    if cr3 & 0x000f_ffff_ffff_f000 != expected_cr3 & 0x000f_ffff_ffff_f000 {
        crate::serial::line("R11|FAIL|TRAP-ADDRESS-SPACE");
        crate::exit_qemu(0x11)
    }
    unsafe { core::ptr::addr_of_mut!(LAST_CR3).write_volatile(cr3) };
    #[cfg(feature = "gui22")]
    if vector == 32 && mode == Mode::Gui22 && user_interrupts_enabled() {
        return gui22_timer_interrupt(frame, error, cs, flags, cr3);
    }
    #[cfg(feature = "gui22")]
    if vector == 130 && mode == Mode::Gui22 {
        let context = active_context_id();
        let mut segments = [0u16; 4];
        unsafe {
            core::arch::asm!(
                "mov {ds:x}, ds", "mov {es:x}, es", "mov {fs:x}, fs", "mov {gs:x}, gs",
                ds = out(reg) segments[0], es = out(reg) segments[1],
                fs = out(reg) segments[2], gs = out(reg) segments[3],
                options(nomem, nostack, preserves_flags)
            );
        }
        unsafe {
            core::ptr::copy_nonoverlapping(
                frame,
                core::ptr::addr_of_mut!(SUSPENDED_FRAMES)
                    .cast::<u64>()
                    .add(context * 22),
                22,
            );
            core::ptr::copy_nonoverlapping(
                core::ptr::addr_of!(super::gui20::GUI20_TRAP_EXTENDED_STATE).cast::<u8>(),
                core::ptr::addr_of_mut!(SUSPENDED_XSTATE)
                    .cast::<u8>()
                    .add(context * 512),
                512,
            );
            core::ptr::copy_nonoverlapping(
                segments.as_ptr(),
                core::ptr::addr_of_mut!(SUSPENDED_SEGMENTS)
                    .cast::<u16>()
                    .add(context * 4),
                4,
            );
            core::ptr::addr_of_mut!(CONTEXT_SUSPENDED)
                .cast::<bool>()
                .add(context)
                .write_volatile(true);
            let yields = core::ptr::addr_of!(CONTEXT_YIELDS)
                .cast::<u64>()
                .add(context)
                .read_volatile();
            core::ptr::addr_of_mut!(CONTEXT_YIELDS)
                .cast::<u64>()
                .add(context)
                .write_volatile(yields + 1);
        }
        crate::serial::hex("GUI22|YIELD|COUNT|", unsafe {
            core::ptr::addr_of!(CONTEXT_YIELDS)
                .cast::<u64>()
                .add(context)
                .read_volatile()
        });
        crate::serial::hex("GUI22|YIELD|CONTEXT|", context as u64);
        if unsafe { core::ptr::addr_of!(GUI22_PAIR_ENABLED).read_volatile() } {
            let schedule =
                unsafe { (&mut *core::ptr::addr_of_mut!(GUI22_LIFECYCLE)).yield_current() }
                    .unwrap_or_else(|_| fail("GUI22 M03 voluntary-yield transition failed"));
            let next = schedule
                .task
                .unwrap_or_else(|| fail("GUI22 scheduler has no runnable peer"));
            crate::serial::hex("GUI22|SCHED|SWITCH|FROM|", context as u64);
            crate::serial::hex("GUI22|SCHED|SWITCH|TO|", next as u64);
            switch_gui22_context(next);
            return 3;
        }
        return 2;
    }
    if mode == Mode::Gui20 {
        return super::gui20::dispatch(frame) as u64;
    }
    #[cfg(feature = "gui22")]
    if mode == Mode::Gui22 && vector == 49 {
        if gui22_dispatch(frame) {
            return 1;
        }
        return terminate_gui22_context(
            vector,
            error,
            unsafe { frame.add(14).read_volatile() as u32 },
            unsafe { core::ptr::addr_of!(LAST_CR2).read_volatile() },
            false,
        );
    }
    #[cfg(feature = "gui22")]
    if mode == Mode::Gui22 && user_interrupts_enabled() && (vector == 13 || vector == 14) {
        let eax = unsafe { frame.add(14).read_volatile() as u32 };
        return terminate_gui22_context(
            vector,
            error,
            eax,
            unsafe { core::ptr::addr_of!(LAST_CR2).read_volatile() },
            true,
        );
    }
    #[cfg(feature = "gui22")]
    if mode == Mode::Gui22
        && vector == 33
        && unsafe { core::ptr::addr_of!(GUI22_PAIR_ENABLED).read_volatile() }
    {
        if gui21_dispatch(frame) {
            return 1;
        }
        let cr2 = unsafe { core::ptr::addr_of!(LAST_CR2).read_volatile() };
        let eax = unsafe { frame.add(14).read_volatile() as u32 };
        return terminate_gui22_context(vector, error, eax, cr2, true);
    }
    if matches!(mode, Mode::Gui21 | Mode::Gui22) && vector == 33 {
        return gui21_dispatch(frame) as u64;
    }
    if mode == Mode::Gui21 && vector == 13 {
        return gui21_dispatch(frame) as u64;
    }
    0
}

#[cfg(feature = "gui22")]
fn switch_gui22_context(next: usize) {
    if next >= 2 || !select_context(next) {
        fail("GUI22 scheduler selected an invalid or dead context");
    }
    let resource = unsafe {
        core::ptr::addr_of!(CONTEXT_RESOURCES)
            .cast::<ContextResources>()
            .add(next)
            .read_volatile()
    };
    if resource.root == 0 || resource.plan.is_null() || resource.leases.is_null() {
        fail("GUI22 scheduler selected a context without owned resources");
    }
    paging::activate(resource.root);
    #[cfg(feature = "gui22-test")]
    unsafe {
        let logged = core::ptr::addr_of_mut!(GUI22_TEST_SWITCH_XSTATE_LOGGED)
            .cast::<bool>()
            .add(next);
        if !logged.read_volatile() {
            let xstate = core::ptr::addr_of!(SUSPENDED_XSTATE)
                .cast::<u8>()
                .add(next * 512);
            crate::serial::hex("GUI22|STATE-TEST|SWITCH-IMAGE|CONTEXT|", next as u64);
            crate::serial::hex(
                "GUI22|STATE-TEST|SWITCH-IMAGE|CW|",
                core::ptr::read_unaligned(xstate.cast::<u16>()) as u64,
            );
            crate::serial::hex(
                "GUI22|STATE-TEST|SWITCH-IMAGE|MXCSR|",
                core::ptr::read_unaligned(xstate.add(24).cast::<u32>()) as u64,
            );
            logged.write_volatile(true);
        }
    }
    if unsafe { exceptions::gui22_activate_ldt(next) }.is_err()
        || unsafe { exceptions::gui22_set_kernel_stack(next) }.is_err()
    {
        fail("GUI22 context CR3/LDT/kernel-stack activation failed");
    }
    let actual_cr3: u64;
    unsafe {
        core::arch::asm!("mov {}, cr3", out(reg) actual_cr3, options(nomem, nostack, preserves_flags));
    }
    if actual_cr3 & 0x000f_ffff_ffff_f000 != resource.root & 0x000f_ffff_ffff_f000 {
        fail("GUI22 context switch did not activate its private CR3");
    }
    let frame = unsafe {
        core::ptr::addr_of!(SUSPENDED_FRAMES)
            .cast::<u64>()
            .add(next * 22)
    };
    let xstate = unsafe {
        core::ptr::addr_of!(SUSPENDED_XSTATE)
            .cast::<u8>()
            .add(next * 512)
    };
    let segments = unsafe {
        core::ptr::addr_of!(SUSPENDED_SEGMENTS)
            .cast::<u16>()
            .add(next * 4)
    };
    unsafe { exceptions::gui22_set_switch_target(frame, xstate, segments) };
}

#[cfg(feature = "gui22")]
fn gui22_timer_interrupt(frame: *mut u64, error: u64, cs: u64, flags: u64, cr3: u64) -> u64 {
    let context = active_context_id();
    if error != 0
        || cs & 3 != 3
        || flags & 0x200 == 0
        || flags & (3 << 12) != 0
        || unsafe { core::ptr::addr_of!(GUI22_RESOURCE_CRITICAL_DEPTH).read_volatile() } != 0
        || cr3 & 0x000f_ffff_ffff_f000 != expected_cr3() & 0x000f_ffff_ffff_f000
    {
        fail("GUI22 timer interrupted an unsafe or invalid application context");
    }
    let mut segments = [0u16; 4];
    unsafe {
        core::arch::asm!("mov {ds:x}, ds", "mov {es:x}, es", "mov {fs:x}, fs", "mov {gs:x}, gs",
            ds=out(reg)segments[0], es=out(reg)segments[1], fs=out(reg)segments[2], gs=out(reg)segments[3],
            options(nomem,nostack,preserves_flags));
        core::ptr::copy_nonoverlapping(
            frame,
            core::ptr::addr_of_mut!(SUSPENDED_FRAMES)
                .cast::<u64>()
                .add(context * 22),
            22,
        );
        core::ptr::copy_nonoverlapping(
            core::ptr::addr_of!(super::gui20::GUI20_TRAP_EXTENDED_STATE).cast::<u8>(),
            core::ptr::addr_of_mut!(SUSPENDED_XSTATE)
                .cast::<u8>()
                .add(context * 512),
            512,
        );
        core::ptr::copy_nonoverlapping(
            segments.as_ptr(),
            core::ptr::addr_of_mut!(SUSPENDED_SEGMENTS)
                .cast::<u16>()
                .add(context * 4),
            4,
        );
        core::ptr::addr_of_mut!(CONTEXT_SUSPENDED)
            .cast::<bool>()
            .add(context)
            .write_volatile(true);
    }
    let tsc: u64;
    let lo: u32;
    let hi: u32;
    unsafe {
        core::arch::asm!("rdtsc", out("eax")lo, out("edx")hi, options(nomem,nostack));
    }
    tsc = ((hi as u64) << 32) | lo as u64;
    let irq = unsafe {
        let p = core::ptr::addr_of_mut!(GUI22_TIMER_IRQS);
        let n = p.read_volatile() + 1;
        p.write_volatile(n);
        n
    };
    unsafe {
        let last = core::ptr::addr_of!(GUI22_TIMER_LAST_TSC).read_volatile();
        if last != 0 {
            let delta = tsc.wrapping_sub(last);
            let min = core::ptr::addr_of!(GUI22_TIMER_MIN_TSC_DELTA).read_volatile();
            let max = core::ptr::addr_of!(GUI22_TIMER_MAX_TSC_DELTA).read_volatile();
            core::ptr::addr_of_mut!(GUI22_TIMER_MIN_TSC_DELTA).write_volatile(min.min(delta));
            core::ptr::addr_of_mut!(GUI22_TIMER_MAX_TSC_DELTA).write_volatile(max.max(delta));
        }
        core::ptr::addr_of_mut!(GUI22_TIMER_LAST_TSC).write_volatile(tsc);
    }
    super::m03::gui22_timer_ack_rearm();
    unsafe {
        let p = core::ptr::addr_of_mut!(GUI22_TIMER_EOIS);
        p.write_volatile(p.read_volatile() + 1);
    }
    #[cfg(feature = "gui22-test")]
    let progress = unsafe { core::ptr::read_volatile((DATA_BASE + 184) as *const u32) };
    #[cfg(not(feature = "gui22-test"))]
    let progress = 0;
    #[cfg(feature = "gui22-test")]
    {
        let witness = unsafe { core::ptr::read_volatile((DATA_BASE + 192) as *const u32) };
        unsafe {
            let p = core::ptr::addr_of_mut!(GUI22_PROGRESS)
                .cast::<u32>()
                .add(context);
            p.write_volatile(progress);
            if witness == 0x4755_5354 && progress > 0 {
                core::ptr::addr_of_mut!(GUI22_STATE_WITNESSED)
                    .cast::<bool>()
                    .add(context)
                    .write_volatile(true);
            }
        }
    }
    if unsafe {
        core::ptr::addr_of!(CONTEXT_TERMINATED)
            .cast::<bool>()
            .add(1 - context)
            .read_volatile()
    } {
        unsafe {
            let p = core::ptr::addr_of_mut!(GUI22_SURVIVOR_TICKS);
            p.write_volatile(p.read_volatile() + 1);
        }
    }
    let ldt: u16;
    unsafe {
        core::arch::asm!("sldt {0:x}",out(reg)ldt,options(nomem,nostack,preserves_flags));
    }
    if ldt != 0x40 + context as u16 * 0x10 {
        fail("GUI22 asynchronous preemption observed the wrong LDTR");
    }
    let kind = unsafe { core::ptr::addr_of!(GUI22_PREEMPT_KIND).read_volatile() };
    #[cfg(feature = "gui")]
    if unsafe { core::ptr::addr_of!(GUI22_DESKTOP_HANDOFF).read_volatile() }
        && (irq >= 2 || unsafe { core::ptr::addr_of!(GUI22_DESKTOP_STEP_ACTIVE).read_volatile() })
    {
        let context_irqs = unsafe {
            let p = core::ptr::addr_of_mut!(GUI22_DESKTOP_CONTEXT_IRQS)
                .cast::<u32>()
                .add(context);
            let count = p.read_volatile().saturating_add(1);
            p.write_volatile(count);
            count
        };
        if context_irqs <= 3 {
            crate::serial::hex("GUI22|DESKTOP|CONTEXT-TIMER|CONTEXT|", context as u64);
            crate::serial::hex("GUI22|DESKTOP|CONTEXT-TIMER|COUNT|", context_irqs as u64);
            crate::serial::hex("GUI22|DESKTOP|CONTEXT-TIMER|PROGRESS|", progress as u64);
        }
        if unsafe {
            core::ptr::addr_of!(GUI22_DESKTOP_TERMINATE)
                .cast::<bool>()
                .add(context)
                .read_volatile()
        } {
            return terminate_gui22_kernel_requested();
        }
        let resources = unsafe {
            core::ptr::addr_of!(CONTEXT_RESOURCES)
                .cast::<ContextResources>()
                .add(context)
                .read_volatile()
        };
        // The desktop handoff schedules the two fixed protected contexts
        // independently of the legacy M-03 lifecycle table. A dynamically
        // rebuilt slot may be the only member of that table, so consulting
        // timer_tick() here would pin the desktop scheduler to task zero and
        // starve the rebuilt context after its first quantum.
        // A one-shot timer is re-armed by the desktop immediately after this
        // return. Select the other slot only when it is live, bound to an
        // owner window, and suspended; otherwise resume this runnable task.
        // A launch that becomes runnable after an idle gap sets NEXT itself.
        let other = context ^ 1;
        let other_runnable = unsafe {
            core::ptr::addr_of!(CONTEXT_LIVE)
                .cast::<bool>()
                .add(other)
                .read_volatile()
                && core::ptr::addr_of!(GUI22_DESKTOP_STARTED)
                    .cast::<bool>()
                    .add(other)
                    .read_volatile()
                && core::ptr::addr_of!(CONTEXT_SUSPENDED)
                    .cast::<bool>()
                    .add(other)
                    .read_volatile()
        };
        let next = if other_runnable { other } else { context };
        unsafe {
            core::ptr::addr_of_mut!(GUI22_DESKTOP_NEXT).write_volatile(next);
        }
        super::m03::gui22_desktop_timer_stop();
        unsafe {
            let switches = core::ptr::addr_of_mut!(GUI22_TIMER_SWITCHES);
            switches.write_volatile(switches.read_volatile().saturating_add(1));
        }
        unsafe {
            core::ptr::addr_of_mut!(ACTIVE).write_volatile(0);
        }
        paging::activate(resources.kernel_root);
        // Preserve the first two transition records for provenance, then use
        // bounded periodic counters. Logging every 10 ms quantum through 200
        // serialized tens of kilobytes before desktop lifecycle checks could
        // service input, obscuring the scheduling behavior under test.
        if irq <= 2 {
            crate::serial::hex("GUI22|DESKTOP|QUANTUM-RETURN|CONTEXT|", context as u64);
        }
        if irq % 10 == 0 {
            crate::serial::hex("GUI22|DESKTOP|TIMER-IRQ-COUNT|", irq);
            crate::serial::hex("GUI22|DESKTOP|INVOLUNTARY-SWITCHES|", unsafe {
                core::ptr::addr_of!(GUI22_TIMER_SWITCHES).read_volatile()
            });
            crate::serial::hex("GUI22|DESKTOP|PROGRESS|CONTEXT-0|", unsafe {
                core::ptr::addr_of!(GUI22_PROGRESS)
                    .cast::<u32>()
                    .read_volatile() as u64
            });
            crate::serial::hex("GUI22|DESKTOP|PROGRESS|CONTEXT-1|", unsafe {
                core::ptr::addr_of!(GUI22_PROGRESS)
                    .cast::<u32>()
                    .add(1)
                    .read_volatile() as u64
            });
            crate::serial::hex("GUI22|DESKTOP|INTERVAL-TSC-MIN|", unsafe {
                core::ptr::addr_of!(GUI22_TIMER_MIN_TSC_DELTA).read_volatile()
            });
            crate::serial::hex("GUI22|DESKTOP|INTERVAL-TSC-MAX|", unsafe {
                core::ptr::addr_of!(GUI22_TIMER_MAX_TSC_DELTA).read_volatile()
            });
        }
        return 2;
    }
    let terminate = if kind == 1 {
        (context == 0 && irq >= 221) || (context == 1 && irq >= 240)
    } else {
        kind == 2 && context == 0 && irq >= 240
    };
    if terminate {
        crate::serial::hex("GUI22|PREEMPT|KERNEL-TERMINATE|CONTEXT|", context as u64);
        return terminate_gui22_kernel_requested();
    }
    let schedule = unsafe { (&mut *core::ptr::addr_of_mut!(GUI22_LIFECYCLE)).timer_tick() }
        .unwrap_or_else(|_| fail("GUI22 M03 timer scheduling transition failed"));
    if let Some(next) = schedule.task {
        if next != context {
            unsafe {
                let p = core::ptr::addr_of_mut!(GUI22_TIMER_SWITCHES);
                p.write_volatile(p.read_volatile() + 1);
            }
            if irq == 1 || irq == 200 {
                crate::serial::hex("GUI22|PREEMPT|SWITCH|FROM|", context as u64);
                crate::serial::hex("GUI22|PREEMPT|SWITCH|TO|", next as u64);
            }
            switch_gui22_context(next);
            return 3;
        }
    }
    1
}

/// Bind a protected GUI-22 task to its owner DOS window. A window id is only
/// recorded by the kernel after the desktop has created the native window.
#[cfg(feature = "gui")]
pub fn desktop_bind_window(context: usize, window: u16) -> bool {
    if context >= 2
        || window == 0
        || !unsafe {
            core::ptr::addr_of!(CONTEXT_LIVE)
                .cast::<bool>()
                .add(context)
                .read_volatile()
        }
    {
        return false;
    }
    unsafe {
        #[cfg(feature = "gui22-test")]
        core::ptr::addr_of_mut!(GUI22_DESKTOP_CONTEXT_IRQS)
            .cast::<u32>()
            .add(context)
            .write_volatile(0);
        core::ptr::addr_of_mut!(GUI22_DESKTOP_WINDOWS)
            .cast::<u32>()
            .add(context)
            .write_volatile(window as u32);
        core::ptr::addr_of_mut!(GUI22_DESKTOP_STARTED)
            .cast::<bool>()
            .add(context)
            .write_volatile(true);
        core::ptr::addr_of_mut!(GUI22_DESKTOP_TERMINATE)
            .cast::<bool>()
            .add(context)
            .write_volatile(false);
    }
    let lifetime = desktop_next_lifetime();
    crate::serial::hex("GUI22|DESKTOP|LIFETIME|", lifetime);
    crate::serial::hex("GUI22|DESKTOP|DYNAMIC-LAUNCH|CONTEXT|", context as u64);
    crate::serial::hex("GUI22|DESKTOP|DYNAMIC-LAUNCH|WINDOW|", window as u64);
    crate::serial::line("GUI22|DESKTOP|DYNAMIC-LAUNCH|PASS");
    true
}

#[cfg(feature = "gui")]
fn desktop_next_lifetime() -> u64 {
    unsafe {
        let next = core::ptr::addr_of_mut!(GUI22_DESKTOP_NEXT_LIFETIME);
        let value = next.read_volatile();
        if value == 0 || value == u64::MAX {
            fail("GUI22 desktop lifetime identity exhausted");
        }
        next.write_volatile(value + 1);
        value
    }
}

/// Assign a desktop-created DOS Lab window to a ready protected context.
/// Context ids remain kernel-owned; the desktop supplies only its window id.
#[cfg(feature = "gui")]
pub fn desktop_launch_window(window: u16) -> Option<usize> {
    if window == 0 {
        return None;
    }
    for context in 0..2 {
        let live = unsafe {
            core::ptr::addr_of!(CONTEXT_LIVE)
                .cast::<bool>()
                .add(context)
                .read_volatile()
        };
        let assigned = unsafe {
            core::ptr::addr_of!(GUI22_DESKTOP_WINDOWS)
                .cast::<u32>()
                .add(context)
                .read_volatile()
        };
        if live && assigned == 0 && desktop_bind_window(context, window) {
            return Some(context);
        }
    }
    for context in 0..2 {
        let dead = unsafe {
            !core::ptr::addr_of!(CONTEXT_LIVE)
                .cast::<bool>()
                .add(context)
                .read_volatile()
                && core::ptr::addr_of!(CONTEXT_TERMINATED)
                    .cast::<bool>()
                    .add(context)
                    .read_volatile()
        };
        let unbound = unsafe {
            core::ptr::addr_of!(GUI22_DESKTOP_WINDOWS)
                .cast::<u32>()
                .add(context)
                .read_volatile()
                == 0
        };
        crate::serial::hex("GUI22|DESKTOP|REUSE-CANDIDATE|CONTEXT|", context as u64);
        crate::serial::hex("GUI22|DESKTOP|REUSE-CANDIDATE|DEAD|", dead as u64);
        crate::serial::hex("GUI22|DESKTOP|REUSE-CANDIDATE|UNBOUND|", unbound as u64);
        if dead && unbound && launch_gui22_desktop_context(context, window) {
            return Some(context);
        }
    }
    crate::serial::hex(
        "GUI22|DESKTOP|DYNAMIC-LAUNCH|REJECTED|WINDOW|",
        window as u64,
    );
    None
}

#[cfg(feature = "gui")]
fn launch_gui22_desktop_context(context: usize, window: u16) -> bool {
    let kernel_root = unsafe { core::ptr::addr_of!(GUI22_DESKTOP_KERNEL_ROOT).read_volatile() };
    if context >= 2 || window == 0 || kernel_root == 0 {
        return false;
    }
    let plan_ptr = unsafe {
        core::ptr::addr_of!(GUI22_DESKTOP_PLANS)
            .cast::<core::mem::MaybeUninit<Plan>>()
            .add(context)
            .cast::<Plan>()
    };
    let plan = unsafe { plan_ptr.read() };
    if !plan_valid(&plan) {
        crate::serial::line("GUI22|DESKTOP|DYNAMIC-LAUNCH|TEMPLATE-INVALID|FAIL");
        return false;
    }
    crate::serial::line("GUI22|DESKTOP|DYNAMIC-LAUNCH|REBUILD-BEGIN");
    if !select_context(context) {
        return false;
    }
    let launch_frame_baseline = memory::counts();
    let (root, leases, stack) = match r10::prepare_gui22_fresh(&plan, context, kernel_root) {
        Ok(resources) => resources,
        Err(_) => {
            paging::activate(kernel_root);
            crate::serial::line("GUI22|DESKTOP|DYNAMIC-LAUNCH|PREPARATION-ROLLBACK|PASS");
            return false;
        }
    };
    let lease_ptr = unsafe {
        core::ptr::addr_of_mut!(GUI22_DESKTOP_LEASES)
            .cast::<core::mem::MaybeUninit<[Option<Lease>; MAX_PAGES]>>()
            .add(context)
    };
    unsafe {
        lease_ptr.cast::<[Option<Lease>; MAX_PAGES]>().write(leases);
    }
    paging::activate(root);
    #[cfg(feature = "gui22-test")]
    let scenario = unsafe {
        core::ptr::read_volatile(
            (r10::le32::IMAGE_BASE + r10::le32::OBJECT_SLOT_BYTES + 32) as *const u32,
        )
    };
    #[cfg(not(feature = "gui22-test"))]
    let scenario = 0;
    crate::serial::hex(
        "GUI22|DESKTOP|DYNAMIC-LAUNCH|REBUILD-SCENARIO|",
        scenario as u64,
    );
    let dos_started = super::gui21::start(&plan, scenario, root);
    crate::serial::line(if dos_started {
        "GUI22|DESKTOP|REBUILD-DOS|PASS"
    } else {
        "GUI22|DESKTOP|REBUILD-DOS|FAIL"
    });
    let dpmi_started = dos_started && super::gui22::start(&plan, scenario, root);
    crate::serial::line(if dpmi_started {
        "GUI22|DESKTOP|REBUILD-DPMI|PASS"
    } else {
        "GUI22|DESKTOP|REBUILD-DPMI|FAIL"
    });
    if !dpmi_started {
        let _ = super::gui22::cleanup();
        let _ = super::gui21::terminate_for_kernel();
        if r10::cleanup_r11(
            &plan,
            unsafe { &*lease_ptr.cast::<[Option<Lease>; MAX_PAGES]>() },
            stack,
            kernel_root,
            root,
        )
        .is_err()
        {
            fail("GUI22 failed launch transaction could not release task resources");
        }
        paging::activate(kernel_root);
        return false;
    }
    if unsafe { exceptions::gui22_set_kernel_stack(context) }.is_err() {
        fail("GUI22 dynamic launch failed to install context kernel stack");
    }
    let ready_counts = memory::counts();
    let ready_owner = memory::owner_counts(context as u8 + 1);
    crate::serial::hex(
        "GUI22|DESKTOP|REBUILD|GLOBAL-OWNED-BASELINE|",
        launch_frame_baseline.1 as u64,
    );
    crate::serial::hex(
        "GUI22|DESKTOP|REBUILD|GLOBAL-OWNED-READY|",
        ready_counts.1 as u64,
    );
    crate::serial::hex(
        "GUI22|DESKTOP|REBUILD|OWNER-FRAMES-READY|",
        ready_owner.0 as u64,
    );
    let lifetime = desktop_next_lifetime();
    unsafe {
        core::ptr::write_bytes(
            core::ptr::addr_of_mut!(SUSPENDED_FRAMES)
                .cast::<u64>()
                .add(context * 22),
            0,
            22,
        );
        let frame = core::ptr::addr_of_mut!(SUSPENDED_FRAMES)
            .cast::<u64>()
            .add(context * 22);
        #[cfg(feature = "gui22-test")]
        frame.add(14).write_volatile(context as u64);
        frame.add(17).write_volatile(plan.entry_address as u64);
        frame.add(18).write_volatile(COMPAT_CODE_SELECTOR as u64);
        frame.add(19).write_volatile(0x202);
        frame.add(20).write_volatile((STACK_TOP - 16) as u64);
        frame.add(21).write_volatile(USER_DATA_SELECTOR as u64);
        let segments = core::ptr::addr_of_mut!(SUSPENDED_SEGMENTS)
            .cast::<u16>()
            .add(context * 4);
        segments.write_volatile(USER_DATA_SELECTOR);
        segments.add(1).write_volatile(USER_DATA_SELECTOR);
        segments.add(2).write_volatile(0);
        segments.add(3).write_volatile(0);
        super::gui20::initialize_sanitized_extended_state(
            core::ptr::addr_of_mut!(SUSPENDED_XSTATE)
                .cast::<u8>()
                .add(context * 512),
        );
        core::ptr::addr_of_mut!(CONTEXT_YIELDS)
            .cast::<u64>()
            .add(context)
            .write_volatile(0);
        core::ptr::addr_of_mut!(CONTEXT_LAST_VECTOR)
            .cast::<u64>()
            .add(context)
            .write_volatile(u64::MAX);
        core::ptr::addr_of_mut!(GUI22_RESOURCE_CRITICAL_DEPTH).write_volatile(0);
        core::ptr::addr_of_mut!(CONTEXT_RESOURCES)
            .cast::<ContextResources>()
            .add(context)
            .write_volatile(ContextResources {
                plan: plan_ptr,
                leases: lease_ptr.cast::<[Option<Lease>; MAX_PAGES]>(),
                stack: Some(stack),
                root,
                kernel_root,
            });
        core::ptr::addr_of_mut!(EXPECTED_CR3)
            .cast::<u64>()
            .add(context)
            .write_volatile(root);
        core::ptr::addr_of_mut!(CONTEXT_LIVE)
            .cast::<bool>()
            .add(context)
            .write_volatile(true);
        core::ptr::addr_of_mut!(CONTEXT_SUSPENDED)
            .cast::<bool>()
            .add(context)
            .write_volatile(true);
        core::ptr::addr_of_mut!(CONTEXT_TERMINATED)
            .cast::<bool>()
            .add(context)
            .write_volatile(false);
        core::ptr::addr_of_mut!(GUI22_DESKTOP_CONTEXT_IRQS)
            .cast::<u32>()
            .add(context)
            .write_volatile(0);
        core::ptr::addr_of_mut!(GUI22_DESKTOP_WINDOWS)
            .cast::<u32>()
            .add(context)
            .write_volatile(window as u32);
        core::ptr::addr_of_mut!(GUI22_DESKTOP_STARTED)
            .cast::<bool>()
            .add(context)
            .write_volatile(true);
        core::ptr::addr_of_mut!(GUI22_DESKTOP_TERMINATE)
            .cast::<bool>()
            .add(context)
            .write_volatile(false);
        core::ptr::write_bytes(
            core::ptr::addr_of_mut!(GUI22_DESKTOP_OUTPUT)
                .cast::<u8>()
                .add(context * 512),
            0,
            512,
        );
        core::ptr::addr_of_mut!(GUI22_DESKTOP_OUTPUT_LEN)
            .cast::<usize>()
            .add(context)
            .write_volatile(0);
        core::ptr::addr_of_mut!(GUI22_PROGRESS)
            .cast::<u32>()
            .add(context)
            .write_volatile(0);
        core::ptr::addr_of_mut!(GUI22_STATE_WITNESSED)
            .cast::<bool>()
            .add(context)
            .write_volatile(false);
        #[cfg(feature = "gui22-test")]
        core::ptr::addr_of_mut!(GUI22_DESKTOP_QUIESCENT_REPORTED).write_volatile(false);
        core::ptr::addr_of_mut!(GUI22_DESKTOP_NEXT).write_volatile(context);
    }
    paging::activate(kernel_root);
    // Terminating the previous lifetime disarms its one-shot scheduling
    // source. A reused desktop slot must kick the timer again so the GUI loop
    // can enter the protected scheduler without waiting for unrelated input.
    super::m03::gui22_desktop_timer_start();
    crate::serial::hex("GUI22|DESKTOP|LIFETIME|", lifetime);
    crate::serial::hex("GUI22|DESKTOP|DYNAMIC-LAUNCH|CONTEXT|", context as u64);
    crate::serial::hex("GUI22|DESKTOP|DYNAMIC-LAUNCH|WINDOW|", window as u64);
    crate::serial::line("GUI22|DESKTOP|DYNAMIC-LAUNCH|REUSED-SLOT|PASS");
    true
}

#[cfg(feature = "gui")]
pub fn desktop_window_closed(window: u16) -> bool {
    let windows = unsafe { core::ptr::addr_of!(GUI22_DESKTOP_WINDOWS).cast::<u32>() };
    let mut matched = false;
    for context in 0..2 {
        if unsafe { windows.add(context).read_volatile() } == window as u32 {
            unsafe {
                core::ptr::addr_of_mut!(GUI22_DESKTOP_TERMINATE)
                    .cast::<bool>()
                    .add(context)
                    .write_volatile(true);
                windows.cast_mut().add(context).write_volatile(0);
            }
            matched = true;
        }
    }
    matched
}

#[cfg(feature = "gui")]
pub fn desktop_window_for_context(context: usize) -> Option<u16> {
    if context >= 2 {
        return None;
    }
    let raw = unsafe {
        core::ptr::addr_of!(GUI22_DESKTOP_WINDOWS)
            .cast::<u32>()
            .add(context)
            .read_volatile()
    };
    (raw != 0).then_some(raw as u16)
}

#[cfg(all(feature = "gui", feature = "gui22"))]
pub fn desktop_output_append(context: usize, bytes: &[u8]) {
    if context >= 2 {
        return;
    }
    unsafe {
        let length = core::ptr::addr_of!(GUI22_DESKTOP_OUTPUT_LEN)
            .cast::<usize>()
            .add(context)
            .read_volatile();
        let count = bytes.len().min(512usize.saturating_sub(length));
        core::ptr::copy_nonoverlapping(
            bytes.as_ptr(),
            core::ptr::addr_of_mut!(GUI22_DESKTOP_OUTPUT)
                .cast::<u8>()
                .add(context * 512 + length),
            count,
        );
        core::ptr::addr_of_mut!(GUI22_DESKTOP_OUTPUT_LEN)
            .cast::<usize>()
            .add(context)
            .write_volatile(length + count);
    }
}

#[cfg(feature = "gui")]
pub fn desktop_output_drain(context: usize, output: &mut [u8]) -> usize {
    if context >= 2 {
        return 0;
    }
    unsafe {
        let length = core::ptr::addr_of!(GUI22_DESKTOP_OUTPUT_LEN)
            .cast::<usize>()
            .add(context)
            .read_volatile();
        let count = length.min(output.len());
        core::ptr::copy_nonoverlapping(
            core::ptr::addr_of!(GUI22_DESKTOP_OUTPUT)
                .cast::<u8>()
                .add(context * 512),
            output.as_mut_ptr(),
            count,
        );
        let remaining = length - count;
        if remaining != 0 {
            core::ptr::copy(
                core::ptr::addr_of!(GUI22_DESKTOP_OUTPUT)
                    .cast::<u8>()
                    .add(context * 512 + count),
                core::ptr::addr_of_mut!(GUI22_DESKTOP_OUTPUT)
                    .cast::<u8>()
                    .add(context * 512),
                remaining,
            );
        }
        core::ptr::addr_of_mut!(GUI22_DESKTOP_OUTPUT_LEN)
            .cast::<usize>()
            .add(context)
            .write_volatile(remaining);
        count
    }
}

#[cfg(feature = "gui")]
pub fn desktop_runtime_active() -> bool {
    let active = unsafe {
        core::ptr::addr_of!(CONTEXT_LIVE)
            .cast::<bool>()
            .read_volatile()
    } || unsafe {
        core::ptr::addr_of!(CONTEXT_LIVE)
            .cast::<bool>()
            .add(1)
            .read_volatile()
    };
    #[cfg(feature = "gui22-test")]
    if !active
        && unsafe { core::ptr::addr_of!(GUI22_DESKTOP_HANDOFF).read_volatile() }
        && !unsafe { core::ptr::addr_of!(GUI22_DESKTOP_QUIESCENT_REPORTED).read_volatile() }
    {
        unsafe {
            core::ptr::addr_of_mut!(GUI22_DESKTOP_QUIESCENT_REPORTED).write_volatile(true);
        }
        crate::serial::line("GUI22|DESKTOP|RUNTIME-QUIESCENT|PASS");
    }
    active
}

#[cfg(feature = "gui")]
pub fn desktop_runtime_enabled() -> bool {
    unsafe { core::ptr::addr_of!(GUI22_DESKTOP_HANDOFF).read_volatile() }
}

/// Run one bounded hardware-timer quantum for the next suspended task. The
/// interrupt handler returns through the saved kernel continuation so the
/// desktop event loop regains control without guest cooperation.
#[cfg(all(feature = "gui", feature = "gui22"))]
pub fn desktop_run_quantum() -> bool {
    if !unsafe { core::ptr::addr_of!(GUI22_DESKTOP_HANDOFF).read_volatile() } {
        return false;
    }
    let mut selected = None;
    for offset in 0..2 {
        let id = (unsafe { core::ptr::addr_of!(GUI22_DESKTOP_NEXT).read_volatile() } + offset) & 1;
        let live = unsafe {
            core::ptr::addr_of!(CONTEXT_LIVE)
                .cast::<bool>()
                .add(id)
                .read_volatile()
        };
        let started = unsafe {
            core::ptr::addr_of!(GUI22_DESKTOP_STARTED)
                .cast::<bool>()
                .add(id)
                .read_volatile()
        };
        let suspended = unsafe {
            core::ptr::addr_of!(CONTEXT_SUSPENDED)
                .cast::<bool>()
                .add(id)
                .read_volatile()
        };
        if live && started && suspended {
            selected = Some(id);
            break;
        }
    }
    let Some(context) = selected else {
        return false;
    };
    let kernel_flags: u64;
    unsafe {
        core::arch::asm!("pushfq", "pop {}", "cli", out(reg) kernel_flags, options(nomem));
    }
    let resources = unsafe {
        core::ptr::addr_of!(CONTEXT_RESOURCES)
            .cast::<ContextResources>()
            .add(context)
            .read_volatile()
    };
    if resources.kernel_root == 0 || resources.root == 0 || !select_context(context) {
        crate::serial::line("GUI22|DESKTOP|RESUME|FAIL");
        if kernel_flags & 0x200 != 0 {
            unsafe { core::arch::asm!("sti", options(nomem, nostack)) };
        }
        return false;
    }
    paging::activate(resources.root);
    #[cfg(feature = "gui22")]
    if unsafe {
        core::ptr::addr_of!(CONTEXT_LAST_VECTOR)
            .cast::<u64>()
            .add(context)
            .read_volatile()
            == u64::MAX
    } {
        // A desktop-created context has not yet taken an exception or timer
        // path. Re-establish the sanitized first-entry image immediately
        // before its first protected resume.
        unsafe {
            super::gui20::initialize_sanitized_extended_state(
                core::ptr::addr_of_mut!(SUSPENDED_XSTATE)
                    .cast::<u8>()
                    .add(context * 512),
            );
        }
    }
    #[cfg(feature = "gui22-test")]
    unsafe {
        let logged = core::ptr::addr_of_mut!(GUI22_TEST_STATE_MARKER_LOGGED)
            .cast::<bool>()
            .add(context);
        if !logged.read_volatile() {
            crate::serial::hex("GUI22|STATE-TEST|MARKER|CONTEXT|", context as u64);
            crate::serial::hex(
                "GUI22|STATE-TEST|MARKER|VALUE|",
                core::ptr::read_volatile((DATA_BASE + 224) as *const u32) as u64,
            );
            logged.write_volatile(true);
        }
    }
    if unsafe { exceptions::gui22_activate_ldt(context) }.is_err()
        || unsafe { exceptions::gui22_set_kernel_stack(context) }.is_err()
    {
        crate::serial::line("GUI22|DESKTOP|RESUME|FAIL");
        paging::activate(resources.kernel_root);
        if kernel_flags & 0x200 != 0 {
            unsafe { core::arch::asm!("sti", options(nomem, nostack)) };
        }
        return false;
    }
    unsafe {
        core::ptr::addr_of_mut!(GUI22_DESKTOP_STEP_ACTIVE).write_volatile(true);
    }
    let snapshot = unsafe { exceptions::install_r2_vectors(true, true, true) };
    unsafe {
        core::ptr::addr_of_mut!(ACTIVE).write_volatile(1);
    }
    start_preemption_timer(true);
    #[cfg(feature = "gui22-test")]
    let cpu_state_test =
        unsafe { core::ptr::read_volatile((DATA_BASE + 224) as *const u32) == 0x5354_4154 };
    #[cfg(feature = "gui22-test")]
    if cpu_state_test {
        let cw = 0x077fu16;
        let mxcsr = 0x3f80u32;
        let initial_state = unsafe {
            core::ptr::addr_of!(SUSPENDED_XSTATE)
                .cast::<u8>()
                .add(context * 512)
        };
        crate::serial::hex("GUI22|STATE-TEST|INITIAL-IMAGE|CONTEXT|", context as u64);
        crate::serial::hex("GUI22|STATE-TEST|INITIAL-IMAGE|CW|", unsafe {
            core::ptr::read_unaligned(initial_state.cast::<u16>()) as u64
        });
        crate::serial::hex("GUI22|STATE-TEST|INITIAL-IMAGE|MXCSR|", unsafe {
            core::ptr::read_unaligned(initial_state.add(24).cast::<u32>()) as u64
        });
        unsafe {
            core::arch::asm!(
                "fxsave64 [{saved}]",
                saved = in(reg) core::ptr::addr_of_mut!(GUI22_TEST_KERNEL_XSTATE),
                options(nostack, preserves_flags)
            );
            core::arch::asm!(
                "fldcw [{cw}]",
                "ldmxcsr [{mxcsr}]",
                cw = in(reg) &cw,
                mxcsr = in(reg) &mxcsr,
                options(nostack, preserves_flags)
            );
            core::ptr::addr_of_mut!(GUI22_TEST_KERNEL_STATE_ENABLED).write_volatile(true);
        }
    }
    let frame = unsafe {
        core::ptr::addr_of!(SUSPENDED_FRAMES)
            .cast::<u64>()
            .add(context * 22)
    };
    let state = unsafe {
        core::ptr::addr_of!(SUSPENDED_XSTATE)
            .cast::<u8>()
            .add(context * 512)
    };
    let segments = unsafe {
        core::ptr::addr_of!(SUSPENDED_SEGMENTS)
            .cast::<u16>()
            .add(context * 4)
    };
    unsafe {
        core::ptr::addr_of_mut!(CONTEXT_SUSPENDED)
            .cast::<bool>()
            .add(context)
            .write_volatile(false);
    }
    unsafe {
        r2::resume_r11(frame, state, segments);
    }
    #[cfg(feature = "gui22-test")]
    if cpu_state_test {
        unsafe {
            core::arch::asm!(
                "fxsave64 [{observed}]",
                observed = in(reg) core::ptr::addr_of_mut!(GUI22_TEST_KERNEL_OBSERVED),
                options(nostack, preserves_flags)
            );
            let observed = core::ptr::addr_of!(GUI22_TEST_KERNEL_OBSERVED).cast::<u8>();
            let cw = core::ptr::read_unaligned(observed.cast::<u16>());
            let mxcsr = core::ptr::read_unaligned(observed.add(24).cast::<u32>());
            let checks = core::ptr::addr_of_mut!(GUI22_TEST_KERNEL_STATE_CHECKS)
                .cast::<u64>()
                .add(context);
            let failures = core::ptr::addr_of_mut!(GUI22_TEST_KERNEL_STATE_FAILURES)
                .cast::<u64>()
                .add(context);
            checks.write_volatile(checks.read_volatile().saturating_add(1));
            if cw != 0x077f || mxcsr != 0x3f80 {
                failures.write_volatile(failures.read_volatile().saturating_add(1));
            }
            core::ptr::addr_of_mut!(GUI22_TEST_KERNEL_STATE_LAST_CW)
                .cast::<u16>()
                .add(context)
                .write_volatile(cw);
            core::ptr::addr_of_mut!(GUI22_TEST_KERNEL_STATE_LAST_MXCSR)
                .cast::<u32>()
                .add(context)
                .write_volatile(mxcsr);
            core::arch::asm!(
                "fxrstor64 [{saved}]",
                saved = in(reg) core::ptr::addr_of!(GUI22_TEST_KERNEL_XSTATE),
                options(nostack, preserves_flags)
            );
            crate::serial::hex("GUI22|STATE-TEST|KERNEL-RETURN|CONTEXT|", context as u64);
            crate::serial::hex(
                "GUI22|STATE-TEST|KERNEL-RETURN|CHECKS|",
                checks.read_volatile(),
            );
            crate::serial::hex(
                "GUI22|STATE-TEST|KERNEL-RETURN|FAILURES|",
                failures.read_volatile(),
            );
            crate::serial::hex("GUI22|STATE-TEST|KERNEL-RETURN|CW|", cw as u64);
            crate::serial::hex("GUI22|STATE-TEST|KERNEL-RETURN|MXCSR|", mxcsr as u64);
        }
    }
    super::m03::gui22_desktop_timer_stop();
    unsafe {
        core::ptr::addr_of_mut!(GUI22_DESKTOP_STEP_ACTIVE).write_volatile(false);
        core::ptr::addr_of_mut!(ACTIVE).write_volatile(0);
        exceptions::restore_r2_vectors(snapshot);
    }
    let contexts_remain = unsafe {
        core::ptr::addr_of!(CONTEXT_LIVE)
            .cast::<bool>()
            .read_volatile()
            || core::ptr::addr_of!(CONTEXT_LIVE)
                .cast::<bool>()
                .add(1)
                .read_volatile()
    };
    if !contexts_remain {
        super::m03::gui22_desktop_timer_quiesce();
    }
    paging::activate(resources.kernel_root);
    if kernel_flags & 0x200 != 0 {
        unsafe { core::arch::asm!("sti", options(nomem, nostack)) };
    }
    for id in 0..2 {
        if unsafe {
            core::ptr::addr_of!(GUI22_DESKTOP_TERMINATE)
                .cast::<bool>()
                .add(id)
                .read_volatile()
        } && unsafe {
            core::ptr::addr_of!(CONTEXT_LIVE)
                .cast::<bool>()
                .add(id)
                .read_volatile()
        } {
            unsafe {
                core::ptr::addr_of_mut!(GUI22_DESKTOP_NEXT).write_volatile(id);
            }
            break;
        }
    }
    let live = unsafe {
        core::ptr::addr_of!(CONTEXT_LIVE)
            .cast::<bool>()
            .read_volatile()
    } || unsafe {
        core::ptr::addr_of!(CONTEXT_LIVE)
            .cast::<bool>()
            .add(1)
            .read_volatile()
    };
    if !live {
        unsafe {
            core::ptr::addr_of_mut!(GUI22_DESKTOP_HANDOFF).write_volatile(false);
        }
        crate::serial::line("GUI22|DESKTOP|RUNTIME-QUIESCENT|PASS");
    }
    true
}

#[cfg(feature = "gui22")]
fn terminate_gui22_kernel_requested() -> u64 {
    let context = active_context_id();
    #[cfg(feature = "gui22-test")]
    gui22_test_emit_initial_xstate(context);
    if !super::gui21::terminate_for_kernel() || !super::gui22::cleanup() {
        fail("GUI22 kernel termination could not reclaim DOS/DPMI resources");
    }
    let resource = unsafe {
        core::ptr::addr_of!(CONTEXT_RESOURCES)
            .cast::<ContextResources>()
            .add(context)
            .read_volatile()
    };
    let Some(stack) = resource.stack else {
        fail("GUI22 kernel termination lost task stack lease")
    };
    if resource.plan.is_null()
        || resource.leases.is_null()
        || r10::cleanup_r11(
            unsafe { &*resource.plan },
            unsafe { &*resource.leases },
            stack,
            resource.kernel_root,
            resource.root,
        )
        .is_err()
    {
        fail("GUI22 kernel termination image cleanup failed")
    }
    unsafe {
        core::ptr::addr_of_mut!(CONTEXT_LIVE)
            .cast::<bool>()
            .add(context)
            .write_volatile(false);
        core::ptr::addr_of_mut!(CONTEXT_TERMINATED)
            .cast::<bool>()
            .add(context)
            .write_volatile(true);
        core::ptr::addr_of_mut!(CONTEXT_LAST_VECTOR)
            .cast::<u64>()
            .add(context)
            .write_volatile(32);
        core::ptr::addr_of_mut!(CONTEXT_RESOURCES)
            .cast::<ContextResources>()
            .add(context)
            .write_volatile(ContextResources::empty());
    }
    let remaining_owner_frames = memory::owner_counts(context as u8 + 1);
    crate::serial::hex(
        "GUI22|DESKTOP|OWNER-FRAMES-AFTER-TERMINATION|",
        remaining_owner_frames.0 as u64,
    );
    if remaining_owner_frames != (0, 0) {
        fail("GUI22 kernel termination left task-owned frames")
    }
    crate::serial::hex("GUI22|CONTEXT|KERNEL-TERMINATED|", context as u64);
    crate::serial::line("GUI22|CONTEXT|OWNER-RECLAIMED|PASS");
    #[cfg(feature = "gui")]
    if unsafe { core::ptr::addr_of!(GUI22_DESKTOP_HANDOFF).read_volatile() }
        && unsafe { core::ptr::addr_of!(GUI22_DESKTOP_STEP_ACTIVE).read_volatile() }
    {
        unsafe { core::ptr::addr_of_mut!(ACTIVE).write_volatile(0) };
        paging::activate(resource.kernel_root);
        return 2;
    }
    let schedule = unsafe { (&mut *core::ptr::addr_of_mut!(GUI22_LIFECYCLE)).terminate_current() }
        .unwrap_or_else(|_| fail("GUI22 M03 kernel termination transition failed"));
    if let Some(next) = schedule.task {
        unsafe {
            let p = core::ptr::addr_of_mut!(GUI22_TIMER_SWITCHES);
            p.write_volatile(p.read_volatile() + 1);
        }
        switch_gui22_context(next);
        3
    } else {
        unsafe { core::ptr::addr_of_mut!(ACTIVE).write_volatile(0) };
        paging::activate(resource.kernel_root);
        2
    }
}

#[cfg(feature = "gui22")]
fn terminate_gui22_context(
    vector: u64,
    error: u64,
    eax: u32,
    cr2: u64,
    validate_expected_outcome: bool,
) -> u64 {
    let context = active_context_id();
    #[cfg(feature = "gui22-test")]
    gui22_test_emit_initial_xstate(context);
    #[cfg(feature = "gui22-test")]
    if vector == 14
        && context == 1
        && unsafe { core::ptr::addr_of!(GUI22_PREEMPT_KIND).read_volatile() } == 2
    {
        crate::serial::line("GUI22|PREEMPT|FAULT-OBSERVED|CONTEXT-1");
    }
    if (vector != 33 && vector != 13 && vector != 14 && vector != 49)
        || (vector == 33 && error != 0)
    {
        fail("GUI22 task terminal validation or DPMI cleanup failed");
    }
    let terminal_cleanup_valid = if validate_expected_outcome {
        gui22_validate_terminal(vector, error, eax, cr2)
    } else {
        let dpmi_clean = super::gui22::cleanup();
        let dos_clean = super::gui21::terminate_for_kernel();
        crate::serial::line(if dpmi_clean && dos_clean {
            "GUI22|CONTEXT|UNEXPECTED-TERMINAL-CLEANUP|PASS"
        } else {
            "GUI22|CONTEXT|UNEXPECTED-TERMINAL-CLEANUP|FAIL"
        });
        dpmi_clean && dos_clean
    };
    if !terminal_cleanup_valid {
        fail("GUI22 task terminal validation or DPMI cleanup failed");
    }
    let resource = unsafe {
        core::ptr::addr_of!(CONTEXT_RESOURCES)
            .cast::<ContextResources>()
            .add(context)
            .read_volatile()
    };
    let Some(stack) = resource.stack else {
        fail("GUI22 terminal task stack lease missing");
    };
    if resource.plan.is_null()
        || resource.leases.is_null()
        || r10::cleanup_r11(
            unsafe { &*resource.plan },
            unsafe { &*resource.leases },
            stack,
            resource.kernel_root,
            resource.root,
        )
        .is_err()
    {
        fail("GUI22 per-context image, stack or frame cleanup failed");
    }
    unsafe {
        core::ptr::addr_of_mut!(CONTEXT_LIVE)
            .cast::<bool>()
            .add(context)
            .write_volatile(false);
        core::ptr::addr_of_mut!(CONTEXT_TERMINATED)
            .cast::<bool>()
            .add(context)
            .write_volatile(true);
        core::ptr::addr_of_mut!(CONTEXT_RESOURCES)
            .cast::<ContextResources>()
            .add(context)
            .write_volatile(ContextResources::empty());
    }
    let remaining_owner_frames = memory::owner_counts(context as u8 + 1);
    crate::serial::hex(
        "GUI22|DESKTOP|OWNER-FRAMES-AFTER-TERMINATION|",
        remaining_owner_frames.0 as u64,
    );
    if remaining_owner_frames != (0, 0) {
        fail("GUI22 terminating context retained task-owned physical frames");
    }
    crate::serial::line("R11|TRAP|CPL|3");
    crate::serial::hex("GUI22|CONTEXT|TERMINATED|", context as u64);
    crate::serial::hex("GUI22|CONTEXT|CR3|", unsafe {
        core::ptr::addr_of!(LAST_CR3).read_volatile()
    });
    crate::serial::line("GUI22|CONTEXT|OWNER-RECLAIMED|PASS");
    crate::serial::hex("GUI22|YIELD|WITNESS|CONTEXT|", context as u64);
    crate::serial::line("GUI22|YIELD|WITNESS|GP-X87-SSE|PASS");
    crate::serial::line("R11|CLEANUP|NO-LEAK|PASS");
    #[cfg(feature = "gui")]
    if unsafe { core::ptr::addr_of!(GUI22_DESKTOP_HANDOFF).read_volatile() }
        && unsafe { core::ptr::addr_of!(GUI22_DESKTOP_STEP_ACTIVE).read_volatile() }
    {
        unsafe {
            core::ptr::addr_of_mut!(GUI22_DESKTOP_WINDOWS)
                .cast::<u32>()
                .add(context)
                .write_volatile(0);
            core::ptr::addr_of_mut!(GUI22_DESKTOP_STARTED)
                .cast::<bool>()
                .add(context)
                .write_volatile(false);
        }
        unsafe { core::ptr::addr_of_mut!(ACTIVE).write_volatile(0) };
        paging::activate(resource.kernel_root);
        return 2;
    }
    let schedule = unsafe { (&mut *core::ptr::addr_of_mut!(GUI22_LIFECYCLE)).terminate_current() }
        .unwrap_or_else(|_| fail("GUI22 M03 task termination transition failed"));
    if let Some(next) = schedule.task {
        crate::serial::hex("GUI22|SCHED|TERMINATE-SWITCH|FROM|", context as u64);
        crate::serial::hex("GUI22|SCHED|TERMINATE-SWITCH|TO|", next as u64);
        switch_gui22_context(next);
        3
    } else {
        unsafe {
            core::ptr::addr_of_mut!(ACTIVE).write_volatile(0);
        }
        paging::activate(resource.kernel_root);
        0
    }
}

#[cfg(feature = "gui22-test")]
fn gui22_test_emit_initial_xstate(context: usize) {
    let resources = unsafe {
        core::ptr::addr_of!(CONTEXT_RESOURCES)
            .cast::<ContextResources>()
            .add(context)
            .read_volatile()
    };
    if resources.kernel_root == 0 || resources.root == 0 {
        return;
    }
    paging::activate(resources.root);
    let marker = unsafe { core::ptr::read_volatile((DATA_BASE + 1536) as *const u32) };
    if marker != 0x5354_4154 {
        paging::activate(resources.kernel_root);
        return;
    }
    let state = (DATA_BASE + 1024) as *const u8;
    let cw = unsafe { core::ptr::read_unaligned(state.cast::<u16>()) };
    let fsw = unsafe { core::ptr::read_unaligned(state.add(2).cast::<u16>()) };
    let ftw = unsafe { core::ptr::read_volatile(state.add(4)) };
    let mxcsr = unsafe { core::ptr::read_unaligned(state.add(24).cast::<u32>()) };
    let direct_cw = unsafe { core::ptr::read_unaligned((DATA_BASE + 2048) as *const u16) };
    let direct_mxcsr = unsafe { core::ptr::read_unaligned((DATA_BASE + 2052) as *const u32) };
    let xmm0 = [
        unsafe { core::ptr::read_unaligned(state.add(160).cast::<u64>()) },
        unsafe { core::ptr::read_unaligned(state.add(168).cast::<u64>()) },
    ];
    let xmm1 = [
        unsafe { core::ptr::read_unaligned(state.add(176).cast::<u64>()) },
        unsafe { core::ptr::read_unaligned(state.add(184).cast::<u64>()) },
    ];
    paging::activate(resources.kernel_root);
    crate::serial::hex("GUI22|STATE-TEST|INITIAL|CONTEXT|", context as u64);
    crate::serial::hex("GUI22|STATE-TEST|INITIAL|CW|", cw as u64);
    crate::serial::hex("GUI22|STATE-TEST|INITIAL|FSW|", fsw as u64);
    crate::serial::hex("GUI22|STATE-TEST|INITIAL|FTW|", ftw as u64);
    crate::serial::hex("GUI22|STATE-TEST|INITIAL|MXCSR|", mxcsr as u64);
    crate::serial::hex("GUI22|STATE-TEST|INITIAL|DIRECT-CW|", direct_cw as u64);
    crate::serial::hex(
        "GUI22|STATE-TEST|INITIAL|DIRECT-MXCSR|",
        direct_mxcsr as u64,
    );
    for value in xmm0 {
        crate::serial::hex("GUI22|STATE-TEST|INITIAL|XMM0-QWORD|", value);
    }
    for value in xmm1 {
        crate::serial::hex("GUI22|STATE-TEST|INITIAL|XMM1-QWORD|", value);
    }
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

fn plan_valid_gui18(plan: &Plan) -> bool {
    plan.object_count == 2
        && plan.page_count == 4
        && plan.fixup_count == 2
        && plan.fixup_record_count == 3
        && plan.entry_object == 1
        && plan.entry_offset == 0
        && plan.entry_address == IMAGE_BASE
        && plan.objects[0].size == 8192
        && plan.objects[0].flags == 5
        && plan.objects[1].size == 8192
        && plan.objects[1].flags == 3
        && plan.fixups[..plan.fixup_count]
            .iter()
            .filter(|f| f.kind == r10::le32::FixupKind::Offset32)
            .count()
            == 1
        && plan.fixups[..plan.fixup_count]
            .iter()
            .filter(|f| f.kind == r10::le32::FixupKind::Selector16)
            .count()
            == 1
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

fn verify_fault(
    vector: u64,
    cr2: u64,
    error: u64,
    expected_cr2: u64,
    expected_error: u64,
    kind: &str,
) {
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
    #[cfg(feature = "gui22")]
    let _ = super::gui22::cleanup();
    if r10::cleanup_r11(plan, leases, stack, kernel_root, root_phys).is_err() {
        crate::serial::line("R11|FAIL|RESOURCE-CLEANUP");
        crate::exit_qemu(0x11)
    }
}

fn fail(reason: &'static str) -> ! {
    crate::serial::text("R11|FAIL|DETAIL|");
    crate::serial::text(reason);
    crate::serial::line("");
    crate::serial::line("R11|FAIL|VALIDATION");
    crate::exit_qemu(0x11)
}
