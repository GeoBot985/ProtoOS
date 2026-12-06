//! Bounded M-03 execution test on two pre-existing protected CPL3 contexts.

use core::arch::{asm, global_asm};

use crate::{
    arch::x86_64::{contexts, exceptions, memory, paging},
    frames::{FrameAllocator, Lease, PAGE_SIZE},
    m03_state::{BlockResult, Lifecycle, Schedule, State},
};

pub const EXIT_MAGIC: u64 = 0x4d30_3345_5849_54;
pub const IDLE_MAGIC: u64 = 0x4d30_3349_444c_45;
const TIMER_HZ: u32 = 100;
const PIT_INPUT_HZ: u32 = 1_193_182;
const PIT_DIVISOR: u16 = (PIT_INPUT_HZ / TIMER_HZ) as u16;
const VECTOR_TIMER: u64 = 32;
const VECTOR_USER_TEST: u64 = 130;
const COMMAND_YIELD: u64 = 1;
const COMMAND_SIGNAL: u64 = 2;
const COMMAND_FINISH: u64 = 3;
const COMMAND_BLOCK: u64 = 4;
const COMMAND_START: u64 = 5;
const COMMAND_CPU_DONE: u64 = 6;
const COMMAND_FAIL: u64 = 0xff;
const COMMAND_FAULT: u64 = 0xfe;
const COMMAND_M04_PEER_DONE: u64 = 7;
const COMMAND_M04_REPORT: u64 = 1;
const COMMAND_M04_EXIT: u64 = 2;
const USER_RFLAGS: u64 = 0x202;
const USER_DATA_SELECTOR: u64 = 0x1b;
const USER_CODE_SELECTOR: u64 = 0x23;
const EXPECTED_X87: u64 = 0x4009_21fb_5444_2d18; // pi, exactly representable as the chosen f64 payload.
const MXCSR_A: u32 = 0x1f80;
const MXCSR_B: u32 = 0x3f80;
const STACK_GUARD_BYTES: usize = 64;
const STACK_GUARD: u8 = 0xa5;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Standard,
    Idle,
    Fault,
    Application,
}

impl Mode {
    fn id(self) -> u8 {
        match self {
            Self::Standard => 1,
            Self::Idle => 2,
            Self::Fault => 3,
            Self::Application => 4,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct TrapFrame {
    pub r15: u64,
    pub r14: u64,
    pub r13: u64,
    pub r12: u64,
    pub r11: u64,
    pub r10: u64,
    pub r9: u64,
    pub r8: u64,
    pub rdi: u64,
    pub rsi: u64,
    pub rbp: u64,
    pub rdx: u64,
    pub rcx: u64,
    pub rbx: u64,
    pub rax: u64,
    pub vector: u64,
    pub error: u64,
    pub rip: u64,
    pub cs: u64,
    pub rflags: u64,
    pub rsp: u64,
    pub ss: u64,
}

#[repr(C, align(16))]
struct Stack([u8; 16 * 1024]);

#[repr(C, align(16))]
#[derive(Clone, Copy)]
pub struct XState([u8; 512]);

const EMPTY_XSTATE: XState = XState([0; 512]);
static mut KERNEL_STACKS: [Stack; 2] = [const { Stack([0; 16 * 1024]) }; 2];
static mut IDLE_STACK: Stack = Stack([0; 16 * 1024]);
static mut XSTATES: [XState; 2] = [EMPTY_XSTATE; 2];
static mut KERNEL_XSTATE: XState = EMPTY_XSTATE;
static mut DEFAULT_XSTATE: XState = EMPTY_XSTATE;

#[unsafe(no_mangle)]
pub static mut M03_TRAP_XSTATE: XState = EMPTY_XSTATE;
#[unsafe(no_mangle)]
pub static mut M03_RETURN_XSTATE_PTR: u64 = 0;

struct Task {
    context: Option<contexts::Context>,
    frame: *mut TrapFrame,
    xstate: *mut XState,
    lease: Option<Lease>,
    cpu_preemptions: u64,
    fault_vector: u64,
    fault_cpl: u64,
    fault_address: u64,
    fault_error: u64,
    xstate_checked: bool,
    terminated_once: bool,
    started: bool,
    cpu_done: bool,
}

impl Task {
    const fn new() -> Self {
        Self {
            context: None,
            frame: core::ptr::null_mut(),
            xstate: core::ptr::null_mut(),
            lease: None,
            cpu_preemptions: 0,
            fault_vector: 0,
            fault_cpl: 0,
            fault_address: 0,
            fault_error: 0,
            xstate_checked: false,
            terminated_once: false,
            started: false,
            cpu_done: false,
        }
    }
}

static mut TASKS: [Task; 2] = [const { Task::new() }; 2];
static mut LIFECYCLE: Lifecycle = Lifecycle::new();
static mut ACTIVE_MODE: u8 = 0;
static mut KERNEL_ROOT: u64 = 0;
static mut INITIAL_COUNTS: (usize, usize, usize) = (0, 0, 0);
static mut LAST_RELEASED: Option<Lease> = None;
static mut IDLE_DEADLINE_PENDING: bool = false;
static mut IDLE_ENTRIES: u64 = 0;
static mut IDLE_EXITS: u64 = 0;
static mut TIMER_INTERRUPTS: u64 = 0;
static mut TIMER_EOIS: u64 = 0;
static mut TIMER_ARM_COUNT: u64 = 0;
static mut SPURIOUS_TIMER_COUNT: u64 = 0;
static mut LAST_TSC: u64 = 0;
static mut MIN_TSC_DELTA: u64 = u64::MAX;
static mut MAX_TSC_DELTA: u64 = 0;
static mut CURRENT_TIMER_ARMED: bool = false;
static mut ORIGINAL_PIC_MASKS: (u8, u8) = (0xff, 0xff);
static mut GUI22_DESKTOP_TIMER_CONFIG_LOGGED: bool = false;
static mut GUI22_DESKTOP_TIMER_STOP_LOGGED: bool = false;
static mut MODE_RESULT_FAULT: bool = false;
static mut BLOCKED_B_SERVICE_BASE: u64 = 0;
static mut APPLICATION_IMAGE: Option<crate::arch::x86_64::m04::LoadedImage> = None;
static mut APPLICATION_RESULT: Option<u64> = None;
static mut APPLICATION_EXIT: Option<u8> = None;
static mut APPLICATION_PEER_DONE: bool = false;
static mut APPLICATION_BASE_COUNTS: (usize, usize, usize) = (0, 0, 0);

unsafe extern "C" {
    static m03_user_a_start: u8;
    static m03_user_a_end: u8;
    static m03_user_b_start: u8;
    static m03_user_b_end: u8;
    static m03_user_a_idle_start: u8;
    static m03_user_a_idle_end: u8;
    static m03_user_b_idle_start: u8;
    static m03_user_b_idle_end: u8;
    static m03_user_a_fault_start: u8;
    static m03_user_a_fault_end: u8;
    static m03_user_b_fault_start: u8;
    static m03_user_b_fault_end: u8;
    static m04_peer_start: u8;
    static m04_peer_end: u8;
}

pub fn run(user_contexts: [contexts::Context; 2], kernel_root: u64, mode: Mode) {
    run_inner(user_contexts, kernel_root, mode);
}

pub fn run_application(
    user_contexts: [contexts::Context; 2],
    kernel_root: u64,
    image: crate::arch::x86_64::m04::LoadedImage,
    baseline_counts: (usize, usize, usize),
) {
    unsafe {
        core::ptr::addr_of_mut!(APPLICATION_IMAGE).write_volatile(Some(image));
        core::ptr::addr_of_mut!(APPLICATION_RESULT).write_volatile(None);
        core::ptr::addr_of_mut!(APPLICATION_EXIT).write_volatile(None);
        core::ptr::addr_of_mut!(APPLICATION_PEER_DONE).write_volatile(false);
        core::ptr::addr_of_mut!(APPLICATION_BASE_COUNTS).write_volatile(baseline_counts);
    }
    run_inner(user_contexts, kernel_root, Mode::Application);
}

fn run_inner(user_contexts: [contexts::Context; 2], kernel_root: u64, mode: Mode) {
    unsafe {
        asm!("cli", options(nomem, nostack));
    }
    crate::serial::line("M03|START");
    crate::serial::line(match mode {
        Mode::Standard => "M03|MODE|STANDARD",
        Mode::Idle => "M03|MODE|IDLE",
        Mode::Fault => "M03|MODE|FAULT",
        Mode::Application => "M04|MODE|APPLICATION",
    });
    unsafe {
        core::ptr::addr_of_mut!(ACTIVE_MODE).write_volatile(mode.id());
        core::ptr::addr_of_mut!(KERNEL_ROOT).write_volatile(kernel_root);
        core::ptr::addr_of_mut!(INITIAL_COUNTS).write_volatile(if mode == Mode::Application {
            core::ptr::addr_of!(APPLICATION_BASE_COUNTS).read_volatile()
        } else {
            memory::counts()
        });
        core::ptr::addr_of_mut!(LAST_RELEASED).write_volatile(None);
        core::ptr::addr_of_mut!(IDLE_DEADLINE_PENDING).write_volatile(false);
        core::ptr::addr_of_mut!(IDLE_ENTRIES).write_volatile(0);
        core::ptr::addr_of_mut!(IDLE_EXITS).write_volatile(0);
        core::ptr::addr_of_mut!(TIMER_INTERRUPTS).write_volatile(0);
        core::ptr::addr_of_mut!(TIMER_EOIS).write_volatile(0);
        core::ptr::addr_of_mut!(TIMER_ARM_COUNT).write_volatile(0);
        core::ptr::addr_of_mut!(SPURIOUS_TIMER_COUNT).write_volatile(0);
        core::ptr::addr_of_mut!(LAST_TSC).write_volatile(0);
        core::ptr::addr_of_mut!(MIN_TSC_DELTA).write_volatile(u64::MAX);
        core::ptr::addr_of_mut!(MAX_TSC_DELTA).write_volatile(0);
        core::ptr::addr_of_mut!(CURRENT_TIMER_ARMED).write_volatile(false);
        core::ptr::addr_of_mut!(MODE_RESULT_FAULT).write_volatile(false);
        core::ptr::addr_of_mut!(BLOCKED_B_SERVICE_BASE).write_volatile(0);
        core::ptr::addr_of_mut!(LIFECYCLE).write_volatile(Lifecycle::new());
        core::ptr::addr_of_mut!(TASKS).write_volatile([Task::new(), Task::new()]);
    }

    configure_fp_state();
    let cpuid = unsafe { core::arch::x86_64::__cpuid(1) };
    if (cpuid.edx & (1 << 24) == 0) || (cpuid.edx & (1 << 25) == 0) {
        fail("cpu-fxsave-sse-unsupported");
    }
    crate::serial::hex(
        "M03|CPU|CPUID_FXSR_SSE|",
        (cpuid.edx & ((1 << 24) | (1 << 25))) as u64,
    );
    initialize_xstates();
    initialize_stack_guards();
    unsafe {
        core::arch::asm!("fxsave64 [{}]", in(reg) core::ptr::addr_of_mut!(KERNEL_XSTATE), options(nostack, preserves_flags));
    }

    unsafe {
        exceptions::install_m03_vectors();
    }
    initialize_pic();
    let mut lifecycle = unsafe { &mut *core::ptr::addr_of_mut!(LIFECYCLE) };
    if lifecycle.initialize().is_err() {
        fail("lifecycle-initialize");
    }
    let first = lifecycle
        .dispatch()
        .unwrap_or_else(|_| fail("initial-dispatch"));
    if first.task != Some(0) {
        fail("initial-task-order");
    }

    for id in 0..2 {
        let mut context = user_contexts[id];
        let application_task = mode == Mode::Application && id == 0;
        if application_task {
            let image = unsafe { core::ptr::addr_of!(APPLICATION_IMAGE).read_volatile() }
                .unwrap_or_else(|| fail("application-image-missing"));
            context.entry = image.entry;
            context.stack_top = image.stack_top;
        }
        let mut lease = None;
        if !application_task {
            let (acquired, _, _) =
                memory::acquire(context.id).unwrap_or_else(|_| fail("m03-frame-acquire"));
            if contexts::map_scratch(context, acquired, contexts::ScratchProtection::ReadWriteNx)
                .is_err()
                || memory::mark_mapped(acquired, true).is_err()
            {
                fail("m03-scratch-map");
            }
            unsafe {
                initialize_user_data(acquired, id);
            }
            lease = Some(acquired);
        }
        let code = user_program(mode, id);
        let mut application_image = None;
        unsafe {
            if application_task {
                application_image = core::ptr::addr_of!(APPLICATION_IMAGE).read_volatile();
            }
            if !application_task {
                core::ptr::write_bytes(context.code_pointer, 0x90, 4096);
                core::ptr::copy_nonoverlapping(code.0, context.code_pointer, code.1);
            }
            let task = task_mut(id);
            task.context = Some(context);
            task.lease = lease;
            task.xstate = core::ptr::addr_of_mut!(XSTATES).cast::<XState>().add(id);
        }
        if application_task && crate::arch::x86_64::m04::inject_at("entry-frame") {
            *task_mut(id) = Task::new();
            crate::arch::x86_64::m04::rollback_for_lifecycle_injection(
                context,
                user_contexts[0],
                kernel_root,
                &mut application_image.unwrap_or_else(|| fail("application-image-missing")),
                unsafe { core::ptr::addr_of!(APPLICATION_BASE_COUNTS).read_volatile() },
                "entry-frame",
            );
        }
        let frame = unsafe { make_initial_frame(id, context, mode) };
        if application_task {
            if !valid_application_initial_frame(frame, context) {
                *task_mut(id) = Task::new();
                crate::arch::x86_64::m04::rollback_for_lifecycle_injection(
                    context,
                    user_contexts[0],
                    kernel_root,
                    &mut application_image.unwrap_or_else(|| fail("application-image-missing")),
                    unsafe { core::ptr::addr_of!(APPLICATION_BASE_COUNTS).read_volatile() },
                    "entry-frame-validation",
                );
            }
            crate::serial::line("M04|TASK|A|FRAME_VALIDATED|PASS");
        }
        task_mut(id).frame = frame;
        if application_task && crate::arch::x86_64::m04::inject_at("task-registration") {
            *task_mut(id) = Task::new();
            crate::arch::x86_64::m04::rollback_for_lifecycle_injection(
                context,
                user_contexts[0],
                kernel_root,
                &mut application_image.unwrap_or_else(|| fail("application-image-missing")),
                unsafe { core::ptr::addr_of!(APPLICATION_BASE_COUNTS).read_volatile() },
                "task-registration",
            );
        }
        crate::serial::hex(
            if mode == Mode::Application && id == 0 {
                "M04|TASK|A|CR3|"
            } else if id == 0 {
                "M03|TASK|A|CR3|"
            } else {
                "M03|TASK|B|CR3|"
            },
            context.root_physical,
        );
        crate::serial::hex(
            if mode == Mode::Application && id == 0 {
                "M04|TASK|A|KERNEL_STACK|"
            } else if id == 0 {
                "M03|TASK|A|KERNEL_STACK|"
            } else {
                "M03|TASK|B|KERNEL_STACK|"
            },
            stack_top(id),
        );
        if let Some(lease) = lease {
            crate::serial::hex(
                if id == 0 {
                    "M03|TASK|A|FRAME|"
                } else {
                    "M03|TASK|B|FRAME|"
                },
                FrameAllocator::frame_physical(lease),
            );
        }
    }

    arm_timer();
    let initial = unsafe { task_ref(0).frame };
    let initial_xstate = unsafe { task_ref(0).xstate.cast::<u8>() };
    unsafe {
        core::ptr::addr_of_mut!(exceptions::M03_ACTIVE).write_volatile(1);
        exceptions::set_task_rsp0(stack_top(0));
        paging::activate(user_contexts[0].root_physical);
        exceptions::enter_m03(initial, initial_xstate, idle_stack_top());
        paging::activate(kernel_root);
        exceptions::set_task_rsp0(exceptions::kernel_stack_top());
        core::arch::asm!("fxrstor64 [{}]", in(reg) core::ptr::addr_of!(KERNEL_XSTATE), options(nostack, preserves_flags));
        core::ptr::addr_of_mut!(exceptions::M03_ACTIVE).write_volatile(0);
    }
    disarm_timer();
    restore_pic_masks();

    verify_terminal_result(mode);
    verify_stack_guards();
    verify_released_frame_zero();
    let final_counts = memory::counts();
    let initial_counts = unsafe { core::ptr::addr_of!(INITIAL_COUNTS).read_volatile() };
    if final_counts != initial_counts {
        fail("m03-final-memory-accounting");
    }
    emit_metrics(mode);
    crate::serial::line("M03|BOOT|PASS");
}

/// Called only by the common interrupt stub for the M-03 timer, private trap,
/// or a CPL3 exception while an M-03 task is active.
#[unsafe(no_mangle)]
extern "C" fn m03_exception_dispatch(frame: *mut TrapFrame, vector: u64) -> u64 {
    if frame.is_null() {
        fail("null-interrupt-frame");
    }
    let saved = unsafe { &mut *frame };
    let cpl = saved.cs & 3;
    if vector == VECTOR_TIMER {
        acknowledge_timer();
        timer_observed();
        if cpl == 3 {
            let current = current_task().unwrap_or_else(|| fail("timer-without-current-task"));
            save_interrupted_task(current, frame);
            let schedule = unsafe { &mut *core::ptr::addr_of_mut!(LIFECYCLE) }
                .timer_tick()
                .unwrap_or_else(|_| fail("timer-lifecycle-transition"));
            if schedule.switched {
                let task = task_mut(current);
                task.cpu_preemptions = task.cpu_preemptions.saturating_add(1);
                let next = schedule
                    .task
                    .unwrap_or_else(|| fail("timer-dispatch-missing-task"));
                crate::serial::line(match (current, next, mode()) {
                    (0, 1, Mode::Application) => "M04|SCHEDULE|PREEMPT|A_TO_B",
                    (1, 0, Mode::Application) => "M04|SCHEDULE|PREEMPT|B_TO_A",
                    (0, 1, _) => "M03|PREEMPT|A_TO_B",
                    (1, 0, _) => "M03|PREEMPT|B_TO_A",
                    _ => fail("invalid-preemption-pair"),
                });
            }
            let next = select_after(schedule, mode());
            update_timer_for_runnable();
            return prepare_return(next.unwrap_or_else(|| fail("timer-no-runnable-task")));
        }
        if cpl == 0
            && unsafe { core::ptr::addr_of!(IDLE_ENTRIES).read_volatile() }
                > unsafe { core::ptr::addr_of!(IDLE_EXITS).read_volatile() }
        {
            idle_timer_wakeup();
            let schedule = unsafe { &mut *core::ptr::addr_of_mut!(LIFECYCLE) }
                .dispatch()
                .unwrap_or_else(|_| fail("idle-wakeup-dispatch"));
            let next = schedule
                .task
                .unwrap_or_else(|| fail("idle-wakeup-no-ready-task"));
            return prepare_return(next);
        }
        fail("timer-outside-user-or-idle");
    }
    if cpl != 3 {
        fail("m03-privileged-test-trap");
    }
    let current = current_task().unwrap_or_else(|| fail("test-trap-without-current-task"));
    save_interrupted_task(current, frame);
    if vector < 32 {
        return contain_user_fault(current, frame);
    }
    if vector == 131 {
        return application_trap(current, saved, frame);
    }
    if vector != VECTOR_USER_TEST {
        fail("unexpected-m03-vector");
    }

    let command = saved.rax;
    match command {
        COMMAND_START => {
            let task = task_mut(current);
            if task.started {
                fail("task-started-twice");
            }
            task.started = true;
            crate::serial::line(if mode() == Mode::Application && current == 0 {
                "M04|TASK|A|START|CPL3"
            } else if mode() == Mode::Application {
                "M04|TASK|B|START|CPL3"
            } else if current == 0 {
                "M03|TASK|A|START"
            } else {
                "M03|TASK|B|START"
            });
            saved.rax = 0;
            prepare_return(current)
        }
        COMMAND_M04_PEER_DONE => {
            if mode() != Mode::Application || current != 1 || !task_ref(1).started {
                fail("invalid-application-peer-completion");
            }
            unsafe {
                core::ptr::addr_of_mut!(APPLICATION_PEER_DONE).write_volatile(true);
            }
            crate::serial::line("M04|PEER|B|CONTINUED|PASS");
            terminate_task(current);
            let schedule = unsafe { &mut *core::ptr::addr_of_mut!(LIFECYCLE) }
                .terminate_current()
                .unwrap_or_else(|_| fail("application-peer-termination"));
            match select_after(schedule, mode()) {
                Some(next) => {
                    update_timer_for_runnable();
                    prepare_return(next)
                }
                None => idle_or_exit(mode()),
            }
        }
        COMMAND_CPU_DONE => {
            let task = task_mut(current);
            if mode() != Mode::Standard || !task.started || task.cpu_done {
                fail("invalid-noncooperative-completion");
            }
            validate_saved_gpr(current, frame);
            let expected_bx = if current == 0 {
                0xa03a_a03a_a03a_a03a
            } else {
                0xb03b_b03b_b03b_b03b
            };
            if saved.rax != COMMAND_CPU_DONE || saved.rcx != 0 || saved.rbx != expected_bx {
                fail("noncooperative-register-sentinel-mismatch");
            }
            task.cpu_done = true;
            crate::serial::line(if current == 0 {
                "M03|CPU|A|NONCOOP_DONE"
            } else {
                "M03|CPU|B|NONCOOP_DONE"
            });
            saved.rax = 0;
            prepare_return(current)
        }
        COMMAND_YIELD => {
            saved.rax = 0;
            let schedule = unsafe { &mut *core::ptr::addr_of_mut!(LIFECYCLE) }
                .yield_current()
                .unwrap_or_else(|_| fail("yield-transition"));
            let next = select_after(schedule, mode()).unwrap_or_else(|| fail("yield-no-task"));
            crate::serial::line(if current == 0 {
                "M03|YIELD|A"
            } else {
                "M03|YIELD|B"
            });
            update_timer_for_runnable();
            prepare_return(next)
        }
        COMMAND_SIGNAL => {
            let (generation, woken) = unsafe { &mut *core::ptr::addr_of_mut!(LIFECYCLE) }
                .signal()
                .unwrap_or_else(|_| fail("signal-transition"));
            crate::serial::hex("M03|EVENT|SIGNAL_GENERATION|", generation);
            if let Some(waiter) = woken {
                if unsafe { core::ptr::addr_of!(LIFECYCLE).read_volatile().service_ticks[waiter] }
                    != unsafe { core::ptr::addr_of!(BLOCKED_B_SERVICE_BASE).read_volatile() }
                {
                    fail("blocked-task-received-cpu-service");
                }
                crate::serial::line("M03|EVENT|BLOCKED_ZERO_SERVICE|PASS");
                crate::serial::hex("M03|EVENT|WAKE_TASK|", waiter as u64);
                unsafe { task_mut(waiter).frame.as_mut() }
                    .unwrap_or_else(|| fail("wake-frame-missing"))
                    .rax = 0;
            }
            saved.rax = 0;
            update_timer_for_runnable();
            prepare_return(current)
        }
        COMMAND_BLOCK => {
            let expected = saved.rbx;
            let (result, schedule) = unsafe { &mut *core::ptr::addr_of_mut!(LIFECYCLE) }
                .block_current(expected)
                .unwrap_or_else(|_| fail("block-transition"));
            match result {
                BlockResult::AlreadySignaled => {
                    saved.rax = 1;
                    crate::serial::line("M03|EVENT|WAKE_BEFORE_BLOCK|PASS");
                    prepare_return(current)
                }
                BlockResult::Blocked => {
                    saved.rax = 0;
                    crate::serial::hex("M03|EVENT|BLOCK_TASK|", current as u64);
                    if current == 1 {
                        let service = unsafe {
                            core::ptr::addr_of!(LIFECYCLE).read_volatile().service_ticks[1]
                        };
                        unsafe {
                            core::ptr::addr_of_mut!(BLOCKED_B_SERVICE_BASE).write_volatile(service);
                        }
                    }
                    if mode() == Mode::Idle {
                        unsafe {
                            core::ptr::addr_of_mut!(IDLE_DEADLINE_PENDING).write_volatile(true);
                        }
                        crate::serial::line("M03|IDLE|DEADLINE|PENDING");
                    }
                    match select_after(schedule, mode()) {
                        Some(next) => {
                            update_timer_for_runnable();
                            prepare_return(next)
                        }
                        None => idle_or_exit(mode()),
                    }
                }
            }
        }
        COMMAND_FINISH => {
            validate_saved_gpr(current, frame);
            validate_task_output(current);
            crate::serial::line(if current == 0 {
                "M03|TASK|A|FINISH|PASS"
            } else {
                "M03|TASK|B|FINISH|PASS"
            });
            terminate_task(current);
            let schedule = unsafe { &mut *core::ptr::addr_of_mut!(LIFECYCLE) }
                .terminate_current()
                .unwrap_or_else(|_| fail("finish-transition"));
            match select_after(schedule, mode()) {
                Some(next) => {
                    update_timer_for_runnable();
                    prepare_return(next)
                }
                None => idle_or_exit(mode()),
            }
        }
        COMMAND_FAIL => fail("user-saved-state-sentinel"),
        COMMAND_FAULT => fail("unexpected-user-fault-path"),
        _ => fail("unknown-test-command"),
    }
}

fn valid_application_initial_frame(frame: *mut TrapFrame, context: contexts::Context) -> bool {
    if frame.is_null() {
        return false;
    }
    let saved = unsafe { &*frame };
    saved.rip == context.entry
        && saved.rsp == context.stack_top - core::mem::size_of::<u64>() as u64
        && saved.rsp & 0xf == 8
        && saved.cs == USER_CODE_SELECTOR
        && saved.ss == USER_DATA_SELECTOR
        && saved.rflags == USER_RFLAGS
        && saved.rdi == context.supervisor_virtual
        && saved.rsi == 0
        && saved.rax == 0
        && saved.rbx == 0
        && saved.rcx == 0
        && saved.rdx == 0
        && saved.rbp == 0
        && saved.r8 == 0
        && saved.r9 == 0
        && saved.r10 == 0
        && saved.r11 == 0
        && saved.r12 == 0
        && saved.r13 == 0
        && saved.r14 == 0
        && saved.r15 == 0
}

unsafe fn make_initial_frame(id: usize, context: contexts::Context, mode: Mode) -> *mut TrapFrame {
    let kernel_stack_top = stack_top(id) - core::mem::size_of::<u64>() as u64;
    let frame_address = kernel_stack_top - core::mem::size_of::<TrapFrame>() as u64;
    let frame = frame_address as *mut TrapFrame;
    unsafe {
        frame.write(TrapFrame {
            rdi: if mode == Mode::Application && id == 0 {
                context.supervisor_virtual
            } else {
                context.scratch_virtual()
            },
            rsi: if mode == Mode::Application && id == 0 {
                0
            } else {
                context.supervisor_virtual
            },
            r12: if id == 0 {
                if mode == Mode::Application {
                    0
                } else {
                    0xa11c_a11c_a11c_a11c
                }
            } else {
                0xb22d_b22d_b22d_b22d
            },
            vector: 0,
            error: 0,
            rip: context.entry,
            cs: USER_CODE_SELECTOR,
            rflags: USER_RFLAGS,
            rsp: context.stack_top - core::mem::size_of::<u64>() as u64,
            ss: USER_DATA_SELECTOR,
            ..TrapFrame::default()
        });
    }
    if mode == Mode::Fault && id == 1 {
        crate::serial::line("M03|FAULT|ARMED|B");
    }
    frame
}

unsafe fn initialize_user_data(lease: Lease, id: usize) {
    let physical = FrameAllocator::frame_physical(lease);
    let data = physical as *mut u64;
    let xmm = if id == 0 {
        [0x1122_3344_5566_7788, 0x99aa_bbcc_ddee_ff00]
    } else {
        [0xbbaa_9988_7766_5544, 0x3322_1100_ffee_ddcc]
    };
    unsafe {
        core::ptr::write_bytes(data.cast::<u8>(), 0, PAGE_SIZE as usize);
        data.write_volatile(xmm[0]);
        data.add(1).write_volatile(xmm[1]);
        data.add(2).write_volatile(EXPECTED_X87);
        data.add(3)
            .cast::<u32>()
            .write_volatile(if id == 0 { MXCSR_A } else { MXCSR_B });
    }
}

fn user_program(mode: Mode, id: usize) -> (*const u8, usize) {
    unsafe {
        match (mode, id) {
            (Mode::Standard, 0) => (
                &raw const m03_user_a_start,
                &raw const m03_user_a_end as usize - &raw const m03_user_a_start as usize,
            ),
            (Mode::Standard, 1) => (
                &raw const m03_user_b_start,
                &raw const m03_user_b_end as usize - &raw const m03_user_b_start as usize,
            ),
            (Mode::Idle, 0) => (
                &raw const m03_user_a_idle_start,
                &raw const m03_user_a_idle_end as usize - &raw const m03_user_a_idle_start as usize,
            ),
            (Mode::Idle, 1) => (
                &raw const m03_user_b_idle_start,
                &raw const m03_user_b_idle_end as usize - &raw const m03_user_b_idle_start as usize,
            ),
            (Mode::Fault, 0) => (
                &raw const m03_user_a_fault_start,
                &raw const m03_user_a_fault_end as usize
                    - &raw const m03_user_a_fault_start as usize,
            ),
            (Mode::Fault, 1) => (
                &raw const m03_user_b_fault_start,
                &raw const m03_user_b_fault_end as usize
                    - &raw const m03_user_b_fault_start as usize,
            ),
            (Mode::Application, 0) => (core::ptr::null(), 0),
            (Mode::Application, 1) => (
                &raw const m04_peer_start,
                &raw const m04_peer_end as usize - &raw const m04_peer_start as usize,
            ),
            _ => fail("invalid-task-mode"),
        }
    }
}

fn current_task() -> Option<usize> {
    unsafe { (&*core::ptr::addr_of!(LIFECYCLE)).current() }
}

fn mode() -> Mode {
    match unsafe { core::ptr::addr_of!(ACTIVE_MODE).read_volatile() } {
        1 => Mode::Standard,
        2 => Mode::Idle,
        3 => Mode::Fault,
        4 => Mode::Application,
        _ => fail("invalid-active-mode"),
    }
}

fn task_ref(id: usize) -> &'static Task {
    if id >= 2 {
        fail("invalid-task-id")
    }
    unsafe { &*core::ptr::addr_of!(TASKS).cast::<Task>().add(id) }
}

fn task_mut(id: usize) -> &'static mut Task {
    if id >= 2 {
        fail("invalid-task-id")
    }
    unsafe { &mut *core::ptr::addr_of_mut!(TASKS).cast::<Task>().add(id) }
}

fn stack_top(id: usize) -> u64 {
    unsafe {
        core::ptr::addr_of!(KERNEL_STACKS)
            .cast::<Stack>()
            .add(id)
            .cast::<u8>()
            .add(core::mem::size_of::<Stack>()) as u64
    }
}

fn idle_stack_top() -> u64 {
    let stack = unsafe { core::ptr::addr_of!(IDLE_STACK).cast::<u8>() };
    (stack as u64) + core::mem::size_of::<Stack>() as u64 - 256
}

fn save_interrupted_task(id: usize, frame: *mut TrapFrame) {
    validate_resumable_frame(id, frame);
    unsafe {
        task_mut(id).frame = frame;
        core::ptr::copy_nonoverlapping(
            core::ptr::addr_of!(M03_TRAP_XSTATE).cast::<u8>(),
            task_mut(id).xstate.cast::<u8>(),
            512,
        );
    }
}

fn validate_resumable_frame(id: usize, frame: *const TrapFrame) {
    let saved = unsafe { &*frame };
    let context = task_ref(id)
        .context
        .unwrap_or_else(|| fail("resumable-context-missing"));
    let instruction_valid = if mode() == Mode::Application && id == 0 {
        saved.rip >= protoos_elf64::TASK_A_BASE && saved.rip < protoos_elf64::TASK_A_END
    } else {
        saved.rip >= context.entry && saved.rip < context.entry + PAGE_SIZE
    };
    if saved.cs != USER_CODE_SELECTOR
        || saved.ss != USER_DATA_SELECTOR
        || saved.rflags & 0x202 != 0x202
        || saved.rsp < context.stack_top - PAGE_SIZE
        || saved.rsp > context.stack_top
        || !instruction_valid
    {
        crate::serial::hex("M03|FRAME|ID|", id as u64);
        crate::serial::hex("M03|FRAME|RIP|", saved.rip);
        crate::serial::hex("M03|FRAME|ENTRY|", context.entry);
        crate::serial::hex("M03|FRAME|CS|", saved.cs);
        crate::serial::hex("M03|FRAME|SS|", saved.ss);
        crate::serial::hex("M03|FRAME|RFLAGS|", saved.rflags);
        crate::serial::hex("M03|FRAME|RSP|", saved.rsp);
        crate::serial::hex("M03|FRAME|STACK_TOP|", context.stack_top);
        fail("invalid-user-return-frame");
    }
}

fn initialize_stack_guards() {
    unsafe {
        let stacks = core::ptr::addr_of_mut!(KERNEL_STACKS).cast::<Stack>();
        for id in 0..2 {
            core::ptr::write_bytes(stacks.add(id).cast::<u8>(), STACK_GUARD, STACK_GUARD_BYTES);
        }
        core::ptr::write_bytes(
            core::ptr::addr_of_mut!(IDLE_STACK).cast::<u8>(),
            STACK_GUARD,
            STACK_GUARD_BYTES,
        );
    }
}

fn verify_stack_guards() {
    unsafe {
        let stacks = core::ptr::addr_of!(KERNEL_STACKS).cast::<Stack>();
        for id in 0..2 {
            if core::slice::from_raw_parts(stacks.add(id).cast::<u8>(), STACK_GUARD_BYTES)
                .iter()
                .any(|byte| *byte != STACK_GUARD)
            {
                fail("task-kernel-stack-guard-corrupted");
            }
        }
        if core::slice::from_raw_parts(
            core::ptr::addr_of!(IDLE_STACK).cast::<u8>(),
            STACK_GUARD_BYTES,
        )
        .iter()
        .any(|byte| *byte != STACK_GUARD)
        {
            fail("idle-stack-guard-corrupted");
        }
    }
    crate::serial::line("M03|STACK|GUARDS|PASS");
}

fn select_after(schedule: Schedule, current_mode: Mode) -> Option<usize> {
    let task = schedule.task;
    if task.is_none() {
        if unsafe { core::ptr::addr_of!(LIFECYCLE).read_volatile().waiter() }.is_some()
            && (current_mode == Mode::Idle
                && unsafe { core::ptr::addr_of!(IDLE_DEADLINE_PENDING).read_volatile() })
        {
            return None;
        }
        if (0..2).all(|id| unsafe { core::ptr::addr_of!(LIFECYCLE).read_volatile().state(id) } == Ok(State::Terminated)) {
            return None;
        }
        fail("scheduler-no-ready-task-without-idle-event");
    }
    task
}

fn prepare_return(id: usize) -> u64 {
    let task = task_ref(id);
    if task.frame.is_null() || task.context.is_none() || task.xstate.is_null() {
        fail("incomplete-resumable-context");
    }
    let context = task.context.unwrap_or_else(|| fail("missing-task-context"));
    if task.terminated_once
        || unsafe { core::ptr::addr_of!(LIFECYCLE).read_volatile().state(id) } != Ok(State::Running)
    {
        fail("attempt-to-resume-nonrunning-task");
    }
    unsafe {
        exceptions::set_task_rsp0(stack_top(id));
        core::ptr::addr_of_mut!(M03_RETURN_XSTATE_PTR).write_volatile(task.xstate as u64);
        paging::activate(context.root_physical);
    }
    if exceptions::task_rsp0() != stack_top(id) || read_cr3() != context.root_physical {
        fail("task-cr3-rsp0-pair-mismatch");
    }
    crate::serial::line(if mode() == Mode::Application && id == 0 {
        "M04|RESUME|A"
    } else if mode() == Mode::Application {
        "M04|RESUME|B"
    } else if id == 0 {
        "M03|RESUME|A"
    } else {
        "M03|RESUME|B"
    });
    task.frame as u64
}

fn application_trap(id: usize, saved: &mut TrapFrame, _frame: *mut TrapFrame) -> u64 {
    if mode() != Mode::Application || id != 0 || saved.cs & 3 != 3 || !task_ref(id).started {
        fail("invalid-application-trap-caller");
    }
    match saved.rax {
        COMMAND_M04_REPORT => {
            if unsafe { core::ptr::addr_of!(APPLICATION_RESULT).read_volatile() }.is_some() {
                fail("duplicate-application-result");
            }
            unsafe {
                core::ptr::addr_of_mut!(APPLICATION_RESULT).write_volatile(Some(saved.rbx));
            }
            crate::serial::hex("M04|APP|RESULT|", saved.rbx);
            saved.rax = 0;
            prepare_return(id)
        }
        COMMAND_M04_EXIT => {
            let result = unsafe { core::ptr::addr_of!(APPLICATION_RESULT).read_volatile() }
                .unwrap_or_else(|| fail("application-exit-before-result"));
            let status =
                u8::try_from(saved.rbx).unwrap_or_else(|_| fail("application-exit-status-range"));
            if unsafe { core::ptr::addr_of!(APPLICATION_EXIT).read_volatile() }.is_some() {
                fail("duplicate-application-exit");
            }
            unsafe {
                core::ptr::addr_of_mut!(APPLICATION_EXIT).write_volatile(Some(status));
            }
            crate::serial::hex("M04|APP|EXIT_STATUS|", status as u64);
            crate::serial::hex("M04|APP|FINAL_RESULT|", result);
            terminate_task(id);
            let schedule = unsafe { &mut *core::ptr::addr_of_mut!(LIFECYCLE) }
                .terminate_current()
                .unwrap_or_else(|_| fail("application-exit-transition"));
            match select_after(schedule, mode()) {
                Some(next) => {
                    update_timer_for_runnable();
                    prepare_return(next)
                }
                None => idle_or_exit(mode()),
            }
        }
        _ => fail("unknown-application-trap-command"),
    }
}

fn terminate_task(id: usize) {
    let task = task_ref(id);
    if task.terminated_once {
        fail("task-terminated-twice");
    }
    if let Some(lease) = task.lease {
        let context = task
            .context
            .unwrap_or_else(|| fail("cleanup-context-missing"));
        if memory::validate_live(lease).is_err() {
            fail("cleanup-invalid-lease");
        }
        if unsafe {
            contexts::unmap_scratch(
                context,
                lease,
                core::ptr::addr_of!(KERNEL_ROOT).read_volatile(),
            )
        }
        .is_err()
        {
            fail("cleanup-unmap-invalidate");
        }
        if memory::mark_mapped(lease, false).is_err() || memory::release(lease).is_err() {
            fail("cleanup-release");
        }
        unsafe {
            core::ptr::addr_of_mut!(LAST_RELEASED).write_volatile(Some(lease));
        }
        crate::serial::hex(
            if id == 0 {
                "M03|CLEANUP|A|RELEASED_PFN|"
            } else {
                "M03|CLEANUP|B|RELEASED_PFN|"
            },
            lease.frame as u64,
        );
        unsafe {
            task_mut(id).lease = None;
        }
    }
    if id == 0 && mode() == Mode::Application {
        let mut image = unsafe { core::ptr::addr_of!(APPLICATION_IMAGE).read_volatile() }
            .unwrap_or_else(|| fail("application-cleanup-image-missing"));
        let context = task
            .context
            .unwrap_or_else(|| fail("application-cleanup-context-missing"));
        for index in (0..image.page_count).rev() {
            let lease =
                image.leases[index].unwrap_or_else(|| fail("application-cleanup-lease-missing"));
            if unsafe {
                contexts::unmap_application_page(
                    context,
                    image.pages[index],
                    lease,
                    core::ptr::addr_of!(KERNEL_ROOT).read_volatile(),
                )
            }
            .is_err()
            {
                fail("application-cleanup-revocation-failed");
            }
            if memory::mark_mapped(lease, false).is_err() || memory::release(lease).is_err() {
                fail("application-cleanup-release-failed");
            }
            unsafe {
                core::ptr::addr_of_mut!(LAST_RELEASED).write_volatile(Some(lease));
            }
            image.leases[index] = None;
        }
        unsafe {
            core::ptr::addr_of_mut!(APPLICATION_IMAGE).write_volatile(None);
        }
        crate::serial::line("M04|CLEANUP|A|REVOKE_RELEASE|PASS");
    }
    unsafe {
        task_mut(id).terminated_once = true;
    }
}

fn validate_task_output(id: usize) {
    let task = task_ref(id);
    if !task.xstate_checked {
        let lease = task
            .lease
            .unwrap_or_else(|| fail("task-output-lease-missing"));
        let output = FrameAllocator::frame_physical(lease) as *const u64;
        let words = unsafe { core::slice::from_raw_parts(output, 8) };
        let expected_a = [0x1122_3344_5566_7788, 0x99aa_bbcc_ddee_ff00];
        let expected_b = [0xbbaa_9988_7766_5544, 0x3322_1100_ffee_ddcc];
        let expected = if id == 0 { expected_a } else { expected_b };
        let expected_mxcsr = if id == 0 { MXCSR_A } else { MXCSR_B };
        let saved_mxcsr =
            unsafe { core::ptr::read_unaligned(task.xstate.cast::<u8>().add(24).cast::<u32>()) };
        if words[4] != expected[0]
            || words[5] != expected[1]
            || words[6] != EXPECTED_X87
            || saved_mxcsr != expected_mxcsr
        {
            fail("x87-xmm-state-not-preserved");
        }
        unsafe {
            task_mut(id).xstate_checked = true;
        }
        crate::serial::line(if id == 0 {
            "M03|STATE|A|GPR_X87_XMM_MXCSR|PASS"
        } else {
            "M03|STATE|B|GPR_X87_XMM_MXCSR|PASS"
        });
    }
}

fn validate_saved_gpr(id: usize, frame: *const TrapFrame) {
    let frame = unsafe { &*frame };
    let expected = if id == 0 {
        0xa11c_a11c_a11c_a11c
    } else {
        0xb22d_b22d_b22d_b22d
    };
    let context = task_ref(id)
        .context
        .unwrap_or_else(|| fail("gpr-context-missing"));
    let (r13, r14, r15, rbp, r8, r9, r10, r11, rdx) = if id == 0 {
        (
            0xa13c_a13c_a13c_a13c,
            0xa14c_a14c_a14c_a14c,
            0xa15c_a15c_a15c_a15c,
            0xa05a_a05a_a05a_a05a,
            0xa08a_a08a_a08a_a08a,
            0xa09a_a09a_a09a_a09a,
            0xa10a_a10a_a10a_a10a,
            0xa11a_a11a_a11a_a11a,
            0xa02a_a02a_a02a_a02a,
        )
    } else {
        (
            0xb13d_b13d_b13d_b13d,
            0xb14d_b14d_b14d_b14d,
            0xb15d_b15d_b15d_b15d,
            0xb05b_b05b_b05b_b05b,
            0xb08b_b08b_b08b_b08b,
            0xb09b_b09b_b09b_b09b,
            0xb10b_b10b_b10b_b10b,
            0xb11b_b11b_b11b_b11b,
            0xb02b_b02b_b02b_b02b,
        )
    };
    if frame.r12 != expected
        || frame.rdi != context.scratch_virtual()
        || frame.rsi != context.supervisor_virtual
        || (mode() == Mode::Standard
            && (frame.r13 != r13
                || frame.r14 != r14
                || frame.r15 != r15
                || frame.rbp != rbp
                || frame.r8 != r8
                || frame.r9 != r9
                || frame.r10 != r10
                || frame.r11 != r11
                || frame.rdx != rdx))
    {
        fail("saved-gpr-sentinel-mismatch");
    }
    if mode() != Mode::Standard || !task_ref(id).cpu_done {
        crate::serial::line(if id == 0 {
            "M03|STATE|A|GPR|PASS"
        } else {
            "M03|STATE|B|GPR|PASS"
        });
    }
}

fn contain_user_fault(id: usize, frame: *mut TrapFrame) -> u64 {
    let saved = unsafe { &*frame };
    let address: u64;
    unsafe {
        asm!("mov {}, cr2", out(reg) address, options(nomem, nostack, preserves_flags));
    }
    let cpl = saved.cs & 3;
    unsafe {
        let task = task_mut(id);
        task.fault_vector = saved.vector;
        task.fault_cpl = cpl;
        task.fault_address = address;
        task.fault_error = saved.error;
    }
    crate::serial::hex("M03|FAULT|VECTOR|", saved.vector);
    crate::serial::hex("M03|FAULT|CPL|", cpl);
    crate::serial::hex("M03|FAULT|CR2|", address);
    crate::serial::hex("M03|FAULT|ERROR|", saved.error);
    let context = task_ref(id)
        .context
        .unwrap_or_else(|| fail("fault-context-missing"));
    let expected_fault = (mode() == Mode::Fault && id == 1 && saved.error == 7)
        || (mode() == Mode::Application && id == 0 && saved.error == 5);
    if !expected_fault || saved.vector != 14 || cpl != 3 || address != context.supervisor_virtual {
        fail("unexpected-task-fault-provenance");
    }
    if mode() == Mode::Application {
        crate::serial::line("M04|FAULT|A|VECTOR14|CPL3|SUPERVISOR_READ|PASS");
    } else {
        validate_saved_gpr(id, frame);
        validate_task_output(id);
        unsafe {
            core::ptr::addr_of_mut!(MODE_RESULT_FAULT).write_volatile(true);
        }
    }
    crate::serial::line(if mode() == Mode::Application {
        "M04|TASK|A|TERMINATED|FAULT"
    } else {
        "M03|FAULT|B|CONTAINED|PASS"
    });
    if mode() != Mode::Application {
        crate::serial::line("M03|TASK|B|TERMINATED|FAULT");
    }
    terminate_task(id);
    let schedule = unsafe { &mut *core::ptr::addr_of_mut!(LIFECYCLE) }
        .terminate_current()
        .unwrap_or_else(|_| fail("fault-termination-transition"));
    match select_after(schedule, mode()) {
        Some(next) => {
            update_timer_for_runnable();
            prepare_return(next)
        }
        None => idle_or_exit(mode()),
    }
}

fn idle_or_exit(current_mode: Mode) -> u64 {
    let waiter = unsafe { core::ptr::addr_of!(LIFECYCLE).read_volatile().waiter() };
    if let Some(id) = waiter {
        if current_mode != Mode::Idle
            || !unsafe { core::ptr::addr_of!(IDLE_DEADLINE_PENDING).read_volatile() }
            || unsafe { core::ptr::addr_of!(IDLE_ENTRIES).read_volatile() } != 0
        {
            fail("no-runnable-without-valid-idle-deadline");
        }
        if unsafe { core::ptr::addr_of!(LIFECYCLE).read_volatile().state(id) } != Ok(State::Blocked)
        {
            fail("idle-waiter-not-blocked");
        }
        unsafe {
            core::ptr::addr_of_mut!(IDLE_ENTRIES).write_volatile(1);
        }
        crate::serial::line("M03|IDLE|ENTRY|NO_READY_TASK");
        disarm_timer();
        arm_timer();
        return IDLE_MAGIC;
    }
    if (0..2).any(|id| unsafe { core::ptr::addr_of!(LIFECYCLE).read_volatile().state(id) } != Ok(State::Terminated)) {
        fail("no-runnable-but-task-not-terminal-or-blocked");
    }
    crate::serial::line("M03|SCHEDULER|ALL_TASKS_TERMINATED");
    EXIT_MAGIC
}

fn idle_timer_wakeup() {
    if !unsafe { core::ptr::addr_of!(IDLE_DEADLINE_PENDING).read_volatile() } {
        unsafe {
            core::ptr::addr_of_mut!(SPURIOUS_TIMER_COUNT)
                .write_volatile(SPURIOUS_TIMER_COUNT.wrapping_add(1));
        }
        fail("idle-timer-without-deadline");
    }
    unsafe {
        core::ptr::addr_of_mut!(IDLE_DEADLINE_PENDING).write_volatile(false);
    }
    let (generation, woken) = unsafe { &mut *core::ptr::addr_of_mut!(LIFECYCLE) }
        .signal()
        .unwrap_or_else(|_| fail("idle-deadline-signal"));
    if woken != Some(1) {
        fail("idle-deadline-did-not-wake-B");
    }
    if unsafe { core::ptr::addr_of!(LIFECYCLE).read_volatile().service_ticks[1] }
        != unsafe { core::ptr::addr_of!(BLOCKED_B_SERVICE_BASE).read_volatile() }
    {
        fail("blocked-task-received-cpu-service");
    }
    crate::serial::line("M03|EVENT|BLOCKED_ZERO_SERVICE|PASS");
    unsafe {
        core::ptr::addr_of_mut!(IDLE_EXITS).write_volatile(1);
    }
    crate::serial::line("M03|TIMER|IRQ0|IDLE_WAKE");
    crate::serial::hex("M03|IDLE|TIMER|GENERATION|", generation);
    crate::serial::line("M03|IDLE|EXIT|IRQ0|PASS");
    crate::serial::line("M03|EVENT|B|READY|IDLE_WAKE");
}

fn update_timer_for_runnable() {
    let ready = unsafe { core::ptr::addr_of!(LIFECYCLE).read_volatile().ready_count() };
    if ready > 0 {
        arm_timer();
    } else if !unsafe { core::ptr::addr_of!(IDLE_DEADLINE_PENDING).read_volatile() } {
        disarm_timer();
    }
}

fn timer_observed() {
    let now = memory::read_tsc();
    unsafe {
        let previous = core::ptr::addr_of!(LAST_TSC).read_volatile();
        if previous != 0 {
            let delta = now.wrapping_sub(previous);
            let min = core::ptr::addr_of!(MIN_TSC_DELTA).read_volatile();
            let max = core::ptr::addr_of!(MAX_TSC_DELTA).read_volatile();
            core::ptr::addr_of_mut!(MIN_TSC_DELTA).write_volatile(min.min(delta));
            core::ptr::addr_of_mut!(MAX_TSC_DELTA).write_volatile(max.max(delta));
        }
        core::ptr::addr_of_mut!(LAST_TSC).write_volatile(now);
        let count = core::ptr::addr_of!(TIMER_INTERRUPTS).read_volatile();
        core::ptr::addr_of_mut!(TIMER_INTERRUPTS).write_volatile(count + 1);
        if count == 0 {
            crate::serial::line("M03|TIMER|IRQ0|FIRST");
        }
    }
}

fn initialize_pic() {
    initialize_pic_at_offsets(0x20, 0x28);
}

/// Reinitialize the 8259 pair with caller-selected interrupt vectors while
/// retaining the masks to restore when this bounded timer lease ends.
fn initialize_pic_at_offsets(master_offset: u8, slave_offset: u8) {
    let mask_master = inb(0x21);
    let mask_slave = inb(0xa1);
    unsafe {
        core::ptr::addr_of_mut!(ORIGINAL_PIC_MASKS).write_volatile((mask_master, mask_slave));
    }
    remap_pic_without_saving_masks(master_offset, slave_offset);
    if master_offset == 0x20 {
        crate::serial::line("M03|PIC|REMAP|IRQ0_VECTOR_20|PASS");
    }
}

fn remap_pic_without_saving_masks(master_offset: u8, slave_offset: u8) {
    outb(0x20, 0x11);
    io_wait();
    outb(0xa0, 0x11);
    io_wait();
    outb(0x21, master_offset);
    io_wait();
    outb(0xa1, slave_offset);
    io_wait();
    outb(0x21, 0x04);
    io_wait();
    outb(0xa1, 0x02);
    io_wait();
    outb(0x21, 0x01);
    io_wait();
    outb(0xa1, 0x01);
    io_wait();
    outb(0x21, 0xff);
    outb(0xa1, 0xff);
}

fn restore_pic_masks() {
    let (master, slave) = unsafe { core::ptr::addr_of!(ORIGINAL_PIC_MASKS).read_volatile() };
    outb(0x21, master);
    outb(0xa1, slave);
}

fn arm_timer() {
    if unsafe { core::ptr::addr_of!(CURRENT_TIMER_ARMED).read_volatile() } {
        return;
    }
    outb(0x43, 0x30); // channel 0, lobyte/hibyte, one-shot mode 0, binary.
    outb(0x40, PIT_DIVISOR as u8);
    outb(0x40, (PIT_DIVISOR >> 8) as u8);
    let current = inb(0x21);
    outb(0x21, current & !1);
    unsafe {
        core::ptr::addr_of_mut!(CURRENT_TIMER_ARMED).write_volatile(true);
        let count = core::ptr::addr_of!(TIMER_ARM_COUNT).read_volatile();
        core::ptr::addr_of_mut!(TIMER_ARM_COUNT).write_volatile(count + 1);
    }
}

fn disarm_timer() {
    let current = inb(0x21);
    outb(0x21, current | 1);
    unsafe {
        core::ptr::addr_of_mut!(CURRENT_TIMER_ARMED).write_volatile(false);
    }
}

fn acknowledge_timer() {
    outb(0x20, 0x20);
    unsafe {
        core::ptr::addr_of_mut!(CURRENT_TIMER_ARMED).write_volatile(false);
        let count = core::ptr::addr_of!(TIMER_EOIS).read_volatile();
        core::ptr::addr_of_mut!(TIMER_EOIS).write_volatile(count + 1);
    }
    crate::serial::line("M03|TIMER|EOI|MASTER_PIC|PASS");
}

/// Arm the bounded GUI-22 preemption timer using the already-tested M-03
/// single-CPU PIT/PIC setup. GUI-22 owns only the duration of its paired
/// protected execution; the previous PIC masks are restored at continuation.
#[cfg(feature = "gui22")]
pub const GUI22_QUANTUM_MS: u16 = 10;

#[cfg(feature = "gui22")]
pub const GUI22_PIT_DIVISOR: u16 =
    ((PIT_INPUT_HZ as u64 * GUI22_QUANTUM_MS as u64) / 1000) as u16;

#[cfg(feature = "gui22")]
pub fn gui22_timer_start() {
    gui22_timer_start_inner(false);
}

/// Arm GUI-22 preemption while also routing the desktop's keyboard and mouse
/// interrupts through their kernel handlers during protected execution.
#[cfg(feature = "gui22")]
pub fn gui22_desktop_timer_start() {
    program_gui22_one_shot();
    outb(0x21, inb(0x21) & !1);
}

/// The desktop retains its PIC mapping and input masks between quanta.
/// The acknowledged one-shot remains armed to wake the event loop.
#[cfg(feature = "gui22")]
pub fn gui22_desktop_timer_stop() {}

/// Stop the desktop's one-shot PIT only when the combined protected runtime
/// has no live contexts. The GUI keeps the dedicated PIC mapping for its
/// lifetime so queued keyboard and mouse IRQs retain their vectors. Masking
/// IRQ0 and loading a one-clock mode-0 count makes the PIT output settle high
/// high after terminal count; the QMP acceptance runner independently samples
/// the PIT status and PIC request/service/mask state after a quiet interval.
#[cfg(feature = "gui22")]
pub fn gui22_desktop_timer_quiesce() {
    outb(0x21, inb(0x21) | 1);
    outb(0x43, 0x30); // channel 0, lo/hi, one-shot mode 0, binary.
    outb(0x40, 1);
    outb(0x40, 0);
    let mut ready = false;
    let mut final_status = 0;
    for _ in 0..100_000 {
        outb(0x43, 0xe2); // 8254 read-back status for channel 0 (D1 selects counter 0).
        let status = inb(0x40);
        final_status = status;
        if status & 0x80 != 0 && status & 0x40 == 0 {
            ready = true;
            break;
        }
        core::hint::spin_loop();
    }
    outb(0x43, 0x00); // latch channel-0 count for the independent sampler.
    let count = inb(0x40) as u16 | ((inb(0x40) as u16) << 8);
    crate::serial::line(if ready {
        "GUI22|TIMER|HARDWARE-QUIESCED|PASS"
    } else {
        "GUI22|TIMER|HARDWARE-QUIESCED|FAIL"
    });
    crate::serial::hex("GUI22|TIMER|PIT-STATUS|", final_status as u64);
    crate::serial::hex("GUI22|TIMER|PIT-COUNT|", count as u64);
    let master_mask = inb(0x21);
    let slave_mask = inb(0xa1);
    outb(0x20, 0x0a);
    outb(0xa0, 0x0a);
    let master_irr = inb(0x20);
    let slave_irr = inb(0xa0);
    outb(0x20, 0x0b);
    outb(0xa0, 0x0b);
    let master_isr = inb(0x20);
    let slave_isr = inb(0xa0);
    crate::serial::hex("GUI22|TIMER|PIC-IMR|MASTER|", master_mask as u64);
    crate::serial::hex("GUI22|TIMER|PIC-IMR|SLAVE|", slave_mask as u64);
    crate::serial::hex("GUI22|TIMER|PIC-IRR|MASTER|", master_irr as u64);
    crate::serial::hex("GUI22|TIMER|PIC-IRR|SLAVE|", slave_irr as u64);
    crate::serial::hex("GUI22|TIMER|PIC-ISR|MASTER|", master_isr as u64);
    crate::serial::hex("GUI22|TIMER|PIC-ISR|SLAVE|", slave_isr as u64);
}

#[cfg(feature = "gui22")]
fn gui22_timer_start_inner(desktop_input: bool) {
    let log_configuration = if desktop_input {
        unsafe {
            let logged = core::ptr::addr_of!(GUI22_DESKTOP_TIMER_CONFIG_LOGGED).read_volatile();
            core::ptr::addr_of_mut!(GUI22_DESKTOP_TIMER_CONFIG_LOGGED).write_volatile(true);
            !logged
        }
    } else {
        true
    };
    if desktop_input {
        // INT 21h is the protected DOS API gate. The conventional PIC keyboard
        // vector 0x21 would replace it, so GUI-22 temporarily routes hardware
        // IRQs through the dedicated 0x50..0x5f IDT range instead.
        initialize_pic_at_offsets(0x50, 0x58);
    } else {
        initialize_pic();
    }
    program_gui22_one_shot();
    if desktop_input {
        // IRQ0 drives the scheduling quantum, IRQ1 receives keyboard input,
        // and IRQ12 (through cascade IRQ2) receives mouse input. All three
        // enter kernel IDT handlers; CPL3 cannot access PIC I/O or acknowledge
        // these lines.
        outb(0x21, 0xf8);
        outb(0xa1, 0xef);
        if log_configuration {
            crate::serial::hex("M03|PIC|REMAP|MASTER_VECTOR|", 0x50);
            crate::serial::hex("M03|PIC|REMAP|SLAVE_VECTOR|", 0x58);
            crate::serial::line("GUI22|TIMER|DESKTOP-INPUT-IRQS|KEYBOARD-MOUSE|UNMASKED");
        }
    } else {
        outb(0x21, 0xfe); // direct specimens unmask only the scheduling IRQ.
        outb(0xa1, 0xff);
    }
    if log_configuration {
        crate::serial::hex("GUI22|TIMER|QUANTUM-MS|", GUI22_QUANTUM_MS as u64);
        crate::serial::hex("GUI22|TIMER|PIT-DIVISOR|", GUI22_PIT_DIVISOR as u64);
        crate::serial::line("GUI22|TIMER|IRQ0|ARMED");
    }
}

#[cfg(feature = "gui22")]
pub fn gui22_timer_ack_rearm() {
    outb(0x20, 0x20); // EOI before rearming the one-shot channel.
    program_gui22_one_shot();
}

#[cfg(feature = "gui22")]
fn program_gui22_one_shot() {
    outb(0x43, 0x30); // channel 0, lobyte/hibyte, one-shot mode 0, binary.
    outb(0x40, GUI22_PIT_DIVISOR as u8);
    outb(0x40, (GUI22_PIT_DIVISOR >> 8) as u8);
}

#[cfg(feature = "gui22")]
pub fn gui22_timer_stop() {
    let current = inb(0x21);
    outb(0x21, current | 1); // mask the source before restoring the PIC masks.
    // Restore the GUI's normal vectors before returning to its event loop.
    remap_pic_without_saving_masks(0x20, 0x28);
    restore_pic_masks();
    let log_stop = unsafe {
        let logged = core::ptr::addr_of!(GUI22_DESKTOP_TIMER_STOP_LOGGED).read_volatile();
        core::ptr::addr_of_mut!(GUI22_DESKTOP_TIMER_STOP_LOGGED).write_volatile(true);
        !logged
    };
    if log_stop {
        crate::serial::line("GUI22|TIMER|IRQ0|DISARMED");
        crate::serial::line("GUI22|TIMER|PIC-MASKS|RESTORED");
    }
}

fn configure_fp_state() {
    let cpuid = unsafe { core::arch::x86_64::__cpuid(1) };
    if cpuid.edx & (1 << 24) == 0 || cpuid.edx & (1 << 25) == 0 {
        fail("fxsave-sse-cpu-feature-missing");
    }
    unsafe {
        let mut cr0: u64;
        let mut cr4: u64;
        asm!("mov {}, cr0", out(reg) cr0, options(nomem, nostack, preserves_flags));
        asm!("mov {}, cr4", out(reg) cr4, options(nomem, nostack, preserves_flags));
        cr0 |= 1 << 1; // MP
        cr0 |= 1 << 5; // NE
        cr0 &= !((1 << 2) | (1 << 3)); // EM=0, TS=0
        cr4 |= (1 << 9) | (1 << 10); // OSFXSR and OSXMMEXCPT
        cr4 &= !(1 << 18); // OSXSAVE disabled: no unpreserved AVX/extended state.
        asm!("mov cr0, {}", in(reg) cr0, options(nostack, preserves_flags));
        asm!("mov cr4, {}", in(reg) cr4, options(nostack, preserves_flags));
        crate::serial::hex("M03|CPU|CR0|", cr0);
        crate::serial::hex("M03|CPU|CR4|", cr4);
        crate::serial::line("M03|CPU|XSTATE|FXSAVE64_X87_XMM_MXCSR_ONLY");
    }
}

fn initialize_xstates() {
    let mxcsr: u32 = 0x1f80;
    unsafe {
        asm!("fninit", options(nostack));
        asm!("ldmxcsr [{}]", in(reg) &mxcsr, options(nostack, preserves_flags));
        asm!("fxsave64 [{}]", in(reg) core::ptr::addr_of_mut!(DEFAULT_XSTATE), options(nostack, preserves_flags));
        for id in 0..2 {
            core::ptr::copy_nonoverlapping(
                core::ptr::addr_of!(DEFAULT_XSTATE).cast::<u8>(),
                core::ptr::addr_of_mut!(XSTATES).cast::<u8>().add(id * 512),
                512,
            );
        }
    }
    crate::serial::line("M03|CPU|XSTATE_INIT|PASS");
}

fn verify_terminal_result(mode: Mode) {
    let lifecycle = unsafe { &*core::ptr::addr_of!(LIFECYCLE) };
    if lifecycle.validate().is_err() {
        fail("terminal-lifecycle-invariants");
    }
    for id in 0..2 {
        if lifecycle.state(id) != Ok(State::Terminated) || !task_ref(id).terminated_once {
            fail("task-not-terminal-on-supervisor-return");
        }
        if !task_ref(id).frame.is_null() {
            let frame = unsafe { &*task_ref(id).frame };
            if frame.cs & 3 != 3 {
                fail("saved-task-frame-cpl-invalid");
            }
        }
    }
    let preemptions = unsafe { core::ptr::addr_of!(LIFECYCLE).read_volatile().preemptions };
    let blocks = unsafe { core::ptr::addr_of!(LIFECYCLE).read_volatile().blocks };
    let wakes = unsafe { core::ptr::addr_of!(LIFECYCLE).read_volatile().wakes };
    if unsafe { core::ptr::addr_of!(TIMER_INTERRUPTS).read_volatile() } == 0
        || unsafe { core::ptr::addr_of!(TIMER_ARM_COUNT).read_volatile() } == 0
    {
        fail("timer-not-observed");
    }
    if unsafe { core::ptr::addr_of!(TIMER_INTERRUPTS).read_volatile() }
        != unsafe { core::ptr::addr_of!(TIMER_EOIS).read_volatile() }
    {
        fail("timer-irq-eoi-accounting-mismatch");
    }
    match mode {
        Mode::Standard if preemptions < 2 || blocks == 0 || wakes == 0 => {
            fail("standard-scenario-incomplete")
        }
        Mode::Idle
            if blocks == 0
                || wakes != 1
                || unsafe { core::ptr::addr_of!(IDLE_ENTRIES).read_volatile() } != 1
                || unsafe { core::ptr::addr_of!(IDLE_EXITS).read_volatile() } != 1 =>
        {
            fail("idle-scenario-incomplete")
        }
        Mode::Fault
            if !unsafe { core::ptr::addr_of!(MODE_RESULT_FAULT).read_volatile() }
                || task_ref(1).fault_vector != 14
                || task_ref(1).fault_cpl != 3 =>
        {
            fail("fault-scenario-incomplete")
        }
        _ => {}
    }
    if mode == Mode::Application {
        if !unsafe { core::ptr::addr_of!(APPLICATION_PEER_DONE).read_volatile() }
            || !task_ref(0).started
            || !task_ref(1).started
            || task_ref(0).cpu_preemptions == 0
        {
            fail("application-schedule-or-peer-evidence-missing");
        }
        let result = unsafe { core::ptr::addr_of!(APPLICATION_RESULT).read_volatile() };
        let status = unsafe { core::ptr::addr_of!(APPLICATION_EXIT).read_volatile() };
        if let (Some(result), Some(0)) = (result, status) {
            crate::serial::hex("M04|APP|ACCEPTED_RESULT|", result);
            crate::serial::line("M04|SCENARIO|APPLICATION|PASS");
        } else if result.is_none()
            && status.is_none()
            && task_ref(0).fault_vector == 14
            && task_ref(0).fault_cpl == 3
            && task_ref(0).fault_address == task_ref(0).context.unwrap().supervisor_virtual
            && task_ref(0).fault_error == 5
        {
            crate::serial::line("M04|SCENARIO|FAULT|PASS");
        } else {
            fail("application-terminal-result-invalid");
        }
    }
    if mode == Mode::Standard
        && (task_ref(0).cpu_preemptions == 0 || task_ref(1).cpu_preemptions == 0)
    {
        fail("noncooperative-peer-not-preempted");
    }
    if mode == Mode::Standard {
        let lifecycle = unsafe { &*core::ptr::addr_of!(LIFECYCLE) };
        if !task_ref(0).started
            || !task_ref(1).started
            || !task_ref(0).cpu_done
            || !task_ref(1).cpu_done
            || lifecycle
                .max_runnable_wait_ticks
                .iter()
                .any(|wait| *wait > 1)
            || task_ref(0).cpu_preemptions == 0
            || task_ref(1).cpu_preemptions == 0
        {
            fail("noncooperative-fairness-bound");
        }
    }
    if unsafe { core::ptr::addr_of!(SPURIOUS_TIMER_COUNT).read_volatile() } != 0 {
        fail("unexpected-spurious-timer");
    }
    crate::serial::hex("M03|SCHED|TICKS|", lifecycle.ticks);
    crate::serial::hex("M03|SCHED|DISPATCHES_A|", lifecycle.dispatches[0]);
    crate::serial::hex("M03|SCHED|DISPATCHES_B|", lifecycle.dispatches[1]);
    crate::serial::hex("M03|SCHED|PREEMPTIONS|", lifecycle.preemptions);
    crate::serial::hex("M03|SCHED|PREEMPTIONS_A|", task_ref(0).cpu_preemptions);
    crate::serial::hex("M03|SCHED|PREEMPTIONS_B|", task_ref(1).cpu_preemptions);
    crate::serial::hex("M03|SCHED|SERVICE_A|", lifecycle.service_ticks[0]);
    crate::serial::hex("M03|SCHED|SERVICE_B|", lifecycle.service_ticks[1]);
    crate::serial::hex("M03|SCHED|WAIT_A|", lifecycle.runnable_wait_ticks[0]);
    crate::serial::hex("M03|SCHED|WAIT_B|", lifecycle.runnable_wait_ticks[1]);
    crate::serial::hex(
        "M03|SCHED|MAX_WAIT_A|",
        lifecycle.max_runnable_wait_ticks[0],
    );
    crate::serial::hex(
        "M03|SCHED|MAX_WAIT_B|",
        lifecycle.max_runnable_wait_ticks[1],
    );
    crate::serial::hex("M03|SCHED|YIELDS|", lifecycle.voluntary_yields);
    crate::serial::hex("M03|SCHED|CONTEXT_SWITCHES|", lifecycle.context_switches);
    crate::serial::hex("M03|EVENT|BLOCKS|", lifecycle.blocks);
    crate::serial::hex("M03|EVENT|WAKES|", lifecycle.wakes);
    if mode == Mode::Fault {
        crate::serial::line("M03|FAULT|PEER_A_CONTINUED|PASS");
    }
    if mode == Mode::Idle {
        crate::serial::line("M03|IDLE|SEPARATE_SCENARIO|PASS");
    }
}

fn verify_released_frame_zero() {
    let last = unsafe { core::ptr::addr_of!(LAST_RELEASED).read_volatile() }
        .unwrap_or_else(|| fail("no-released-frame-recorded"));
    if memory::validate_live(last).is_ok() {
        fail("stale-lease-remained-live-after-termination");
    }
    crate::serial::line("M03|MEMORY|STALE_LEASE_REJECTED|PASS");
    let (lease, _, _) = memory::acquire(last.owner).unwrap_or_else(|_| fail("cleanup-reacquire"));
    if lease.frame != last.frame || lease.generation <= last.generation {
        fail("cleanup-frame-not-reused-with-new-generation");
    }
    let words = unsafe {
        core::slice::from_raw_parts(
            FrameAllocator::frame_physical(lease) as *const u64,
            (PAGE_SIZE / 8) as usize,
        )
    };
    if words.iter().any(|word| *word != 0) {
        fail("cleanup-reused-frame-not-zero");
    }
    if memory::release(lease).is_err() {
        fail("cleanup-zero-frame-release");
    }
    crate::serial::line("M03|MEMORY|REVOKE_RELEASE_ZERO_REUSE|PASS");
}

fn emit_metrics(mode: Mode) {
    crate::serial::hex("M03|TIMER|IRQ_COUNT|", unsafe {
        core::ptr::addr_of!(TIMER_INTERRUPTS).read_volatile()
    });
    crate::serial::hex("M03|TIMER|EOI_COUNT|", unsafe {
        core::ptr::addr_of!(TIMER_EOIS).read_volatile()
    });
    crate::serial::hex("M03|TIMER|SPURIOUS_COUNT|", unsafe {
        core::ptr::addr_of!(SPURIOUS_TIMER_COUNT).read_volatile()
    });
    crate::serial::hex("M03|TIMER|ARM_COUNT|", unsafe {
        core::ptr::addr_of!(TIMER_ARM_COUNT).read_volatile()
    });
    crate::serial::hex("M03|TIMER|DIVISOR|", PIT_DIVISOR as u64);
    crate::serial::hex("M03|TIMER|NOMINAL_HZ|", TIMER_HZ as u64);
    let min = unsafe { core::ptr::addr_of!(MIN_TSC_DELTA).read_volatile() };
    let max = unsafe { core::ptr::addr_of!(MAX_TSC_DELTA).read_volatile() };
    crate::serial::hex(
        "M03|TIMER|TSC_DELTA_MIN|",
        if min == u64::MAX { 0 } else { min },
    );
    crate::serial::hex("M03|TIMER|TSC_DELTA_MAX|", max);
    crate::serial::hex("M03|IDLE|ENTRIES|", unsafe {
        core::ptr::addr_of!(IDLE_ENTRIES).read_volatile()
    });
    crate::serial::hex("M03|IDLE|EXITS|", unsafe {
        core::ptr::addr_of!(IDLE_EXITS).read_volatile()
    });
    crate::serial::hex("M03|MEMORY|PEAK_LEASES|", memory::high_water() as u64);
    crate::serial::hex(
        "M03|RESOURCE|TASK_RECORD_BYTES|",
        core::mem::size_of::<Task>() as u64,
    );
    crate::serial::hex(
        "M03|RESOURCE|KERNEL_STACK_BYTES|",
        (2 * core::mem::size_of::<Stack>()) as u64,
    );
    crate::serial::hex(
        "M03|RESOURCE|XSTATE_BYTES|",
        (2 * core::mem::size_of::<XState>()) as u64,
    );
    crate::serial::hex(
        "M03|RESOURCE|TRAP_FRAME_BYTES|",
        core::mem::size_of::<TrapFrame>() as u64,
    );
    crate::serial::hex("M03|RESOURCE|TASK_COUNT|", 2);
    crate::serial::line(match mode {
        Mode::Standard => "M03|SCENARIO|STANDARD|PASS",
        Mode::Idle => "M03|SCENARIO|IDLE|PASS",
        Mode::Fault => "M03|SCENARIO|FAULT|PASS",
        Mode::Application => "M04|RUN|PASS",
    });
}

fn inb(port: u16) -> u8 {
    let value: u8;
    unsafe {
        asm!("in al, dx", in("dx") port, out("al") value, options(nomem, nostack, preserves_flags));
    }
    value
}

fn outb(port: u16, value: u8) {
    unsafe {
        asm!("out dx, al", in("dx") port, in("al") value, options(nomem, nostack, preserves_flags));
    }
}

fn io_wait() {
    outb(0x80, 0);
}

fn read_cr3() -> u64 {
    let value: u64;
    unsafe {
        asm!("mov {}, cr3", out(reg) value, options(nomem, nostack, preserves_flags));
    }
    value
}

fn fail(reason: &str) -> ! {
    crate::serial::line("M03|FAIL|BEGIN");
    crate::serial::line(match reason {
        "missing-m03-completion" => "M03|FAIL|MISSING_COMPLETION",
        _ => "M03|FAIL|VALIDATION",
    });
    crate::serial::line("M03|FAIL|DETAIL|SEE_KERNEL_REASON");
    crate::serial::line(reason);
    crate::exit_qemu(0x11)
}

global_asm!(
    r#"
.global m03_user_a_start
m03_user_a_start:
    movabs r12, 0xa11ca11ca11ca11c
    movabs r13, 0xa13ca13ca13ca13c
    movabs r14, 0xa14ca14ca14ca14c
    movabs r15, 0xa15ca15ca15ca15c
    movabs rbp, 0xa05aa05aa05aa05a
    movabs r8, 0xa08aa08aa08aa08a
    movabs r9, 0xa09aa09aa09aa09a
    movabs r10, 0xa10aa10aa10aa10a
    movabs r11, 0xa11aa11aa11aa11a
    movabs rdx, 0xa02aa02aa02aa02a
    movabs rbx, 0xa03aa03aa03aa03a
    movdqu xmm0, [rdi]
    fld qword ptr [rdi + 16]
    ldmxcsr [rdi + 24]
    mov eax, 5
    int 0x82
    mov ecx, 64000000
1:
    dec ecx
    jnz 1b
    mov eax, 6
    int 0x82
    movdqu [rdi + 32], xmm0
    fstp qword ptr [rdi + 48]
    movabs rax, 0xa11ca11ca11ca11c
    cmp r12, rax
    jne 9f
    mov eax, 2
    int 0x82
    mov eax, 1
    int 0x82
    mov ecx, 96000000
4:
    dec ecx
    jnz 4b
    mov eax, 2
    int 0x82
    mov eax, 3
    int 0x82
9:
    mov eax, 0xff
    int 0x82
    ud2
.global m03_user_a_end
m03_user_a_end:

.global m03_user_b_start
m03_user_b_start:
    movabs r12, 0xb22db22db22db22d
    movabs r13, 0xb13db13db13db13d
    movabs r14, 0xb14db14db14db14d
    movabs r15, 0xb15db15db15db15d
    movabs rbp, 0xb05bb05bb05bb05b
    movabs r8, 0xb08bb08bb08bb08b
    movabs r9, 0xb09bb09bb09bb09b
    movabs r10, 0xb10bb10bb10bb10b
    movabs r11, 0xb11bb11bb11bb11b
    movabs rdx, 0xb02bb02bb02bb02b
    movabs rbx, 0xb03bb03bb03bb03b
    movdqu xmm0, [rdi]
    fld qword ptr [rdi + 16]
    ldmxcsr [rdi + 24]
    mov eax, 5
    int 0x82
    mov ecx, 24000000
5:
    dec ecx
    jnz 5b
    mov eax, 6
    int 0x82
    mov ebx, 0
    mov eax, 4
    int 0x82
    test eax, eax
    jz 7f
    mov ebx, 1
    mov eax, 4
    int 0x82
7:
    movdqu [rdi + 32], xmm0
    fstp qword ptr [rdi + 48]
    movabs rax, 0xb22db22db22db22d
    cmp r12, rax
    jne 8f
    mov eax, 3
    int 0x82
8:
    mov eax, 0xff
    int 0x82
    ud2
.global m03_user_b_end
m03_user_b_end:

.global m03_user_a_idle_start
m03_user_a_idle_start:
    movabs r12, 0xa11ca11ca11ca11c
    movdqu xmm0, [rdi]
    fld qword ptr [rdi + 16]
    ldmxcsr [rdi + 24]
    mov eax, 1
    int 0x82
    movdqu [rdi + 32], xmm0
    fstp qword ptr [rdi + 48]
    movabs rax, 0xa11ca11ca11ca11c
    cmp r12, rax
    jne 9f
    mov eax, 3
    int 0x82
9:
    mov eax, 0xff
    int 0x82
    ud2
.global m03_user_a_idle_end
m03_user_a_idle_end:

.global m03_user_b_idle_start
m03_user_b_idle_start:
    movabs r12, 0xb22db22db22db22d
    movdqu xmm0, [rdi]
    fld qword ptr [rdi + 16]
    ldmxcsr [rdi + 24]
    mov ebx, 0
    mov eax, 4
    int 0x82
    movdqu [rdi + 32], xmm0
    fstp qword ptr [rdi + 48]
    movabs rax, 0xb22db22db22db22d
    cmp r12, rax
    jne 8f
    mov eax, 3
    int 0x82
8:
    mov eax, 0xff
    int 0x82
    ud2
.global m03_user_b_idle_end
m03_user_b_idle_end:

.global m03_user_a_fault_start
m03_user_a_fault_start:
    movabs r12, 0xa11ca11ca11ca11c
    movdqu xmm0, [rdi]
    fld qword ptr [rdi + 16]
    ldmxcsr [rdi + 24]
    mov ecx, 96000000
10:
    dec ecx
    jnz 10b
    movdqu [rdi + 32], xmm0
    fstp qword ptr [rdi + 48]
    mov eax, 3
    int 0x82
    ud2
.global m03_user_a_fault_end
m03_user_a_fault_end:

.global m03_user_b_fault_start
m03_user_b_fault_start:
    movabs r12, 0xb22db22db22db22d
    movdqu xmm0, [rdi]
    fld qword ptr [rdi + 16]
    ldmxcsr [rdi + 24]
    mov ecx, 8000000
11:
    dec ecx
    jnz 11b
    movdqu [rdi + 32], xmm0
    fstp qword ptr [rdi + 48]
    mov qword ptr [rsi], 1
    ud2
.global m03_user_b_fault_end
m03_user_b_fault_end:

.global m04_peer_start
m04_peer_start:
    mov eax, 5
    int 0x82
    mov ecx, 4000000
1:
    dec ecx
    jnz 1b
    mov eax, 7
    int 0x82
    ud2
.global m04_peer_end
m04_peer_end:
"#
);
