//! Bounded reader for the primary ISO9660 tree. No Rock Ridge or Joliet is needed
//! for the ASCII installer paths in the supported Ubuntu and ZimaOS images.
extern crate alloc;
use alloc::vec::Vec;

const BLOCK: u64 = 2048;

#[derive(Clone, Copy)]
pub struct Extent {
    pub offset: u64,
    pub len: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Read,
    Invalid,
    Unsupported,
    Memory,
}

fn both_u16(bytes: &[u8]) -> Result<u16, Error> {
    let n = u16::from_le_bytes([bytes[0], bytes[1]]);
    (n == u16::from_be_bytes([bytes[2], bytes[3]]))
        .then_some(n)
        .ok_or(Error::Invalid)
}

fn both_u32(bytes: &[u8]) -> Result<u32, Error> {
    let n = u32::from_le_bytes(bytes[..4].try_into().unwrap());
    (n == u32::from_be_bytes(bytes[4..8].try_into().unwrap()))
        .then_some(n)
        .ok_or(Error::Invalid)
}

fn extent(record: &[u8], image_len: u64) -> Result<Extent, Error> {
    if record.len() < 34 || usize::from(record[32]) + 33 > record.len() {
        return Err(Error::Invalid);
    }
    if record[1] != 0 || record[25] & 0x80 != 0 || record[26] != 0 || record[27] != 0 {
        return Err(Error::Unsupported); // extended attributes, multi-extent or interleaving
    }
    let offset = u64::from(both_u32(&record[2..10])?) * BLOCK;
    let len = both_u32(&record[10..18])? as usize;
    if offset + len as u64 > image_len {
        return Err(Error::Invalid);
    }
    Ok(Extent { offset, len })
}

pub fn read_extent(
    read: &mut impl FnMut(u64, &mut [u8]) -> Result<(), Error>,
    ext: Extent,
    limit: usize,
) -> Result<Vec<u8>, Error> {
    if ext.len == 0 || ext.len > limit {
        return Err(Error::Unsupported);
    }
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(ext.len)
        .map_err(|_| Error::Memory)?;
    bytes.resize(ext.len, 0);
    read(ext.offset, &mut bytes)?;
    Ok(bytes)
}

fn find(dir: &[u8], name: &[u8], directory: bool, image_len: u64) -> Result<Extent, Error> {
    let mut i = 0;
    let block = BLOCK as usize;
    while i < dir.len() {
        let len = dir[i] as usize;
        if len == 0 {
            i = (i / block + 1) * block; // unused remainder of this sector
            continue;
        }
        if len < 34 || i + len > dir.len() || i % block + len > block {
            return Err(Error::Invalid);
        }
        let rec = &dir[i..i + len];
        let raw = rec.get(33..33 + rec[32] as usize).ok_or(Error::Invalid)?;
        let id = raw.split(|b| *b == b';').next().unwrap_or(raw);
        let id = id.strip_suffix(b".").unwrap_or(id);
        if id.eq_ignore_ascii_case(name) && (rec[25] & 2 != 0) == directory {
            return extent(rec, image_len);
        }
        i += len;
    }
    Err(Error::Unsupported)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    Casper,
    Zima,
}

pub fn live_files(
    image_len: u64,
    read: &mut impl FnMut(u64, &mut [u8]) -> Result<(), Error>,
) -> Result<(Profile, Extent, Extent), Error> {
    let mut descriptor = [0; BLOCK as usize];
    for lba in 16..48 {
        if (lba + 1) * BLOCK > image_len {
            return Err(Error::Invalid);
        }
        read(lba * BLOCK, &mut descriptor)?;
        if &descriptor[1..6] != b"CD001" || descriptor[6] != 1 {
            return Err(Error::Invalid);
        }
        match descriptor[0] {
            1 => {
                if u64::from(both_u16(&descriptor[128..132])?) != BLOCK {
                    return Err(Error::Unsupported);
                }
                let len = descriptor[156] as usize;
                if len < 34 || descriptor[181] & 2 == 0 {
                    return Err(Error::Invalid);
                }
                let root = extent(&descriptor[156..156 + len], image_len)?;
                let root = read_extent(read, root, 1024 * 1024)?;
                let label = &descriptor[40..72];
                let profile =
                    if &label[..9] == b"ZIMAOSISO" && label[9..].iter().all(|b| *b == b' ') {
                        Profile::Zima
                    } else {
                        Profile::Casper
                    };
                let folder: &[u8] = match profile {
                    Profile::Casper => b"casper",
                    Profile::Zima => b"install.amd",
                };
                let dir = find(&root, folder, true, image_len)?;
                let dir = read_extent(read, dir, 1024 * 1024)?;
                return Ok((
                    profile,
                    find(&dir, b"vmlinuz", false, image_len)?,
                    find(&dir, b"initrd", false, image_len)?,
                ));
            }
            255 => break,
            _ => {}
        }
    }
    Err(Error::Unsupported)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn record(block: u32, bytes: u32, flags: u8, name: &[u8]) -> Vec<u8> {
        let len = (33 + name.len() + 1) & !1;
        let mut r = vec![0; len];
        r[0] = len as u8;
        r[2..6].copy_from_slice(&block.to_le_bytes());
        r[6..10].copy_from_slice(&block.to_be_bytes());
        r[10..14].copy_from_slice(&bytes.to_le_bytes());
        r[14..18].copy_from_slice(&bytes.to_be_bytes());
        r[25] = flags;
        r[32] = name.len() as u8;
        r[33..33 + name.len()].copy_from_slice(name);
        r
    }

    fn fixture() -> Vec<u8> {
        let mut v = vec![0; 28 * 2048];
        let pvd = &mut v[16 * 2048..17 * 2048];
        pvd[..7].copy_from_slice(b"\x01CD001\x01");
        pvd[128..132].copy_from_slice(&[0, 8, 8, 0]);
        let root = record(20, 2048, 2, &[0]);
        pvd[156..156 + root.len()].copy_from_slice(&root);
        let casper = record(22, 4096, 2, b"CASPER");
        v[20 * 2048..20 * 2048 + casper.len()].copy_from_slice(&casper);
        let kernel = record(24, 70, 0, b"VMLINUZ.;1");
        let initrd = record(25, 75, 0, b"INITRD;1");
        v[22 * 2048..22 * 2048 + kernel.len()].copy_from_slice(&kernel);
        v[23 * 2048..23 * 2048 + initrd.len()].copy_from_slice(&initrd);
        v
    }

    fn parse(image: &[u8]) -> Result<(Extent, Extent), Error> {
        live_files(image.len() as u64, &mut |offset, into| {
            let offset = offset as usize;
            into.copy_from_slice(image.get(offset..offset + into.len()).ok_or(Error::Read)?);
            Ok(())
        })
        .map(|(_, k, i)| (k, i))
    }

    #[test]
    fn reads_second_sector_and_versioned_names() {
        let (kernel, initrd) = parse(&fixture()).ok().unwrap();
        assert_eq!((kernel.offset, kernel.len), (24 * BLOCK, 70));
        assert_eq!((initrd.offset, initrd.len), (25 * BLOCK, 75));
    }

    #[test]
    fn rejects_invalid_or_truncated_extents() {
        let mut v = fixture();
        v[22 * 2048 + 7] = 99;
        assert!(matches!(parse(&v), Err(Error::Invalid)));
        assert!(matches!(
            parse(&fixture()[..25 * 2048]),
            Err(Error::Invalid)
        ));
    }

    #[test]
    fn rejects_unsupported_and_oversized_members() {
        let mut v = fixture();
        v[22 * 2048 + 25] = 0x80;
        assert!(matches!(parse(&v), Err(Error::Unsupported)));
        let ext = Extent {
            offset: 0,
            len: 1025,
        };
        assert!(matches!(
            read_extent(&mut |_, _| panic!("should not read"), ext, 1024),
            Err(Error::Unsupported)
        ));
    }

    #[test]
    fn selects_zima_by_volume_label_and_expected_directory() {
        let mut v = fixture();
        let label = &mut v[16 * 2048 + 40..16 * 2048 + 72];
        label.fill(b' ');
        label[..9].copy_from_slice(b"ZIMAOSISO");
        assert!(matches!(parse(&v), Err(Error::Unsupported)));
        let install = record(22, 4096, 2, b"INSTALL.AMD");
        v[20 * 2048..21 * 2048].fill(0);
        v[20 * 2048..20 * 2048 + install.len()].copy_from_slice(&install);
        let (profile, kernel, initrd) = live_files(v.len() as u64, &mut |offset, into| {
            let offset = offset as usize;
            into.copy_from_slice(v.get(offset..offset + into.len()).ok_or(Error::Read)?);
            Ok(())
        })
        .unwrap();
        assert_eq!(profile, Profile::Zima);
        assert_eq!(kernel.offset, 24 * BLOCK);
        assert_eq!(initrd.offset, 25 * BLOCK);
    }
}
