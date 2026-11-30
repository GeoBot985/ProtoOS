//! Disposable R8 native compatibility-mode execution proof. Private test traps only.
use super::{exceptions, paging};

const PAGE: u64 = 4096;
const PRESENT: u64 = 1;
const WRITABLE: u64 = 1 << 1;
const USER: u64 = 1 << 2;
const NX: u64 = 1 << 63;
const COMPAT_CODE: u16 = 0x3b;
const CODE_VA: u64 = 0x4000_1000;
const DATA_VA: u64 = 0x4000_3000;
const STACK_VA: u64 = 0x4000_5000;
const SERVICE_CALL: u32 = 1;
const TERMINATE: u32 = 0xf0;
const APP_VALUE: u32 = 0x5238_1026;

#[repr(C, align(4096))]
struct Page([u8; 4096]);
#[repr(C, align(4096))]
struct Table([u64; 512]);

static mut ROOT: Table = Table([0; 512]);
static mut PDPT: Table = Table([0; 512]);
static mut PD: Table = Table([0; 512]);
static mut PT: Table = Table([0; 512]);
static mut CODE: Page = Page([0; 4096]);
static mut DATA: Page = Page([0; 4096]);
static mut STACK: Page = Page([0; 4096]);
static mut ACTIVE: u8 = 0;
static mut CODE_LEN: usize = 0;
static mut LAST_VECTOR: u64 = 0;
static mut LAST_ERROR: u64 = 0;
static mut LAST_RIP: u64 = 0;
static mut LAST_RSP: u64 = 0;
static mut LAST_CR2: u64 = 0;
static mut LAST_EAX: u32 = 0;
static mut LAST_EBX: u32 = 0;

pub fn active() -> bool {
    unsafe { core::ptr::addr_of!(ACTIVE).read_volatile() == 1 }
}

pub fn run(kernel_root: u64) -> ! {
    let negative = cfg!(feature = "r8-fault-code-write");
    crate::serial::line(if negative {
        "R8|MODE|fault-code-write|START"
    } else {
        "R8|MODE|positive|START"
    });
    let payload = match unsafe { super::m04::read_r3_payload() } {
        Ok(bytes) if !bytes.is_empty() && bytes.len() <= PAGE as usize => bytes,
        _ => fail("fw_cfg application missing, empty, or larger than one page"),
    };
    crate::serial::hex("R8|SPECIMEN|BYTES|", payload.len() as u64);
    unsafe {
        core::ptr::addr_of_mut!(CODE.0)
            .cast::<u8>()
            .write_bytes(0, PAGE as usize);
        core::ptr::copy_nonoverlapping(
            payload.as_ptr(),
            core::ptr::addr_of_mut!(CODE.0).cast::<u8>(),
            payload.len(),
        );
        core::ptr::addr_of_mut!(DATA.0)
            .cast::<u8>()
            .write_bytes(0, PAGE as usize);
        core::ptr::addr_of_mut!(STACK.0)
            .cast::<u8>()
            .write_bytes(0, PAGE as usize);
        core::ptr::addr_of_mut!(CODE_LEN).write_volatile(payload.len());
        core::ptr::addr_of_mut!(LAST_VECTOR).write_volatile(u64::MAX);
    }
    if !exceptions::r2_compat_descriptor_valid() {
        fail("R2 compatibility descriptor validation failed");
    }
    let root = unsafe { core::ptr::addr_of_mut!(ROOT.0).cast::<u64>() };
    let pdpt = unsafe { core::ptr::addr_of_mut!(PDPT.0).cast::<u64>() };
    let pd = unsafe { core::ptr::addr_of_mut!(PD.0).cast::<u64>() };
    let pt = unsafe { core::ptr::addr_of_mut!(PT.0).cast::<u64>() };
    for table in [root, pdpt, pd, pt] {
        unsafe { core::ptr::write_bytes(table, 0, 512) }
    }
    let pages = [
        physical_page(core::ptr::addr_of!(CODE) as u64),
        physical_page(core::ptr::addr_of!(DATA) as u64),
        physical_page(core::ptr::addr_of!(STACK) as u64),
    ];
    let tables = [
        physical_page(core::ptr::addr_of!(ROOT) as u64),
        physical_page(core::ptr::addr_of!(PDPT) as u64),
        physical_page(core::ptr::addr_of!(PD) as u64),
        physical_page(core::ptr::addr_of!(PT) as u64),
    ];
    if pages.contains(&0)
        || tables.contains(&0)
        || pages
            .iter()
            .chain(tables.iter())
            .any(|p| *p >= 256 * 1024 * 1024)
        || pages
            .iter()
            .chain(tables.iter())
            .enumerate()
            .any(|(index, physical)| {
                pages
                    .iter()
                    .chain(tables.iter())
                    .take(index)
                    .any(|prior| prior == physical)
            })
    {
        fail("R8 physical frame outside bounded identity map");
    }
    paging::seed_supervisor_entries(root);
    unsafe {
        let identity = match paging::supervisor_identity_pdpt_entry_zero() {
            Ok(entry) => entry,
            Err(_) => fail("R8 could not construct bounded supervisor identity map"),
        };
        pdpt.write_volatile(identity);
        pdpt.add(1)
            .write_volatile(tables[2] | PRESENT | WRITABLE | USER);
        pd.write_volatile(tables[3] | PRESENT | WRITABLE | USER);
        pt.add(1).write_volatile(pages[0] | PRESENT | USER);
        pt.add(3)
            .write_volatile(pages[1] | PRESENT | WRITABLE | USER | NX);
        pt.add(5)
            .write_volatile(pages[2] | PRESENT | WRITABLE | USER | NX);
        root.write_volatile(tables[1] | PRESENT | WRITABLE | USER);
    }
    if !mapping_valid(root, pdpt, pd, pt, pages) {
        fail("R8 mapping permissions or ownership invalid");
    }
    crate::serial::line("R8|G0|PRIVATE-CPL3-MAP|PASS");
    let private_root = tables[0];
    let snapshot = unsafe { exceptions::install_r2_vectors() };
    unsafe { core::ptr::addr_of_mut!(ACTIVE).write_volatile(1) };
    paging::activate(private_root);
    unsafe { exceptions::enter_r2_compat32(CODE_VA as u32, (STACK_VA + PAGE) as u32, COMPAT_CODE) };
    paging::activate(kernel_root);

    let vector = unsafe { core::ptr::addr_of!(LAST_VECTOR).read_volatile() };
    if negative {
        let cr2 = unsafe { core::ptr::addr_of!(LAST_CR2).read_volatile() };
        let error = unsafe { core::ptr::addr_of!(LAST_ERROR).read_volatile() };
        if vector != 14 || cr2 != CODE_VA || error != 7 {
            fail("code-page write did not fault at expected address/permissions");
        }
        unsafe { core::ptr::addr_of_mut!(ACTIVE).write_volatile(0) };
        unsafe { exceptions::restore_r2_vectors(snapshot) };
        crate::serial::hex("R8|NEGATIVE|CR2|", cr2);
        crate::serial::hex("R8|NEGATIVE|ERROR|", error);
        crate::serial::line("R8|NEGATIVE|USER-WRITE-CODE|DENIED|PASS");
        crate::serial::line("R8|MODE|PASS");
        crate::exit_qemu(0x10);
    }
    if vector != 132 || unsafe { core::ptr::addr_of!(LAST_EAX).read_volatile() } != SERVICE_CALL {
        fail("application did not issue the experimental service trap");
    }
    let argument = unsafe { core::ptr::addr_of!(LAST_EBX).read_volatile() };
    let observed = unsafe { core::ptr::addr_of!(DATA.0).cast::<u32>().read_volatile() };
    if argument as u64 != DATA_VA || observed != APP_VALUE {
        fail("service call argument or app-private memory value mismatch");
    }
    crate::serial::hex("R8|SERVICE|OBSERVED-PRIVATE-VALUE|", observed as u64);
    crate::serial::line("R8|SERVICE|EXPERIMENTAL-CALL|PASS");

    // The first trap returns to the 64-bit kernel. Re-enter at the hardware-saved
    // post-INT EIP/ESP to demonstrate one bounded host-service round trip.
    let resume = unsafe { core::ptr::addr_of!(LAST_RIP).read_volatile() } as u32;
    let resume_stack = unsafe { core::ptr::addr_of!(LAST_RSP).read_volatile() } as u32;
    unsafe { core::ptr::addr_of_mut!(LAST_VECTOR).write_volatile(u64::MAX) };
    paging::activate(private_root);
    unsafe { exceptions::enter_r2_compat32(resume, resume_stack, COMPAT_CODE) };
    paging::activate(kernel_root);
    let terminated = unsafe { core::ptr::addr_of!(LAST_VECTOR).read_volatile() } == 132
        && unsafe { core::ptr::addr_of!(LAST_EAX).read_volatile() } == TERMINATE;
    unsafe { core::ptr::addr_of_mut!(ACTIVE).write_volatile(0) };
    unsafe { exceptions::restore_r2_vectors(snapshot) };
    if !terminated {
        fail("application did not terminate through the controlled trap");
    }
    crate::serial::line("R8|APP|PRIVATE-MEMORY-READBACK|PASS");
    crate::serial::line("R8|APP|CONTROLLED-TERMINATION|PASS");
    crate::serial::line("R8|KERNEL|CONTINUATION|PASS");
    crate::serial::line("R8|MODE|PASS");
    crate::exit_qemu(0x10)
}

pub extern "C" fn dispatch(frame: *const u64) {
    let vector = unsafe { frame.add(15).read_volatile() };
    let error = unsafe { frame.add(16).read_volatile() };
    let rip = unsafe { frame.add(17).read_volatile() };
    let cs = unsafe { frame.add(18).read_volatile() };
    let flags = unsafe { frame.add(19).read_volatile() };
    let rsp = unsafe { frame.add(20).read_volatile() };
    let ss = unsafe { frame.add(21).read_volatile() };
    let len = unsafe { core::ptr::addr_of!(CODE_LEN).read_volatile() } as u64;
    if !active()
        || cs as u16 != COMPAT_CODE
        || cs & 3 != 3
        || flags & 2 == 0
        || flags & (3 << 12) != 0
        || ss as u16 != 0x1b
        || rsp < STACK_VA + 16
        || rsp > STACK_VA + PAGE
        || rip < CODE_VA
        || rip >= CODE_VA + len
        || (vector != 132 && vector != 14)
    {
        fail("unexpected R8 privilege/trap frame");
    }
    crate::serial::hex("R8|TRAP|CS|", cs);
    crate::serial::line("R8|TRAP|CPL|3");
    crate::serial::hex("R8|TRAP|VECTOR|", vector);
    unsafe {
        core::ptr::addr_of_mut!(LAST_VECTOR).write_volatile(vector);
        core::ptr::addr_of_mut!(LAST_ERROR).write_volatile(error);
        core::ptr::addr_of_mut!(LAST_RIP).write_volatile(rip);
        core::ptr::addr_of_mut!(LAST_RSP).write_volatile(rsp);
        core::ptr::addr_of_mut!(LAST_EAX).write_volatile(frame.add(14).read_volatile() as u32);
        core::ptr::addr_of_mut!(LAST_EBX).write_volatile(frame.add(13).read_volatile() as u32);
    }
    if vector == 14 {
        let cr2: u64;
        unsafe {
            core::arch::asm!("mov {}, cr2", out(reg) cr2, options(nomem, nostack, preserves_flags))
        };
        unsafe { core::ptr::addr_of_mut!(LAST_CR2).write_volatile(cr2) };
        return;
    }
    if error != 0 {
        fail("unexpected R8 software trap error code");
    }
}

fn mapping_valid(
    root: *mut u64,
    pdpt: *mut u64,
    pd: *mut u64,
    pt: *mut u64,
    pages: [u64; 3],
) -> bool {
    unsafe {
        root.read_volatile() & (PRESENT | USER) == PRESENT | USER
            && pdpt.add(1).read_volatile() & (PRESENT | USER | WRITABLE)
                == PRESENT | USER | WRITABLE
            && pd.read_volatile() & (PRESENT | USER | WRITABLE) == PRESENT | USER | WRITABLE
            && pt.add(1).read_volatile() & (PRESENT | USER | WRITABLE | NX) == PRESENT | USER
            && pt.add(1).read_volatile() & 0x000f_ffff_ffff_f000 == pages[0]
            && pt.add(3).read_volatile() & (PRESENT | USER | WRITABLE | NX)
                == PRESENT | USER | WRITABLE | NX
            && pt.add(3).read_volatile() & 0x000f_ffff_ffff_f000 == pages[1]
            && pt.add(5).read_volatile() & (PRESENT | USER | WRITABLE | NX)
                == PRESENT | USER | WRITABLE | NX
            && pt.add(5).read_volatile() & 0x000f_ffff_ffff_f000 == pages[2]
            && pt.add(2).read_volatile() & PRESENT == 0
            && pt.add(4).read_volatile() & PRESENT == 0
            && [2usize, 4, 6, 128]
                .iter()
                .all(|index| root.add(*index).read_volatile() & USER == 0)
            && (2..512).all(|index| pdpt.add(index).read_volatile() & PRESENT == 0)
    }
}

fn physical_page(virtual_address: u64) -> u64 {
    match paging::physical_address(virtual_address) {
        Ok(address) => address & !0xfff,
        Err(_) => fail("R8 static allocation has no verified physical address"),
    }
}

fn fail(reason: &'static str) -> ! {
    unsafe { core::ptr::addr_of_mut!(ACTIVE).write_volatile(0) };
    crate::serial::line("R8|FAIL|VALIDATION");
    crate::serial::line(reason);
    crate::exit_qemu(0x11)
}
