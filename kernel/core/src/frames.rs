//! Bounded M-02 physical-frame ownership state.
//!
//! This private state machine is shared by the kernel and the host-side tests.

pub const PAGE_SIZE: u64 = 4096;
pub const PHYSICAL_LIMIT: u64 = 256 * 1024 * 1024;
pub const FRAME_COUNT: usize = (PHYSICAL_LIMIT / PAGE_SIZE) as usize;
const BITMAP_WORDS: usize = FRAME_COUNT / 64;
pub const MAP_CAPACITY: usize = 128;
pub const RESERVED_CAPACITY: usize = 128;

pub fn check_capacity(regions: usize, reserved: usize) -> Result<(), Error> {
    if regions > MAP_CAPACITY || reserved > RESERVED_CAPACITY {
        Err(Error::Capacity)
    } else {
        Ok(())
    }
}

pub fn checked_end(start: u64, length: u64) -> Result<u64, Error> {
    start.checked_add(length).ok_or(Error::InvalidRange)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RegionKind {
    Usable,
    Reserved,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Region {
    pub start: u64,
    pub end: u64,
    pub kind: RegionKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Lease {
    pub frame: u32,
    pub owner: u8,
    pub generation: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    InvalidRange,
    UnsupportedRange,
    Capacity,
    OutOfFrames,
    InvalidFrame,
    ReservedFrame,
    WrongOwner,
    StaleGeneration,
    AlreadyReleased,
    StillMapped,
    InvalidMapping,
}

/// Bitmap is the authoritative free state. Side metadata is bounded to the
/// approved 256 MiB M-02 target; it is not a public resource contract.
pub struct FrameAllocator {
    free: [u64; BITMAP_WORDS],
    mapped: [u64; BITMAP_WORDS],
    owner: [u8; FRAME_COUNT],
    generation: [u32; FRAME_COUNT],
    cursor: usize,
    free_count: usize,
    owned_count: usize,
    high_water: usize,
    initialized: bool,
}

impl FrameAllocator {
    pub const fn new() -> Self {
        Self {
            free: [0; BITMAP_WORDS],
            mapped: [0; BITMAP_WORDS],
            owner: [0; FRAME_COUNT],
            generation: [0; FRAME_COUNT],
            cursor: 0,
            free_count: 0,
            owned_count: 0,
            high_water: 0,
            initialized: false,
        }
    }

    /// Normalizes half-open firmware ranges. Every frame begins unavailable;
    /// usable ranges admit complete frames, then all reserved/unknown ranges
    /// clear every touched frame so restrictions win for overlaps.
    pub fn initialize(&mut self, regions: &[Region], reserved: &[(u64, u64)]) -> Result<(), Error> {
        self.free.fill(0);
        self.mapped.fill(0);
        self.owner.fill(0);
        self.generation.fill(0);
        self.cursor = 0;
        self.free_count = 0;
        self.owned_count = 0;
        self.high_water = 0;
        self.initialized = false;

        for r in regions {
            if r.start > r.end {
                return Err(Error::InvalidRange);
            }
            if r.kind == RegionKind::Usable && r.end > PHYSICAL_LIMIT {
                return Err(Error::UnsupportedRange);
            }
            if r.kind == RegionKind::Usable {
                let first = r
                    .start
                    .checked_add(PAGE_SIZE - 1)
                    .ok_or(Error::InvalidRange)?
                    / PAGE_SIZE;
                let end = r.end / PAGE_SIZE;
                for frame in first..end {
                    self.set_free(frame as usize, true);
                }
            }
        }
        for &(start, end) in reserved {
            if start > end {
                return Err(Error::InvalidRange);
            }
            self.clear_touched(start, end)?;
        }
        for r in regions.iter().filter(|r| r.kind != RegionKind::Usable) {
            self.clear_touched(r.start, r.end)?;
        }
        self.free_count = self
            .free
            .iter()
            .map(|word| word.count_ones() as usize)
            .sum();
        self.initialized = true;
        Ok(())
    }

    fn clear_touched(&mut self, start: u64, end: u64) -> Result<(), Error> {
        if start > end {
            return Err(Error::InvalidRange);
        }
        if start == end {
            return Ok(());
        }
        if start >= PHYSICAL_LIMIT {
            return Ok(());
        }
        let clipped_end = end.min(PHYSICAL_LIMIT);
        let first = (start / PAGE_SIZE) as usize;
        let last = ((clipped_end - 1) / PAGE_SIZE) as usize;
        for frame in first..=last {
            self.set_free(frame, false);
        }
        Ok(())
    }

    fn set_free(&mut self, frame: usize, free: bool) {
        let mask = 1u64 << (frame % 64);
        if free {
            self.free[frame / 64] |= mask;
        } else {
            self.free[frame / 64] &= !mask;
        }
    }

    fn is_free(&self, frame: usize) -> bool {
        self.free[frame / 64] & (1u64 << (frame % 64)) != 0
    }

    fn is_mapped(&self, frame: usize) -> bool {
        self.mapped[frame / 64] & (1u64 << (frame % 64)) != 0
    }

    pub fn acquire(&mut self, owner: u8) -> Result<Lease, Error> {
        if !self.initialized || !(owner == 1 || owner == 2) {
            return Err(Error::InvalidMapping);
        }
        if self.free_count == 0 {
            return Err(Error::OutOfFrames);
        }
        for step in 0..FRAME_COUNT {
            let frame = (self.cursor + step) % FRAME_COUNT;
            if !self.is_free(frame) {
                continue;
            }
            if self.generation[frame] == u32::MAX {
                self.set_free(frame, false);
                self.free_count -= 1;
                continue;
            }
            self.set_free(frame, false);
            self.owner[frame] = owner;
            self.generation[frame] += 1;
            self.cursor = (frame + 1) % FRAME_COUNT;
            self.free_count -= 1;
            self.owned_count += 1;
            self.high_water = self.high_water.max(self.owned_count);
            return Ok(Lease {
                frame: frame as u32,
                owner,
                generation: self.generation[frame],
            });
        }
        Err(Error::OutOfFrames)
    }

    pub fn validate_live(&self, lease: Lease) -> Result<(), Error> {
        let frame = lease.frame as usize;
        if frame >= FRAME_COUNT {
            return Err(Error::InvalidFrame);
        }
        if self.is_free(frame) {
            return Err(Error::AlreadyReleased);
        }
        if self.owner[frame] == 0 {
            return Err(Error::ReservedFrame);
        }
        if self.owner[frame] != lease.owner {
            return Err(Error::WrongOwner);
        }
        if self.generation[frame] != lease.generation {
            return Err(Error::StaleGeneration);
        }
        Ok(())
    }

    pub fn validate_map(&self, lease: Lease) -> Result<(), Error> {
        self.validate_live(lease)?;
        if self.is_mapped(lease.frame as usize) {
            return Err(Error::InvalidMapping);
        }
        Ok(())
    }

    pub fn validate_unmap(&self, lease: Lease) -> Result<(), Error> {
        self.validate_live(lease)?;
        if !self.is_mapped(lease.frame as usize) {
            return Err(Error::InvalidMapping);
        }
        Ok(())
    }

    pub fn set_mapped(&mut self, lease: Lease, mapped: bool) -> Result<(), Error> {
        self.validate_live(lease)?;
        let frame = lease.frame as usize;
        if self.is_mapped(frame) == mapped {
            return Err(Error::InvalidMapping);
        }
        let mask = 1u64 << (frame % 64);
        if mapped {
            self.mapped[frame / 64] |= mask;
        } else {
            self.mapped[frame / 64] &= !mask;
        }
        Ok(())
    }

    pub fn release(&mut self, lease: Lease) -> Result<(), Error> {
        self.validate_live(lease)?;
        let frame = lease.frame as usize;
        if self.is_mapped(frame) {
            return Err(Error::StillMapped);
        }
        self.owner[frame] = 0;
        self.set_free(frame, true);
        self.free_count += 1;
        self.owned_count -= 1;
        self.cursor = frame;
        Ok(())
    }

    pub fn free_count(&self) -> usize {
        self.free_count
    }
    pub fn owned_count(&self) -> usize {
        self.owned_count
    }
    pub fn mapped_count(&self) -> usize {
        self.mapped
            .iter()
            .map(|word| word.count_ones() as usize)
            .sum()
    }
    pub fn owner_counts(&self, owner: u8) -> (usize, usize) {
        let mut owned = 0usize;
        let mut mapped = 0usize;
        for frame in 0..FRAME_COUNT {
            if self.owner[frame] == owner {
                owned += 1;
                if self.mapped[frame / 64] & (1u64 << (frame % 64)) != 0 {
                    mapped += 1;
                }
            }
        }
        (owned, mapped)
    }
    pub fn high_water(&self) -> usize {
        self.high_water
    }
    pub fn frame_is_free(&self, frame: u32) -> Result<bool, Error> {
        let index = frame as usize;
        if index >= FRAME_COUNT {
            return Err(Error::InvalidFrame);
        }
        Ok(self.is_free(index))
    }
    pub fn frame_physical(lease: Lease) -> u64 {
        lease.frame as u64 * PAGE_SIZE
    }
}

impl Default for FrameAllocator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pool(regions: &[Region], reserved: &[(u64, u64)]) -> FrameAllocator {
        let mut p = FrameAllocator::new();
        p.initialize(regions, reserved).unwrap();
        p
    }

    #[test]
    fn admits_only_complete_usable_frames() {
        let mut p = pool(
            &[Region {
                start: 0x1001,
                end: 0x5000,
                kind: RegionKind::Usable,
            }],
            &[],
        );
        assert_eq!(p.free_count(), 3);
        assert_eq!(
            FrameAllocator::frame_physical(p.acquire(1).unwrap()),
            0x2000
        );
    }

    #[test]
    fn reserved_and_unknown_overlaps_override_usable() {
        let mut p = pool(
            &[
                Region {
                    start: 0x1000,
                    end: 0x9000,
                    kind: RegionKind::Usable,
                },
                Region {
                    start: 0x3001,
                    end: 0x5000,
                    kind: RegionKind::Reserved,
                },
                Region {
                    start: 0x7000,
                    end: 0x8000,
                    kind: RegionKind::Unknown,
                },
            ],
            &[],
        );
        assert_eq!(p.free_count(), 5);
        let got: Vec<u64> = (0..5)
            .map(|_| FrameAllocator::frame_physical(p.acquire(1).unwrap()))
            .collect();
        assert!(!got.contains(&0x3000));
        assert!(!got.contains(&0x4000));
        assert!(!got.contains(&0x7000));
    }

    #[test]
    fn protects_explicit_ranges_and_unaligned_reserved_holes() {
        let mut p = pool(
            &[Region {
                start: 0x1000,
                end: 0xa000,
                kind: RegionKind::Usable,
            }],
            &[(0x4fff, 0x5001)],
        );
        assert_eq!(p.free_count(), 7);
        for _ in 0..7 {
            p.acquire(1).unwrap();
        }
        assert_eq!(p.acquire(1), Err(Error::OutOfFrames));
    }

    #[test]
    fn empty_and_malformed_maps_fail_safely() {
        assert_eq!(pool(&[], &[]).free_count(), 0);
        let mut p = FrameAllocator::new();
        assert_eq!(
            p.initialize(
                &[Region {
                    start: 2,
                    end: 1,
                    kind: RegionKind::Usable
                }],
                &[]
            ),
            Err(Error::InvalidRange)
        );
        assert_eq!(
            p.initialize(
                &[Region {
                    start: 0,
                    end: PHYSICAL_LIMIT + 4096,
                    kind: RegionKind::Usable
                }],
                &[]
            ),
            Err(Error::UnsupportedRange)
        );
        assert_eq!(p.initialize(&[], &[(u64::MAX - 1, u64::MAX)]), Ok(()));
        assert_eq!(p.initialize(&[], &[(5, 4)]), Err(Error::InvalidRange));
        assert_eq!(check_capacity(MAP_CAPACITY + 1, 0), Err(Error::Capacity));
        assert_eq!(
            check_capacity(0, RESERVED_CAPACITY + 1),
            Err(Error::Capacity)
        );
        assert_eq!(checked_end(u64::MAX - 1, 3), Err(Error::InvalidRange));
    }

    #[test]
    fn owner_generation_mapping_and_release_transitions_are_atomic() {
        let mut p = pool(
            &[Region {
                start: 0x1000,
                end: 0x3000,
                kind: RegionKind::Usable,
            }],
            &[],
        );
        let a = p.acquire(1).unwrap();
        assert_eq!(p.owner_counts(1), (1, 0));
        assert_eq!(p.owner_counts(2), (0, 0));
        let free = p.free_count();
        assert_eq!(p.release(Lease { owner: 2, ..a }), Err(Error::WrongOwner));
        assert_eq!(
            p.release(Lease {
                generation: a.generation + 1,
                ..a
            }),
            Err(Error::StaleGeneration)
        );
        assert_eq!(p.free_count(), free);
        p.set_mapped(a, true).unwrap();
        assert_eq!(p.owner_counts(1), (1, 1));
        assert_eq!(p.release(a), Err(Error::StillMapped));
        p.set_mapped(a, false).unwrap();
        p.release(a).unwrap();
        assert_eq!(p.owner_counts(1), (0, 0));
        assert_eq!(p.release(a), Err(Error::AlreadyReleased));
        let b = p.acquire(2).unwrap();
        assert_eq!(a.frame, b.frame);
        assert!(b.generation > a.generation);
        assert_eq!(p.validate_live(a), Err(Error::WrongOwner));
    }

    #[test]
    fn stale_generation_is_rejected_when_same_owner_reacquires_frame() {
        let mut p = pool(
            &[Region {
                start: 0x1000,
                end: 0x2000,
                kind: RegionKind::Usable,
            }],
            &[],
        );
        let old = p.acquire(1).unwrap();
        p.release(old).unwrap();
        let current = p.acquire(1).unwrap();
        assert_eq!(old.frame, current.frame);
        assert!(current.generation > old.generation);
        assert_eq!(p.validate_live(old), Err(Error::StaleGeneration));
    }

    #[test]
    fn rejects_invalid_frame_and_allocator_exhaustion() {
        let mut p = pool(
            &[Region {
                start: 0,
                end: 0x2000,
                kind: RegionKind::Usable,
            }],
            &[],
        );
        let one = p.acquire(1).unwrap();
        let two = p.acquire(2).unwrap();
        assert_ne!(one.frame, two.frame);
        assert_eq!(p.acquire(1), Err(Error::OutOfFrames));
        assert_eq!(
            p.validate_live(Lease {
                frame: FRAME_COUNT as u32,
                owner: 1,
                generation: 1
            }),
            Err(Error::InvalidFrame)
        );
    }

    #[test]
    fn reserved_frame_cannot_be_forged_into_a_live_lease() {
        let p = pool(
            &[Region {
                start: 0x1000,
                end: 0x2000,
                kind: RegionKind::Usable,
            }],
            &[],
        );
        assert_eq!(
            p.validate_live(Lease {
                frame: 0,
                owner: 1,
                generation: 1
            }),
            Err(Error::ReservedFrame)
        );
    }
}
