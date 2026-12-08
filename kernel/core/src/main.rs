#![no_std]
#![no_main]

#[cfg(any(
    all(feature = "m03-standard", feature = "m03-idle"),
    all(feature = "m03-standard", feature = "m03-fault"),
    all(feature = "m03-idle", feature = "m03-fault"),
    all(
        any(feature = "m03-standard", feature = "m03-idle", feature = "m03-fault"),
        any(feature = "m04", feature = "r2"),
    )
))]
compile_error!("select at most one M-03/M-04/R-02 execution mode");
#[cfg(all(feature = "r2", feature = "m04"))]
compile_error!("R2 and M-04 are independent test modes");
#[cfg(any(
    all(feature = "r5", feature = "r6"),
    all(feature = "r5", feature = "r7"),
    all(feature = "r6", feature = "r7")
))]
compile_error!("R5, R6 and R7 are independent Retro test modes");
#[cfg(any(
    all(feature = "r2-positive", feature = "r2-fault-read"),
    all(feature = "r2-positive", feature = "r2-fault-write"),
    all(feature = "r2-positive", feature = "r2-invalid-selector"),
    all(feature = "r2-positive", feature = "r2-invalid-entry"),
    all(feature = "r2-positive", feature = "r2-wrong-result"),
    all(feature = "r2-fault-read", feature = "r2-fault-write"),
    all(feature = "r2-fault-read", feature = "r2-invalid-selector"),
    all(feature = "r2-fault-read", feature = "r2-invalid-entry"),
    all(feature = "r2-fault-read", feature = "r2-wrong-result"),
    all(feature = "r2-fault-write", feature = "r2-invalid-selector"),
    all(feature = "r2-fault-write", feature = "r2-invalid-entry"),
    all(feature = "r2-fault-write", feature = "r2-wrong-result"),
    all(feature = "r2-invalid-selector", feature = "r2-invalid-entry"),
    all(feature = "r2-invalid-selector", feature = "r2-wrong-result"),
    all(feature = "r2-invalid-entry", feature = "r2-wrong-result"),
    all(feature = "r2-invalid-entry", feature = "r2-invalid-selector"),
    all(
        all(feature = "r2", not(any(feature = "r3", feature = "r4"))),
        not(any(
            feature = "r2-positive",
            feature = "r2-fault-read",
            feature = "r2-fault-write",
            feature = "r2-invalid-selector",
            feature = "r2-invalid-entry",
            feature = "r2-wrong-result",
            feature = "r8",
            feature = "r11"
        ))
    )
))]
compile_error!("select exactly one R2 test mode");
#[cfg(all(
    feature = "r8",
    any(
        feature = "m03-standard",
        feature = "m03-idle",
        feature = "m03-fault",
        feature = "m04",
        feature = "s01-g0",
        feature = "s01",
        feature = "s01-mbr",
        feature = "s01-negative",
        feature = "s01-mbr-negative",
        feature = "r2-positive",
        feature = "r2-fault-read",
        feature = "r2-fault-write",
        feature = "r2-invalid-selector",
        feature = "r2-invalid-entry",
        feature = "r2-wrong-result",
        feature = "r3",
        feature = "r4",
        feature = "r5",
        feature = "r6",
        feature = "r7",
        feature = "r10",
        feature = "r11"
    )
))]
compile_error!("R8 is an isolated Retro execution mode");
#[cfg(all(
    feature = "r10",
    not(feature = "r11"),
    any(
        feature = "r8",
        feature = "r2",
        feature = "r3",
        feature = "r4",
        feature = "r5",
        feature = "r6",
        feature = "r7",
        feature = "m04",
        feature = "m03-standard",
        feature = "m03-idle",
        feature = "m03-fault",
        feature = "s01",
        feature = "s01-g0",
        feature = "s01-mbr",
        feature = "s01-negative",
        feature = "s01-mbr-negative"
    )
))]
compile_error!("R10 is an isolated Retro test mode");
#[cfg(any(
    all(
        feature = "r11",
        not(any(
            feature = "r11-positive",
            feature = "gui20",
            feature = "gui21",
            feature = "r11-wrong-result",
            feature = "r11-code-page-write",
            feature = "r11-kernel-read",
            feature = "r11-kernel-write",
            feature = "r11-data-exec",
            feature = "r11-invalid-relocation",
            feature = "r11-offset16",
            feature = "r11-invalid-entry",
            feature = "r11-fail-after-map"
        ))
    ),
    all(
        feature = "gui20",
        any(
            feature = "r11-positive",
            feature = "r11-wrong-result",
            feature = "r11-code-page-write",
            feature = "r11-kernel-read",
            feature = "r11-kernel-write",
            feature = "r11-data-exec",
            feature = "r11-invalid-relocation",
            feature = "r11-offset16",
            feature = "r11-invalid-entry",
            feature = "r11-fail-after-map"
        )
    ),
    all(
        feature = "gui21",
        any(
            feature = "r11-positive",
            feature = "r11-wrong-result",
            feature = "r11-code-page-write",
            feature = "r11-kernel-read",
            feature = "r11-kernel-write",
            feature = "r11-data-exec",
            feature = "r11-invalid-relocation",
            feature = "r11-offset16",
            feature = "r11-invalid-entry",
            feature = "r11-fail-after-map",
            feature = "gui20"
        )
    ),
    all(
        feature = "r11-positive",
        any(
            feature = "r11-wrong-result",
            feature = "r11-code-page-write",
            feature = "r11-kernel-read",
            feature = "r11-kernel-write",
            feature = "r11-data-exec",
            feature = "r11-invalid-relocation",
            feature = "r11-offset16",
            feature = "r11-invalid-entry",
            feature = "r11-fail-after-map"
        )
    ),
    all(
        feature = "r11-wrong-result",
        any(
            feature = "r11-code-page-write",
            feature = "r11-kernel-read",
            feature = "r11-kernel-write",
            feature = "r11-data-exec",
            feature = "r11-invalid-relocation",
            feature = "r11-offset16",
            feature = "r11-invalid-entry",
            feature = "r11-fail-after-map"
        )
    ),
    all(
        feature = "r11-code-page-write",
        any(
            feature = "r11-kernel-read",
            feature = "r11-kernel-write",
            feature = "r11-data-exec",
            feature = "r11-invalid-relocation",
            feature = "r11-offset16",
            feature = "r11-invalid-entry",
            feature = "r11-fail-after-map"
        )
    ),
    all(
        feature = "r11-kernel-read",
        any(
            feature = "r11-kernel-write",
            feature = "r11-data-exec",
            feature = "r11-invalid-relocation",
            feature = "r11-offset16",
            feature = "r11-invalid-entry",
            feature = "r11-fail-after-map"
        )
    ),
    all(
        feature = "r11-kernel-write",
        any(
            feature = "r11-data-exec",
            feature = "r11-invalid-relocation",
            feature = "r11-offset16",
            feature = "r11-invalid-entry",
            feature = "r11-fail-after-map"
        )
    ),
    all(
        feature = "r11-data-exec",
        any(
            feature = "r11-invalid-relocation",
            feature = "r11-offset16",
            feature = "r11-invalid-entry",
            feature = "r11-fail-after-map"
        )
    ),
    all(
        feature = "r11-invalid-relocation",
        any(
            feature = "r11-offset16",
            feature = "r11-invalid-entry",
            feature = "r11-fail-after-map"
        )
    ),
    all(
        feature = "r11-offset16",
        any(feature = "r11-invalid-entry", feature = "r11-fail-after-map")
    ),
    all(feature = "r11-invalid-entry", feature = "r11-fail-after-map")
))]
compile_error!("select exactly one R11 execution mode");
#[cfg(all(
    feature = "r11",
    any(
        feature = "m03-standard",
        feature = "m03-idle",
        feature = "m03-fault",
        feature = "m04",
        feature = "s01-g0",
        feature = "s01",
        feature = "s01-mbr",
        feature = "s01-negative",
        feature = "s01-mbr-negative",
        feature = "r3",
        feature = "r4",
        feature = "r5",
        feature = "r6",
        feature = "r7",
        feature = "r8"
    )
))]
compile_error!("R11 is an isolated Retro execution mode");
#[cfg(any(
    all(
        feature = "r3",
        not(any(
            feature = "r3-positive",
            feature = "r3-fault-read",
            feature = "r3-fault-write",
            feature = "r3-wrong-result",
            feature = "r3-unsupported-import",
            feature = "r3-fail-acquisition",
            feature = "r3-fail-copy",
            feature = "r3-fail-mapping"
        ))
    ),
    all(
        feature = "r3-positive",
        any(
            feature = "r3-fault-read",
            feature = "r3-fault-write",
            feature = "r3-wrong-result",
            feature = "r3-unsupported-import",
            feature = "r3-fail-acquisition",
            feature = "r3-fail-copy",
            feature = "r3-fail-mapping"
        )
    ),
    all(
        feature = "r3-fault-read",
        any(
            feature = "r3-fault-write",
            feature = "r3-wrong-result",
            feature = "r3-unsupported-import",
            feature = "r3-fail-acquisition",
            feature = "r3-fail-copy",
            feature = "r3-fail-mapping"
        )
    ),
    all(
        feature = "r3-fault-write",
        any(
            feature = "r3-wrong-result",
            feature = "r3-unsupported-import",
            feature = "r3-fail-acquisition",
            feature = "r3-fail-copy",
            feature = "r3-fail-mapping"
        )
    ),
    all(
        feature = "r3-wrong-result",
        any(
            feature = "r3-unsupported-import",
            feature = "r3-fail-acquisition",
            feature = "r3-fail-copy",
            feature = "r3-fail-mapping"
        )
    ),
    all(
        feature = "r3-unsupported-import",
        any(
            feature = "r3-fail-acquisition",
            feature = "r3-fail-copy",
            feature = "r3-fail-mapping"
        )
    ),
    all(
        feature = "r3-fail-acquisition",
        any(feature = "r3-fail-copy", feature = "r3-fail-mapping")
    ),
    all(feature = "r3-fail-copy", feature = "r3-fail-mapping")
))]
compile_error!("select exactly one R3 test mode");
#[cfg(all(
    feature = "r5",
    any(
        feature = "m03-standard",
        feature = "m03-idle",
        feature = "m03-fault",
        feature = "m04",
        feature = "s01-g0",
        feature = "s01",
        feature = "s01-mbr",
        feature = "s01-negative",
        feature = "s01-mbr-negative",
        feature = "r2",
        feature = "r2-positive",
        feature = "r2-fault-read",
        feature = "r2-fault-write",
        feature = "r2-invalid-selector",
        feature = "r2-invalid-entry",
        feature = "r2-wrong-result",
        feature = "r3",
        feature = "r3-positive",
        feature = "r3-fault-read",
        feature = "r3-fault-write",
        feature = "r3-wrong-result",
        feature = "r3-unsupported-import",
        feature = "r3-fail-acquisition",
        feature = "r3-fail-copy",
        feature = "r3-fail-mapping",
        feature = "r4",
        feature = "r4-positive",
        feature = "r4-order",
        feature = "r4-iat-location",
        feature = "r4-wrong-result",
        feature = "r4-invalid-origin",
        feature = "r4-fault-read",
        feature = "r4-unsupported-import",
        feature = "r4-fail-acquisition",
        feature = "r4-fail-copy",
        feature = "r4-fail-binding",
        feature = "r4-fail-mapping",
        feature = "r4-fail-permissions"
    )
))]
compile_error!("R5 is an isolated Retro execution mode");
#[cfg(all(
    feature = "r6",
    any(
        feature = "r5",
        feature = "m03-standard",
        feature = "m03-idle",
        feature = "m03-fault",
        feature = "m04",
        feature = "s01-g0",
        feature = "s01",
        feature = "s01-mbr",
        feature = "s01-negative",
        feature = "s01-mbr-negative",
        feature = "r2",
        feature = "r3",
        feature = "r4"
    )
))]
compile_error!("R6 is an isolated Retro execution mode");
#[cfg(all(
    feature = "r7",
    any(
        feature = "r5",
        feature = "r6",
        feature = "m03-standard",
        feature = "m03-idle",
        feature = "m03-fault",
        feature = "m04",
        feature = "s01-g0",
        feature = "s01",
        feature = "s01-mbr",
        feature = "s01-negative",
        feature = "s01-mbr-negative",
        feature = "r2",
        feature = "r3",
        feature = "r4"
    )
))]
compile_error!("R7 is an isolated Retro execution mode");
#[cfg(any(
    all(
        feature = "r4",
        not(any(
            feature = "r4-positive",
            feature = "r4-order",
            feature = "r4-iat-location",
            feature = "r4-wrong-result",
            feature = "r4-invalid-origin",
            feature = "r4-fault-read",
            feature = "r4-unsupported-import",
            feature = "r4-fail-acquisition",
            feature = "r4-fail-copy",
            feature = "r4-fail-binding",
            feature = "r4-fail-mapping",
            feature = "r4-fail-permissions"
        ))
    ),
    all(
        feature = "r4-positive",
        any(
            feature = "r4-order",
            feature = "r4-iat-location",
            feature = "r4-wrong-result",
            feature = "r4-invalid-origin",
            feature = "r4-fault-read",
            feature = "r4-unsupported-import",
            feature = "r4-fail-acquisition",
            feature = "r4-fail-copy",
            feature = "r4-fail-binding",
            feature = "r4-fail-mapping",
            feature = "r4-fail-permissions"
        )
    ),
    all(
        feature = "r4-order",
        any(
            feature = "r4-iat-location",
            feature = "r4-wrong-result",
            feature = "r4-invalid-origin",
            feature = "r4-fault-read",
            feature = "r4-unsupported-import",
            feature = "r4-fail-acquisition",
            feature = "r4-fail-copy",
            feature = "r4-fail-binding",
            feature = "r4-fail-mapping",
            feature = "r4-fail-permissions"
        )
    ),
    all(
        feature = "r4-iat-location",
        any(
            feature = "r4-wrong-result",
            feature = "r4-invalid-origin",
            feature = "r4-fault-read",
            feature = "r4-unsupported-import",
            feature = "r4-fail-acquisition",
            feature = "r4-fail-copy",
            feature = "r4-fail-binding",
            feature = "r4-fail-mapping",
            feature = "r4-fail-permissions"
        )
    ),
    all(
        feature = "r4-wrong-result",
        any(
            feature = "r4-invalid-origin",
            feature = "r4-fault-read",
            feature = "r4-unsupported-import",
            feature = "r4-fail-acquisition",
            feature = "r4-fail-copy",
            feature = "r4-fail-binding",
            feature = "r4-fail-mapping",
            feature = "r4-fail-permissions"
        )
    ),
    all(
        feature = "r4-invalid-origin",
        any(
            feature = "r4-fault-read",
            feature = "r4-unsupported-import",
            feature = "r4-fail-acquisition",
            feature = "r4-fail-copy",
            feature = "r4-fail-binding",
            feature = "r4-fail-mapping",
            feature = "r4-fail-permissions"
        )
    ),
    all(
        feature = "r4-fault-read",
        any(
            feature = "r4-unsupported-import",
            feature = "r4-fail-acquisition",
            feature = "r4-fail-copy",
            feature = "r4-fail-binding",
            feature = "r4-fail-mapping",
            feature = "r4-fail-permissions"
        )
    ),
    all(
        feature = "r4-unsupported-import",
        any(
            feature = "r4-fail-acquisition",
            feature = "r4-fail-copy",
            feature = "r4-fail-binding",
            feature = "r4-fail-mapping",
            feature = "r4-fail-permissions"
        )
    ),
    all(
        feature = "r4-fail-acquisition",
        any(
            feature = "r4-fail-copy",
            feature = "r4-fail-binding",
            feature = "r4-fail-mapping",
            feature = "r4-fail-permissions"
        )
    ),
    all(
        feature = "r4-fail-copy",
        any(
            feature = "r4-fail-binding",
            feature = "r4-fail-mapping",
            feature = "r4-fail-permissions"
        )
    ),
    all(
        feature = "r4-fail-binding",
        any(feature = "r4-fail-mapping", feature = "r4-fail-permissions")
    ),
    all(feature = "r4-fail-mapping", feature = "r4-fail-permissions"),
    all(feature = "r4", feature = "r3")
))]
compile_error!("select exactly one R4 test mode independently from R3");
#[cfg(all(
    any(feature = "r2", feature = "r3"),
    any(
        feature = "s01-g0",
        feature = "s01",
        feature = "s01-mbr",
        feature = "s01-negative",
        feature = "s01-mbr-negative"
    )
))]
compile_error!("R2 modes run independently of S-01 modes");
#[cfg(all(
    feature = "r3",
    any(
        feature = "s01-g0",
        feature = "s01",
        feature = "s01-mbr",
        feature = "s01-negative",
        feature = "s01-mbr-negative"
    )
))]
compile_error!("R3 modes run independently of S-01 modes");
#[cfg(all(
    feature = "s01-g0",
    any(
        feature = "s01",
        feature = "s01-mbr",
        feature = "s01-negative",
        feature = "s01-mbr-negative"
    )
))]
compile_error!("select one S-01 mode");

use bootloader_api::{BootInfo, BootloaderConfig, config::Mapping, entry_point};

const BOOTLOADER_CONFIG: BootloaderConfig = {
    let mut config = BootloaderConfig::new_default();
    // Temporary inspection window used only to copy the boot stack's physical
    // frames into the ProtoOS-owned page tables before replacing CR3.
    config.mappings.physical_memory = Some(Mapping::FixedAddress(0x0000_4000_0000_0000));
    // Reserve a known PML4 slot for the post-CR3 S-01 read-only ramdisk view.
    config.mappings.ramdisk_memory = Mapping::FixedAddress(0x0000_0200_0000_0000);
    // Keep other bootloader-created mappings out of the bounded S-01 PML4 slot.
    config.mappings.framebuffer = Mapping::FixedAddress(0x0000_0280_0000_0000);
    config.mappings.kernel_stack = Mapping::FixedAddress(0x0000_0300_0000_0000);
    config.mappings.boot_info = Mapping::FixedAddress(0x0000_0380_0000_0000);
    config
};

entry_point!(kernel_main, config = &BOOTLOADER_CONFIG);

mod arch;
mod frames;
mod m03_state;
pub use arch::x86_64::boot::{exit_qemu, serial};
use arch::x86_64::{boot, contexts, exceptions, m02, memory, paging};

fn kernel_main(_boot_info: &'static mut BootInfo) -> ! {
    serial::init();
    serial::line("M01|BOOT|START");

    let mut boot_snapshot = match memory::capture_boot_map(_boot_info) {
        Ok(snapshot) => snapshot,
        Err(_) => {
            serial::line("M02|FAIL|BOOT-MAP-CAPTURE");
            exit_qemu(0x11)
        }
    };

    let (cr0, cr4, efer) = boot::cpu_state();
    if (cr0 & (1 << 31)) == 0
        || (cr4 & (1 << 5)) == 0
        || (efer & (1 << 10)) == 0
        || (efer & (1 << 11)) == 0
        || (cr4 & (1 << 17)) != 0
    {
        serial::line("M01|BOOT|FAIL|long-mode-state");
        exit_qemu(0x11)
    }

    serial::line("M01|BOOT|LONG_MODE");
    let kernel_offset = _boot_info.kernel_image_offset;
    let physical_offset = match _boot_info.physical_memory_offset.into_option() {
        Some(offset) => offset,
        None => {
            serial::line("M01|MMU|FAIL|missing-physical-memory-map");
            exit_qemu(0x11)
        }
    };
    #[cfg(any(feature = "r6", feature = "r7", feature = "gui"))]
    let framebuffer_mapping = _boot_info.framebuffer.as_mut().map(|framebuffer| {
        let info = framebuffer.info();
        let buffer = framebuffer.buffer_mut();
        let start = buffer.as_mut_ptr() as u64;
        #[cfg(feature = "gui")]
        arch::x86_64::gui::capture_framebuffer(start, info);
        #[cfg(all(not(feature = "gui"), any(feature = "r6", feature = "r7")))]
        arch::x86_64::r6::capture_framebuffer(start, info);
        (start, info.byte_len as u64)
    });
    #[cfg(not(any(feature = "r6", feature = "r7", feature = "gui")))]
    let framebuffer_mapping = None;
    let paging = match unsafe {
        paging::install(
            kernel_offset,
            physical_offset,
            _boot_info.kernel_stack_bottom,
            _boot_info.kernel_stack_len,
            boot_snapshot.ramdisk_virtual,
            boot_snapshot.ramdisk_len,
            framebuffer_mapping,
        )
    } {
        Ok(report) => report,
        Err(_) => {
            serial::line("M01|MMU|FAIL|cr3-install");
            exit_qemu(0x11)
        }
    };
    serial::hex("M01|MMU|CR3|", paging.active_cr3);
    serial::hex("M01|MMU|OLD_CR3|", paging.previous_cr3);
    serial::hex("M01|MMU|KERNEL_OFFSET|", paging.kernel_offset);
    serial::hex("M01|MMU|IDENTITY_BYTES|", paging.identity_mapped_bytes);
    serial::hex("M01|MMU|STACK_BYTES|", paging.stack_mapped_bytes);
    serial::hex("S01|G0|RAMDISK_PHYSICAL|", paging.ramdisk_physical_start);
    serial::hex("S01|G0|RAMDISK_LENGTH|", paging.ramdisk_len);
    boot_snapshot.ramdisk_physical = paging.ramdisk_physical_start;
    if !paging.supervisor_only {
        serial::line("M01|MMU|FAIL|unexpected-user-mapping");
        exit_qemu(0x11)
    }
    serial::line("M01|MMU|SUPERVISOR_MAP|PASS");
    serial::line("M01|MMU|CR3_SWITCHED");
    if unsafe { exceptions::install() }.is_err() {
        serial::line("M01|CPU|FAIL|descriptor-install");
        exit_qemu(0x11)
    }
    serial::line("M01|CPU|GDT_TSS_IDT|PASS");
    boot::breakpoint();
    unsafe {
        exceptions::test_privileged_page_fault();
    }
    let kernel_root = match paging::kernel_root_physical() {
        Ok(root) => root,
        Err(_) => {
            serial::line("M01|USER|FAIL|kernel-cr3");
            exit_qemu(0x11)
        }
    };
    let user_contexts = match unsafe { contexts::prepare() } {
        Ok(contexts) => contexts,
        Err(_) => {
            serial::line("M01|USER|FAIL|context-setup");
            exit_qemu(0x11)
        }
    };
    serial::line("M01|USER|CONTEXTS|PREPARED");
    let [a, b] = user_contexts;
    for context in user_contexts {
        if context.id == 1 {
            serial::hex("M01|USER|A|CR3|", context.root_physical);
            serial::hex("M01|USER|A|CODE_FRAME|", context.code_physical);
            serial::hex("M01|USER|A|DATA_FRAME|", context.data_physical);
            serial::hex("M01|USER|A|STACK_FRAME|", context.stack_physical);
        } else {
            serial::hex("M01|USER|B|CR3|", context.root_physical);
            serial::hex("M01|USER|B|CODE_FRAME|", context.code_physical);
            serial::hex("M01|USER|B|DATA_FRAME|", context.data_physical);
            serial::hex("M01|USER|B|STACK_FRAME|", context.stack_physical);
        }
    }
    serial::hex("M01|USER|SUPERVISOR_FRAME|", a.supervisor_virtual);

    // A faults, then B proves continued execution; B then faults, then A proves
    // continued execution in the reverse direction. Remaining probes are independent.
    if !run_probe(
        a,
        5,
        "M01|TEST|05|A3|CROSS_READ|DENIED|PASS",
        a.other_data_virtual,
        contexts::ProbeOperation::Read { expected: None },
        Some((a.other_data_virtual, 4)),
        kernel_root,
    ) || !run_probe(
        b,
        2,
        "M01|TEST|02|B1|PRIVATE_READ|ALLOWED|PASS",
        b.data_virtual,
        contexts::ProbeOperation::Read {
            expected: Some(contexts::initial_data_value()),
        },
        None,
        kernel_root,
    ) || !run_probe(
        b,
        7,
        "M01|TEST|07|B3|CROSS_READ|DENIED|PASS",
        b.other_data_virtual,
        contexts::ProbeOperation::Read { expected: None },
        Some((b.other_data_virtual, 4)),
        kernel_root,
    ) || !run_probe(
        a,
        1,
        "M01|TEST|01|A1|PRIVATE_READ|ALLOWED|PASS",
        a.data_virtual,
        contexts::ProbeOperation::Read {
            expected: Some(contexts::initial_data_value()),
        },
        None,
        kernel_root,
    ) || !run_probe(
        a,
        3,
        "M01|TEST|03|A2|PRIVATE_WRITE|ALLOWED|PASS",
        a.data_virtual,
        contexts::ProbeOperation::Write {
            value: 0xa11c_e001_a11c_e001,
            verify: true,
        },
        None,
        kernel_root,
    ) || !run_probe(
        b,
        4,
        "M01|TEST|04|B2|PRIVATE_WRITE|ALLOWED|PASS",
        b.data_virtual,
        contexts::ProbeOperation::Write {
            value: 0xb22d_e002_b22d_e002,
            verify: true,
        },
        None,
        kernel_root,
    ) || !run_probe(
        a,
        6,
        "M01|TEST|06|A4|CROSS_WRITE|DENIED|PASS",
        a.other_data_virtual,
        contexts::ProbeOperation::Write {
            value: 0xaaaa_aaaa_aaaa_aaaa,
            verify: false,
        },
        Some((a.other_data_virtual, 6)),
        kernel_root,
    ) || !run_probe(
        b,
        8,
        "M01|TEST|08|B4|CROSS_WRITE|DENIED|PASS",
        b.other_data_virtual,
        contexts::ProbeOperation::Write {
            value: 0xbbbb_bbbb_bbbb_bbbb,
            verify: false,
        },
        Some((b.other_data_virtual, 6)),
        kernel_root,
    ) || !run_probe(
        a,
        9,
        "M01|TEST|09|A5|SUPERVISOR_READ|DENIED|PASS",
        a.supervisor_virtual,
        contexts::ProbeOperation::Read { expected: None },
        Some((a.supervisor_virtual, 5)),
        kernel_root,
    ) || !run_probe(
        a,
        10,
        "M01|TEST|10|A6|SUPERVISOR_WRITE|DENIED|PASS",
        a.supervisor_virtual,
        contexts::ProbeOperation::Write {
            value: 0xcafe_cafe_cafe_cafe,
            verify: false,
        },
        Some((a.supervisor_virtual, 7)),
        kernel_root,
    ) || !run_probe(
        b,
        11,
        "M01|TEST|11|B5|SUPERVISOR_READ|DENIED|PASS",
        b.supervisor_virtual,
        contexts::ProbeOperation::Read { expected: None },
        Some((b.supervisor_virtual, 5)),
        kernel_root,
    ) || !run_probe(
        b,
        12,
        "M01|TEST|12|B6|SUPERVISOR_WRITE|DENIED|PASS",
        b.supervisor_virtual,
        contexts::ProbeOperation::Write {
            value: 0xcafe_cafe_cafe_cafe,
            verify: false,
        },
        Some((b.supervisor_virtual, 7)),
        kernel_root,
    ) {
        serial::line("M01|USER|FAIL|probe-suite");
        exit_qemu(0x11)
    }

    if unsafe { contexts::read_data(a) } != 0xa11c_e001_a11c_e001
        || unsafe { contexts::read_data(b) } != 0xb22d_e002_b22d_e002
        || unsafe { contexts::supervisor_sentinel() } != contexts::supervisor_sentinel_value()
    {
        serial::line("M01|USER|FAIL|sentinel-integrity");
        exit_qemu(0x11)
    }
    serial::line("M01|TEST|SENTINELS|INTACT|PASS");
    m02::run(user_contexts, kernel_root, boot_snapshot);

    #[cfg(any(
        feature = "gui",
        feature = "s01-g0",
        feature = "s01",
        feature = "s01-mbr",
        feature = "s01-negative",
        feature = "s01-mbr-negative"
    ))]
    {
        serial::line("M01|BOOT|SERIAL_OK");
        serial::line("M01|BOOT|PASS");
    }

    #[cfg(any(
        feature = "gui",
        feature = "s01-g0",
        feature = "s01",
        feature = "s01-mbr",
        feature = "s01-negative",
        feature = "s01-mbr-negative"
    ))]
    {
        #[cfg(feature = "gui")]
        if paging.ramdisk_len != 0 {
            arch::x86_64::s01_g0::after_cr3(
                paging.ramdisk_physical_start,
                paging.ramdisk_len,
                boot_snapshot.ramdisk_virtual,
                physical_offset,
                user_contexts,
                kernel_root,
            );
        }
        #[cfg(not(feature = "gui"))]
        arch::x86_64::s01_g0::after_cr3(
            paging.ramdisk_physical_start,
            paging.ramdisk_len,
            boot_snapshot.ramdisk_virtual,
            physical_offset,
            user_contexts,
            kernel_root,
        );
    }
    #[cfg(any(
        feature = "gui",
        feature = "s01",
        feature = "s01-mbr",
        feature = "s01-negative",
        feature = "s01-mbr-negative"
    ))]
    {
        #[cfg(feature = "gui")]
        arch::x86_64::fat_ramdisk::run_gui(paging.ramdisk_len);
        #[cfg(not(feature = "gui"))]
        arch::x86_64::fat_ramdisk::run(paging.ramdisk_len);
    }

    #[cfg(feature = "m03-standard")]
    arch::x86_64::m03::run(
        user_contexts,
        kernel_root,
        arch::x86_64::m03::Mode::Standard,
    );
    #[cfg(feature = "m03-idle")]
    arch::x86_64::m03::run(user_contexts, kernel_root, arch::x86_64::m03::Mode::Idle);
    #[cfg(feature = "m03-fault")]
    arch::x86_64::m03::run(user_contexts, kernel_root, arch::x86_64::m03::Mode::Fault);

    #[cfg(feature = "m04")]
    arch::x86_64::m04::run(user_contexts, kernel_root);

    #[cfg(all(
        feature = "r2",
        not(any(feature = "r3", feature = "r4", feature = "r8", feature = "r11"))
    ))]
    {
        serial::line("M01|BOOT|SERIAL_OK");
        serial::line("M01|BOOT|PASS");
    }

    #[cfg(all(
        feature = "r2",
        not(any(feature = "r3", feature = "r4", feature = "r8", feature = "r11"))
    ))]
    arch::x86_64::r2::run(user_contexts, kernel_root);

    #[cfg(feature = "r3")]
    arch::x86_64::r3::run(kernel_root);

    #[cfg(feature = "r4")]
    arch::x86_64::r4::run(kernel_root);

    #[cfg(feature = "r5")]
    arch::x86_64::r5::run(kernel_root);

    #[cfg(feature = "r6")]
    arch::x86_64::r6::run(kernel_root);

    #[cfg(feature = "r7")]
    arch::x86_64::r7::run(kernel_root);

    #[cfg(feature = "r8")]
    arch::x86_64::r8::run(kernel_root);

    #[cfg(feature = "r10")]
    #[cfg(feature = "gui21")]
    arch::x86_64::fat_ramdisk::configure_gui21_ramdisk(paging.ramdisk_len);

    #[cfg(feature = "r10")]
    arch::x86_64::r10::run(kernel_root, paging.ramdisk_len);

    #[cfg(not(any(
        feature = "gui",
        feature = "s01-g0",
        feature = "s01",
        feature = "s01-mbr",
        feature = "s01-negative",
        feature = "s01-mbr-negative",
        all(feature = "r2", not(any(feature = "r3", feature = "r4"))),
        feature = "r3",
        feature = "r4",
        feature = "r5",
        feature = "r6",
        feature = "r7",
        feature = "r8",
        feature = "r10"
    )))]
    {
        serial::line("M01|BOOT|SERIAL_OK");
        serial::line("M01|BOOT|PASS");
    }
    #[cfg(all(feature = "gui", not(feature = "r10")))]
    arch::x86_64::gui::run(kernel_root, paging.ramdisk_len);

    #[cfg(all(
        not(feature = "gui"),
        not(any(
            feature = "r5",
            feature = "r6",
            feature = "r7",
            feature = "r8",
            feature = "r10"
        ))
    ))]
    exit_qemu(0x10)
}

fn run_probe(
    context: contexts::Context,
    test_id: u8,
    marker: &str,
    target: u64,
    operation: contexts::ProbeOperation,
    expected_fault: Option<(u64, u64)>,
    kernel_root: u64,
) -> bool {
    unsafe {
        contexts::prepare_probe(context, test_id, target, operation);
    }
    paging::activate(context.root_physical);
    let (fault_address, fault_error) = expected_fault.unwrap_or((0, 0));
    let outcome = unsafe {
        exceptions::enter_user(
            context.id,
            test_id,
            fault_address,
            fault_error,
            context.entry,
            context.stack_top,
        )
    };
    paging::activate(kernel_root);
    let passed = match expected_fault {
        None => outcome.completed,
        Some((address, error)) => {
            !outcome.completed
                && outcome.vector == 14
                && outcome.cpl == 3
                && outcome.address == address
                && outcome.error == error
        }
    };
    if passed {
        serial::line(marker);
    }
    passed
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    serial::line("M01|BOOT|FAIL|panic");
    exit_qemu(0x11)
}
