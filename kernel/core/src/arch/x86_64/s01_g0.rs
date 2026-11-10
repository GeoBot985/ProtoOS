//! S-01 G0: bounded bootloader ramdisk mapping and isolation proof.
//! This module contains no filesystem parser or volume access.

use super::{contexts, exceptions, memory, paging};
use crate::frames::{Error, Lease};

const PAGE: u64 = 4096;
const RAMDISK_BASE: u64 = 0x0000_0200_0000_0000;

pub fn after_cr3(
    physical_start: u64,
    length: u64,
    bootloader_virtual: u64,
    physical_offset: u64,
    users: [contexts::Context; 2],
    kernel_root: u64,
) {
    if physical_start == 0
        || length < PAGE + 1
        || length > 64 * 1024 * 1024
        || bootloader_virtual != RAMDISK_BASE
        || !memory::ramdisk_range_is_reserved(physical_start, length)
    {
        fail("ramdisk-bounds-or-reservation");
    }
    crate::serial::line("S01|G0|OLD_BOOTINFO_POINTER_NOT_USED|PASS");

    for offset in [0u64, PAGE - 1, PAGE, length - 1] {
        let virtual_address = RAMDISK_BASE + offset;
        let expected_physical = physical_start + offset;
        let actual_physical = paging::physical_address(virtual_address).unwrap_or(u64::MAX);
        if actual_physical != expected_physical {
            crate::serial::hex("S01|G0|DEBUG|VA|", virtual_address);
            crate::serial::hex("S01|G0|DEBUG|EXPECTED_PA|", expected_physical);
            crate::serial::hex("S01|G0|DEBUG|ACTUAL_PA|", actual_physical);
            fail("ramdisk-page-translation");
        }
        let observed = unsafe { (virtual_address as *const u8).read_volatile() };
        let physical_view =
            unsafe { ((physical_offset + expected_physical) as *const u8).read_volatile() };
        if observed != physical_view || (length == 8193 && observed != specimen_byte(offset)) {
            fail("ramdisk-boundary-content");
        }
    }
    crate::serial::line("S01|G0|POST_CR3_BOUNDARY_READS|PASS");

    let (writable, user, no_execute) = paging::mapping_permissions(RAMDISK_BASE)
        .unwrap_or_else(|_| fail("ramdisk-permission-walk"));
    if writable || user || !no_execute {
        fail("ramdisk-view-not-read-only-supervisor-nx");
    }
    crate::serial::line("S01|G0|ALIAS|PROTOOS_VIEW|RO|SUPERVISOR|NX|PASS");

    // The existing M-01 root retains writable identity and physical-offset
    // aliases. Prove that fact and restore the original test byte immediately.
    let identity = physical_start as *mut u8;
    let direct = (physical_offset + physical_start) as *mut u8;
    let original = unsafe { identity.read_volatile() };
    unsafe { identity.write_volatile(original ^ 0xff) };
    let alias_observed = unsafe { direct.read_volatile() };
    unsafe { direct.write_volatile(original) };
    if alias_observed != (original ^ 0xff) || unsafe { identity.read_volatile() } != original {
        fail("writable-alias-observation-or-restore");
    }
    crate::serial::line("S01|G0|ALIAS|IDENTITY|RW|PASS");
    crate::serial::line("S01|G0|ALIAS|PHYSICAL_OFFSET|RW|PASS");
    crate::serial::line("S01|G0|BACKING_FRAMES|PHYSICALLY_IMMUTABLE|NO");

    let write_fault = unsafe { exceptions::s01_expect_write_fault(RAMDISK_BASE) };
    let fetch_fault = unsafe { exceptions::s01_expect_fetch_fault(RAMDISK_BASE) };
    if !write_fault || !fetch_fault {
        // Restore the byte if the read-only write probe unexpectedly succeeded.
        unsafe { (RAMDISK_BASE as *mut u8).write_volatile(original) };
        fail("read-only-or-nx-fault-not-enforced");
    }
    if unsafe { (RAMDISK_BASE as *const u8).read_volatile() } != original {
        fail("ramdisk-changed-by-protection-probe");
    }
    crate::serial::line("S01|G0|SUPERVISOR_WRITE|FAULT_ERROR_3|PASS");
    crate::serial::line("S01|G0|SUPERVISOR_FETCH|NX_ERROR_11|PASS");

    for (test_id, operation, error, marker) in [
        (
            30,
            contexts::ProbeOperation::Read { expected: None },
            5,
            "S01|G0|CPL3_READ|DENIED|PASS",
        ),
        (
            31,
            contexts::ProbeOperation::Write {
                value: 0x5350_524f_544f_4f53,
                verify: false,
            },
            7,
            "S01|G0|CPL3_WRITE|DENIED|PASS",
        ),
    ] {
        if !probe_user(users[0], test_id, operation, error, kernel_root) {
            fail("cpl3-ramdisk-isolation");
        }
        crate::serial::line(marker);
    }

    let pages = (length + PAGE - 1) / PAGE;
    for page in 0..pages {
        let frame_u64 = (physical_start / PAGE) + page;
        let frame = u32::try_from(frame_u64).unwrap_or_else(|_| fail("ramdisk-frame-index"));
        let lease = Lease {
            frame,
            owner: 1,
            generation: 1,
        };
        if memory::frame_is_free(frame) != Ok(false)
            || memory::validate_live(lease) != Err(Error::ReservedFrame)
            || memory::release(lease) != Err(Error::ReservedFrame)
        {
            fail("ramdisk-frame-allocator-ownership");
        }
    }
    crate::serial::hex("S01|G0|RESERVED_PAGE_COUNT|", pages);
    crate::serial::line("S01|G0|ALLOCATOR|NO_ALLOCATE_OR_RELEASE|PASS");
    crate::serial::line("S01|G0|PASS");
}

fn probe_user(
    context: contexts::Context,
    test_id: u8,
    operation: contexts::ProbeOperation,
    expected_error: u64,
    kernel_root: u64,
) -> bool {
    unsafe { contexts::prepare_probe(context, test_id, RAMDISK_BASE, operation) };
    paging::activate(context.root_physical);
    let outcome = unsafe {
        exceptions::enter_user(
            context.id,
            test_id,
            RAMDISK_BASE,
            expected_error,
            context.entry,
            context.stack_top,
        )
    };
    paging::activate(kernel_root);
    !outcome.completed
        && outcome.vector == 14
        && outcome.cpl == 3
        && outcome.address == RAMDISK_BASE
        && outcome.error == expected_error
}

fn specimen_byte(offset: u64) -> u8 {
    ((offset.wrapping_mul(37).wrapping_add(11)) & 0xff) as u8
}

fn fail(reason: &'static str) -> ! {
    crate::serial::line("S01|G0|FAIL");
    crate::serial::line(reason);
    crate::exit_qemu(0x11)
}
