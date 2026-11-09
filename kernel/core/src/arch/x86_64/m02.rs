//! Bounded M-02 runtime acceptance scenario using only the two M-01 contexts.
use super::{
    contexts::{self, Context, ProbeOperation, ScratchProtection},
    exceptions, memory, paging,
};
use crate::frames::{FrameAllocator, Lease};

pub fn run(contexts: [Context; 2], kernel_root: u64, boot_snapshot: memory::BootSnapshot) {
    crate::serial::line("M02|START");
    memory::report_boot_map(boot_snapshot.map_count);
    if unsafe { memory::initialize(boot_snapshot, contexts) }.is_err() {
        fail("allocator-initialization");
    }
    let (initial_free, initial_owned, initial_mapped) = memory::counts();
    emit_count("M02|ALLOC|INITIAL_FREE|", initial_free);
    emit_count("M02|ALLOC|INITIAL_OWNED|", initial_owned);
    emit_count("M02|ALLOC|INITIAL_MAPPED|", initial_mapped);
    if initial_free == 0 || initial_owned != 0 || initial_mapped != 0 {
        fail("initial-accounting");
    }

    let [a, b] = contexts;
    let (lease_a, _, _) = memory::acquire(a.id).unwrap_or_else(|_| fail("allocate-A"));
    emit_lease("A", lease_a);
    if contexts.iter().any(|c| {
        c.reserved_frames
            .contains(&(FrameAllocator::frame_physical(lease_a)))
    }) {
        fail("allocated-reserved-frame");
    }
    if memory::validate_map(Lease {
        owner: b.id,
        ..lease_a
    }) != Err(crate::frames::Error::WrongOwner)
    {
        fail("wrong-owner-not-rejected");
    }
    crate::serial::line("M02|TEST|WRONG_OWNER|REJECTED|PASS");

    let scratch = contexts::scratch_virtual(a);
    if contexts::map_scratch_request(
        a,
        lease_a,
        scratch + 4096,
        contexts::SCRATCH_PRESENT
            | contexts::SCRATCH_WRITABLE
            | contexts::SCRATCH_USER
            | contexts::SCRATCH_NX,
    )
    .is_ok()
        || contexts::scratch_pte(a) != 0
    {
        fail("invalid-mapping-address-mutated");
    }
    crate::serial::line("M02|TEST|INVALID_MAPPING_ADDRESS|ATOMIC_REJECTION|PASS");
    if contexts::map_scratch_request(
        a,
        lease_a,
        scratch,
        contexts::SCRATCH_PRESENT | contexts::SCRATCH_WRITABLE | contexts::SCRATCH_USER,
    )
    .is_ok()
        || contexts::scratch_pte(a) != 0
    {
        fail("invalid-protection-mutated");
    }
    crate::serial::line("M02|TEST|INVALID_PROTECTION|ATOMIC_REJECTION|PASS");

    map(a, lease_a, ScratchProtection::ReadWriteNx);
    let pte_a = contexts::scratch_pte(a);
    if pte_a & (1 | 2 | 4 | (1 << 63)) != (1 | 2 | 4 | (1 << 63))
        || pte_a & 0x000f_ffff_ffff_f000 != FrameAllocator::frame_physical(lease_a)
    {
        fail("A-PTE-permissions-or-PFN");
    }
    if contexts::map_scratch(a, lease_a, ScratchProtection::ReadWriteNx).is_ok()
        || contexts::scratch_pte(a) != pte_a
    {
        fail("occupied-PTE-mutated");
    }
    crate::serial::line("M02|TEST|OCCUPIED_MAPPING|ATOMIC_REJECTION|PASS");
    if memory::release(lease_a) != Err(crate::frames::Error::StillMapped) {
        fail("premature-release-accepted");
    }
    crate::serial::line("M02|TEST|PREMATURE_RELEASE|REJECTED|PASS");

    if !probe(
        a,
        21,
        contexts::scratch_virtual(a),
        ProbeOperation::Write {
            value: 0xa17e_55aa_0123_fedc,
            verify: true,
        },
        None,
        kernel_root,
    ) {
        fail("user-write-readback");
    }
    crate::serial::line("M02|TEST|USER_WRITE_READBACK|PASS");

    unmap(a, lease_a, kernel_root);
    if !probe(
        a,
        22,
        contexts::scratch_virtual(a),
        ProbeOperation::Read { expected: None },
        Some((contexts::scratch_virtual(a), 4)),
        kernel_root,
    ) {
        fail("old-A-address-revocation");
    }
    crate::serial::line("M02|TEST|OLD_ADDRESS_FAULT|PASS");
    if memory::release(lease_a).is_err() {
        fail("release-A");
    }
    crate::serial::line("M02|TEST|RELEASE_A|PASS");

    let (lease_b, _, _) = memory::acquire(b.id).unwrap_or_else(|_| fail("allocate-B"));
    emit_lease("B", lease_b);
    if lease_b.frame != lease_a.frame {
        fail("same-PFN-not-reused");
    }
    if lease_b.generation <= lease_a.generation {
        fail("generation-did-not-advance");
    }
    crate::serial::hex("M02|REUSE|A_PFN|", lease_a.frame as u64);
    crate::serial::hex("M02|REUSE|B_PFN|", lease_b.frame as u64);
    crate::serial::hex("M02|REUSE|A_GENERATION|", lease_a.generation as u64);
    crate::serial::hex("M02|REUSE|B_GENERATION|", lease_b.generation as u64);
    if memory::validate_map(lease_a) != Err(crate::frames::Error::WrongOwner)
        || memory::release(lease_a) != Err(crate::frames::Error::WrongOwner)
    {
        fail("stale-A-lease-authorised");
    }
    crate::serial::line("M02|TEST|STALE_LEASE|REJECTED|PASS");

    map(b, lease_b, ScratchProtection::ReadWriteNx);
    if !probe(
        b,
        23,
        contexts::scratch_virtual(b),
        ProbeOperation::Read { expected: Some(0) },
        None,
        kernel_root,
    ) {
        fail("zero-before-reuse-read");
    }
    crate::serial::line("M02|TEST|ZERO_BEFORE_REUSE|PASS");
    if !probe(
        a,
        24,
        contexts::scratch_virtual(b),
        ProbeOperation::Read { expected: None },
        Some((contexts::scratch_virtual(b), 4)),
        kernel_root,
    ) {
        fail("cross-context-frame-access");
    }
    crate::serial::line("M02|TEST|CROSS_CONTEXT|DENIED|PASS");
    if !probe(
        a,
        27,
        contexts::scratch_virtual(a),
        ProbeOperation::Read { expected: None },
        Some((contexts::scratch_virtual(a), 4)),
        kernel_root,
    ) {
        fail("old-A-address-after-reuse");
    }
    crate::serial::line("M02|TEST|POST_REUSE_OLD_ADDRESS|DENIED|PASS");

    unmap(b, lease_b, kernel_root);
    map(b, lease_b, ScratchProtection::ReadOnlyNx);
    if !probe(
        b,
        25,
        contexts::scratch_virtual(b),
        ProbeOperation::Write {
            value: 0xbad0_bad0_bad0_bad0,
            verify: false,
        },
        Some((contexts::scratch_virtual(b), 7)),
        kernel_root,
    ) {
        fail("read-only-write-not-denied");
    }
    crate::serial::line("M02|TEST|READ_ONLY_WRITE|DENIED|PASS");
    paging::activate(b.root_physical);
    let nx_fault = unsafe {
        exceptions::enter_user_expected_fetch_fault(
            b.id,
            26,
            contexts::scratch_virtual(b),
            0x15,
            contexts::scratch_virtual(b),
            b.stack_top,
        )
    };
    if nx_fault.completed
        || nx_fault.vector != 14
        || nx_fault.cpl != 3
        || nx_fault.address != contexts::scratch_virtual(b)
        || nx_fault.error != 0x15
    {
        fail("NX-fetch-not-denied");
    }
    paging::activate(kernel_root);
    crate::serial::line("M02|TEST|NX_EXECUTION|DENIED|PASS");
    unmap(b, lease_b, kernel_root);
    if memory::release(lease_b).is_err() {
        fail("release-B");
    }
    crate::serial::line("M02|TEST|RELEASE_B|PASS");
    if memory::release(lease_b) != Err(crate::frames::Error::AlreadyReleased) {
        fail("double-release-accepted");
    }
    crate::serial::line("M02|TEST|DOUBLE_RELEASE|REJECTED|PASS");

    let (final_free, final_owned, final_mapped) = memory::counts();
    emit_count("M02|ALLOC|FINAL_FREE|", final_free);
    emit_count("M02|ALLOC|FINAL_OWNED|", final_owned);
    emit_count("M02|ALLOC|FINAL_MAPPED|", final_mapped);
    if (final_free, final_owned, final_mapped) != (initial_free, 0, 0) {
        fail("final-accounting");
    }
    emit_count(
        "M02|METADATA|BYTES|",
        core::mem::size_of::<crate::frames::FrameAllocator>(),
    );
    measure_operations(a, kernel_root);
    emit_count("M02|ALLOC|HIGH_WATER|", memory::high_water());
    crate::serial::line("M02|BOOT|PASS");
}

fn measure_operations(context: Context, kernel_root: u64) {
    for sample in 0..5usize {
        let (lease, allocation_ticks, zero_ticks) =
            memory::acquire(context.id).unwrap_or_else(|_| fail("measurement-acquire"));
        emit_sample("ALLOC", sample, allocation_ticks);
        emit_sample("ZERO", sample, zero_ticks);

        let start = memory::read_tsc();
        map(context, lease, ScratchProtection::ReadWriteNx);
        emit_sample("MAP", sample, memory::read_tsc().wrapping_sub(start));

        let start = memory::read_tsc();
        unmap(context, lease, kernel_root);
        emit_sample(
            "UNMAP_INVALIDATE",
            sample,
            memory::read_tsc().wrapping_sub(start),
        );

        let start = memory::read_tsc();
        if memory::release(lease).is_err() {
            fail("measurement-release");
        }
        emit_sample("RELEASE", sample, memory::read_tsc().wrapping_sub(start));
    }
}

fn map(context: Context, lease: Lease, protection: ScratchProtection) {
    if memory::validate_map(lease).is_err() {
        fail("lease-map-validation");
    }
    if contexts::map_scratch(context, lease, protection).is_err() {
        fail("scratch-map");
    }
    if memory::mark_mapped(lease, true).is_err() {
        fail("mapping-state-transition");
    }
}

fn unmap(context: Context, lease: Lease, kernel_root: u64) {
    if unsafe { contexts::unmap_scratch(context, lease, kernel_root) }.is_err() {
        fail("scratch-unmap");
    }
    if memory::mark_mapped(lease, false).is_err() {
        fail("unmap-state-transition");
    }
}

fn probe(
    context: Context,
    test_id: u8,
    target: u64,
    op: ProbeOperation,
    fault: Option<(u64, u64)>,
    kernel_root: u64,
) -> bool {
    unsafe {
        contexts::prepare_probe(context, test_id, target, op);
    }
    paging::activate(context.root_physical);
    let (address, error) = fault.unwrap_or((0, 0));
    let result = unsafe {
        exceptions::enter_user(
            context.id,
            test_id,
            address,
            error,
            context.entry,
            context.stack_top,
        )
    };
    paging::activate(kernel_root);
    match fault {
        None => result.completed,
        Some((address, error)) => {
            !result.completed
                && result.vector == 14
                && result.cpl == 3
                && result.address == address
                && result.error == error
        }
    }
}

fn emit_lease(owner: &str, lease: Lease) {
    crate::serial::hex(
        if owner == "A" {
            "M02|ALLOC|A|PFN|"
        } else {
            "M02|ALLOC|B|PFN|"
        },
        lease.frame as u64,
    );
    crate::serial::hex(
        if owner == "A" {
            "M02|ALLOC|A|OWNER|"
        } else {
            "M02|ALLOC|B|OWNER|"
        },
        lease.owner as u64,
    );
    crate::serial::hex(
        if owner == "A" {
            "M02|ALLOC|A|GENERATION|"
        } else {
            "M02|ALLOC|B|GENERATION|"
        },
        lease.generation as u64,
    );
}

fn emit_count(prefix: &str, value: usize) {
    crate::serial::hex(prefix, value as u64);
}

fn emit_sample(operation: &str, index: usize, ticks: u64) {
    let prefix = match operation {
        "ALLOC" => "M02|PERF|ALLOC|",
        "ZERO" => "M02|PERF|ZERO|",
        "MAP" => "M02|PERF|MAP|",
        "UNMAP_INVALIDATE" => "M02|PERF|UNMAP_INVALIDATE|",
        _ => "M02|PERF|RELEASE|",
    };
    crate::serial::hex(prefix, index as u64);
    crate::serial::hex("M02|PERF|CYCLES|", ticks);
}

fn fail(reason: &'static str) -> ! {
    crate::serial::line("M02|FAIL|UNEXPECTED");
    crate::serial::line(reason);
    crate::exit_qemu(0x11)
}
