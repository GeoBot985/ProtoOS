//! Feature-local protected-mode DOS service experiment. No public DOS ABI.

use protoos_gui21_model::{
    Budget, DosError, HandleTable, MAX_READ, Region, SERVICE_BUDGET, SpanError, set_carry,
    validate_83_path, validate_span,
};

use super::r10::le32::{IMAGE_BASE, OBJECT_SLOT_BYTES, Plan};
use super::{fat_ramdisk, r10, r11};

pub const POSITIVE: u32 = 0;
pub const RECOVERABLE_ERRORS: u32 = 1;
pub const INVALID_MEMORY: u32 = 2;
pub const BOUNDS_AND_HANDLES: u32 = 3;
pub const CROSS_PAGE: u32 = 4;
pub const UNAUTHORIZED_INT: u32 = 5;
pub const BUDGET_EXHAUSTION: u32 = 6;

const DOS_VERSION_AX: u16 = 0x1606; // AL=6, AH=22 (DOS 6.22 response only).
const MAX_STRING: usize = 256;
const USER_CODE_SELECTOR: u16 = 0x3b;
const USER_DATA_SELECTOR: u16 = 0x1b;
const DOS_ERR_INVALID_FUNCTION: u16 = DosError::InvalidFunction as u16;
const DOS_ERR_FILE_NOT_FOUND: u16 = DosError::FileNotFound as u16;
const DOS_ERR_TOO_MANY_OPEN_FILES: u16 = DosError::TooManyOpenFiles as u16;
const DOS_ERR_ACCESS_DENIED: u16 = DosError::AccessDenied as u16;
const DOS_ERR_INVALID_HANDLE: u16 = DosError::InvalidHandle as u16;
const DOS_ERR_INVALID_DATA: u16 = DosError::InvalidData as u16;
const XSTATE_WITNESS: u32 = 0x5832_3150;
const GPR_WITNESS: u32 = 0x4750_5231;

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

const RDX: usize = core::mem::offset_of!(CompatTrapFrame, rdx) / 8;
const RCX: usize = core::mem::offset_of!(CompatTrapFrame, rcx) / 8;
const RBX: usize = core::mem::offset_of!(CompatTrapFrame, rbx) / 8;
const RAX: usize = core::mem::offset_of!(CompatTrapFrame, rax) / 8;
const VECTOR: usize = core::mem::offset_of!(CompatTrapFrame, vector) / 8;
const ERROR: usize = core::mem::offset_of!(CompatTrapFrame, error) / 8;
const RIP: usize = core::mem::offset_of!(CompatTrapFrame, rip) / 8;
const CS: usize = core::mem::offset_of!(CompatTrapFrame, cs) / 8;
const RFLAGS: usize = core::mem::offset_of!(CompatTrapFrame, rflags) / 8;
const RSP: usize = core::mem::offset_of!(CompatTrapFrame, rsp) / 8;
const SS: usize = core::mem::offset_of!(CompatTrapFrame, ss) / 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum TerminalKind {
    None,
    DosExit,
    UnauthorizedInterrupt,
    BudgetExhaustion,
    InvalidExecutionState,
}

struct State {
    active: bool,
    scenario: u32,
    data_size: u32,
    owner_cr3: u64,
    calls: Budget,
    handles: HandleTable,
    storage_observed: bool,
    terminated: bool,
    exit_code: u8,
    terminal_kind: TerminalKind,
}

impl State {
    const fn new() -> Self {
        Self {
            active: false,
            scenario: u32::MAX,
            data_size: 0,
            owner_cr3: 0,
            calls: Budget::new(),
            handles: HandleTable::new(),
            storage_observed: false,
            terminated: false,
            exit_code: 0,
            terminal_kind: TerminalKind::None,
        }
    }
}

static mut STATES: [State; 2] = [State::new(), State::new()];
fn state_ptr() -> *mut State {
    unsafe {
        core::ptr::addr_of_mut!(STATES)
            .cast::<State>()
            .add(r11::active_context_id())
    }
}
fn report_storage_parser_use() {
    let state = unsafe { &mut *state_ptr() };
    if !state.storage_observed {
        state.storage_observed = true;
        crate::serial::line("GUI21|FS|SHARED-S01-PARSER|PASS");
    }
}
static mut READ_STAGING: [u8; MAX_READ] = [0; MAX_READ];
static mut STRING_STAGING: [u8; MAX_STRING] = [0; MAX_STRING];
static mut PATH_STAGING: [u8; 13] = [0; 13];

pub fn start(plan: &Plan, scenario: u32, owner_cr3: u64) -> bool {
    if scenario > BUDGET_EXHAUSTION || plan.object_count != 2 || plan.entry_address != IMAGE_BASE {
        return false;
    }
    unsafe {
        state_ptr().write(State::new());
        let state = &mut *state_ptr();
        state.active = true;
        state.scenario = scenario;
        state.data_size = plan.objects[1].size;
        state.owner_cr3 = owner_cr3;
    }
    if fat_ramdisk::gui21_ramdisk_len() != 0 {
        crate::serial::line("GUI21|FS|STORAGE-AVAILABLE");
    }
    crate::serial::hex(
        "GUI21|RESOURCE|HANDLE-TABLE-BYTES|",
        core::mem::size_of::<HandleTable>() as u64,
    );
    crate::serial::hex("GUI21|RESOURCE|READ-STAGING-BYTES|", MAX_READ as u64);
    crate::serial::hex("GUI21|RESOURCE|STRING-STAGING-BYTES|", MAX_STRING as u64);
    crate::serial::hex(
        "GUI21|RESOURCE|SERVICE-STATE-BYTES|",
        core::mem::size_of::<State>() as u64,
    );
    crate::serial::hex("GUI21|RESOURCE|SERVICE-BUDGET|", SERVICE_BUDGET as u64);
    true
}

/// Handles either the authorized software INT 21h gate (vector 33) or a
/// controlled #GP from the unrelated-interrupt negative specimen.
pub fn dispatch(frame: *mut u64) -> bool {
    let _critical = r11::resource_critical_guard();
    let (vector, error, rip, cs, flags, rsp, ss) = unsafe {
        (
            slot(frame, VECTOR),
            slot(frame, ERROR),
            slot(frame, RIP),
            slot(frame, CS),
            slot(frame, RFLAGS),
            slot(frame, RSP),
            slot(frame, SS),
        )
    };
    if r11::user_interrupts_enabled() {
        if flags & (1 << 9) == 0 {
            crate::serial::line("GUI22|PREEMPT|DOS-SERVICE|USER-IF-SET|FAIL");
            return false;
        }
        crate::serial::line("GUI22|PREEMPT|DOS-SERVICE|USER-IF-SET|PASS");
    }
    let current_cr3: u64;
    unsafe {
        core::arch::asm!("mov {}, cr3", out(reg) current_cr3, options(nomem, nostack, preserves_flags));
    }
    let state = unsafe { &mut *state_ptr() };
    if !state.active
        || state.terminated
        || state.owner_cr3 != r11::expected_cr3()
        || current_cr3 & 0x000f_ffff_ffff_f000 != state.owner_cr3 & 0x000f_ffff_ffff_f000
        || cs as u16 != USER_CODE_SELECTOR
        || cs & 3 != 3
        || ss as u16 != USER_DATA_SELECTOR
        || flags & 2 == 0
        || flags & (3 << 12) != 0
        || (flags & (1 << 9) != 0 && !r11::user_interrupts_enabled())
        || rsp < r11::stack_low() as u64
        || rsp > r11::stack_top() as u64
        || rip < IMAGE_BASE as u64
        || rip >= (IMAGE_BASE + 0x2000) as u64
    {
        crate::serial::line("GUI21|TRAP|EXECUTION-STATE|REJECTED");
        close_all(state, TerminalKind::InvalidExecutionState, 0xe1);
        return false;
    }
    crate::serial::hex("GUI21|TRAP|VECTOR|", vector);
    crate::serial::hex("GUI21|TRAP|ERROR|", error);
    crate::serial::hex("GUI21|TRAP|CS|", cs);
    crate::serial::hex("GUI21|TRAP|CPL|", cs & 3);
    crate::serial::hex("GUI21|TRAP|CR3|", current_cr3);
    crate::serial::hex("GUI21|TRAP|RETURN-EIP|", rip);
    crate::serial::hex("GUI21|TRAP|RFLAGS|", flags);

    if vector == 13 {
        if state.scenario != UNAUTHORIZED_INT {
            crate::serial::line("GUI21|TRAP|UNEXPECTED-GP|TERMINAL");
            close_all(state, TerminalKind::InvalidExecutionState, 0xe2);
        } else {
            crate::serial::line("GUI21|REJECT|UNAUTHORIZED-INT|CONTAINED|PASS");
            close_all(state, TerminalKind::UnauthorizedInterrupt, 0xe3);
        }
        return false;
    }
    if vector != 33 || error != 0 {
        crate::serial::line("GUI21|TRAP|INVALID-INT21-PROVENANCE|TERMINAL");
        close_all(state, TerminalKind::InvalidExecutionState, 0xe4);
        return false;
    }

    if !state.calls.begin() {
        state.calls.complete(false);
        crate::serial::line("GUI21|BUDGET|EXHAUSTED|CONTAINED");
        close_all(state, TerminalKind::BudgetExhaustion, 0xe5);
        return false;
    }
    let eax = unsafe { slot(frame, RAX) as u32 };
    let function = ((eax >> 8) & 0xff) as u8;
    crate::serial::hex("GUI21|CALL|NUMBER|", state.calls.calls() as u64);
    crate::serial::hex("GUI21|CALL|AH|", function as u64);
    crate::serial::hex("GUI21|CALL|EAX-IN|", eax as u64);
    crate::serial::hex(
        "GUI21|CALL|EBX-IN|",
        unsafe { slot(frame, RBX) } & 0xffff_ffff,
    );
    crate::serial::hex(
        "GUI21|CALL|ECX-IN|",
        unsafe { slot(frame, RCX) } & 0xffff_ffff,
    );
    crate::serial::hex(
        "GUI21|CALL|EDX-IN|",
        unsafe { slot(frame, RDX) } & 0xffff_ffff,
    );
    crate::serial::hex("GUI21|CALL|RESUME-EIP|", rip);

    match function {
        0x30 => {
            set_ax(frame, DOS_VERSION_AX);
            complete_success(frame);
            crate::serial::line("GUI21|SERVICE|30|DOS-VERSION|6.22-EXPERIMENTAL|PASS");
        }
        0x09 => service_display_string(frame),
        0x3d => service_open(frame),
        0x3f => service_read(frame),
        0x3e => service_close(frame),
        0x4c => {
            let exit_code = unsafe { slot(frame, RAX) as u8 };
            state.calls.complete(true);
            crate::serial::hex(
                "GUI21|CALL|EAX-OUT|",
                unsafe { slot(frame, RAX) } & 0xffff_ffff,
            );
            crate::serial::hex("GUI21|CALL|AX-OUT|", unsafe { slot(frame, RAX) } & 0xffff);
            crate::serial::hex(
                "GUI21|CALL|BX-OUT|",
                unsafe { slot(frame, RBX) } & 0xffff_ffff,
            );
            crate::serial::hex("GUI21|CALL|CF-OUT|", unsafe { slot(frame, RFLAGS) } & 1);
            crate::serial::hex("GUI21|TERM|REQUEST-EXIT-STATUS|", exit_code as u64);
            close_all(state, TerminalKind::DosExit, exit_code);
            return false;
        }
        _ => {
            state.calls.complete(false);
            dos_error(frame, DOS_ERR_INVALID_FUNCTION);
            crate::serial::line("GUI21|SERVICE|UNSUPPORTED-FUNCTION|RECOVERABLE");
        }
    }
    crate::serial::hex(
        "GUI21|CALL|EAX-OUT|",
        unsafe { slot(frame, RAX) } & 0xffff_ffff,
    );
    crate::serial::hex("GUI21|CALL|AX-OUT|", unsafe { slot(frame, RAX) } & 0xffff);
    crate::serial::hex(
        "GUI21|CALL|BX-OUT|",
        unsafe { slot(frame, RBX) } & 0xffff_ffff,
    );
    crate::serial::hex("GUI21|CALL|CF-OUT|", unsafe { slot(frame, RFLAGS) } & 1);
    true
}

fn service_display_string(frame: *mut u64) {
    let pointer = unsafe { slot(frame, RDX) as u32 };
    let mut found = None;
    for index in 0..MAX_STRING {
        let mut byte = [0u8; 1];
        if copy_from_user(pointer.wrapping_add(index as u32), 1, &mut byte).is_err() {
            complete_error(frame, DOS_ERR_ACCESS_DENIED);
            crate::serial::line("GUI21|SERVICE|09|INVALID-STRING-SPAN|ATOMIC-REJECT");
            return;
        }
        unsafe {
            core::ptr::addr_of_mut!(STRING_STAGING)
                .cast::<u8>()
                .add(index)
                .write_volatile(byte[0]);
        }
        if byte[0] == b'$' {
            found = Some(index);
            break;
        }
    }
    let Some(length) = found else {
        complete_error(frame, DOS_ERR_INVALID_DATA);
        crate::serial::line("GUI21|SERVICE|09|MISSING-TERMINATOR|ATOMIC-REJECT");
        return;
    };
    let bytes = unsafe {
        core::slice::from_raw_parts(core::ptr::addr_of!(STRING_STAGING).cast::<u8>(), length)
    };
    let Ok(text) = core::str::from_utf8(bytes) else {
        complete_error(frame, DOS_ERR_INVALID_DATA);
        crate::serial::line("GUI21|SERVICE|09|INVALID-TEXT|ATOMIC-REJECT");
        return;
    };
    crate::serial::text(text);
    crate::serial::line("");
    #[cfg(all(feature = "gui22", feature = "gui"))]
    super::r11::desktop_output_append(super::r11::active_context_id(), bytes);
    complete_success(frame);
    crate::serial::hex("GUI21|SERVICE|09|OUTPUT-BYTES|", length as u64);
    crate::serial::line("GUI21|SERVICE|09|OUTPUT|PASS");
}

fn service_open(frame: *mut u64) {
    let eax = unsafe { slot(frame, RAX) as u32 };
    let mode = eax as u8;
    if mode != 0 {
        complete_error(frame, DOS_ERR_ACCESS_DENIED);
        crate::serial::line("GUI21|SERVICE|3D|ACCESS-MODE|REJECTED");
        return;
    }
    let pointer = unsafe { slot(frame, RDX) as u32 };
    let mut length = None;
    for i in 0..=12 {
        let mut byte = [0u8; 1];
        if copy_from_user(pointer.wrapping_add(i), 1, &mut byte).is_err() {
            complete_error(frame, DOS_ERR_ACCESS_DENIED);
            crate::serial::line("GUI21|SERVICE|3D|PATH-SPAN|REJECTED");
            return;
        }
        if byte[0] == 0 {
            length = Some(i as usize);
            break;
        }
        unsafe {
            core::ptr::addr_of_mut!(PATH_STAGING)
                .cast::<u8>()
                .add(i as usize)
                .write_volatile(byte[0]);
        }
    }
    let Some(path_len) = length else {
        complete_error(frame, DOS_ERR_INVALID_DATA);
        crate::serial::line("GUI21|SERVICE|3D|PATH-UNTERMINATED|REJECTED");
        return;
    };
    let path = unsafe {
        core::slice::from_raw_parts(core::ptr::addr_of!(PATH_STAGING).cast::<u8>(), path_len)
    };
    let name = match validate_83_path(path) {
        Ok(name) => name,
        Err(_) => {
            complete_error(frame, DOS_ERR_ACCESS_DENIED);
            crate::serial::line("GUI21|SERVICE|3D|PATH-NOT-ROOT-83|REJECTED");
            return;
        }
    };
    let storage_result = fat_ramdisk::gui21_read_file_at(name.as_str(), 0, &mut []);
    report_storage_parser_use();
    let (read, file_len) = match storage_result {
        Ok(value) => value,
        Err(error) => {
            complete_error(
                frame,
                match error {
                    protoos_fat_ro::Error::NotFound => DOS_ERR_FILE_NOT_FOUND,
                    protoos_fat_ro::Error::IsDirectory | protoos_fat_ro::Error::InvalidPath => {
                        DOS_ERR_FILE_NOT_FOUND
                    }
                    _ => DOS_ERR_ACCESS_DENIED,
                },
            );
            crate::serial::line("GUI21|SERVICE|3D|FS-OPEN|RECOVERABLE-ERROR");
            crate::serial::line(error.code());
            return;
        }
    };
    if read != 0 {
        complete_error(frame, DOS_ERR_INVALID_DATA);
        return;
    }
    let table = unsafe { &mut (*state_ptr()).handles };
    let handle = match table.open(r11::expected_cr3(), name, file_len as u32) {
        Ok(handle) => handle,
        Err(_) => {
            complete_error(frame, DOS_ERR_TOO_MANY_OPEN_FILES);
            crate::serial::line("GUI21|SERVICE|3D|HANDLE-TABLE-FULL");
            return;
        }
    };
    // DOS AH=3Dh returns the file handle in AX. EBX is not a result and is
    // deliberately left unchanged. set_ax also preserves the upper EAX bits.
    set_ax(frame, handle);
    set_success(frame);
    complete_success(frame);
    crate::serial::hex("GUI21|HANDLE|OPEN|", handle as u64);
    crate::serial::hex("GUI21|HANDLE|OWNER-CR3|", r11::expected_cr3());
    crate::serial::hex("GUI21|FILE|LENGTH|", file_len);
    crate::serial::text("GUI21|FILE|NAME|");
    crate::serial::text(name.as_str());
    crate::serial::line("");
    crate::serial::line("GUI21|SERVICE|3D|READ-ONLY|PASS");
}

fn service_read(frame: *mut u64) {
    let handle_number = unsafe { slot(frame, RBX) as u16 };
    let requested = unsafe { slot(frame, RCX) as u32 } as usize;
    let destination = unsafe { slot(frame, RDX) as u32 };
    let owner = r11::expected_cr3();
    let handle = match unsafe { (*state_ptr()).handles.get(handle_number, owner) } {
        Ok(handle) => handle,
        Err(_) => {
            complete_error(frame, DOS_ERR_INVALID_HANDLE);
            crate::serial::line("GUI21|SERVICE|3F|INVALID-OR-CLOSED-HANDLE");
            return;
        }
    };
    if requested > MAX_READ {
        complete_error(frame, DOS_ERR_INVALID_DATA);
        crate::serial::hex("GUI21|SERVICE|3F|OVERSIZED-REQUEST|", requested as u64);
        return;
    }
    if requested == 0 {
        set_ax(frame, 0);
        set_success(frame);
        complete_success(frame);
        crate::serial::hex("GUI21|READ|HANDLE|", handle_number as u64);
        crate::serial::hex("GUI21|READ|REQUESTED|", requested as u64);
        crate::serial::hex("GUI21|READ|ACTUAL|", 0);
        crate::serial::hex("GUI21|READ|FILE-POSITION-BEFORE|", handle.position as u64);
        crate::serial::hex("GUI21|READ|FILE-POSITION-AFTER|", handle.position as u64);
        crate::serial::hex("GUI21|READ|DATA-FNV1A64|", fnv1a64(&[]));
        crate::serial::line("GUI21|SERVICE|3F|ZERO-LENGTH|PASS");
        return;
    }
    if validate_destination(destination, requested).is_err() {
        complete_error(frame, DOS_ERR_ACCESS_DENIED);
        crate::serial::line("GUI21|SERVICE|3F|DESTINATION-SPAN|REJECTED-ATOMIC");
        return;
    }
    let available = handle.file_len.saturating_sub(handle.position) as usize;
    let expected = requested.min(available);
    let staging = unsafe { &mut *core::ptr::addr_of_mut!(READ_STAGING) };
    let storage_result = fat_ramdisk::gui21_read_file_at(
        handle.name.as_str(),
        handle.position as u64,
        &mut staging[..requested],
    );
    report_storage_parser_use();
    let (read, file_len) = match storage_result {
        Ok((read, len)) => (read.min(requested), len),
        Err(error) => {
            complete_error(frame, DOS_ERR_ACCESS_DENIED);
            crate::serial::line("GUI21|SERVICE|3F|FILESYSTEM-READ|RECOVERABLE-ERROR");
            crate::serial::line(error.code());
            return;
        }
    };
    if file_len != handle.file_len as u64 || read != expected {
        complete_error(frame, DOS_ERR_INVALID_DATA);
        crate::serial::line("GUI21|SERVICE|3F|FILESYSTEM-LENGTH-OR-SHORT-READ|ATOMIC-REJECT");
        return;
    }
    let next = match handle.position.checked_add(read as u32) {
        Some(next) if next <= handle.file_len => next,
        _ => {
            complete_error(frame, DOS_ERR_INVALID_DATA);
            return;
        }
    };
    if read != 0 && copy_to_user(destination, unsafe { &READ_STAGING[..read] }).is_err() {
        complete_error(frame, DOS_ERR_ACCESS_DENIED);
        crate::serial::line("GUI21|SERVICE|3F|COPY-OUT|REJECTED-ATOMIC");
        return;
    }
    if unsafe {
        (*state_ptr())
            .handles
            .update_position(handle_number, owner, next)
    }
    .is_err()
    {
        crate::serial::line("GUI21|FAIL|HANDLE-POSITION-COMMIT");
        close_all(
            unsafe { &mut *state_ptr() },
            TerminalKind::InvalidExecutionState,
            0xe6,
        );
        return;
    }
    set_ax(frame, read as u16);
    set_success(frame);
    complete_success(frame);
    crate::serial::hex("GUI21|READ|HANDLE|", handle_number as u64);
    crate::serial::hex("GUI21|READ|REQUESTED|", requested as u64);
    crate::serial::hex("GUI21|READ|ACTUAL|", read as u64);
    crate::serial::hex("GUI21|READ|FILE-POSITION-BEFORE|", handle.position as u64);
    crate::serial::hex("GUI21|READ|FILE-POSITION-AFTER|", next as u64);
    crate::serial::hex(
        "GUI21|READ|DATA-FNV1A64|",
        fnv1a64(unsafe { &READ_STAGING[..read] }),
    );
    crate::serial::line("GUI21|SERVICE|3F|FAT-BACKED|PASS");
}

fn service_close(frame: *mut u64) {
    let handle = unsafe { slot(frame, RBX) as u16 };
    if unsafe { (*state_ptr()).handles.close(handle, r11::expected_cr3()) }.is_err() {
        complete_error(frame, DOS_ERR_INVALID_HANDLE);
        crate::serial::line("GUI21|SERVICE|3E|INVALID-OR-CLOSED-HANDLE");
        return;
    }
    set_ax(frame, 0);
    set_success(frame);
    complete_success(frame);
    crate::serial::hex("GUI21|HANDLE|CLOSED|", handle as u64);
}

fn complete_success(frame: *mut u64) {
    set_success(frame);
    unsafe {
        (*state_ptr()).calls.complete(true);
    }
}

fn complete_error(frame: *mut u64, error: u16) {
    dos_error(frame, error);
    unsafe {
        (*state_ptr()).calls.complete(false);
    }
}

fn set_success(frame: *mut u64) {
    set_carry_flag(frame, false);
}

fn dos_error(frame: *mut u64, error: u16) {
    set_ax(frame, error);
    set_carry_flag(frame, true);
}

fn set_carry_flag(frame: *mut u64, carry: bool) {
    let flags = unsafe { slot(frame, RFLAGS) };
    unsafe {
        put(frame, RFLAGS, set_carry(flags, carry));
    }
}

fn set_ax(frame: *mut u64, value: u16) {
    let eax = unsafe { slot(frame, RAX) };
    unsafe {
        put(frame, RAX, (eax & !0xffff) | value as u64);
    }
}

fn validate_destination(address: u32, length: usize) -> Result<(), SpanError> {
    let state = unsafe { &*state_ptr() };
    let data_start = IMAGE_BASE + OBJECT_SLOT_BYTES;
    let stack_start = r11::stack_low();
    let regions = [
        Region {
            start: data_start,
            end: data_start.saturating_add(state.data_size),
        },
        Region {
            start: stack_start,
            end: r11::stack_top(),
        },
        Region {
            start: r10::R11_DYNAMIC_BASE,
            end: r10::R11_DYNAMIC_END,
        },
    ];
    validate_span(address, length, &regions, true, |page| {
        r10::r11_leaf_pte(page)
    })
}

fn validate_source(address: u32, length: usize) -> Result<(), SpanError> {
    let state = unsafe { &*state_ptr() };
    let data_start = IMAGE_BASE + OBJECT_SLOT_BYTES;
    let regions = [
        Region {
            start: data_start,
            end: data_start.saturating_add(state.data_size),
        },
        Region {
            start: r11::stack_low(),
            end: r11::stack_top(),
        },
        Region {
            start: r10::R11_DYNAMIC_BASE,
            end: r10::R11_DYNAMIC_END,
        },
    ];
    validate_span(address, length, &regions, false, |page| {
        r10::r11_leaf_pte(page)
    })
}

fn copy_from_user(address: u32, length: usize, output: &mut [u8]) -> Result<(), SpanError> {
    if output.len() != length {
        return Err(SpanError::OutsideOwnedRange);
    }
    validate_source(address, length)?;
    if length != 0 {
        unsafe {
            core::ptr::copy_nonoverlapping(address as *const u8, output.as_mut_ptr(), length);
        }
    }
    Ok(())
}

fn copy_to_user(address: u32, input: &[u8]) -> Result<(), SpanError> {
    validate_destination(address, input.len())?;
    if !input.is_empty() {
        unsafe {
            core::ptr::copy_nonoverlapping(input.as_ptr(), address as *mut u8, input.len());
        }
    }
    Ok(())
}

fn fnv1a64(data: &[u8]) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for &byte in data {
        hash = (hash ^ byte as u64).wrapping_mul(0x100000001b3);
    }
    hash
}

fn close_all(state: &mut State, kind: TerminalKind, exit_code: u8) {
    let open = state.handles.open_count();
    let closed = state.handles.close_all(state.owner_cr3);
    state.active = false;
    state.terminated = true;
    state.exit_code = exit_code;
    state.terminal_kind = kind;
    crate::serial::hex("GUI21|HANDLE|AUTO-CLOSED|", closed as u64);
    crate::serial::hex("GUI21|HANDLE|OPEN-BEFORE-TERMINAL|", open as u64);
    crate::serial::hex(
        "GUI21|HANDLE|HIGH-WATER|",
        state.handles.high_water() as u64,
    );
    crate::serial::hex("GUI21|BUDGET|CALLS|", state.calls.calls() as u64);
    crate::serial::hex("GUI21|BUDGET|SUCCEEDED|", state.calls.succeeded() as u64);
    crate::serial::hex("GUI21|BUDGET|REJECTED|", state.calls.rejected() as u64);
    crate::serial::line("GUI21|CLEANUP|APPLICATION-HANDLES|PASS");
}

#[cfg(feature = "gui22")]
pub fn terminate_for_kernel() -> bool {
    let state = unsafe { &mut *state_ptr() };
    if !state.active || state.terminated {
        return false;
    }
    close_all(state, TerminalKind::InvalidExecutionState, 0xe7);
    state.handles.open_count() == 0 && state.terminated && !state.active
}

pub fn validate_terminal(vector: u64, error: u64, eax: u32) -> bool {
    let state = unsafe { &*state_ptr() };
    let valid = match state.terminal_kind {
        TerminalKind::DosExit => vector == 33 && error == 0 && (eax as u8) == state.exit_code,
        TerminalKind::UnauthorizedInterrupt => {
            // #GP from INT 30h with the default DPL0 IDT gate carries the
            // IDT selector error code (vector * 8 | IDT bit).
            vector == 13 && error == (0x30 * 8 | 2) && state.scenario == UNAUTHORIZED_INT
        }
        TerminalKind::BudgetExhaustion => {
            vector == 33 && error == 0 && state.scenario == BUDGET_EXHAUSTION
        }
        TerminalKind::InvalidExecutionState => false,
        TerminalKind::None => false,
    };
    if !state.terminated || state.active || state.handles.open_count() != 0 || !valid {
        crate::serial::line("GUI21|TERM|VALIDATION|FAIL");
        return false;
    }
    #[cfg(feature = "gui21-test")]
    if state.scenario == POSITIVE {
        if state.data_size < 2048 {
            crate::serial::line("GUI21|XSTATE|SNAPSHOT-BOUNDS|FAIL");
            return false;
        }
        let data = (IMAGE_BASE + OBJECT_SLOT_BYTES) as *const u8;
        let xstate = unsafe { data.add(1024) };
        let witness = unsafe { core::ptr::read_volatile(data.add(40).cast::<u32>()) };
        let gpr_witness = unsafe { core::ptr::read_volatile(data.add(44).cast::<u32>()) };
        let empty_witness = unsafe { core::ptr::read_volatile(data.add(48).cast::<u32>()) };
        let x87_tag = unsafe { core::ptr::read_volatile(xstate.add(4)) };
        let mxcsr = unsafe { core::ptr::read_volatile(xstate.add(24).cast::<u32>()) };
        let xmm0 = [
            unsafe { core::ptr::read_volatile(xstate.add(160).cast::<u32>()) },
            unsafe { core::ptr::read_volatile(xstate.add(164).cast::<u32>()) },
            unsafe { core::ptr::read_volatile(xstate.add(168).cast::<u32>()) },
            unsafe { core::ptr::read_volatile(xstate.add(172).cast::<u32>()) },
        ];
        if witness != XSTATE_WITNESS
            || gpr_witness != GPR_WITNESS
            || empty_witness != 0x454d_5054
            || x87_tag == 0
            || mxcsr != 0x3f80
            || xmm0 != [0x1122_3344, 0x5566_7788, 0x99aa_bbcc, 0xddee_ff00]
        {
            crate::serial::line("GUI21|XSTATE|APPLICATION-COMPARISON|FAIL");
            return false;
        }
        // The app writes these markers only after its bytewise x87/XMM/MXCSR
        // snapshot and GPR comparisons pass. R11 validates them and the saved
        // snapshot contents before publishing success.
        crate::serial::hex("GUI21|XSTATE|EXPECTED-MXCSR|", mxcsr as u64);
        crate::serial::line("GUI21|XSTATE|X87-XMM-MXCSR-GPRS|KERNEL-WITNESSED|PASS");
        crate::serial::line("GUI21|EMPTY|ZERO-READ-DESTINATION-UNCHANGED|KERNEL-WITNESSED|PASS");
    }
    crate::serial::hex("GUI21|TERM|VECTOR|", vector);
    crate::serial::hex("GUI21|TERM|ERROR|", error);
    crate::serial::hex("GUI21|TERM|EXIT-STATUS|", state.exit_code as u64);
    crate::serial::line("GUI21|TERM|VALIDATION|PASS");
    true
}

/// Reclaim DOS task resources after a GUI-22 protection fault. A fault may
/// happen at any point, including while one or more DOS files are open.
pub fn validate_gui22_fault() -> bool {
    let state = unsafe { &mut *state_ptr() };
    if !state.active {
        return false;
    }
    let open = state.handles.open_count();
    close_all(state, TerminalKind::InvalidExecutionState, 0xe6);
    crate::serial::hex("GUI21|HANDLE|ABNORMAL-AUTO-CLOSED|", open as u64);
    crate::serial::line("GUI21|CLEANUP|ABNORMAL-EXIT|PASS");
    state.handles.open_count() == 0 && state.terminated
}

unsafe fn slot(frame: *mut u64, index: usize) -> u64 {
    unsafe { frame.add(index).read_volatile() }
}
unsafe fn put(frame: *mut u64, index: usize, value: u64) {
    unsafe {
        frame.add(index).write_volatile(value);
    }
}
