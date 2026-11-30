//! Bounded M-04 fw_cfg input and fixed task-A ELF image preparation.
use crate::{
    arch::x86_64::{contexts, memory, paging},
    frames::{Lease, PAGE_SIZE},
};
use core::arch::asm;
use protoos_elf64::{MAX_LOAD_PAGES, MAX_SEGMENTS, PAGE, Plan, Segment, TASK_A_END};

const SELECTOR_PORT: u16 = 0x510;
const DATA_PORT: u16 = 0x511;
const MAX_DIR_BYTES: usize = 4 + protoos_fwcfg::MAX_ENTRIES * protoos_fwcfg::ENTRY_BYTES;
const STACK_VA: u64 = TASK_A_END - PAGE;
const GUARD_VA: u64 = TASK_A_END - 2 * PAGE;

static mut DIRECTORY: [u8; MAX_DIR_BYTES] = [0; MAX_DIR_BYTES];
static mut PAYLOAD: [u8; protoos_fwcfg::MAX_PAYLOAD] = [0; protoos_fwcfg::MAX_PAYLOAD];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Failure {
    Firmware,
    Directory(protoos_fwcfg::Error),
    Elf(protoos_elf64::Error),
    Mapping,
    Injected(&'static str),
}

pub fn inject_at(stage: &str) -> bool {
    option_env!("PROTOOS_M04_FAIL_AT") == Some(stage)
}

pub fn run(user_contexts: [contexts::Context; 2], kernel_root: u64) -> ! {
    crate::serial::line("M04|START");
    crate::serial::hex(
        "M04|RESOURCE|PAYLOAD_STAGING_BYTES|",
        protoos_fwcfg::MAX_PAYLOAD as u64,
    );
    crate::serial::hex(
        "M04|RESOURCE|DIRECTORY_STAGING_BYTES|",
        MAX_DIR_BYTES as u64,
    );
    crate::serial::hex(
        "M04|RESOURCE|LOADED_IMAGE_BYTES|",
        core::mem::size_of::<LoadedImage>() as u64,
    );
    crate::serial::hex(
        "M04|RESOURCE|LEASE_ARRAY_BYTES|",
        core::mem::size_of::<[Option<Lease>; MAX_LOAD_PAGES + 1]>() as u64,
    );
    crate::serial::hex(
        "M04|RESOURCE|MAX_APPLICATION_FRAMES|",
        (MAX_LOAD_PAGES + 1) as u64,
    );
    crate::serial::hex("M04|RESOURCE|APPLICATION_STACK_BYTES|", PAGE);
    crate::serial::hex("M04|RESOURCE|GUARD_BYTES|", PAGE);
    let before = memory::counts();
    let image = match load_from_fwcfg(user_contexts[0], kernel_root) {
        Err(Failure::Injected(stage)) => {
            verify_rollback(user_contexts[0], before);
            crate::serial::line(match stage {
                "frame-acquisition" => "M04|INJECT|STAGE|frame-acquisition",
                "image-copy" => "M04|INJECT|STAGE|image-copy",
                "page-mapping" => "M04|INJECT|STAGE|page-mapping",
                "permission-check" => "M04|INJECT|STAGE|permission-check",
                _ => "M04|FAIL|UNKNOWN_INJECTION",
            });
            crate::serial::line("M04|REJECT|NO_TASK_A_ENTRY|PASS");
            crate::serial::line("M04|ROLLBACK|ACCOUNTING|PASS");
            crate::serial::line("M04|SCENARIO|ROLLBACK|PASS");
            crate::serial::line("M04|BOOT|PASS");
            crate::exit_qemu(0x10)
        }
        Err(Failure::Elf(error)) => {
            let category = match error {
                protoos_elf64::Error::Unsupported => "UNSUPPORTED_FORMAT",
                protoos_elf64::Error::Header => "MALFORMED_HEADER",
                protoos_elf64::Error::Truncated => "TRUNCATED",
                protoos_elf64::Error::Bounds => "BOUNDS",
                protoos_elf64::Error::Layout => "INVALID_LAYOUT",
                protoos_elf64::Error::Overlap => "OVERLAPPING_PAGES",
                protoos_elf64::Error::Permissions => "INVALID_PERMISSIONS",
                protoos_elf64::Error::Entry => "INVALID_ENTRY",
                protoos_elf64::Error::Capacity => "CAPACITY",
                protoos_elf64::Error::TooLarge => "TOO_LARGE",
            };
            if memory::counts() != before {
                crate::serial::line("M04|FAIL|INVALID_LOAD_ALLOCATED");
                crate::exit_qemu(0x11);
            }
            crate::serial::line("M04|REJECT|BEFORE_FRAME_ACQUIRE|PASS");
            crate::serial::line("M04|REJECT|NO_TASK_A_ENTRY|PASS");
            crate::serial::line("M04|REJECT|ELF_VALIDATION|PASS");
            crate::serial::hex("M04|REJECT|ERROR_CODE|", error as u64);
            let _ = category;
            crate::serial::line("M04|SCENARIO|INVALID|PASS");
            crate::serial::line("M04|BOOT|PASS");
            crate::exit_qemu(0x10)
        }
        Ok(image) => image,
        Err(_) => {
            crate::serial::line("M04|FAIL|VALID_APPLICATION_REJECTED");
            crate::exit_qemu(0x11)
        }
    };
    crate::serial::line("M04|ELF|VALIDATED|BEFORE_ENTRY");
    crate::arch::x86_64::m03::run_application(user_contexts, kernel_root, image, before);
    if memory::counts() != before {
        crate::serial::line("M04|FAIL|FINAL_FRAME_ACCOUNTING");
        crate::exit_qemu(0x11);
    }
    crate::serial::line("M04|MEMORY|FINAL_ACCOUNTING|PASS");
    crate::serial::line("M04|BOOT|PASS");
    crate::exit_qemu(0x10)
}

#[derive(Clone, Copy)]
pub struct LoadedImage {
    pub plan: Plan,
    pub pages: [u64; MAX_LOAD_PAGES + 1],
    pub leases: [Option<Lease>; MAX_LOAD_PAGES + 1],
    pub page_flags: [u32; MAX_LOAD_PAGES + 1],
    pub pte_mapped: [bool; MAX_LOAD_PAGES + 1],
    pub allocator_mapped: [bool; MAX_LOAD_PAGES + 1],
    pub page_count: usize,
    pub entry: u64,
    pub stack_top: u64,
    pub payload_size: usize,
}

impl LoadedImage {
    const fn empty() -> Self {
        Self {
            plan: Plan {
                entry: 0,
                segments: [Segment {
                    offset: 0,
                    vaddr: 0,
                    filesz: 0,
                    memsz: 0,
                    flags: 0,
                }; MAX_SEGMENTS],
                segment_count: 0,
                page_count: 0,
            },
            pages: [0; MAX_LOAD_PAGES + 1],
            leases: [None; MAX_LOAD_PAGES + 1],
            page_flags: [0; MAX_LOAD_PAGES + 1],
            pte_mapped: [false; MAX_LOAD_PAGES + 1],
            allocator_mapped: [false; MAX_LOAD_PAGES + 1],
            page_count: 0,
            entry: 0,
            stack_top: 0,
            payload_size: 0,
        }
    }
}

pub fn load_from_fwcfg(
    context: contexts::Context,
    kernel_root: u64,
) -> Result<LoadedImage, Failure> {
    let size = unsafe { read_target_payload()? };
    let payload = unsafe { &PAYLOAD[..size] };
    let digest = protoos_elf64::sha256(payload);
    for (index, chunk) in digest.chunks_exact(8).enumerate() {
        let value = u64::from_be_bytes(chunk.try_into().unwrap());
        crate::serial::hex(
            match index {
                0 => "M04|PAYLOAD_SHA256|0|",
                1 => "M04|PAYLOAD_SHA256|1|",
                2 => "M04|PAYLOAD_SHA256|2|",
                _ => "M04|PAYLOAD_SHA256|3|",
            },
            value,
        );
    }
    let plan = protoos_elf64::parse(payload).map_err(Failure::Elf)?;
    if plan.page_count > MAX_LOAD_PAGES {
        return Err(Failure::Elf(protoos_elf64::Error::Layout));
    }
    let mut image = LoadedImage::empty();
    image.plan = plan;
    image.entry = plan.entry;
    image.stack_top = STACK_VA + PAGE;
    image.payload_size = size;

    contexts::validate_application_slots(context, &plan, STACK_VA, GUARD_VA)
        .map_err(|_| Failure::Mapping)?;
    // The full immutable load plan and every target page slot are validated before mutation.
    contexts::clear_task_a_static_mappings(context, kernel_root).map_err(|_| Failure::Mapping)?;
    let result = populate_image(context, kernel_root, payload, &plan, &mut image);
    if let Err(error) = result {
        rollback_image(context, context, kernel_root, &mut image);
        return Err(error);
    }
    let mappings_valid = (0..image.page_count).all(|index| {
        image.leases[index].is_some_and(|lease| {
            contexts::validate_application_page(
                context,
                image.pages[index],
                lease,
                image.page_flags[index],
            )
            .is_ok()
        })
    });
    let guard_valid = contexts::application_page_absent(context, GUARD_VA) == Ok(true);
    if !mappings_valid || !guard_valid {
        rollback_image(context, context, kernel_root, &mut image);
        return Err(Failure::Mapping);
    }
    for index in 0..image.page_count {
        crate::serial::hex("M04|MAP|PAGE_VA|", image.pages[index]);
        crate::serial::hex("M04|MAP|PAGE_FLAGS|", image.page_flags[index] as u64);
    }
    crate::serial::line("M04|MAP|GUARD|UNMAPPED");
    crate::serial::hex("M04|LOAD|ENTRY|", image.entry);
    crate::serial::hex("M04|LOAD|IMAGE_PAGES|", plan.page_count as u64);
    crate::serial::hex("M04|LOAD|TOTAL_PAGES|", image.page_count as u64);
    crate::serial::hex("M04|LOAD|INPUT_BYTES|", size as u64);
    Ok(image)
}

fn verify_rollback(restoration_context: contexts::Context, baseline: (usize, usize, usize)) {
    if memory::counts() != baseline
        || !contexts::task_a_static_mappings_restored(restoration_context)
    {
        crate::serial::line("M04|FAIL|ROLLBACK_STATE_MISMATCH");
        crate::exit_qemu(0x11);
    }
}

pub fn rollback_for_lifecycle_injection(
    application_context: contexts::Context,
    restoration_context: contexts::Context,
    kernel_root: u64,
    image: &mut LoadedImage,
    baseline: (usize, usize, usize),
    stage: &'static str,
) -> ! {
    rollback_image(application_context, restoration_context, kernel_root, image);
    verify_rollback(restoration_context, baseline);
    crate::serial::line(match stage {
        "entry-frame" | "entry-frame-validation" => "M04|INJECT|STAGE|entry-frame",
        _ => "M04|INJECT|STAGE|task-registration",
    });
    crate::serial::line("M04|REJECT|NO_TASK_A_ENTRY|PASS");
    crate::serial::line("M04|ROLLBACK|ACCOUNTING|PASS");
    crate::serial::line("M04|SCENARIO|ROLLBACK|PASS");
    crate::serial::line("M04|BOOT|PASS");
    crate::exit_qemu(0x10)
}

fn populate_image(
    context: contexts::Context,
    _kernel_root: u64,
    payload: &[u8],
    plan: &Plan,
    image: &mut LoadedImage,
) -> Result<(), Failure> {
    for segment in &plan.segments[..plan.segment_count] {
        let page_start = segment.vaddr & !(PAGE - 1);
        let page_end = segment
            .vaddr
            .checked_add(segment.memsz)
            .and_then(|v| v.checked_add(PAGE - 1))
            .ok_or(Failure::Elf(protoos_elf64::Error::Bounds))?
            & !(PAGE - 1);
        let mut va = page_start;
        while va < page_end {
            let index = image.page_count;
            if index >= MAX_LOAD_PAGES {
                return Err(Failure::Elf(protoos_elf64::Error::Capacity));
            }
            let (lease, _, _) = memory::acquire(1).map_err(|_| Failure::Mapping)?;
            image.leases[index] = Some(lease);
            image.pages[index] = va;
            image.page_flags[index] = segment.flags;
            image.page_count += 1;
            if image.page_count == 1 && inject_at("frame-acquisition") {
                return Err(Failure::Injected("frame-acquisition"));
            }
            let page_off = va - segment.vaddr;
            let copy_start = page_off.min(segment.filesz);
            let copy_len = (segment.filesz - copy_start).min(PAGE) as usize;
            if copy_len > 0 {
                let src_start =
                    usize::try_from(segment.offset + copy_start).map_err(|_| Failure::Mapping)?;
                let src_end = src_start.checked_add(copy_len).ok_or(Failure::Mapping)?;
                unsafe {
                    paging::copy_to_physical(
                        lease.frame as u64 * PAGE_SIZE,
                        &payload[src_start..src_end],
                    )
                }
                .map_err(|_| Failure::Mapping)?;
            }
            if copy_len > 0 && inject_at("image-copy") {
                return Err(Failure::Injected("image-copy"));
            }
            contexts::map_application_page(context, va, lease, segment.flags)
                .map_err(|_| Failure::Mapping)?;
            image.pte_mapped[index] = true;
            if inject_at("page-mapping") {
                return Err(Failure::Injected("page-mapping"));
            }
            if inject_at("permission-check") {
                return Err(Failure::Injected("permission-check"));
            }
            contexts::validate_application_page(context, va, lease, segment.flags)
                .map_err(|_| Failure::Mapping)?;
            memory::mark_mapped(lease, true).map_err(|_| Failure::Mapping)?;
            image.allocator_mapped[index] = true;
            va += PAGE;
        }
    }
    if image.page_count != plan.page_count {
        return Err(Failure::Mapping);
    }
    if image.pages[..image.page_count].contains(&GUARD_VA)
        || image.pages[..image.page_count].contains(&STACK_VA)
    {
        return Err(Failure::Elf(protoos_elf64::Error::Overlap));
    }
    let stack_lease = memory::acquire(1).map_err(|_| Failure::Mapping)?.0;
    let stack_index = image.page_count;
    image.leases[stack_index] = Some(stack_lease);
    image.pages[stack_index] = STACK_VA;
    image.page_flags[stack_index] = 6;
    image.page_count += 1;
    contexts::map_application_page(context, STACK_VA, stack_lease, 6)
        .map_err(|_| Failure::Mapping)?;
    image.pte_mapped[stack_index] = true;
    contexts::validate_application_page(context, STACK_VA, stack_lease, 6)
        .map_err(|_| Failure::Mapping)?;
    memory::mark_mapped(stack_lease, true).map_err(|_| Failure::Mapping)?;
    image.allocator_mapped[stack_index] = true;
    Ok(())
}

fn rollback_image(
    application_context: contexts::Context,
    restoration_context: contexts::Context,
    kernel_root: u64,
    image: &mut LoadedImage,
) {
    for index in (0..image.page_count).rev() {
        let Some(lease) = image.leases[index] else {
            continue;
        };
        if image.pte_mapped[index] {
            if contexts::unmap_application_page(
                application_context,
                image.pages[index],
                lease,
                kernel_root,
            )
            .is_err()
            {
                crate::serial::line("M04|ROLLBACK|FAIL|REVOCATION");
                crate::exit_qemu(0x11);
            }
            image.pte_mapped[index] = false;
        }
        if image.allocator_mapped[index] {
            if memory::mark_mapped(lease, false).is_err() {
                crate::serial::line("M04|ROLLBACK|FAIL|ACCOUNTING");
                crate::exit_qemu(0x11);
            }
            image.allocator_mapped[index] = false;
        }
        if memory::release(lease).is_err() {
            crate::serial::line("M04|ROLLBACK|FAIL|RELEASE");
            crate::exit_qemu(0x11);
        }
        image.leases[index] = None;
    }
    image.page_count = 0;
    if contexts::restore_task_a_static_mappings(restoration_context, kernel_root).is_err() {
        crate::serial::line("M04|ROLLBACK|FAIL|RESTORE_STATIC");
        crate::exit_qemu(0x11);
    }
    crate::serial::line("M04|ROLLBACK|PASS");
}

unsafe fn read_target_payload() -> Result<usize, Failure> {
    let mut signature = [0u8; 4];
    unsafe {
        read_item(0, &mut signature);
    }
    if !protoos_fwcfg::valid_signature(&signature) {
        return Err(Failure::Firmware);
    }
    let dir = core::ptr::addr_of_mut!(DIRECTORY).cast::<u8>();
    unsafe {
        select(protoos_fwcfg::DIRECTORY_SELECTOR);
    }
    let mut count_bytes = [0u8; 4];
    for b in &mut count_bytes {
        *b = unsafe { data_byte() };
    }
    let count = u32::from_be_bytes(count_bytes) as usize;
    if count > protoos_fwcfg::MAX_ENTRIES {
        return Err(Failure::Directory(protoos_fwcfg::Error::TooMany));
    }
    let len = protoos_fwcfg::checked_directory_length(count).map_err(Failure::Directory)?;
    unsafe {
        core::ptr::copy_nonoverlapping(count_bytes.as_ptr(), dir, 4);
    }
    for i in 4..len {
        unsafe {
            dir.add(i).write_volatile(data_byte());
        }
    }
    let target =
        protoos_fwcfg::find_target(unsafe { &DIRECTORY[..len] }).map_err(Failure::Directory)?;
    let payload = core::ptr::addr_of_mut!(PAYLOAD).cast::<u8>();
    unsafe {
        select(target.selector);
    }
    for i in 0..target.size {
        unsafe {
            payload.add(i).write_volatile(data_byte());
        }
    }
    Ok(target.size)
}

/// R3 reuses the bounded named fw_cfg transport while keeping PE validation
/// and mapping independent from the ELF64 loader.
pub unsafe fn read_r3_payload() -> Result<&'static [u8], Failure> {
    let size = unsafe { read_target_payload()? };
    Ok(unsafe { &PAYLOAD[..size] })
}

unsafe fn read_item(selector: u16, output: &mut [u8]) {
    unsafe {
        select(selector);
    }
    for byte in output {
        *byte = unsafe { data_byte() };
    }
}
unsafe fn select(selector: u16) {
    unsafe {
        asm!("out dx, ax", in("dx") SELECTOR_PORT, in("ax") selector, options(nomem, nostack, preserves_flags));
    }
}
unsafe fn data_byte() -> u8 {
    let value: u8;
    unsafe {
        asm!("in al, dx", in("dx") DATA_PORT, out("al") value, options(nomem, nostack, preserves_flags));
    }
    value
}
