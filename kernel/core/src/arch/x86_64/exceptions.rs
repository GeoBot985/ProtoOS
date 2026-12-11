//! Minimal x86-64 GDT, TSS, IDT and exception diagnostics for M-01.
use core::arch::{asm, global_asm};

const KERNEL_CODE: u64 = 0x00af_9a00_0000_ffff;
const KERNEL_DATA: u64 = 0x00cf_9200_0000_ffff;
const USER_DATA: u64 = 0x00cf_f200_0000_ffff;
const USER_CODE: u64 = 0x00af_fa00_0000_ffff;
#[cfg(feature = "r2")]
const R2_COMPAT_CODE: u64 = 0x00cf_fa00_0000_ffff;
const TSS_TYPE_PRESENT: u64 = 0x89 << 40;
const USER_RETURN_MAGIC: u64 = 0x4d30_3055_5345_52;
const USER_FAULT_MAGIC: u64 = 0x4d30_3046_4155_4c54;

#[unsafe(no_mangle)]
static mut M01_ACTIVE_KERNEL_RSP: u64 = 0;
static mut ACTIVE_USER_CONTEXT: u8 = 0;
static mut ACTIVE_TEST_ID: u8 = 0;
static mut ACTIVE_PROBE_ID: u8 = 0;
static mut EXPECTED_FAULT_ADDRESS: u64 = 0;
static mut EXPECTED_FAULT_ERROR: u64 = 0;
static mut LAST_OUTCOME: u8 = 0;
static mut LAST_FAULT_VECTOR: u64 = 0;
static mut LAST_FAULT_CPL: u64 = 0;
static mut LAST_FAULT_ADDRESS: u64 = 0;
static mut LAST_FAULT_ERROR: u64 = 0;

#[unsafe(no_mangle)]
pub static mut M03_ACTIVE: u8 = 0;
#[unsafe(no_mangle)]
pub static mut M03_ACTIVE_KERNEL_RSP: u64 = 0;
#[unsafe(no_mangle)]
pub static mut M03_IDLE_RSP: u64 = 0;
#[cfg(feature = "r2")]
#[unsafe(no_mangle)]
pub static mut R2_SAVED_DS: u16 = 0;
#[cfg(feature = "r2")]
#[unsafe(no_mangle)]
pub static mut R2_SAVED_ES: u16 = 0;
#[cfg(feature = "r2")]
#[unsafe(no_mangle)]
pub static mut R2_SAVED_SS: u16 = 0;
#[cfg(feature = "r2")]
#[unsafe(no_mangle)]
pub static mut R2_SAVED_RFLAGS: u64 = 0;
#[cfg(feature = "r2")]
#[unsafe(no_mangle)]
pub static mut R2_RESTORED_RFLAGS: u64 = 0;
#[unsafe(no_mangle)]
pub static mut R2_SWITCH_FRAME: u64 = 0;
#[unsafe(no_mangle)]
pub static mut R2_SWITCH_XSTATE: u64 = 0;
#[unsafe(no_mangle)]
pub static mut R2_SWITCH_SEGMENTS: u64 = 0;

#[derive(Clone, Copy)]
pub struct UserOutcome {
    pub completed: bool,
    pub vector: u64,
    pub cpl: u64,
    pub address: u64,
    pub error: u64,
}

#[repr(C, packed)]
struct Tss {
    reserved0: u32,
    rsp0: u64,
    rsp1: u64,
    rsp2: u64,
    reserved1: u64,
    ist: [u64; 7],
    reserved2: u64,
    reserved3: u16,
    iomap_base: u16,
}

impl Tss {
    const fn new() -> Self {
        Self {
            reserved0: 0,
            rsp0: 0,
            rsp1: 0,
            rsp2: 0,
            reserved1: 0,
            ist: [0; 7],
            reserved2: 0,
            reserved3: 0,
            iomap_base: core::mem::size_of::<Self>() as u16,
        }
    }
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct Gate {
    offset_low: u16,
    selector: u16,
    ist: u8,
    attributes: u8,
    offset_mid: u16,
    offset_high: u32,
    reserved: u32,
}

impl Gate {
    const fn missing() -> Self {
        Self {
            offset_low: 0,
            selector: 0,
            ist: 0,
            attributes: 0,
            offset_mid: 0,
            offset_high: 0,
            reserved: 0,
        }
    }

    fn interrupt(handler: u64, ist: u8) -> Self {
        Self {
            offset_low: handler as u16,
            selector: 0x08,
            ist: ist & 7,
            attributes: 0x8e,
            offset_mid: (handler >> 16) as u16,
            offset_high: (handler >> 32) as u32,
            reserved: 0,
        }
    }
}

#[repr(C, packed)]
struct DescriptorPointer {
    limit: u16,
    base: u64,
}

#[repr(C, align(16))]
struct Stack([u8; 16 * 1024]);

static mut GDT: [u64; 12] = [0; 12];
#[cfg(feature = "gui22")]
static mut GUI22_LDTS: [[u64; 16]; 2] = [[0; 16]; 2];
static mut TSS: Tss = Tss::new();
static mut IDT: [Gate; 256] = [Gate::missing(); 256];
static mut RING0_STACK: Stack = Stack([0; 16 * 1024]);
#[cfg(feature = "gui22")]
static mut GUI22_KERNEL_STACKS: [Stack; 2] = [const { Stack([0; 16 * 1024]) }; 2];
static mut DOUBLE_FAULT_STACK: Stack = Stack([0; 16 * 1024]);
static mut NMI_STACK: Stack = Stack([0; 16 * 1024]);
static mut EXPECTING_PAGE_FAULT: bool = false;
static mut S01_EXPECTING_PAGE_FAULT: bool = false;
static mut S01_EXPECTED_ADDRESS: u64 = 0;
static mut S01_EXPECTED_ERROR: u64 = 0;
static mut S01_FAULT_RECOVERY: u8 = 0;
static mut S01_FAULT_OBSERVED: bool = false;

unsafe extern "C" {
    fn m01_load_gdt(pointer: *const DescriptorPointer);
    fn m01_isr0();
    fn m01_isr1();
    fn m01_isr2();
    fn m01_isr3();
    fn m01_isr4();
    fn m01_isr5();
    fn m01_isr6();
    fn m01_isr7();
    fn m01_isr8();
    fn m01_isr9();
    fn m01_isr10();
    fn m01_isr11();
    fn m01_isr12();
    fn m01_isr13();
    fn m01_isr14();
    fn m01_isr15();
    fn m01_isr16();
    fn m01_isr17();
    fn m01_isr18();
    fn m01_isr19();
    fn m01_isr20();
    fn m01_isr21();
    fn m01_isr22();
    fn m01_isr23();
    fn m01_isr24();
    fn m01_isr25();
    fn m01_isr26();
    fn m01_isr27();
    fn m01_isr28();
    fn m01_isr29();
    fn m01_isr30();
    fn m01_isr31();
    fn m01_isr32();
    fn m01_isr128();
    fn m01_isr129();
    fn m01_isr130();
    fn m01_isr131();
    #[cfg(feature = "gui")]
    fn gui_irq0();
    #[cfg(feature = "gui")]
    fn gui_irq1();
    #[cfg(feature = "gui")]
    fn gui_irq12();
    fn m01_privileged_pf_probe();
    fn m01_privileged_pf_recover();
    fn s01_privileged_write_probe(address: u64);
    fn s01_privileged_write_recover();
    fn s01_privileged_fetch_probe(address: u64);
    fn s01_privileged_fetch_recover();
    fn m01_enter_user(entry: u64, stack: u64);
    #[cfg(feature = "r2")]
    fn r2_enter_compat32(entry: u32, stack: u32, selector: u16);
    #[cfg(feature = "gui22")]
    fn r2_enter_compat32_flags(
        entry: u32,
        stack: u32,
        selector: u16,
        flags: u64,
        xstate: *const u8,
    );
    #[cfg(feature = "r2")]
    fn r2_resume_compat32(frame: *const u64, xstate: *const u8, segments: *const u16);
    #[cfg(feature = "gui22")]
    fn r2_switch_compat32();
    #[cfg(feature = "r2")]
    fn r2_isr13();
    #[cfg(feature = "r2")]
    fn r2_isr14();
    #[cfg(feature = "gui22")]
    fn r2_isr32();
    #[cfg(feature = "r2")]
    fn r2_isr132();
    #[cfg(feature = "gui22")]
    fn r2_isr130();
    #[cfg(feature = "r2")]
    fn r2_isr33();
    #[cfg(feature = "gui22")]
    fn r2_isr49();
    fn m03_enter_tasks(
        frame: *mut crate::arch::x86_64::m03::TrapFrame,
        xstate: *const u8,
        idle_rsp: u64,
    );
}

#[cfg(feature = "r2")]
global_asm!(
    r#"
.macro R2_ISR_ERR n
.global r2_isr\n
r2_isr\n:
    push \n
    jmp r2_exception_common
.endm
.macro R2_ISR_NOERR n
.global r2_isr\n
r2_isr\n:
    push 0
    push \n
    jmp r2_exception_common
.endm
R2_ISR_ERR 14
R2_ISR_ERR 13
R2_ISR_NOERR 132
R2_ISR_NOERR 33
R2_ISR_NOERR 32

.global r2_exception_common
r2_exception_common:
    cld
    push rax
    push rbx
    push rcx
    push rdx
    push rbp
    push rsi
    push rdi
    push r8
    push r9
    push r10
    push r11
    push r12
    push r13
    push r14
    push r15
    mov r12, rsp
    mov rdi, rsp
    and rsp, -16
    .if {gui20_xstate}
        fxsave64 [rip + GUI20_TRAP_EXTENDED_STATE]
    .endif
    call r2_exception_dispatch
    cmp rax, 1
    je .Lr2_resume_compat
    cmp rax, 2
    je .Lr2_yield_to_kernel
    cmp rax, 3
    je .Lr2_switch_compat
    cmp rax, 4
    je .Lr2_irq_return
    .if {gui20_xstate}
        fxrstor64 [rip + GUI20_KERNEL_EXTENDED_STATE]
    .endif
    mov rsp, qword ptr [rip + R2_ACTIVE_KERNEL_RSP]
    push qword ptr [rip + R2_SAVED_RFLAGS]
    popfq
    pushfq
    pop rax
    mov qword ptr [rip + R2_RESTORED_RFLAGS], rax
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbx
    pop rbp
    mov ax, word ptr [rip + R2_SAVED_DS]
    mov ds, ax
    mov ax, word ptr [rip + R2_SAVED_ES]
    mov es, ax
    ret
.Lr2_yield_to_kernel:
    .if {gui20_xstate}
        fxrstor64 [rip + GUI20_KERNEL_EXTENDED_STATE]
    .endif
    mov rsp, qword ptr [rip + R2_ACTIVE_KERNEL_RSP]
    push qword ptr [rip + R2_SAVED_RFLAGS]
    popfq
    pushfq
    pop rax
    mov qword ptr [rip + R2_RESTORED_RFLAGS], rax
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbx
    pop rbp
    mov ax, word ptr [rip + R2_SAVED_DS]
    mov ds, ax
    mov ax, word ptr [rip + R2_SAVED_ES]
    mov es, ax
    ret
.Lr2_switch_compat:
    jmp r2_switch_compat32
.Lr2_irq_return:
    .if {gui20_xstate}
        fxrstor64 [rip + GUI20_KERNEL_EXTENDED_STATE]
    .endif
    mov rsp, r12
    pop r15
    pop r14
    pop r13
    pop r12
    pop r11
    pop r10
    pop r9
    pop r8
    pop rdi
    pop rsi
    pop rbp
    pop rdx
    pop rcx
    pop rbx
    pop rax
    add rsp, 16
    iretq
.Lr2_resume_compat:
    .if {gui20_xstate}
        fxrstor64 [rip + GUI20_TRAP_EXTENDED_STATE]
    .endif
    mov rsp, r12
    pop r15
    pop r14
    pop r13
    pop r12
    pop r11
    pop r10
    pop r9
    pop r8
    pop rdi
    pop rsi
    pop rbp
    pop rdx
    pop rcx
    pop rbx
    pop rax
    add rsp, 16
    iretq

.global r2_resume_compat32
r2_resume_compat32:
    push rbp
    push rbx
    push r12
    push r13
    push r14
    push r15
    mov qword ptr [rip + R2_ACTIVE_KERNEL_RSP], rsp
    mov ax, ds
    mov word ptr [rip + R2_SAVED_DS], ax
    mov ax, es
    mov word ptr [rip + R2_SAVED_ES], ax
    mov ax, ss
    mov word ptr [rip + R2_SAVED_SS], ax
    pushfq
    pop rax
    mov qword ptr [rip + R2_SAVED_RFLAGS], rax
    // Capture the kernel state for this exact protected entry. The matching
    // return paths restore this snapshot after the guest/interrupt continuation.
    fxsave64 [rip + GUI20_KERNEL_EXTENDED_STATE]
    fxrstor64 [rsi]
    mov ax, word ptr [rdx]
    mov ds, ax
    mov ax, word ptr [rdx + 2]
    mov es, ax
    mov ax, word ptr [rdx + 4]
    mov fs, ax
    mov ax, word ptr [rdx + 6]
    mov gs, ax
    mov rsp, rdi
    pop r15
    pop r14
    pop r13
    pop r12
    pop r11
    pop r10
    pop r9
    pop r8
    pop rdi
    pop rsi
    pop rbp
    pop rdx
    pop rcx
    pop rbx
    pop rax
    add rsp, 16
    iretq

.global r2_switch_compat32
r2_switch_compat32:
    mov rsi, qword ptr [rip + R2_SWITCH_XSTATE]
    fxrstor64 [rsi]
    mov rdx, qword ptr [rip + R2_SWITCH_SEGMENTS]
    mov ax, word ptr [rdx]
    mov ds, ax
    mov ax, word ptr [rdx + 2]
    mov es, ax
    mov ax, word ptr [rdx + 4]
    mov fs, ax
    mov ax, word ptr [rdx + 6]
    mov gs, ax
    mov rsp, qword ptr [rip + R2_SWITCH_FRAME]
    pop r15
    pop r14
    pop r13
    pop r12
    pop r11
    pop r10
    pop r9
    pop r8
    pop rdi
    pop rsi
    pop rbp
    pop rdx
    pop rcx
    pop rbx
    pop rax
    add rsp, 16
    iretq

.global r2_enter_compat32
r2_enter_compat32:
    mov ecx, 0x2
    xor r8d, r8d
    jmp r2_enter_compat32_flags

.global r2_enter_compat32_flags
r2_enter_compat32_flags:
    push rbp
    push rbx
    push r12
    push r13
    push r14
    push r15
    mov ax, ds
    mov word ptr [rip + R2_SAVED_DS], ax
    mov ax, es
    mov word ptr [rip + R2_SAVED_ES], ax
    mov ax, ss
    mov word ptr [rip + R2_SAVED_SS], ax
    pushfq
    pop rax
    mov qword ptr [rip + R2_SAVED_RFLAGS], rax
    .if {gui20_xstate}
        test r8, r8
        jz .Lr2_no_initial_xstate
        // Preserve the exact kernel entry state, then restore the fresh
        // protected context's sanitized FXSAVE image before its first iret.
        fxsave64 [rip + GUI20_KERNEL_EXTENDED_STATE]
        fxrstor64 [r8]
.Lr2_no_initial_xstate:
    .endif
    mov ax, 0x1b
    mov ds, ax
    mov es, ax
    mov qword ptr [rip + R2_ACTIVE_KERNEL_RSP], rsp
    push 0x1b
    mov eax, esi
    push rax
    push rcx
    movzx eax, dx
    push rax
    mov eax, edi
    push rax
    # Establish deterministic application register inputs after all iretq
    # frame values have been saved on the kernel stack.
    xor eax, eax
    xor ebx, ebx
    xor ecx, ecx
    xor edx, edx
    xor esi, esi
    xor edi, edi
    xor ebp, ebp
    xor r8d, r8d
    xor r9d, r9d
    xor r10d, r10d
    xor r11d, r11d
    xor r12d, r12d
    xor r13d, r13d
    xor r14d, r14d
    xor r15d, r15d
    iretq
"#,
    gui20_xstate = const cfg!(any(feature = "gui20", feature = "gui21", feature = "gui22")) as u8,
);

#[cfg(feature = "gui22")]
global_asm!(
    r#"
.global r2_isr49
r2_isr49:
    push 0
    push 49
    jmp r2_exception_common
"#
);

#[cfg(feature = "gui22")]
global_asm!(".global r2_isr130\nr2_isr130:\n    push 0\n    push 130\n    jmp r2_exception_common");

global_asm!(
    r#"
.macro ISR_NOERR n
.global m01_isr\n
m01_isr\n:
    push 0
    push \n
    jmp m01_exception_common
.endm
.macro ISR_ERR n
.global m01_isr\n
m01_isr\n:
    push \n
    jmp m01_exception_common
.endm

ISR_NOERR 0
ISR_NOERR 1
ISR_NOERR 2
ISR_NOERR 3
ISR_NOERR 4
ISR_NOERR 5
ISR_NOERR 6
ISR_NOERR 7
ISR_ERR 8
ISR_NOERR 9
ISR_ERR 10
ISR_ERR 11
ISR_ERR 12
ISR_ERR 13
ISR_ERR 14
ISR_NOERR 15
ISR_NOERR 16
ISR_ERR 17
ISR_NOERR 18
ISR_NOERR 19
ISR_NOERR 20
ISR_ERR 21
ISR_NOERR 22
ISR_NOERR 23
ISR_NOERR 24
ISR_NOERR 25
ISR_NOERR 26
ISR_NOERR 27
ISR_NOERR 28
ISR_ERR 29
ISR_ERR 30
ISR_NOERR 31
ISR_NOERR 32
ISR_NOERR 128
ISR_NOERR 129
ISR_NOERR 130
ISR_NOERR 131

.global m01_exception_common
m01_exception_common:
    cld
    push rax
    push rbx
    push rcx
    push rdx
    push rbp
    push rsi
    push rdi
    push r8
    push r9
    push r10
    push r11
    push r12
    push r13
    push r14
    push r15
    mov r12, rsp
    mov rax, [r12 + 120]
    cmp rax, 32
    je .Lm03_dispatch
    cmp rax, 130
    je .Lm03_dispatch
    cmp rax, 131
    je .Lm03_dispatch
    cmp byte ptr [rip + M03_ACTIVE], 0
    je .Lm01_dispatch
    cmp rax, 2
    je .Lm01_dispatch
    cmp rax, 32
    jae .Lm01_dispatch
    test qword ptr [r12 + 144], 3
    jz .Lm01_dispatch
.Lm03_dispatch:
    mov rdi, r12
    mov rsi, [r12 + 120]
    fxsave64 [rip + M03_TRAP_XSTATE]
    and rsp, -16
    call m03_exception_dispatch
    movabs rdx, 0x4d303345584954
    cmp rax, rdx
    je .Lm03_exit
    movabs rdx, 0x4d303349444c45
    cmp rax, rdx
    je .Lm03_idle
    mov r10, qword ptr [rip + M03_RETURN_XSTATE_PTR]
    fxrstor64 [r10]
    mov rsp, rax
    pop r15
    pop r14
    pop r13
    pop r12
    pop r11
    pop r10
    pop r9
    pop r8
    pop rdi
    pop rsi
    pop rbp
    pop rdx
    pop rcx
    pop rbx
    pop rax
    add rsp, 16
    iretq
.Lm03_idle:
    mov rsp, qword ptr [rip + M03_IDLE_RSP]
.Lm03_idle_wait:
    sti
    hlt
    cli
    jmp .Lm03_idle_wait
.Lm03_exit:
    mov rsp, qword ptr [rip + M03_ACTIVE_KERNEL_RSP]
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbx
    pop rbp
    ret
.Lm01_dispatch:
    mov rdi, [r12 + 120]
    mov rsi, [r12 + 128]
    mov rdx, [r12 + 136]
    mov rcx, [r12 + 144]
    mov r8,  [r12 + 152]
    mov r9,  [r12 + 112]
    and rsp, -16
    call m01_exception_dispatch
    mov [r12 + 136], rax
    movabs rdx, 0x4d303055534552
    cmp rax, rdx
    je .Luser_return
    movabs rdx, 0x4d30304641554c54
    cmp rax, rdx
    jne .Lnormal_exception_return
    cmp qword ptr [r12 + 120], 14
    jne .Lnormal_exception_return
.Luser_return:
    mov rsp, qword ptr [rip + M01_ACTIVE_KERNEL_RSP]
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbx
    pop rbp
    ret
.Lnormal_exception_return:
    mov rsp, r12
    pop r15
    pop r14
    pop r13
    pop r12
    pop r11
    pop r10
    pop r9
    pop r8
    pop rdi
    pop rsi
    pop rbp
    pop rdx
    pop rcx
    pop rbx
    pop rax
    add rsp, 16
    iretq
"#
);

#[unsafe(no_mangle)]
extern "C" fn m01_exception_dispatch(
    vector: u64,
    error: u64,
    rip: u64,
    cs: u64,
    rflags: u64,
    saved_rax: u64,
) -> u64 {
    let cpl = cs & 3;
    if vector == 3 {
        if cpl == 0 {
            crate::serial::line("M01|EXCEPTION|INT3|CPL0|PASS");
            return rip;
        }
        crate::serial::line("M01|EXCEPTION|FAIL|INT3-CPL");
        crate::exit_qemu(0x11)
    }
    if vector == 129 {
        let context = unsafe { core::ptr::addr_of!(ACTIVE_USER_CONTEXT).read_volatile() };
        let test_id = unsafe { core::ptr::addr_of!(ACTIVE_TEST_ID).read_volatile() };
        if cpl == 3 && saved_rax == test_id as u64 && test_id != 0 && (context == 1 || context == 2)
        {
            unsafe {
                core::ptr::addr_of_mut!(ACTIVE_PROBE_ID).write_volatile(test_id);
            }
            return rip;
        }
        crate::serial::line("M01|EXCEPTION|FAIL|PROBE-ANNOUNCE");
        crate::serial::hex("M01|EXCEPTION|CPL|", cpl);
        crate::serial::hex("M01|EXCEPTION|RAX|", saved_rax);
        crate::exit_qemu(0x11)
    }
    if vector == 128 {
        let context = unsafe { core::ptr::addr_of!(ACTIVE_USER_CONTEXT).read_volatile() };
        let test_id = unsafe { core::ptr::addr_of!(ACTIVE_TEST_ID).read_volatile() };
        let active_probe = unsafe { core::ptr::addr_of!(ACTIVE_PROBE_ID).read_volatile() };
        let expected_fault = unsafe { core::ptr::addr_of!(EXPECTED_FAULT_ADDRESS).read_volatile() };
        if cpl == 3
            && saved_rax == 1
            && test_id == active_probe
            && ((rflags >> 12) & 3) == 0
            && expected_fault == 0
        {
            unsafe {
                core::ptr::addr_of_mut!(LAST_OUTCOME).write_volatile(1);
            }
            let prefix = if test_id >= 20 {
                "M02|USER|COMPLETION|TEST_ID|"
            } else {
                "M01|USER|COMPLETION|TEST_ID|"
            };
            crate::serial::hex(prefix, test_id as u64);
            if context == 1 {
                crate::serial::line(if test_id >= 20 {
                    "M02|USER|A|CPL3|COMPLETE"
                } else {
                    "M01|USER|A|CPL3|COMPLETE"
                });
            } else if context == 2 {
                crate::serial::line(if test_id >= 20 {
                    "M02|USER|B|CPL3|COMPLETE"
                } else {
                    "M01|USER|B|CPL3|COMPLETE"
                });
            }
            return USER_RETURN_MAGIC;
        }
        crate::serial::line("M01|EXCEPTION|FAIL|USER-COMPLETION");
        crate::serial::hex("M01|EXCEPTION|CPL|", cpl);
        crate::serial::hex("M01|EXCEPTION|RAX|", saved_rax);
        crate::exit_qemu(0x11)
    }
    crate::serial::hex("M01|EXCEPTION|ERROR|", error);
    let cr2: u64;
    unsafe {
        asm!("mov {}, cr2", out(reg) cr2, options(nomem, nostack, preserves_flags));
    }
    if vector == 14 && cpl == 3 {
        let context = unsafe { core::ptr::addr_of!(ACTIVE_USER_CONTEXT).read_volatile() };
        let test_id = unsafe { core::ptr::addr_of!(ACTIVE_TEST_ID).read_volatile() };
        let active_probe = unsafe { core::ptr::addr_of!(ACTIVE_PROBE_ID).read_volatile() };
        let expected_address =
            unsafe { core::ptr::addr_of!(EXPECTED_FAULT_ADDRESS).read_volatile() };
        let expected_error = unsafe { core::ptr::addr_of!(EXPECTED_FAULT_ERROR).read_volatile() };
        if test_id != 0
            && active_probe == test_id
            && expected_address == cr2
            && expected_error == error
            && (context == 1 || context == 2)
            && ((rflags >> 12) & 3) == 0
        {
            unsafe {
                core::ptr::addr_of_mut!(LAST_OUTCOME).write_volatile(2);
                core::ptr::addr_of_mut!(LAST_FAULT_VECTOR).write_volatile(vector);
                core::ptr::addr_of_mut!(LAST_FAULT_CPL).write_volatile(cpl);
                core::ptr::addr_of_mut!(LAST_FAULT_ADDRESS).write_volatile(cr2);
                core::ptr::addr_of_mut!(LAST_FAULT_ERROR).write_volatile(error);
            }
            if test_id >= 20 {
                crate::serial::hex("M02|FAULT|TEST_ID|", test_id as u64);
                crate::serial::hex("M02|FAULT|VECTOR|", vector);
                crate::serial::hex("M02|FAULT|CPL|", cpl);
                crate::serial::hex("M02|FAULT|CR2|", cr2);
                crate::serial::hex("M02|FAULT|ERROR|", error);
            } else {
                crate::serial::hex("M01|FAULT|TEST_ID|", test_id as u64);
                crate::serial::hex("M01|FAULT|VECTOR|", vector);
                crate::serial::hex("M01|FAULT|CPL|", cpl);
                crate::serial::hex("M01|FAULT|CR2|", cr2);
                crate::serial::hex("M01|FAULT|ERROR|", error);
            }
            return USER_FAULT_MAGIC;
        }
    }
    if vector == 14 && cpl == 0 && error == 0 && cr2 == 0x1000_0000 {
        let expected = unsafe { core::ptr::addr_of!(EXPECTING_PAGE_FAULT).read_volatile() };
        if expected {
            crate::serial::hex("M01|EXCEPTION|PAGE_FAULT|VECTOR|", vector);
            crate::serial::hex("M01|EXCEPTION|PAGE_FAULT|CPL|", cpl);
            crate::serial::hex("M01|EXCEPTION|PAGE_FAULT|CR2|", cr2);
            crate::serial::hex("M01|EXCEPTION|PAGE_FAULT|ERROR|", error);
            crate::serial::line("M01|EXCEPTION|PAGE_FAULT|RECOVERED|PASS");
            return m01_privileged_pf_recover as *const () as u64;
        }
    }
    if vector == 14 && cpl == 0 {
        let expected = unsafe { core::ptr::addr_of!(S01_EXPECTING_PAGE_FAULT).read_volatile() };
        let expected_address = unsafe { core::ptr::addr_of!(S01_EXPECTED_ADDRESS).read_volatile() };
        let expected_error = unsafe { core::ptr::addr_of!(S01_EXPECTED_ERROR).read_volatile() };
        if expected && cr2 == expected_address && error == expected_error {
            let recovery = unsafe { core::ptr::addr_of!(S01_FAULT_RECOVERY).read_volatile() };
            unsafe { core::ptr::addr_of_mut!(S01_FAULT_OBSERVED).write_volatile(true) };
            return if recovery == 1 {
                s01_privileged_fetch_recover as *const () as u64
            } else {
                s01_privileged_write_recover as *const () as u64
            };
        }
    }
    crate::serial::line("M01|EXCEPTION|FAIL|UNEXPECTED");
    crate::serial::hex("M01|EXCEPTION|VECTOR|", vector);
    crate::serial::hex("M01|EXCEPTION|CPL|", cpl);
    crate::serial::hex("M01|EXCEPTION|RIP|", rip);
    if vector == 14 {
        crate::serial::hex("M01|EXCEPTION|CR2|", cr2);
    }
    crate::exit_qemu(0x11)
}

pub unsafe fn install() -> Result<(), &'static str> {
    unsafe {
        asm!("cli", options(nomem, nostack, preserves_flags));
    }
    let gdt = core::ptr::addr_of_mut!(GDT).cast::<u64>();
    let tss = core::ptr::addr_of_mut!(TSS);
    let ring0_top = unsafe {
        core::ptr::addr_of_mut!(RING0_STACK)
            .cast::<u8>()
            .add(core::mem::size_of::<Stack>()) as u64
    };
    let df_top = unsafe {
        core::ptr::addr_of_mut!(DOUBLE_FAULT_STACK)
            .cast::<u8>()
            .add(core::mem::size_of::<Stack>()) as u64
    };
    let nmi_top = unsafe {
        core::ptr::addr_of_mut!(NMI_STACK)
            .cast::<u8>()
            .add(core::mem::size_of::<Stack>()) as u64
    };
    unsafe {
        core::ptr::addr_of_mut!((*tss).rsp0).write_unaligned(ring0_top);
        core::ptr::addr_of_mut!((*tss).ist[0]).write_unaligned(df_top);
        core::ptr::addr_of_mut!((*tss).ist[1]).write_unaligned(nmi_top);
        gdt.add(0).write_volatile(0);
        gdt.add(1).write_volatile(KERNEL_CODE);
        gdt.add(2).write_volatile(KERNEL_DATA);
        gdt.add(3).write_volatile(USER_DATA);
        gdt.add(4).write_volatile(USER_CODE);
        let base = tss as u64;
        let limit = (core::mem::size_of::<Tss>() - 1) as u64;
        let low = (limit & 0xffff)
            | ((base & 0x00ff_ffff) << 16)
            | TSS_TYPE_PRESENT
            | (((limit >> 16) & 0xf) << 48)
            | (((base >> 24) & 0xff) << 56);
        gdt.add(5).write_volatile(low);
        gdt.add(6).write_volatile(base >> 32);
        #[cfg(feature = "r2")]
        gdt.add(7).write_volatile(R2_COMPAT_CODE);
    }
    let gdt_pointer = DescriptorPointer {
        limit: ((if cfg!(feature = "r2") { 8 } else { 7 }) * 8 - 1) as u16,
        base: gdt as u64,
    };
    unsafe {
        m01_load_gdt(&gdt_pointer);
    }

    let handlers: [usize; 32] = [
        m01_isr0 as *const () as usize,
        m01_isr1 as *const () as usize,
        m01_isr2 as *const () as usize,
        m01_isr3 as *const () as usize,
        m01_isr4 as *const () as usize,
        m01_isr5 as *const () as usize,
        m01_isr6 as *const () as usize,
        m01_isr7 as *const () as usize,
        m01_isr8 as *const () as usize,
        m01_isr9 as *const () as usize,
        m01_isr10 as *const () as usize,
        m01_isr11 as *const () as usize,
        m01_isr12 as *const () as usize,
        m01_isr13 as *const () as usize,
        m01_isr14 as *const () as usize,
        m01_isr15 as *const () as usize,
        m01_isr16 as *const () as usize,
        m01_isr17 as *const () as usize,
        m01_isr18 as *const () as usize,
        m01_isr19 as *const () as usize,
        m01_isr20 as *const () as usize,
        m01_isr21 as *const () as usize,
        m01_isr22 as *const () as usize,
        m01_isr23 as *const () as usize,
        m01_isr24 as *const () as usize,
        m01_isr25 as *const () as usize,
        m01_isr26 as *const () as usize,
        m01_isr27 as *const () as usize,
        m01_isr28 as *const () as usize,
        m01_isr29 as *const () as usize,
        m01_isr30 as *const () as usize,
        m01_isr31 as *const () as usize,
    ];
    let idt = core::ptr::addr_of_mut!(IDT).cast::<Gate>();
    for vector in 0..32 {
        let gate = Gate::interrupt(handlers[vector] as u64, if vector == 8 { 1 } else { 0 });
        let gate = if vector == 2 {
            Gate::interrupt(handlers[vector] as u64, 2)
        } else {
            gate
        };
        unsafe {
            idt.add(vector).write_unaligned(gate);
        }
    }
    unsafe {
        let mut completion_gate = Gate::interrupt(m01_isr128 as *const () as u64, 0);
        completion_gate.attributes = 0xee; // present, DPL 3, 64-bit interrupt gate
        idt.add(128).write_unaligned(completion_gate);
        let mut probe_gate = Gate::interrupt(m01_isr129 as *const () as u64, 0);
        probe_gate.attributes = 0xee;
        idt.add(129).write_unaligned(probe_gate);
    }
    let idt_pointer = DescriptorPointer {
        limit: (core::mem::size_of::<[Gate; 256]>() - 1) as u16,
        base: idt as u64,
    };
    unsafe {
        asm!("lidt [{}]", in(reg) &idt_pointer, options(readonly, nostack, preserves_flags));
    }
    Ok(())
}

#[cfg(feature = "r2")]
#[derive(Clone, Copy)]
pub struct R2IdtSnapshot([Gate; 7]);

/// Install only the R2 completion and guest page-fault gates, preserving all
/// existing exception and completion vectors for restoration after the probe.
#[cfg(feature = "r2")]
pub unsafe fn install_r2_vectors(gui21: bool, gui22: bool, gui22_timer: bool) -> R2IdtSnapshot {
    let idt = core::ptr::addr_of_mut!(IDT).cast::<Gate>();
    let saved = unsafe {
        [
            idt.add(13).read_unaligned(),
            idt.add(14).read_unaligned(),
            idt.add(132).read_unaligned(),
            idt.add(33).read_unaligned(),
            idt.add(49).read_unaligned(),
            idt.add(130).read_unaligned(),
            idt.add(32).read_unaligned(),
        ]
    };
    let mut general_protection_gate = Gate::interrupt(r2_isr13 as *const () as u64, 0);
    general_protection_gate.attributes = 0x8e;
    let mut fault_gate = Gate::interrupt(r2_isr14 as *const () as u64, 0);
    fault_gate.attributes = 0x8e;
    let mut completion_gate = Gate::interrupt(r2_isr132 as *const () as u64, 0);
    completion_gate.attributes = 0xee;
    let mut dos_service_gate = Gate::interrupt(r2_isr33 as *const () as u64, 0);
    dos_service_gate.attributes = if gui21 { 0xee } else { 0x8e };
    unsafe {
        idt.add(13).write_unaligned(general_protection_gate);
        idt.add(14).write_unaligned(fault_gate);
        idt.add(132).write_unaligned(completion_gate);
        if gui21 {
            idt.add(33).write_unaligned(dos_service_gate);
        }
        #[cfg(feature = "gui22")]
        if gui22 {
            let mut dpmi_gate = Gate::interrupt(r2_isr49 as *const () as u64, 0);
            dpmi_gate.attributes = 0xee;
            idt.add(49).write_unaligned(dpmi_gate);
            let mut yield_gate = Gate::interrupt(r2_isr130 as *const () as u64, 0);
            yield_gate.attributes = 0xee;
            idt.add(130).write_unaligned(yield_gate);
        }
        #[cfg(feature = "gui22")]
        if gui22_timer {
            let mut timer_gate = Gate::interrupt(r2_isr32 as *const () as u64, 0);
            timer_gate.attributes = 0x8e; // DPL0 interrupt gate clears IF on entry.
            idt.add(32).write_unaligned(timer_gate);
        }
    }
    R2IdtSnapshot(saved)
}

#[cfg(feature = "r2")]
pub unsafe fn restore_r2_vectors(snapshot: R2IdtSnapshot) {
    let idt = core::ptr::addr_of_mut!(IDT).cast::<Gate>();
    unsafe {
        idt.add(13).write_unaligned(snapshot.0[0]);
        idt.add(14).write_unaligned(snapshot.0[1]);
        idt.add(132).write_unaligned(snapshot.0[2]);
        idt.add(33).write_unaligned(snapshot.0[3]);
        idt.add(49).write_unaligned(snapshot.0[4]);
        idt.add(130).write_unaligned(snapshot.0[5]);
        idt.add(32).write_unaligned(snapshot.0[6]);
    }
}

/// Install and load the one-task GUI-22 LDT. The table is supervisor-only;
/// user code can address entries only through checked DPMI selectors.
#[cfg(feature = "gui22")]
pub unsafe fn gui22_load_ldt(context: usize) -> Result<(), &'static str> {
    if context >= 2 {
        return Err("GUI-22 context index out of range");
    }
    let gdt = core::ptr::addr_of_mut!(GDT).cast::<u64>();
    let ldt = unsafe {
        core::ptr::addr_of_mut!(GUI22_LDTS)
            .cast::<u64>()
            .add(context * 16)
    };
    unsafe { core::ptr::write_bytes(ldt, 0, 16) };
    let base = ldt as u64;
    let limit = (core::mem::size_of::<[u64; 16]>() - 1) as u64;
    let low = (limit & 0xffff)
        | ((base & 0x00ff_ffff) << 16)
        | (0x82 << 40)
        | (((limit >> 16) & 0xf) << 48)
        | (((base >> 24) & 0xff) << 56);
    let gdt_index = 8 + context * 2;
    unsafe { gdt.add(gdt_index).write_volatile(low) };
    // Expand the active descriptor-table limit before LLDT uses selector 0x40.
    unsafe { gdt.add(gdt_index + 1).write_volatile(base >> 32) };
    let gdtr = DescriptorPointer {
        limit: 12 * 8 - 1,
        base: gdt as u64,
    };
    unsafe { asm!("lgdt [{}]", in(reg) &gdtr, options(readonly, nostack, preserves_flags)) };
    let selector = 0x40u16 + (context as u16) * 0x10;
    unsafe { asm!("lldt {0:x}", in(reg) selector, options(nostack, preserves_flags)) };
    Ok(())
}

#[cfg(feature = "gui22")]
pub unsafe fn gui22_activate_ldt(context: usize) -> Result<(), &'static str> {
    if context >= 2 {
        return Err("GUI-22 context index out of range");
    }
    let selector = 0x40u16 + context as u16 * 0x10;
    unsafe { asm!("lldt {0:x}", in(reg) selector, options(nostack, preserves_flags)) };
    Ok(())
}

#[cfg(feature = "gui22")]
pub fn gui22_ldt_storage_address(context: usize) -> Option<u64> {
    if context >= 2 {
        return None;
    }
    Some(unsafe {
        core::ptr::addr_of!(GUI22_LDTS)
            .cast::<u64>()
            .add(context * 16) as u64
    })
}

#[cfg(feature = "gui22")]
pub fn gui22_ldt_read(context: usize, index: usize) -> Option<u64> {
    if context >= 2 || index == 0 || index >= 16 {
        return None;
    }
    let ldt = core::ptr::addr_of!(GUI22_LDTS)
        .cast::<u64>()
        .wrapping_add(context * 16);
    Some(unsafe { ldt.add(index).read_volatile() })
}

#[cfg(feature = "gui22")]
pub fn gui22_ldt_write(context: usize, index: usize, raw: u64) -> bool {
    if context >= 2 || index == 0 || index >= 16 {
        return false;
    }
    let ldt = core::ptr::addr_of_mut!(GUI22_LDTS)
        .cast::<u64>()
        .wrapping_add(context * 16);
    unsafe { ldt.add(index).write_volatile(raw) };
    true
}

#[cfg(feature = "gui22")]
pub fn gui22_unload_ldt(context: usize) {
    if context >= 2 {
        return;
    }
    let active: u16;
    unsafe { asm!("sldt {0:x}", out(reg) active, options(nostack, preserves_flags)) };
    let selector = 0x40u16 + context as u16 * 0x10;
    if active == selector {
        unsafe { asm!("mov ax, 0", "lldt ax", out("ax") _, options(nostack, preserves_flags)) };
    }
    let gdt = core::ptr::addr_of_mut!(GDT).cast::<u64>();
    let index = 8 + context * 2;
    unsafe { gdt.add(index).write_volatile(0) };
    unsafe { gdt.add(index + 1).write_volatile(0) };
}

#[cfg(feature = "gui22")]
pub fn gui22_clear_loaded_selector(selector: u16, frame: *mut u64) {
    let selector = selector & !3;
    unsafe {
        asm!(
            "mov ax, ds", "and ax, 0xfffc", "cmp ax, di", "jne 2f", "xor ax, ax", "mov ds, ax", "2:",
            "mov ax, es", "and ax, 0xfffc", "cmp ax, di", "jne 3f", "xor ax, ax", "mov es, ax", "3:",
            "mov ax, fs", "and ax, 0xfffc", "cmp ax, di", "jne 4f", "xor ax, ax", "mov fs, ax", "4:",
            "mov ax, gs", "and ax, 0xfffc", "cmp ax, di", "jne 5f", "xor ax, ax", "mov gs, ax", "5:",
            in("di") selector, out("ax") _, options(nostack)
        )
    };
    // SS is part of the saved IRET context on a privilege transition. The live
    // kernel SS is not the application's selector, so update the saved slot.
    unsafe {
        if !frame.is_null() && ((frame.add(21).read_volatile() as u16) & !3) == selector {
            frame.add(21).write_volatile(0);
        }
    }
}

#[cfg(feature = "gui22")]
pub fn gui22_reload_selector(selector: u16, frame: *mut u64) {
    let selector = selector & !3;
    unsafe {
        asm!(
            "mov ax, ds", "and ax, 0xfffc", "cmp ax, di", "jne 2f", "mov ds, di", "2:",
            "mov ax, es", "and ax, 0xfffc", "cmp ax, di", "jne 3f", "mov es, di", "3:",
            "mov ax, fs", "and ax, 0xfffc", "cmp ax, di", "jne 4f", "mov fs, di", "4:",
            "mov ax, gs", "and ax, 0xfffc", "cmp ax, di", "jne 5f", "mov gs, di", "5:",
            in("di") selector, out("ax") _, options(nostack)
        )
    };
    unsafe {
        if !frame.is_null() && ((frame.add(21).read_volatile() as u16) & !3) == selector {
            frame.add(21).write_volatile((selector | 3) as u64);
        }
    }
}

#[cfg(feature = "r11")]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct R11SegmentDescriptor {
    pub selector: u16,
    pub raw: u64,
    pub base: u32,
    pub limit: u32,
    pub access: u8,
    pub present: bool,
    pub dpl: u8,
    pub system: bool,
    pub executable: bool,
    pub readable_or_writable: bool,
    pub default_32: bool,
    pub long: bool,
    pub granularity: bool,
}

/// Read the descriptor actually installed in the R11 GDT for a selector.
/// This is a bounded inspection helper, not a descriptor allocator.
#[cfg(feature = "r11")]
pub fn r11_segment_descriptor(selector: u16) -> Option<R11SegmentDescriptor> {
    let index = (selector >> 3) as usize;
    if selector & 0x4 != 0 || index >= 8 {
        return None;
    }
    let gdt = core::ptr::addr_of!(GDT).cast::<u64>();
    let raw = unsafe { gdt.add(index).read_volatile() };
    let access = ((raw >> 40) & 0xff) as u8;
    let limit_raw = ((raw & 0xffff) | ((raw >> 32) & 0x000f_0000)) as u32;
    let granularity = raw & (1 << 55) != 0;
    let limit = if granularity {
        limit_raw.checked_shl(12).unwrap_or(0) | 0xfff
    } else {
        limit_raw
    };
    let base = (((raw >> 16) & 0xffff)
        | (((raw >> 32) & 0xff) << 16)
        | (((raw >> 56) & 0xff) << 24)) as u32;
    Some(R11SegmentDescriptor {
        selector,
        raw,
        base,
        limit,
        access,
        present: access & 0x80 != 0,
        dpl: (access >> 5) & 3,
        system: access & 0x10 == 0,
        executable: access & 0x08 != 0,
        readable_or_writable: access & 0x02 != 0,
        default_32: raw & (1 << 54) != 0,
        long: raw & (1 << 53) != 0,
        granularity,
    })
}

#[cfg(feature = "r2")]
pub unsafe fn enter_r2_compat32(entry: u32, stack: u32, selector: u16) {
    unsafe { r2_enter_compat32(entry, stack, selector) }
}

#[cfg(feature = "gui22")]
pub unsafe fn enter_gui22_compat32_preemptible(
    entry: u32,
    stack: u32,
    selector: u16,
    xstate: *const u8,
) {
    unsafe { r2_enter_compat32_flags(entry, stack, selector, 0x202, xstate) }
}

#[cfg(feature = "r2")]
pub unsafe fn resume_r2_compat32(frame: *const u64, xstate: *const u8, segments: *const u16) {
    unsafe { r2_resume_compat32(frame, xstate, segments) }
}

#[cfg(feature = "gui22")]
pub unsafe fn gui22_set_switch_target(frame: *const u64, xstate: *const u8, segments: *const u16) {
    core::ptr::addr_of_mut!(R2_SWITCH_FRAME).write_volatile(frame as u64);
    core::ptr::addr_of_mut!(R2_SWITCH_XSTATE).write_volatile(xstate as u64);
    core::ptr::addr_of_mut!(R2_SWITCH_SEGMENTS).write_volatile(segments as u64);
}

#[cfg(feature = "gui22")]
pub unsafe fn gui22_set_kernel_stack(context: usize) -> Result<u64, &'static str> {
    if context >= 2 {
        return Err("GUI-22 kernel-stack context index out of range");
    }
    let stack = core::ptr::addr_of_mut!(GUI22_KERNEL_STACKS)
        .cast::<Stack>()
        .add(context);
    let bytes = stack.cast::<u8>();
    unsafe {
        core::ptr::write_bytes(bytes, 0xa5, 64);
        let top = bytes.add(core::mem::size_of::<Stack>()) as u64 - 256;
        core::ptr::addr_of_mut!(TSS.rsp0).write_unaligned(top);
    }
    Ok(unsafe { core::ptr::addr_of!(TSS.rsp0).read_unaligned() })
}

#[cfg(feature = "r2")]
pub fn r2_compat_descriptor_valid() -> bool {
    let code = R2_COMPAT_CODE;
    let data = USER_DATA;
    code & (1 << 47) != 0
        && (code >> 45) & 3 == 3
        && code & (1 << 43) != 0
        && code & (1 << 53) == 0
        && code & (1 << 54) != 0
        && (code >> 52) & 0xf == 0xc
        && data & (1 << 47) != 0
        && (data >> 45) & 3 == 3
        && data & (1 << 54) != 0
}

pub unsafe fn install_m03_vectors() {
    unsafe {
        core::ptr::addr_of_mut!(M03_ACTIVE).write_volatile(0);
        let idt = core::ptr::addr_of_mut!(IDT).cast::<Gate>();
        idt.add(32)
            .write_unaligned(Gate::interrupt(m01_isr32 as *const () as u64, 0));
        let mut task_gate = Gate::interrupt(m01_isr130 as *const () as u64, 0);
        task_gate.attributes = 0xee;
        idt.add(130).write_unaligned(task_gate);
        let mut application_gate = Gate::interrupt(m01_isr131 as *const () as u64, 0);
        application_gate.attributes = 0xee;
        idt.add(131).write_unaligned(application_gate);
    }
}

/// GUI-only replacement for the three legacy PIC IRQ gates used by the
/// temporary PS/2/timer adapter. All other IDT entries remain untouched.
#[cfg(feature = "gui")]
pub unsafe fn install_gui_irq_vectors() {
    let idt = core::ptr::addr_of_mut!(IDT).cast::<Gate>();
    unsafe {
        idt.add(32)
            .write_unaligned(Gate::interrupt(gui_irq0 as *const () as u64, 0));
        idt.add(33)
            .write_unaligned(Gate::interrupt(gui_irq1 as *const () as u64, 0));
        idt.add(44)
            .write_unaligned(Gate::interrupt(gui_irq12 as *const () as u64, 0));
        #[cfg(feature = "gui22")]
        {
            // GUI-22's DOS INT 21h service occupies vector 0x21. Keep the
            // hardware keyboard IRQ on a distinct temporary PIC vector range.
            let mut timer = Gate::interrupt(r2_isr32 as *const () as u64, 0);
            timer.attributes = 0x8e;
            idt.add(0x50).write_unaligned(timer);
            idt.add(0x51)
                .write_unaligned(Gate::interrupt(gui_irq1 as *const () as u64, 0));
            idt.add(0x5c)
                .write_unaligned(Gate::interrupt(gui_irq12 as *const () as u64, 0));
        }
    }
}

pub fn kernel_stack_top() -> u64 {
    unsafe {
        core::ptr::addr_of!(RING0_STACK)
            .cast::<u8>()
            .add(core::mem::size_of::<Stack>()) as u64
    }
}

pub unsafe fn set_task_rsp0(stack_top: u64) {
    unsafe {
        core::ptr::addr_of_mut!(TSS.rsp0).write_unaligned(stack_top);
    }
}

pub fn task_rsp0() -> u64 {
    unsafe { core::ptr::addr_of!(TSS.rsp0).read_unaligned() }
}

pub unsafe fn enter_m03(
    frame: *mut crate::arch::x86_64::m03::TrapFrame,
    xstate: *const u8,
    idle_rsp: u64,
) {
    unsafe { m03_enter_tasks(frame, xstate, idle_rsp) }
}

pub unsafe fn test_privileged_page_fault() {
    unsafe {
        core::ptr::addr_of_mut!(EXPECTING_PAGE_FAULT).write_volatile(true);
    }
    unsafe {
        m01_privileged_pf_probe();
    }
    unsafe {
        core::ptr::addr_of_mut!(EXPECTING_PAGE_FAULT).write_volatile(false);
    }
}

pub unsafe fn s01_expect_write_fault(address: u64) -> bool {
    unsafe {
        core::ptr::addr_of_mut!(S01_EXPECTING_PAGE_FAULT).write_volatile(true);
        core::ptr::addr_of_mut!(S01_EXPECTED_ADDRESS).write_volatile(address);
        core::ptr::addr_of_mut!(S01_EXPECTED_ERROR).write_volatile(3);
        core::ptr::addr_of_mut!(S01_FAULT_RECOVERY).write_volatile(0);
        core::ptr::addr_of_mut!(S01_FAULT_OBSERVED).write_volatile(false);
        s01_privileged_write_probe(address);
        let observed = core::ptr::addr_of!(S01_FAULT_OBSERVED).read_volatile();
        core::ptr::addr_of_mut!(S01_EXPECTING_PAGE_FAULT).write_volatile(false);
        observed
    }
}

pub unsafe fn s01_expect_fetch_fault(address: u64) -> bool {
    unsafe {
        core::ptr::addr_of_mut!(S01_EXPECTING_PAGE_FAULT).write_volatile(true);
        core::ptr::addr_of_mut!(S01_EXPECTED_ADDRESS).write_volatile(address);
        core::ptr::addr_of_mut!(S01_EXPECTED_ERROR).write_volatile(0x11);
        core::ptr::addr_of_mut!(S01_FAULT_RECOVERY).write_volatile(1);
        core::ptr::addr_of_mut!(S01_FAULT_OBSERVED).write_volatile(false);
        s01_privileged_fetch_probe(address);
        let observed = core::ptr::addr_of!(S01_FAULT_OBSERVED).read_volatile();
        core::ptr::addr_of_mut!(S01_EXPECTING_PAGE_FAULT).write_volatile(false);
        observed
    }
}

pub unsafe fn enter_user(
    context: u8,
    test_id: u8,
    expected_address: u64,
    expected_error: u64,
    entry: u64,
    stack: u64,
) -> UserOutcome {
    unsafe {
        enter_user_inner(
            context,
            test_id,
            expected_address,
            expected_error,
            entry,
            stack,
            false,
        )
    }
}

/// Enter a fixed context when the first instruction fetch itself is expected to
/// fault (used to verify NX enforcement before user code can announce a probe).
pub unsafe fn enter_user_expected_fetch_fault(
    context: u8,
    test_id: u8,
    expected_address: u64,
    expected_error: u64,
    entry: u64,
    stack: u64,
) -> UserOutcome {
    unsafe {
        enter_user_inner(
            context,
            test_id,
            expected_address,
            expected_error,
            entry,
            stack,
            true,
        )
    }
}

unsafe fn enter_user_inner(
    context: u8,
    test_id: u8,
    expected_address: u64,
    expected_error: u64,
    entry: u64,
    stack: u64,
    preannounce: bool,
) -> UserOutcome {
    unsafe {
        core::ptr::addr_of_mut!(ACTIVE_USER_CONTEXT).write_volatile(context);
        core::ptr::addr_of_mut!(ACTIVE_TEST_ID).write_volatile(test_id);
        core::ptr::addr_of_mut!(ACTIVE_PROBE_ID).write_volatile(if preannounce {
            test_id
        } else {
            0
        });
        core::ptr::addr_of_mut!(EXPECTED_FAULT_ADDRESS).write_volatile(expected_address);
        core::ptr::addr_of_mut!(EXPECTED_FAULT_ERROR).write_volatile(expected_error);
        core::ptr::addr_of_mut!(LAST_OUTCOME).write_volatile(0);
    }
    unsafe {
        m01_enter_user(entry, stack);
    }
    let outcome = UserOutcome {
        completed: unsafe { core::ptr::addr_of!(LAST_OUTCOME).read_volatile() == 1 },
        vector: unsafe { core::ptr::addr_of!(LAST_FAULT_VECTOR).read_volatile() },
        cpl: unsafe { core::ptr::addr_of!(LAST_FAULT_CPL).read_volatile() },
        address: unsafe { core::ptr::addr_of!(LAST_FAULT_ADDRESS).read_volatile() },
        error: unsafe { core::ptr::addr_of!(LAST_FAULT_ERROR).read_volatile() },
    };
    unsafe {
        core::ptr::addr_of_mut!(ACTIVE_USER_CONTEXT).write_volatile(0);
        core::ptr::addr_of_mut!(ACTIVE_TEST_ID).write_volatile(0);
        core::ptr::addr_of_mut!(ACTIVE_PROBE_ID).write_volatile(0);
        core::ptr::addr_of_mut!(EXPECTED_FAULT_ADDRESS).write_volatile(0);
        core::ptr::addr_of_mut!(EXPECTED_FAULT_ERROR).write_volatile(0);
    }
    outcome
}

global_asm!(
    r#"
.global m01_load_gdt
m01_load_gdt:
    lgdt [rdi]
    push 0x08
    lea rax, [rip + 1f]
    push rax
    retfq
1:
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov ax, 0x28
    ltr ax
    ret

.global m01_privileged_pf_probe
m01_privileged_pf_probe:
    mov rax, qword ptr [0x10000000]
.global m01_privileged_pf_recover
m01_privileged_pf_recover:
    ret

.global s01_privileged_write_probe
s01_privileged_write_probe:
    mov byte ptr [rdi], 0x5a
.global s01_privileged_write_recover
s01_privileged_write_recover:
    ret

.global s01_privileged_fetch_probe
s01_privileged_fetch_probe:
    call rdi
.global s01_privileged_fetch_recover
s01_privileged_fetch_recover:
    ret

.global m01_enter_user
m01_enter_user:
    push rbp
    push rbx
    push r12
    push r13
    push r14
    push r15
    mov qword ptr [rip + M01_ACTIVE_KERNEL_RSP], rsp
    push 0x1b
    push rsi
    push 0x2
    push 0x23
    push rdi
    iretq

.global m03_enter_tasks
m03_enter_tasks:
    push rbp
    push rbx
    push r12
    push r13
    push r14
    push r15
    mov qword ptr [rip + M03_ACTIVE_KERNEL_RSP], rsp
    mov qword ptr [rip + M03_IDLE_RSP], rdx
    mov qword ptr [rip + M03_RETURN_XSTATE_PTR], rsi
    fxrstor64 [rsi]
    mov rsp, rdi
    pop r15
    pop r14
    pop r13
    pop r12
    pop r11
    pop r10
    pop r9
    pop r8
    pop rdi
    pop rsi
    pop rbp
    pop rdx
    pop rcx
    pop rbx
    pop rax
    add rsp, 16
    iretq
"#
);
