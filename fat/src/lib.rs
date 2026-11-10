#![no_std]
#![forbid(unsafe_code)]

//! Bounded, read-only FAT16/FAT32 access shared by host tests and the kernel.
//! The device owns sector I/O; this module owns geometry and volume bounds.

pub const SECTOR_SIZE: usize = 512;
const ENTRY_SIZE: usize = 32;
const MAX_PATH_DEPTH: usize = 32;
pub const NAME_BUFFER_UNITS: usize = 260;
const MAX_LFN_UNITS: usize = NAME_BUFFER_UNITS;

pub trait BlockRead {
    fn sector_size(&self) -> u32;
    fn sector_count(&self) -> u64;
    /// Read exactly `count` complete device sectors or return an error.
    fn read_blocks(&mut self, lba: u64, count: u32, output: &mut [u8]) -> Result<(), Error>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    Io,
    UnsupportedSectorSize,
    OutOfRange,
    Overflow,
    InvalidMbr,
    InvalidPartition,
    OverlappingPartitions,
    UnsupportedPartitionScheme,
    InvalidBootSector,
    InvalidGeometry,
    Fat12Unsupported,
    FatKindMismatch,
    InvalidFsInfo,
    InvalidBackupBootSector,
    MirrorConflict,
    FreeCluster,
    ReservedCluster,
    BadCluster,
    UnexpectedEndOfChain,
    InvalidCluster,
    ClusterCycle,
    DirectoryMalformed,
    InvalidPath,
    NotFound,
    IsDirectory,
    NotDirectory,
    UnsupportedNameEncoding,
    FileTooLarge,
    BufferTooSmall,
}

impl Error {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Io => "IO",
            Self::UnsupportedSectorSize => "UNSUPPORTED_SECTOR_SIZE",
            Self::OutOfRange => "OUT_OF_RANGE",
            Self::Overflow => "OVERFLOW",
            Self::InvalidMbr => "INVALID_MBR",
            Self::InvalidPartition => "INVALID_PARTITION",
            Self::OverlappingPartitions => "OVERLAPPING_PARTITIONS",
            Self::UnsupportedPartitionScheme => "UNSUPPORTED_PARTITION_SCHEME",
            Self::InvalidBootSector => "INVALID_BOOT_SECTOR",
            Self::InvalidGeometry => "INVALID_GEOMETRY",
            Self::Fat12Unsupported => "FAT12_UNSUPPORTED",
            Self::FatKindMismatch => "FAT_KIND_MISMATCH",
            Self::InvalidFsInfo => "INVALID_FSINFO",
            Self::InvalidBackupBootSector => "INVALID_BACKUP_BOOT",
            Self::MirrorConflict => "MIRROR_CONFLICT",
            Self::FreeCluster => "FREE_CLUSTER",
            Self::ReservedCluster => "RESERVED_CLUSTER",
            Self::BadCluster => "BAD_CLUSTER",
            Self::UnexpectedEndOfChain => "UNEXPECTED_EOC",
            Self::InvalidCluster => "INVALID_CLUSTER",
            Self::ClusterCycle => "CLUSTER_CYCLE",
            Self::DirectoryMalformed => "DIRECTORY_MALFORMED",
            Self::InvalidPath => "INVALID_PATH",
            Self::NotFound => "NOT_FOUND",
            Self::IsDirectory => "IS_DIRECTORY",
            Self::NotDirectory => "NOT_DIRECTORY",
            Self::UnsupportedNameEncoding => "UNSUPPORTED_NAME_ENCODING",
            Self::FileTooLarge => "FILE_TOO_LARGE",
            Self::BufferTooSmall => "BUFFER_TOO_SMALL",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Selection {
    Raw,
    MbrPrimary(u8),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FatKind {
    Fat16,
    Fat32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Geometry {
    pub kind: FatKind,
    pub bytes_per_sector: u16,
    pub sectors_per_cluster: u8,
    pub reserved_sectors: u16,
    pub fat_count: u8,
    pub fat_sectors: u32,
    pub total_sectors: u32,
    pub first_data_sector: u32,
    pub cluster_count: u32,
    pub root_cluster: u32,
    pub root_dir_first_sector: u32,
    pub root_dir_sectors: u32,
    pub active_fat: u8,
    pub mirrored_fats: bool,
    pub fs_info_sector: Option<u16>,
    pub backup_boot_sector: Option<u16>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Entry {
    pub first_cluster: u32,
    pub size: u32,
    pub is_directory: bool,
    pub attributes: u8,
}

#[derive(Clone, Copy)]
struct ParsedEntry {
    entry: Entry,
    name_len: Option<usize>,
}

#[derive(Clone, Copy)]
enum DirectoryStart {
    FixedRoot,
    Cluster(u32),
}

pub struct Volume<'a, D: BlockRead> {
    device: &'a mut D,
    partition_start: u64,
    partition_sectors: u64,
    geometry: Geometry,
}

impl<'a, D: BlockRead> Volume<'a, D> {
    pub fn mount(device: &'a mut D, selection: Selection) -> Result<Self, Error> {
        if device.sector_size() != SECTOR_SIZE as u32 {
            return Err(Error::UnsupportedSectorSize);
        }
        let (partition_start, partition_sectors) = match selection {
            Selection::Raw => (0, device.sector_count()),
            Selection::MbrPrimary(index) => select_primary(device, index)?,
        };
        let geometry = parse_geometry(device, partition_start, partition_sectors)?;
        Ok(Self {
            device,
            partition_start,
            partition_sectors,
            geometry,
        })
    }

    pub fn geometry(&self) -> Geometry {
        self.geometry
    }

    pub fn partition(&self) -> (u64, u64) {
        (self.partition_start, self.partition_sectors)
    }

    pub fn open_file<'v>(
        &'v mut self,
        path: &str,
        name_scratch: &mut [u16; NAME_BUFFER_UNITS],
    ) -> Result<ReadFile<'v, 'a, D>, Error> {
        if path.is_empty() || !path.is_ascii() || path.len() > 4096 {
            return Err(Error::InvalidPath);
        }
        let mut parts = path.split('/').filter(|part| !part.is_empty());
        let mut component_count = 0usize;
        let mut directory = if self.geometry.kind == FatKind::Fat16 {
            DirectoryStart::FixedRoot
        } else {
            DirectoryStart::Cluster(self.geometry.root_cluster)
        };
        let mut found = None;
        while let Some(component) = parts.next() {
            component_count += 1;
            if component_count > MAX_PATH_DEPTH || !valid_component(component) {
                return Err(Error::InvalidPath);
            }
            let entry = self.find_entry(directory, component, name_scratch)?;
            if parts.clone().next().is_some() {
                if !entry.is_directory {
                    return Err(Error::NotDirectory);
                }
                if entry.first_cluster < 2 {
                    return Err(Error::DirectoryMalformed);
                }
                directory = DirectoryStart::Cluster(entry.first_cluster);
            } else {
                found = Some(entry);
            }
        }
        let entry = found.ok_or(Error::InvalidPath)?;
        if entry.is_directory {
            return Err(Error::IsDirectory);
        }
        if entry.size > 0 && (entry.first_cluster < 2 || !self.valid_cluster(entry.first_cluster)) {
            return Err(Error::DirectoryMalformed);
        }
        if entry.size == 0 && entry.first_cluster != 0 && !self.valid_cluster(entry.first_cluster) {
            return Err(Error::InvalidCluster);
        }
        let cluster_bytes =
            self.geometry.bytes_per_sector as u64 * self.geometry.sectors_per_cluster as u64;
        if (entry.size as u64).div_ceil(cluster_bytes) > self.geometry.cluster_count as u64 {
            return Err(Error::FileTooLarge);
        }
        Ok(ReadFile {
            volume: self,
            first_cluster: entry.first_cluster,
            current_cluster: entry.first_cluster,
            cluster_index: 0,
            slow: Some(entry.first_cluster),
            fast: Some(entry.first_cluster),
            steps: 0,
            size: entry.size,
            position: 0,
        })
    }

    /// Enumerate visible entries in a root or nested directory without allocating.
    /// `name_buffer` is reused for each callback and is valid only for that call.
    /// Entries are reported in on-disk order; deleted entries, volume labels, and
    /// the `.`/`..` navigation entries are omitted. Names are ASCII in UTF-16
    /// form. If a short name requires an unsupported OEM code page, enumeration
    /// returns `UnsupportedNameEncoding` rather than silently omitting it.
    /// Return `true` from `visit` to continue or `false` to stop after this entry.
    /// The result is the number of entries delivered, including the stopping entry.
    pub fn enumerate_directory<F>(
        &mut self,
        path: &str,
        name_buffer: &mut [u16; NAME_BUFFER_UNITS],
        mut visit: F,
    ) -> Result<usize, Error>
    where
        F: FnMut(&[u16], Entry) -> bool,
    {
        let directory = self.directory_for_path(path, name_buffer)?;
        self.walk_directory(directory, name_buffer, |name, entry| {
            let name = name.ok_or(Error::UnsupportedNameEncoding)?;
            Ok(visit(name, entry))
        })
    }

    fn directory_for_path(
        &mut self,
        path: &str,
        name_scratch: &mut [u16; MAX_LFN_UNITS],
    ) -> Result<DirectoryStart, Error> {
        if !path.is_ascii() || path.len() > 4096 {
            return Err(Error::InvalidPath);
        }
        let mut directory = if self.geometry.kind == FatKind::Fat16 {
            DirectoryStart::FixedRoot
        } else {
            DirectoryStart::Cluster(self.geometry.root_cluster)
        };
        let mut count = 0usize;
        for component in path.split('/').filter(|part| !part.is_empty()) {
            count += 1;
            if count > MAX_PATH_DEPTH || !valid_component(component) {
                return Err(Error::InvalidPath);
            }
            let entry = self.find_entry(directory, component, name_scratch)?;
            if !entry.is_directory {
                return Err(Error::NotDirectory);
            }
            if entry.first_cluster < 2 || !self.valid_cluster(entry.first_cluster) {
                return Err(Error::DirectoryMalformed);
            }
            directory = DirectoryStart::Cluster(entry.first_cluster);
        }
        Ok(directory)
    }

    fn find_entry(
        &mut self,
        directory: DirectoryStart,
        wanted: &str,
        name_scratch: &mut [u16; MAX_LFN_UNITS],
    ) -> Result<Entry, Error> {
        let mut found = None;
        self.walk_directory(directory, name_scratch, |name, entry| {
            if name.is_some_and(|name| ascii_eq_utf16(wanted, name)) {
                found = Some(entry);
                Ok(false)
            } else {
                Ok(true)
            }
        })?;
        found.ok_or(Error::NotFound)
    }

    fn walk_directory<F>(
        &mut self,
        directory: DirectoryStart,
        name_scratch: &mut [u16; MAX_LFN_UNITS],
        mut visit: F,
    ) -> Result<usize, Error>
    where
        F: FnMut(Option<&[u16]>, Entry) -> Result<bool, Error>,
    {
        let mut lfn = LfnState::new();
        let mut count = 0usize;
        match directory {
            DirectoryStart::FixedRoot => {
                for sector_index in 0..self.geometry.root_dir_sectors {
                    let sector = self.geometry.root_dir_first_sector + sector_index;
                    let mut bytes = [0u8; SECTOR_SIZE];
                    self.read_volume_sector(sector, &mut bytes)?;
                    for raw in bytes.chunks_exact(ENTRY_SIZE) {
                        if raw[0] == 0x00 {
                            return Ok(count);
                        }
                        if let Some(parsed) = parse_directory_entry(
                            raw,
                            &mut lfn,
                            name_scratch,
                            self.geometry.kind,
                            self.geometry.cluster_count,
                        )? {
                            let name = parsed.name_len.map(|len| &name_scratch[..len]);
                            if name.is_some_and(is_dot_entry) {
                                continue;
                            }
                            count = count.checked_add(1).ok_or(Error::Overflow)?;
                            if !visit(name, parsed.entry)? {
                                return Ok(count);
                            }
                        }
                    }
                }
            }
            DirectoryStart::Cluster(first) => {
                let mut cluster = first;
                let mut slow = Some(first);
                let mut fast = Some(first);
                let mut steps = 0u32;
                loop {
                    if !self.valid_cluster(cluster) {
                        return Err(Error::InvalidCluster);
                    }
                    let first_sector = self.cluster_first_sector(cluster)?;
                    for sector_offset in 0..self.geometry.sectors_per_cluster as u32 {
                        let mut bytes = [0u8; SECTOR_SIZE];
                        self.read_volume_sector(first_sector + sector_offset, &mut bytes)?;
                        for raw in bytes.chunks_exact(ENTRY_SIZE) {
                            if raw[0] == 0x00 {
                                return Ok(count);
                            }
                            if let Some(parsed) = parse_directory_entry(
                                raw,
                                &mut lfn,
                                name_scratch,
                                self.geometry.kind,
                                self.geometry.cluster_count,
                            )? {
                                let name = parsed.name_len.map(|len| &name_scratch[..len]);
                                if name.is_some_and(is_dot_entry) {
                                    continue;
                                }
                                count = count.checked_add(1).ok_or(Error::Overflow)?;
                                if !visit(name, parsed.entry)? {
                                    return Ok(count);
                                }
                            }
                        }
                    }
                    if !self.advance_chain(&mut cluster, &mut slow, &mut fast, &mut steps)? {
                        break;
                    }
                }
            }
        }
        Ok(count)
    }

    fn read_volume_sector(
        &mut self,
        relative: u32,
        output: &mut [u8; SECTOR_SIZE],
    ) -> Result<(), Error> {
        if relative as u64 >= self.partition_sectors || relative >= self.geometry.total_sectors {
            return Err(Error::OutOfRange);
        }
        let lba = self
            .partition_start
            .checked_add(relative as u64)
            .ok_or(Error::Overflow)?;
        self.device.read_blocks(lba, 1, output)
    }

    fn cluster_first_sector(&self, cluster: u32) -> Result<u32, Error> {
        if !self.valid_cluster(cluster) {
            return Err(Error::InvalidCluster);
        }
        let sector = (cluster - 2)
            .checked_mul(self.geometry.sectors_per_cluster as u32)
            .and_then(|n| self.geometry.first_data_sector.checked_add(n))
            .ok_or(Error::Overflow)?;
        if sector >= self.geometry.total_sectors {
            return Err(Error::OutOfRange);
        }
        Ok(sector)
    }

    fn valid_cluster(&self, cluster: u32) -> bool {
        cluster >= 2 && cluster < self.geometry.cluster_count.saturating_add(2)
    }

    fn next_cluster(&mut self, cluster: u32) -> Result<Option<u32>, Error> {
        if !self.valid_cluster(cluster) {
            return Err(Error::InvalidCluster);
        }
        let entry_size = if self.geometry.kind == FatKind::Fat16 {
            2u32
        } else {
            4u32
        };
        let byte_offset = cluster.checked_mul(entry_size).ok_or(Error::Overflow)?;
        let sector_in_fat = byte_offset / SECTOR_SIZE as u32;
        if sector_in_fat >= self.geometry.fat_sectors {
            return Err(Error::OutOfRange);
        }
        let offset = (byte_offset % SECTOR_SIZE as u32) as usize;
        let mut values = [0u32; 2];
        let count = if self.geometry.mirrored_fats && self.geometry.fat_count > 1 {
            2
        } else {
            1
        };
        for (copy, value) in values.iter_mut().enumerate().take(count) {
            let fat_index = if self.geometry.mirrored_fats {
                copy as u8
            } else {
                self.geometry.active_fat
            };
            let sector = (self.geometry.reserved_sectors as u32)
                .checked_add(
                    (fat_index as u32)
                        .checked_mul(self.geometry.fat_sectors)
                        .ok_or(Error::Overflow)?,
                )
                .and_then(|n| n.checked_add(sector_in_fat))
                .ok_or(Error::Overflow)?;
            let mut bytes = [0u8; SECTOR_SIZE];
            self.read_volume_sector(sector, &mut bytes)?;
            *value = if self.geometry.kind == FatKind::Fat16 {
                u16::from_le_bytes([bytes[offset], bytes[offset + 1]]) as u32
            } else {
                u32::from_le_bytes([
                    bytes[offset],
                    bytes[offset + 1],
                    bytes[offset + 2],
                    bytes[offset + 3],
                ]) & 0x0fff_ffff
            };
        }
        if count == 2 && values[0] != values[1] {
            return Err(Error::MirrorConflict);
        }
        let value = values[0];
        match self.geometry.kind {
            FatKind::Fat16 => {
                classify_next(value, 0xfff0, 0xfff7, 0xfff8, self.geometry.cluster_count)
            }
            FatKind::Fat32 => classify_next(
                value,
                0x0fff_fff0,
                0x0fff_fff7,
                0x0fff_fff8,
                self.geometry.cluster_count,
            ),
        }
    }

    fn advance_chain(
        &mut self,
        current: &mut u32,
        slow: &mut Option<u32>,
        fast: &mut Option<u32>,
        steps: &mut u32,
    ) -> Result<bool, Error> {
        let Some(next) = self.next_cluster(*current)? else {
            return Ok(false);
        };
        *current = next;
        *steps = steps.checked_add(1).ok_or(Error::Overflow)?;
        *slow = match *slow {
            Some(cluster) => self.next_cluster(cluster)?,
            None => None,
        };
        *fast = match *fast {
            Some(cluster) => match self.next_cluster(cluster)? {
                Some(one) => self.next_cluster(one)?,
                None => None,
            },
            None => None,
        };
        if *steps > self.geometry.cluster_count {
            return Err(Error::ClusterCycle);
        }
        if *steps > 0 && slow.is_some() && slow == fast {
            return Err(Error::ClusterCycle);
        }
        Ok(true)
    }
}

pub struct ReadFile<'v, 'd, D: BlockRead> {
    volume: &'v mut Volume<'d, D>,
    first_cluster: u32,
    current_cluster: u32,
    cluster_index: u64,
    slow: Option<u32>,
    fast: Option<u32>,
    steps: u32,
    size: u32,
    position: u64,
}

impl<D: BlockRead> ReadFile<'_, '_, D> {
    pub fn len(&self) -> u64 {
        self.size as u64
    }
    pub fn is_empty(&self) -> bool {
        self.size == 0
    }
    pub fn position(&self) -> u64 {
        self.position
    }
    pub fn seek(&mut self, position: u64) -> Result<(), Error> {
        if position > self.size as u64 {
            return Err(Error::OutOfRange);
        }
        self.position = position;
        let cluster_bytes = self.volume.geometry.bytes_per_sector as u64
            * self.volume.geometry.sectors_per_cluster as u64;
        if position / cluster_bytes < self.cluster_index {
            self.current_cluster = self.first_cluster;
            self.cluster_index = 0;
            self.slow = Some(self.first_cluster);
            self.fast = Some(self.first_cluster);
            self.steps = 0;
        }
        Ok(())
    }

    /// Read from the current position. On `Err`, the file position and chain
    /// cursor are unchanged and may be retried. The output buffer is unspecified
    /// on `Err`, because sectors read before the failure may already be copied.
    pub fn read(&mut self, output: &mut [u8]) -> Result<usize, Error> {
        // Cursor and chain state are committed only on success. A failed block
        // read may already have populated part of `output`, which is unspecified
        // on Err; the file position remains retryable at its original offset.
        if output.is_empty() || self.position >= self.size as u64 {
            return Ok(0);
        }
        let available = (self.size as u64 - self.position).min(output.len() as u64) as usize;
        let cluster_bytes = self.volume.geometry.bytes_per_sector as u64
            * self.volume.geometry.sectors_per_cluster as u64;
        let target_cluster_index = self.position / cluster_bytes;
        if target_cluster_index >= self.volume.geometry.cluster_count as u64 {
            return Err(Error::FileTooLarge);
        }
        let mut current_cluster = self.current_cluster;
        let mut cluster_index = self.cluster_index;
        let mut slow = self.slow;
        let mut fast = self.fast;
        let mut steps = self.steps;
        while cluster_index < target_cluster_index {
            if !self
                .volume
                .advance_chain(&mut current_cluster, &mut slow, &mut fast, &mut steps)?
            {
                return Err(Error::UnexpectedEndOfChain);
            }
            cluster_index += 1;
        }
        let mut copied = 0usize;
        let mut absolute = self.position;
        while copied < available {
            let within_cluster = absolute % cluster_bytes;
            let sector_index = (within_cluster / SECTOR_SIZE as u64) as u32;
            let sector_offset = (within_cluster % SECTOR_SIZE as u64) as usize;
            let first_sector = self.volume.cluster_first_sector(current_cluster)?;
            let mut bytes = [0u8; SECTOR_SIZE];
            self.volume
                .read_volume_sector(first_sector + sector_index, &mut bytes)?;
            let amount = (SECTOR_SIZE - sector_offset).min(available - copied);
            output[copied..copied + amount]
                .copy_from_slice(&bytes[sector_offset..sector_offset + amount]);
            copied += amount;
            absolute += amount as u64;
            if absolute < self.size as u64 && absolute % cluster_bytes == 0 {
                if !self.volume.advance_chain(
                    &mut current_cluster,
                    &mut slow,
                    &mut fast,
                    &mut steps,
                )? {
                    return Err(Error::UnexpectedEndOfChain);
                }
                cluster_index += 1;
            }
        }
        self.position += copied as u64;
        self.current_cluster = current_cluster;
        self.cluster_index = cluster_index;
        self.slow = slow;
        self.fast = fast;
        self.steps = steps;
        Ok(copied)
    }
}

fn select_primary<D: BlockRead>(device: &mut D, index: u8) -> Result<(u64, u64), Error> {
    if index > 3 || device.sector_size() != SECTOR_SIZE as u32 || device.sector_count() == 0 {
        return Err(Error::InvalidPartition);
    }
    let mut sector = [0u8; SECTOR_SIZE];
    device.read_blocks(0, 1, &mut sector)?;
    if sector[510] != 0x55 || sector[511] != 0xaa {
        return Err(Error::InvalidMbr);
    }
    let mut selected = None;
    let mut ranges = [(0u64, 0u64); 4];
    let mut count = 0usize;
    for i in 0..4usize {
        let offset = 446 + i * 16;
        let kind = sector[offset + 4];
        if !matches!(sector[offset], 0x00 | 0x80) {
            return Err(Error::InvalidPartition);
        }
        let start = u32::from_le_bytes(
            sector[offset + 8..offset + 12]
                .try_into()
                .map_err(|_| Error::InvalidMbr)?,
        ) as u64;
        let len = u32::from_le_bytes(
            sector[offset + 12..offset + 16]
                .try_into()
                .map_err(|_| Error::InvalidMbr)?,
        ) as u64;
        if kind == 0 && start == 0 && len == 0 {
            continue;
        }
        if kind == 0 || len == 0 || start == 0 {
            return Err(Error::InvalidPartition);
        }
        if matches!(kind, 0x05 | 0x0f | 0x85 | 0xee) {
            return Err(Error::UnsupportedPartitionScheme);
        }
        let end = start.checked_add(len).ok_or(Error::Overflow)?;
        if end > device.sector_count() {
            return Err(Error::InvalidPartition);
        }
        for &(other_start, other_end) in ranges.iter().take(count) {
            if start < other_end && other_start < end {
                return Err(Error::OverlappingPartitions);
            }
        }
        ranges[count] = (start, end);
        count += 1;
        if i == index as usize {
            selected = Some((start, len));
        }
    }
    selected.ok_or(Error::InvalidPartition)
}

fn parse_geometry<D: BlockRead>(
    device: &mut D,
    start: u64,
    partition_sectors: u64,
) -> Result<Geometry, Error> {
    if partition_sectors == 0
        || start
            .checked_add(partition_sectors)
            .ok_or(Error::Overflow)?
            > device.sector_count()
    {
        return Err(Error::OutOfRange);
    }
    let mut boot = [0u8; SECTOR_SIZE];
    device.read_blocks(start, 1, &mut boot)?;
    if boot[510] != 0x55 || boot[511] != 0xaa {
        return Err(Error::InvalidBootSector);
    }
    let bytes_per_sector = le16(&boot, 11)?;
    if !matches!(bytes_per_sector, 512 | 1024 | 2048 | 4096)
        || bytes_per_sector as usize != SECTOR_SIZE
    {
        return Err(Error::UnsupportedSectorSize);
    }
    let sectors_per_cluster = boot[13];
    if sectors_per_cluster == 0
        || !sectors_per_cluster.is_power_of_two()
        || sectors_per_cluster > 128
    {
        return Err(Error::InvalidGeometry);
    }
    let reserved_sectors = le16(&boot, 14)?;
    let fat_count = boot[16];
    let root_entries = le16(&boot, 17)?;
    let total16 = le16(&boot, 19)? as u32;
    let fat16 = le16(&boot, 22)? as u32;
    let total32 = le32(&boot, 32)?;
    let fat32 = le32(&boot, 36)?;
    if reserved_sectors == 0 || !(1..=2).contains(&fat_count) || (total16 != 0 && total32 != 0) {
        return Err(Error::InvalidGeometry);
    }
    let total_sectors = if total16 != 0 { total16 } else { total32 };
    let fat_sectors = if fat16 != 0 { fat16 } else { fat32 };
    if total_sectors == 0 || total_sectors as u64 > partition_sectors || fat_sectors == 0 {
        return Err(Error::InvalidGeometry);
    }
    let root_dir_bytes = (root_entries as u32)
        .checked_mul(ENTRY_SIZE as u32)
        .ok_or(Error::Overflow)?;
    let root_dir_sectors = root_dir_bytes.div_ceil(bytes_per_sector as u32);
    let fats_total = fat_sectors
        .checked_mul(fat_count as u32)
        .ok_or(Error::Overflow)?;
    let first_data_sector = (reserved_sectors as u32)
        .checked_add(fats_total)
        .and_then(|x| x.checked_add(root_dir_sectors))
        .ok_or(Error::Overflow)?;
    if first_data_sector >= total_sectors {
        return Err(Error::InvalidGeometry);
    }
    let data_sectors = total_sectors - first_data_sector;
    let cluster_count = data_sectors / sectors_per_cluster as u32;
    let kind = if cluster_count < 4085 {
        return Err(Error::Fat12Unsupported);
    } else if cluster_count < 65525 {
        FatKind::Fat16
    } else {
        FatKind::Fat32
    };
    if (kind == FatKind::Fat16 && (root_entries == 0 || fat16 == 0))
        || (kind == FatKind::Fat32 && (root_entries != 0 || fat16 != 0 || fat32 == 0))
    {
        return Err(Error::FatKindMismatch);
    }
    let max_cluster = cluster_count.checked_add(1).ok_or(Error::Overflow)?;
    if kind == FatKind::Fat32 && max_cluster > 0x0fff_fff5 {
        return Err(Error::InvalidGeometry);
    }
    let fat_capacity = if kind == FatKind::Fat16 {
        (fat_sectors as u64 * bytes_per_sector as u64) / 2
    } else {
        (fat_sectors as u64 * bytes_per_sector as u64) / 4
    };
    if fat_capacity < cluster_count as u64 + 2 {
        return Err(Error::InvalidGeometry);
    }
    let (root_cluster, active_fat, mirrored_fats, fs_info_sector, backup_boot_sector) =
        if kind == FatKind::Fat32 {
            let flags = le16(&boot, 40)?;
            if le16(&boot, 42)? != 0 {
                return Err(Error::InvalidGeometry);
            }
            if flags & !0x008f != 0 {
                return Err(Error::InvalidGeometry);
            }
            let mirror = flags & 0x80 == 0;
            let active = if mirror { 0 } else { (flags & 0x0f) as u8 };
            if active >= fat_count {
                return Err(Error::InvalidGeometry);
            }
            let root = le32(&boot, 44)? & 0x0fff_ffff;
            if root < 2 || root > max_cluster {
                return Err(Error::InvalidGeometry);
            }
            let fs_info = le16(&boot, 48)?;
            let backup = le16(&boot, 50)?;
            let fs_info = if fs_info == 0xffff {
                None
            } else if fs_info < reserved_sectors {
                Some(fs_info)
            } else {
                return Err(Error::InvalidGeometry);
            };
            let backup = if backup == 0xffff {
                None
            } else if backup > 0 && backup < reserved_sectors {
                Some(backup)
            } else {
                return Err(Error::InvalidGeometry);
            };
            if fs_info.is_some() && fs_info == backup {
                return Err(Error::InvalidGeometry);
            }
            (root, active, mirror, fs_info, backup)
        } else {
            (0, 0, true, None, None)
        };
    if kind == FatKind::Fat32 {
        if let Some(sector) = fs_info_sector {
            validate_fs_info(device, start, sector, cluster_count)?;
        }
        if let Some(sector) = backup_boot_sector {
            validate_backup(device, start, &boot, sector)?;
        }
    }
    Ok(Geometry {
        kind,
        bytes_per_sector,
        sectors_per_cluster,
        reserved_sectors,
        fat_count,
        fat_sectors,
        total_sectors,
        first_data_sector,
        cluster_count,
        root_cluster,
        root_dir_first_sector: reserved_sectors as u32 + fats_total,
        root_dir_sectors,
        active_fat,
        mirrored_fats,
        fs_info_sector,
        backup_boot_sector,
    })
}

fn validate_fs_info<D: BlockRead>(
    device: &mut D,
    start: u64,
    sector: u16,
    cluster_count: u32,
) -> Result<(), Error> {
    let lba = start.checked_add(sector as u64).ok_or(Error::Overflow)?;
    let mut bytes = [0u8; SECTOR_SIZE];
    device.read_blocks(lba, 1, &mut bytes)?;
    if le32(&bytes, 0)? != 0x4161_5252
        || le32(&bytes, 484)? != 0x6141_7272
        || le32(&bytes, 508)? != 0xaa55_0000
    {
        return Err(Error::InvalidFsInfo);
    }
    let free_count = le32(&bytes, 488)?;
    let next_free = le32(&bytes, 492)?;
    if (free_count != u32::MAX && free_count > cluster_count)
        || (next_free != u32::MAX && !(2..=cluster_count + 1).contains(&next_free))
    {
        return Err(Error::InvalidFsInfo);
    }
    Ok(())
}

fn validate_backup<D: BlockRead>(
    device: &mut D,
    start: u64,
    primary: &[u8; SECTOR_SIZE],
    sector: u16,
) -> Result<(), Error> {
    let lba = start.checked_add(sector as u64).ok_or(Error::Overflow)?;
    let mut backup = [0u8; SECTOR_SIZE];
    device.read_blocks(lba, 1, &mut backup)?;
    // BPB bytes 11..52 contain the complete geometry and FAT32 extension
    // fields, including high bytes of multi-byte values. OEM/reserved boot
    // code and the extended volume label/signature are intentionally excluded.
    if backup[11..52] != primary[11..52] || backup[510..512] != primary[510..512] {
        return Err(Error::InvalidBackupBootSector);
    }
    Ok(())
}

fn classify_next(
    value: u32,
    reserved: u32,
    bad: u32,
    eoc: u32,
    clusters: u32,
) -> Result<Option<u32>, Error> {
    if value == 0 {
        return Err(Error::FreeCluster);
    }
    if value == 1 || (value >= reserved && value < bad) {
        return Err(Error::ReservedCluster);
    }
    if value == bad {
        return Err(Error::BadCluster);
    }
    if value >= eoc {
        return Ok(None);
    }
    if value < 2 || value > clusters + 1 {
        return Err(Error::InvalidCluster);
    }
    Ok(Some(value))
}

struct LfnState {
    valid: bool,
    next_sequence: u8,
    checksum: u8,
    units: [u16; MAX_LFN_UNITS],
}
impl LfnState {
    const fn new() -> Self {
        Self {
            valid: false,
            next_sequence: 0,
            checksum: 0,
            units: [0xffff; MAX_LFN_UNITS],
        }
    }
    fn reset(&mut self) {
        self.valid = false;
        self.next_sequence = 0;
        self.checksum = 0;
        self.units.fill(0xffff);
    }
}

fn parse_directory_entry(
    raw: &[u8],
    lfn: &mut LfnState,
    scratch: &mut [u16; MAX_LFN_UNITS],
    kind: FatKind,
    cluster_count: u32,
) -> Result<Option<ParsedEntry>, Error> {
    if raw.len() != ENTRY_SIZE {
        return Err(Error::DirectoryMalformed);
    }
    if raw[0] == 0xe5 {
        lfn.reset();
        return Ok(None);
    }
    if raw[11] == 0x0f {
        let sequence = raw[0] & 0x1f;
        let last = raw[0] & 0x40 != 0;
        if raw[0] & 0xa0 != 0 {
            lfn.reset();
            return Ok(None);
        }
        if last {
            lfn.reset();
            lfn.valid = sequence > 0 && sequence <= 20;
            lfn.next_sequence = sequence;
            lfn.checksum = raw[13];
        }
        if !lfn.valid
            || sequence != lfn.next_sequence
            || raw[12] != 0
            || le16(raw, 26)? != 0
            || raw[13] != lfn.checksum
        {
            lfn.reset();
            return Ok(None);
        }
        let positions = [1usize, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30];
        let base = (sequence as usize - 1) * 13;
        for (i, position) in positions.iter().enumerate() {
            lfn.units[base + i] = le16(raw, *position)?;
        }
        lfn.next_sequence -= 1;
        return Ok(None);
    }
    let candidate_lfn =
        lfn.valid && lfn.next_sequence == 0 && lfn.checksum == short_checksum(&raw[..11]);
    let name_len = if candidate_lfn {
        decode_lfn(&lfn.units, scratch)
    } else {
        None
    }
    .or_else(|| short_name_to_utf16(&raw[..11], raw[12], scratch));
    lfn.reset();
    if raw[11] & 0x08 != 0 || raw[11] & 0x02 != 0 {
        return Ok(None);
    }
    let low_cluster = le16(raw, 26)? as u32;
    let high_cluster = le16(raw, 20)? as u32;
    if kind == FatKind::Fat32 && high_cluster & 0xf000 != 0 {
        return Err(Error::DirectoryMalformed);
    }
    let first_cluster = if kind == FatKind::Fat32 {
        (high_cluster << 16) | low_cluster
    } else {
        low_cluster
    };
    if first_cluster != 0 && (first_cluster < 2 || first_cluster > cluster_count + 1) {
        return Err(Error::InvalidCluster);
    }
    Ok(Some(ParsedEntry {
        entry: Entry {
            first_cluster,
            size: le32(raw, 28)?,
            is_directory: raw[11] & 0x10 != 0,
            attributes: raw[11],
        },
        name_len,
    }))
}

fn decode_lfn(units: &[u16; MAX_LFN_UNITS], output: &mut [u16; MAX_LFN_UNITS]) -> Option<usize> {
    let mut length = 0usize;
    let mut ended = false;
    for &unit in units {
        if ended && unit != 0xffff {
            return None;
        }
        if unit == 0 || unit == 0xffff {
            ended = true;
            continue;
        }
        if unit > 0x7f {
            return None;
        }
        if length == 255 {
            return None;
        }
        output[length] = unit;
        length += 1;
    }
    if length == 0 { None } else { Some(length) }
}

fn ascii_eq_utf16(ascii: &str, utf16: &[u16]) -> bool {
    ascii.len() == utf16.len()
        && ascii
            .bytes()
            .zip(utf16)
            .all(|(a, b)| a.eq_ignore_ascii_case(&(*b as u8)))
}
fn short_name_to_utf16(
    raw: &[u8],
    nt_case: u8,
    output: &mut [u16; MAX_LFN_UNITS],
) -> Option<usize> {
    let mut length = 0usize;
    let base_end = raw[..8]
        .iter()
        .rposition(|b| *b != b' ')
        .map(|i| i + 1)
        .unwrap_or(0);
    let ext_end = raw[8..11]
        .iter()
        .rposition(|b| *b != b' ')
        .map(|i| i + 1)
        .unwrap_or(0);
    for (i, &b) in raw[..base_end].iter().enumerate() {
        let byte = if i == 0 && b == 0x05 { 0xe5 } else { b };
        if !(0x20..=0x7e).contains(&byte) {
            return None;
        }
        output[length] = if nt_case & 0x08 != 0 {
            byte.to_ascii_lowercase() as u16
        } else {
            byte as u16
        };
        length += 1;
    }
    if ext_end != 0 {
        output[length] = b'.' as u16;
        length += 1;
        for &b in &raw[8..8 + ext_end] {
            if !(0x20..=0x7e).contains(&b) {
                return None;
            }
            output[length] = if nt_case & 0x10 != 0 {
                b.to_ascii_lowercase() as u16
            } else {
                b as u16
            };
            length += 1;
        }
    }
    (length > 0).then_some(length)
}
fn is_dot_entry(name: &[u16]) -> bool {
    name == [b'.' as u16] || name == [b'.' as u16, b'.' as u16]
}
fn short_checksum(name: &[u8]) -> u8 {
    name.iter()
        .fold(0u8, |sum, byte| sum.rotate_right(1).wrapping_add(*byte))
}
fn valid_component(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && name.is_ascii()
        && !name.contains(['\\', ':'])
        && name != "."
        && name != ".."
}
fn le16(bytes: &[u8], offset: usize) -> Result<u16, Error> {
    Ok(u16::from_le_bytes(
        bytes
            .get(offset..offset + 2)
            .ok_or(Error::InvalidBootSector)?
            .try_into()
            .map_err(|_| Error::InvalidBootSector)?,
    ))
}
fn le32(bytes: &[u8], offset: usize) -> Result<u32, Error> {
    Ok(u32::from_le_bytes(
        bytes
            .get(offset..offset + 4)
            .ok_or(Error::InvalidBootSector)?
            .try_into()
            .map_err(|_| Error::InvalidBootSector)?,
    ))
}
