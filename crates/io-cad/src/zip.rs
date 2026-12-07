//! A small ZIP reader and writer, the one `sheetset-archive.js` gives the pack (`etransmit.js`).
//!
//! The writer is the reference's: local headers, a central directory and an end-of-central-directory record; UTF-8 names
//! (general-purpose flag 0x0800), CRC-32, stored or raw-deflated, whichever is smaller. The deflated bytes differ from
//! the browser's `CompressionStream('deflate-raw')` while the contents, the CRC and the sizes are the same.
//!
//! The reader is the port's own, because a zip opened by the pack can come from anywhere: every offset and size is
//! checked against the file, the entry count, one entry's size, the total uncompressed size and an entry's compression
//! ratio are capped, and a name is refused before anything is written if it is absolute, holds a drive letter, a
//! backslash, a `..` or `.` component, a control character, or is empty. Nothing here ever treats a name as a path.

/// The most entries one archive may hold.
pub const MAX_ENTRIES: usize = 10_000;
/// The most bytes one entry may unpack to (200 MB, as `zipfile.js` in CivilCraft's port).
pub const MAX_ENTRY: u64 = 200 * 1024 * 1024;
/// The most bytes every entry of one archive may unpack to together.
pub const MAX_TOTAL: u64 = 512 * 1024 * 1024;
/// The most a deflated entry may expand (a zip bomb stops here too).
pub const MAX_RATIO: u64 = 1000;

/// A zip that cannot be read: the English message says why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZipError(pub String);

/// An entry's name and bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub data: Vec<u8>,
}

/// A local time for the entries' DOS stamps.
#[derive(Clone, Copy, Debug)]
pub struct DosDate {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl DosDate {
    /// 1980-01-01 00:00, the earliest a DOS date can say.
    pub const EPOCH: DosDate = DosDate { year: 1980, month: 1, day: 1, hour: 0, minute: 0, second: 0 };
}

fn table() -> &'static [u32; 256] {
    static T: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let mut t = [0u32; 256];
        for (n, slot) in t.iter_mut().enumerate() {
            let mut c = u32::try_from(n).unwrap_or(0);
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            }
            *slot = c;
        }
        t
    })
}

/// `crc32(bytes)`.
pub fn crc32(b: &[u8]) -> u32 {
    let t = table();
    let mut crc = !0u32;
    for &x in b {
        let i = usize::from(u8::try_from(crc & 0xff).unwrap_or(0) ^ x);
        crc = t.get(i).copied().unwrap_or(0) ^ (crc >> 8);
    }
    !crc
}

fn u16le(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b.get(at).copied().unwrap_or(0), b.get(at.saturating_add(1)).copied().unwrap_or(0)])
}
fn u32le(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([
        b.get(at).copied().unwrap_or(0),
        b.get(at.saturating_add(1)).copied().unwrap_or(0),
        b.get(at.saturating_add(2)).copied().unwrap_or(0),
        b.get(at.saturating_add(3)).copied().unwrap_or(0),
    ])
}
fn put16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn put32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}

/// Is this the name of a file inside an archive (not a path)?
///
/// A trailing `/` is kept for a directory entry, which carries no data; every other component must be a plain name.
pub fn check_name(name: &str) -> Result<(), ZipError> {
    if name.is_empty() {
        return Err(ZipError("the archive holds an entry with no name".into()));
    }
    if name.len() > 4096 {
        return Err(ZipError(format!("the archive's entry name is too long: {name:.60}")));
    }
    if name.contains('\\') {
        return Err(ZipError(format!("the entry {name:?} uses a backslash, which a pack never writes")));
    }
    if name.chars().any(|c| (c as u32) < 0x20 || c == '\u{7f}') {
        return Err(ZipError("an entry name holds a control character".into()));
    }
    let Some(first) = name.chars().next() else {
        return Err(ZipError("the archive holds an entry with no name".into()));
    };
    if first == '/' {
        return Err(ZipError(format!("the entry {name:?} is an absolute path")));
    }
    let bytes = name.as_bytes();
    if bytes.len() >= 2 && bytes.get(1) == Some(&b':') && bytes.first().is_some_and(u8::is_ascii_alphabetic) {
        return Err(ZipError(format!("the entry {name:?} names a drive")));
    }
    for part in name.split('/') {
        if part.is_empty() {
            continue; // a trailing slash, or a doubled one: nothing to climb
        }
        if part == "." || part == ".." {
            return Err(ZipError(format!("the entry {name:?} climbs out of the folder it is unpacked into")));
        }
    }
    Ok(())
}

/// `zip([{name, data}])`: the archive's bytes. Refuses too many entries or too much data.
pub fn zip(entries: &[(String, Vec<u8>)], date: DosDate) -> Result<Vec<u8>, ZipError> {
    if entries.len() > MAX_ENTRIES {
        return Err(ZipError(format!("the pack would hold more than {MAX_ENTRIES} files")));
    }
    let mut total: u64 = 0;
    for (name, data) in entries {
        check_name(name)?;
        let n = u64::try_from(data.len()).unwrap_or(u64::MAX);
        if n > MAX_ENTRY {
            return Err(ZipError(format!("{name} is too large to pack")));
        }
        total = total.saturating_add(n);
        if total > MAX_TOTAL {
            return Err(ZipError("what would be packed is larger than a pack may be".into()));
        }
    }
    let dos_time = ((date.hour << 11) | (date.minute << 5) | (date.second >> 1)) & 0xffff;
    let dos_date = ((date.year.saturating_sub(1980).cast_unsigned().wrapping_shl(9)) | (date.month << 5) | date.day) & 0xffff;
    let (dos_time, dos_date) = (u16::try_from(dos_time).unwrap_or(0), u16::try_from(dos_date).unwrap_or(0));
    let mut locals: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    let mut off: u32 = 0;
    for (name, data) in entries {
        let nb = name.as_bytes();
        let nl = u16::try_from(nb.len()).unwrap_or(u16::MAX);
        let crc = crc32(data);
        let body: Vec<u8>;
        let mut method = 0u16;
        let packed = if data.len() > 64 { crate::plot::deflate_raw(data) } else { Vec::new() };
        if !packed.is_empty() && packed.len() < data.len() {
            body = packed;
            method = 8;
        } else {
            body = data.clone();
        }
        let blen = u32::try_from(body.len()).unwrap_or(u32::MAX);
        let dlen = u32::try_from(data.len()).unwrap_or(u32::MAX);
        put32(&mut locals, 0x0403_4b50);
        put16(&mut locals, 20);
        put16(&mut locals, 0x0800);
        put16(&mut locals, method);
        put16(&mut locals, dos_time);
        put16(&mut locals, dos_date);
        put32(&mut locals, crc);
        put32(&mut locals, blen);
        put32(&mut locals, dlen);
        put16(&mut locals, nl);
        put16(&mut locals, 0);
        locals.extend_from_slice(nb);
        locals.extend_from_slice(&body);
        put32(&mut central, 0x0201_4b50);
        put16(&mut central, 20);
        put16(&mut central, 20);
        put16(&mut central, 0x0800);
        put16(&mut central, method);
        put16(&mut central, dos_time);
        put16(&mut central, dos_date);
        put32(&mut central, crc);
        put32(&mut central, blen);
        put32(&mut central, dlen);
        put16(&mut central, nl);
        put16(&mut central, 0);
        put16(&mut central, 0);
        put16(&mut central, 0);
        put16(&mut central, 0);
        put32(&mut central, 0);
        put32(&mut central, off);
        central.extend_from_slice(nb);
        off = off.wrapping_add(30).wrapping_add(u32::from(nl)).wrapping_add(blen);
    }
    let mut end = Vec::with_capacity(22);
    put32(&mut end, 0x0605_4b50);
    put16(&mut end, 0);
    put16(&mut end, 0);
    let n = u16::try_from(entries.len()).unwrap_or(u16::MAX);
    put16(&mut end, n);
    put16(&mut end, n);
    put32(&mut end, u32::try_from(central.len()).unwrap_or(u32::MAX));
    put32(&mut end, off);
    put16(&mut end, 0);
    let mut out = locals;
    out.extend_from_slice(&central);
    out.extend_from_slice(&end);
    Ok(out)
}

/// One central-directory entry while reading.
struct Central {
    name: String,
    flags: u16,
    method: u16,
    crc: u32,
    csize: u32,
    size: u32,
    offset: u32,
}

fn decode_name(raw: &[u8], flags: u16) -> String {
    if flags & 0x0800 != 0 {
        String::from_utf8_lossy(raw).into_owned()
    } else {
        // CP437's first 128 characters are ASCII; above that the bytes are shown as the characters they name, the
        // reader never has to agree with a writer about a code page for the pack's own ASCII names.
        raw.iter().map(|&b| char::from(b)).collect()
    }
}

/// `unzip(bytes)`: every entry, checked. Refuses a bomb, a name that is a path, encryption and other methods.
pub fn unzip(b: &[u8]) -> Result<Vec<Entry>, ZipError> {
    if b.len() < 22 {
        return Err(ZipError("the file is too short to be a zip".into()));
    }
    let top = b.len().saturating_sub(22);
    let low = b.len().saturating_sub(22).saturating_sub(65535);
    let mut eocd: Option<usize> = None;
    let mut i = top;
    loop {
        if u32le(b, i) == 0x0605_4b50 {
            eocd = Some(i);
            break;
        }
        if i == low {
            break;
        }
        i = i.saturating_sub(1);
    }
    let Some(eocd) = eocd else { return Err(ZipError("the file has no zip directory at its end".into())) };
    let count = usize::from(u16le(b, eocd.saturating_add(10)));
    let cd_size = u32le(b, eocd.saturating_add(12));
    let cd_off = u32le(b, eocd.saturating_add(16));
    if count == 0xffff || cd_off == 0xffff_ffff {
        return Err(ZipError("a ZIP64 archive is not read here".into()));
    }
    if count > MAX_ENTRIES {
        return Err(ZipError(format!("the archive holds more than {MAX_ENTRIES} entries")));
    }
    let (cd_off, cd_size) = (cd_off as usize, cd_size as usize);
    if cd_off.saturating_add(cd_size) > eocd || cd_off > b.len() {
        return Err(ZipError("the archive's directory lies outside the file".into()));
    }
    let mut list: Vec<Central> = Vec::with_capacity(count);
    let mut p = cd_off;
    for _ in 0..count {
        if p.saturating_add(46) > eocd || u32le(b, p) != 0x0201_4b50 {
            return Err(ZipError("the archive's directory is damaged".into()));
        }
        let flags = u16le(b, p.saturating_add(8));
        let method = u16le(b, p.saturating_add(10));
        let crc = u32le(b, p.saturating_add(16));
        let csize = u32le(b, p.saturating_add(20));
        let size = u32le(b, p.saturating_add(24));
        let nl = usize::from(u16le(b, p.saturating_add(28)));
        let xl = usize::from(u16le(b, p.saturating_add(30)));
        let cl = usize::from(u16le(b, p.saturating_add(32)));
        let offset = u32le(b, p.saturating_add(42));
        let next = p.saturating_add(46).saturating_add(nl).saturating_add(xl).saturating_add(cl);
        if next > eocd {
            return Err(ZipError("the archive's directory is damaged".into()));
        }
        let raw = b.get(p.saturating_add(46)..p.saturating_add(46).saturating_add(nl)).unwrap_or(&[]);
        let name = decode_name(raw, flags);
        check_name(&name)?;
        list.push(Central { name, flags, method, crc, csize, size, offset });
        p = next;
    }
    let mut total: u64 = 0;
    let mut out: Vec<Entry> = Vec::with_capacity(list.len());
    for e in list {
        if e.flags & 1 != 0 {
            return Err(ZipError(format!("the entry {} is encrypted", e.name)));
        }
        if u64::from(e.size) > MAX_ENTRY {
            return Err(ZipError(format!("the entry {} is larger than one file may unpack to", e.name)));
        }
        total = total.saturating_add(u64::from(e.size));
        if total > MAX_TOTAL {
            return Err(ZipError("the archive unpacks to more than a pack may hold".into()));
        }
        if e.method == 8 && e.csize == 0 && e.size > 0 {
            return Err(ZipError(format!("the entry {} says nothing about how it was compressed", e.name)));
        }
        if e.method == 8 && u64::from(e.size) > u64::from(e.csize).saturating_mul(MAX_RATIO) {
            return Err(ZipError(format!("the entry {} expands more than {MAX_RATIO} times (a zip bomb?)", e.name)));
        }
        let off = e.offset as usize;
        if off.saturating_add(30) > b.len() || u32le(b, off) != 0x0403_4b50 {
            return Err(ZipError(format!("the entry {} does not begin where its directory says", e.name)));
        }
        let start = off
            .saturating_add(30)
            .saturating_add(usize::from(u16le(b, off.saturating_add(26))))
            .saturating_add(usize::from(u16le(b, off.saturating_add(28))));
        let csize = e.csize as usize;
        if start.saturating_add(csize) > b.len() {
            return Err(ZipError(format!("the entry {} is cut short", e.name)));
        }
        let data = b.get(start..start.saturating_add(csize)).unwrap_or(&[]);
        let bytes = match e.method {
            0 => {
                if e.csize != e.size {
                    return Err(ZipError(format!("the entry {} has the wrong length", e.name)));
                }
                data.to_vec()
            }
            8 => {
                let size = e.size as usize;
                let inflated = miniz_oxide::inflate::decompress_to_vec_with_limit(data, size.saturating_add(1))
                    .map_err(|_| ZipError(format!("the entry {} could not be unpacked", e.name)))?;
                if inflated.len() > size {
                    return Err(ZipError("an entry unpacks to more than it says (a zip bomb?)".into()));
                }
                if inflated.len() != size {
                    return Err(ZipError(format!("the entry {} unpacks to the wrong length", e.name)));
                }
                inflated
            }
            m => return Err(ZipError(format!("the entry {} uses compression method {m}, which is not read here", e.name))),
        };
        if crc32(&bytes) != e.crc {
            return Err(ZipError(format!("the entry {} fails its checksum", e.name)));
        }
        out.push(Entry { name: e.name, data: bytes });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_round_trip_keeps_names_and_bytes() {
        let files = vec![
            ("Plan.dxf".to_string(), b"0\nEOF\n".to_vec()),
            ("XRefs/Site.dxf".to_string(), vec![b'a'; 1000]),
            ("Images/photo.png".to_string(), vec![0u8, 1, 2, 3, 4]),
        ];
        let z = zip(&files, DosDate::EPOCH).expect("zip");
        let back = unzip(&z).expect("unzip");
        assert_eq!(back, files.into_iter().map(|(name, data)| Entry { name, data }).collect::<Vec<_>>());
    }

    #[test]
    fn names_that_are_paths_are_refused() {
        for bad in ["../a", "a/../../b", "/etc/passwd", "C:/x.dwg", "C:\\x.dwg", "a\\b.dwg", "a/\u{0}b", ""] {
            assert!(check_name(bad).is_err(), "{bad:?} was accepted");
        }
        for good in ["a.dwg", "XRefs/Site.dxf", "a b/c (2).png", "dir/"] {
            assert!(check_name(good).is_ok(), "{good:?} was refused");
        }
    }

    #[test]
    fn an_absolute_name_in_the_stream_is_refused_before_anything_is_written() {
        let name = "/tmp/escaped.dwg".to_string();
        assert!(zip(&[(name, vec![1, 2, 3])], DosDate::EPOCH).is_err());
    }

    #[test]
    fn a_size_bomb_is_refused() {
        // A stored entry claiming 300 MB: over MAX_ENTRY, refused from its directory alone.
        let mut z = zip(&[("a".to_string(), vec![0u8; 32])], DosDate::EPOCH).expect("zip");
        // the local and central size fields both sit at their record's +18 / +24
        let ats = [30usize, z.len().saturating_sub(22).saturating_sub(46).saturating_add(0)];
        for at in ats {
            if let Some(slot) = z.get_mut(at..at.saturating_add(4)) {
                slot.copy_from_slice(&(300u32 * 1024 * 1024).to_le_bytes());
            }
        }
        assert!(unzip(&z).is_err());
    }

    #[test]
    fn a_ratio_bomb_is_refused() {
        // 10 MB of zeroes deflates tiny; claim it unpacks to 200 MB (over MAX_RATIO for its compressed size).
        let big = vec![0u8; 10 * 1024 * 1024];
        let mut z = zip(&[("a".to_string(), big)], DosDate::EPOCH).expect("zip");
        let eocd = z.len().saturating_sub(22);
        let cd = u32le(&z, eocd.saturating_add(16)) as usize;
        let slot = cd.saturating_add(24);
        if let Some(s) = z.get_mut(slot..slot.saturating_add(4)) {
            s.copy_from_slice(&(100u32 * 1024 * 1024).to_le_bytes());
        }
        assert!(unzip(&z).is_err());
    }
}
