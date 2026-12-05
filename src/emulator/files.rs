//! The rtvc root folder: one path-based file store for user files, backed by
//! a host directory natively and by memory (mirrored to IndexedDB) on the web.
//! Host file card drives are folders inside it; see [`DriveStore`].

use std::collections::BTreeMap;
use std::io;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::host_file::HostFileStore;

/// The host file card's folder while no project is open.
pub const DEFAULT_HOST_FOLDER: &str = "A";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
}

/// Files under the root, addressed by `/`-separated paths relative to it.
/// The empty path is the root itself.
pub trait FileStore: Send + Sync {
    /// Folders first, then files, each sorted case-insensitively.
    fn list(&self, dir: &str) -> io::Result<Vec<Entry>>;
    fn read(&self, path: &str) -> io::Result<Vec<u8>>;
    /// Creates missing parent folders.
    fn write(&self, path: &str, data: &[u8]) -> io::Result<()>;
    /// Removes a file or an empty folder.
    fn delete(&self, path: &str) -> io::Result<()>;
    fn rename(&self, from: &str, to: &str) -> io::Result<()>;
    fn mkdir(&self, path: &str) -> io::Result<()>;
    fn is_dir(&self, path: &str) -> bool;
}

fn invalid(path: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        format!("invalid path {path:?}"),
    )
}

/// Normalizes a root-relative path: `\` becomes `/`, empty and `.` components
/// are dropped. Absolute paths, `..`, and drive or device names are rejected,
/// so a path can never leave the root.
pub fn normalize(path: &str) -> io::Result<String> {
    let mut parts = Vec::new();
    if path.starts_with(['/', '\\']) {
        return Err(invalid(path));
    }
    for part in path.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => return Err(invalid(path)),
            _ if part.contains(':') || part.contains('\0') => return Err(invalid(path)),
            _ => parts.push(part),
        }
    }
    Ok(parts.join("/"))
}

/// `dir/name`, or `name` when `dir` is the root.
pub fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_string()
    } else {
        format!("{dir}/{name}")
    }
}

/// The parent folder of a normalized path (`""` for top-level entries).
pub fn parent(path: &str) -> &str {
    path.rfind('/').map_or("", |pos| &path[..pos])
}

/// The last component of a normalized path.
pub fn file_name(path: &str) -> &str {
    path.rfind('/').map_or(path, |pos| &path[pos + 1..])
}

fn sort_entries(entries: &mut [Entry]) {
    entries.sort_by(|a, b| {
        b.is_dir.cmp(&a.is_dir).then_with(|| {
            a.name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase())
        })
    });
}

/// Native backend: a host directory, created on first write.
#[cfg(not(target_arch = "wasm32"))]
pub struct RootDir {
    root: PathBuf,
}

#[cfg(not(target_arch = "wasm32"))]
impl RootDir {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &std::path::Path {
        &self.root
    }

    /// Host path of a root-relative path.
    pub fn host_path(&self, path: &str) -> io::Result<PathBuf> {
        let path = normalize(path)?;
        let mut out = self.root.clone();
        for part in path.split('/').filter(|part| !part.is_empty()) {
            out.push(part);
        }
        Ok(out)
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl FileStore for RootDir {
    fn list(&self, dir: &str) -> io::Result<Vec<Entry>> {
        let host = self.host_path(dir)?;
        if dir.is_empty() && !host.exists() {
            return Ok(Vec::new());
        }
        let mut entries = Vec::new();
        for entry in std::fs::read_dir(host)? {
            let entry = entry?;
            let Some(name) = entry.file_name().to_str().map(str::to_string) else {
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            let meta = entry.metadata()?;
            entries.push(Entry {
                name,
                is_dir: meta.is_dir(),
                size: if meta.is_dir() { 0 } else { meta.len() },
            });
        }
        sort_entries(&mut entries);
        Ok(entries)
    }

    fn read(&self, path: &str) -> io::Result<Vec<u8>> {
        std::fs::read(self.host_path(path)?)
    }

    fn write(&self, path: &str, data: &[u8]) -> io::Result<()> {
        let host = self.host_path(path)?;
        if let Some(parent) = host.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(host, data)
    }

    fn delete(&self, path: &str) -> io::Result<()> {
        if normalize(path)?.is_empty() {
            return Err(invalid(path));
        }
        let host = self.host_path(path)?;
        if host.is_dir() {
            std::fs::remove_dir(host)
        } else {
            std::fs::remove_file(host)
        }
    }

    fn rename(&self, from: &str, to: &str) -> io::Result<()> {
        let to_host = self.host_path(to)?;
        if to_host.exists() {
            return Err(io::Error::from(io::ErrorKind::AlreadyExists));
        }
        if let Some(parent) = to_host.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::rename(self.host_path(from)?, to_host)
    }

    fn mkdir(&self, path: &str) -> io::Result<()> {
        std::fs::create_dir_all(self.host_path(path)?)
    }

    fn is_dir(&self, path: &str) -> bool {
        self.host_path(path).is_ok_and(|host| host.is_dir())
    }
}

/// A change made to a [`MemoryRoot`], for mirroring into browser storage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Write(String, Vec<u8>),
    Delete(String),
}

/// In-memory backend for the browser. Files live in a flat path map; folders
/// exist when they hold a file or were made explicitly. Changes are queued so
/// the UI can mirror them into IndexedDB.
#[derive(Default)]
pub struct MemoryRoot {
    state: Mutex<MemoryState>,
}

#[derive(Default)]
struct MemoryState {
    files: BTreeMap<String, Vec<u8>>,
    dirs: std::collections::BTreeSet<String>,
    changes: Vec<Change>,
}

impl MemoryState {
    fn dir_exists(&self, dir: &str) -> bool {
        if dir.is_empty() || self.dirs.contains(dir) {
            return true;
        }
        let prefix = format!("{dir}/");
        self.files.keys().any(|path| path.starts_with(&prefix))
            || self.dirs.iter().any(|path| path.starts_with(&prefix))
    }

    fn add_parents(&mut self, path: &str) {
        let mut dir = parent(path);
        while !dir.is_empty() {
            self.dirs.insert(dir.to_string());
            dir = parent(dir);
        }
    }
}

impl MemoryRoot {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a file without queueing a change (used when loading from storage).
    pub fn insert(&self, path: &str, data: Vec<u8>) -> io::Result<()> {
        let path = normalize(path)?;
        if path.is_empty() {
            return Err(invalid(&path));
        }
        let mut state = self.state.lock().unwrap();
        state.add_parents(&path);
        state.files.insert(path, data);
        Ok(())
    }

    /// Changes made since the last call, oldest first.
    pub fn take_changes(&self) -> Vec<Change> {
        std::mem::take(&mut self.state.lock().unwrap().changes)
    }

    /// Every file, for export or debugging.
    pub fn paths(&self) -> Vec<String> {
        self.state.lock().unwrap().files.keys().cloned().collect()
    }
}

impl FileStore for MemoryRoot {
    fn list(&self, dir: &str) -> io::Result<Vec<Entry>> {
        let dir = normalize(dir)?;
        let state = self.state.lock().unwrap();
        if !state.dir_exists(&dir) {
            return Err(io::Error::from(io::ErrorKind::NotFound));
        }
        let prefix = if dir.is_empty() {
            String::new()
        } else {
            format!("{dir}/")
        };
        let mut entries: BTreeMap<String, Entry> = BTreeMap::new();
        for (path, data) in &state.files {
            let Some(rest) = path.strip_prefix(&prefix) else {
                continue;
            };
            match rest.split_once('/') {
                Some((folder, _)) => {
                    entries.entry(folder.to_string()).or_insert(Entry {
                        name: folder.to_string(),
                        is_dir: true,
                        size: 0,
                    });
                }
                None => {
                    entries.insert(
                        rest.to_string(),
                        Entry {
                            name: rest.to_string(),
                            is_dir: false,
                            size: data.len() as u64,
                        },
                    );
                }
            }
        }
        for path in &state.dirs {
            if let Some(rest) = path.strip_prefix(&prefix) {
                let folder = rest.split('/').next().unwrap_or(rest);
                if !folder.is_empty() {
                    entries.entry(folder.to_string()).or_insert(Entry {
                        name: folder.to_string(),
                        is_dir: true,
                        size: 0,
                    });
                }
            }
        }
        let mut entries: Vec<Entry> = entries.into_values().collect();
        sort_entries(&mut entries);
        Ok(entries)
    }

    fn read(&self, path: &str) -> io::Result<Vec<u8>> {
        let path = normalize(path)?;
        self.state
            .lock()
            .unwrap()
            .files
            .get(&path)
            .cloned()
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
    }

    fn write(&self, path: &str, data: &[u8]) -> io::Result<()> {
        let path = normalize(path)?;
        let mut state = self.state.lock().unwrap();
        if path.is_empty() || state.dirs.contains(&path) {
            return Err(invalid(&path));
        }
        state.add_parents(&path);
        state.files.insert(path.clone(), data.to_vec());
        state.changes.push(Change::Write(path, data.to_vec()));
        Ok(())
    }

    fn delete(&self, path: &str) -> io::Result<()> {
        let path = normalize(path)?;
        let mut state = self.state.lock().unwrap();
        if state.files.remove(&path).is_some() {
            state.changes.push(Change::Delete(path));
            return Ok(());
        }
        if path.is_empty() || !state.dir_exists(&path) {
            return Err(io::Error::from(io::ErrorKind::NotFound));
        }
        let prefix = format!("{path}/");
        if state.files.keys().any(|p| p.starts_with(&prefix))
            || state.dirs.iter().any(|p| p.starts_with(&prefix))
        {
            return Err(io::Error::new(
                io::ErrorKind::DirectoryNotEmpty,
                "folder is not empty",
            ));
        }
        state.dirs.remove(&path);
        Ok(())
    }

    fn rename(&self, from: &str, to: &str) -> io::Result<()> {
        let from = normalize(from)?;
        let to = normalize(to)?;
        let mut state = self.state.lock().unwrap();
        if to.is_empty() || state.files.contains_key(&to) || state.dir_exists(&to) {
            return Err(io::Error::from(io::ErrorKind::AlreadyExists));
        }
        if let Some(data) = state.files.remove(&from) {
            state.add_parents(&to);
            state.files.insert(to.clone(), data.clone());
            state.changes.push(Change::Delete(from));
            state.changes.push(Change::Write(to, data));
            return Ok(());
        }
        if from.is_empty() || !state.dir_exists(&from) {
            return Err(io::Error::from(io::ErrorKind::NotFound));
        }
        let prefix = format!("{from}/");
        let moved: Vec<String> = state
            .files
            .keys()
            .filter(|p| p.starts_with(&prefix))
            .cloned()
            .collect();
        for old in moved {
            let new = format!("{to}/{}", &old[prefix.len()..]);
            let data = state.files.remove(&old).unwrap();
            state.add_parents(&new);
            state.files.insert(new.clone(), data.clone());
            state.changes.push(Change::Delete(old));
            state.changes.push(Change::Write(new, data));
        }
        let dirs: Vec<String> = state
            .dirs
            .iter()
            .filter(|p| **p == from || p.starts_with(&prefix))
            .cloned()
            .collect();
        for old in dirs {
            state.dirs.remove(&old);
            let new = format!("{to}{}", &old[from.len()..]);
            state.dirs.insert(new);
        }
        state.add_parents(&to);
        state.dirs.insert(to);
        Ok(())
    }

    fn mkdir(&self, path: &str) -> io::Result<()> {
        let path = normalize(path)?;
        let mut state = self.state.lock().unwrap();
        if state.files.contains_key(&path) {
            return Err(io::Error::from(io::ErrorKind::AlreadyExists));
        }
        if !path.is_empty() {
            state.add_parents(&path);
            state.dirs.insert(path);
        }
        Ok(())
    }

    fn is_dir(&self, path: &str) -> bool {
        normalize(path).is_ok_and(|path| self.state.lock().unwrap().dir_exists(&path))
    }
}

/// One folder of a [`FileStore`] seen as the flat namespace of a host file
/// card drive.
pub struct DriveStore {
    files: Arc<dyn FileStore>,
    folder: String,
}

impl DriveStore {
    pub fn new(files: Arc<dyn FileStore>, folder: &str) -> io::Result<Self> {
        Ok(Self {
            files,
            folder: normalize(folder)?,
        })
    }

    fn path(&self, name: &str) -> io::Result<String> {
        if name.is_empty() || name.contains(['/', '\\', ':']) || name == "." || name == ".." {
            return Err(invalid(name));
        }
        Ok(join(&self.folder, name))
    }
}

impl HostFileStore for DriveStore {
    fn list(&self) -> io::Result<Vec<String>> {
        match self.files.list(&self.folder) {
            Ok(entries) => Ok(entries
                .into_iter()
                .filter(|entry| !entry.is_dir)
                .map(|entry| entry.name)
                .collect()),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(err) => Err(err),
        }
    }

    fn read(&self, name: &str) -> io::Result<Vec<u8>> {
        self.files.read(&self.path(name)?)
    }

    fn write(&self, name: &str, data: &[u8]) -> io::Result<()> {
        self.files.write(&self.path(name)?, data)
    }
}

#[cfg(test)]
#[path = "files_tests.rs"]
mod tests;
