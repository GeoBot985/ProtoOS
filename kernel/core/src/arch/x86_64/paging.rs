//! Fixed, supervisor-only x86-64 page tables for the M-01 experiment.
use core::arch::asm;

const PAGE_SIZE: u64 = 4096;
const PRESENT: u64 = 1;
const WRITABLE: u64 = 1 << 1;
const USER: u64 = 1 << 2;
const HUGE: u64 = 1 << 7;
const NX: u64 = 1 << 63;
const TWO_MIB: u64 = 2 * 1024 * 1024;
const GUEST_RAM: u64 = 256 * 1024 * 1024;
const MAP_ENTRIES: usize = (GUEST_RAM / TWO_MIB) as usize;
const PHYS_MASK: u64 = 0x000f_ffff_ffff_f000;

#[repr(C, align(4096))]
struct Table([u64; 512]);

static mut ROOT: Table = Table([0; 512]);
static mut IDENTITY_PDPT: Table = Table([0; 512]);
static mut IDENTITY_DIRECTORY: Table = Table([0; 512]);
static mut STACK_PDPT: Table = Table([0; 512]);
static mut STACK_DIRECTORY: Table = Table([0; 512]);
static mut STACK_TABLE: Table = Table([0; 512]);
static mut PHYSICAL_OFFSET: u64 = 0;

pub struct PagingReport {
    pub previous_cr3: u64,
    pub active_cr3: u64,
    pub kernel_offset: u64,
    pub identity_mapped_bytes: u64,
    pub stack_mapped_bytes: u64,
    pub supervisor_only: bool,
}

pub unsafe fn install(
    kernel_offset: u64,
    physical_offset: u64,
    stack_bottom: u64,
    stack_len: u64,
) -> Result<PagingReport, &'static str> {
    if kernel_offset & ((1 << 39) - 1) != 0 || ((kernel_offset >> 39) & 0x1ff) != 2 {
        return Err("unexpected bootloader kernel virtual offset");
    }
    if stack_len == 0 || stack_bottom.checked_add(stack_len).is_none() {
        return Err("invalid bootloader stack bounds");
    }

    let previous_cr3: u64;
    unsafe {
        asm!("mov {}, cr3", out(reg) previous_cr3, options(nomem, nostack, preserves_flags));
    }
    let old_root_phys = previous_cr3 & PHYS_MASK;
    let old_root = phys_ptr::<u64>(physical_offset, old_root_phys);
    let old_kernel_entry = unsafe { old_root.add(2).read_volatile() };
    if old_kernel_entry & PRESENT == 0
        || old_kernel_entry & USER != 0
        || old_kernel_entry & HUGE != 0
    {
        return Err("bootloader kernel mapping is missing or user-accessible");
    }
    let old_physical_entry = unsafe { old_root.add(128).read_volatile() };
    if old_physical_entry & PRESENT == 0 || old_physical_entry & USER != 0 {
        return Err("bootloader physical-memory view is missing or user-accessible");
    }

    let root_ptr = core::ptr::addr_of_mut!(ROOT).cast::<u64>();
    let identity_pdpt_ptr = core::ptr::addr_of_mut!(IDENTITY_PDPT).cast::<u64>();
    let identity_directory_ptr = core::ptr::addr_of_mut!(IDENTITY_DIRECTORY).cast::<u64>();
    let stack_pdpt_ptr = core::ptr::addr_of_mut!(STACK_PDPT).cast::<u64>();
    let stack_directory_ptr = core::ptr::addr_of_mut!(STACK_DIRECTORY).cast::<u64>();
    let stack_table_ptr = core::ptr::addr_of_mut!(STACK_TABLE).cast::<u64>();
    let root_phys = translate(root_ptr as u64, previous_cr3, physical_offset)? & PHYS_MASK;
    let identity_pdpt_phys =
        translate(identity_pdpt_ptr as u64, previous_cr3, physical_offset)? & PHYS_MASK;
    let identity_directory_phys =
        translate(identity_directory_ptr as u64, previous_cr3, physical_offset)? & PHYS_MASK;
    let stack_pdpt_phys =
        translate(stack_pdpt_ptr as u64, previous_cr3, physical_offset)? & PHYS_MASK;
    let stack_directory_phys =
        translate(stack_directory_ptr as u64, previous_cr3, physical_offset)? & PHYS_MASK;
    let stack_table_phys =
        translate(stack_table_ptr as u64, previous_cr3, physical_offset)? & PHYS_MASK;
    if [
        root_phys,
        identity_pdpt_phys,
        identity_directory_phys,
        stack_pdpt_phys,
        stack_directory_phys,
        stack_table_phys,
    ]
    .iter()
    .any(|p| p & (PAGE_SIZE - 1) != 0)
    {
        return Err("static page-table frame is not page aligned");
    }

    let stack_top = stack_bottom + stack_len;
    let pml4_i = ((stack_bottom >> 39) & 0x1ff) as usize;
    let pdpt_i = ((stack_bottom >> 30) & 0x1ff) as usize;
    let pd_i = ((stack_bottom >> 21) & 0x1ff) as usize;
    if pml4_i == 0
        || pml4_i == 2
        || ((stack_top - 1) >> 39) & 0x1ff != pml4_i as u64
        || ((stack_top - 1) >> 30) & 0x1ff != pdpt_i as u64
        || ((stack_top - 1) >> 21) & 0x1ff != pd_i as u64
    {
        return Err("boot stack crosses unsupported page-table region");
    }

    unsafe {
        for i in 0..512 {
            root_ptr.add(i).write_volatile(0);
            identity_pdpt_ptr.add(i).write_volatile(0);
            identity_directory_ptr.add(i).write_volatile(0);
            stack_pdpt_ptr.add(i).write_volatile(0);
            stack_directory_ptr.add(i).write_volatile(0);
            stack_table_ptr.add(i).write_volatile(0);
        }
        for i in 0..MAP_ENTRIES {
            identity_directory_ptr
                .add(i)
                .write_volatile((i as u64 * TWO_MIB) | PRESENT | WRITABLE | HUGE);
        }
        // Keep only the bootloader's supervisor-only kernel-image subtree. All
        // mappings used for the stack and later isolation tests are ProtoOS-owned.
        root_ptr
            .add(0)
            .write_volatile(identity_pdpt_phys | PRESENT | WRITABLE);
        root_ptr.add(2).write_volatile(old_kernel_entry & !USER);
        root_ptr
            .add(pml4_i)
            .write_volatile(stack_pdpt_phys | PRESENT | WRITABLE);
        root_ptr.add(128).write_volatile(old_physical_entry & !USER);
        identity_pdpt_ptr
            .add(0)
            .write_volatile(identity_directory_phys | PRESENT | WRITABLE);
        stack_pdpt_ptr
            .add(pdpt_i)
            .write_volatile(stack_directory_phys | PRESENT | WRITABLE);
        stack_directory_ptr
            .add(pd_i)
            .write_volatile(stack_table_phys | PRESENT | WRITABLE);
    }

    // Copy actual physical frames from the bootloader's existing stack mapping.
    // The guard page remains absent; stack leaves are supervisor-writable and NX.
    let first_page = stack_bottom & !(PAGE_SIZE - 1);
    let last_page = (stack_top - 1) & !(PAGE_SIZE - 1);
    let mut page = first_page;
    loop {
        let old_pte = walk_entry(page, previous_cr3, physical_offset)?;
        if old_pte & PRESENT == 0 {
            return Err("boot stack page missing in bootloader tables");
        }
        let index = ((page >> 12) & 0x1ff) as usize;
        unsafe {
            stack_table_ptr
                .add(index)
                .write_volatile((old_pte & PHYS_MASK) | PRESENT | WRITABLE | NX);
        }
        if page == last_page {
            break;
        }
        page += PAGE_SIZE;
    }

    let mut cr0: u64;
    unsafe {
        asm!("mov {}, cr0", out(reg) cr0, options(nomem, nostack, preserves_flags));
    }
    cr0 |= 1 << 16; // CR0.WP honors supervisor read-only mappings.
    unsafe {
        core::ptr::addr_of_mut!(PHYSICAL_OFFSET).write_volatile(physical_offset);
        asm!("mov cr0, {}", in(reg) cr0, options(nostack, preserves_flags));
    }
    unsafe {
        asm!("mov cr3, {}", in(reg) root_phys, options(nostack, preserves_flags));
    }
    let active_cr3: u64;
    unsafe {
        asm!("mov {}, cr3", out(reg) active_cr3, options(nomem, nostack, preserves_flags));
    }
    if active_cr3 & PHYS_MASK != root_phys {
        return Err("CR3 readback did not match ProtoOS root table");
    }

    let supervisor_only = unsafe {
        root_ptr.add(0).read_volatile() & USER == 0
            && root_ptr.add(2).read_volatile() & USER == 0
            && stack_table_ptr
                .add(((stack_bottom >> 12) & 0x1ff) as usize)
                .read_volatile()
                & USER
                == 0
            && identity_directory_ptr.read_volatile() & USER == 0
    };

    Ok(PagingReport {
        previous_cr3,
        active_cr3,
        kernel_offset,
        identity_mapped_bytes: GUEST_RAM,
        stack_mapped_bytes: stack_len,
        supervisor_only,
    })
}

pub fn physical_address(virtual_address: u64) -> Result<u64, &'static str> {
    let physical_offset = unsafe { core::ptr::addr_of!(PHYSICAL_OFFSET).read_volatile() };
    if physical_offset == 0 {
        return Err("physical-memory offset is not initialized");
    }
    let cr3: u64;
    unsafe {
        asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack, preserves_flags));
    }
    translate(virtual_address, cr3, physical_offset)
}

pub fn seed_supervisor_entries(root: *mut u64) {
    let active = core::ptr::addr_of!(ROOT).cast::<u64>();
    unsafe {
        for index in [0usize, 2, 3, 128] {
            root.add(index)
                .write_volatile(active.add(index).read_volatile() & !USER);
        }
    }
}

pub fn activate(root_physical: u64) {
    unsafe {
        asm!("mov cr3, {}", in(reg) root_physical, options(nostack, preserves_flags));
    }
}

pub fn kernel_root_physical() -> Result<u64, &'static str> {
    physical_address(core::ptr::addr_of!(ROOT) as u64).map(|p| p & PHYS_MASK)
}

pub fn reserved_table_frames() -> Result<[u64; 6], &'static str> {
    Ok([
        page_phys_addr(core::ptr::addr_of!(ROOT) as u64)?,
        page_phys_addr(core::ptr::addr_of!(IDENTITY_PDPT) as u64)?,
        page_phys_addr(core::ptr::addr_of!(IDENTITY_DIRECTORY) as u64)?,
        page_phys_addr(core::ptr::addr_of!(STACK_PDPT) as u64)?,
        page_phys_addr(core::ptr::addr_of!(STACK_DIRECTORY) as u64)?,
        page_phys_addr(core::ptr::addr_of!(STACK_TABLE) as u64)?,
    ])
}

pub unsafe fn zero_physical_frame(physical: u64) -> Result<(), &'static str> {
    if physical & (PAGE_SIZE - 1) != 0 || physical >= GUEST_RAM {
        return Err("allocator frame outside identity-mapped RAM");
    }
    let offset = unsafe { core::ptr::addr_of!(PHYSICAL_OFFSET).read_volatile() };
    if offset == 0 || offset.checked_add(physical).is_none() {
        return Err("physical-memory mapping unavailable for zeroing");
    }
    unsafe {
        core::ptr::write_bytes((offset + physical) as *mut u8, 0, PAGE_SIZE as usize);
    }
    Ok(())
}

pub unsafe fn copy_to_physical(physical: u64, source: &[u8]) -> Result<(), &'static str> {
    if physical & (PAGE_SIZE - 1) != 0 || physical >= GUEST_RAM || source.len() > PAGE_SIZE as usize
    {
        return Err("physical copy outside one guest RAM frame");
    }
    let offset = unsafe { core::ptr::addr_of!(PHYSICAL_OFFSET).read_volatile() };
    let end = offset
        .checked_add(physical)
        .and_then(|p| p.checked_add(source.len() as u64))
        .ok_or("physical copy address overflow")?;
    let limit = offset
        .checked_add(GUEST_RAM)
        .ok_or("physical-memory view overflow")?;
    if offset == 0 || end > limit {
        return Err("physical-memory view unavailable");
    }
    unsafe {
        core::ptr::copy_nonoverlapping(
            source.as_ptr(),
            (offset + physical) as *mut u8,
            source.len(),
        );
    }
    Ok(())
}

fn page_phys_addr(virtual_address: u64) -> Result<u64, &'static str> {
    Ok(physical_address(virtual_address)? & PHYS_MASK)
}

fn phys_ptr<T>(offset: u64, physical: u64) -> *const T {
    (offset + physical) as *const T
}

fn translate(address: u64, cr3: u64, physical_offset: u64) -> Result<u64, &'static str> {
    let pml4 = phys_ptr::<u64>(physical_offset, cr3 & PHYS_MASK);
    let pml4e = unsafe { pml4.add(((address >> 39) & 0x1ff) as usize).read_volatile() };
    if pml4e & PRESENT == 0 {
        return Err("virtual address absent in bootloader PML4");
    }
    let pdpt = phys_ptr::<u64>(physical_offset, pml4e & PHYS_MASK);
    let pdpte = unsafe { pdpt.add(((address >> 30) & 0x1ff) as usize).read_volatile() };
    if pdpte & PRESENT == 0 {
        return Err("virtual address absent in bootloader PDPT");
    }
    if pdpte & HUGE != 0 {
        return Ok((pdpte & 0x000f_ffff_c000_0000) | (address & 0x3fff_ffff));
    }
    let directory = phys_ptr::<u64>(physical_offset, pdpte & PHYS_MASK);
    let pde = unsafe {
        directory
            .add(((address >> 21) & 0x1ff) as usize)
            .read_volatile()
    };
    if pde & PRESENT == 0 {
        return Err("virtual address absent in bootloader PD");
    }
    if pde & HUGE != 0 {
        return Ok((pde & 0x000f_ffff_ffe0_0000) | (address & 0x1f_ffff));
    }
    let table = phys_ptr::<u64>(physical_offset, pde & PHYS_MASK);
    let pte = unsafe {
        table
            .add(((address >> 12) & 0x1ff) as usize)
            .read_volatile()
    };
    if pte & PRESENT == 0 {
        return Err("virtual address absent in bootloader PT");
    }
    Ok((pte & PHYS_MASK) | (address & (PAGE_SIZE - 1)))
}

fn walk_entry(address: u64, cr3: u64, physical_offset: u64) -> Result<u64, &'static str> {
    let pml4 = phys_ptr::<u64>(physical_offset, cr3 & PHYS_MASK);
    let pml4e = unsafe { pml4.add(((address >> 39) & 0x1ff) as usize).read_volatile() };
    if pml4e & PRESENT == 0 {
        return Err("stack virtual address missing from PML4");
    }
    let pdpt = phys_ptr::<u64>(physical_offset, pml4e & PHYS_MASK);
    let pdpte = unsafe { pdpt.add(((address >> 30) & 0x1ff) as usize).read_volatile() };
    if pdpte & PRESENT == 0 || pdpte & HUGE != 0 {
        return Err("stack PDPT entry missing or huge");
    }
    let directory = phys_ptr::<u64>(physical_offset, pdpte & PHYS_MASK);
    let pde = unsafe {
        directory
            .add(((address >> 21) & 0x1ff) as usize)
            .read_volatile()
    };
    if pde & PRESENT == 0 || pde & HUGE != 0 {
        return Err("stack PDE missing or huge");
    }
    let table = phys_ptr::<u64>(physical_offset, pde & PHYS_MASK);
    Ok(unsafe {
        table
            .add(((address >> 12) & 0x1ff) as usize)
            .read_volatile()
    })
}
