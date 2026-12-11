//! Feature-local GUI-20 privileged-instruction mediation for the R11 specimen.
//! This is temporary experiment machinery, not a general exception API.

use protoos_legacy_mediator::{
    DecodeError, INPUT_BYTE, Instruction, MEDIATION_BUDGET, OUTPUT_PORT, Registers, Reject, State,
    contains_span, decode,
};

use super::{r10, r11};
use r10::le32::{IMAGE_BASE, OBJECT_SLOT_BYTES, Plan};

pub const POSITIVE: u32 = 0;
pub const UNAUTHORIZED_PORT: u32 = 1;
pub const OUTSB_SUPERVISOR: u32 = 2;
pub const OUTSB_UNMAPPED: u32 = 3;
pub const REP_OUTSB: u32 = 4;
pub const UNSUPPORTED: u32 = 5;
pub const BUDGET: u32 = 6;

const USER_CODE_SELECTOR: u16 = 0x3b;
const USER_DATA_SELECTOR: u16 = 0x1b;
#[repr(C)]
struct CompatTrapFrame {
    r15: u64,
    r14: u64,
    r13: u64,
    r12: u64,
    r11: u64,
    r10: u64,
    r9: u64,
    r8: u64,
    rdi: u64,
    rsi: u64,
    rbp: u64,
    rdx: u64,
    rcx: u64,
    rbx: u64,
    rax: u64,
    vector: u64,
    error: u64,
    rip: u64,
    cs: u64,
    rflags: u64,
    rsp: u64,
    ss: u64,
}

const _: () = {
    assert!(core::mem::size_of::<CompatTrapFrame>() == 22 * core::mem::size_of::<u64>());
    assert!(core::mem::offset_of!(CompatTrapFrame, rax) == 14 * 8);
    assert!(core::mem::offset_of!(CompatTrapFrame, vector) == 15 * 8);
    assert!(core::mem::offset_of!(CompatTrapFrame, error) == 16 * 8);
    assert!(core::mem::offset_of!(CompatTrapFrame, rip) == 17 * 8);
    assert!(core::mem::offset_of!(CompatTrapFrame, cs) == 18 * 8);
    assert!(core::mem::offset_of!(CompatTrapFrame, rflags) == 19 * 8);
    assert!(core::mem::offset_of!(CompatTrapFrame, rsp) == 20 * 8);
    assert!(core::mem::offset_of!(CompatTrapFrame, ss) == 21 * 8);
};

const FRAME_VECTOR: usize = core::mem::offset_of!(CompatTrapFrame, vector) / 8;
const FRAME_ERROR: usize = core::mem::offset_of!(CompatTrapFrame, error) / 8;
const FRAME_RIP: usize = core::mem::offset_of!(CompatTrapFrame, rip) / 8;
const FRAME_CS: usize = core::mem::offset_of!(CompatTrapFrame, cs) / 8;
const FRAME_RFLAGS: usize = core::mem::offset_of!(CompatTrapFrame, rflags) / 8;
const FRAME_RSP: usize = core::mem::offset_of!(CompatTrapFrame, rsp) / 8;
const FRAME_SS: usize = core::mem::offset_of!(CompatTrapFrame, ss) / 8;

static mut STATE: State = State::new();
static mut SCENARIO: u32 = u32::MAX;
static mut CODE_INITIALIZED: u32 = 0;
static mut DATA_SIZE: u32 = 0;
static mut LAST_RESUME_EIP: u32 = 0;
static mut EXPECTED_WITNESS: u32 = 0;
static mut RESUME_PENDING: bool = false;

#[repr(C, align(16))]
pub struct ExtendedState([u8; 512]);

const EMPTY_EXTENDED_STATE: ExtendedState = ExtendedState([0; 512]);

#[unsafe(no_mangle)]
pub static mut GUI20_TRAP_EXTENDED_STATE: ExtendedState = EMPTY_EXTENDED_STATE;
#[unsafe(no_mangle)]
pub static mut GUI20_KERNEL_EXTENDED_STATE: ExtendedState = EMPTY_EXTENDED_STATE;

const _: () = {
    assert!(core::mem::size_of::<ExtendedState>() == 512);
    assert!(core::mem::align_of::<ExtendedState>() == 16);
};

/// Prepare the exact M-03-proven FXSAVE state subset for this one-vCPU
/// experiment and preserve the kernel's state across terminal application exit.
pub fn prepare_extended_state() -> bool {
    let cpuid = unsafe { core::arch::x86_64::__cpuid(1) };
    let required = (1 << 24) | (1 << 25); // FXSR and SSE
    if cpuid.edx & required != required {
        crate::serial::line("GUI20|XSTATE|CPU-FEATURES|UNSUPPORTED");
        return false;
    }
    let aligned = (core::ptr::addr_of!(GUI20_KERNEL_EXTENDED_STATE) as usize & 15) == 0
        && (core::ptr::addr_of!(GUI20_TRAP_EXTENDED_STATE) as usize & 15) == 0;
    if !aligned {
        crate::serial::line("GUI20|XSTATE|ALIGNMENT|16|FAIL");
        return false;
    }
    let mut cr0: u64;
    let mut cr4: u64;
    unsafe {
        core::arch::asm!("mov {}, cr0", out(reg) cr0, options(nomem, nostack, preserves_flags));
        core::arch::asm!("mov {}, cr4", out(reg) cr4, options(nomem, nostack, preserves_flags));
        cr0 |= (1 << 1) | (1 << 5); // MP, NE
        cr0 &= !((1 << 2) | (1 << 3)); // EM=0, TS=0
        cr4 |= (1 << 9) | (1 << 10); // OSFXSR, OSXMMEXCPT
        cr4 &= !(1 << 18); // OSXSAVE remains disabled; no AVX state is enabled.
        core::arch::asm!("mov cr0, {}", in(reg) cr0, options(nostack, preserves_flags));
        core::arch::asm!("mov cr4, {}", in(reg) cr4, options(nostack, preserves_flags));
    }
    let mut actual_cr0: u64;
    let mut actual_cr4: u64;
    unsafe {
        core::arch::asm!("mov {}, cr0", out(reg) actual_cr0, options(nomem, nostack, preserves_flags));
        core::arch::asm!("mov {}, cr4", out(reg) actual_cr4, options(nomem, nostack, preserves_flags));
    }
    let configured = actual_cr0 & ((1 << 1) | (1 << 5)) == ((1 << 1) | (1 << 5))
        && actual_cr0 & ((1 << 2) | (1 << 3)) == 0
        && actual_cr4 & ((1 << 9) | (1 << 10)) == ((1 << 9) | (1 << 10))
        && actual_cr4 & (1 << 18) == 0;
    crate::serial::hex("GUI20|CPU|CPUID-FXSR-SSE|", (cpuid.edx & required) as u64);
    crate::serial::hex("GUI20|CPU|CR0|", actual_cr0);
    crate::serial::hex("GUI20|CPU|CR4|", actual_cr4);
    crate::serial::line("GUI20|CPU|XSTATE|FXSAVE64_X87_MMX_XMM_MXCSR_ONLY");
    crate::serial::line(if aligned {
        "GUI20|XSTATE|ALIGNMENT|16|PASS"
    } else {
        "GUI20|XSTATE|ALIGNMENT|FAIL"
    });
    crate::serial::line(if configured {
        "GUI20|XSTATE|FEATURE-STATE|PASS"
    } else {
        "GUI20|XSTATE|FEATURE-STATE|FAIL"
    });
    if configured {
        unsafe {
            core::arch::asm!("fxsave64 [{}]", in(reg) core::ptr::addr_of_mut!(GUI20_KERNEL_EXTENDED_STATE), options(nostack, preserves_flags));
        }
    }
    configured
}

/// Initialize a fresh protected context without exposing kernel or prior-task
/// x87/SSE contents. The destination must be 16-byte aligned and at least 512
/// bytes; the supported state is the existing FXSAVE x87/MMX/XMM/MXCSR subset.
pub unsafe fn initialize_sanitized_extended_state(destination: *mut u8) {
    let mxcsr_mask = unsafe {
        core::ptr::read_unaligned(
            core::ptr::addr_of!(GUI20_KERNEL_EXTENDED_STATE)
                .cast::<u8>()
                .add(28)
                .cast::<u32>(),
        )
    };
    let effective_mask = if mxcsr_mask == 0 {
        0x0000_ffbf
    } else {
        mxcsr_mask
    };
    unsafe {
        core::ptr::write_bytes(destination, 0, 512);
        core::ptr::write_unaligned(destination.cast::<u16>(), 0x037f);
        core::ptr::write_unaligned(destination.add(24).cast::<u32>(), 0x1f80 & effective_mask);
        core::ptr::write_unaligned(destination.add(28).cast::<u32>(), mxcsr_mask);
    }
}

pub fn start(plan: &Plan, scenario: u32) -> bool {
    if scenario > BUDGET || plan.object_count != 2 || plan.entry_address != IMAGE_BASE {
        return false;
    }
    let mut code_initialized = 0u32;
    for page in plan.pages[..plan.page_count]
        .iter()
        .filter(|page| page.object == 1)
    {
        code_initialized =
            code_initialized.max(page.object_offset.saturating_add(page.initialized_len));
    }
    if code_initialized == 0 || code_initialized > plan.objects[0].size {
        return false;
    }
    unsafe {
        core::ptr::addr_of_mut!(STATE).write_volatile(State::new());
        core::ptr::addr_of_mut!(SCENARIO).write_volatile(scenario);
        core::ptr::addr_of_mut!(CODE_INITIALIZED).write_volatile(code_initialized);
        core::ptr::addr_of_mut!(DATA_SIZE).write_volatile(plan.objects[1].size);
        core::ptr::addr_of_mut!(LAST_RESUME_EIP).write_volatile(0);
        core::ptr::addr_of_mut!(EXPECTED_WITNESS).write_volatile(0);
        core::ptr::addr_of_mut!(RESUME_PENDING).write_volatile(false);
    }
    true
}

pub fn is_active() -> bool {
    unsafe { core::ptr::addr_of!(SCENARIO).read_volatile() != u32::MAX }
}

pub fn scenario() -> u32 {
    unsafe { core::ptr::addr_of!(SCENARIO).read_volatile() }
}

pub fn code_size() -> u32 {
    unsafe { core::ptr::addr_of!(CODE_INITIALIZED).read_volatile() }
}

/// Called for every R11 exception while GUI-20 owns the specimen. `true`
/// means the exact original frame is safe to restore with `iretq`; false
/// means the terminal R11 path must regain control and clean up.
pub fn dispatch(frame: *mut u64) -> bool {
    let (vector, error, rip, cs, flags, rsp, ss) = unsafe {
        (
            read_slot(frame, FRAME_VECTOR),
            read_slot(frame, FRAME_ERROR),
            read_slot(frame, FRAME_RIP),
            read_slot(frame, FRAME_CS),
            read_slot(frame, FRAME_RFLAGS),
            read_slot(frame, FRAME_RSP),
            read_slot(frame, FRAME_SS),
        )
    };
    let mut ds: u16;
    let mut cr3: u64;
    unsafe {
        core::arch::asm!("mov {0:x}, ds", "mov {1}, cr3", out(reg) ds, out(reg) cr3,
                         options(nomem, nostack, preserves_flags));
    }
    let expected_cr3 = r11::expected_cr3();
    if !r11::active()
        || !is_active()
        || vector != 13 && vector != 132
        || (vector == 13 && error != 0)
        || (vector == 132 && error != 0)
        || cs as u16 != USER_CODE_SELECTOR
        || cs & 3 != 3
        || ss as u16 != USER_DATA_SELECTOR
        || ds != USER_DATA_SELECTOR
        || flags & 2 == 0
        || flags & (3 << 12) != 0
        || flags & (1 << 9) != 0
        || rsp < r11::stack_low() as u64
        || rsp > r11::stack_top() as u64
        || cr3 & 0x000f_ffff_ffff_f000 != expected_cr3 & 0x000f_ffff_ffff_f000
    {
        reject_marker("INVALID-PROVENANCE");
        return false;
    }

    if vector == 13 {
        crate::serial::hex("GUI20|FAULT|EIP|", rip);
        crate::serial::hex("GUI20|FAULT|VECTOR|", vector);
        crate::serial::hex("GUI20|FAULT|ERROR|", error);
        crate::serial::hex("GUI20|FAULT|CS|", cs);
        crate::serial::hex("GUI20|FAULT|CPL|", cs & 3);
        crate::serial::hex("GUI20|FAULT|CR3|", cr3);
        crate::serial::hex("GUI20|FAULT|RFLAGS|", flags);
        crate::serial::hex("GUI20|FAULT|EAX|", unsafe { read_slot(frame, 14) } as u32
            as u64);
        crate::serial::hex("GUI20|FAULT|ESI|", unsafe { read_slot(frame, 9) } as u32
            as u64);
    }

    if unsafe { core::ptr::addr_of!(RESUME_PENDING).read_volatile() } {
        let expected = unsafe { core::ptr::addr_of!(EXPECTED_WITNESS).read_volatile() };
        let witness = unsafe {
            core::ptr::read_volatile((IMAGE_BASE + OBJECT_SLOT_BYTES + 40) as *const u32)
        };
        if witness != expected {
            reject_marker("RESUME-ADDRESS-MISMATCH");
            return false;
        }
        unsafe { core::ptr::addr_of_mut!(RESUME_PENDING).write_volatile(false) };
        // This is the next application trap/completion witness after iretq;
        // it is not sampled at the immediate return instruction itself.
        crate::serial::hex("GUI20|RESUME|EIP|", rip);
        crate::serial::line("GUI20|RESUME|CPL3|PASS");
    }

    if vector == 132 {
        return false;
    }

    let scenario = scenario();
    let mut bytes = [0u8; 2];
    let first = match checked_code_byte(rip as u32) {
        Some(value) => value,
        None => {
            reject_marker("INSTRUCTION-ADDRESS");
            return false;
        }
    };
    bytes[0] = first;
    crate::serial::hex("GUI20|FAULT|BYTE-0|", first as u64);
    let len = if matches!(
        first,
        0xe4 | 0xe6 | 0xf0 | 0xf2 | 0xf3 | 0x66 | 0x67 | 0x26 | 0x2e | 0x36 | 0x3e | 0x64 | 0x65
    ) {
        match checked_code_byte((rip as u32).saturating_add(1)) {
            Some(value) => {
                bytes[1] = value;
                crate::serial::hex("GUI20|FAULT|BYTE-1|", value as u64);
                2
            }
            None => {
                reject_marker("TRUNCATED-INSTRUCTION");
                return false;
            }
        }
    } else {
        1
    };
    let (instruction, instruction_len) = match decode(&bytes[..len]) {
        Ok(value) => value,
        Err(DecodeError::Truncated) => {
            reject_marker("TRUNCATED-INSTRUCTION");
            return false;
        }
        Err(DecodeError::Unsupported) => {
            reject_marker(if first == 0xf2 || first == 0xf3 {
                "UNSUPPORTED-PREFIX"
            } else {
                "UNSUPPORTED-INSTRUCTION"
            });
            return false;
        }
    };
    if instruction_len != len {
        reject_marker("INSTRUCTION-LENGTH");
        return false;
    }

    let mut regs = Registers {
        eax: unsafe { read_slot(frame, 14) as u32 },
        edx: unsafe { read_slot(frame, 11) as u32 },
        esi: unsafe { read_slot(frame, 9) as u32 },
    };
    let source = if instruction == Instruction::Outsb {
        if flags & (1 << 10) != 0 {
            reject_marker("OUTSB-DIRECTION");
            return false;
        }
        let address = regs.esi;
        if !owned_readable_data(address) {
            reject_marker(if address < IMAGE_BASE {
                "OUTSB-SOURCE-NOT-OWNED"
            } else {
                "OUTSB-SOURCE-UNMAPPED"
            });
            return false;
        }
        Some(unsafe { core::ptr::read_volatile(address as *const u8) })
    } else {
        None
    };

    let eip_after = match (rip as u32).checked_add(instruction_len as u32) {
        Some(next)
            if next
                < IMAGE_BASE + unsafe { core::ptr::addr_of!(CODE_INITIALIZED).read_volatile() } =>
        {
            next
        }
        _ => {
            reject_marker("NEXT-EIP-OUT-OF-RANGE");
            return false;
        }
    };
    if scenario == UNAUTHORIZED_PORT && instruction != Instruction::OutDxAl {
        reject_marker("SCENARIO-INSTRUCTION-MISMATCH");
        return false;
    }

    let before = regs;
    let mut state = unsafe { core::ptr::addr_of!(STATE).read_volatile() };
    if let Err(reason) = state.apply(instruction, &mut regs, source, flags & (1 << 10) != 0) {
        unsafe { core::ptr::addr_of_mut!(STATE).write_volatile(state) };
        emit_reject(reject_reason(reason));
        return false;
    }

    unsafe {
        core::ptr::addr_of_mut!(STATE).write_volatile(state);
        write_slot(
            frame,
            14,
            (read_slot(frame, 14) & !0xff) | (regs.eax as u64 & 0xff),
        );
        write_slot(frame, 9, regs.esi as u64);
        write_slot(frame, FRAME_RIP, eip_after as u64);
        core::ptr::addr_of_mut!(LAST_RESUME_EIP).write_volatile(eip_after);
        core::ptr::addr_of_mut!(EXPECTED_WITNESS).write_volatile(state.successful as u32);
        core::ptr::addr_of_mut!(RESUME_PENDING).write_volatile(true);
    }
    crate::serial::hex("GUI20|OP|LEN|", instruction_len as u64);
    crate::serial::hex("GUI20|OP|EIP-AFTER|", eip_after as u64);
    crate::serial::hex("GUI20|OP|EAX-BEFORE|", before.eax as u64);
    crate::serial::hex("GUI20|OP|EAX-AFTER|", regs.eax as u64);
    crate::serial::hex("GUI20|OP|EDX|", regs.edx as u64);
    crate::serial::hex("GUI20|OP|ESI-BEFORE|", before.esi as u64);
    crate::serial::hex("GUI20|OP|ESI-AFTER|", regs.esi as u64);
    crate::serial::line(instruction_name(instruction));
    if matches!(
        instruction,
        Instruction::OutDxAl | Instruction::OutImmAl(_) | Instruction::Outsb
    ) {
        crate::serial::hex(
            "GUI20|DEVICE|OUTPUT-LEN|",
            state.device.output().len() as u64,
        );
    }
    if matches!(instruction, Instruction::InAlDx | Instruction::InAlImm(_)) {
        crate::serial::hex("GUI20|DEVICE|INPUT|", INPUT_BYTE as u64);
    }
    crate::serial::hex("GUI20|STATE|VIRTUAL-IF|", state.virtual_if as u64);
    crate::serial::hex("GUI20|BUDGET|SUCCESSFUL|", state.successful as u64);
    true
}

pub fn validate_completion(eax: u32) -> bool {
    let state = unsafe { core::ptr::addr_of!(STATE).read_volatile() };
    if unsafe { core::ptr::addr_of!(RESUME_PENDING).read_volatile() }
        || state.successful
            != if scenario() == BUDGET {
                MEDIATION_BUDGET
            } else {
                7
            }
        || state.rejected != 0
    {
        return false;
    }
    if unsafe { core::ptr::read_volatile((IMAGE_BASE + OBJECT_SLOT_BYTES + 40) as *const u32) }
        != state.successful as u32
    {
        return false;
    }
    let output = state.device.output();
    if scenario() == POSITIVE {
        let data = (IMAGE_BASE + OBJECT_SLOT_BYTES) as *const u8;
        let initial = unsafe { data.add(128) };
        let after = unsafe { data.add(640) };
        let snapshots_match = (0..512).all(|index| unsafe {
            core::ptr::read_volatile(initial.add(index))
                == core::ptr::read_volatile(after.add(index))
        });
        let x87_tag = unsafe { core::ptr::read_volatile(initial.add(4)) };
        let mxcsr = unsafe { core::ptr::read_volatile(initial.add(24).cast::<u32>()) };
        let xmm0 = [
            unsafe { core::ptr::read_volatile(initial.add(160).cast::<u32>()) },
            unsafe { core::ptr::read_volatile(initial.add(164).cast::<u32>()) },
            unsafe { core::ptr::read_volatile(initial.add(168).cast::<u32>()) },
            unsafe { core::ptr::read_volatile(initial.add(172).cast::<u32>()) },
        ];
        let xstate_valid = snapshots_match
            && x87_tag != 0
            && mxcsr == 0x3f80
            && xmm0 == [0x1122_3344, 0x5566_7788, 0x99aa_bbcc, 0xddee_ff00]
            && unsafe {
                core::ptr::read_volatile((IMAGE_BASE + OBJECT_SLOT_BYTES + 80) as *const u32)
            } == 0x5853_5441;
        crate::serial::line(if xstate_valid {
            "GUI20|XSTATE|X87-XMM-MXCSR|PRESERVED|PASS"
        } else {
            "GUI20|XSTATE|X87-XMM-MXCSR|PRESERVED|FAIL"
        });
        eax == 42
            && xstate_valid
            && output == [0x41, 0x42, 17]
            && state.virtual_if
            && unsafe {
                core::ptr::read_volatile((IMAGE_BASE + OBJECT_SLOT_BYTES + 16) as *const u32)
            } == 42
            && unsafe {
                core::ptr::read_volatile((IMAGE_BASE + OBJECT_SLOT_BYTES + 48) as *const u32)
            } == 0x1122_3345
            && unsafe {
                core::ptr::read_volatile((IMAGE_BASE + OBJECT_SLOT_BYTES + 52) as *const u32)
            } == 0x5566_7788
            && unsafe {
                core::ptr::read_volatile((IMAGE_BASE + OBJECT_SLOT_BYTES + 56) as *const u32)
            } == 0x1357_2468
            && unsafe {
                core::ptr::read_volatile((IMAGE_BASE + OBJECT_SLOT_BYTES + 60) as *const u32)
            } == 0x2468_1357
            && unsafe {
                core::ptr::read_volatile((IMAGE_BASE + OBJECT_SLOT_BYTES + 64) as *const u32)
            } == OUTPUT_PORT as u32
            && unsafe {
                core::ptr::read_volatile((IMAGE_BASE + OBJECT_SLOT_BYTES + 68) as *const u32)
            } == IMAGE_BASE + OBJECT_SLOT_BYTES + 9
            && unsafe {
                core::ptr::read_volatile((IMAGE_BASE + OBJECT_SLOT_BYTES + 72) as *const u32)
            } == 0x7654_325a
            && unsafe {
                core::ptr::read_volatile((IMAGE_BASE + OBJECT_SLOT_BYTES + 76) as *const u32)
            } == 0xcafe_babe
    } else {
        false
    }
}

pub fn validate_rejection(vector: u64, error: u64) -> bool {
    let scenario = scenario();
    if vector != 13 || error != 0 || unsafe { core::ptr::addr_of!(RESUME_PENDING).read_volatile() }
    {
        return false;
    }
    let state = unsafe { core::ptr::addr_of!(STATE).read_volatile() };
    let expected = match scenario {
        UNAUTHORIZED_PORT => 1,
        OUTSB_SUPERVISOR | OUTSB_UNMAPPED | REP_OUTSB | UNSUPPORTED | BUDGET => 1,
        _ => 0,
    };
    state.rejected == expected
        && state.successful
            == if scenario == BUDGET {
                MEDIATION_BUDGET
            } else {
                0
            }
        && (scenario != OUTSB_SUPERVISOR && scenario != OUTSB_UNMAPPED
            || state.device.output().is_empty())
}

pub fn emit_result(eax: u32) {
    let state = unsafe { core::ptr::addr_of!(STATE).read_volatile() };
    crate::serial::hex("GUI20|RESULT|EAX|", eax as u64);
    crate::serial::hex("GUI20|RESULT|VIRTUAL-IF|", state.virtual_if as u64);
    crate::serial::hex("GUI20|RESULT|OPS-SUCCESS|", state.successful as u64);
    crate::serial::hex("GUI20|RESULT|OPS-REJECTED|", state.rejected as u64);
    crate::serial::hex(
        "GUI20|RESULT|OUTPUT-LEN|",
        state.device.output().len() as u64,
    );
    for (label, offset) in [
        ("EBX", 48u32),
        ("ECX", 52),
        ("EBP", 56),
        ("EDI", 60),
        ("EDX", 64),
        ("ESI", 68),
        ("EAX-IN", 72),
        ("STACK-WITNESS", 76),
    ] {
        let prefix = match label {
            "EBX" => "GUI20|RESULT|REG-EBX|",
            "ECX" => "GUI20|RESULT|REG-ECX|",
            "EBP" => "GUI20|RESULT|REG-EBP|",
            "EDI" => "GUI20|RESULT|REG-EDI|",
            "EDX" => "GUI20|RESULT|REG-EDX|",
            "ESI" => "GUI20|RESULT|REG-ESI|",
            "EAX-IN" => "GUI20|RESULT|REG-EAX-IN|",
            _ => "GUI20|RESULT|STACK-WITNESS|",
        };
        crate::serial::hex(prefix, unsafe {
            core::ptr::read_volatile((IMAGE_BASE + OBJECT_SLOT_BYTES + offset) as *const u32) as u64
        });
    }
    for (index, byte) in state.device.output().iter().enumerate() {
        crate::serial::hex(
            if index == 0 {
                "GUI20|RESULT|OUTPUT-0|"
            } else if index == 1 {
                "GUI20|RESULT|OUTPUT-1|"
            } else {
                "GUI20|RESULT|OUTPUT-2|"
            },
            *byte as u64,
        );
    }
    crate::serial::line("GUI20|RESULT|PASS");
}

pub fn emit_rejection_state() {
    let state = unsafe { core::ptr::addr_of!(STATE).read_volatile() };
    crate::serial::hex("GUI20|REJECT|OPS-SUCCESS|", state.successful as u64);
    crate::serial::hex("GUI20|REJECT|OPS-REJECTED|", state.rejected as u64);
    crate::serial::hex(
        "GUI20|REJECT|OUTPUT-LEN|",
        state.device.output().len() as u64,
    );
    crate::serial::hex("GUI20|REJECT|VIRTUAL-IF|", state.virtual_if as u64);
}

fn checked_code_byte(address: u32) -> Option<u8> {
    let end =
        IMAGE_BASE.checked_add(unsafe { core::ptr::addr_of!(CODE_INITIALIZED).read_volatile() })?;
    if address < IMAGE_BASE || address >= end {
        return None;
    }
    let pte = r10::r11_leaf_pte(address);
    if pte & (1 | 4 | (1 << 63)) != (1 | 4) {
        return None;
    }
    Some(unsafe { core::ptr::read_volatile(address as *const u8) })
}

fn owned_readable_data(address: u32) -> bool {
    let start = IMAGE_BASE + OBJECT_SLOT_BYTES;
    let size = unsafe { core::ptr::addr_of!(DATA_SIZE).read_volatile() };
    if !contains_span(start, size, address, 1) {
        return false;
    }
    let pte = r10::r11_leaf_pte(address);
    pte & (1 | 4 | (1 << 63)) == (1 | 4 | (1 << 63))
}

fn reject_reason(reason: Reject) -> &'static str {
    match reason {
        Reject::UnauthorizedPort => "UNAUTHORIZED-PORT",
        Reject::OutputFull => "OUTPUT-FULL",
        Reject::DirectionFlagSet => "OUTSB-DIRECTION",
        Reject::MissingSource => "OUTSB-SOURCE-NOT-OWNED",
        Reject::BudgetExhausted => "BUDGET-EXHAUSTED",
    }
}

fn reject_marker(reason: &'static str) {
    let mut state = unsafe { core::ptr::addr_of!(STATE).read_volatile() };
    state.rejected = state.rejected.saturating_add(1);
    unsafe { core::ptr::addr_of_mut!(STATE).write_volatile(state) };
    emit_reject(reason);
}

fn emit_reject(reason: &'static str) {
    crate::serial::line("GUI20|REJECT|BEGIN");
    crate::serial::line(match reason {
        "UNAUTHORIZED-PORT" => "GUI20|REJECT|UNAUTHORIZED-PORT",
        "OUTSB-SOURCE-NOT-OWNED" => "GUI20|REJECT|OUTSB-SOURCE-NOT-OWNED",
        "OUTSB-SOURCE-UNMAPPED" => "GUI20|REJECT|OUTSB-SOURCE-UNMAPPED",
        "UNSUPPORTED-PREFIX" => "GUI20|REJECT|UNSUPPORTED-PREFIX",
        "UNSUPPORTED-INSTRUCTION" => "GUI20|REJECT|UNSUPPORTED-INSTRUCTION",
        "BUDGET-EXHAUSTED" => "GUI20|REJECT|BUDGET-EXHAUSTED",
        "INVALID-PROVENANCE" => "GUI20|REJECT|INVALID-PROVENANCE",
        "TRUNCATED-INSTRUCTION" => "GUI20|REJECT|TRUNCATED-INSTRUCTION",
        "NEXT-EIP-OUT-OF-RANGE" => "GUI20|REJECT|NEXT-EIP-OUT-OF-RANGE",
        "OUTSB-DIRECTION" => "GUI20|REJECT|OUTSB-DIRECTION",
        "OUTPUT-FULL" => "GUI20|REJECT|OUTPUT-FULL",
        "RESUME-ADDRESS-MISMATCH" => "GUI20|REJECT|RESUME-WITNESS-MISMATCH",
        _ => "GUI20|REJECT|OTHER",
    });
}

fn instruction_name(instruction: Instruction) -> &'static str {
    match instruction {
        Instruction::Cli => "GUI20|OP|CLI|APPLIED",
        Instruction::Sti => "GUI20|OP|STI|APPLIED",
        Instruction::OutImmAl(_) => "GUI20|OP|OUT-IMM-AL|APPLIED",
        Instruction::OutDxAl => "GUI20|OP|OUT-DX-AL|APPLIED",
        Instruction::InAlImm(_) => "GUI20|OP|IN-AL-IMM|APPLIED",
        Instruction::InAlDx => "GUI20|OP|IN-AL-DX|APPLIED",
        Instruction::Outsb => "GUI20|OP|OUTSB|APPLIED",
    }
}

unsafe fn read_slot(frame: *mut u64, index: usize) -> u64 {
    unsafe { frame.add(index).read_volatile() }
}

unsafe fn write_slot(frame: *mut u64, index: usize, value: u64) {
    unsafe { frame.add(index).write_volatile(value) }
}
