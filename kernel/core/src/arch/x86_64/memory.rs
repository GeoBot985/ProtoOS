//! M-02 bounded frame ownership bridge for the existing x86-64 test contexts.
use super::{contexts::Context, paging};
use crate::frames::{self, Error, FrameAllocator, Lease, Region, RegionKind};
use bootloader_api::{BootInfo, info::MemoryRegionKind};

static mut MAP_COPY: [Region; frames::MAP_CAPACITY] = [Region {
    start: 0,
    end: 0,
    kind: RegionKind::Unknown,
}; frames::MAP_CAPACITY];
static mut MAP_COUNT: usize = 0;
static mut ALLOCATOR: FrameAllocator = FrameAllocator::new();

#[derive(Clone, Copy)]
pub struct BootSnapshot {
    pub map_count: usize,
    pub kernel_addr: u64,
    pub kernel_len: u64,
    pub stack_bottom: u64,
    pub stack_len: u64,
    pub ramdisk_virtual: u64,
    pub ramdisk_physical: u64,
    pub ramdisk_len: u64,
}

pub fn capture_boot_map(info: &BootInfo) -> Result<BootSnapshot, &'static str> {
    frames::check_capacity(info.memory_regions.len(), 0).map_err(map_error)?;
    let out = core::ptr::addr_of_mut!(MAP_COPY).cast::<Region>();
    for (index, region) in info.memory_regions.iter().enumerate() {
        let kind = match region.kind {
            MemoryRegionKind::Usable => RegionKind::Usable,
            MemoryRegionKind::Bootloader => RegionKind::Reserved,
            MemoryRegionKind::UnknownBios(_) | MemoryRegionKind::UnknownUefi(_) => {
                RegionKind::Unknown
            }
            _ => RegionKind::Unknown,
        };
        unsafe {
            out.add(index).write_volatile(Region {
                start: region.start,
                end: region.end,
                kind,
            });
        }
    }
    unsafe {
        core::ptr::addr_of_mut!(MAP_COUNT).write_volatile(info.memory_regions.len());
    }
    Ok(BootSnapshot {
        map_count: info.memory_regions.len(),
        kernel_addr: info.kernel_addr,
        kernel_len: info.kernel_len,
        stack_bottom: info.kernel_stack_bottom,
        stack_len: info.kernel_stack_len,
        ramdisk_virtual: info.ramdisk_addr.into_option().unwrap_or(0),
        ramdisk_physical: 0,
        ramdisk_len: info.ramdisk_len,
    })
}

pub fn ramdisk_range_is_reserved(start: u64, length: u64) -> bool {
    range_is_nonusable(start, length)
}

pub fn range_is_nonusable(start: u64, length: u64) -> bool {
    let Some(end) = start.checked_add(length) else {
        return false;
    };
    if length == 0 || end <= start {
        return false;
    }
    let maps = core::ptr::addr_of!(MAP_COPY).cast::<Region>();
    let map_count = unsafe { core::ptr::addr_of!(MAP_COUNT).read_volatile() };
    let mut cursor = start;
    while cursor < end {
        let mut found = false;
        // The memory map is sorted by the pinned bootloader. Require complete
        // coverage by non-usable regions; holes and usable overlaps fail closed.
        let mut index = 0usize;
        while index < map_count {
            let region = unsafe { maps.add(index).read_volatile() };
            if region.start <= cursor && cursor < region.end {
                if region.kind == RegionKind::Usable {
                    return false;
                }
                cursor = region.end.min(end);
                found = true;
                break;
            }
            index += 1;
        }
        if !found {
            return false;
        }
    }
    true
}

/// The frame allocator can only hand out frames inside regions marked usable.
/// This predicate verifies that a device range has no overlap with any such
/// region, even when firmware omits the device address from its RAM map.
pub fn range_is_not_usable(start: u64, length: u64) -> bool {
    let Some(end) = start.checked_add(length) else {
        return false;
    };
    if length == 0 || end <= start {
        return false;
    }
    let maps = core::ptr::addr_of!(MAP_COPY).cast::<Region>();
    let map_count = unsafe { core::ptr::addr_of!(MAP_COUNT).read_volatile() };
    for index in 0..map_count {
        let region = unsafe { maps.add(index).read_volatile() };
        if region.kind == RegionKind::Usable && start < region.end && region.start < end {
            return false;
        }
    }
    true
}

pub fn report_boot_map(count: usize) {
    let maps = core::ptr::addr_of!(MAP_COPY).cast::<Region>();
    for index in 0..count {
        let region = unsafe { maps.add(index).read_volatile() };
        let kind = match region.kind {
            RegionKind::Usable => "USABLE",
            RegionKind::Reserved => "RESERVED",
            RegionKind::Unknown => "UNKNOWN",
        };
        crate::serial::hex("M02|MAP|START|", region.start);
        crate::serial::hex("M02|MAP|END|", region.end);
        crate::serial::hex("M02|MAP|INDEX|", index as u64);
        crate::serial::line(match kind {
            "USABLE" => "M02|MAP|KIND|USABLE",
            "RESERVED" => "M02|MAP|KIND|RESERVED",
            _ => "M02|MAP|KIND|UNKNOWN",
        });
    }
}

pub unsafe fn initialize(
    snapshot: BootSnapshot,
    contexts: [Context; 2],
) -> Result<(), &'static str> {
    if snapshot.map_count > frames::MAP_CAPACITY {
        return Err("captured memory map count invalid");
    }
    let mut reserved = [(0u64, 0u64); frames::RESERVED_CAPACITY];
    let mut used = 0usize;
    let mut push = |start: u64, length: u64| -> Result<(), &'static str> {
        if length == 0 {
            return Ok(());
        }
        let end = frames::checked_end(start, length).map_err(map_error)?;
        if used == frames::RESERVED_CAPACITY {
            return Err("reserved range capacity exceeded");
        }
        reserved[used] = (start, end);
        used += 1;
        Ok(())
    };

    push(snapshot.kernel_addr, snapshot.kernel_len)?;
    push(snapshot.ramdisk_physical, snapshot.ramdisk_len)?;
    // The BIOS reports low conventional memory as usable even though the
    // interrupt vectors and BIOS data occupy its first pages. Keep the full
    // legacy low-memory window out of the allocator.
    push(0, 1024 * 1024)?;
    let stack_end = snapshot
        .stack_bottom
        .checked_add(snapshot.stack_len)
        .ok_or("stack bounds overflow")?;
    let mut va = snapshot.stack_bottom & !(frames::PAGE_SIZE - 1);
    while va < stack_end {
        let physical = paging::physical_address(va)
            .map_err(|_| "kernel stack frame translation failed")?
            & !(frames::PAGE_SIZE - 1);
        push(physical, frames::PAGE_SIZE)?;
        va = va
            .checked_add(frames::PAGE_SIZE)
            .ok_or("stack page iteration overflow")?;
    }
    for physical in
        paging::reserved_table_frames().map_err(|_| "static page-table translation failed")?
    {
        push(physical, frames::PAGE_SIZE)?;
    }
    for context in contexts {
        for physical in context.reserved_frames {
            push(physical, frames::PAGE_SIZE)?;
        }
    }
    let allocator_va = core::ptr::addr_of!(ALLOCATOR) as u64;
    let allocator_phys = paging::physical_address(allocator_va)
        .map_err(|_| "allocator metadata translation failed")?;
    push(
        allocator_phys,
        core::mem::size_of::<FrameAllocator>() as u64,
    )?;

    let maps = core::ptr::addr_of!(MAP_COPY).cast::<Region>();
    let map_slice = unsafe { core::slice::from_raw_parts(maps, snapshot.map_count) };
    let allocator = core::ptr::addr_of_mut!(ALLOCATOR);
    unsafe {
        (&mut *allocator)
            .initialize(map_slice, &reserved[..used])
            .map_err(map_error)?;
    }
    Ok(())
}

pub fn acquire(owner: u8) -> Result<(Lease, u64, u64), Error> {
    let allocator = core::ptr::addr_of_mut!(ALLOCATOR);
    let alloc_start = read_tsc();
    let lease = unsafe { (&mut *allocator).acquire(owner)? };
    let allocation_ticks = read_tsc().wrapping_sub(alloc_start);
    let physical = FrameAllocator::frame_physical(lease);
    let zero_start = read_tsc();
    if unsafe { paging::zero_physical_frame(physical) }.is_err() {
        let _ = unsafe { (&mut *allocator).release(lease) };
        return Err(Error::UnsupportedRange);
    }
    let zero_ticks = read_tsc().wrapping_sub(zero_start);
    Ok((lease, allocation_ticks, zero_ticks))
}

pub fn read_tsc() -> u64 {
    let low: u32;
    let high: u32;
    unsafe {
        core::arch::asm!("lfence", "rdtsc", out("eax") low, out("edx") high, options(nomem, nostack, preserves_flags));
    }
    ((high as u64) << 32) | low as u64
}

pub fn validate_map(lease: Lease) -> Result<(), Error> {
    unsafe { (&*core::ptr::addr_of!(ALLOCATOR)).validate_map(lease) }
}

pub fn validate_unmap(lease: Lease) -> Result<(), Error> {
    unsafe { (&*core::ptr::addr_of!(ALLOCATOR)).validate_unmap(lease) }
}

pub fn validate_live(lease: Lease) -> Result<(), Error> {
    unsafe { (&*core::ptr::addr_of!(ALLOCATOR)).validate_live(lease) }
}

pub fn frame_is_free(frame: u32) -> Result<bool, Error> {
    unsafe { (&*core::ptr::addr_of!(ALLOCATOR)).frame_is_free(frame) }
}

pub fn mark_mapped(lease: Lease, mapped: bool) -> Result<(), Error> {
    unsafe { (&mut *core::ptr::addr_of_mut!(ALLOCATOR)).set_mapped(lease, mapped) }
}

pub fn release(lease: Lease) -> Result<(), Error> {
    unsafe { (&mut *core::ptr::addr_of_mut!(ALLOCATOR)).release(lease) }
}

pub fn counts() -> (usize, usize, usize) {
    let a = unsafe { &*core::ptr::addr_of!(ALLOCATOR) };
    (a.free_count(), a.owned_count(), a.mapped_count())
}

pub fn owner_counts(owner: u8) -> (usize, usize) {
    unsafe { (&*core::ptr::addr_of!(ALLOCATOR)).owner_counts(owner) }
}

pub fn high_water() -> usize {
    unsafe { (&*core::ptr::addr_of!(ALLOCATOR)).high_water() }
}

fn map_error(error: Error) -> &'static str {
    match error {
        Error::InvalidRange => "invalid physical memory range",
        Error::UnsupportedRange => "physical range exceeds M-02 frame bound",
        Error::Capacity => "allocator metadata capacity exceeded",
        Error::OutOfFrames => "no eligible physical frames",
        Error::InvalidFrame => "invalid physical frame index",
        Error::ReservedFrame => "attempt to use reserved frame",
        Error::WrongOwner => "physical frame owner mismatch",
        Error::StaleGeneration => "stale physical frame generation",
        Error::AlreadyReleased => "physical frame is not allocated",
        Error::StillMapped => "physical frame remains mapped",
        Error::InvalidMapping => "invalid physical frame mapping state",
    }
}
