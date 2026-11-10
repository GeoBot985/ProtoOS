use protoos_fat_ro::{BlockRead, Error, SECTOR_SIZE, Selection, Volume};
use std::{env, fs, path::PathBuf};

struct Image {
    bytes: Vec<u8>,
    invalid_reads: usize,
}

impl BlockRead for Image {
    fn sector_size(&self) -> u32 {
        SECTOR_SIZE as u32
    }

    fn sector_count(&self) -> u64 {
        (self.bytes.len() / SECTOR_SIZE) as u64
    }

    fn read_blocks(&mut self, lba: u64, count: u32, output: &mut [u8]) -> Result<(), Error> {
        let Some(byte_count) = (count as usize).checked_mul(SECTOR_SIZE) else {
            self.invalid_reads += 1;
            return Err(Error::Overflow);
        };
        let Some(end_lba) = lba.checked_add(count as u64) else {
            self.invalid_reads += 1;
            return Err(Error::Overflow);
        };
        if output.len() != byte_count || end_lba > self.sector_count() {
            self.invalid_reads += 1;
            return Err(Error::OutOfRange);
        }
        let start = usize::try_from(lba)
            .ok()
            .and_then(|sector| sector.checked_mul(SECTOR_SIZE))
            .ok_or(Error::Overflow)?;
        let end = start.checked_add(byte_count).ok_or(Error::Overflow)?;
        output.copy_from_slice(&self.bytes[start..end]);
        Ok(())
    }
}

#[test]
fn every_single_bit_boot_sector_mutation_stays_bounded() {
    let dir = PathBuf::from(env::var_os("S01_FIXTURE_DIR").unwrap());
    let mut image = Image {
        bytes: fs::read(dir.join("fat16-raw.img")).unwrap(),
        invalid_reads: 0,
    };
    for byte_index in 0..SECTOR_SIZE {
        for bit in 0..8 {
            image.bytes[byte_index] ^= 1 << bit;
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                Volume::mount(&mut image, Selection::Raw).map(|volume| volume.geometry())
            }));
            image.bytes[byte_index] ^= 1 << bit;
            let geometry = result.expect("parser panicked for a one-bit boot-sector mutation");
            if let Ok(geometry) = geometry {
                assert!(geometry.total_sectors as u64 <= image.sector_count());
                assert!(geometry.first_data_sector <= geometry.total_sectors);
            }
            assert_eq!(
                image.invalid_reads, 0,
                "mutation at byte {byte_index}, bit {bit}"
            );
        }
    }
}

#[test]
fn rejects_unsupported_sector_geometry_before_reading() {
    struct WrongSectorSize;
    impl BlockRead for WrongSectorSize {
        fn sector_size(&self) -> u32 {
            4096
        }
        fn sector_count(&self) -> u64 {
            u64::MAX
        }
        fn read_blocks(&mut self, _: u64, _: u32, _: &mut [u8]) -> Result<(), Error> {
            panic!("unsupported sector geometry must fail before device I/O")
        }
    }
    assert_eq!(
        Volume::mount(&mut WrongSectorSize, Selection::Raw).err(),
        Some(Error::UnsupportedSectorSize)
    );
}
