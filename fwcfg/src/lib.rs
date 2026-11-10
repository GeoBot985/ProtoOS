#![no_std]

pub const DIRECTORY_SELECTOR: u16 = 0x0019;
pub const MAX_ENTRIES: usize = 64;
pub const MAX_PAYLOAD: usize = 64 * 1024;
pub const ENTRY_BYTES: usize = 64;
pub const TARGET: &[u8] = b"opt/org.protoos/application";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    Truncated,
    TooMany,
    Arithmetic,
    InvalidName,
    Missing,
    Duplicate,
    Selector,
    Size,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Target {
    pub selector: u16,
    pub size: usize,
}

pub fn valid_signature(bytes: &[u8]) -> bool {
    bytes == b"QEMU"
}

pub fn checked_directory_length(count: usize) -> Result<usize, Error> {
    count
        .checked_mul(ENTRY_BYTES)
        .and_then(|n| n.checked_add(4))
        .ok_or(Error::Arithmetic)
}

/// Parses a QEMU fw_cfg file-directory item without allocating or trusting its count.
pub fn find_target(directory: &[u8]) -> Result<Target, Error> {
    if directory.len() < 4 {
        return Err(Error::Truncated);
    }
    let count =
        u32::from_be_bytes(directory[..4].try_into().map_err(|_| Error::Truncated)?) as usize;
    if count > MAX_ENTRIES {
        return Err(Error::TooMany);
    }
    let needed = checked_directory_length(count)?;
    if needed != directory.len() {
        return Err(Error::Truncated);
    }
    let mut found = None;
    for i in 0..count {
        let base = 4 + i * ENTRY_BYTES;
        let size = u32::from_be_bytes(
            directory[base..base + 4]
                .try_into()
                .map_err(|_| Error::Truncated)?,
        ) as usize;
        let selector = u16::from_be_bytes(
            directory[base + 4..base + 6]
                .try_into()
                .map_err(|_| Error::Truncated)?,
        );
        let name = &directory[base + 8..base + 64];
        let nul = name
            .iter()
            .position(|b| *b == 0)
            .ok_or(Error::InvalidName)?;
        if !name[..nul].is_ascii() {
            return Err(Error::InvalidName);
        }
        if name[..nul] == *TARGET {
            if found.is_some() {
                return Err(Error::Duplicate);
            }
            if selector < 0x20 {
                return Err(Error::Selector);
            }
            if size == 0 || size > MAX_PAYLOAD {
                return Err(Error::Size);
            }
            found = Some(Target { selector, size });
        }
    }
    found.ok_or(Error::Missing)
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::vec;
    fn entry(name: &[u8], size: u32, selector: u16) -> std::vec::Vec<u8> {
        let mut v = vec![0u8; ENTRY_BYTES];
        v[..4].copy_from_slice(&size.to_be_bytes());
        v[4..6].copy_from_slice(&selector.to_be_bytes());
        v[8..8 + name.len()].copy_from_slice(name);
        v
    }
    fn dir(entries: &[std::vec::Vec<u8>]) -> std::vec::Vec<u8> {
        let mut v = (entries.len() as u32).to_be_bytes().to_vec();
        for e in entries {
            v.extend_from_slice(e);
        }
        v
    }
    #[test]
    fn finds_unique_target() {
        let d = dir(&[entry(TARGET, 64, 0x20)]);
        assert_eq!(
            find_target(&d),
            Ok(Target {
                selector: 0x20,
                size: 64
            })
        );
    }
    #[test]
    fn rejects_missing() {
        assert_eq!(find_target(&dir(&[])), Err(Error::Missing));
    }
    #[test]
    fn rejects_duplicate() {
        assert_eq!(
            find_target(&dir(&[entry(TARGET, 1, 0x20), entry(TARGET, 1, 0x21)])),
            Err(Error::Duplicate)
        );
    }
    #[test]
    fn rejects_reserved_selector() {
        assert_eq!(
            find_target(&dir(&[entry(TARGET, 1, 0x19)])),
            Err(Error::Selector)
        );
    }
    #[test]
    fn rejects_oversize() {
        assert_eq!(
            find_target(&dir(&[entry(TARGET, MAX_PAYLOAD as u32 + 1, 0x20)])),
            Err(Error::Size)
        );
    }
    #[test]
    fn rejects_unterminated_name() {
        let mut e = entry(TARGET, 1, 0x20);
        e[8..64].fill(b'x');
        assert_eq!(find_target(&dir(&[e])), Err(Error::InvalidName));
    }
    #[test]
    fn rejects_count_over_limit() {
        assert_eq!(find_target(&u32::MAX.to_be_bytes()), Err(Error::TooMany));
    }
    #[test]
    fn rejects_bad_signature() {
        assert!(!valid_signature(b"NOPE"));
        assert!(valid_signature(b"QEMU"));
    }
    #[test]
    fn checked_size_detects_overflow() {
        assert_eq!(checked_directory_length(usize::MAX), Err(Error::Arithmetic));
    }
    #[test]
    fn rejects_zero_payload() {
        assert_eq!(
            find_target(&dir(&[entry(TARGET, 0, 0x20)])),
            Err(Error::Size)
        );
    }
    #[test]
    fn accepts_maximum_payload() {
        assert_eq!(
            find_target(&dir(&[entry(TARGET, MAX_PAYLOAD as u32, 0x20)])),
            Ok(Target {
                selector: 0x20,
                size: MAX_PAYLOAD
            })
        );
    }
    #[test]
    fn rejects_non_ascii_entry_name() {
        let mut e = entry(b"other", 1, 0x20);
        e[8] = 0xff;
        assert_eq!(find_target(&dir(&[e])), Err(Error::InvalidName));
    }
    #[test]
    fn rejects_short_entry_array() {
        assert_eq!(find_target(&[0, 0, 0, 1]), Err(Error::Truncated));
    }
}
