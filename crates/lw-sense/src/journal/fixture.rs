//! A writer of small journal files for the tests (systemd JOURNAL_FILE_FORMAT: regular items,
//! keyed hash, one hash bucket, an online file). A rewrite with more entries keeps the offsets of
//! the earlier objects and writes in place, the objects before the header, as journald appends:
//! the live reader then sees an append.

use std::hash::Hasher;
use std::os::unix::fs::FileExt;
use std::path::Path;

const HEADER: usize = 272;
const OBJECT_HEADER: usize = 16;
const DATA_HEADER: usize = 64;
const ENTRY_HEADER: usize = 64;
const ITEM: usize = 16;
const ARRAY_HEADER: usize = 24;
const FILE_ID: [u8; 16] = *b"lw-test-file-id0";
const BOOT_ID: [u8; 16] = *b"lw-test-boot-id0";

const KEYED_HASH: u32 = 1 << 2;
const ZSTD_FILE: u32 = 1 << 3;
const ZSTD_OBJECT: u8 = 1 << 2;
const STATE_ONLINE: u8 = 1;
const DATA: u8 = 1;
const ENTRY: u8 = 3;
const HASH_TABLE: u8 = 4;
const ENTRY_ARRAY: u8 = 6;

/// One field; `zstd` stores its payload as a ZSTD-compressed data object.
#[derive(Debug, Clone)]
pub(super) struct Field {
    pub payload: Vec<u8>,
    pub zstd: bool,
}

/// `NAME=value`, not compressed.
pub(super) fn field(name: &str, value: &str) -> Field {
    Field { payload: format!("{name}={value}").into_bytes(), zstd: false }
}

/// The realtime of entry `i` (µs).
pub(super) fn realtime(i: usize) -> u64 {
    1_800_000_000_000_000 + i as u64 * 1000
}

/// Writes `entries` to `path`. `capacity` is the size of the one entry array: keep it the same in a
/// rewrite of the same file.
pub(super) fn write(path: &Path, entries: &[Vec<Field>], capacity: usize) {
    assert!(entries.len() <= capacity, "entry array capacity");
    let array_at = align(HEADER + OBJECT_HEADER + ITEM);
    let mut b = vec![0u8; align(array_at + ARRAY_HEADER + capacity * 8)];
    let (mut data_offsets, mut entry_offsets) = (Vec::new(), Vec::new());
    for (i, fields) in entries.iter().enumerate() {
        let items: Vec<(u64, u64)> = fields.iter().map(|f| (push_data(&mut b, f), hash(&f.payload))).collect();
        data_offsets.extend(items.iter().map(|(o, _)| *o));
        let at = b.len();
        b.resize(align(at + ENTRY_HEADER + items.len() * ITEM), 0);
        object(&mut b, at, ENTRY, 0, ENTRY_HEADER + items.len() * ITEM);
        put(&mut b, at + 16, i as u64 + 1);
        put(&mut b, at + 24, realtime(i));
        put(&mut b, at + 32, realtime(i) / 2);
        b[at + 40..at + 56].copy_from_slice(&BOOT_ID);
        for (n, (offset, h)) in items.iter().enumerate() {
            put(&mut b, at + ENTRY_HEADER + n * ITEM, *offset);
            put(&mut b, at + ENTRY_HEADER + n * ITEM + 8, *h);
        }
        for (offset, _) in &items {
            put(&mut b, *offset as usize + 40, at as u64);
            put(&mut b, *offset as usize + 56, 1);
        }
        entry_offsets.push(at as u64);
    }
    // One hash bucket: every data object in one chain.
    for pair in data_offsets.windows(2) {
        put(&mut b, pair[0] as usize + 24, pair[1]);
    }
    object(&mut b, HEADER, HASH_TABLE, 0, OBJECT_HEADER + ITEM);
    put(&mut b, HEADER + OBJECT_HEADER, data_offsets.first().copied().unwrap_or(0));
    put(&mut b, HEADER + OBJECT_HEADER + 8, data_offsets.last().copied().unwrap_or(0));
    object(&mut b, array_at, ENTRY_ARRAY, 0, ARRAY_HEADER + capacity * 8);
    for (n, offset) in entry_offsets.iter().enumerate() {
        put(&mut b, array_at + ARRAY_HEADER + n * 8, *offset);
    }
    header(&mut b, entries.len(), entry_offsets.last().copied(), array_at);
    let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(path).unwrap();
    file.write_all_at(&b[HEADER..], HEADER as u64).unwrap();
    file.write_all_at(&b[..HEADER], 0).unwrap();
}

fn header(b: &mut [u8], n: usize, tail: Option<u64>, array_at: usize) {
    b[0..8].copy_from_slice(b"LPKSHHRH");
    b[12..16].copy_from_slice(&(KEYED_HASH | ZSTD_FILE).to_le_bytes());
    b[16] = STATE_ONLINE;
    b[24..40].copy_from_slice(&FILE_ID);
    b[40..56].copy_from_slice(b"lw-test-machine0");
    b[56..72].copy_from_slice(&BOOT_ID);
    b[72..88].copy_from_slice(b"lw-test-seqnum-0");
    let len = b.len() as u64;
    let last = n.checked_sub(1);
    for (at, v) in [
        (88, HEADER as u64),
        (96, len - HEADER as u64),
        (104, (HEADER + OBJECT_HEADER) as u64),
        (112, ITEM as u64),
        (136, tail.unwrap_or(array_at as u64)),
        (152, n as u64),
        (160, last.map_or(0, |l| l as u64 + 1)),
        (168, if n > 0 { 1 } else { 0 }),
        (176, array_at as u64),
        (184, if n > 0 { realtime(0) } else { 0 }),
        (192, last.map_or(0, realtime)),
        (200, last.map_or(0, |l| realtime(l) / 2)),
        (264, tail.unwrap_or(0)),
    ] {
        put(b, at, v);
    }
}

fn push_data(b: &mut Vec<u8>, f: &Field) -> u64 {
    let stored = if f.zstd {
        ruzstd::encoding::compress_to_vec(f.payload.as_slice(), ruzstd::encoding::CompressionLevel::Fastest)
    } else {
        f.payload.clone()
    };
    let at = b.len();
    b.resize(align(at + DATA_HEADER + stored.len()), 0);
    object(b, at, DATA, if f.zstd { ZSTD_OBJECT } else { 0 }, DATA_HEADER + stored.len());
    put(b, at + 16, hash(&f.payload));
    b[at + DATA_HEADER..at + DATA_HEADER + stored.len()].copy_from_slice(&stored);
    at as u64
}

/// The keyed hash of systemd (SipHash-2-4 with the file id as key), of the uncompressed payload.
fn hash(payload: &[u8]) -> u64 {
    let mut h = siphasher::sip::SipHasher24::new_with_key(&FILE_ID);
    h.write(payload);
    h.finish()
}

fn object(b: &mut [u8], at: usize, kind: u8, flags: u8, size: usize) {
    b[at] = kind;
    b[at + 1] = flags;
    put(b, at + 8, size as u64);
}

fn put(b: &mut [u8], at: usize, v: u64) {
    b[at..at + 8].copy_from_slice(&v.to_le_bytes());
}

fn align(n: usize) -> usize {
    (n + 7) & !7
}
