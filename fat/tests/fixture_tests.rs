use protoos_fat_ro::{BlockRead, Error, FatKind, SECTOR_SIZE, Selection, Volume};
use std::{cell::Cell, env, fs, path::PathBuf, rc::Rc};

struct Image {
    bytes: Vec<u8>,
    out_of_range_reads: usize,
    fail_lba_once: Rc<Cell<Option<u64>>>,
}
impl Image {
    fn load(name: &str) -> Self {
        let path = fixture_dir().join(name);
        Self {
            bytes: fs::read(path).expect("read external-tool fixture"),
            out_of_range_reads: 0,
            fail_lba_once: Rc::new(Cell::new(None)),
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
        if self.fail_lba_once.get() == Some(lba) && count == 1 {
            self.fail_lba_once.set(None);
            return Err(Error::Io);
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

fn name_is(name: &[u16], expected: &str) -> bool {
    name.len() == expected.len()
        && name
            .iter()
            .zip(expected.bytes())
            .all(|(actual, expected)| *actual == expected as u16)
}

fn fallback_short_name() -> String {
    fs::read_to_string(fixture_dir().join("fat16-lfn-fallback.shortname"))
        .expect("generator records the independently assigned short alias")
        .trim()
        .to_owned()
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

    let mut root_big = false;
    let mut root_dir = false;
    let mut root_empty = false;
    let root_count = volume
        .enumerate_directory("", &mut scratch, |name, entry| {
            root_big |= name_is(name, "BIG.BIN") && !entry.is_directory;
            root_dir |= name_is(name, "DIR") && entry.is_directory;
            root_empty |= name_is(name, "EMPTY.BIN") && entry.size == 0;
            true
        })
        .expect("enumerate root directory");
    assert!(root_count >= 4);
    assert!(root_big && root_dir && root_empty);
    let mut nested_found = false;
    assert_eq!(
        volume
            .enumerate_directory("DIR/SUB", &mut scratch, |name, entry| {
                nested_found |= name_is(name, "Long Name.txt") && !entry.is_directory;
                true
            })
            .expect("enumerate nested directory"),
        1
    );
    assert!(nested_found);
    assert_eq!(
        volume.enumerate_directory("MISSING", &mut scratch, |_, _| true),
        Err(Error::NotFound)
    );
    assert_eq!(
        volume.enumerate_directory("BIG.BIN", &mut scratch, |_, _| true),
        Err(Error::NotDirectory)
    );
    assert_eq!(
        volume.open_file("MISSING.BIN", &mut scratch).err(),
        Some(Error::NotFound)
    );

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
fn failed_second_cluster_read_keeps_file_cursor_retryable() {
    let mut image = Image::load("fat16-raw.img");
    let failure = image.fail_lba_once.clone();
    let mut scratch = [0u16; 260];
    let (geometry, entry) = {
        let mut volume = Volume::mount(&mut image, Selection::Raw).unwrap();
        let mut big = None;
        volume
            .enumerate_directory("/", &mut scratch, |name, entry| {
                if name_is(name, "BIG.BIN") {
                    big = Some(entry);
                }
                true
            })
            .unwrap();
        (volume.geometry(), big.expect("BIG.BIN directory entry"))
    };
    assert!(!entry.is_directory);
    assert!(entry.first_cluster >= 2);
    let fat_byte = entry.first_cluster as usize * 2;
    let fat_offset = geometry.reserved_sectors as usize * SECTOR_SIZE + fat_byte;
    let second_cluster =
        u16::from_le_bytes([image.bytes[fat_offset], image.bytes[fat_offset + 1]]) as u32;
    assert!(second_cluster >= 2);
    let second_lba = geometry.first_data_sector as u64
        + (second_cluster - 2) as u64 * geometry.sectors_per_cluster as u64;

    let mut volume = Volume::mount(&mut image, Selection::Raw).unwrap();
    let mut file = volume.open_file("BIG.BIN", &mut scratch).unwrap();
    failure.set(Some(second_lba));
    let mut bytes = [0u8; 1024];
    assert_eq!(file.read(&mut bytes), Err(Error::Io));
    assert_eq!(
        failure.get(),
        None,
        "the injected second-cluster fault fired"
    );
    assert_eq!(
        file.position(),
        0,
        "failed read does not advance the cursor"
    );
    assert_eq!(file.read(&mut bytes), Ok(bytes.len()));
    assert_eq!(file.position(), bytes.len() as u64);
    for (index, byte) in bytes.iter().enumerate() {
        assert_eq!(*byte, pattern(index as u64), "retry byte {index}");
    }
}

#[test]
fn malformed_lfn_falls_back_to_valid_short_name() {
    let mut image = Image::load("fat16-lfn-fallback.img");
    let alias = fallback_short_name();
    let mut scratch = [0u16; 260];
    let mut volume = Volume::mount(&mut image, Selection::Raw).unwrap();
    let mut saw_alias = false;
    let mut saw_bad_long_name = false;
    volume
        .enumerate_directory("", &mut scratch, |name, _| {
            saw_alias |= name_is(name, &alias);
            saw_bad_long_name |= name_is(name, "Fallback Name.txt");
            true
        })
        .expect("malformed LFN does not make the directory unreadable");
    assert!(
        saw_alias,
        "valid SFN remains available after LFN corruption"
    );
    assert!(!saw_bad_long_name, "invalid LFN is not exposed");
    let mut file = volume
        .open_file(&alias, &mut scratch)
        .expect("short alias remains openable after malformed LFN");
    let mut bytes = [0u8; 64];
    let count = file.read(&mut bytes).unwrap();
    assert_eq!(&bytes[..count], b"Malformed LFN fallback fixture\r\n");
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
        (
            "backup-bytes-per-sector-high.img",
            "InvalidBackupBootSector",
            Selection::Raw,
            false,
        ),
        (
            "backup-reserved-sectors-high.img",
            "InvalidBackupBootSector",
            Selection::Raw,
            false,
        ),
        (
            "backup-total-sectors-high.img",
            "InvalidBackupBootSector",
            Selection::Raw,
            false,
        ),
        (
            "backup-fat-size-high.img",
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
