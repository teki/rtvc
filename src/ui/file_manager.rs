//! Two-panel, Norton Commander style file manager over the rtvc root folder.
//! DSK images open like folders, so copying into or out of a disk is a plain
//! copy. The operations below the UI work on a [`FileStore`] and are tested
//! without egui.

use std::collections::BTreeSet;
use std::io;
use std::sync::Arc;

use eframe::egui;

use crate::dsk::{DiskGeometry, DskImage, dos_name};
use crate::files::{self, FileStore};

/// A folder of the root, or a folder inside a DSK image stored in the root.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Location {
    pub dir: String,
    pub disk: Option<DiskLocation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskLocation {
    /// Root-relative path of the `.dsk` file.
    pub image: String,
    /// Folder inside the image (`""` for its root directory).
    pub dir: String,
}

impl Location {
    pub fn root_dir(dir: &str) -> Self {
        Self {
            dir: dir.to_string(),
            disk: None,
        }
    }

    pub fn label(&self) -> String {
        let dir = if self.dir.is_empty() {
            "/".to_string()
        } else {
            format!("/{}", self.dir)
        };
        match &self.disk {
            Some(disk) => format!("/{}:/{}", disk.image, disk.dir),
            None => dir,
        }
    }

    pub fn is_top(&self) -> bool {
        self.disk.is_none() && self.dir.is_empty()
    }

    /// The location one level up.
    pub fn parent(&self) -> Self {
        match &self.disk {
            Some(disk) if !disk.dir.is_empty() => Self {
                dir: self.dir.clone(),
                disk: Some(DiskLocation {
                    image: disk.image.clone(),
                    dir: files::parent(&disk.dir).to_string(),
                }),
            },
            Some(_) => Self::root_dir(&self.dir),
            None => Self::root_dir(files::parent(&self.dir)),
        }
    }

    fn child(&self, name: &str) -> Self {
        match &self.disk {
            Some(disk) => Self {
                dir: self.dir.clone(),
                disk: Some(DiskLocation {
                    image: disk.image.clone(),
                    dir: files::join(&disk.dir, name),
                }),
            },
            None => Self::root_dir(&files::join(&self.dir, name)),
        }
    }

    /// Root path of `name` here, for entries outside DSK images.
    fn root_path(&self, name: &str) -> Option<String> {
        self.disk.is_none().then(|| files::join(&self.dir, name))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
}

impl Item {
    pub fn is_disk_image(&self) -> bool {
        !self.is_dir && self.name.to_ascii_lowercase().ends_with(".dsk")
    }
}

pub fn list(files: &dyn FileStore, loc: &Location) -> io::Result<Vec<Item>> {
    match &loc.disk {
        None => Ok(files
            .list(&loc.dir)?
            .into_iter()
            .map(|entry| Item {
                name: entry.name,
                is_dir: entry.is_dir,
                size: entry.size,
            })
            .collect()),
        Some(disk) => Ok(open_disk(files, &disk.image)?
            .list(&disk.dir)?
            .into_iter()
            .map(|entry| Item {
                name: entry.name,
                is_dir: entry.is_dir,
                size: entry.size,
            })
            .collect()),
    }
}

fn open_disk(files: &dyn FileStore, image: &str) -> io::Result<DskImage> {
    DskImage::open(files.read(image)?)
}

pub fn read_file(files: &dyn FileStore, loc: &Location, name: &str) -> io::Result<Vec<u8>> {
    match &loc.disk {
        None => files.read(&files::join(&loc.dir, name)),
        Some(disk) => open_disk(files, &disk.image)?.read(&files::join(&disk.dir, name)),
    }
}

/// Where copied files go: a root folder, or a DSK image loaded once and
/// written back by [`Target::finish`].
enum Target {
    Root(String),
    Disk {
        image_path: String,
        image: DskImage,
        dir: String,
        changed: bool,
    },
}

impl Target {
    fn open(files: &dyn FileStore, loc: &Location) -> io::Result<Self> {
        Ok(match &loc.disk {
            None => Target::Root(loc.dir.clone()),
            Some(disk) => Target::Disk {
                image_path: disk.image.clone(),
                image: open_disk(files, &disk.image)?,
                dir: disk.dir.clone(),
                changed: false,
            },
        })
    }

    /// The name a file called `name` gets here.
    fn stored_name(&self, name: &str) -> io::Result<String> {
        match self {
            Target::Root(_) => Ok(name.to_string()),
            Target::Disk { .. } => dos_name(name),
        }
    }

    fn exists(&mut self, files: &dyn FileStore, name: &str) -> bool {
        match self {
            Target::Root(dir) => {
                let path = files::join(dir, name);
                files.read(&path).is_ok() || files.is_dir(&path)
            }
            Target::Disk { image, dir, .. } => image
                .list(dir)
                .is_ok_and(|entries| entries.iter().any(|e| e.name.eq_ignore_ascii_case(name))),
        }
    }

    fn write(&mut self, files: &dyn FileStore, name: &str, data: &[u8]) -> io::Result<()> {
        match self {
            Target::Root(dir) => files.write(&files::join(dir, name), data),
            Target::Disk {
                image,
                dir,
                changed,
                ..
            } => {
                image.write(&files::join(dir, name), data)?;
                *changed = true;
                Ok(())
            }
        }
    }

    fn finish(self, files: &dyn FileStore) -> io::Result<()> {
        if let Target::Disk {
            image_path,
            image,
            changed: true,
            ..
        } = self
        {
            files.write(&image_path, image.bytes())?;
        }
        Ok(())
    }
}

/// Files under a root folder, as paths relative to it, deepest first last.
fn files_below(files: &dyn FileStore, dir: &str) -> io::Result<Vec<String>> {
    let mut out = Vec::new();
    for entry in files.list(dir)? {
        let path = files::join(dir, &entry.name);
        if entry.is_dir {
            for inner in files_below(files, &path)? {
                out.push(files::join(&entry.name, &inner));
            }
        } else {
            out.push(entry.name);
        }
    }
    Ok(out)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferKind {
    Copy,
    Move,
}

/// A planned copy or move of some items to another location.
#[derive(Clone, Debug)]
pub struct Transfer {
    pub kind: TransferKind,
    pub from: Location,
    pub to: Location,
    pub items: Vec<Item>,
    /// Target names that already exist and will be replaced.
    pub conflicts: Vec<String>,
}

/// Checks a transfer before it runs and lists the names it would replace.
pub fn plan_transfer(
    files: &dyn FileStore,
    kind: TransferKind,
    from: &Location,
    to: &Location,
    items: Vec<Item>,
) -> io::Result<Transfer> {
    if from == to {
        return Err(io::Error::other("source and target are the same folder"));
    }
    for item in &items {
        if item.is_dir && to.disk.is_some() {
            return Err(io::Error::other(format!(
                "{}: DSK images hold no folders",
                item.name
            )));
        }
        if item.is_dir && from.disk.is_some() {
            return Err(io::Error::other(format!(
                "{}: copying folders out of a DSK is not supported",
                item.name
            )));
        }
        if let (Some(src), None) = (from.root_path(&item.name), &to.disk)
            && item.is_dir
            && (to.dir == src || to.dir.starts_with(&format!("{src}/")))
        {
            return Err(io::Error::other(format!(
                "{}: cannot copy a folder into itself",
                item.name
            )));
        }
        if let (Some(src), Some(disk)) = (from.root_path(&item.name), &to.disk)
            && src == disk.image
        {
            return Err(io::Error::other("cannot copy a disk image into itself"));
        }
    }
    let mut target = Target::open(files, to)?;
    let mut conflicts = Vec::new();
    for item in &items {
        let name = target.stored_name(&item.name)?;
        if target.exists(files, &name) {
            conflicts.push(name);
        }
    }
    Ok(Transfer {
        kind,
        from: from.clone(),
        to: to.clone(),
        items,
        conflicts,
    })
}

/// Runs a planned transfer; returns the number of files written.
pub fn run_transfer(files: &dyn FileStore, transfer: &Transfer) -> io::Result<usize> {
    let mut target = Target::open(files, &transfer.to)?;
    let mut count = 0;
    let result = (|| {
        for item in &transfer.items {
            if item.is_dir {
                let src = files::join(&transfer.from.dir, &item.name);
                for inner in files_below(files, &src)? {
                    let data = files.read(&files::join(&src, &inner))?;
                    target.write(files, &files::join(&item.name, &inner), &data)?;
                    count += 1;
                }
                if let Target::Root(dir) = &target {
                    files.mkdir(&files::join(dir, &item.name))?;
                }
            } else {
                let data = read_file(files, &transfer.from, &item.name)?;
                let name = target.stored_name(&item.name)?;
                target.write(files, &name, &data)?;
                count += 1;
            }
        }
        Ok::<(), io::Error>(())
    })();
    target.finish(files)?;
    result?;
    if transfer.kind == TransferKind::Move {
        delete_items(files, &transfer.from, &transfer.items)?;
    }
    Ok(count)
}

/// Writes uploaded files into a location; returns the names they got.
pub fn import(
    files: &dyn FileStore,
    loc: &Location,
    uploads: &[(String, Vec<u8>)],
) -> io::Result<Vec<String>> {
    let mut target = Target::open(files, loc)?;
    let mut names = Vec::new();
    let result = (|| {
        for (name, data) in uploads {
            let name = target.stored_name(files::file_name(&files::normalize(name)?))?;
            target.write(files, &name, data)?;
            names.push(name);
        }
        Ok::<(), io::Error>(())
    })();
    target.finish(files)?;
    result.map(|()| names)
}

/// A zip archive of several files, for downloading them in one go.
pub fn zip_files(entries: &[(String, Vec<u8>)]) -> io::Result<Vec<u8>> {
    use std::io::Write;
    let mut archive = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, data) in entries {
        archive
            .start_file(name.as_str(), options)
            .map_err(io::Error::other)?;
        archive.write_all(data)?;
    }
    Ok(archive.finish().map_err(io::Error::other)?.into_inner())
}

fn delete_tree(files: &dyn FileStore, path: &str) -> io::Result<()> {
    if files.is_dir(path) {
        for entry in files.list(path)? {
            delete_tree(files, &files::join(path, &entry.name))?;
        }
    }
    files.delete(path)
}

pub fn delete_items(files: &dyn FileStore, loc: &Location, items: &[Item]) -> io::Result<()> {
    match &loc.disk {
        None => {
            for item in items {
                delete_tree(files, &files::join(&loc.dir, &item.name))?;
            }
            Ok(())
        }
        Some(disk) => {
            let mut image = open_disk(files, &disk.image)?;
            for item in items {
                image.delete(&files::join(&disk.dir, &item.name))?;
            }
            files.write(&disk.image, image.bytes())
        }
    }
}

pub fn rename_item(files: &dyn FileStore, loc: &Location, from: &str, to: &str) -> io::Result<()> {
    if to.is_empty() || to.contains(['/', '\\']) {
        return Err(io::Error::other("enter a name without folders"));
    }
    match &loc.disk {
        None => files.rename(&files::join(&loc.dir, from), &files::join(&loc.dir, to)),
        Some(disk) => {
            let mut image = open_disk(files, &disk.image)?;
            let to = dos_name(to)?;
            let data = image.read(&files::join(&disk.dir, from))?;
            if image.size_of(&files::join(&disk.dir, &to))?.is_some() {
                return Err(io::Error::from(io::ErrorKind::AlreadyExists));
            }
            image.write(&files::join(&disk.dir, &to), &data)?;
            image.delete(&files::join(&disk.dir, from))?;
            files.write(&disk.image, image.bytes())
        }
    }
}

pub fn make_folder(files: &dyn FileStore, loc: &Location, name: &str) -> io::Result<()> {
    if loc.disk.is_some() {
        return Err(io::Error::other("DSK images hold no folders"));
    }
    if name.is_empty() || name.contains(['/', '\\']) {
        return Err(io::Error::other("enter a name without folders"));
    }
    let path = files::join(&loc.dir, name);
    if files.is_dir(&path) || files.read(&path).is_ok() {
        return Err(io::Error::from(io::ErrorKind::AlreadyExists));
    }
    files.mkdir(&path)
}

/// Writes a new formatted disk image; returns its stored name.
pub fn new_disk(
    files: &dyn FileStore,
    loc: &Location,
    name: &str,
    geometry: DiskGeometry,
) -> io::Result<String> {
    if loc.disk.is_some() {
        return Err(io::Error::other("cannot create a disk inside a disk"));
    }
    let name = if name.to_ascii_lowercase().ends_with(".dsk") {
        name.to_string()
    } else {
        format!("{name}.dsk")
    };
    let path = files::join(&loc.dir, &name);
    if files.read(&path).is_ok() || files.is_dir(&path) {
        return Err(io::Error::from(io::ErrorKind::AlreadyExists));
    }
    files.write(&path, DskImage::new(geometry)?.bytes())?;
    Ok(name)
}

/// Whether `path` is, contains, or lies inside one of `busy` (root paths of
/// mounted drive folders and disk images).
pub fn touches_busy(path: &str, busy: &[String]) -> bool {
    busy.iter()
        .any(|busy| busy == path || path.is_empty() || busy.starts_with(&format!("{path}/")))
}

/// Text when the bytes look like text, else a hex dump.
pub fn preview(data: &[u8]) -> String {
    const LIMIT: usize = 64 * 1024;
    let data = &data[..data.len().min(LIMIT)];
    let printable = data
        .iter()
        .filter(|b| matches!(b, b'\n' | b'\r' | b'\t' | 0x20..=0x7E) || **b >= 0x80)
        .count();
    if !data.is_empty()
        && printable * 100 / data.len() >= 95
        && let Ok(text) = std::str::from_utf8(data)
    {
        return text.to_string();
    }
    let mut out = String::new();
    for (row, chunk) in data.chunks(16).enumerate() {
        out.push_str(&format!("{:06X}  ", row * 16));
        for byte in chunk {
            out.push_str(&format!("{byte:02X} "));
        }
        out.push_str(&"   ".repeat(16 - chunk.len()));
        out.push(' ');
        out.extend(chunk.iter().map(|b| {
            if (0x20..0x7F).contains(b) {
                *b as char
            } else {
                '.'
            }
        }));
        out.push('\n');
    }
    out
}

// ---------------------------------------------------------------------------
// UI

#[derive(Default)]
struct Panel {
    loc: Location,
    items: Vec<Item>,
    cursor: usize,
    marked: BTreeSet<String>,
    error: Option<String>,
    scroll_to_cursor: bool,
}

impl Panel {
    fn rows(&self) -> usize {
        self.items.len() + usize::from(!self.loc.is_top())
    }

    /// The item under the cursor; `None` on the `..` row.
    fn current(&self) -> Option<&Item> {
        let offset = usize::from(!self.loc.is_top());
        self.cursor
            .checked_sub(offset)
            .and_then(|i| self.items.get(i))
    }

    /// Marked items, or the item under the cursor when nothing is marked.
    fn selection(&self) -> Vec<Item> {
        if self.marked.is_empty() {
            self.current().cloned().into_iter().collect()
        } else {
            self.items
                .iter()
                .filter(|item| self.marked.contains(&item.name))
                .cloned()
                .collect()
        }
    }

    fn refresh(&mut self, files: &dyn FileStore) {
        match list(files, &self.loc) {
            Ok(items) => {
                self.items = items;
                self.error = None;
            }
            Err(err) => {
                self.items.clear();
                self.error = Some(err.to_string());
            }
        }
        self.marked
            .retain(|name| self.items.iter().any(|i| &i.name == name));
        self.cursor = self.cursor.min(self.rows().saturating_sub(1));
    }

    fn go(&mut self, files: &dyn FileStore, loc: Location) {
        let came_from = (loc == self.loc.parent()).then(|| match &self.loc.disk {
            Some(disk) if disk.dir.is_empty() => files::file_name(&disk.image).to_string(),
            Some(disk) => files::file_name(&disk.dir).to_string(),
            None => files::file_name(&self.loc.dir).to_string(),
        });
        self.loc = loc;
        self.marked.clear();
        self.cursor = 0;
        self.refresh(files);
        if let Some(name) = came_from
            && let Some(i) = self.items.iter().position(|item| item.name == name)
        {
            self.cursor = i + usize::from(!self.loc.is_top());
        }
        self.scroll_to_cursor = true;
    }

    fn enter(&mut self, files: &dyn FileStore) -> Option<Item> {
        if self.current().is_none() {
            if !self.loc.is_top() {
                let parent = self.loc.parent();
                self.go(files, parent);
            }
            return None;
        }
        let item = self.current().cloned()?;
        if item.is_dir {
            let child = self.loc.child(&item.name);
            self.go(files, child);
            None
        } else if item.is_disk_image() && self.loc.disk.is_none() {
            let disk = Location {
                dir: self.loc.dir.clone(),
                disk: Some(DiskLocation {
                    image: files::join(&self.loc.dir, &item.name),
                    dir: String::new(),
                }),
            };
            self.go(files, disk);
            None
        } else {
            Some(item)
        }
    }
}

enum Dialog {
    Confirm {
        text: String,
        action: PendingAction,
    },
    Input {
        title: String,
        value: String,
        action: InputAction,
    },
    View {
        title: String,
        text: String,
    },
}

enum PendingAction {
    Transfer(Transfer),
    Delete(Location, Vec<Item>),
}

#[derive(Clone)]
enum InputAction {
    MakeFolder,
    Rename(String),
    NewDisk(DiskGeometry),
}

/// Requests the app carries out for the file manager.
pub enum Request {
    /// Pick host files and write them into this root folder (or disk).
    Upload(Location),
    /// Hand these files to the user (browser download or native save).
    Download(Vec<(String, Vec<u8>)>),
}

pub struct FileManager {
    pub open: bool,
    panels: [Panel; 2],
    active: usize,
    dialog: Option<Dialog>,
    status: Option<String>,
    initialized: bool,
    last_refresh: f64,
    /// Commands from browser key events (see [`FileManager::web_key`]).
    web_commands: Vec<Command>,
    web_shift: bool,
    web_confirm: bool,
}

impl Default for FileManager {
    fn default() -> Self {
        Self {
            open: false,
            panels: [Panel::default(), Panel::default()],
            active: 0,
            dialog: None,
            status: None,
            initialized: false,
            last_refresh: 0.0,
            web_commands: Vec::new(),
            web_shift: false,
            web_confirm: false,
        }
    }
}

impl FileManager {
    /// Opens the window; the first time, the left panel shows `left` and the
    /// right one the root.
    pub fn show_at(&mut self, files: &dyn FileStore, left: &str) {
        self.open = true;
        if !self.initialized {
            self.initialized = true;
            self.panels[0].go(files, Location::root_dir(left));
            self.panels[1].go(files, Location::root_dir(""));
        } else {
            self.refresh(files);
        }
    }

    /// A key from the browser's keyboard queue (`KeyboardEvent.keyCode`
    /// values). The full web build delivers keys on the canvas there rather
    /// than to egui.
    pub fn web_key(&mut self, code: u32, pressed: bool) {
        if code == 16 {
            self.web_shift = pressed;
            return;
        }
        if !pressed {
            return;
        }
        let command = match code {
            38 => Command::Move_(-1),
            40 => Command::Move_(1),
            33 => Command::Move_(-15),
            34 => Command::Move_(15),
            36 => Command::Move_(-100_000),
            35 => Command::Move_(100_000),
            13 => Command::Enter,
            8 => Command::Up,
            9 => Command::SwitchPanel,
            45 | 32 => Command::Mark,
            114 => Command::View,
            116 => Command::Copy,
            117 if self.web_shift => Command::Rename,
            117 => Command::Move,
            118 => Command::MakeFolder,
            119 | 46 => Command::Delete,
            27 => Command::Close,
            _ => return,
        };
        match (&self.dialog, command) {
            (None, _) => self.web_commands.push(command),
            (Some(_), Command::Close) => self.dialog = None,
            (Some(Dialog::Confirm { .. }), Command::Enter) => self.web_confirm = true,
            _ => {}
        }
    }

    pub fn refresh(&mut self, files: &dyn FileStore) {
        for panel in &mut self.panels {
            panel.refresh(files);
        }
    }

    pub fn set_status(&mut self, status: String) {
        self.status = Some(status);
    }

    /// Draws the window. `busy` lists root paths that must not be deleted,
    /// moved, or written (mounted drive folders and disk images).
    pub fn draw(
        &mut self,
        ctx: &egui::Context,
        files: &Arc<dyn FileStore>,
        busy: &[String],
    ) -> Vec<Request> {
        let mut requests = Vec::new();
        if !self.open {
            return requests;
        }
        let files = files.as_ref();
        // Pick up files the TVC or the editors wrote meanwhile.
        let now = ctx.input(|i| i.time);
        if now - self.last_refresh > 1.0 && self.dialog.is_none() {
            self.last_refresh = now;
            self.refresh(files);
        }
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
        let mut open = self.open;
        egui::Window::new("File Manager")
            .open(&mut open)
            .default_size([760.0, 460.0])
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                if self.dialog.is_none() {
                    // The web build gets keys from the browser queue instead.
                    #[cfg(not(target_arch = "wasm32"))]
                    self.handle_keys(ui.ctx(), files, busy, &mut requests);
                    for command in std::mem::take(&mut self.web_commands) {
                        self.run(command, files, busy, &mut requests);
                    }
                }
                // A dialog owns the input until it closes.
                let idle = self.dialog.is_none();
                ui.add_enabled_ui(idle, |ui| {
                    self.draw_panels(ui, files);
                    ui.separator();
                    self.draw_buttons(ui, files, busy, &mut requests);
                });
                if let Some(status) = &self.status {
                    ui.label(status);
                }
            });
        self.draw_dialog(ctx, files);
        if !open {
            self.open = false;
            self.dialog = None;
        }
        requests
    }

    fn draw_panels(&mut self, ui: &mut egui::Ui, files: &dyn FileStore) {
        // Leave room for the panel headers, an error line, the button row
        // (which may wrap), and the status line, so the panels never push the
        // window to grow.
        let row = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
        let height = (ui.available_height() - 6.0 * row - 16.0).max(120.0);
        ui.columns(2, |columns| {
            for (index, column) in columns.iter_mut().enumerate() {
                let active = index == self.active;
                if let Some(enter) = draw_panel(column, &mut self.panels[index], active, height) {
                    self.active = index;
                    if enter {
                        let panel = &mut self.panels[index];
                        if let Some(item) = panel.enter(files) {
                            self.view(files, index, &item);
                        }
                    }
                }
            }
        });
    }

    fn draw_buttons(
        &mut self,
        ui: &mut egui::Ui,
        files: &dyn FileStore,
        busy: &[String],
        requests: &mut Vec<Request>,
    ) {
        ui.horizontal_wrapped(|ui| {
            let buttons: [(&str, Command); 9] = [
                ("F3 View", Command::View),
                ("F5 Copy", Command::Copy),
                ("F6 Move", Command::Move),
                ("Shift+F6 Rename", Command::Rename),
                ("F7 Folder", Command::MakeFolder),
                ("F8 Delete", Command::Delete),
                ("New DSK", Command::NewDisk),
                ("Upload", Command::Upload),
                ("Download", Command::Download),
            ];
            for (label, command) in buttons {
                let button = ui.button(label);
                if button.clicked() {
                    // Keep the keyboard for the panels.
                    button.surrender_focus();
                    self.run(command, files, busy, requests);
                }
            }
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn handle_keys(
        &mut self,
        ctx: &egui::Context,
        files: &dyn FileStore,
        busy: &[String],
        requests: &mut Vec<Request>,
    ) {
        use egui::{Key, Modifiers};
        if ctx.wants_keyboard_input() {
            return;
        }
        let mut commands = Vec::new();
        ctx.input_mut(|input| {
            let mut take = |modifiers, key, command| {
                if input.consume_key(modifiers, key) {
                    commands.push(command);
                }
            };
            take(Modifiers::NONE, Key::ArrowUp, Command::Move_(-1));
            take(Modifiers::NONE, Key::ArrowDown, Command::Move_(1));
            take(Modifiers::NONE, Key::PageUp, Command::Move_(-15));
            take(Modifiers::NONE, Key::PageDown, Command::Move_(15));
            take(Modifiers::NONE, Key::Home, Command::Move_(-100_000));
            take(Modifiers::NONE, Key::End, Command::Move_(100_000));
            take(Modifiers::NONE, Key::Enter, Command::Enter);
            take(Modifiers::NONE, Key::Backspace, Command::Up);
            take(Modifiers::NONE, Key::Tab, Command::SwitchPanel);
            take(Modifiers::NONE, Key::Insert, Command::Mark);
            take(Modifiers::NONE, Key::Space, Command::Mark);
            take(Modifiers::NONE, Key::F3, Command::View);
            take(Modifiers::NONE, Key::F5, Command::Copy);
            take(Modifiers::SHIFT, Key::F6, Command::Rename);
            take(Modifiers::NONE, Key::F6, Command::Move);
            take(Modifiers::NONE, Key::F7, Command::MakeFolder);
            take(Modifiers::NONE, Key::F8, Command::Delete);
            take(Modifiers::NONE, Key::Delete, Command::Delete);
            take(Modifiers::NONE, Key::Escape, Command::Close);
        });
        for command in commands {
            self.run(command, files, busy, requests);
        }
    }

    fn run(
        &mut self,
        command: Command,
        files: &dyn FileStore,
        busy: &[String],
        requests: &mut Vec<Request>,
    ) {
        let active = self.active;
        match command {
            Command::Move_(delta) => {
                let panel = &mut self.panels[active];
                let last = panel.rows().saturating_sub(1) as i64;
                panel.cursor = (panel.cursor as i64 + delta).clamp(0, last) as usize;
                panel.scroll_to_cursor = true;
            }
            Command::Enter => {
                if let Some(item) = self.panels[active].enter(files) {
                    self.view(files, active, &item);
                }
            }
            Command::Up => {
                let panel = &mut self.panels[active];
                if !panel.loc.is_top() {
                    let parent = panel.loc.parent();
                    panel.go(files, parent);
                }
            }
            Command::SwitchPanel => self.active = 1 - active,
            Command::Mark => {
                let panel = &mut self.panels[active];
                if let Some(name) = panel.current().map(|i| i.name.clone())
                    && !panel.marked.remove(&name)
                {
                    panel.marked.insert(name);
                }
                panel.cursor = (panel.cursor + 1).min(panel.rows().saturating_sub(1));
                panel.scroll_to_cursor = true;
            }
            Command::View => {
                if let Some(item) = self.panels[active].current().cloned()
                    && !item.is_dir
                {
                    self.view(files, active, &item);
                }
            }
            Command::Copy | Command::Move => {
                let kind = if command == Command::Copy {
                    TransferKind::Copy
                } else {
                    TransferKind::Move
                };
                self.start_transfer(files, busy, kind);
            }
            Command::Rename => {
                let panel = &self.panels[active];
                if let Some(item) = panel.current() {
                    if let Some(path) = panel.loc.root_path(&item.name)
                        && touches_busy(&path, busy)
                    {
                        self.status = Some(format!("{}: in use by a drive", item.name));
                        return;
                    }
                    self.dialog = Some(Dialog::Input {
                        title: format!("Rename {}", item.name),
                        value: item.name.clone(),
                        action: InputAction::Rename(item.name.clone()),
                    });
                }
            }
            Command::MakeFolder => {
                self.dialog = Some(Dialog::Input {
                    title: "New folder".to_string(),
                    value: String::new(),
                    action: InputAction::MakeFolder,
                });
            }
            Command::NewDisk => {
                self.dialog = Some(Dialog::Input {
                    title: "New 720K VT-DOS disk".to_string(),
                    value: "new.dsk".to_string(),
                    action: InputAction::NewDisk(DiskGeometry::TVC_720K),
                });
            }
            Command::Delete => {
                let panel = &self.panels[active];
                let items = panel.selection();
                if items.is_empty() {
                    return;
                }
                if let Some(blocked) = self.blocked(&panel.loc, &items, busy) {
                    self.status = Some(blocked);
                    return;
                }
                let text = if items.len() == 1 {
                    format!("Delete {}?", items[0].name)
                } else {
                    format!("Delete {} items?", items.len())
                };
                self.dialog = Some(Dialog::Confirm {
                    text,
                    action: PendingAction::Delete(panel.loc.clone(), items),
                });
            }
            Command::Upload => {
                let loc = self.panels[active].loc.clone();
                if self.blocked_target(&loc, busy) {
                    self.status = Some("That disk image is mounted in a drive".to_string());
                    return;
                }
                requests.push(Request::Upload(loc));
            }
            Command::Download => {
                let panel = &self.panels[active];
                let mut out = Vec::new();
                for item in panel.selection().into_iter().filter(|i| !i.is_dir) {
                    match read_file(files, &panel.loc, &item.name) {
                        Ok(data) => out.push((item.name, data)),
                        Err(err) => self.status = Some(format!("{}: {err}", item.name)),
                    }
                }
                if !out.is_empty() {
                    requests.push(Request::Download(out));
                }
            }
            Command::Close => self.open = false,
        }
    }

    fn blocked(&self, loc: &Location, items: &[Item], busy: &[String]) -> Option<String> {
        if self.blocked_target(loc, busy) {
            return Some("That disk image is mounted in a drive".to_string());
        }
        items.iter().find_map(|item| {
            let path = loc.root_path(&item.name)?;
            touches_busy(&path, busy).then(|| format!("{}: in use by a drive", item.name))
        })
    }

    fn blocked_target(&self, loc: &Location, busy: &[String]) -> bool {
        loc.disk
            .as_ref()
            .is_some_and(|disk| busy.contains(&disk.image))
    }

    fn start_transfer(&mut self, files: &dyn FileStore, busy: &[String], kind: TransferKind) {
        let from = self.panels[self.active].loc.clone();
        let to = self.panels[1 - self.active].loc.clone();
        let items = self.panels[self.active].selection();
        if items.is_empty() {
            return;
        }
        if kind == TransferKind::Move
            && let Some(blocked) = self.blocked(&from, &items, busy)
        {
            self.status = Some(blocked);
            return;
        }
        if self.blocked_target(&to, busy) {
            self.status = Some("The target disk image is mounted in a drive".to_string());
            return;
        }
        match plan_transfer(files, kind, &from, &to, items) {
            Ok(transfer) if transfer.conflicts.is_empty() => self.finish_transfer(files, transfer),
            Ok(transfer) => {
                let text = format!("Replace {}?", transfer.conflicts.join(", "));
                self.dialog = Some(Dialog::Confirm {
                    text,
                    action: PendingAction::Transfer(transfer),
                });
            }
            Err(err) => self.status = Some(err.to_string()),
        }
    }

    fn finish_transfer(&mut self, files: &dyn FileStore, transfer: Transfer) {
        let verb = match transfer.kind {
            TransferKind::Copy => "Copied",
            TransferKind::Move => "Moved",
        };
        self.status = Some(match run_transfer(files, &transfer) {
            Ok(count) => format!("{verb} {count} file(s) to {}", transfer.to.label()),
            Err(err) => format!("{verb} with an error: {err}"),
        });
        self.panels[self.active].marked.clear();
        self.refresh(files);
    }

    fn view(&mut self, files: &dyn FileStore, panel: usize, item: &Item) {
        match read_file(files, &self.panels[panel].loc, &item.name) {
            Ok(data) => {
                self.dialog = Some(Dialog::View {
                    title: format!("{} ({} bytes)", item.name, data.len()),
                    text: preview(&data),
                });
            }
            Err(err) => self.status = Some(format!("{}: {err}", item.name)),
        }
    }

    fn draw_dialog(&mut self, ctx: &egui::Context, files: &dyn FileStore) {
        let Some(dialog) = self.dialog.as_mut() else {
            return;
        };
        let mut close = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let mut confirmed = std::mem::take(&mut self.web_confirm);
        match dialog {
            Dialog::Confirm { text, .. } => {
                egui::Window::new("Confirm")
                    .collapsible(false)
                    .resizable(false)
                    .order(egui::Order::Foreground)
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.label(text.as_str());
                        ui.horizontal(|ui| {
                            let yes = ui.button("Yes");
                            yes.request_focus();
                            confirmed = yes.clicked();
                            close |= ui.button("No").clicked();
                        });
                    });
            }
            Dialog::Input { title, value, .. } => {
                egui::Window::new(title.as_str())
                    .collapsible(false)
                    .resizable(false)
                    .order(egui::Order::Foreground)
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        let edit = ui.text_edit_singleline(value);
                        // Enter makes the field give up focus; seeing it is
                        // enough, so focus is only taken while not confirming.
                        confirmed = ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if !confirmed && !edit.has_focus() {
                            edit.request_focus();
                        }
                        ui.horizontal(|ui| {
                            confirmed |= ui.button("OK").clicked();
                            close |= ui.button("Cancel").clicked();
                        });
                    });
            }
            Dialog::View { title, text } => {
                let mut open = true;
                egui::Window::new(title.as_str())
                    .open(&mut open)
                    .order(egui::Order::Foreground)
                    .default_size([620.0, 420.0])
                    .show(ctx, |ui| {
                        egui::ScrollArea::both().show(ui, |ui| {
                            ui.add(
                                egui::Label::new(egui::RichText::new(text.as_str()).monospace())
                                    .extend(),
                            );
                        });
                    });
                close |= !open;
            }
        }
        if confirmed {
            let dialog = self.dialog.take();
            self.apply(files, dialog);
        } else if close {
            self.dialog = None;
        }
    }

    fn apply(&mut self, files: &dyn FileStore, dialog: Option<Dialog>) {
        let loc = self.panels[self.active].loc.clone();
        let result = match dialog {
            Some(Dialog::Confirm {
                action: PendingAction::Transfer(transfer),
                ..
            }) => {
                self.finish_transfer(files, transfer);
                return;
            }
            Some(Dialog::Confirm {
                action: PendingAction::Delete(loc, items),
                ..
            }) => delete_items(files, &loc, &items)
                .map(|()| format!("Deleted {} item(s)", items.len())),
            Some(Dialog::Input { value, action, .. }) => {
                let value = value.trim().to_string();
                match action {
                    InputAction::MakeFolder => {
                        make_folder(files, &loc, &value).map(|()| format!("Created {value}"))
                    }
                    InputAction::Rename(from) => rename_item(files, &loc, &from, &value)
                        .map(|()| format!("Renamed {from} to {value}")),
                    InputAction::NewDisk(geometry) => new_disk(files, &loc, &value, geometry)
                        .map(|name| format!("Created {name}")),
                }
            }
            _ => return,
        };
        self.status = Some(result.unwrap_or_else(|err| err.to_string()));
        self.panels[self.active].marked.clear();
        self.refresh(files);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Command {
    Move_(i64),
    Enter,
    Up,
    SwitchPanel,
    Mark,
    View,
    Copy,
    Move,
    Rename,
    MakeFolder,
    NewDisk,
    Delete,
    Upload,
    Download,
    Close,
}

/// Draws one panel. Returns `Some(enter)` when it was clicked (`enter` for a
/// double click).
fn draw_panel(ui: &mut egui::Ui, panel: &mut Panel, active: bool, height: f32) -> Option<bool> {
    let mut clicked = None;
    let header = egui::RichText::new(panel.loc.label()).monospace();
    ui.label(if active { header.strong() } else { header });
    if let Some(err) = &panel.error {
        ui.colored_label(ui.visuals().error_fg_color, err);
    }
    let row_height = ui.text_style_height(&egui::TextStyle::Monospace) + 4.0;
    let mut rows: Vec<(String, String, bool, bool)> = Vec::new();
    if !panel.loc.is_top() {
        rows.push(("..".to_string(), String::new(), true, false));
    }
    for item in &panel.items {
        let size = if item.is_dir {
            "<DIR>".to_string()
        } else {
            item.size.to_string()
        };
        let name = if item.is_dir {
            format!("{}/", item.name)
        } else {
            item.name.clone()
        };
        rows.push((name, size, item.is_dir, panel.marked.contains(&item.name)));
    }
    let scroll_to = std::mem::take(&mut panel.scroll_to_cursor);
    egui::Frame::group(ui.style()).show(ui, |ui| {
        egui::ScrollArea::vertical()
            .id_salt(ui.id().with("rows"))
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let visuals = ui.visuals().clone();
                for (index, (name, size, is_dir, marked)) in rows.into_iter().enumerate() {
                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), row_height),
                        // Not focusable: egui would otherwise take Enter and
                        // the arrow keys for focus navigation.
                        egui::Sense::CLICK,
                    );
                    if index == panel.cursor {
                        let fill = if active {
                            visuals.selection.bg_fill
                        } else {
                            visuals.widgets.inactive.bg_fill
                        };
                        ui.painter().rect_filled(rect, 2.0, fill);
                        if scroll_to {
                            ui.scroll_to_rect(rect, None);
                        }
                    }
                    let color = if marked {
                        visuals.warn_fg_color
                    } else if is_dir {
                        visuals.strong_text_color()
                    } else {
                        visuals.text_color()
                    };
                    let font = egui::FontId::monospace(row_height - 4.0);
                    ui.painter().text(
                        rect.left_center() + egui::vec2(4.0, 0.0),
                        egui::Align2::LEFT_CENTER,
                        name,
                        font.clone(),
                        color,
                    );
                    ui.painter().text(
                        rect.right_center() - egui::vec2(4.0, 0.0),
                        egui::Align2::RIGHT_CENTER,
                        size,
                        font,
                        color,
                    );
                    if response.clicked() || response.double_clicked() {
                        panel.cursor = index;
                        clicked = Some(response.double_clicked());
                    }
                }
            });
    });
    clicked
}

#[cfg(test)]
#[path = "file_manager_tests.rs"]
mod tests;
