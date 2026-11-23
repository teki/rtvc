//! IDE A: and IDE B: panes: a file selector over a host file drive's folder,
//! a text editor with line numbers and highlighting, and Run and Build.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

use eframe::egui::{self, Color32, FontId, Key, Modifiers, text::LayoutJob};
use serde::{Deserialize, Serialize};

use crate::emu::Emu;
use crate::files::{self, FileStore};
use crate::studio::{self, BuildError, SourceKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Drive {
    A,
    B,
}

impl Drive {
    pub const ALL: [Drive; 2] = [Drive::A, Drive::B];

    pub fn index(self) -> usize {
        match self {
            Drive::A => 0,
            Drive::B => 1,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Drive::A => "A:",
            Drive::B => "B:",
        }
    }

    /// The editor widget's id, for moving keyboard focus to it.
    pub fn editor_id(self) -> egui::Id {
        egui::Id::new(("rtvc_ide_editor", self))
    }
}

/// What a pane asks the app to do after drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdeAction {
    /// A program was started: give the Screen the keyboard.
    Ran,
}

struct Buffer {
    text: String,
    saved: String,
}

impl Buffer {
    fn dirty(&self) -> bool {
        self.text != self.saved
    }
}

#[derive(Default)]
struct Pane {
    /// The drive mount `dir` was taken from; a new mount resets the pane.
    mount: Option<String>,
    dir: String,
    file: Option<String>,
    /// Text shown for a binary file: `(path, text)`.
    info: Option<(String, String)>,
    error: Option<BuildError>,
    status: String,
    new_name: Option<String>,
    goto_line: Option<usize>,
    cursor: (usize, usize),
    /// A file to open once the pane knows its drive (restored settings).
    pending_open: Option<String>,
}

/// Where a pane's files live: the root folder, or on native an absolute
/// drive mount outside it.
struct Place {
    store: Arc<dyn FileStore>,
    /// Distinguishes buffers of different stores; empty for the root.
    key: String,
    /// The drive's folder inside `store`.
    dir: String,
}

impl Place {
    fn of(emu: &Emu, drive: Drive) -> Self {
        if let Some(dir) = emu.drive_root_path(drive.index()) {
            return Self {
                store: emu.files().clone(),
                key: String::new(),
                dir,
            };
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let host = emu.drive_host_dir(drive.index());
            Self {
                key: host.display().to_string(),
                store: Arc::new(crate::files::RootDir::new(host)),
                dir: String::new(),
            }
        }
        #[cfg(target_arch = "wasm32")]
        Self {
            store: emu.files().clone(),
            key: String::new(),
            dir: drive.label()[..1].to_string(),
        }
    }

    fn buffer_key(&self, path: &str) -> String {
        format!("{}|{path}", self.key)
    }
}

/// Renumber's start and step, shared by both panes.
struct RenumberSettings {
    start: u16,
    step: u16,
}

impl Default for RenumberSettings {
    fn default() -> Self {
        Self {
            start: 10,
            step: 10,
        }
    }
}

#[derive(Default)]
pub struct Ide {
    panes: [Pane; 2],
    buffers: BTreeMap<String, Buffer>,
    renumber: RenumberSettings,
    files_changed: bool,
}

impl Ide {
    /// Whether any open file has unsaved changes.
    pub fn has_unsaved(&self) -> bool {
        self.buffers.values().any(Buffer::dirty)
    }

    /// The file open in each pane, for the settings.
    pub fn open_files(&self) -> [Option<String>; 2] {
        std::array::from_fn(|index| {
            let pane = &self.panes[index];
            pane.file.clone().or_else(|| pane.pending_open.clone())
        })
    }

    /// Reopens files from the settings when the panes are first drawn.
    pub fn restore_files(&mut self, files: [Option<String>; 2]) {
        for (pane, file) in self.panes.iter_mut().zip(files) {
            pane.pending_open = file;
        }
    }

    /// Whether a pane opened another file since the last call.
    pub fn take_files_changed(&mut self) -> bool {
        std::mem::take(&mut self.files_changed)
    }

    /// Draws the pane for `drive`; Run and Build act on `emu`.
    pub fn pane_ui(&mut self, ui: &mut egui::Ui, drive: Drive, emu: &mut Emu) -> Option<IdeAction> {
        let place = Place::of(emu, drive);
        let mount = format!("{}|{}", place.key, place.dir);
        let pane = &mut self.panes[drive.index()];
        if pane.mount.as_deref() != Some(mount.as_str()) {
            let pending = pane.pending_open.take();
            let first = pane.mount.is_none();
            *pane = Pane {
                mount: Some(mount),
                dir: place.dir.clone(),
                ..Pane::default()
            };
            if !first {
                self.files_changed = true;
            }
            if let Some(path) = pending
                && place.store.read(&path).is_ok()
            {
                self.panes[drive.index()].dir = files::parent(&path).to_string();
                self.open(drive, &place, path);
            }
        }

        let editor_focused = ui.memory(|m| m.has_focus(drive.editor_id()));
        let mut command = None;
        if editor_focused {
            command = ui.input_mut(|input| {
                let mut take = |modifiers, key| input.consume_key(modifiers, key);
                if take(Modifiers::COMMAND, Key::S) {
                    Some(Command::Save)
                } else if take(Modifiers::COMMAND | Modifiers::SHIFT, Key::R) {
                    Some(Command::Run { reset: false })
                } else if take(Modifiers::COMMAND, Key::R) || take(Modifiers::COMMAND, Key::Enter) {
                    Some(Command::Run { reset: true })
                } else if take(Modifiers::COMMAND, Key::B) {
                    Some(Command::Build)
                } else {
                    None
                }
            });
        }

        ui.horizontal(|ui| {
            if let Some(chosen) = self.file_selector(ui, drive, &place) {
                self.open(drive, &place, chosen);
            }
            if ui.button("New").clicked() {
                self.panes[drive.index()].new_name = Some(String::new());
            }
            let has_text = self.current_buffer(drive, &place).is_some();
            if ui.add_enabled(has_text, egui::Button::new("Save")).clicked() {
                command = Some(Command::Save);
            }
            ui.separator();
            let buildable = self.panes[drive.index()]
                .file
                .as_deref()
                .is_some_and(|path| SourceKind::of(path).buildable());
            let run = ui
                .add_enabled(buildable, egui::Button::new("Run"))
                .on_hover_text(format!(
                    "Start from a clean BASIC 1.2 machine ({}). Shift-click: run in the current machine ({}).",
                    run_shortcut(),
                    run_no_reset_shortcut()
                ));
            if run.clicked() {
                let reset = !ui.input(|input| input.modifiers.shift);
                command = Some(Command::Run { reset });
            }
            if ui
                .add_enabled(buildable, egui::Button::new("Build"))
                .on_hover_text("Write the .cas (and .toml for ASM) beside the source (Ctrl+B)")
                .clicked()
            {
                command = Some(Command::Build);
            }
            let basic = has_text
                && self.panes[drive.index()]
                    .file
                    .as_deref()
                    .is_some_and(|path| SourceKind::of(path) == SourceKind::Basic);
            ui.add_enabled_ui(basic, |ui| {
                ui.menu_button("...", |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Start");
                        ui.add(egui::DragValue::new(&mut self.renumber.start).range(1..=9999));
                        ui.label("Step");
                        ui.add(egui::DragValue::new(&mut self.renumber.step).range(1..=1000));
                    });
                    if ui
                        .button("Renumber")
                        .on_hover_text("Renumber the lines and fix GOTO, GOSUB, THEN, ELSE and RESTORE targets")
                        .clicked()
                    {
                        self.renumber_current(drive, &place);
                        ui.close();
                    }
                });
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let pane = &self.panes[drive.index()];
                let folder = if place.key.is_empty() {
                    format!("/{}", pane.dir)
                } else {
                    format!("{}/{}", place.key, pane.dir)
                };
                ui.weak(format!("{} {folder}", drive.label()));
                if let Some(path) = &pane.file {
                    ui.weak(SourceKind::of(path).label());
                    if self.current_buffer(drive, &place).is_some() {
                        ui.weak(format!("{}:{}", pane.cursor.0, pane.cursor.1));
                    }
                }
            });
        });

        self.new_file_row(ui, drive, &place);

        self.message_row(ui, drive);
        self.editor(ui, drive, &place);
        // After the editor, so text typed in the same frame is saved too.
        command.and_then(|command| self.run_command(drive, &place, emu, command))
    }

    fn current_buffer(&self, drive: Drive, place: &Place) -> Option<&Buffer> {
        let path = self.panes[drive.index()].file.as_deref()?;
        self.buffers.get(&place.buffer_key(path))
    }

    /// The file selector: files and folders of the pane's folder. Returns a
    /// chosen file; folders are entered in place.
    fn file_selector(&mut self, ui: &mut egui::Ui, drive: Drive, place: &Place) -> Option<String> {
        let pane = &self.panes[drive.index()];
        let mut selected = pane
            .file
            .as_deref()
            .map_or("(no file)".to_string(), |path| {
                files::file_name(path).to_string()
            });
        if self.current_buffer(drive, place).is_some_and(Buffer::dirty) {
            selected.push_str(" *");
        }
        let mut chosen = None;
        let mut enter = None;
        egui::ComboBox::from_id_salt(("rtvc_ide_files", drive))
            .selected_text(selected)
            .width(180.0)
            .height(400.0)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show_ui(ui, |ui| {
                let dir = &self.panes[drive.index()].dir;
                if !dir.is_empty() && ui.selectable_label(false, "..").clicked() {
                    enter = Some(files::parent(dir).to_string());
                }
                match place.store.list(dir) {
                    Ok(entries) => {
                        for entry in entries {
                            let path = files::join(dir, &entry.name);
                            if entry.is_dir {
                                if ui
                                    .selectable_label(false, format!("{}/", entry.name))
                                    .clicked()
                                {
                                    enter = Some(path);
                                }
                                continue;
                            }
                            let current = self.panes[drive.index()].file.as_deref() == Some(&path);
                            let mut label = entry.name.clone();
                            if self
                                .buffers
                                .get(&place.buffer_key(&path))
                                .is_some_and(Buffer::dirty)
                            {
                                label.push_str(" *");
                            }
                            if ui.selectable_label(current, label).clicked() {
                                chosen = Some(path);
                                ui.close();
                            }
                        }
                    }
                    Err(err) => {
                        ui.label(format!("Cannot list the folder: {err}"));
                    }
                }
            });
        if let Some(dir) = enter {
            self.panes[drive.index()].dir = dir;
        }
        chosen
    }

    fn open(&mut self, drive: Drive, place: &Place, path: String) {
        let key = place.buffer_key(&path);
        let pane = &mut self.panes[drive.index()];
        pane.info = None;
        pane.error = None;
        pane.status.clear();
        pane.cursor = (1, 1);
        if SourceKind::of(&path) == SourceKind::Binary {
            let text = match place.store.read(&path) {
                Ok(bytes) => binary_info(&path, &bytes),
                Err(err) => format!("Cannot read {path}: {err}"),
            };
            pane.info = Some((path.clone(), text));
        } else if !self.buffers.get(&key).is_some_and(Buffer::dirty) {
            // Reload unchanged files: the TVC or the file manager may have
            // written them.
            match place.store.read(&path) {
                Ok(bytes) => {
                    let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
                    self.buffers.insert(
                        key,
                        Buffer {
                            saved: text.clone(),
                            text,
                        },
                    );
                }
                Err(err) => pane.status = format!("Cannot read {path}: {err}"),
            }
        }
        pane.file = Some(path);
        self.files_changed = true;
    }

    fn new_file_row(&mut self, ui: &mut egui::Ui, drive: Drive, place: &Place) {
        let Some(name) = self.panes[drive.index()].new_name.as_mut() else {
            return;
        };
        let mut create = false;
        let mut cancel = false;
        ui.horizontal(|ui| {
            ui.label("New file:");
            let response = ui.add(
                egui::TextEdit::singleline(name)
                    .hint_text("game.bas, game.asm")
                    .desired_width(180.0),
            );
            if !response.has_focus() && !response.lost_focus() {
                response.request_focus();
            }
            // Consume Enter, or the editor focused below would get it too.
            create = ui.button("Create").clicked()
                || (response.lost_focus()
                    && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)));
            cancel = ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(Key::Escape));
        });
        if cancel {
            self.panes[drive.index()].new_name = None;
            return;
        }
        if !create {
            return;
        }
        let name = name.trim().to_string();
        let pane = &mut self.panes[drive.index()];
        let path = files::join(&pane.dir, &name);
        let result = if name.is_empty() || name.contains('/') || files::normalize(&path).is_err() {
            Err(format!("{name:?} is not a file name"))
        } else if place.store.read(&path).is_ok() {
            Err(format!("{name} already exists"))
        } else {
            place
                .store
                .write(&path, b"")
                .map_err(|err| format!("Cannot create {name}: {err}"))
        };
        match result {
            Ok(()) => {
                pane.new_name = None;
                self.open(drive, place, path);
                ui.memory_mut(|m| m.request_focus(drive.editor_id()));
            }
            Err(err) => pane.status = err,
        }
    }

    /// Renumbers the pane's BASIC buffer in place; the file stays unsaved.
    fn renumber_current(&mut self, drive: Drive, place: &Place) {
        let pane = &mut self.panes[drive.index()];
        let Some(path) = pane.file.clone() else {
            return;
        };
        let Some(buffer) = self.buffers.get_mut(&place.buffer_key(&path)) else {
            return;
        };
        let settings = &self.renumber;
        match crate::basic::renumber(&buffer.text, settings.start, settings.step) {
            Ok(out) => {
                let lines = out.source.lines().count();
                buffer.text = out.source;
                pane.error = None;
                pane.status = match out.missing.first() {
                    None => format!("Renumbered {lines} lines"),
                    Some((line, target)) => format!(
                        "Renumbered {lines} lines; {} jump(s) to missing lines left as they were (first: {target} on line {line})",
                        out.missing.len()
                    ),
                };
            }
            Err(err) => {
                pane.status.clear();
                pane.goto_line = err.line;
                pane.error = Some(BuildError {
                    file: path,
                    line: err.line,
                    message: err.message,
                });
            }
        }
    }

    fn save(&mut self, drive: Drive, place: &Place) -> Result<(), String> {
        let pane = &self.panes[drive.index()];
        let Some(path) = pane.file.clone() else {
            return Err("No file is open".to_string());
        };
        let Some(buffer) = self.buffers.get_mut(&place.buffer_key(&path)) else {
            return Err(format!("{} is not a text file", files::file_name(&path)));
        };
        if buffer.dirty() {
            place
                .store
                .write(&path, buffer.text.as_bytes())
                .map_err(|err| format!("Cannot save {path}: {err}"))?;
            buffer.saved = buffer.text.clone();
        }
        Ok(())
    }

    fn run_command(
        &mut self,
        drive: Drive,
        place: &Place,
        emu: &mut Emu,
        command: Command,
    ) -> Option<IdeAction> {
        if let Err(err) = self.save(drive, place) {
            self.panes[drive.index()].status = err;
            return None;
        }
        let path = self.panes[drive.index()].file.clone()?;
        let name = files::file_name(&path).to_string();
        if command == Command::Save {
            self.panes[drive.index()].status = format!("Saved {name}");
            return None;
        }
        let text = self.buffers.get(&place.buffer_key(&path))?.text.clone();
        let pane = &mut self.panes[drive.index()];
        let output = match studio::build(place.store.as_ref(), &path, &text) {
            Ok(output) => output,
            Err(err) => {
                pane.status.clear();
                if err.file == path {
                    pane.goto_line = err.line;
                }
                pane.error = Some(err);
                return None;
            }
        };
        pane.error = None;
        let (cas_path, toml_path) = studio::output_paths(&path);
        match command {
            Command::Build => {
                let mut written = vec![files::file_name(&cas_path).to_string()];
                let mut result = place.store.write(&cas_path, &output.cas);
                if let (Ok(()), Some(symbols)) = (&result, &output.symbols) {
                    result = place.store.write(&toml_path, symbols.as_bytes());
                    written.push(files::file_name(&toml_path).to_string());
                }
                pane.status = match result {
                    Ok(()) => format!("Built {}", written.join(" and ")),
                    Err(err) => format!("Build failed: {err}"),
                };
                None
            }
            Command::Run { reset } => {
                let cas_name = files::file_name(&cas_path).to_string();
                match emu.run_program(&cas_name, &output.cas, reset) {
                    Ok(()) => {
                        pane.status = if reset {
                            format!("Running {name}")
                        } else {
                            format!("Running {name} in the current machine")
                        };
                        Some(IdeAction::Ran)
                    }
                    Err(err) => {
                        pane.status = format!("Run failed: {err}");
                        None
                    }
                }
            }
            Command::Save => None,
        }
    }

    fn message_row(&mut self, ui: &mut egui::Ui, drive: Drive) {
        let pane = &mut self.panes[drive.index()];
        if let Some(err) = &pane.error {
            let text = egui::RichText::new(err.to_string()).color(error_color(ui));
            let response = ui.add(egui::Label::new(text).sense(egui::Sense::click()));
            if response.on_hover_text("Go to the line").clicked() {
                pane.goto_line = err.line;
            }
        } else if !pane.status.is_empty() {
            ui.weak(&pane.status);
        }
    }

    fn editor(&mut self, ui: &mut egui::Ui, drive: Drive, place: &Place) {
        let pane = &mut self.panes[drive.index()];
        if let Some((_, info)) = &pane.info {
            egui::ScrollArea::both()
                .id_salt(("rtvc_ide_info", drive))
                .auto_shrink([false; 2])
                .show(ui, |ui| {
                    ui.add(egui::Label::new(egui::RichText::new(info).monospace()).extend());
                });
            return;
        }
        let Some(path) = pane.file.clone() else {
            ui.centered_and_justified(|ui| {
                ui.weak(format!(
                    "Choose a file of drive {} above, or make one with New.",
                    drive.label()
                ));
            });
            return;
        };
        let Some(buffer) = self.buffers.get_mut(&place.buffer_key(&path)) else {
            return;
        };
        let kind = SourceKind::of(&path);
        let error_line = pane
            .error
            .as_ref()
            .filter(|err| err.file == path)
            .and_then(|err| err.line);
        let font = FontId::monospace(13.0);
        let dark = ui.visuals().dark_mode;
        let id = drive.editor_id();

        let scroll_to_cursor = if let Some(line) = pane.goto_line.take() {
            let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
            let cursor = egui::text::CCursor::new(char_index_of_line(&buffer.text, line));
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::one(cursor)));
            state.store(ui.ctx(), id);
            ui.memory_mut(|m| m.request_focus(id));
            true
        } else {
            false
        };

        egui::ScrollArea::both()
            .id_salt(("rtvc_ide_scroll", drive))
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    let lines = buffer.text.split('\n').count().max(1);
                    let digits = lines.to_string().len().max(3);
                    let mut gutter = LayoutJob::default();
                    for line in 1..=lines {
                        let color = if Some(line) == error_line {
                            error_color(ui)
                        } else {
                            ui.visuals().weak_text_color()
                        };
                        let text = if line < lines {
                            format!("{line:>digits$}\n")
                        } else {
                            format!("{line:>digits$}")
                        };
                        gutter.append(&text, 0.0, egui::TextFormat::simple(font.clone(), color));
                    }
                    let gutter = ui.fonts_mut(|fonts| fonts.layout_job(gutter));
                    // The editor frame is inset by its margin; match it.
                    ui.vertical(|ui| {
                        ui.add_space(egui::Margin::symmetric(4, 2).top as f32);
                        ui.add(egui::Label::new(gutter).selectable(false));
                    });

                    let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, _wrap: f32| {
                        let job = layout_job(kind, text.as_str(), &font, dark);
                        ui.fonts_mut(|fonts| fonts.layout_job(job))
                    };
                    let output = egui::TextEdit::multiline(&mut buffer.text)
                        .id(id)
                        .code_editor()
                        .font(font.clone())
                        .desired_width(f32::INFINITY)
                        .desired_rows(40)
                        .lock_focus(true)
                        .layouter(&mut layouter)
                        .show(ui);
                    if let Some(range) = output.cursor_range {
                        let index = range.primary.index;
                        pane.cursor = line_and_column(&buffer.text, index);
                        if scroll_to_cursor {
                            let rect = output
                                .galley
                                .pos_from_cursor(range.primary)
                                .translate(output.galley_pos.to_vec2());
                            ui.scroll_to_rect(rect.expand(40.0), Some(egui::Align::Center));
                        }
                    }
                });
            });
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Command {
    Save,
    Run { reset: bool },
    Build,
}

fn run_shortcut() -> &'static str {
    if cfg!(target_arch = "wasm32") {
        "Ctrl+Enter"
    } else {
        "Ctrl+R"
    }
}

fn run_no_reset_shortcut() -> &'static str {
    "Ctrl+Shift+R"
}

fn error_color(ui: &egui::Ui) -> Color32 {
    ui.visuals().error_fg_color
}

/// Char index of the start of 1-based `line`, or the end of the text.
fn char_index_of_line(text: &str, line: usize) -> usize {
    let mut current = 1;
    for (index, ch) in text.chars().enumerate() {
        if current >= line {
            return index;
        }
        if ch == '\n' {
            current += 1;
        }
    }
    text.chars().count()
}

/// 1-based line and column of char index `index`.
fn line_and_column(text: &str, index: usize) -> (usize, usize) {
    let mut line = 1;
    let mut column = 1;
    for ch in text.chars().take(index) {
        if ch == '\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
    }
    (line, column)
}

/// The info view of a binary file: size, and the BASIC listing of a CAS
/// image when its payload detokenizes.
fn binary_info(path: &str, bytes: &[u8]) -> String {
    let mut out = format!("{}\n{} bytes\n", files::file_name(path), bytes.len());
    if SourceKind::of(path) == SourceKind::Binary
        && path.to_ascii_lowercase().ends_with(".cas")
        && let Some((file_type, _)) = crate::cas::decode_cas_container(bytes)
    {
        out.push_str(&format!("CAS file type {file_type:02X}H\n"));
        let payload = bytes
            .get(crate::cas::TVC_CAS_HEADER_LEN..)
            .unwrap_or_default();
        if let Ok(listing) = crate::basic::detokenize_program(payload) {
            out.push('\n');
            out.push_str(&listing);
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Token {
    Plain,
    Comment,
    Text,
    Number,
    Keyword,
    Label,
    Register,
    LineNumber,
}

fn color(token: Token, dark: bool) -> Color32 {
    let (dark_color, light_color) = match token {
        Token::Plain => (Color32::from_gray(212), Color32::from_gray(30)),
        Token::Comment => (Color32::from_gray(120), Color32::from_gray(120)),
        Token::Text => (
            Color32::from_rgb(206, 145, 120),
            Color32::from_rgb(163, 21, 21),
        ),
        Token::Number => (
            Color32::from_rgb(181, 206, 168),
            Color32::from_rgb(9, 134, 88),
        ),
        Token::Keyword => (
            Color32::from_rgb(86, 156, 214),
            Color32::from_rgb(0, 0, 255),
        ),
        Token::Label => (
            Color32::from_rgb(220, 220, 170),
            Color32::from_rgb(121, 94, 38),
        ),
        Token::Register => (
            Color32::from_rgb(156, 220, 254),
            Color32::from_rgb(0, 112, 193),
        ),
        Token::LineNumber => (
            Color32::from_rgb(197, 134, 192),
            Color32::from_rgb(175, 0, 219),
        ),
    };
    if dark { dark_color } else { light_color }
}

fn layout_job(kind: SourceKind, text: &str, font: &FontId, dark: bool) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;
    for (range, token) in highlight(kind, text) {
        job.append(
            &text[range],
            0.0,
            egui::TextFormat::simple(font.clone(), color(token, dark)),
        );
    }
    job
}

/// Splits `text` into highlighted runs that cover it completely.
pub(crate) fn highlight(kind: SourceKind, text: &str) -> Vec<(Range<usize>, Token)> {
    let mut runs = Vec::new();
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let end = start + line.len();
        match kind {
            SourceKind::Basic => highlight_basic(line, start, &mut runs),
            SourceKind::Asm => highlight_asm(line, start, &mut runs),
            _ => runs.push((start..end, Token::Plain)),
        }
        start = end;
    }
    runs
}

fn push(runs: &mut Vec<(Range<usize>, Token)>, range: Range<usize>, token: Token) {
    if range.is_empty() {
        return;
    }
    if let Some((last, last_token)) = runs.last_mut()
        && *last_token == token
        && last.end == range.start
    {
        last.end = range.end;
        return;
    }
    runs.push((range, token));
}

fn basic_keywords() -> &'static [&'static str] {
    use std::sync::OnceLock;
    static KEYWORDS: OnceLock<Vec<&'static str>> = OnceLock::new();
    KEYWORDS.get_or_init(|| {
        let mut words: Vec<_> = (0..=255u8)
            .filter_map(crate::basic::keyword_for_token)
            .filter(|word| word.chars().all(|ch| ch.is_ascii_alphabetic()))
            .collect();
        // Longest first, so `PRINT` wins over `PRINT`'s prefixes.
        words.sort_by_key(|word| std::cmp::Reverse(word.len()));
        words
    })
}

fn highlight_basic(line: &str, base: usize, runs: &mut Vec<(Range<usize>, Token)>) {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i] == b' ' {
        i += 1;
    }
    push(runs, base..base + i, Token::Plain);
    let digits = bytes[i..].iter().take_while(|b| b.is_ascii_digit()).count();
    push(runs, base + i..base + i + digits, Token::LineNumber);
    i += digits;
    while i < bytes.len() {
        let rest = &line[i..];
        let byte = bytes[i];
        if byte == b'"' {
            let len = rest[1..].find('"').map_or(rest.len(), |pos| pos + 2);
            push(runs, base + i..base + i + len, Token::Text);
            i += len;
        } else if byte == b'!' {
            push(runs, base + i..base + line.len(), Token::Comment);
            return;
        } else if byte.is_ascii_digit()
            || (byte == b'.' && bytes.get(i + 1).is_some_and(u8::is_ascii_digit))
        {
            let len = rest
                .bytes()
                .take_while(|b| b.is_ascii_digit() || *b == b'.')
                .count();
            push(runs, base + i..base + i + len, Token::Number);
            i += len;
        } else if byte.is_ascii_alphabetic() {
            let upper = rest.to_ascii_uppercase();
            if let Some(word) = basic_keywords()
                .iter()
                .find(|word| upper.starts_with(**word))
            {
                push(runs, base + i..base + i + word.len(), Token::Keyword);
                i += word.len();
                if *word == "REM" {
                    push(runs, base + i..base + line.len(), Token::Comment);
                    return;
                }
            } else {
                let len = rest
                    .bytes()
                    .take_while(|b| b.is_ascii_alphanumeric() || *b == b'$')
                    .count()
                    .max(1);
                push(runs, base + i..base + i + len, Token::Plain);
                i += len;
            }
        } else {
            let len = rest.chars().next().map_or(1, char::len_utf8);
            push(runs, base + i..base + i + len, Token::Plain);
            i += len;
        }
    }
}

const REGISTERS: &[&str] = &[
    "A", "B", "C", "D", "E", "H", "L", "I", "R", "AF", "BC", "DE", "HL", "SP", "IX", "IY", "IXH",
    "IXL", "IYH", "IYL", "AF'", "NZ", "Z", "NC", "PO", "PE", "P", "M",
];

fn highlight_asm(line: &str, base: usize, runs: &mut Vec<(Range<usize>, Token)>) {
    let bytes = line.as_bytes();
    let mut i = 0;
    let mut seen_word = false;
    // A label starts in column 0.
    if bytes
        .first()
        .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_' || *b == b'.' || *b == b'@')
    {
        let len = line
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'@' | b'$'))
            .count();
        let len = if bytes.get(len) == Some(&b':') {
            len + 1
        } else {
            len
        };
        push(runs, base..base + len, Token::Label);
        i = len;
    }
    while i < bytes.len() {
        let rest = &line[i..];
        let byte = bytes[i];
        if byte == b';' {
            push(runs, base + i..base + line.len(), Token::Comment);
            return;
        } else if byte == b'"' || byte == b'\'' {
            let len = rest[1..]
                .find(byte as char)
                .map_or(rest.len(), |pos| pos + 2);
            push(runs, base + i..base + i + len, Token::Text);
            i += len;
        } else if byte.is_ascii_digit() || byte == b'$' || byte == b'%' || byte == b'#' {
            let len = 1 + rest[1..]
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric())
                .count();
            push(runs, base + i..base + i + len, Token::Number);
            i += len;
        } else if byte.is_ascii_alphabetic() || byte == b'_' || byte == b'.' {
            let mut len = rest
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.'))
                .count();
            let word = rest[..len].to_ascii_uppercase();
            let token = if !seen_word {
                Token::Keyword
            } else if word == "AF" && rest.as_bytes().get(len) == Some(&b'\'') {
                len += 1;
                Token::Register
            } else if REGISTERS.contains(&word.as_str()) {
                Token::Register
            } else {
                Token::Plain
            };
            seen_word = true;
            push(runs, base + i..base + i + len, token);
            i += len;
        } else {
            let len = rest.chars().next().map_or(1, char::len_utf8);
            push(runs, base + i..base + i + len, Token::Plain);
            i += len;
        }
    }
}

#[cfg(test)]
#[path = "ide_tests.rs"]
mod tests;
