//! The change journal of an NTFS volume. NTFS writes each change of a file in it. With a mark
//! from before a scan, Aegis finds the folders that changed after that scan.
//! It does not need administrator rights.
use std::{
    io,
    path::{Path, PathBuf},
};

/// A position in the journal of the volume that holds a scanned folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    letter: char,
    /// Windows gives a new id when it makes the journal again.
    id: u64,
    next: i64,
}

/// A folder to read again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changed {
    pub path: PathBuf,
    /// The folder is new or has a new name: read everything below it. If not, only its own
    /// list of entries changed.
    pub whole: bool,
}

#[cfg(any(windows, test))]
const DIRECTORY: u32 = 0x10;
/// Create, rename (new name), change of a link.
#[cfg(any(windows, test))]
const NEW: u32 = 0x100 | 0x2000 | 0x10_0000;

/// Reads the records of one block of the journal: (record number, whole). False when a record
/// has a format that Aegis does not know.
#[cfg(any(windows, test))]
fn records(mut b: &[u8], out: &mut std::collections::HashMap<u64, bool>) -> bool {
    let u32_at = |b: &[u8], o: usize| Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?));
    let u64_at = |b: &[u8], o: usize| Some(u64::from_le_bytes(b.get(o..o + 8)?.try_into().ok()?));
    while !b.is_empty() {
        let (Some(len), Some(file), Some(parent), Some(reason), Some(attrs)) = (
            u32_at(b, 0),
            u64_at(b, 8),
            u64_at(b, 16),
            u32_at(b, 40),
            u32_at(b, 52),
        ) else {
            return false;
        };
        // Major version 2: the file references have 64 bits.
        if b[4] != 2 || len < 60 || len as usize > b.len() {
            return false;
        }
        out.entry(parent).or_insert(false);
        if attrs & DIRECTORY != 0 && reason & NEW != 0 {
            out.insert(file, true);
        }
        b = &b[len as usize..];
    }
    true
}

/// The position of now. None when the volume has no journal: a later scan is then complete.
pub fn mark(root: &Path) -> Option<Mark> {
    #[cfg(windows)]
    return native::mark(root).ok();
    #[cfg(not(windows))]
    {
        let _ = root;
        None
    }
}

/// The folders that changed after `m`. An error means that only a complete scan is correct:
/// the journal is new, or it does not hold the old changes any more.
pub fn changes(m: &Mark) -> io::Result<Vec<Changed>> {
    #[cfg(windows)]
    return native::changes(m);
    #[cfg(not(windows))]
    {
        let _ = m;
        Err(io::ErrorKind::Unsupported.into())
    }
}

#[cfg(windows)]
mod native {
    use super::*;
    use std::{
        collections::HashMap,
        fs::File,
        os::windows::{
            ffi::OsStringExt,
            fs::OpenOptionsExt,
            io::{AsRawHandle, FromRawHandle},
        },
    };
    use windows_sys::Win32::{
        Foundation::INVALID_HANDLE_VALUE,
        Storage::FileSystem::{
            FileIdType, GetFinalPathNameByHandleW, OpenFileById, FILE_FLAG_BACKUP_SEMANTICS,
            FILE_ID_DESCRIPTOR, FILE_ID_DESCRIPTOR_0, FILE_READ_ATTRIBUTES, FILE_TRAVERSE,
        },
        System::{
            Ioctl::{
                FSCTL_QUERY_USN_JOURNAL, FSCTL_READ_UNPRIVILEGED_USN_JOURNAL,
                READ_USN_JOURNAL_DATA_V0, USN_JOURNAL_DATA_V0,
            },
            IO::DeviceIoControl,
        },
    };

    /// Changes of the contents, the attributes, the names and the links.
    const REASONS: u32 =
        0x7 | 0x100 | 0x200 | 0x1000 | 0x2000 | 0x8000 | 0x1_0000 | 0x2_0000 | 0x10_0000;
    /// With more changed folders than this, a complete scan is as fast.
    const MAX_FOLDERS: usize = 50_000;

    fn volume(letter: char) -> io::Result<File> {
        std::fs::OpenOptions::new()
            .access_mode(FILE_TRAVERSE)
            .share_mode(7)
            .open(format!(r"\\.\{letter}:"))
    }

    fn control<I, O>(f: &File, code: u32, input: Option<&I>, out: &mut [O]) -> io::Result<usize> {
        let mut got = 0u32;
        // SAFETY: the pointers and the sizes describe `input` and `out`, which live for the
        // whole call. The handle belongs to `f`.
        let ok = unsafe {
            DeviceIoControl(
                f.as_raw_handle(),
                code,
                input.map_or(std::ptr::null(), |i| (i as *const I).cast()),
                input.map_or(0, |_| std::mem::size_of::<I>() as u32),
                out.as_mut_ptr().cast(),
                std::mem::size_of_val(out) as u32,
                &mut got,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(got as usize)
    }

    fn query(f: &File) -> io::Result<USN_JOURNAL_DATA_V0> {
        // SAFETY: the struct holds only numbers, so zeros are a valid value.
        let mut d: [USN_JOURNAL_DATA_V0; 1] = unsafe { std::mem::zeroed() };
        control::<(), _>(f, FSCTL_QUERY_USN_JOURNAL, None, &mut d)?;
        Ok(d[0])
    }

    pub fn mark(root: &Path) -> io::Result<Mark> {
        let letter = crate::drive_letter(root).ok_or(io::ErrorKind::Unsupported)?;
        let d = query(&volume(letter)?)?;
        Ok(Mark {
            letter,
            id: d.UsnJournalID,
            next: d.NextUsn,
        })
    }

    pub fn changes(m: &Mark) -> io::Result<Vec<Changed>> {
        let vol = volume(m.letter)?;
        let d = query(&vol)?;
        if d.UsnJournalID != m.id || m.next < d.LowestValidUsn || m.next < d.FirstUsn {
            return Err(io::Error::other(
                "the journal does not hold the old changes",
            ));
        }
        let mut input = READ_USN_JOURNAL_DATA_V0 {
            StartUsn: m.next,
            ReasonMask: REASONS,
            ReturnOnlyOnClose: 0,
            Timeout: 0,
            BytesToWaitFor: 0,
            UsnJournalID: m.id,
        };
        let mut seen = HashMap::new();
        // u64 items: the records need an alignment of 8 bytes.
        let mut buf = vec![0u64; 128 << 10];
        while input.StartUsn < d.NextUsn {
            let got = control(
                &vol,
                FSCTL_READ_UNPRIVILEGED_USN_JOURNAL,
                Some(&input),
                &mut buf,
            )?;
            // SAFETY: Windows wrote `got` bytes in `buf`, and `got` is not larger than it.
            let b = unsafe { std::slice::from_raw_parts(buf.as_ptr().cast::<u8>(), got) };
            if got < 8 || !records(&b[8..], &mut seen) {
                return Err(io::Error::other("unknown journal record"));
            }
            let next = buf[0] as i64;
            if next <= input.StartUsn {
                break;
            }
            input.StartUsn = next;
            if seen.len() > MAX_FOLDERS {
                return Err(io::Error::other("too many changes"));
            }
        }
        // A folder that does not open is deleted, or this user cannot read it. The scan did
        // not read it either.
        Ok(seen
            .into_iter()
            .filter_map(|(id, whole)| {
                Some(Changed {
                    path: path_of(&vol, id)?,
                    whole,
                })
            })
            .collect())
    }

    fn path_of(vol: &File, id: u64) -> Option<PathBuf> {
        let d = FILE_ID_DESCRIPTOR {
            dwSize: std::mem::size_of::<FILE_ID_DESCRIPTOR>() as u32,
            Type: FileIdType,
            Anonymous: FILE_ID_DESCRIPTOR_0 { FileId: id as i64 },
        };
        // SAFETY: `d` is complete and lives for the whole call. `vol` is an open handle.
        let h = unsafe {
            OpenFileById(
                vol.as_raw_handle(),
                &d,
                FILE_READ_ATTRIBUTES,
                7,
                std::ptr::null(),
                FILE_FLAG_BACKUP_SEMANTICS,
            )
        };
        if h == INVALID_HANDLE_VALUE {
            return None;
        }
        // SAFETY: the handle is valid and nobody else owns it.
        let f = unsafe { File::from_raw_handle(h) };
        let mut name = [0u16; 1024];
        // SAFETY: `name` is valid for its length.
        let mut n = unsafe {
            GetFinalPathNameByHandleW(f.as_raw_handle(), name.as_mut_ptr(), name.len() as u32, 0)
        } as usize;
        if n < name.len() {
            return (n > 0).then(|| std::ffi::OsString::from_wide(&name[..n]).into());
        }
        let mut long = vec![0u16; n + 1];
        // SAFETY: `long` is valid for its length.
        n = unsafe {
            GetFinalPathNameByHandleW(f.as_raw_handle(), long.as_mut_ptr(), long.len() as u32, 0)
        } as usize;
        (n > 0 && n < long.len()).then(|| std::ffi::OsString::from_wide(&long[..n]).into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(file: u64, parent: u64, reason: u32, attrs: u32) -> Vec<u8> {
        let mut r = vec![0u8; 64];
        r[..4].copy_from_slice(&64u32.to_le_bytes());
        r[4] = 2;
        r[8..16].copy_from_slice(&file.to_le_bytes());
        r[16..24].copy_from_slice(&parent.to_le_bytes());
        r[40..44].copy_from_slice(&reason.to_le_bytes());
        r[52..56].copy_from_slice(&attrs.to_le_bytes());
        r
    }

    #[test]
    fn reads_the_records_and_refuses_an_unknown_one() {
        let mut out = Default::default();
        let mut b = record(10, 5, 0x2, 0x20); // a file that grew
        b.extend(record(11, 5, 0x100, DIRECTORY)); // a new folder
        b.extend(record(12, 11, 0x100, 0x20)); // a file in the new folder
        assert!(records(&b, &mut out));
        assert_eq!(out.len(), 2);
        assert!(!out[&5] && out[&11]);
        b[4] = 3;
        assert!(!records(&b, &mut out));
        assert!(!records(&record(1, 2, 0, 0)[..40], &mut out));
    }
}
