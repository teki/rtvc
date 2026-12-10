//! The IDE's music editor for `.mus` songs: a piano roll per section with
//! up to three channels, the section list and play order, and the
//! instruments with the fields the song's player uses. The `.mus` text
//! stays the buffer the IDE saves; every edit writes it again (comments in
//! the file are not kept). Playing goes through the IDE's play row
//! ([`crate::music_pane`]).

use eframe::egui::{self, Color32, Key, Modifiers, Pos2, Rect, Sense, Stroke, Vec2};

use crate::music::{self, CHANNELS, Cell, Engine, Instrument, Kind, MusicError, Section, Song};
use crate::sfx::note_name;

/// Undo steps kept per editor.
const MAX_UNDO: usize = 100;

/// The notes the grid shows, bottom to top: C1 to C8.
const LOW_NOTE: u8 = 24;
const HIGH_NOTE: u8 = 108;

const COLUMN: f32 = 16.0;
const NOTE_ROW: f32 = 5.0;
const DRUM_LANE: f32 = 14.0;
const GAP: f32 = 6.0;
const LABELS: f32 = 14.0;

/// The rows a new section gets.
const NEW_ROWS: usize = 16;

/// Channel colours: melody, bass, chords.
const CHANNEL_COLORS: [Color32; CHANNELS] = [
    Color32::from_rgb(70, 130, 230),
    Color32::from_rgb(60, 170, 80),
    Color32::from_rgb(220, 140, 30),
];

/// What the IDE should do after the editor drew.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusEditorAction {
    /// The text cannot be read as a song; show it as text.
    ShowText,
    /// Start or stop play (Space): play goes on from the play mark.
    TogglePlay,
    /// Move the play mark to this row of this section (the row numbers
    /// under the grid).
    Seek(usize, usize),
    /// A note was placed or moved: play it on its own (section, row,
    /// channel).
    Audition(usize, usize, usize),
}

/// The scale notes snap to, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scale {
    #[default]
    Off,
    Major,
    Minor,
    Pentatonic,
}

impl Scale {
    const ALL: [Scale; 4] = [Scale::Off, Scale::Major, Scale::Minor, Scale::Pentatonic];

    fn label(self) -> &'static str {
        match self {
            Scale::Off => "Any note",
            Scale::Major => "Major",
            Scale::Minor => "Minor",
            Scale::Pentatonic => "Pentatonic",
        }
    }

    fn steps(self) -> &'static [u8] {
        match self {
            Scale::Off => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
            Scale::Major => &[0, 2, 4, 5, 7, 9, 11],
            Scale::Minor => &[0, 2, 3, 5, 7, 8, 10],
            Scale::Pentatonic => &[0, 2, 4, 7, 9],
        }
    }

    /// Whether `note` is in the scale on `key` (0 = C).
    pub fn contains(self, key: u8, note: u8) -> bool {
        self.steps().contains(&((note + 12 - key % 12) % 12))
    }

    /// The scale note nearest `note`, the lower one on a tie.
    pub fn snap(self, key: u8, note: u8) -> u8 {
        (0..12u8)
            .flat_map(|d| [note.checked_sub(d), note.checked_add(d)])
            .flatten()
            .find(|&n| self.contains(key, n))
            .unwrap_or(note)
    }
}

/// Instruments to start from, per engine, as `.mus` text.
fn presets(engine: Engine) -> &'static [(&'static str, &'static str)] {
    match engine {
        Engine::Tier0 => &[
            (
                "Lead (vibrato)",
                "instrument lead\nvol 14 13 12 11 10 | 10\npitch 0 0 0 0 0 0 | 0:1 0:2 0:1 0 0:-1 0:-2 0:-1 0\n",
            ),
            ("Bass", "instrument bass\nvol 15 13 11 | 10\n"),
            ("Pluck", "instrument pluck\nvol 14 10 7 5 3 2 1 0\n"),
            (
                "Major chord",
                "instrument major\nvol 12 11 10 | 9\npitch | 0 4 7 12\n",
            ),
            (
                "Minor chord",
                "instrument minor\nvol 12 11 10 | 9\npitch | 0 3 7 12\n",
            ),
            (
                "Kick drum",
                "instrument kick priority=1 note=C3\nvol 15 13 10 6 0\npitch 0 -4 -8 -12 -16\n",
            ),
            (
                "Snare drum",
                "instrument snare priority=1 note=C5\nvol 14 11 8 5 2\npitch n\n",
            ),
            (
                "Hi-hat",
                "instrument hat priority=1 note=C7\nvol 8 4 0\npitch n\n",
            ),
        ],
        Engine::Adsr3 => &[
            ("Lead (long)", "instrument lead decay=11\n"),
            ("Bass", "instrument bass decay=6\n"),
            ("Pluck (short)", "instrument pluck decay=3\n"),
            ("Pad (very long)", "instrument pad decay=15\n"),
        ],
    }
}

fn preset_instrument(text: &str) -> Instrument {
    music::parse(text)
        .ok()
        .and_then(|song| song.instruments.into_iter().next())
        .unwrap_or_else(|| Instrument::new("inst"))
}

/// Plain-language engine names.
fn engine_label(engine: Engine) -> &'static str {
    match engine {
        Engine::Tier0 => "Game music: 1 voice and drums (tier0)",
        Engine::Adsr3 => "Title music: 3 voices (3ch_adsr)",
    }
}

/// Each note's instrument, per section, row and channel.
fn effective_instruments(song: &Song) -> Vec<Vec<[usize; CHANNELS]>> {
    let mut current = [0; CHANNELS];
    song.sections
        .iter()
        .map(|section| {
            section
                .rows
                .iter()
                .map(|row| {
                    for (ch, cell) in row.cells.iter().enumerate() {
                        if let Some(i) = cell.instrument {
                            current[ch] = i;
                        }
                    }
                    current
                })
                .collect()
        })
        .collect()
}

/// Pins the instrument of every note in `after` that `before` played with
/// another one, apart from the cell at `except`, so an edit changes only
/// the note it is about. Rows must line up.
fn keep_instruments(before: &Song, after: &mut Song, except: Option<(usize, usize, usize)>) {
    let old = effective_instruments(before);
    let new = effective_instruments(after);
    for (s, section) in after.sections.iter_mut().enumerate() {
        for (r, row) in section.rows.iter_mut().enumerate() {
            for (ch, cell) in row.cells.iter_mut().enumerate() {
                let Some(was) = old.get(s).and_then(|rows| rows.get(r)).map(|i| i[ch]) else {
                    continue;
                };
                if matches!(cell.kind, Kind::Note(_))
                    && Some((s, r, ch)) != except
                    && new[s][r][ch] != was
                {
                    cell.instrument = Some(was);
                }
            }
        }
    }
}

enum Drag {
    /// Extending the note or rest placed at this row.
    Extend {
        start: usize,
        last: usize,
    },
    Drum,
    /// Moving the play mark along the row numbers; the last row sent.
    Seek(usize),
}

pub struct MusEditor {
    /// The section and row heard now, when the song plays in the editor.
    pub playing: Option<(usize, usize)>,
    /// Where play goes on from, when it is stopped.
    pub cue: Option<(usize, usize)>,
    /// The section and row the view last followed the play mark to.
    followed: Option<(usize, usize)>,
    song: Option<Song>,
    /// The text `song` was read from or last written as.
    text: String,
    error: Option<MusicError>,
    pub section: usize,
    /// The selected row.
    pub row: usize,
    channel: usize,
    /// The instrument new notes get.
    instrument: usize,
    /// The instrument the drum lane places.
    drum: usize,
    key: u8,
    scale: Scale,
    drag: Option<Drag>,
    /// Text being typed into an instrument's volume and pitch fields.
    vol_text: String,
    pitch_text: String,
    message: Option<String>,
    undo: Vec<Song>,
    redo: Vec<Song>,
    action: Option<MusEditorAction>,
    /// MML pasted on the start screen, and why it did not import.
    mml: String,
    mml_error: Option<String>,
}

impl Default for MusEditor {
    fn default() -> Self {
        Self {
            playing: None,
            cue: None,
            followed: None,
            song: None,
            text: String::new(),
            error: None,
            section: 0,
            row: 0,
            channel: 0,
            instrument: 0,
            drum: 0,
            key: 0,
            scale: Scale::Off,
            drag: None,
            vol_text: String::new(),
            pitch_text: String::new(),
            message: None,
            undo: Vec::new(),
            redo: Vec::new(),
            action: None,
            mml: String::new(),
            mml_error: None,
        }
    }
}

impl MusEditor {
    /// Draws the editor for the `.mus` source `text`, writing it on edits.
    /// Whether a song is shown (not the start screen).
    pub fn has_song(&self) -> bool {
        self.song.is_some()
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        id: egui::Id,
        text: &mut String,
    ) -> Option<MusEditorAction> {
        if *text != self.text || (self.song.is_none() && self.error.is_none()) {
            self.load(text);
        }
        if self.song.is_none() {
            return self.start_ui(ui, text);
        }
        // The view follows the play mark into the next section.
        match self.playing {
            Some((section, _))
                if self.followed.map(|f| f.0) != Some(section)
                    && section < self.song.as_ref().map_or(0, |s| s.sections.len()) =>
            {
                self.section = section;
            }
            None => self.followed = None,
            _ => {}
        }
        self.clamp_selection();
        let before = self.song().clone();

        ui.horizontal_wrapped(|ui| self.song_row(ui));
        ui.horizontal_wrapped(|ui| self.section_row(ui));
        ui.horizontal_wrapped(|ui| self.play_order_row(ui));
        ui.horizontal_wrapped(|ui| self.tool_row(ui));
        self.clamp_selection();
        self.instrument_panel(ui, id);
        self.notes_row(ui);
        ui.separator();
        self.grid(ui, id, &before);

        if *self.song() != before {
            self.message = None;
            let new_text = music::to_text(self.song());
            // Read back, so source lines (for warnings) match the text.
            if let Ok(song) = music::parse(&new_text) {
                self.song = Some(song);
            }
            self.text = new_text.clone();
            *text = new_text;
        }
        self.action.take()
    }

    fn load(&mut self, text: &str) {
        self.text = text.to_string();
        match music::parse(text) {
            Ok(song) if !song.play.is_empty() => {
                self.song = Some(song);
                self.error = None;
            }
            Ok(_) => {
                self.song = None;
                self.error = (!text.trim().is_empty()).then(|| MusicError {
                    line: 1,
                    message: "the file has instruments but no song (effects only)".to_string(),
                });
            }
            Err(err) => {
                self.song = None;
                self.error = (!text.trim().is_empty()).then_some(err);
            }
        }
        self.drag = None;
    }

    /// Shown when the text is empty or not a song.
    fn start_ui(&mut self, ui: &mut egui::Ui, text: &mut String) -> Option<MusEditorAction> {
        let mut action = None;
        ui.vertical_centered(|ui| {
            ui.add_space(24.0);
            if let Some(err) = &self.error {
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    format!("This is not a song the editor can show: {err}"),
                );
                if ui.button("Edit as text").clicked() {
                    action = Some(MusEditorAction::ShowText);
                }
                return;
            }
            ui.label("New song for");
            for engine in Engine::ALL {
                if ui.button(engine_label(engine)).clicked() {
                    *text = music::to_text(&new_song(engine));
                    self.load(text);
                    self.undo.clear();
                    self.redo.clear();
                    self.section = 0;
                    self.row = 0;
                }
            }
            ui.add_space(16.0);
            ui.label("or paste MML (t120 l8 o4 cdeg; A, B, C lines for channels; or MML@...;)");
            ui.add(
                egui::TextEdit::multiline(&mut self.mml)
                    .code_editor()
                    .desired_rows(4)
                    .desired_width(360.0),
            );
            if ui
                .add_enabled(!self.mml.trim().is_empty(), egui::Button::new("Import MML"))
                .on_hover_text(
                    "Notes go on a grid of sixteenths; one channel gives a Tier 0 song, more \
                     give 3ch_adsr. MIDI files import with rtvc-mus --import.",
                )
                .clicked()
            {
                match crate::mus_import::import_mml(&self.mml) {
                    Ok(song) => {
                        *text = music::to_text(&song);
                        self.load(text);
                        self.undo.clear();
                        self.redo.clear();
                        self.section = 0;
                        self.row = 0;
                        self.mml.clear();
                        self.mml_error = None;
                    }
                    Err(err) => self.mml_error = Some(format!("MML {err}")),
                }
            }
            if let Some(err) = &self.mml_error {
                ui.colored_label(ui.visuals().error_fg_color, err);
            }
        });
        action
    }

    fn song(&mut self) -> &mut Song {
        self.song.as_mut().unwrap_or_else(|| unreachable!())
    }

    fn clamp_selection(&mut self) {
        let (sections, instruments) = {
            let song = self.song();
            (song.sections.len(), song.instruments.len())
        };
        self.section = self.section.min(sections.saturating_sub(1));
        let section = self.section;
        let rows = self.song().sections[section].rows.len();
        self.row = self.row.min(rows.saturating_sub(1));
        self.channel = self.channel.min(CHANNELS - 1);
        self.instrument = self.instrument.min(instruments.saturating_sub(1));
        self.drum = self.drum.min(instruments.saturating_sub(1));
    }

    fn push_undo(&mut self, state: Song) {
        self.undo.push(state);
        if self.undo.len() > MAX_UNDO {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Records the song before an edit, as one undo step.
    fn edit(&mut self) {
        let snapshot = self.song().clone();
        self.push_undo(snapshot);
    }

    pub(crate) fn undo_step(&mut self) {
        if let Some(previous) = self.undo.pop() {
            let current = std::mem::replace(self.song(), previous);
            self.redo.push(current);
            self.clamp_selection();
        }
    }

    pub(crate) fn redo_step(&mut self) {
        if let Some(next) = self.redo.pop() {
            let current = std::mem::replace(self.song(), next);
            self.undo.push(current);
            self.clamp_selection();
        }
    }

    // --------------------------------------------------------------
    // Edits (callers record undo)
    // --------------------------------------------------------------

    fn cell(&mut self, row: usize, ch: usize) -> Option<&mut Cell> {
        let section = self.section;
        self.song()
            .sections
            .get_mut(section)?
            .rows
            .get_mut(row)
            .map(|r| &mut r.cells[ch])
    }

    /// Places a note with the editor's instrument on the channel; other
    /// notes keep their instruments.
    pub(crate) fn set_note(&mut self, row: usize, ch: usize, note: u8) {
        let section = self.section;
        let before = self.song().clone();
        if before.instruments.is_empty() || row >= before.sections[section].rows.len() {
            return;
        }
        let instrument = self.instrument;
        let wanted = (before.instrument_at(section, row, ch) != instrument).then_some(instrument);
        if let Some(cell) = self.cell(row, ch) {
            cell.kind = Kind::Note(note);
            if wanted.is_some() {
                cell.instrument = wanted;
            }
        }
        keep_instruments(&before, self.song(), Some((section, row, ch)));
    }

    pub(crate) fn set_rest(&mut self, row: usize, ch: usize) {
        self.set_kind(row, ch, Kind::Rest);
    }

    /// Removes the note or rest at the row: the one before goes on.
    pub(crate) fn erase(&mut self, row: usize, ch: usize) {
        self.set_kind(row, ch, Kind::Hold);
    }

    fn set_kind(&mut self, row: usize, ch: usize, kind: Kind) {
        let section = self.section;
        let before = self.song().clone();
        if let Some(cell) = self.cell(row, ch) {
            cell.kind = kind;
            if kind == Kind::Hold {
                cell.instrument = None;
            }
        }
        keep_instruments(&before, self.song(), None);
        let _ = section;
    }

    /// Makes rows `from..=to` hold the note or rest before them.
    pub(crate) fn extend(&mut self, from: usize, to: usize, ch: usize) {
        let before = self.song().clone();
        for row in from..=to {
            if let Some(cell) = self.cell(row, ch) {
                cell.kind = Kind::Hold;
                cell.instrument = None;
            }
        }
        keep_instruments(&before, self.song(), None);
    }

    /// Moves the note sounding at the row by `semitones`.
    pub(crate) fn shift_note(&mut self, row: usize, ch: usize, semitones: i32) {
        let section = self.section;
        let Some((note, start)) = self.song().sounding(section, row, ch) else {
            return;
        };
        let note = (i32::from(note) + semitones).clamp(i32::from(LOW_NOTE), i32::from(HIGH_NOTE));
        if let Some(cell) = self.cell(start, ch) {
            cell.kind = Kind::Note(note as u8);
        }
    }

    /// Adds or removes the editor's drum at the row (channel 1).
    pub(crate) fn toggle_drum(&mut self, row: usize) {
        let drum = self.drum;
        if self.song().instruments.is_empty() {
            return;
        }
        if let Some(cell) = self.cell(row, 0) {
            if let Some(at) = cell.drums.iter().position(|&d| d == drum) {
                cell.drums.remove(at);
            } else {
                cell.drums.push(drum);
            }
        }
    }

    /// Sets the selected section's length, adding or dropping rows at the
    /// end.
    pub(crate) fn set_rows(&mut self, rows: usize) {
        let section = self.section;
        let before = self.song().clone();
        self.song().sections[section]
            .rows
            .resize(rows.clamp(1, 1024), Song::empty_row());
        if rows >= before.sections[section].rows.len() {
            keep_instruments(&before, self.song(), None);
        }
    }

    /// Adds an empty section, puts it at the end of the play order and
    /// selects it. `copy` copies the selected section's rows.
    pub(crate) fn add_section(&mut self, copy: bool) {
        let rows = if copy {
            let section = self.section;
            self.song().sections[section].rows.clone()
        } else {
            vec![Song::empty_row(); NEW_ROWS]
        };
        let song = self.song();
        let name = ('a'..='z')
            .map(String::from)
            .chain((1..).map(|n| format!("s{n}")))
            .find(|name| {
                !song
                    .sections
                    .iter()
                    .any(|s| s.name.eq_ignore_ascii_case(name))
            })
            .unwrap_or_default();
        let before = song.clone();
        song.sections.push(Section {
            name,
            rows,
            line: 0,
        });
        let index = song.sections.len() - 1;
        song.play.push(index);
        keep_instruments(&before, song, None);
        self.section = index;
        self.row = 0;
    }

    pub(crate) fn delete_section(&mut self) {
        let section = self.section;
        if let Err(message) = self.song().remove_section(section) {
            self.message = Some(format!("Cannot delete the section: {message}."));
        }
        self.clamp_selection();
    }

    /// Moves the play order entry at `at` by `by` places.
    pub(crate) fn move_play(&mut self, at: usize, by: isize) {
        let song = self.song();
        let to = at as isize + by;
        if to < 0 || to as usize >= song.play.len() {
            return;
        }
        let loop_section_at = song.loop_at;
        song.play.swap(at, to as usize);
        if loop_section_at == at {
            song.loop_at = to as usize;
        } else if loop_section_at == to as usize {
            song.loop_at = at;
        }
    }

    pub(crate) fn remove_play(&mut self, at: usize) {
        let song = self.song();
        if song.play.len() <= 1 || at >= song.play.len() {
            return;
        }
        song.play.remove(at);
        if song.loop_at > at || song.loop_at >= song.play.len() {
            song.loop_at = song.loop_at.saturating_sub(1);
        }
    }

    /// Adds a preset (or empty) instrument and selects it.
    pub(crate) fn add_instrument(&mut self, mut instrument: Instrument) {
        let song = self.song();
        if song.instruments.len() >= music::MAX_INSTRUMENTS {
            self.message = Some(format!(
                "A song has at most {} instruments.",
                music::MAX_INSTRUMENTS
            ));
            return;
        }
        let base = instrument.name.clone();
        instrument.name = (1..)
            .map(|n| {
                if n == 1 {
                    base.clone()
                } else {
                    format!("{base}{n}")
                }
            })
            .find(|name| {
                !song
                    .instruments
                    .iter()
                    .any(|i| i.name.eq_ignore_ascii_case(name))
            })
            .unwrap_or(base);
        song.instruments.push(instrument);
        self.instrument = song.instruments.len() - 1;
    }

    pub(crate) fn delete_instrument(&mut self) {
        let index = self.instrument;
        if self.song().instruments.len() <= 1 {
            self.message = Some("A song keeps one instrument.".to_string());
            return;
        }
        match self.song().remove_instrument(index) {
            Ok(()) => self.clamp_selection(),
            Err(message) => self.message = Some(format!("Cannot delete: {message}.")),
        }
    }

    // --------------------------------------------------------------
    // Rows of controls
    // --------------------------------------------------------------

    fn song_row(&mut self, ui: &mut egui::Ui) {
        let snapshot = self.song().clone();
        let mut engine = snapshot.engine;
        egui::ComboBox::from_id_salt(ui.id().with("mus_engine"))
            .selected_text(engine_label(engine))
            .show_ui(ui, |ui| {
                for e in Engine::ALL {
                    ui.selectable_value(&mut engine, e, engine_label(e))
                        .on_hover_text(e.profile().cpu);
                }
            })
            .response
            .on_hover_text(
                "The player the song is written for. Settings it does not use are kept.",
            );
        if engine != snapshot.engine {
            self.push_undo(snapshot.clone());
            self.song().engine = engine;
        }
        if engine.profile().channels == 1 {
            let mut voice = snapshot.voice;
            ui.label("plays");
            for (ch, color) in CHANNEL_COLORS.iter().enumerate() {
                let text = egui::RichText::new(format!("{}", ch + 1)).color(*color);
                ui.selectable_value(&mut voice, ch, text)
                    .on_hover_text(format!("This player plays one channel: channel {}", ch + 1));
            }
            if voice != snapshot.voice {
                self.push_undo(snapshot.clone());
                self.song().voice = voice;
            }
        }
        let undo_once = |editor: &mut Self, response: &egui::Response| {
            if response.drag_started() || !response.dragged() {
                editor.push_undo(snapshot.clone());
            }
        };
        let mut speed = snapshot.speed;
        let response = ui
            .add(
                egui::DragValue::new(&mut speed)
                    .range(1..=255)
                    .speed(0.1)
                    .prefix("Speed "),
            )
            .on_hover_text("Ticks (20 ms) per row: smaller is faster");
        if response.changed() {
            undo_once(self, &response);
            let song = self.song();
            if song.groove == song.speed {
                song.groove = speed;
            }
            song.speed = speed;
        }
        if engine.profile().groove {
            let mut groove = snapshot.groove;
            let response = ui
                .add(
                    egui::DragValue::new(&mut groove)
                        .range(1..=255)
                        .speed(0.1)
                        .prefix("Swing "),
                )
                .on_hover_text("Ticks of every second row; the same as Speed for an even beat");
            if response.changed() {
                undo_once(self, &response);
                self.song().groove = groove;
            }
        }
        ui.separator();
        if ui
            .add_enabled(!self.undo.is_empty(), egui::Button::new("Undo"))
            .clicked()
        {
            self.undo_step();
        }
        if ui
            .add_enabled(!self.redo.is_empty(), egui::Button::new("Redo"))
            .clicked()
        {
            self.redo_step();
        }
        ui.separator();
        let options = crate::mus_basic::BasicOptions::default();
        let hint = match snapshot.engine {
            Engine::Tier0 => {
                "EXT 0 plays it in the background, EXT 1 stops it, EXT 3,N plays instrument N"
            }
            Engine::Adsr3 => "EXT 0 plays it until a key is pressed",
        };
        if ui
            .button("Copy BASIC")
            .on_hover_text(format!(
                "Copy BASIC lines that load and play this song: lines {}-{} go before your \
                 program, DATA from line {}. {hint}.",
                options.start,
                options.start + 6,
                options.data
            ))
            .clicked()
        {
            match crate::mus_basic::basic_lines(&snapshot, options) {
                Ok(export) => {
                    ui.ctx().copy_text(export.lines.join("\n") + "\n");
                    self.message = Some(format!(
                        "Copied {} BASIC lines; they reserve {} bytes below the program. {hint}.",
                        export.lines.len(),
                        export.reserved
                    ));
                }
                Err(err) => self.message = Some(format!("Cannot export: {}", err.message)),
            }
        }
    }

    fn section_row(&mut self, ui: &mut egui::Ui) {
        let snapshot = self.song().clone();
        ui.label("Section");
        let current = snapshot.sections[self.section].name.clone();
        egui::ComboBox::from_id_salt(ui.id().with("mus_section"))
            .selected_text(current)
            .width(80.0)
            .show_ui(ui, |ui| {
                for (index, section) in snapshot.sections.iter().enumerate() {
                    if ui
                        .selectable_value(&mut self.section, index, &section.name)
                        .clicked()
                    {
                        self.row = 0;
                    }
                }
            });
        if ui
            .button("+")
            .on_hover_text("Add an empty section at the end of the play order")
            .clicked()
        {
            self.edit();
            self.add_section(false);
        }
        if ui
            .button("Copy")
            .on_hover_text("Add a copy of this section at the end of the play order")
            .clicked()
        {
            self.edit();
            self.add_section(true);
        }
        if ui
            .add_enabled(snapshot.sections.len() > 1, egui::Button::new("−"))
            .on_hover_text("Delete this section")
            .clicked()
        {
            self.edit();
            self.delete_section();
        }
        let index = self.section;
        let Some(section) = snapshot.sections.get(index) else {
            return;
        };
        let mut name = section.name.clone();
        if ui
            .add(egui::TextEdit::singleline(&mut name).desired_width(70.0))
            .on_hover_text("The section's name")
            .changed()
        {
            let taken = snapshot
                .sections
                .iter()
                .enumerate()
                .any(|(i, s)| i != index && s.name.eq_ignore_ascii_case(&name));
            if music::valid_name(&name) && !taken {
                self.push_undo(snapshot.clone());
                self.song().sections[index].name = name;
            }
        }
        let mut rows = section.rows.len();
        let response = ui
            .add(
                egui::DragValue::new(&mut rows)
                    .range(1..=1024)
                    .speed(0.1)
                    .prefix("Rows "),
            )
            .on_hover_text("The section's length in rows");
        if response.changed() {
            if response.drag_started() || !response.dragged() {
                self.push_undo(snapshot.clone());
            }
            self.set_rows(rows);
        }
    }

    fn play_order_row(&mut self, ui: &mut egui::Ui) {
        let snapshot = self.song().clone();
        let loop_point = snapshot.engine.profile().loop_point;
        ui.label("Play order");
        let mut action = None;
        for (at, &section) in snapshot.play.iter().enumerate() {
            let mut label = snapshot.sections[section].name.clone();
            if at == snapshot.loop_at && at > 0 && loop_point {
                label = format!("↻ {label}");
            }
            let response = ui
                .selectable_label(section == self.section, label)
                .on_hover_text("Click to edit; right-click to move, remove or loop from here");
            if response.clicked() {
                self.section = section;
                self.row = 0;
            }
            response.context_menu(|ui| {
                if ui.button("Move left").clicked() {
                    action = Some((at, -1));
                    ui.close();
                }
                if ui.button("Move right").clicked() {
                    action = Some((at, 1));
                    ui.close();
                }
                if loop_point && ui.button("Loop from here").clicked() {
                    action = Some((at, 2));
                    ui.close();
                }
                if ui
                    .add_enabled(snapshot.play.len() > 1, egui::Button::new("Remove"))
                    .clicked()
                {
                    action = Some((at, 0));
                    ui.close();
                }
            });
        }
        if ui
            .button("+")
            .on_hover_text("Play the selected section once more at the end")
            .clicked()
        {
            self.edit();
            let section = self.section;
            self.song().play.push(section);
        }
        if let Some((at, what)) = action {
            self.edit();
            match what {
                0 => self.remove_play(at),
                2 => self.song().loop_at = at,
                by => self.move_play(at, by as isize),
            }
        }
    }

    fn tool_row(&mut self, ui: &mut egui::Ui) {
        let snapshot = self.song().clone();
        let profile = snapshot.engine.profile();
        ui.label("Channel");
        for ch in 0..CHANNELS {
            let text = egui::RichText::new(format!("{}", ch + 1)).color(CHANNEL_COLORS[ch]);
            let hint = if profile.channels == 1 && snapshot.plays_channel(ch) {
                "The channel this player plays"
            } else if snapshot.plays_channel(ch) {
                ["Melody", "Second voice (bass)", "Third voice (chords)"][ch]
            } else {
                "Not played by this player (kept for others)"
            };
            if ui
                .selectable_label(self.channel == ch, text)
                .on_hover_text(hint)
                .clicked()
            {
                self.channel = ch;
            }
        }
        ui.separator();
        ui.label("Instrument");
        let names: Vec<String> = snapshot
            .instruments
            .iter()
            .map(|i| i.name.clone())
            .collect();
        egui::ComboBox::from_id_salt(ui.id().with("mus_instrument"))
            .selected_text(
                names
                    .get(self.instrument)
                    .cloned()
                    .unwrap_or_else(|| "(none)".into()),
            )
            .width(80.0)
            .show_ui(ui, |ui| {
                for (index, name) in names.iter().enumerate() {
                    ui.selectable_value(&mut self.instrument, index, name);
                }
            })
            .response
            .on_hover_text("New notes get this instrument");
        let mut added = None;
        ui.menu_button("Add…", |ui| {
            for (label, text) in presets(snapshot.engine) {
                if ui.button(*label).clicked() {
                    added = Some(preset_instrument(text));
                    ui.close();
                }
            }
            ui.separator();
            if ui.button("Empty instrument").clicked() {
                added = Some(Instrument::new("inst"));
                ui.close();
            }
        })
        .response
        .on_hover_text("Add an instrument made for this player");
        if let Some(instrument) = added {
            self.edit();
            self.add_instrument(instrument);
        }
        if profile.drums && !names.is_empty() {
            ui.separator();
            ui.label("Drum");
            egui::ComboBox::from_id_salt(ui.id().with("mus_drum"))
                .selected_text(names.get(self.drum).cloned().unwrap_or_default())
                .width(70.0)
                .show_ui(ui, |ui| {
                    for (index, name) in names.iter().enumerate() {
                        ui.selectable_value(&mut self.drum, index, name);
                    }
                })
                .response
                .on_hover_text("Click the drum lane under the notes to add or remove this drum");
        }
        ui.separator();
        egui::ComboBox::from_id_salt(ui.id().with("mus_key"))
            .selected_text(note_name(60 + self.key).trim_end_matches('4').to_string())
            .width(40.0)
            .show_ui(ui, |ui| {
                for key in 0..12 {
                    let name = note_name(60 + key).trim_end_matches('4').to_string();
                    ui.selectable_value(&mut self.key, key, name);
                }
            })
            .response
            .on_hover_text("The key of the scale");
        egui::ComboBox::from_id_salt(ui.id().with("mus_scale"))
            .selected_text(self.scale.label())
            .width(90.0)
            .show_ui(ui, |ui| {
                for scale in Scale::ALL {
                    ui.selectable_value(&mut self.scale, scale, scale.label());
                }
            })
            .response
            .on_hover_text("Notes snap to the scale, and notes outside it are shaded");
    }

    /// The selected instrument's settings, for the song's player.
    fn instrument_panel(&mut self, ui: &mut egui::Ui, id: egui::Id) {
        let snapshot = self.song().clone();
        let index = self.instrument;
        let Some(instrument) = snapshot.instruments.get(index) else {
            ui.weak("No instruments yet: add one with Add….");
            return;
        };
        let profile = snapshot.engine.profile();
        egui::CollapsingHeader::new(format!("Instrument {}", instrument.name))
            .id_salt(id.with("mus_instrument_panel"))
            .default_open(false)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let mut name = instrument.name.clone();
                    if ui
                        .add(egui::TextEdit::singleline(&mut name).desired_width(70.0))
                        .on_hover_text("The instrument's name")
                        .changed()
                    {
                        let taken = snapshot
                            .instruments
                            .iter()
                            .enumerate()
                            .any(|(i, s)| i != index && s.name.eq_ignore_ascii_case(&name));
                        if music::valid_name(&name) && !taken {
                            self.push_undo(snapshot.clone());
                            self.song().instruments[index].name = name;
                        }
                    }
                    if ui.button("Delete").on_hover_text("Delete this instrument if no note uses it").clicked() {
                        self.edit();
                        self.delete_instrument();
                    }
                    let undo_once = |editor: &mut Self, response: &egui::Response| {
                        if response.drag_started() || !response.dragged() {
                            editor.push_undo(snapshot.clone());
                        }
                    };
                    if profile.decay {
                        let mut decay = instrument.decay.unwrap_or(music::DEFAULT_DECAY);
                        let response = ui
                            .add(egui::Slider::new(&mut decay, 0..=15).text("Length"))
                            .on_hover_text("How long a note rings: 0 is a click, 15 rings longest");
                        if response.changed() {
                            undo_once(self, &response);
                            self.song().instruments[index].decay = Some(decay);
                        }
                    }
                    if profile.tables {
                        let mut priority = instrument.priority;
                        let response = ui
                            .add(egui::DragValue::new(&mut priority).range(0..=255).speed(0.1).prefix("Priority "))
                            .on_hover_text("As a drum or effect: a higher one cuts in over a lower one");
                        if response.changed() {
                            undo_once(self, &response);
                            self.song().instruments[index].priority = priority;
                        }
                        let mut note = instrument.note;
                        let response = ui
                            .add(
                                egui::DragValue::new(&mut note)
                                    .range(LOW_NOTE..=HIGH_NOTE)
                                    .speed(0.2)
                                    .custom_formatter(|v, _| note_name(v as u8))
                                    .custom_parser(|t| crate::sfx::parse_note(t.trim()).map(f64::from))
                                    .prefix("Drum note "),
                            )
                            .on_hover_text("The note it plays as a drum or effect");
                        if response.changed() {
                            undo_once(self, &response);
                            self.song().instruments[index].note = note;
                        }
                        let mut slide = instrument.slide;
                        let response = ui
                            .add(egui::DragValue::new(&mut slide).range(-32..=31).speed(0.1).prefix("Slide "))
                            .on_hover_text("Fine pitch steps added every tick: up or down");
                        if response.changed() {
                            undo_once(self, &response);
                            self.song().instruments[index].slide = slide;
                        }
                    }
                });
                if profile.tables {
                    let vol_id = id.with("mus_vol");
                    let pitch_id = id.with("mus_pitch");
                    if !ui.memory(|m| m.has_focus(vol_id)) {
                        self.vol_text = music::vol_text(instrument);
                    }
                    if !ui.memory(|m| m.has_focus(pitch_id)) {
                        self.pitch_text = music::pitch_text(instrument);
                    }
                    for (label, field_id, is_vol) in [("Volume", vol_id, true), ("Pitch", pitch_id, false)] {
                        ui.horizontal(|ui| {
                            ui.label(label);
                            let text = if is_vol { &mut self.vol_text } else { &mut self.pitch_text };
                            let mut trial = instrument.clone();
                            let result = if is_vol {
                                music::set_vol_text(&mut trial, text)
                            } else {
                                music::set_pitch_text(&mut trial, text)
                            };
                            let mut edit = egui::TextEdit::singleline(text).id(field_id).desired_width(260.0);
                            if result.is_err() {
                                edit = edit.text_color(ui.visuals().error_fg_color);
                            }
                            let hint = if is_vol {
                                "One volume (0-15) per tick; 10x4 is four ticks of 10; | marks where it repeats from. Without |, the note fades out at the end."
                            } else {
                                "Semitones per tick (0 4 7 is a major chord as an arpeggio), :n adds fine steps, n is noise; | marks where it repeats from."
                            };
                            let response = ui.add(edit).on_hover_text(hint);
                            if response.changed()
                                && let Ok(()) = result
                                && trial != *instrument
                            {
                                self.push_undo(snapshot.clone());
                                self.song().instruments[index] = trial;
                            }
                            if let Err(message) = result {
                                ui.colored_label(ui.visuals().error_fg_color, message);
                            }
                        });
                    }
                }
            });
    }

    /// The editor's message, warnings, or a hint.
    fn notes_row(&mut self, ui: &mut egui::Ui) {
        // Shown until the next edit.
        if let Some(message) = &self.message {
            ui.colored_label(ui.visuals().warn_fg_color, message);
            return;
        }
        let warnings = music::check(self.song());
        match warnings.as_slice() {
            [] => {
                ui.weak(
                    "Click to place a note, drag right to hold it, right-click for a rest. \
                     Arrows select and move notes (Shift: an octave); Delete erases; Space plays and stops. Click the row numbers to move the play mark.",
                );
            }
            [first, rest @ ..] => {
                let text = if rest.is_empty() {
                    first.message.clone()
                } else {
                    format!("{} (and {} more)", first.message, rest.len())
                };
                let all: Vec<String> = warnings.iter().map(|w| w.message.clone()).collect();
                ui.colored_label(ui.visuals().warn_fg_color, text)
                    .on_hover_text(all.join("\n"));
            }
        }
    }

    // --------------------------------------------------------------
    // The grid
    // --------------------------------------------------------------

    fn keys(&mut self, ui: &mut egui::Ui) {
        let rows = {
            let section = self.section;
            self.song().sections[section].rows.len()
        };
        let ch = self.channel;
        let mut play = false;
        ui.input_mut(|input| {
            if input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
                || input.consume_key(Modifiers::COMMAND, Key::Y)
            {
                self.redo_step();
            } else if input.consume_key(Modifiers::COMMAND, Key::Z) {
                self.undo_step();
            }
            if input.consume_key(Modifiers::NONE, Key::Space) {
                play = true;
            }
            while input.consume_key(Modifiers::NONE, Key::ArrowLeft) {
                self.row = self.row.saturating_sub(1);
            }
            while input.consume_key(Modifiers::NONE, Key::ArrowRight) {
                self.row = (self.row + 1).min(rows.saturating_sub(1));
            }
            for (key, semitones) in [(Key::ArrowUp, 1), (Key::ArrowDown, -1)] {
                for (modifiers, scale) in [(Modifiers::NONE, 1), (Modifiers::SHIFT, 12)] {
                    while input.consume_key(modifiers, key) {
                        self.edit();
                        self.shift_note(self.row, ch, semitones * scale);
                        let (section, row) = (self.section, self.row);
                        if let Some((_, start)) = self.song().sounding(section, row, ch) {
                            self.action = Some(MusEditorAction::Audition(self.section, start, ch));
                        }
                    }
                }
            }
            if input.consume_key(Modifiers::NONE, Key::Delete)
                || input.consume_key(Modifiers::NONE, Key::Backspace)
            {
                self.edit();
                self.erase(self.row, ch);
            }
            if input.consume_key(Modifiers::NONE, Key::Period) {
                self.edit();
                self.set_rest(self.row, ch);
            }
        });
        if play {
            self.action = Some(MusEditorAction::TogglePlay);
        }
    }

    fn grid(&mut self, ui: &mut egui::Ui, id: egui::Id, before: &Song) {
        let grid_id = id.with("mus_grid");
        if ui.memory(|m| m.has_focus(grid_id)) {
            self.keys(ui);
        }
        self.clamp_selection();
        let song = self.song().clone();
        let profile = song.engine.profile();
        let section = self.section;
        let rows = song.sections[section].rows.len();
        let notes = usize::from(HIGH_NOTE - LOW_NOTE + 1);
        let pitch_height = notes as f32 * NOTE_ROW;
        let drum_height = if profile.drums { GAP + DRUM_LANE } else { 0.0 };
        let size = Vec2::new(COLUMN * rows as f32, pitch_height + drum_height + LABELS);
        egui::ScrollArea::both()
            .id_salt(id.with("mus_scroll"))
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                let response = ui
                    .interact(rect, grid_id, Sense::click_and_drag())
                    .on_hover_cursor(egui::CursorIcon::Crosshair);
                if response.has_focus() {
                    ui.memory_mut(|m| {
                        m.set_focus_lock_filter(
                            grid_id,
                            egui::EventFilter {
                                tab: false,
                                horizontal_arrows: true,
                                vertical_arrows: true,
                                escape: false,
                            },
                        )
                    });
                }
                let pitch_rect =
                    Rect::from_min_size(rect.min, Vec2::new(rect.width(), pitch_height));
                let drum_rect = Rect::from_min_size(
                    Pos2::new(rect.left(), pitch_rect.bottom() + GAP),
                    Vec2::new(rect.width(), DRUM_LANE),
                );
                let last_row = rows.saturating_sub(1);
                let column_of =
                    |x: f32| (((x - rect.left()) / COLUMN).floor().max(0.0) as usize).min(last_row);
                let note_at = |pos: Pos2| {
                    let row = ((pos.y - pitch_rect.top()) / NOTE_ROW)
                        .floor()
                        .clamp(0.0, notes as f32 - 1.0);
                    HIGH_NOTE - row as u8
                };

                let (pressed, down, secondary, pos) = ui.input(|i| {
                    (
                        i.pointer.any_pressed(),
                        i.pointer.any_down(),
                        i.pointer.secondary_down() || i.pointer.secondary_pressed(),
                        i.pointer.interact_pos(),
                    )
                });
                let ch = self.channel;
                if pressed
                    && response.contains_pointer()
                    && let Some(pos) = pos
                {
                    response.request_focus();
                    let row = column_of(pos.x);
                    self.row = row;
                    if pos.y <= pitch_rect.bottom() {
                        self.push_undo(before.clone());
                        if secondary {
                            self.set_rest(row, ch);
                        } else {
                            let note = self.scale.snap(self.key, note_at(pos));
                            self.set_note(row, ch, note);
                            self.action = Some(MusEditorAction::Audition(section, row, ch));
                        }
                        self.drag = Some(Drag::Extend {
                            start: row,
                            last: row,
                        });
                    } else if pos.y >= rect.bottom() - LABELS {
                        self.action = Some(MusEditorAction::Seek(section, row));
                        self.drag = Some(Drag::Seek(row));
                    } else if profile.drums && pos.y >= drum_rect.top() - GAP / 2.0 {
                        self.push_undo(before.clone());
                        self.toggle_drum(row);
                        self.drag = Some(Drag::Drum);
                    }
                }
                if !down {
                    self.drag = None;
                }
                if let Some(Drag::Seek(last)) = self.drag
                    && let Some(pos) = pos
                {
                    let row = column_of(pos.x);
                    if row != last {
                        self.action = Some(MusEditorAction::Seek(section, row));
                        self.drag = Some(Drag::Seek(row));
                    }
                }
                if let Some(Drag::Extend { start, last }) = self.drag
                    && let Some(pos) = pos
                {
                    let row = column_of(pos.x);
                    if row > last {
                        self.extend(last + 1, row, ch);
                        self.drag = Some(Drag::Extend { start, last: row });
                    }
                    self.row = row.max(start);
                }

                // Draw what the edits above left.
                let song = self.song().clone();
                let rows_now = &song.sections[section].rows;
                let painter = ui.painter_at(rect);
                let visuals = ui.visuals();
                let dark = visuals.dark_mode;
                let back = if dark {
                    Color32::from_gray(24)
                } else {
                    Color32::from_gray(236)
                };
                let shade = if dark {
                    Color32::from_gray(16)
                } else {
                    Color32::from_gray(222)
                };
                let line = if dark {
                    Color32::from_gray(48)
                } else {
                    Color32::from_gray(212)
                };
                let beat = if dark {
                    Color32::from_gray(40)
                } else {
                    Color32::from_gray(220)
                };
                painter.rect_filled(pitch_rect, 0.0, back);
                if self.scale != Scale::Off {
                    for note in LOW_NOTE..=HIGH_NOTE {
                        if !self.scale.contains(self.key, note) {
                            let top = pitch_rect.top() + f32::from(HIGH_NOTE - note) * NOTE_ROW;
                            painter.rect_filled(
                                Rect::from_x_y_ranges(pitch_rect.x_range(), top..=top + NOTE_ROW),
                                0.0,
                                shade,
                            );
                        }
                    }
                }
                for r in (0..=rows).step_by(4) {
                    let x = rect.left() + r as f32 * COLUMN;
                    let stroke = if r % 16 == 0 { line } else { beat };
                    painter.vline(x, pitch_rect.y_range(), Stroke::new(1.0_f32, stroke));
                }
                for note in (LOW_NOTE..=HIGH_NOTE).filter(|note| note % 12 == 0) {
                    let y = pitch_rect.top() + f32::from(HIGH_NOTE - note + 1) * NOTE_ROW;
                    painter.hline(pitch_rect.x_range(), y, Stroke::new(1.0_f32, line));
                    painter.text(
                        Pos2::new(pitch_rect.left() + 2.0, y - 1.0),
                        egui::Align2::LEFT_BOTTOM,
                        note_name(note),
                        egui::FontId::proportional(9.0),
                        visuals.weak_text_color(),
                    );
                }
                let selected = Rect::from_x_y_ranges(
                    rect.left() + self.row as f32 * COLUMN
                        ..=rect.left() + (self.row + 1) as f32 * COLUMN,
                    rect.y_range(),
                );
                painter.rect_filled(
                    selected,
                    0.0,
                    visuals.selection.bg_fill.gamma_multiply(0.25),
                );
                // The play mark: where the music is, or where it goes on.
                let mark = match (self.playing, self.cue) {
                    (Some(at), _) => Some((at, 1.0)),
                    (None, Some(at)) => Some((at, 0.5)),
                    (None, None) => None,
                };
                if let Some(((at, row), alpha)) = mark
                    && at == section
                    && row < rows
                {
                    let x = rect.left() + (row as f32 + 0.5) * COLUMN;
                    // Keep the moving mark in view (only sideways).
                    if self.playing.is_some() && self.followed != Some((at, row)) {
                        self.followed = Some((at, row));
                        ui.scroll_to_rect(
                            Rect::from_x_y_ranges(
                                x - COLUMN..=x + 4.0 * COLUMN,
                                ui.clip_rect().y_range(),
                            ),
                            None,
                        );
                    }
                    painter.vline(
                        x,
                        rect.y_range(),
                        egui::Stroke::new(2.0_f32, visuals.warn_fg_color.gamma_multiply(alpha)),
                    );
                }

                let x_of = |r: usize| rect.left() + r as f32 * COLUMN;
                let order: Vec<usize> = (0..CHANNELS).filter(|&c| c != ch).chain([ch]).collect();
                for c in order {
                    let played = song.plays_channel(c);
                    let alpha = match (c == ch, played) {
                        (true, true) => 1.0,
                        (true, false) => 0.6,
                        (false, true) => 0.35,
                        (false, false) => 0.15,
                    };
                    let color = CHANNEL_COLORS[c].gamma_multiply(alpha);
                    let mut r = 0;
                    while r < rows_now.len() {
                        let cell = &rows_now[r].cells[c];
                        let mut end = r + 1;
                        while end < rows_now.len() && rows_now[end].cells[c].kind == Kind::Hold {
                            end += 1;
                        }
                        match cell.kind {
                            Kind::Note(n) => {
                                let n = n.clamp(LOW_NOTE, HIGH_NOTE);
                                let top = pitch_rect.top() + f32::from(HIGH_NOTE - n) * NOTE_ROW;
                                let bar = Rect::from_x_y_ranges(
                                    x_of(r) + 1.0..=x_of(end) - 1.0,
                                    top..=top + NOTE_ROW,
                                );
                                painter.rect_filled(bar, 1.0, color);
                                painter.rect_filled(
                                    Rect::from_x_y_ranges(
                                        x_of(r) + 1.0..=x_of(r) + 3.0,
                                        bar.y_range(),
                                    ),
                                    0.0,
                                    if dark { Color32::WHITE } else { Color32::BLACK }
                                        .gamma_multiply(alpha * 0.8),
                                );
                                if c == ch {
                                    let inst = song.instrument_at(section, r, c);
                                    if let Some(i) = song.instruments.get(inst) {
                                        painter.text(
                                            Pos2::new(x_of(r) + 4.0, top - 1.0),
                                            egui::Align2::LEFT_BOTTOM,
                                            i.name.chars().next().unwrap_or(' ').to_string(),
                                            egui::FontId::proportional(9.0),
                                            visuals.text_color(),
                                        );
                                    }
                                }
                            }
                            Kind::Rest if c == ch => {
                                painter.text(
                                    Pos2::new(x_of(r) + COLUMN / 2.0, pitch_rect.bottom() - 1.0),
                                    egui::Align2::CENTER_BOTTOM,
                                    "–",
                                    egui::FontId::proportional(11.0),
                                    color,
                                );
                            }
                            _ => {}
                        }
                        r = end;
                    }
                }
                if profile.drums {
                    painter.rect_filled(drum_rect, 0.0, back);
                    for (r, row) in rows_now.iter().enumerate() {
                        if row.cells[0].drums.is_empty() {
                            continue;
                        }
                        let text: String = row.cells[0]
                            .drums
                            .iter()
                            .filter_map(|&d| song.instruments.get(d))
                            .map(|i| i.name.chars().next().unwrap_or('?'))
                            .collect();
                        painter.text(
                            Pos2::new(x_of(r) + COLUMN / 2.0, drum_rect.center().y),
                            egui::Align2::CENTER_CENTER,
                            text,
                            egui::FontId::proportional(10.0),
                            visuals.strong_text_color(),
                        );
                    }
                }
                for r in (0..rows).step_by(4) {
                    painter.text(
                        Pos2::new(x_of(r) + 2.0, rect.bottom() - 1.0),
                        egui::Align2::LEFT_BOTTOM,
                        (r + 1).to_string(),
                        egui::FontId::proportional(9.0),
                        visuals.weak_text_color(),
                    );
                }
                if let Some(pos) = response.hover_pos() {
                    let r = column_of(pos.x);
                    let text = if pos.y <= pitch_rect.bottom() {
                        let note = self.scale.snap(self.key, note_at(pos));
                        format!("row {}: {}", r + 1, note_name(note))
                    } else {
                        format!("row {}: drums", r + 1)
                    };
                    response.on_hover_text_at_pointer(text);
                }
            });
    }
}

/// A new song for `engine`, with the player's first two presets.
pub fn new_song(engine: Engine) -> Song {
    let mut song = Song::new("SONG", engine, NEW_ROWS);
    for (_, text) in presets(engine).iter().take(2) {
        song.instruments.push(preset_instrument(text));
    }
    song
}

#[cfg(test)]
#[path = "mus_editor_tests.rs"]
mod tests;
