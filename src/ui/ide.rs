//! The IDE pane: a file selector over the host file folder, a text editor
//! with line numbers and highlighting, and Run and Build.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

use eframe::egui::{self, Color32, FontId, Key, Modifiers, text::LayoutJob};

use crate::emu::Emu;
use crate::files::{self, FileStore};
use crate::project::{self, Project, RunMethod, Starter};
use crate::studio::{self, BuildError, SourceKind};

/// The editor widget's id, for moving keyboard focus to it.
pub fn editor_id() -> egui::Id {
    egui::Id::new("rtvc_ide_editor")
}

/// What a pane asks the app to do after drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdeAction {
    /// A program was started: give the Screen the keyboard.
    Ran,
    /// A program was started: switch to the Play view.
    RanFullScreen,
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

/// The find or go-to-line row under the tool row.
enum Bar {
    Find { query: String },
    GoTo { line: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LineEdit {
    Comment,
    Indent,
    Unindent,
}

#[derive(Default)]
struct Pane {
    /// The folder the file selector shows.
    dir: String,
    file: Option<String>,
    /// A binary file shown in the hex view: `(path, bytes)`.
    info: Option<(String, Vec<u8>)>,
    error: Option<BuildError>,
    status: String,
    new_name: Option<String>,
    goto_line: Option<usize>,
    /// A char range to select in the editor on the next frame.
    select: Option<(usize, usize)>,
    /// A line edit to apply before the editor draws.
    edit: Option<LineEdit>,
    bar: Option<Bar>,
    /// Focus the bar's field on the next frame.
    bar_focus: bool,
    /// Show a CAS file's BASIC listing instead of its bytes.
    listing: bool,
    /// Show a `.gfx` or `.sfx` file as text instead of in its editor.
    image_text: bool,
    cursor: (usize, usize),
    /// A file to open when the pane is first drawn (restored settings).
    pending_open: Option<String>,
    /// The New project row: the name being typed and the starter.
    new_project: Option<(String, Starter)>,
}

/// Where the pane's files live: the rtvc root folder.
struct Place {
    store: Arc<dyn FileStore>,
}

impl Place {
    fn of(emu: &Emu) -> Self {
        Self {
            store: emu.files().clone(),
        }
    }

    fn buffer_key(&self, path: &str) -> String {
        path.to_string()
    }
}

/// Renumber's start and step.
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

/// The editor's highlighted `LayoutJob` and the gutter's, reused while
/// their inputs are unchanged. The jobs still go to egui every frame: its
/// galley cache keeps only what was used in the last frame, and it lays
/// out each line separately, so an edit re-lays out one line. Skipping the
/// highlight pass halves a frame's cost (2.2 to 1.0 ms for a 7,600-line
/// file, native release).
#[derive(Default)]
struct Layouts {
    text: Option<(TextKey, String, LayoutJob)>,
    gutter: Option<(GutterKey, LayoutJob)>,
}

#[derive(Clone, Copy, PartialEq)]
struct TextKey {
    kind: SourceKind,
    dark: bool,
}

#[derive(Clone, Copy, PartialEq)]
struct GutterKey {
    lines: usize,
    error_line: Option<usize>,
    weak: Color32,
    error: Color32,
}

#[derive(Default)]
pub struct Ide {
    pane: Pane,
    buffers: BTreeMap<String, Buffer>,
    renumber: RenumberSettings,
    /// The last editor and gutter layouts.
    layout: Layouts,
    /// The image editor for `.gfx` files.
    image: crate::gfx_editor::GfxEditor,
    /// The sound editor for `.sfx` files.
    sound: crate::sfx_editor::SfxEditor,
    /// Samples the sound editor asked to play; empty stops the sound.
    sound_preview: Option<Vec<f32>>,
    /// Play controls for `.mus` songs.
    music: crate::music_pane::MusicPane,
    /// The music editor for `.mus` songs.
    song: crate::mus_editor::MusEditor,
    /// A play the music editor asked for (Space), started by the play row.
    song_play: Option<crate::music_pane::MusicCommand>,
    /// The `.mus` file the play row last showed: play in the editor and
    /// its mark belong to it.
    music_file: Option<String>,
    files_changed: bool,
    /// A disk image to boot from, see [`Ide::take_boot_disk`].
    boot_disk: Option<(String, Vec<u8>)>,
    /// The open project; Build and Run use its entry file.
    project: Option<Project>,
    /// A project folder to open when the pane is first drawn.
    pending_project: Option<String>,
    /// The project changed or closed: clear the debugger's program labels.
    clear_labels: bool,
    /// The project changed or closed: point the host file card at it.
    sync_host_folder: bool,
    /// Run switches to the Play view (a setting, `run_full_screen`).
    pub always_full_screen: bool,
}

impl Ide {
    /// Whether any open file has unsaved changes.
    pub fn has_unsaved(&self) -> bool {
        self.buffers.values().any(Buffer::dirty)
    }

    /// Names of the files with unsaved changes.
    pub fn unsaved_names(&self) -> Vec<String> {
        self.buffers
            .iter()
            .filter(|(_, buffer)| buffer.dirty())
            .map(|(path, _)| files::file_name(path).to_string())
            .collect()
    }

    /// Saves every buffer with unsaved changes.
    pub fn save_all(&mut self, emu: &Emu) -> Result<(), String> {
        self.save_all_to(emu.files().as_ref())
    }

    /// The open project's folder, for the settings.
    pub fn project_dir(&self) -> Option<String> {
        self.project
            .as_ref()
            .map(|project| project.dir().to_string())
            .or_else(|| self.pending_project.clone())
    }

    /// The open project.
    pub fn project(&self) -> Option<&Project> {
        self.project.as_ref()
    }

    /// Makes `machine` the open project's machine, the one Run boots.
    pub fn set_project_machine(&mut self, emu: &Emu, machine: &str) -> Result<(), String> {
        let project = self.project.as_mut().ok_or("No project is open")?;
        project.set_machine(emu.files().as_ref(), machine)?;
        self.pane.status = format!("{} runs on {machine}", project.name());
        Ok(())
    }

    /// Reopens a project from the settings when the pane is first drawn.
    pub fn restore_project(&mut self, dir: Option<String>) {
        self.pending_project = dir;
    }

    /// Applies a project change to the machine: the host file card's folder
    /// and the debugger's program labels.
    fn sync(&mut self, emu: &mut Emu) {
        if std::mem::take(&mut self.clear_labels) {
            emu.set_program_labels(Vec::new());
        }
        if std::mem::take(&mut self.sync_host_folder) {
            let folder = self
                .project
                .as_ref()
                .map_or(files::DEFAULT_HOST_FOLDER, Project::dir);
            emu.set_host_folder(folder.to_string());
        }
    }

    /// The projects to open, for the device panel's host folder. Returns whether the project changed.
    pub fn draw_project_choices(&mut self, ui: &mut egui::Ui, emu: &mut Emu) -> bool {
        let place = Place::of(emu);
        self.open_project_items(ui, &place, false);
        let changed = self.sync_host_folder;
        self.sync(emu);
        changed
    }

    /// Makes `project` the open project; the file selector shows its folder
    /// and the entry file is opened.
    fn set_project(&mut self, place: &Place, project: Project) {
        self.pane.dir = project.dir().to_string();
        let entry = project.entry_path();
        self.project = Some(project);
        self.files_changed = true;
        self.clear_labels = true;
        self.sync_host_folder = true;
        if let Some(entry) = entry
            && place.store.read(&entry).is_ok()
        {
            self.open(place, entry);
        }
    }

    fn close_project(&mut self) {
        self.project = None;
        self.pane.dir.clear();
        self.files_changed = true;
        self.clear_labels = true;
        self.sync_host_folder = true;
    }

    /// The open file, for the settings.
    pub fn open_file(&self) -> Option<String> {
        self.pane
            .file
            .clone()
            .or_else(|| self.pane.pending_open.clone())
    }

    /// Reopens a file from the settings when the pane is first drawn.
    pub fn restore_file(&mut self, file: Option<String>) {
        self.pane.pending_open = file;
    }

    /// Whether a pane opened another file since the last call.
    /// Samples the sound editor asked to play since the last call; an empty
    /// list stops what plays.
    pub fn take_sound_preview(&mut self) -> Option<Vec<f32>> {
        self.sound_preview.take()
    }

    /// Whether the audio output should drop the editor's queued sound
    /// (a song started again or stopped in the editor).
    pub fn take_music_restart(&mut self) -> bool {
        self.music.take_restart_audio()
    }

    /// Whether a song plays in the editor's own machine.
    pub fn music_previewing(&self) -> bool {
        self.music.previewing()
    }

    /// Runs the editor's music machine until `queue` holds enough of its
    /// sound (samples at `rate`), and moves the music editor's play mark.
    pub fn fill_music_audio(&mut self, queue: &mut std::collections::VecDeque<f32>, rate: u32) {
        self.music.fill_audio(queue, rate);
        self.song.playing = self.music.position(queue.len(), rate);
        self.song.cue = self.music.cue;
    }

    /// When the preview taken last reaches the speakers.
    pub fn sound_preview_started(&mut self, at: crate::sfx_editor::Instant) {
        self.sound.set_play_start(at);
    }

    /// The disk image that **Boot this disk** asked for, by name. The app
    /// boots it, as that may replace an unsaved disk.
    pub fn take_boot_disk(&mut self) -> Option<(String, Vec<u8>)> {
        self.boot_disk.take()
    }

    pub fn take_files_changed(&mut self) -> bool {
        std::mem::take(&mut self.files_changed)
    }

    /// Draws the pane; Run and Build act on `emu`.
    pub fn pane_ui(&mut self, ui: &mut egui::Ui, emu: &mut Emu) -> Option<IdeAction> {
        let place = Place::of(emu);
        self.sync(emu);
        if let Some(dir) = self.pending_project.take() {
            // Make: a folder from the two-drive card's A: has no project.toml.
            let project = if place.store.is_dir(&dir) {
                Project::make(place.store.as_ref(), &dir)
            } else {
                Err(format!("The project folder {dir} is gone"))
            };
            match project {
                Ok(project) => {
                    self.pane.dir = project.dir().to_string();
                    self.project = Some(project);
                }
                Err(err) => self.pane.status = err,
            }
        }
        if let Some(path) = self.pane.pending_open.take()
            && place.store.read(&path).is_ok()
        {
            self.open(&place, path);
        }

        let editor_focused = ui.memory(|m| m.has_focus(editor_id()));
        let mut command = None;
        if editor_focused {
            self.editor_shortcuts(ui, &place);
            command = ui.input_mut(|input| {
                let mut take = |modifiers, key| input.consume_key(modifiers, key);
                if take(Modifiers::COMMAND, Key::S) {
                    Some(Command::Save)
                } else if take(Modifiers::COMMAND | Modifiers::SHIFT, Key::R) {
                    Some(Command::Run {
                        reset: false,
                        full_screen: false,
                    })
                } else if take(Modifiers::COMMAND, Key::R) || take(Modifiers::COMMAND, Key::Enter) {
                    Some(Command::Run {
                        reset: true,
                        full_screen: false,
                    })
                } else if take(Modifiers::COMMAND, Key::B) {
                    Some(Command::Build)
                } else {
                    None
                }
            });
        }

        ui.horizontal(|ui| {
            self.project_menu(ui, &place);
            if let Some(chosen) = self.file_selector(ui, &place) {
                self.open(&place, chosen);
            }
            if ui.button("New").clicked() {
                self.pane.new_name = Some(String::new());
            }
            let has_text = self.current_buffer(&place).is_some();
            if ui
                .add_enabled(has_text, egui::Button::new("Save"))
                .clicked()
            {
                command = Some(Command::Save);
            }
            ui.separator();
            let entry = self.project.as_ref().and_then(Project::entry_path);
            let why_not = match (&self.project, &entry) {
                (None, _) => Some("Open or create a project"),
                (Some(_), None) => Some("Choose the entry file: ... > Set as entry file"),
                _ => None,
            };
            let run = ui
                .add_enabled(why_not.is_none(), egui::Button::new("Run"))
                .on_hover_text(format!(
                    "Build the entry file and start it on the project's machine ({}). \
                     Shift-click: run in the current machine ({}).",
                    run_shortcut(),
                    run_no_reset_shortcut()
                ))
                .on_disabled_hover_text(why_not.unwrap_or_default());
            if run.clicked() {
                let reset = !ui.input(|input| input.modifiers.shift);
                command = Some(Command::Run {
                    reset,
                    full_screen: false,
                });
            }
            ui.add_enabled_ui(why_not.is_none(), |ui| {
                ui.menu_button("⏷", |ui| {
                    if ui.button("Run full screen").clicked() {
                        command = Some(Command::Run {
                            reset: true,
                            full_screen: true,
                        });
                        ui.close();
                    }
                    if ui
                        .checkbox(&mut self.always_full_screen, "Always run full screen")
                        .on_hover_text("Run switches to the Play view; Ctrl+` comes back")
                        .changed()
                    {
                        self.files_changed = true;
                    }
                });
            });
            if ui
                .add_enabled(why_not.is_none(), egui::Button::new("Build"))
                .on_hover_text(
                    "Build the entry file: its .cas (and .toml for ASM) go beside it (Ctrl+B)",
                )
                .on_disabled_hover_text(why_not.unwrap_or_default())
                .clicked()
            {
                command = Some(Command::Build);
            }
            self.file_menu(ui, &place, emu);
            let visual = self
                .pane
                .file
                .as_deref()
                .map(SourceKind::of)
                .filter(|kind| has_text && kind.has_editor());
            if let Some(kind) = visual {
                let pane = &mut self.pane;
                let label = if pane.image_text {
                    kind.label()
                } else {
                    "Text"
                };
                let hint = match kind {
                    SourceKind::Sound => "Switch between the sound editor and the .sfx text",
                    SourceKind::Music => "Switch between the music editor and the .mus text",
                    _ => "Switch between the image editor and the .gfx text",
                };
                if ui.button(label).on_hover_text(hint).clicked() {
                    pane.image_text = !pane.image_text;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let pane = &self.pane;
                // Plain labels, each only where it fits: they would cover
                // the buttons of a narrow pane.
                let fit = |ui: &mut egui::Ui, text: String| {
                    let width = text.chars().count() as f32 * 7.0 + 8.0;
                    if ui.available_width() > width {
                        ui.add(
                            egui::Label::new(egui::RichText::new(text).weak()).selectable(false),
                        );
                        true
                    } else {
                        false
                    }
                };
                if let Some(entry) = &entry
                    && !fit(ui, format!("Entry: {}", files::file_name(entry)))
                {
                    return;
                }
                if let Some(path) = &pane.file {
                    let kind = SourceKind::of(path);
                    if fit(ui, kind.label().to_string())
                        && !kind.has_editor()
                        && self.current_buffer(&place).is_some()
                    {
                        fit(ui, format!("{}:{}", pane.cursor.0, pane.cursor.1));
                    }
                }
            });
        });

        self.new_project_row(ui, &place);
        self.new_file_row(ui, &place);
        self.bar_row(ui, &place);
        self.music_row(ui, &place, emu);

        self.message_row(ui, &place);
        self.editor(ui, &place, emu);
        // After the editor, so text typed in the same frame is saved too.
        command.and_then(|command| self.run_command(&place, emu, command))
    }

    /// Find, go to line, comment and indent keys, taken before the editor
    /// sees them.
    fn editor_shortcuts(&mut self, ui: &mut egui::Ui, place: &Place) {
        let id = editor_id();
        let selection = egui::TextEdit::load_state(ui.ctx(), id)
            .and_then(|state| state.cursor.char_range())
            .map(|range| sorted(range.primary.index, range.secondary.index));
        let text = self.current_buffer(place).map(|b| b.text.as_str());
        let multi_line =
            selection.is_some_and(|(start, end)| text.is_some_and(|t| spans_lines(t, start, end)));
        let selected = match (text, selection) {
            (Some(text), Some((start, end))) if start < end && !multi_line => Some(
                text.chars()
                    .skip(start)
                    .take(end - start)
                    .collect::<String>(),
            ),
            _ => None,
        };
        let pane = &mut self.pane;
        let mut find_backwards = None;
        ui.input_mut(|input| {
            if input.consume_key(Modifiers::COMMAND, Key::F) {
                let query = selected.unwrap_or_else(|| match &pane.bar {
                    Some(Bar::Find { query }) => query.clone(),
                    _ => String::new(),
                });
                pane.bar = Some(Bar::Find { query });
                pane.bar_focus = true;
            } else if input.consume_key(Modifiers::COMMAND, Key::G) {
                pane.bar = Some(Bar::GoTo {
                    line: String::new(),
                });
                pane.bar_focus = true;
            } else if matches!(pane.bar, Some(Bar::Find { .. }))
                && (input.consume_key(Modifiers::NONE, Key::F3)
                    || input.consume_key(Modifiers::SHIFT, Key::F3))
            {
                find_backwards = Some(input.modifiers.shift);
            } else if input.consume_key(Modifiers::COMMAND, Key::Slash) {
                pane.edit = Some(LineEdit::Comment);
            } else if input.consume_key(Modifiers::SHIFT, Key::Tab) {
                pane.edit = Some(LineEdit::Unindent);
            } else if multi_line && input.consume_key(Modifiers::NONE, Key::Tab) {
                pane.edit = Some(LineEdit::Indent);
            }
        });
        if let Some(backwards) = find_backwards {
            self.find_step(ui.ctx(), place, backwards);
        }
    }

    /// The find or go-to-line row. Enter selects the next match (Shift+Enter
    /// the previous) in the editor, or jumps to the line; Esc closes it.
    fn bar_row(&mut self, ui: &mut egui::Ui, place: &Place) {
        let count = match (&self.pane.bar, self.current_buffer(place)) {
            (Some(Bar::Find { query }), Some(buffer)) => count_matches(&buffer.text, query),
            _ => 0,
        };
        let pane = &mut self.pane;
        let Some(bar) = pane.bar.as_mut() else {
            return;
        };
        let mut close = false;
        let mut step = None;
        let mut goto = None;
        ui.horizontal(|ui| {
            let (label, value, hint) = match bar {
                Bar::Find { query } => ("Find:", query, "text"),
                Bar::GoTo { line } => ("Go to line:", line, "number"),
            };
            ui.label(label);
            let response = ui.add(
                egui::TextEdit::singleline(value)
                    .hint_text(hint)
                    .desired_width(160.0),
            );
            if std::mem::take(&mut pane.bar_focus) {
                response.request_focus();
            }
            let entered = if response.lost_focus() {
                ui.input_mut(|i| {
                    if i.consume_key(Modifiers::SHIFT, Key::Enter) {
                        Some(true)
                    } else if i.consume_key(Modifiers::NONE, Key::Enter) {
                        Some(false)
                    } else {
                        None
                    }
                })
            } else {
                None
            };
            let escaped = (response.has_focus() || response.lost_focus())
                && ui.input(|i| i.key_pressed(Key::Escape));
            match bar {
                Bar::Find { query } => {
                    if ui.button("Previous").clicked() {
                        step = Some(true);
                    }
                    if ui.button("Next").clicked() {
                        step = Some(false);
                    }
                    step = step.or(entered);
                    if !query.is_empty() {
                        ui.weak(match count {
                            0 => "no matches".to_string(),
                            1 => "1 match".to_string(),
                            n => format!("{n} matches"),
                        });
                    }
                }
                Bar::GoTo { line } => {
                    if ui.button("Go").clicked() || entered.is_some() {
                        goto = Some(line.trim().to_string());
                    }
                }
            }
            close = ui.button("Close").clicked() || escaped;
        });
        if let Some(line) = goto {
            match line.parse::<usize>() {
                Ok(number) if number > 0 => {
                    pane.goto_line = Some(number);
                    close = true;
                }
                _ => pane.status = format!("{line:?} is not a line number"),
            }
        }
        if let Some(backwards) = step {
            self.find_step(ui.ctx(), place, backwards);
        }
        if close {
            self.pane.bar = None;
            ui.memory_mut(|m| m.request_focus(editor_id()));
        }
    }

    /// Selects the next (or previous) match of the find query after (or
    /// before) the editor's selection and gives the editor focus.
    fn find_step(&mut self, ctx: &egui::Context, place: &Place, backwards: bool) {
        let id = editor_id();
        let Some(Bar::Find { query }) = &self.pane.bar else {
            return;
        };
        let query = query.clone();
        let Some(buffer) = self.current_buffer(place) else {
            return;
        };
        let selection = egui::TextEdit::load_state(ctx, id)
            .and_then(|state| state.cursor.char_range())
            .map(|range| sorted(range.primary.index, range.secondary.index));
        let from = match selection {
            Some((start, _)) if backwards => start,
            Some((_, end)) => end,
            None => 0,
        };
        let found = find(&buffer.text, &query, from, backwards);
        let pane = &mut self.pane;
        match found {
            Some(range) => pane.select = Some(range),
            None => pane.status = format!("{query:?} not found"),
        }
        ctx.memory_mut(|m| m.request_focus(id));
    }

    fn current_buffer(&self, place: &Place) -> Option<&Buffer> {
        let path = self.pane.file.as_deref()?;
        self.buffers.get(&place.buffer_key(path))
    }

    /// The Project menu: New, Open, Make project, Open file, Close.
    fn project_menu(&mut self, ui: &mut egui::Ui, place: &Place) {
        let title = self
            .project
            .as_ref()
            .map_or("Project".to_string(), |project| project.name());
        ui.menu_button(title, |ui| {
            if ui.button("New project...").clicked() {
                self.pane.new_project = Some((String::new(), Starter::Asm));
                ui.close();
            }
            ui.menu_button("Open project", |ui| {
                self.open_project_items(ui, place, true)
            });
            ui.menu_button("Open file", |ui| {
                if let Some(path) = browse_menu(ui, place.store.as_ref(), "") {
                    self.open(place, path);
                    ui.close();
                }
            })
            .response
            .on_hover_text("Any file under the rtvc root; the project stays open");
            if ui
                .add_enabled(self.project.is_some(), egui::Button::new("Close project"))
                .clicked()
            {
                self.close_project();
                ui.close();
            }
        });
    }

    /// The projects to open, and the folders that can be made one.
    /// The projects to open. In a menu, a choice closes it; elsewhere
    /// (`in_menu` false) nothing closes and no submenu opens.
    fn open_project_items(&mut self, ui: &mut egui::Ui, place: &Place, in_menu: bool) {
        let store = place.store.as_ref();
        let projects = project::find_projects(store);
        if projects.is_empty() {
            ui.add_enabled(false, egui::Label::new("No projects yet"));
        }
        let current = self.project.as_ref().map(Project::dir);
        let mut chosen = None;
        for dir in projects {
            if ui
                .selectable_label(current == Some(dir.as_str()), &dir)
                .clicked()
            {
                chosen = Some(Project::open(store, &dir));
            }
        }
        let folders = project::plain_folders(store);
        if !folders.is_empty() {
            ui.separator();
            let title = "Make project from folder";
            let items = |ui: &mut egui::Ui| {
                for folder in folders {
                    if ui
                        .button(format!("{folder}/"))
                        .on_hover_text("Write a project.toml into this folder")
                        .clicked()
                    {
                        chosen = Some(Project::make(store, &folder));
                    }
                }
            };
            if in_menu {
                ui.menu_button(title, items);
            } else {
                ui.collapsing(title, items);
            }
        }
        if in_menu && chosen.is_some() {
            ui.close();
        }
        match chosen {
            Some(Ok(project)) => self.set_project(place, project),
            Some(Err(err)) => self.pane.status = err,
            None => {}
        }
    }

    /// The `...` menu of the open file: Set as entry file, Renumber.
    fn file_menu(&mut self, ui: &mut egui::Ui, place: &Place, emu: &mut Emu) {
        let Some(path) = self.pane.file.clone() else {
            return;
        };
        let basic =
            SourceKind::of(&path) == SourceKind::Basic && self.current_buffer(place).is_some();
        ui.menu_button("...", |ui| {
            let in_project = self.project.as_ref().is_some_and(|p| p.contains(&path));
            let is_entry = self
                .project
                .as_ref()
                .and_then(Project::entry_path)
                .as_deref()
                == Some(path.as_str());
            if ui
                .add_enabled(
                    in_project && !is_entry && SourceKind::of(&path).buildable(),
                    egui::Button::new("Set as entry file"),
                )
                .on_hover_text("Build and Run start from this file")
                .clicked()
            {
                if let Some(project) = self.project.as_mut()
                    && let Err(err) = project.set_entry(place.store.as_ref(), &path)
                {
                    self.pane.status = err;
                }
                ui.close();
            }
            if path.to_ascii_lowercase().ends_with(".dsk") {
                let why_not = (emu.disk_unit_count() == 0)
                    .then_some("The machine has no VT-DOS card: see Machine > Machine settings");
                if ui
                    .add_enabled(why_not.is_none(), egui::Button::new("Boot this disk"))
                    .on_hover_text("Insert into drive A: and cold-boot the machine")
                    .on_disabled_hover_text(why_not.unwrap_or_default())
                    .clicked()
                {
                    let name = files::file_name(&path).to_string();
                    match place.store.read(&path) {
                        Ok(bytes) => self.boot_disk = Some((name, bytes)),
                        Err(err) => self.pane.status = format!("Boot failed: {err}"),
                    }
                    ui.close();
                }
            }
            if basic {
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Start");
                    ui.add(egui::DragValue::new(&mut self.renumber.start).range(1..=9999));
                    ui.label("Step");
                    ui.add(egui::DragValue::new(&mut self.renumber.step).range(1..=1000));
                });
                if ui
                    .button("Renumber")
                    .on_hover_text(
                        "Renumber the lines and fix GOTO, GOSUB, THEN, ELSE and RESTORE targets",
                    )
                    .clicked()
                {
                    self.renumber_current(place);
                    ui.close();
                }
            }
        });
    }

    /// With no project and no file: New project and Open project.
    fn empty_state(&mut self, ui: &mut egui::Ui, place: &Place) {
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() / 2.0 - 40.0).max(8.0));
            ui.weak("No project is open.");
            ui.add_space(8.0);
            if ui.button("New project...").clicked() {
                self.pane.new_project = Some((String::new(), Starter::Asm));
            }
            ui.menu_button("Open project", |ui| {
                self.open_project_items(ui, place, true)
            });
        });
    }

    /// The New project row: a name and the starter file.
    fn new_project_row(&mut self, ui: &mut egui::Ui, place: &Place) {
        let Some((name, starter)) = self.pane.new_project.as_mut() else {
            return;
        };
        let mut create = false;
        let mut cancel = false;
        ui.horizontal(|ui| {
            ui.label("New project:");
            let response = ui.add(
                egui::TextEdit::singleline(name)
                    .hint_text("folder name")
                    .desired_width(140.0),
            );
            if !response.has_focus() && !response.lost_focus() {
                response.request_focus();
            }
            ui.radio_value(starter, Starter::Asm, "ASM");
            ui.radio_value(starter, Starter::Basic, "BASIC");
            create = ui.button("Create").clicked()
                || (response.lost_focus()
                    && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)));
            cancel = ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(Key::Escape));
        });
        if cancel {
            self.pane.new_project = None;
        } else if create {
            let (name, starter) = (name.clone(), *starter);
            match Project::create(place.store.as_ref(), "", &name, starter) {
                Ok(project) => {
                    self.pane.new_project = None;
                    self.set_project(place, project);
                    ui.memory_mut(|m| m.request_focus(editor_id()));
                }
                Err(err) => self.pane.status = err,
            }
        }
    }

    /// The file selector: files and folders of the pane's folder. Returns a
    /// chosen file; folders are entered in place.
    fn file_selector(&mut self, ui: &mut egui::Ui, place: &Place) -> Option<String> {
        let pane = &self.pane;
        let mut selected = pane
            .file
            .as_deref()
            .map_or("(no file)".to_string(), |path| {
                files::file_name(path).to_string()
            });
        if self.current_buffer(place).is_some_and(Buffer::dirty) {
            selected.push_str(" *");
        }
        let mut chosen = None;
        let mut enter = None;
        egui::ComboBox::from_id_salt("rtvc_ide_files")
            .selected_text(selected)
            .width(180.0)
            .height(400.0)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show_ui(ui, |ui| {
                let dir = &self.pane.dir;
                // Not above the project folder.
                let top = self.project.as_ref().map_or("", Project::dir);
                if !dir.is_empty() && dir != top && ui.selectable_label(false, "..").clicked() {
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
                            let current = self.pane.file.as_deref() == Some(&path);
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
            self.pane.dir = dir;
        }
        chosen
    }

    fn open(&mut self, place: &Place, path: String) {
        let key = place.buffer_key(&path);
        let pane = &mut self.pane;
        pane.info = None;
        pane.error = None;
        pane.status.clear();
        pane.cursor = (1, 1);
        pane.image_text = false;
        pane.listing = false;
        self.image = Default::default();
        if SourceKind::of(&path) == SourceKind::Binary {
            match place.store.read(&path) {
                Ok(bytes) => pane.info = Some((path.clone(), bytes)),
                Err(err) => pane.status = format!("Cannot read {path}: {err}"),
            }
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

    fn new_file_row(&mut self, ui: &mut egui::Ui, place: &Place) {
        let Some(name) = self.pane.new_name.as_mut() else {
            return;
        };
        let mut create = false;
        let mut cancel = false;
        ui.horizontal(|ui| {
            ui.label("New file:");
            let response = ui.add(
                egui::TextEdit::singleline(name)
                    .hint_text("game.bas, game.asm, ship.gfx, jump.sfx")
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
            self.pane.new_name = None;
            return;
        }
        if !create {
            return;
        }
        let name = name.trim().to_string();
        let pane = &mut self.pane;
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
                self.open(place, path);
                ui.memory_mut(|m| m.request_focus(editor_id()));
            }
            Err(err) => pane.status = err,
        }
    }

    /// Renumbers the pane's BASIC buffer in place; the file stays unsaved.
    fn renumber_current(&mut self, place: &Place) {
        let pane = &mut self.pane;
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

    fn save(&mut self, place: &Place) -> Result<(), String> {
        let pane = &self.pane;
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

    fn run_command(&mut self, place: &Place, emu: &mut Emu, command: Command) -> Option<IdeAction> {
        if command == Command::Save {
            match self.save(place) {
                Ok(()) => {
                    if let Some(path) = &self.pane.file {
                        self.pane.status = format!("Saved {}", files::file_name(path));
                    }
                }
                Err(err) => self.pane.status = err,
            }
            return None;
        }
        // Build and Run save every file, then build the project's entry.
        if let Err(err) = self.save_all_to(place.store.as_ref()) {
            self.pane.status = err;
            return None;
        }
        let project = self.project.as_ref()?;
        let Some(entry) = project.entry_path() else {
            self.pane.status = "Choose the entry file: ... > Set as entry file".to_string();
            return None;
        };
        let machine = crate::emu::MachineType::from_id(&project.machine_id());
        let run_method = project.run_method();
        let text = match self.buffers.get(&entry) {
            Some(buffer) => buffer.text.clone(),
            None => match place.store.read(&entry) {
                Ok(bytes) => String::from_utf8_lossy(&bytes).replace("\r\n", "\n"),
                Err(err) => {
                    self.pane.status = format!("Cannot read {entry}: {err}");
                    return None;
                }
            },
        };
        let name = files::file_name(&entry).to_string();
        let output = match studio::build(place.store.as_ref(), &entry, &text) {
            Ok(output) => output,
            Err(err) => {
                self.show_error(place, err);
                return None;
            }
        };
        // The debugger's program labels always belong to the last build.
        emu.set_program_labels(output.labels.clone());
        let pane = &mut self.pane;
        pane.error = None;
        let (cas_path, toml_path) = studio::output_paths(&entry);
        match command {
            Command::Build => {
                pane.status = match write_outputs(place, &cas_path, &toml_path, &output) {
                    Ok(written) => format!("Built {written}"),
                    Err(err) => format!("Build failed: {err}"),
                };
                None
            }
            Command::Run { reset, full_screen } => {
                let machine = match (reset, machine) {
                    (false, _) => None,
                    (true, Some(machine)) => Some(machine),
                    (true, None) => {
                        pane.status = format!(
                            "Run failed: {PROJECT}: unknown machine {:?}",
                            self.project
                                .as_ref()
                                .map(Project::machine_id)
                                .unwrap_or_default(),
                            PROJECT = project::PROJECT_FILE
                        );
                        return None;
                    }
                };
                let cas_name = files::file_name(&cas_path).to_string();
                // Run writes what Build writes, so the .cas beside the entry
                // is always the program that last ran.
                let written = write_outputs(place, &cas_path, &toml_path, &output);
                let started = match (run_method, &written) {
                    (RunMethod::Inject, _) => emu.run_program(&cas_name, &output.cas, machine),
                    // LOAD reads the CAS from the project folder, which the
                    // host file card serves.
                    (RunMethod::Load, Err(err)) => Err(err.clone().into()),
                    (RunMethod::Load, Ok(_)) => {
                        let stem = cas_name.strip_suffix(".cas").unwrap_or(&cas_name);
                        emu.run_program_from_host_folder(stem, machine)
                    }
                };
                match started {
                    Ok(()) => {
                        pane.status = match machine {
                            Some(machine) => format!("Running {name} on {}", machine.label()),
                            None => format!("Running {name} in the current machine"),
                        };
                        if let Err(err) = written {
                            pane.status.push_str(&format!(" (not written: {err})"));
                        }
                        Some(if full_screen || self.always_full_screen {
                            IdeAction::RanFullScreen
                        } else {
                            IdeAction::Ran
                        })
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

    /// The play row for a `.mus` file; also notices a song that stopped.
    fn music_row(&mut self, ui: &mut egui::Ui, place: &Place, emu: &mut Emu) {
        self.music.poll(emu);
        if self.music.take_ended() {
            self.pane.status = "Played to the end".to_string();
        }
        let shown = self
            .pane
            .file
            .clone()
            .filter(|p| SourceKind::of(p) == SourceKind::Music);
        let key = shown.as_ref().map(|p| place.buffer_key(p));
        if key != self.music_file {
            // A song playing in the editor stops with its file (another
            // song, or no song shown); the mark belonged to it too.
            if self.music.previewing() {
                self.music.stop(emu);
            }
            self.music.cue = None;
            self.music_file = key;
        }
        let Some(path) = shown else {
            return;
        };
        // The start screen (a new or unreadable song): nothing to play.
        if !self.pane.image_text && !self.song.has_song() && self.music.previewing() {
            self.music.stop(emu);
            self.music.cue = None;
        }
        let Some(text) = self
            .buffers
            .get(&place.buffer_key(&path))
            .map(|b| b.text.clone())
        else {
            return;
        };
        // Edits are heard while the song plays in the editor.
        self.music.update(&text);
        let from = if self.pane.image_text {
            crate::music_pane::PlayFrom::Line(self.pane.cursor.0)
        } else {
            crate::music_pane::PlayFrom::Row(self.song.section, self.song.row)
        };
        let command = self.song_play.take().or(self.music.ui(ui, from));
        match command {
            Some(crate::music_pane::MusicCommand::Play(from_line)) => {
                let machine = self
                    .project
                    .as_ref()
                    .and_then(|p| crate::emu::MachineType::from_id(&p.machine_id()))
                    .unwrap_or(emu.machine_type);
                match self.music.play(emu, &text, from_line, machine) {
                    Ok(status) => {
                        self.pane.error = None;
                        self.pane.status = status;
                    }
                    Err(err) => self.show_error(
                        place,
                        BuildError {
                            file: path,
                            line: Some(err.line),
                            message: err.message,
                        },
                    ),
                }
            }
            Some(crate::music_pane::MusicCommand::Effect(index)) => {
                self.music.effect(emu, index);
            }
            Some(crate::music_pane::MusicCommand::Stop) => {
                self.music.stop(emu);
                self.pane.status = "Stopped".to_string();
            }
            None => {}
        }
    }

    /// Shows a build error; an error in another file (an included one, or
    /// the entry while another file is open) opens that file at the line.
    fn show_error(&mut self, place: &Place, err: BuildError) {
        if self.pane.file.as_deref() != Some(err.file.as_str())
            && place.store.read(&err.file).is_ok()
        {
            self.open(place, err.file.clone());
        }
        let pane = &mut self.pane;
        pane.status.clear();
        pane.goto_line = err.line;
        pane.error = Some(err);
    }

    fn save_all_to(&mut self, store: &dyn FileStore) -> Result<(), String> {
        for (path, buffer) in &mut self.buffers {
            if buffer.dirty() {
                store
                    .write(path, buffer.text.as_bytes())
                    .map_err(|err| format!("Cannot save {path}: {err}"))?;
                buffer.saved = buffer.text.clone();
            }
        }
        Ok(())
    }

    fn message_row(&mut self, ui: &mut egui::Ui, place: &Place) {
        let mut reopen = None;
        let pane = &mut self.pane;
        if let Some(err) = &pane.error {
            let text = egui::RichText::new(err.to_string()).color(error_color(ui));
            let response = ui.add(egui::Label::new(text).sense(egui::Sense::click()));
            if response.on_hover_text("Go to the line").clicked() {
                pane.goto_line = err.line;
                if pane.file.as_deref() != Some(err.file.as_str()) {
                    reopen = Some(err.clone());
                }
            }
        } else if !pane.status.is_empty() {
            ui.weak(&pane.status);
        }
        if let Some(err) = reopen {
            self.show_error(place, err);
        }
    }

    fn editor(&mut self, ui: &mut egui::Ui, place: &Place, emu: &Emu) {
        let pane = &mut self.pane;
        if let Some((path, bytes)) = &pane.info {
            hex_view(ui, path, bytes, &mut pane.listing);
            return;
        }
        let Some(path) = pane.file.clone() else {
            if self.project.is_none() {
                self.empty_state(ui, place);
            } else {
                ui.centered_and_justified(|ui| {
                    ui.weak("Choose a file above, or make one with New.");
                });
            }
            return;
        };
        let Some(buffer) = self.buffers.get_mut(&place.buffer_key(&path)) else {
            return;
        };
        let layouts = &mut self.layout;
        let kind = SourceKind::of(&path);
        if kind == SourceKind::Image && !pane.image_text {
            let image = &mut self.image;
            if let Some(crate::gfx_editor::GfxAction::ShowText) =
                image.ui(ui, editor_id(), &mut buffer.text, &|| emu.screen_capture())
            {
                pane.image_text = true;
            }
            return;
        }
        if kind == SourceKind::Music && !pane.image_text {
            match self.song.ui(ui, editor_id(), &mut buffer.text) {
                Some(crate::mus_editor::MusEditorAction::ShowText) => pane.image_text = true,
                Some(crate::mus_editor::MusEditorAction::TogglePlay) => {
                    self.song_play = Some(if self.music.is_playing() {
                        crate::music_pane::MusicCommand::Stop
                    } else {
                        crate::music_pane::MusicCommand::Play(None)
                    });
                }
                Some(crate::mus_editor::MusEditorAction::Seek(section, row)) => {
                    if self.music.seek(section, row) {
                        self.song_play = Some(crate::music_pane::MusicCommand::Play(None));
                    }
                }
                Some(crate::mus_editor::MusEditorAction::Audition(section, row, ch)) => {
                    self.music.audition(&buffer.text, section, row, ch);
                }
                None => {}
            }
            return;
        }
        if kind == SourceKind::Sound && !pane.image_text {
            match self.sound.ui(ui, editor_id(), &mut buffer.text) {
                Some(crate::sfx_editor::SfxAction::ShowText) => pane.image_text = true,
                Some(crate::sfx_editor::SfxAction::Play(samples)) => {
                    self.sound_preview = Some(samples);
                }
                None => {}
            }
            return;
        }
        let error_line = pane
            .error
            .as_ref()
            .filter(|err| err.file == path)
            .and_then(|err| err.line);
        let font = FontId::monospace(13.0);
        let dark = ui.visuals().dark_mode;
        let id = editor_id();

        if let Some(edit) = pane.edit.take() {
            let selection = egui::TextEdit::load_state(ui.ctx(), id)
                .and_then(|state| state.cursor.char_range())
                .map_or((0, 0), |range| {
                    sorted(range.primary.index, range.secondary.index)
                });
            let edited = match edit {
                LineEdit::Comment => toggle_comment(kind, &buffer.text, selection),
                LineEdit::Indent => Some(indent_lines(&buffer.text, selection, false)),
                LineEdit::Unindent => Some(indent_lines(&buffer.text, selection, true)),
            };
            if let Some((text, range)) = edited {
                buffer.text = text;
                pane.select = Some(range);
            }
        }
        if let Some(line) = pane.goto_line.take() {
            let index = char_index_of_line(&buffer.text, line);
            pane.select = Some((index, index));
        }
        let scroll_to_cursor = if let Some((start, end)) = pane.select.take() {
            let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(start),
                    egui::text::CCursor::new(end),
                )));
            state.store(ui.ctx(), id);
            ui.memory_mut(|m| m.request_focus(id));
            true
        } else {
            false
        };

        egui::ScrollArea::both()
            .id_salt("rtvc_ide_scroll")
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    let gutter_key = GutterKey {
                        lines: buffer.text.split('\n').count().max(1),
                        error_line,
                        weak: ui.visuals().weak_text_color(),
                        error: error_color(ui),
                    };
                    if layouts
                        .gutter
                        .as_ref()
                        .is_none_or(|(key, _)| *key != gutter_key)
                    {
                        layouts.gutter = Some((gutter_key, gutter_job(gutter_key, &font)));
                    }
                    let gutter = layouts.gutter.as_ref().map(|(_, job)| job.clone());
                    let gutter = ui.fonts_mut(|fonts| fonts.layout_job(gutter.unwrap_or_default()));
                    // The editor frame is inset by its margin; match it.
                    ui.vertical(|ui| {
                        ui.add_space(egui::Margin::symmetric(4, 2).top as f32);
                        ui.add(egui::Label::new(gutter).selectable(false));
                    });

                    let text_key = TextKey { kind, dark };
                    let cache = &mut layouts.text;
                    let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, _wrap: f32| {
                        let text = text.as_str();
                        let job = match cache {
                            Some((key, cached, job)) if *key == text_key && cached == text => {
                                job.clone()
                            }
                            _ => {
                                let job = layout_job(kind, text, &font, dark);
                                *cache = Some((text_key, text.to_string(), job.clone()));
                                job
                            }
                        };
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

/// A menu over the folders under `dir`, each a submenu; returns the chosen
/// file.
fn browse_menu(ui: &mut egui::Ui, store: &dyn FileStore, dir: &str) -> Option<String> {
    let entries = match store.list(dir) {
        Ok(entries) => entries,
        Err(err) => {
            ui.label(format!("Cannot list the folder: {err}"));
            return None;
        }
    };
    if entries.is_empty() {
        ui.add_enabled(false, egui::Label::new("(empty)"));
    }
    let mut chosen = None;
    for entry in entries {
        let path = files::join(dir, &entry.name);
        if entry.is_dir {
            if let Some(file) = ui
                .menu_button(format!("{}/", entry.name), |ui| {
                    browse_menu(ui, store, &path)
                })
                .inner
                .flatten()
            {
                chosen = Some(file);
            }
        } else if ui.button(&entry.name).clicked() {
            chosen = Some(path);
        }
    }
    chosen
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Command {
    Save,
    Run { reset: bool, full_screen: bool },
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

fn sorted(a: usize, b: usize) -> (usize, usize) {
    (a.min(b), a.max(b))
}

/// Whether the char range `start..end` covers more than one line.
fn spans_lines(text: &str, start: usize, end: usize) -> bool {
    text.chars()
        .skip(start)
        .take(end.saturating_sub(start))
        .any(|ch| ch == '\n')
}

fn fold(ch: char) -> char {
    ch.to_lowercase().next().unwrap_or(ch)
}

/// Char ranges of the case-insensitive, non-overlapping matches of `query`.
fn matches(text: &str, query: &str) -> Vec<(usize, usize)> {
    let needle: Vec<char> = query.chars().map(fold).collect();
    if needle.is_empty() {
        return Vec::new();
    }
    let hay: Vec<char> = text.chars().map(fold).collect();
    let mut out = Vec::new();
    let mut index = 0;
    while index + needle.len() <= hay.len() {
        if hay[index..index + needle.len()] == needle[..] {
            out.push((index, index + needle.len()));
            index += needle.len();
        } else {
            index += 1;
        }
    }
    out
}

fn count_matches(text: &str, query: &str) -> usize {
    matches(text, query).len()
}

/// The first match starting at or after `from`, or with `backwards` the
/// last one ending at or before it; wraps around the text.
fn find(text: &str, query: &str, from: usize, backwards: bool) -> Option<(usize, usize)> {
    let all = matches(text, query);
    if backwards {
        all.iter()
            .rev()
            .find(|(_, end)| *end <= from)
            .or(all.last())
            .copied()
    } else {
        all.iter()
            .find(|(start, _)| *start >= from)
            .or(all.first())
            .copied()
    }
}

/// The lines touched by the char selection `start..end` as char ranges of
/// whole lines (without the newline). A selection ending at the start of a
/// line does not include that line.
fn selected_lines(text: &str, (start, end): (usize, usize)) -> Vec<(usize, usize)> {
    let mut lines = Vec::new();
    let mut line_start = 0;
    for line in text.split('\n') {
        let line_end = line_start + line.chars().count();
        let touched = if start == end {
            (line_start..=line_end).contains(&start)
        } else {
            start <= line_end && end > line_start
        };
        if touched {
            lines.push((line_start, line_end));
        }
        line_start = line_end + 1;
    }
    lines
}

/// Rebuilds `text` with each selected line passed through `edit`; returns
/// the text and the selection covering the edited lines.
fn edit_lines(
    text: &str,
    selection: (usize, usize),
    mut edit: impl FnMut(&str) -> String,
) -> (String, (usize, usize)) {
    let lines = selected_lines(text, selection);
    let chars: Vec<char> = text.chars().collect();
    let (Some(&(first, _)), Some(&(_, last))) = (lines.first(), lines.last()) else {
        return (text.to_string(), selection);
    };
    let middle: String = chars[first..last].iter().collect();
    let edited: Vec<String> = middle.split('\n').map(&mut edit).collect();
    let edited = edited.join("\n");
    let new_last = first + edited.chars().count();
    let mut out: String = chars[..first].iter().collect();
    out.push_str(&edited);
    out.extend(&chars[last..]);
    (out, (first, new_last))
}

/// Splits a line into the part kept in front of a comment mark and the rest.
type SplitLine = fn(&str) -> (&str, &str);

/// Adds or removes a comment on the selected lines: `!` after the line
/// number for BASIC, `;` at the start for ASM. Removes when every non-empty
/// line already has one. `None` for other files.
fn toggle_comment(
    kind: SourceKind,
    text: &str,
    selection: (usize, usize),
) -> Option<(String, (usize, usize))> {
    // (prefix kept in front, rest)
    fn split_basic(line: &str) -> (&str, &str) {
        let trimmed = line.trim_start();
        let lead = line.len() - trimmed.len();
        let digits = trimmed.bytes().take_while(u8::is_ascii_digit).count();
        let after = &trimmed[digits..];
        let spaces = after.len() - after.trim_start().len();
        line.split_at(lead + digits + spaces)
    }
    fn split_asm(line: &str) -> (&str, &str) {
        line.split_at(line.len() - line.trim_start().len())
    }
    let (split, mark): (SplitLine, char) = match kind {
        SourceKind::Basic => (split_basic, '!'),
        SourceKind::Asm | SourceKind::Music => (split_asm, ';'),
        _ => return None,
    };
    let lines = selected_lines(text, selection);
    let chars: Vec<char> = text.chars().collect();
    let commented = lines
        .iter()
        .map(|&(a, b)| chars[a..b].iter().collect::<String>())
        .filter(|line| !line.trim().is_empty())
        .all(|line| split(&line).1.starts_with(mark));
    Some(edit_lines(text, selection, |line| {
        if line.trim().is_empty() {
            return line.to_string();
        }
        let (head, rest) = split(line);
        if commented {
            let rest = &rest[mark.len_utf8()..];
            format!("{head}{}", rest.strip_prefix(' ').unwrap_or(rest))
        } else {
            format!("{head}{mark} {rest}")
        }
    }))
}

/// Indents the selected non-empty lines by a tab, or removes a leading tab
/// or up to four spaces.
fn indent_lines(text: &str, selection: (usize, usize), unindent: bool) -> (String, (usize, usize)) {
    edit_lines(text, selection, |line| {
        if unindent {
            if let Some(rest) = line.strip_prefix('\t') {
                return rest.to_string();
            }
            let spaces = line.bytes().take(4).take_while(|&b| b == b' ').count();
            line[spaces..].to_string()
        } else if line.is_empty() {
            String::new()
        } else {
            format!("\t{line}")
        }
    })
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
/// Bytes per hex view line for a pane `width` points wide.
fn hex_columns(width: f32, char_width: f32) -> usize {
    // "00000000  " + 16 * "00 " + " " + 16 ASCII characters.
    let wide = (10 + 16 * 3 + 1 + 16) as f32 * char_width;
    if width >= wide { 16 } else { 8 }
}

/// One hex view line: the offset, the bytes in hex, and the same bytes as
/// ASCII with `.` for unprintable ones. A short last line is padded.
fn hex_line(bytes: &[u8], offset: usize, columns: usize) -> String {
    let row = &bytes[offset.min(bytes.len())..(offset + columns).min(bytes.len())];
    let mut line = format!("{offset:08X}  ");
    for column in 0..columns {
        match row.get(column) {
            Some(byte) => line.push_str(&format!("{byte:02X} ")),
            None => line.push_str("   "),
        }
    }
    line.push(' ');
    line.extend(row.iter().map(|&byte| {
        if (0x20..0x7F).contains(&byte) {
            byte as char
        } else {
            '.'
        }
    }));
    line
}

/// A binary file's header line (name, size, CAS type) and, for a CAS with a
/// BASIC program, its listing.
fn binary_header(path: &str, bytes: &[u8]) -> (String, Option<String>) {
    let mut header = format!("{}  {} bytes", files::file_name(path), bytes.len());
    let mut basic = None;
    if path.to_ascii_lowercase().ends_with(".cas")
        && let Some((file_type, _)) = crate::cas::decode_cas_container(bytes)
    {
        header.push_str(&format!("  CAS file type {file_type:02X}H"));
        let payload = bytes
            .get(crate::cas::TVC_CAS_HEADER_LEN..)
            .unwrap_or_default();
        basic = crate::basic::detokenize_program(payload).ok();
    }
    (header, basic)
}

/// A binary file: name, size and CAS type, then a hex dump that draws only
/// the visible lines, so a 720K DSK is cheap. A CAS with a BASIC program can
/// show its listing instead.
fn hex_view(ui: &mut egui::Ui, path: &str, bytes: &[u8], listing: &mut bool) {
    let (header, basic) = binary_header(path, bytes);
    ui.horizontal(|ui| {
        ui.weak(header);
        if basic.is_some() {
            ui.toggle_value(listing, "BASIC listing");
        }
    });
    let font = FontId::monospace(13.0);
    if let Some(text) = basic.filter(|_| *listing) {
        egui::ScrollArea::both()
            .id_salt("rtvc_ide_listing")
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                ui.add(egui::Label::new(egui::RichText::new(text).font(font)).extend());
            });
        return;
    }
    let char_width = ui.fonts_mut(|fonts| fonts.glyph_width(&font, '0'));
    let row_height = ui.fonts_mut(|fonts| fonts.row_height(&font));
    let columns = hex_columns(ui.available_width(), char_width);
    let rows = bytes.len().div_ceil(columns);
    egui::ScrollArea::both()
        .id_salt("rtvc_ide_hex")
        .auto_shrink([false; 2])
        .show_rows(ui, row_height, rows, |ui, range| {
            for row in range {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(hex_line(bytes, row * columns, columns))
                            .font(font.clone()),
                    )
                    .extend(),
                );
            }
        });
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

/// Right-aligned line numbers, the error line in the error colour.
fn gutter_job(key: GutterKey, font: &FontId) -> LayoutJob {
    let digits = key.lines.to_string().len().max(3);
    let mut job = LayoutJob::default();
    let mut text = String::new();
    let flush = |job: &mut LayoutJob, text: &mut String, color| {
        if !text.is_empty() {
            job.append(text, 0.0, egui::TextFormat::simple(font.clone(), color));
            text.clear();
        }
    };
    for line in 1..=key.lines {
        let is_error = Some(line) == key.error_line;
        if is_error {
            flush(&mut job, &mut text, key.weak);
        }
        text.push_str(&format!("{line:>digits$}"));
        if line < key.lines {
            text.push('\n');
        }
        if is_error {
            flush(&mut job, &mut text, key.error);
        }
    }
    flush(&mut job, &mut text, key.weak);
    job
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

/// Writes a build's CAS and, for ASM, its symbols file; returns what was
/// written, for the status line.
fn write_outputs(
    place: &Place,
    cas_path: &str,
    toml_path: &str,
    output: &studio::BuildOutput,
) -> Result<String, String> {
    let mut written = vec![format!(
        "{} ({} bytes)",
        files::file_name(cas_path),
        output.cas.len()
    )];
    place
        .store
        .write(cas_path, &output.cas)
        .map_err(|err| err.to_string())?;
    if let Some(symbols) = &output.symbols {
        place
            .store
            .write(toml_path, symbols.as_bytes())
            .map_err(|err| err.to_string())?;
        written.push(files::file_name(toml_path).to_string());
    }
    Ok(written.join(" and "))
}

#[cfg(test)]
#[path = "ide_tests.rs"]
mod tests;
