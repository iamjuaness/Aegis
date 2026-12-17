use super::*;

fn attr(ty: u32, header: usize, value: &[u8]) -> Vec<u8> {
    let len = (header + value.len()).div_ceil(8) * 8;
    let mut a = vec![0u8; len];
    a[0..4].copy_from_slice(&ty.to_le_bytes());
    a[4..8].copy_from_slice(&(len as u32).to_le_bytes());
    a[header..header + value.len()].copy_from_slice(value);
    a
}

fn resident(ty: u32, value: &[u8]) -> Vec<u8> {
    let mut a = attr(ty, 0x18, value);
    a[0x10..0x14].copy_from_slice(&(value.len() as u32).to_le_bytes());
    a[0x14..0x16].copy_from_slice(&0x18u16.to_le_bytes());
    a
}

fn std_info(mtime_secs: u64, attrs: u32) -> Vec<u8> {
    let mut v = vec![0u8; 0x48];
    v[8..16].copy_from_slice(&((mtime_secs + EPOCH_DIFF) * 10_000_000).to_le_bytes());
    v[0x20..0x24].copy_from_slice(&attrs.to_le_bytes());
    resident(0x10, &v)
}

fn file_name(parent: u64, name: &str, ns: u8) -> Vec<u8> {
    let units: Vec<u8> = name.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let mut v = vec![0u8; 0x42 + units.len()];
    v[0..8].copy_from_slice(&parent.to_le_bytes());
    v[0x40] = name.encode_utf16().count() as u8;
    v[0x41] = ns;
    v[0x42..].copy_from_slice(&units);
    resident(0x30, &v)
}

fn data(size: u64, alloc: u64) -> Vec<u8> {
    let mut a = attr(0x80, 0x40, &[]);
    a[8] = 1;
    a[0x28..0x30].copy_from_slice(&alloc.to_le_bytes());
    a[0x30..0x38].copy_from_slice(&size.to_le_bytes());
    a
}

fn small_data(n: usize) -> Vec<u8> {
    resident(0x80, &vec![1u8; n])
}

/// A 1024-byte record with the check values that NTFS writes at the end of each 512 bytes.
fn record(flags: u16, base: u64, attrs: &[Vec<u8>]) -> Vec<u8> {
    let mut r = vec![0u8; 1024];
    r[0..4].copy_from_slice(b"FILE");
    r[4..6].copy_from_slice(&0x30u16.to_le_bytes());
    r[6..8].copy_from_slice(&3u16.to_le_bytes());
    r[0x14..0x16].copy_from_slice(&0x38u16.to_le_bytes());
    r[0x16..0x18].copy_from_slice(&flags.to_le_bytes());
    r[0x20..0x28].copy_from_slice(&base.to_le_bytes());
    let mut off = 0x38;
    for a in attrs {
        r[off..off + a.len()].copy_from_slice(a);
        off += a.len();
    }
    r[off..off + 4].copy_from_slice(&ATTR_END.to_le_bytes());
    let usn = [0x34, 0x12];
    r[0x30..0x32].copy_from_slice(&usn);
    for i in 1..3 {
        let end = i * 512;
        let (o, v) = (0x30 + i * 2, [r[end - 2], r[end - 1]]);
        r[o..o + 2].copy_from_slice(&v);
        r[end - 2..end].copy_from_slice(&usn);
    }
    r
}

const FILE: u16 = 1;
const DIR: u16 = 3;

fn sample() -> Mft {
    let mut m = Mft::with_records(32);
    let recs = [
        (
            5,
            record(DIR, 0, &[std_info(1000, 0), file_name(5, ".", 1)]),
        ),
        (
            16,
            record(DIR, 0, &[std_info(2000, 0), file_name(5, "Users", 1)]),
        ),
        (
            17,
            record(
                FILE,
                0,
                &[std_info(3000, 0), file_name(16, "a.txt", 1), small_data(5)],
            ),
        ),
        // Two names (hard link). Its data is in the extension record 22.
        (
            18,
            record(
                FILE,
                0,
                &[
                    std_info(4000, 0),
                    file_name(16, "big.bin", 1),
                    file_name(5, "link.bin", 1),
                ],
            ),
        ),
        (22, record(FILE, 18, &[data(10_000, 12_288)])),
        // A junction: it is a link, so it has no children.
        (
            19,
            record(DIR, 0, &[std_info(5000, REPARSE), file_name(5, "j", 1)]),
        ),
        (
            20,
            record(
                FILE,
                0,
                &[
                    std_info(6000, 0),
                    file_name(16, "LONGNA~1.TXT", 2),
                    file_name(16, "LongName.txt", 1),
                    data(1, 4096),
                ],
            ),
        ),
        // Its parent (30) is not in use.
        (
            21,
            record(
                FILE,
                0,
                &[std_info(7000, 0), file_name(30, "orphan", 1), data(1, 4096)],
            ),
        ),
        (
            23,
            record(
                FILE,
                0,
                &[std_info(8000, 0), file_name(19, "inside", 1), data(1, 4096)],
            ),
        ),
    ];
    for (i, mut r) in recs {
        m.parse(&mut r, i);
    }
    m
}

fn collect(m: &Mft) -> Vec<Entry> {
    let mut v = Vec::new();
    m.entries(PathBuf::from("ROOT"), |e| v.push(e));
    v
}

#[test]
fn reads_names_sizes_and_times() {
    let v = collect(&sample());
    let name = |e: &Entry| e.path.to_string_lossy().into_owned();
    let mut names: Vec<_> = v.iter().map(name).collect();
    names.sort();
    // The short DOS name, the orphan and the content of the junction are left out.
    assert_eq!(
        names,
        [
            "LongName.txt",
            "ROOT",
            "Users",
            "a.txt",
            "big.bin",
            "j",
            "link.bin"
        ]
    );
    let get = |n: &str| v.iter().find(|e| name(e) == n).unwrap();
    assert_eq!(
        (get("a.txt").logical_size, get("a.txt").allocated_size),
        (5, 0)
    );
    assert_eq!(get("a.txt").modified, 3000);
    let big = get("big.bin");
    assert_eq!((big.logical_size, big.allocated_size), (10_000, 12_288));
    assert!(big.shared && get("link.bin").shared);
    assert!(!get("a.txt").shared);
    assert_eq!(get("j").kind, EntryKind::Link);
    assert_eq!(get("Users").kind, EntryKind::Dir);
}

#[test]
fn a_parent_always_has_a_lower_id() {
    let v = collect(&sample());
    for (i, e) in v.iter().enumerate() {
        assert_eq!(e.id as usize, i);
        if let Some(p) = e.parent {
            assert!(p < e.id);
            assert_eq!(e.depth, v[p as usize].depth + 1);
        }
    }
    let users = v.iter().find(|e| e.path.ends_with("Users")).unwrap().id;
    let a = v.iter().find(|e| e.path.ends_with("a.txt")).unwrap();
    assert_eq!(a.parent, Some(users));
}

#[test]
fn a_record_with_a_wrong_check_value_is_skipped() {
    let mut m = Mft::with_records(32);
    let mut r = record(FILE, 0, &[std_info(1, 0), file_name(5, "x", 1)]);
    r[510] ^= 0xFF;
    m.parse(&mut r, 17);
    let mut root = record(DIR, 0, &[std_info(1, 0), file_name(5, ".", 1)]);
    m.parse(&mut root, 5);
    assert_eq!(collect(&m).len(), 1);
}

#[test]
fn garbage_does_not_panic() {
    let mut m = Mft::with_records(8);
    for seed in 0..200u32 {
        let mut r: Vec<u8> = (0..1024u32)
            .map(|i| (i.wrapping_mul(seed + 7) >> 3) as u8)
            .collect();
        r[0..4].copy_from_slice(b"FILE");
        m.parse(&mut r, seed % 8);
    }
    let _ = collect(&m);
}
