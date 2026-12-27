//! VT-DOS (FAT12) disk images: formatting, and reading and writing files
//! inside an image held in memory. Shared by `rtvc-dsk`, the device panel, and
//! the file manager.

use std::io::{self, Cursor, Read, Seek, SeekFrom, Write};

use fatfs::{FileSystem, FormatVolumeOptions, FsOptions};

pub const BOOT_SECTOR_LEN: usize = 512;
const BOOT_SIGNATURE_OFFSET: u64 = 510;
const TOTAL_SECTORS_32_OFFSET: u64 = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiskGeometry {
    pub label: &'static str,
    pub file_name: &'static str,
    pub bytes: usize,
    pub total_sectors: u32,
    pub heads: u16,
    pub media: u8,
}

impl DiskGeometry {
    pub const TVC_360K: Self = Self {
        label: "360K",
        file_name: "new-360k.dsk",
        bytes: 368_640,
        total_sectors: 720,
        heads: 1,
        media: 0xf8,
    };

    pub const TVC_720K: Self = Self {
        label: "720K",
        file_name: "new-720k.dsk",
        bytes: 737_280,
        total_sectors: 1440,
        heads: 2,
        media: 0xf9,
    };
}

/// Presents a VT-DOS disk to `fatfs`. Disks formatted by VT-DOS lack the PC
/// boot signature and have garbage in the 32-bit sector count, so reads of
/// those bytes are patched when the boot sector otherwise looks like a TVC
/// disk. Writes pass through unchanged.
pub struct TvcDiskImage<T> {
    inner: T,
    synthesize_boot_signature: bool,
}

impl<T: Read + Write + Seek> TvcDiskImage<T> {
    pub fn new(mut inner: T) -> io::Result<Self> {
        let mut boot_sector = [0u8; BOOT_SECTOR_LEN];
        inner.seek(SeekFrom::Start(0))?;
        inner.read_exact(&mut boot_sector)?;
        inner.seek(SeekFrom::Start(0))?;
        Ok(Self {
            inner,
            synthesize_boot_signature: should_synthesize_boot_signature(&boot_sector),
        })
    }
}

impl<T: Read + Seek> Read for TvcDiskImage<T> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let pos = self.inner.stream_position()?;
        let read = self.inner.read(buf)?;
        if self.synthesize_boot_signature {
            for (idx, byte) in buf[..read].iter_mut().enumerate() {
                match pos + idx as u64 {
                    TOTAL_SECTORS_32_OFFSET..=35 => *byte = 0,
                    BOOT_SIGNATURE_OFFSET => *byte = 0x55,
                    offset if offset == BOOT_SIGNATURE_OFFSET + 1 => *byte = 0xAA,
                    _ => {}
                }
            }
        }
        Ok(read)
    }
}

impl<T: Write> Write for TvcDiskImage<T> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.inner.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

impl<T: Seek> Seek for TvcDiskImage<T> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.inner.seek(pos)
    }
}

pub fn should_synthesize_boot_signature(boot_sector: &[u8; BOOT_SECTOR_LEN]) -> bool {
    let has_pc_signature = boot_sector[510] == 0x55 && boot_sector[511] == 0xAA;
    let has_tvc_boot_jump =
        boot_sector[0] == 0xEB && boot_sector[1] == 0xFE && boot_sector[2] == 0x90;
    let bytes_per_sector = u16::from_le_bytes([boot_sector[11], boot_sector[12]]);
    let sectors_per_cluster = boot_sector[13];
    let reserved_sectors = u16::from_le_bytes([boot_sector[14], boot_sector[15]]);
    let fats = boot_sector[16];
    let root_entries = u16::from_le_bytes([boot_sector[17], boot_sector[18]]);
    let total_sectors = u16::from_le_bytes([boot_sector[19], boot_sector[20]]);
    let sectors_per_fat = u16::from_le_bytes([boot_sector[22], boot_sector[23]]);
    let sectors_per_track = u16::from_le_bytes([boot_sector[24], boot_sector[25]]);
    let heads = u16::from_le_bytes([boot_sector[26], boot_sector[27]]);

    !has_pc_signature
        && has_tvc_boot_jump
        && bytes_per_sector == 512
        && sectors_per_cluster.is_power_of_two()
        && reserved_sectors == 1
        && fats == 2
        && root_entries != 0
        && matches!(
            total_sectors as usize * bytes_per_sector as usize,
            368_640 | 737_280
        )
        && sectors_per_fat != 0
        && sectors_per_track == 9
        && matches!(heads, 1 | 2)
}

/// Formats `stream` as a VT-DOS disk of `geometry`. The stream must already
/// be `geometry.bytes` long.
pub fn format<W: Read + Write + Seek>(mut stream: W, geometry: DiskGeometry) -> io::Result<()> {
    let options = FormatVolumeOptions::new()
        .bytes_per_sector(512)
        .bytes_per_cluster(1024)
        .fats(2)
        .max_root_dir_entries(112)
        .total_sectors(geometry.total_sectors)
        .media(geometry.media)
        .sectors_per_track(9)
        .heads(geometry.heads);
    fatfs::format_volume(&mut stream, options)?;

    // VT-DOS rejects an MS-DOS style boot sector (`EB xx 90`, `MSDOS5.0`);
    // `EB FE 90` and the OEM name `DiskMgr1` make it accept the disk.
    stream.rewind()?;
    let mut boot_sector = [0u8; BOOT_SECTOR_LEN];
    stream.read_exact(&mut boot_sector)?;
    boot_sector[0] = 0xEB;
    boot_sector[1] = 0xFE;
    boot_sector[2] = 0x90;
    boot_sector[3..11].copy_from_slice(b"DiskMgr1");
    stream.rewind()?;
    stream.write_all(&boot_sector)?;
    Ok(())
}

/// A host file name as a VT-DOS 8.3 name: upper case, the stem cut to eight
/// characters and the extension to three, characters VT-DOS cannot store
/// replaced by `_`. Fails for names with nothing left.
pub fn dos_name(name: &str) -> io::Result<String> {
    let (stem, ext) = match name.rfind('.') {
        Some(pos) if pos > 0 => (&name[..pos], &name[pos + 1..]),
        _ => (name, ""),
    };
    let clean = |part: &str, max: usize| -> String {
        part.chars()
            .filter(|ch| *ch != ' ' && *ch != '.')
            .map(|ch| {
                let ch = ch.to_ascii_uppercase();
                if ch.is_ascii_alphanumeric() || "!#$%&'()-@^_`{}~".contains(ch) {
                    ch
                } else {
                    '_'
                }
            })
            .take(max)
            .collect()
    };
    let stem = clean(stem, 8);
    let ext = clean(ext, 3);
    if stem.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{name:?} has no usable DOS name"),
        ));
    }
    Ok(if ext.is_empty() {
        stem
    } else {
        format!("{stem}.{ext}")
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DskEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
}

/// A VT-DOS disk image in memory. Paths inside it are `/`-separated, without
/// a leading `/`; the empty path is the root directory.
#[derive(Clone)]
pub struct DskImage {
    bytes: Vec<u8>,
}

type Fs<'a> = FileSystem<TvcDiskImage<Cursor<&'a mut Vec<u8>>>>;

fn other(err: impl std::fmt::Display) -> io::Error {
    io::Error::other(err.to_string())
}

impl DskImage {
    /// A new, formatted, empty disk.
    pub fn new(geometry: DiskGeometry) -> io::Result<Self> {
        let mut bytes = vec![0u8; geometry.bytes];
        format(Cursor::new(&mut bytes), geometry)?;
        Ok(Self { bytes })
    }

    /// An existing image; fails when it holds no readable FAT file system.
    pub fn open(bytes: Vec<u8>) -> io::Result<Self> {
        let mut image = Self { bytes };
        image.with_fs(|_| Ok(()))?;
        Ok(image)
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    fn with_fs<R>(&mut self, f: impl FnOnce(&Fs<'_>) -> io::Result<R>) -> io::Result<R> {
        if self.bytes.len() < BOOT_SECTOR_LEN {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "disk image is too short",
            ));
        }
        let disk = TvcDiskImage::new(Cursor::new(&mut self.bytes))?;
        let fs = FileSystem::new(disk, FsOptions::new().update_accessed_date(false))?;
        let result = f(&fs)?;
        fs.unmount()?;
        Ok(result)
    }

    /// Directory entries, folders first, then files, sorted by name.
    pub fn list(&mut self, dir: &str) -> io::Result<Vec<DskEntry>> {
        self.with_fs(|fs| {
            let root = fs.root_dir();
            let dir = if dir.is_empty() {
                root
            } else {
                root.open_dir(dir)?
            };
            let mut entries = Vec::new();
            for entry in dir.iter() {
                let entry = entry?;
                let name = entry.file_name();
                if name == "." || name == ".." {
                    continue;
                }
                entries.push(DskEntry {
                    name,
                    is_dir: entry.is_dir(),
                    size: entry.len(),
                });
            }
            entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.cmp(&b.name)));
            Ok(entries)
        })
    }

    pub fn read(&mut self, path: &str) -> io::Result<Vec<u8>> {
        self.with_fs(|fs| {
            let mut file = fs.root_dir().open_file(path)?;
            let mut data = Vec::new();
            file.read_to_end(&mut data)?;
            Ok(data)
        })
    }

    /// Creates or replaces a file. The name must already be a DOS name (see
    /// [`dos_name`]).
    pub fn write(&mut self, path: &str, data: &[u8]) -> io::Result<()> {
        let name = path.rsplit('/').next().unwrap_or(path);
        if dos_name(name)? != name {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{name:?} is not a DOS 8.3 name"),
            ));
        }
        if data.len() as u64 > self.free_bytes()? + self.size_of(path)?.unwrap_or(0) {
            return Err(io::Error::new(io::ErrorKind::StorageFull, "disk is full"));
        }
        self.with_fs(|fs| {
            let root = fs.root_dir();
            if root.open_file(path).is_ok() {
                root.remove(path)?;
            }
            let mut file = root.create_file(path)?;
            file.write_all(data)?;
            file.flush()?;
            Ok(())
        })
    }

    pub fn delete(&mut self, path: &str) -> io::Result<()> {
        self.with_fs(|fs| fs.root_dir().remove(path))
    }

    /// Size of a file, or `None` when it does not exist.
    pub fn size_of(&mut self, path: &str) -> io::Result<Option<u64>> {
        let (dir, name) = match path.rfind('/') {
            Some(pos) => (&path[..pos], &path[pos + 1..]),
            None => ("", path),
        };
        Ok(self
            .list(dir)?
            .into_iter()
            .find(|entry| !entry.is_dir && entry.name.eq_ignore_ascii_case(name))
            .map(|entry| entry.size))
    }

    /// Free space, in whole clusters.
    pub fn free_bytes(&mut self) -> io::Result<u64> {
        self.with_fs(|fs| {
            let stats = fs.stats().map_err(other)?;
            Ok(stats.free_clusters() as u64 * stats.cluster_size() as u64)
        })
    }
}

#[cfg(test)]
#[path = "dsk_tests.rs"]
mod tests;
