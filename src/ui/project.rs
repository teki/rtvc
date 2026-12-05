//! IDE projects: a folder under the rtvc root with a `project.toml`.
//!
//! ```toml
//! name = "Laser Squad"
//! entry = "main.asm"                     # Build and Run start here
//! machine = "64kplus,tvc12,ex1:hostfile" # what Run resets to
//! run = "inject"                         # or "load"
//! ```
//!
//! Every key is optional. The file is edited line by line, so comments and
//! keys rtvc does not know survive a save.

use crate::emu::DEV_BOOT_MACHINE;
use crate::files::{self, FileStore};
use crate::studio::SourceKind;

pub const PROJECT_FILE: &str = "project.toml";

/// How Run starts the built program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunMethod {
    /// Write the CAS into RAM and type `RUN`.
    Inject,
    /// `LOAD "<stem>"` from the host folder, then `RUN`.
    Load,
}

/// The first file of a new project.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Starter {
    Asm,
    Basic,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    /// The project folder, root-relative.
    dir: String,
    /// `project.toml` as read, edited in place.
    text: String,
}

impl Project {
    /// Opens the project in `dir`, which must hold a `project.toml`.
    pub fn open(store: &dyn FileStore, dir: &str) -> Result<Project, String> {
        let dir = files::normalize(dir).map_err(|err| err.to_string())?;
        let bytes = store
            .read(&files::join(&dir, PROJECT_FILE))
            .map_err(|err| format!("{dir} is not a project: {err}"))?;
        Ok(Project {
            dir,
            text: String::from_utf8_lossy(&bytes).into_owned(),
        })
    }

    /// Makes the folder `dir` a project: opens it, or writes a default
    /// `project.toml` first. The entry is the folder's only `.asm` or `.bas`
    /// file, or `main.asm`/`main.bas` when there is one.
    pub fn make(store: &dyn FileStore, dir: &str) -> Result<Project, String> {
        if let Ok(project) = Project::open(store, dir) {
            return Ok(project);
        }
        let dir = files::normalize(dir).map_err(|err| err.to_string())?;
        if dir.is_empty() {
            return Err("The root folder cannot be a project".to_string());
        }
        let mut project = Project {
            dir,
            text: String::new(),
        };
        if let Some(entry) = guess_entry(store, &project.dir) {
            project.set("entry", &entry);
        }
        project.save(store)?;
        Ok(project)
    }

    /// Creates `<parent>/<name>/` with a `project.toml` and a starter entry
    /// file (`main.asm` or `main.bas`) that prints a line.
    pub fn create(
        store: &dyn FileStore,
        parent: &str,
        name: &str,
        starter: Starter,
    ) -> Result<Project, String> {
        let name = name.trim();
        let dir = files::join(parent, name);
        if name.is_empty() || name.contains(['/', '\\']) || files::normalize(&dir).is_err() {
            return Err(format!("{name:?} is not a folder name"));
        }
        if store.is_dir(&dir) {
            return Err(format!("{dir} already exists"));
        }
        let (entry, source) = match starter {
            Starter::Asm => ("main.asm", asm_starter(name)),
            Starter::Basic => ("main.bas", basic_starter(name)),
        };
        store
            .write(&files::join(&dir, entry), source.as_bytes())
            .map_err(|err| format!("Cannot create {dir}: {err}"))?;
        let mut project = Project {
            dir,
            text: String::new(),
        };
        project.set("name", name);
        project.set("entry", entry);
        project.save(store)?;
        Ok(project)
    }

    pub fn dir(&self) -> &str {
        &self.dir
    }

    /// `name`, or the folder name.
    pub fn name(&self) -> String {
        self.get("name")
            .unwrap_or_else(|| files::file_name(&self.dir).to_string())
    }

    /// The entry file, relative to the project folder.
    pub fn entry(&self) -> Option<String> {
        self.get("entry").filter(|entry| !entry.is_empty())
    }

    /// The entry file as a root path.
    pub fn entry_path(&self) -> Option<String> {
        let entry = files::normalize(&self.entry()?).ok()?;
        Some(files::join(&self.dir, &entry))
    }

    /// The machine id Run boots, `DEV_BOOT_MACHINE` by default.
    pub fn machine_id(&self) -> String {
        self.get("machine")
            .unwrap_or_else(|| DEV_BOOT_MACHINE.to_string())
    }

    pub fn run_method(&self) -> RunMethod {
        match self.get("run").as_deref() {
            Some("load") => RunMethod::Load,
            _ => RunMethod::Inject,
        }
    }

    /// Whether the root path `path` is inside the project folder.
    pub fn contains(&self, path: &str) -> bool {
        path.strip_prefix(&self.dir)
            .is_some_and(|rest| rest.starts_with('/'))
    }

    /// Makes the root path `path` the entry file and saves.
    pub fn set_entry(&mut self, store: &dyn FileStore, path: &str) -> Result<(), String> {
        let name = files::file_name(path);
        if !self.contains(path) {
            return Err(format!("{name} is not in the project folder"));
        }
        let kind = SourceKind::of(path);
        if !matches!(kind, SourceKind::Asm | SourceKind::Basic) || path.ends_with(".inc") {
            return Err(format!("{name}: the entry file is an .asm or a .bas file"));
        }
        let (_, symbols) = crate::studio::output_paths(path);
        if files::file_name(&symbols) == PROJECT_FILE {
            return Err(format!(
                "{name} cannot be the entry: its symbol file would replace {PROJECT_FILE}"
            ));
        }
        self.set("entry", &path[self.dir.len() + 1..]);
        self.save(store)
    }

    /// Sets the machine Run boots and saves.
    pub fn set_machine(&mut self, store: &dyn FileStore, id: &str) -> Result<(), String> {
        self.set("machine", id);
        self.save(store)
    }

    fn save(&self, store: &dyn FileStore) -> Result<(), String> {
        store
            .write(&files::join(&self.dir, PROJECT_FILE), self.text.as_bytes())
            .map_err(|err| format!("Cannot save {PROJECT_FILE}: {err}"))
    }

    fn get(&self, key: &str) -> Option<String> {
        self.text.lines().find_map(|line| {
            let (name, value) = line.split_once('=')?;
            (name.trim() == key).then(|| parse_value(value))?
        })
    }

    /// Replaces the line of `key`, or appends one.
    fn set(&mut self, key: &str, value: &str) {
        let line = format!("{key} = \"{}\"", escape(value));
        let mut lines: Vec<String> = self.text.lines().map(str::to_string).collect();
        match lines.iter_mut().find(|existing| {
            existing
                .split_once('=')
                .is_some_and(|(name, _)| name.trim() == key)
        }) {
            Some(existing) => *existing = line,
            None => lines.push(line),
        }
        self.text = lines.join("\n") + "\n";
    }
}

/// Root folders, and their subfolders down to three levels, that hold a
/// `project.toml`.
pub fn find_projects(store: &dyn FileStore) -> Vec<String> {
    fn walk(store: &dyn FileStore, dir: &str, depth: usize, found: &mut Vec<String>) {
        let Ok(entries) = store.list(dir) else {
            return;
        };
        for entry in entries.iter().filter(|entry| entry.is_dir) {
            let path = files::join(dir, &entry.name);
            if store.read(&files::join(&path, PROJECT_FILE)).is_ok() {
                found.push(path);
            } else if depth > 1 {
                walk(store, &path, depth - 1, found);
            }
        }
    }
    let mut found = Vec::new();
    walk(store, "", 3, &mut found);
    found
}

/// Top-level root folders without a `project.toml`, for Make project.
pub fn plain_folders(store: &dyn FileStore) -> Vec<String> {
    store
        .list("")
        .unwrap_or_default()
        .into_iter()
        .filter(|entry| entry.is_dir)
        .map(|entry| entry.name)
        .filter(|name| store.read(&files::join(name, PROJECT_FILE)).is_err())
        .collect()
}

fn guess_entry(store: &dyn FileStore, dir: &str) -> Option<String> {
    let sources: Vec<String> = store
        .list(dir)
        .ok()?
        .into_iter()
        .filter(|entry| !entry.is_dir)
        .map(|entry| entry.name)
        .filter(|name| {
            matches!(SourceKind::of(name), SourceKind::Asm | SourceKind::Basic)
                && !name.to_ascii_lowercase().ends_with(".inc")
                && !name.eq_ignore_ascii_case("project.asm")
        })
        .collect();
    let main = sources
        .iter()
        .find(|name| matches!(name.to_ascii_lowercase().as_str(), "main.asm" | "main.bas"));
    match (main, sources.as_slice()) {
        (Some(main), _) => Some(main.clone()),
        (None, [only]) => Some(only.clone()),
        _ => None,
    }
}

fn parse_value(value: &str) -> Option<String> {
    let value = value.trim();
    let Some(rest) = value.strip_prefix('"') else {
        // A bare value, up to a comment.
        let bare = value.split('#').next().unwrap_or_default().trim();
        return (!bare.is_empty()).then(|| bare.to_string());
    };
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                other => out.push(other),
            },
            _ => out.push(ch),
        }
    }
    None
}

fn escape(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

fn asm_starter(name: &str) -> String {
    format!(
        "; {name}: prints a line and returns to BASIC.\n\
         \n        ORG 4000H\n\
         START:  LD DE,MESSAGE\n\
         \x20       LD BC,MESSAGE_END-MESSAGE\n\
         \x20       RST 30H\n\
         \x20       DB 22H              ; editor block output: BC bytes from DE\n\
         \x20       RET\n\
         \n\
         MESSAGE:\n\
         \x20       DB \"Hello from {}!\",0DH,0AH\n\
         MESSAGE_END:\n",
        name.replace('"', "'")
    )
}

fn basic_starter(name: &str) -> String {
    format!("10 PRINT \"Hello from {}!\"\n", name.replace('"', "'"))
}

#[cfg(test)]
#[path = "project_tests.rs"]
mod tests;
