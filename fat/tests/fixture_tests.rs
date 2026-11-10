use protoos_fat_ro::{BlockRead, Error, FatKind, SECTOR_SIZE, Selection, Volume};
use std::{env, fs, path::PathBuf};

struct Image {
    bytes: Vec<u8>,
    out_of_range_reads: usize,
}
impl Image {
    fn load(name: &str) -> Self {
        let path = fixture_dir().join(name);
        Self {
            bytes: fs::read(path).expect("read external-tool fixture"),
            out_of_range_reads: 0,
        }
    }
}
impl BlockRead for Image {
    fn sector_size(&self) -> u32 {
        SECTOR_SIZE as u32
    }
    fn sector_count(&self) -> u64 {
        (self.bytes.len() / SECTOR_SIZE) as u64
    }
    fn read_blocks(&mut self, lba: u64, count: u32, output: &mut [u8]) -> Result<(), Error> {
        let expected = (count as usize)
            .checked_mul(SECTOR_SIZE)
            .ok_or(Error::Overflow)?;
        let end = lba.checked_add(count as u64).ok_or(Error::Overflow)?;
        if output.len() != expected || end > self.sector_count() {
            self.out_of_range_reads += 1;
            return Err(Error::OutOfRange);
        }
        let start = lba as usize * SECTOR_SIZE;
        output.copy_from_slice(&self.bytes[start..start + expected]);
        Ok(())
    }
}

fn fixture_dir() -> PathBuf {
    PathBuf::from(
        env::var_os("S01_FIXTURE_DIR").expect("S01_FIXTURE_DIR points outside the source tree"),
    )
}
fn pattern(index: u64) -> u8 {
    ((index * 29 + 7) & 0xff) as u8
}
fn expected_error(name: &str) -> Error {
    match name {
        "InvalidBootSector" => Error::InvalidBootSector,
        "InvalidGeometry" => Error::InvalidGeometry,
        "InvalidFsInfo" => Error::InvalidFsInfo,
        "InvalidBackupBootSector" => Error::InvalidBackupBootSector,
        "Fat12Unsupported" => Error::Fat12Unsupported,
        "FreeCluster" => Error::FreeCluster,
        "ReservedCluster" => Error::ReservedCluster,
        "BadCluster" => Error::BadCluster,
        "InvalidCluster" => Error::InvalidCluster,
        "ClusterCycle" => Error::ClusterCycle,
        "MirrorConflict" => Error::MirrorConflict,
        "OverlappingPartitions" => Error::OverlappingPartitions,
        "UnsupportedPartitionScheme" => Error::UnsupportedPartitionScheme,
        "InvalidPartition" => Error::InvalidPartition,
        other => panic!("unknown expected error: {other}"),
    }
}

fn verify_positive(name: &str, selection: Selection, kind: FatKind, big_size: u64) {
    let mut image = Image::load(name);
    let mut scratch = [0u16; 260];
    let mut volume = Volume::mount(&mut image, selection).expect("mount external FAT image");
    let geometry = volume.geometry();
    assert_eq!(geometry.kind, kind);
    assert_eq!(geometry.bytes_per_sector, 512);
    assert!(geometry.cluster_count >= 4085);
    let mut nested = volume
        .open_file("DIR/SUB/Long Name.txt", &mut scratch)
        .expect("checked LFN nested path");
    let mut nested_bytes = [0u8; 128];
    let nested_len = nested.read(&mut nested_bytes).unwrap();
    assert_eq!(
        &nested_bytes[..nested_len],
        b"ProtoOS S-01 nested LFN fixture\r\n"
    );
    assert_eq!(nested.read(&mut nested_bytes).unwrap(), 0);
    drop(nested);

    let mut empty = volume.open_file("EMPTY.BIN", &mut scratch).unwrap();
    assert!(empty.is_empty());
    assert_eq!(empty.read(&mut nested_bytes).unwrap(), 0);
    drop(empty);

    let mut big = volume
        .open_file("BIG.BIN", &mut scratch)
        .expect("large fragmented file");
    assert_eq!(big.len(), big_size);
    let mut offset = 0u64;
    let mut buffer = [0u8; 8192];
    loop {
        let count = big.read(&mut buffer).unwrap();
        if count == 0 {
            break;
        }
        for (index, value) in buffer[..count].iter().enumerate() {
            assert_eq!(
                *value,
                pattern(offset + index as u64),
                "payload byte {}",
                offset + index as u64
            );
        }
        offset += count as u64;
    }
    assert_eq!(offset, big_size);
    big.seek(123_451).unwrap();
    let mut probe = [0u8; 4096];
    assert_eq!(big.read(&mut probe).unwrap(), probe.len());
    for (index, value) in probe.iter().enumerate() {
        assert_eq!(*value, pattern(123_451 + index as u64));
    }
    assert_eq!(big.seek(big_size + 1), Err(Error::OutOfRange));
    assert_eq!(image.out_of_range_reads, 0);
}

#[test]
fn raw_fat16_reads_nested_lfn_empty_and_fragmented_file() {
    verify_positive("fat16-raw.img", Selection::Raw, FatKind::Fat16, 3_500_000);
}

#[test]
fn raw_fat32_reads_nested_lfn_empty_and_fragmented_file() {
    verify_positive(
        "fat32-raw.img",
        Selection::Raw,
        FatKind::Fat32,
        30 * 1024 * 1024,
    );
}

#[test]
fn mbr_primary_zero_reads_volume_relative_to_partition() {
    verify_positive(
        "mbr-fat16.img",
        Selection::MbrPrimary(0),
        FatKind::Fat16,
        3_500_000,
    );
}

#[test]
fn corruption_matrix_is_rejected_at_mount_or_read() {
    let cases = [
        (
            "fat12-unsupported.img",
            "Fat12Unsupported",
            Selection::Raw,
            false,
        ),
        (
            "bad-boot-signature.img",
            "InvalidBootSector",
            Selection::Raw,
            false,
        ),
        (
            "bad-total-sectors.img",
            "InvalidGeometry",
            Selection::Raw,
            false,
        ),
        ("bad-fsinfo.img", "InvalidFsInfo", Selection::Raw, false),
        (
            "bad-backup-boot.img",
            "InvalidBackupBootSector",
            Selection::Raw,
            false,
        ),
        ("fat16-free-chain.img", "FreeCluster", Selection::Raw, true),
        (
            "fat16-reserved-chain.img",
            "ReservedCluster",
            Selection::Raw,
            true,
        ),
        ("fat16-bad-chain.img", "BadCluster", Selection::Raw, true),
        (
            "fat16-out-of-range-chain.img",
            "InvalidCluster",
            Selection::Raw,
            true,
        ),
        (
            "fat16-cycle-chain.img",
            "ClusterCycle",
            Selection::Raw,
            true,
        ),
        (
            "fat16-mirror-conflict.img",
            "MirrorConflict",
            Selection::Raw,
            true,
        ),
        (
            "mbr-overlap.img",
            "OverlappingPartitions",
            Selection::MbrPrimary(0),
            false,
        ),
        (
            "mbr-extended.img",
            "UnsupportedPartitionScheme",
            Selection::MbrPrimary(0),
            false,
        ),
        (
            "mbr-out-of-range.img",
            "InvalidPartition",
            Selection::MbrPrimary(0),
            false,
        ),
    ];
    for (name, expected, selection, corrupt_chain) in cases {
        let mut image = Image::load(name);
        let result = Volume::mount(&mut image, selection);
        if corrupt_chain {
            let mut volume =
                result.unwrap_or_else(|error| panic!("{name} rejected too early: {error:?}"));
            let mut scratch = [0u16; 260];
            let mut file = volume.open_file("BIG.BIN", &mut scratch).unwrap();
            let mut buffer = [0u8; 1024];
            assert_eq!(
                file.read(&mut buffer),
                Err(expected_error(expected)),
                "{name}"
            );
        } else {
            assert_eq!(result.err(), Some(expected_error(expected)), "{name}");
        }
        assert_eq!(
            image.out_of_range_reads, 0,
            "parser attempted out-of-range IO for {name}"
        );
    }
}
