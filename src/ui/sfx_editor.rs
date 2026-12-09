//! The IDE's sound editor for `.sfx` files: effects as columns of steps,
//! each a pitch bar over the notes and a volume bar, played through the
//! emulated sound circuit. The `.sfx` text stays the buffer the IDE saves;
//! every edit writes it again (comments in the file are not kept).

#[cfg(not(target_arch = "wasm32"))]
pub use std::time::Instant;

use eframe::egui::{self, Color32, Key, Modifiers, Pos2, Rect, Sense, Stroke, Vec2};
#[cfg(target_arch = "wasm32")]
pub use web_time::Instant;

use crate::sfx::{self, Sfx, SfxError, SfxFile, SfxStep};

/// Undo steps kept per editor.
const MAX_UNDO: usize = 100;

/// The notes the grid shows, bottom to top: G1, the lowest the TVC
/// plays, to C7. Pitches above are drawn on the top row.
const LOW_NOTE: u8 = 31;
const HIGH_NOTE: u8 = 96;

const COLUMN: f32 = 18.0;
const NOTE_ROW: f32 = 4.0;
const VOLUME_ROW: f32 = 4.0;
const GAP: f32 = 10.0;

/// The steps a new effect gets.
const NEW_STEPS: usize = 16;

/// What the IDE should do after the editor drew.
#[derive(Debug, PartialEq)]
pub enum SfxAction {
    /// The text cannot be read as effects; show it as text.
    ShowText,
    /// Play these samples (at [`crate::sound::AUDIO_SAMPLE_RATE`]); an
    /// empty list stops the sound.
    Play(Vec<f32>),
}

/// The effect playing, for the play position.
struct Playing {
    effect: usize,
    started: Instant,
}

/// What a drag on the grid sets.
#[derive(Clone, Copy, PartialEq)]
enum Paint {
    Note,
    Rest,
    Volume,
}

pub struct SfxEditor {
    file: Option<SfxFile>,
    /// The text `file` was read from or last written as.
    text: String,
    error: Option<SfxError>,
    effect: usize,
    /// The selected step.
    step: usize,
    /// The volume a painted note gets.
    volume: u8,
    paint: Option<Paint>,
    /// The pointer when the drag last painted.
    paint_last: Option<Pos2>,
    playing: Option<Playing>,
    /// Shown in the tool row (Copy BASIC).
    message: Option<String>,
    undo: Vec<SfxFile>,
    redo: Vec<SfxFile>,
    action: Option<SfxAction>,
}

impl Default for SfxEditor {
    fn default() -> Self {
        Self {
            file: None,
            text: String::new(),
            error: None,
            effect: 0,
            step: 0,
            volume: 10,
            paint: None,
            paint_last: None,
            playing: None,
            message: None,
            undo: Vec::new(),
            redo: Vec::new(),
            action: None,
        }
    }
}

impl SfxEditor {
    /// Draws the editor for the `.sfx` source `text`, writing it on edits.
    pub fn ui(&mut self, ui: &mut egui::Ui, id: egui::Id, text: &mut String) -> Option<SfxAction> {
        if *text != self.text || (self.file.is_none() && self.error.is_none()) {
            self.load(text);
        }
        if self.file.is_none() {
            return self.start_ui(ui, text);
        }
        let before = self.file().clone();
        self.clamp_selection();

        ui.horizontal_wrapped(|ui| self.controls(ui));
        self.clamp_selection();
        ui.horizontal_wrapped(|ui| self.step_row(ui));
        match &self.message {
            Some(message) => ui.weak(message),
            None => ui.weak(
                "Drag on the notes to draw, right-drag for rests, drag the lower bars for \
                 volume. Space plays; arrows select and move a note (Shift: an octave); \
                 . rests; I inserts; Delete removes.",
            ),
        };
        ui.separator();
        self.grid(ui, id, &before);

        if self.playing.is_some() {
            ui.ctx().request_repaint();
        }
        let file = self.file();
        if *file != before {
            let new_text = file.to_text();
            self.text = new_text.clone();
            *text = new_text;
        }
        self.action.take()
    }

    fn load(&mut self, text: &str) {
        self.text = text.to_string();
        match sfx::parse(text) {
            Ok(file) => {
                self.file = Some(file);
                self.error = None;
            }
            Err(err) => {
                self.file = None;
                self.error = (!text.trim().is_empty()).then_some(err);
            }
        }
        self.paint = None;
    }

    /// Shown when the text is empty or not valid effects.
    fn start_ui(&mut self, ui: &mut egui::Ui, text: &mut String) -> Option<SfxAction> {
        let mut action = None;
        ui.vertical_centered(|ui| {
            ui.add_space(24.0);
            if let Some(err) = &self.error {
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    format!("These are not valid sound effects: {err}"),
                );
                if ui.button("Edit as text").clicked() {
                    action = Some(SfxAction::ShowText);
                }
                return;
            }
            if ui.button("New sound effect").clicked() {
                let mut file = SfxFile::default();
                file.effects.push(new_effect("SFX1"));
                *text = file.to_text();
                self.load(text);
                self.undo.clear();
                self.redo.clear();
            }
        });
        action
    }

    fn file(&mut self) -> &mut SfxFile {
        self.file.as_mut().unwrap_or_else(|| unreachable!())
    }

    fn current(&mut self) -> Option<&mut Sfx> {
        let effect = self.effect;
        self.file().effects.get_mut(effect)
    }

    fn clamp_selection(&mut self) {
        let count = self.file().effects.len();
        self.effect = self.effect.min(count.saturating_sub(1));
        let steps = self.current().map_or(0, |sfx| sfx.steps.len());
        self.step = self.step.min(steps.saturating_sub(1));
    }

    fn push_undo(&mut self, state: SfxFile) {
        self.undo.push(state);
        if self.undo.len() > MAX_UNDO {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Records the file before an edit, as one undo step.
    fn edit(&mut self) {
        let snapshot = self.file().clone();
        self.push_undo(snapshot);
    }

    pub(crate) fn undo_step(&mut self) {
        if let Some(previous) = self.undo.pop() {
            let current = std::mem::replace(self.file(), previous);
            self.redo.push(current);
            self.clamp_selection();
        }
    }

    pub(crate) fn redo_step(&mut self) {
        if let Some(next) = self.redo.pop() {
            let current = std::mem::replace(self.file(), next);
            self.undo.push(current);
            self.clamp_selection();
        }
    }

    /// Adds an effect of rests and selects it.
    pub(crate) fn add_effect(&mut self) {
        self.edit();
        let file = self.file();
        let name = (1..)
            .map(|n| format!("SFX{n}"))
            .find(|name| !file.effects.iter().any(|sfx| sfx.name == *name))
            .unwrap_or_default();
        file.effects.push(new_effect(&name));
        self.effect = file.effects.len() - 1;
        self.step = 0;
    }

    pub(crate) fn delete_effect(&mut self) {
        if self.current().is_none() {
            return;
        }
        self.edit();
        let effect = self.effect;
        self.file().effects.remove(effect);
        self.effect = effect.saturating_sub(1);
        self.step = 0;
    }

    /// Changes the speed; steps of the old speed's length take the new one.
    pub(crate) fn set_speed(&mut self, speed: u8) {
        let speed = speed.clamp(1, sfx::MAX_TICKS);
        let Some(sfx) = self.current() else { return };
        let old = sfx.speed;
        for step in &mut sfx.steps {
            if step.ticks == old {
                step.ticks = speed;
            }
        }
        sfx.speed = speed;
    }

    /// Adds rests at the end or drops steps from it.
    pub(crate) fn set_step_count(&mut self, count: usize) {
        let Some(sfx) = self.current() else { return };
        let speed = sfx.speed;
        sfx.steps.resize(count.max(1), SfxStep::rest(speed));
    }

    /// Sets a step's note (MIDI number), keeping its volume, or giving a
    /// rest the editor's volume.
    pub(crate) fn set_note(&mut self, index: usize, note: u8) {
        let volume = self.volume;
        let Some(pitch) = sfx::note_pitch(note) else {
            return;
        };
        if let Some(step) = self.current().and_then(|sfx| sfx.steps.get_mut(index)) {
            if step.pitch.is_none() {
                step.volume = volume;
            }
            step.pitch = Some(pitch);
        }
    }

    pub(crate) fn set_rest(&mut self, index: usize) {
        if let Some(step) = self.current().and_then(|sfx| sfx.steps.get_mut(index)) {
            step.pitch = None;
            step.volume = 0;
        }
    }

    /// Sets a tone's volume; a rest stays a rest.
    pub(crate) fn set_volume(&mut self, index: usize, volume: u8) {
        if let Some(step) = self.current().and_then(|sfx| sfx.steps.get_mut(index))
            && step.pitch.is_some()
        {
            step.volume = volume.min(15);
        }
    }

    /// Moves the selected step's note by `semitones`.
    pub(crate) fn shift_note(&mut self, semitones: i32) {
        let index = self.step;
        let Some(step) = self.current().and_then(|sfx| sfx.steps.get(index).copied()) else {
            return;
        };
        let Some(pitch) = step.pitch else { return };
        let note = (i32::from(sfx::nearest_note(pitch)) + semitones).clamp(0, 127) as u8;
        if sfx::note_pitch(note).is_some() {
            self.set_note(index, note);
        }
    }

    /// Inserts a copy of the selected step after it and selects the copy.
    pub(crate) fn insert_step(&mut self) {
        let index = self.step;
        let Some(sfx) = self.current() else { return };
        let step = sfx
            .steps
            .get(index)
            .copied()
            .unwrap_or(SfxStep::rest(sfx.speed));
        let at = (index + 1).min(sfx.steps.len());
        sfx.steps.insert(at, step);
        self.step = at;
    }

    /// Deletes the selected step; an effect keeps at least one.
    pub(crate) fn delete_step(&mut self) {
        let index = self.step;
        let Some(sfx) = self.current() else { return };
        if sfx.steps.len() > 1 && index < sfx.steps.len() {
            sfx.steps.remove(index);
        }
    }

    /// Starts playing the selected effect, or stops it.
    pub(crate) fn toggle_play(&mut self) {
        if self.playing.take().is_some() {
            self.action = Some(SfxAction::Play(Vec::new()));
            return;
        }
        let effect = self.effect;
        let Some(sfx) = self.current() else { return };
        let samples = sfx::render(sfx);
        self.action = Some(SfxAction::Play(samples));
        self.playing = Some(Playing {
            effect,
            started: Instant::now(),
        });
    }

    /// Moves the play position's start to when the sound is heard (the
    /// output plays behind what it has queued).
    pub fn set_play_start(&mut self, at: Instant) {
        if let Some(playing) = &mut self.playing {
            playing.started = at;
        }
    }

    /// The step under the play position, if playing.
    fn play_position(&mut self) -> Option<usize> {
        let playing = self.playing.as_ref()?;
        let effect = playing.effect;
        let shown = self.effect;
        let now = Instant::now();
        if now < playing.started {
            return None;
        }
        let ticks = (now.saturating_duration_since(playing.started).as_secs_f64() * 50.0) as u32;
        let sfx = self.file().effects.get(effect)?;
        if ticks > sfx.ticks() + 2 {
            self.playing = None;
            return None;
        }
        (effect == shown).then(|| sfx.step_at(ticks)).flatten()
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        let snapshot = self.file().clone();
        let names: Vec<String> = snapshot.effects.iter().map(|s| s.name.clone()).collect();
        let current = names.get(self.effect).cloned().unwrap_or_default();
        egui::ComboBox::from_id_salt(ui.id().with("sfx_effect"))
            .selected_text(if current.is_empty() {
                "(no effect)".into()
            } else {
                current
            })
            .width(110.0)
            .show_ui(ui, |ui| {
                for (index, name) in names.iter().enumerate() {
                    if ui.selectable_value(&mut self.effect, index, name).clicked() {
                        self.step = 0;
                    }
                }
            });
        if ui.button("+").on_hover_text("Add an effect").clicked() {
            self.add_effect();
        }
        if ui
            .add_enabled(!snapshot.effects.is_empty(), egui::Button::new("−"))
            .on_hover_text("Delete this effect")
            .clicked()
        {
            self.delete_effect();
        }
        self.clamp_selection();
        let snapshot = self.file().clone();
        let index = self.effect;
        let Some(sfx) = snapshot.effects.get(index) else {
            return;
        };
        let mut name = sfx.name.clone();
        if ui
            .add(egui::TextEdit::singleline(&mut name).desired_width(80.0))
            .changed()
        {
            let name: String = name
                .chars()
                .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
                .collect::<String>()
                .to_ascii_uppercase();
            let taken = snapshot
                .effects
                .iter()
                .enumerate()
                .any(|(i, s)| i != index && s.name == name);
            if !name.is_empty() && !name.starts_with(|c: char| c.is_ascii_digit()) && !taken {
                self.file().effects[index].name = name;
            }
        }
        let mut speed = sfx.speed;
        let response = ui
            .add(
                egui::DragValue::new(&mut speed)
                    .range(1..=sfx::MAX_TICKS)
                    .speed(0.1)
                    .prefix("Speed "),
            )
            .on_hover_text("The length of a step in 20 ms ticks");
        if response.changed() {
            if response.drag_started() || !response.dragged() {
                self.push_undo(snapshot.clone());
            }
            self.set_speed(speed);
        }
        let mut count = sfx.steps.len();
        let response = ui.add(
            egui::DragValue::new(&mut count)
                .range(1..=256)
                .speed(0.1)
                .prefix("Steps "),
        );
        if response.changed() {
            if response.drag_started() || !response.dragged() {
                self.push_undo(snapshot.clone());
            }
            self.set_step_count(count);
        }
        let ms = sfx.ticks() * 20;
        ui.weak(format!("{}.{:02} s", ms / 1000, ms % 1000 / 10));
        ui.separator();
        let label = if self.playing.is_some() {
            "Stop"
        } else {
            "Play"
        };
        if ui
            .button(label)
            .on_hover_text("Play the effect (Space)")
            .clicked()
        {
            self.toggle_play();
        }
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
        if ui
            .button("Copy BASIC")
            .on_hover_text("Copy SOUND lines that play this effect, from line 1000")
            .clicked()
        {
            let lines = sfx::basic_lines(sfx, 1000, 10);
            ui.ctx().copy_text(lines.join("\n") + "\n");
            self.message = Some(format!("Copied {} BASIC lines.", lines.len()));
        }
        if ui
            .button("Copy for songs")
            .on_hover_text(
                "Copy this effect as a .mus instrument: paste it into a song for the \
                 game music player, which plays it over the music",
            )
            .clicked()
        {
            let mut file = crate::sfx::SfxFile::default();
            file.effects.push(sfx.clone());
            let text = crate::music::to_text(&crate::music::song_from_sfx(&file));
            ui.ctx().copy_text(text);
            self.message = Some(format!(
                "Copied instrument {}; paste it into a .mus file.",
                sfx.name.to_ascii_lowercase()
            ));
        }
    }

    /// The selected step's values.
    fn step_row(&mut self, ui: &mut egui::Ui) {
        let snapshot = self.file().clone();
        let index = self.step;
        let Some(sfx) = snapshot.effects.get(self.effect) else {
            return;
        };
        let Some(step) = sfx.steps.get(index).copied() else {
            return;
        };
        ui.label(format!("Step {}", index + 1));
        let mut rest = step.pitch.is_none();
        if ui.checkbox(&mut rest, "Rest").changed() {
            self.push_undo(snapshot.clone());
            if rest {
                self.set_rest(index);
            } else {
                self.set_note(index, 60);
            }
        }
        // One undo step per drag of a value.
        let undo_once = |editor: &mut Self, response: &egui::Response| {
            if response.drag_started() || !response.dragged() {
                editor.push_undo(snapshot.clone());
            }
        };
        if let Some(pitch) = step.pitch {
            let mut note = sfx::nearest_note(pitch);
            let response = ui.add(
                egui::DragValue::new(&mut note)
                    .range(LOW_NOTE..=127)
                    .speed(0.2)
                    .custom_formatter(|value, _| sfx::note_name(value as u8))
                    .custom_parser(|text| sfx::parse_note(text.trim()).map(f64::from))
                    .prefix("Note "),
            );
            if response.changed() && sfx::note_pitch(note).is_some() {
                undo_once(self, &response);
                self.set_note(index, note);
            }
            let mut value = pitch;
            let response = ui
                .add(
                    egui::DragValue::new(&mut value)
                        .range(0..=sfx::MAX_PITCH)
                        .speed(1.0)
                        .prefix("PITCH "),
                )
                .on_hover_text(format!("{:.1} Hz", sfx::pitch_hz(pitch)));
            if response.changed() {
                undo_once(self, &response);
                if let Some(step) = self.current().and_then(|sfx| sfx.steps.get_mut(index)) {
                    step.pitch = Some(value);
                }
            }
            let mut volume = step.volume;
            let response = ui.add(
                egui::DragValue::new(&mut volume)
                    .range(0..=15)
                    .speed(0.1)
                    .prefix("Volume "),
            );
            if response.changed() {
                undo_once(self, &response);
                self.set_volume(index, volume);
                self.volume = volume;
            }
        }
        let mut ticks = step.ticks;
        let response = ui
            .add(
                egui::DragValue::new(&mut ticks)
                    .range(1..=sfx::MAX_TICKS)
                    .speed(0.1)
                    .prefix("Length "),
            )
            .on_hover_text("20 ms ticks");
        if response.changed() {
            undo_once(self, &response);
            if let Some(step) = self.current().and_then(|sfx| sfx.steps.get_mut(index)) {
                step.ticks = ticks;
            }
        }
        if ui
            .button("Insert")
            .on_hover_text("Copy this step after it")
            .clicked()
        {
            self.push_undo(snapshot.clone());
            self.insert_step();
        }
        if ui
            .add_enabled(sfx.steps.len() > 1, egui::Button::new("Delete"))
            .on_hover_text("Delete this step (Delete)")
            .clicked()
        {
            self.push_undo(snapshot.clone());
            self.delete_step();
        }
    }

    /// The step columns: pitch bars over the note rows, volume bars below.
    fn grid(&mut self, ui: &mut egui::Ui, id: egui::Id, before: &SfxFile) {
        let grid_id = id.with("sfx_grid");
        if ui.memory(|m| m.has_focus(grid_id)) {
            ui.input_mut(|input| {
                if input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
                    || input.consume_key(Modifiers::COMMAND, Key::Y)
                {
                    self.redo_step();
                } else if input.consume_key(Modifiers::COMMAND, Key::Z) {
                    self.undo_step();
                }
                if input.consume_key(Modifiers::NONE, Key::Space) {
                    self.toggle_play();
                }
                let count = self
                    .file
                    .as_ref()
                    .and_then(|file| file.effects.get(self.effect))
                    .map_or(0, |sfx| sfx.steps.len());
                while input.consume_key(Modifiers::NONE, Key::ArrowLeft) {
                    self.step = self.step.saturating_sub(1);
                }
                while input.consume_key(Modifiers::NONE, Key::ArrowRight) {
                    self.step = (self.step + 1).min(count.saturating_sub(1));
                }
                for (key, semitones) in [(Key::ArrowUp, 1), (Key::ArrowDown, -1)] {
                    for (modifiers, scale) in [(Modifiers::NONE, 1), (Modifiers::SHIFT, 12)] {
                        while input.consume_key(modifiers, key) {
                            self.edit();
                            self.shift_note(semitones * scale);
                        }
                    }
                }
                if input.consume_key(Modifiers::NONE, Key::Delete)
                    || input.consume_key(Modifiers::NONE, Key::Backspace)
                {
                    self.edit();
                    self.delete_step();
                }
                if input.consume_key(Modifiers::NONE, Key::Period) {
                    self.edit();
                    self.set_rest(self.step);
                }
                if input.consume_key(Modifiers::NONE, Key::Insert)
                    || input.consume_key(Modifiers::NONE, Key::I)
                {
                    self.edit();
                    self.insert_step();
                }
            });
        }
        let playing = self.play_position();
        self.clamp_selection();
        let Some(sfx) = self
            .file
            .as_ref()
            .and_then(|file| file.effects.get(self.effect))
        else {
            ui.centered_and_justified(|ui| {
                ui.weak("No effects. Add one with +.");
            });
            return;
        };
        let sfx = sfx.clone();
        let notes = usize::from(HIGH_NOTE - LOW_NOTE + 1);
        let pitch_height = notes as f32 * NOTE_ROW;
        let volume_height = 16.0 * VOLUME_ROW;
        let label_height = 14.0;
        let size = Vec2::new(
            COLUMN * sfx.steps.len() as f32,
            pitch_height + GAP + volume_height + label_height,
        );
        egui::ScrollArea::both()
            .id_salt(id.with("sfx_scroll"))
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
                let volume_rect = Rect::from_min_size(
                    Pos2::new(rect.left(), pitch_rect.bottom() + GAP),
                    Vec2::new(rect.width(), volume_height),
                );
                let column_at = |pos: Pos2| {
                    let column = ((pos.x - rect.left()) / COLUMN).floor();
                    (column >= 0.0 && (column as usize) < sfx.steps.len())
                        .then_some(column as usize)
                };
                let note_at = |pos: Pos2| {
                    let row = ((pos.y - pitch_rect.top()) / NOTE_ROW)
                        .floor()
                        .clamp(0.0, notes as f32 - 1.0);
                    HIGH_NOTE - row as u8
                };
                let volume_at = |pos: Pos2| {
                    let row = ((pos.y - volume_rect.top()) / VOLUME_ROW)
                        .floor()
                        .clamp(0.0, 15.0);
                    15 - row as u8
                };

                let (pressed, down, secondary, pos) = ui.input(|i| {
                    (
                        i.pointer.any_pressed(),
                        i.pointer.any_down(),
                        i.pointer.secondary_down() || i.pointer.secondary_pressed(),
                        i.pointer.interact_pos(),
                    )
                });
                if pressed
                    && response.contains_pointer()
                    && let Some(pos) = pos
                    && let Some(column) = column_at(pos)
                {
                    response.request_focus();
                    self.step = column;
                    self.paint_last = None;
                    self.paint = if pos.y <= pitch_rect.bottom() {
                        Some(if secondary { Paint::Rest } else { Paint::Note })
                    } else if pos.y >= volume_rect.top() - GAP / 2.0 {
                        Some(Paint::Volume)
                    } else {
                        None
                    };
                    if self.paint.is_some() {
                        self.push_undo(before.clone());
                    }
                }
                if !down {
                    self.paint = None;
                    self.paint_last = None;
                }
                if let Some(paint) = self.paint
                    && let Some(pos) = pos
                {
                    // Every column between the last pointer sample and this
                    // one, so a fast drag leaves no gaps.
                    let from = self.paint_last.unwrap_or(pos);
                    self.paint_last = Some(pos);
                    let last = sfx.steps.len().saturating_sub(1);
                    let column_of = |p: Pos2| {
                        (((p.x - rect.left()) / COLUMN).floor().max(0.0) as usize).min(last)
                    };
                    let (a, b) = (column_of(from), column_of(pos));
                    for column in a.min(b)..=a.max(b) {
                        let center = rect.left() + (column as f32 + 0.5) * COLUMN;
                        let t = if (pos.x - from.x).abs() < 0.5 {
                            1.0
                        } else {
                            ((center - from.x) / (pos.x - from.x)).clamp(0.0, 1.0)
                        };
                        let at = from.lerp(pos, t);
                        match paint {
                            Paint::Note => self.set_note(column, note_at(at)),
                            Paint::Rest => self.set_rest(column),
                            Paint::Volume => {
                                let volume = volume_at(at);
                                self.set_volume(column, volume);
                                if sfx.steps[column].pitch.is_some() {
                                    self.volume = volume;
                                }
                            }
                        }
                    }
                    self.step = b;
                }

                // Draw what the edits above left.
                let shown = self
                    .file
                    .as_ref()
                    .and_then(|file| file.effects.get(self.effect))
                    .cloned()
                    .unwrap_or_else(|| sfx.clone());
                let painter = ui.painter_at(rect);
                let visuals = ui.visuals();
                let dark = visuals.dark_mode;
                let back = if dark {
                    Color32::from_gray(24)
                } else {
                    Color32::from_gray(236)
                };
                let line = if dark {
                    Color32::from_gray(48)
                } else {
                    Color32::from_gray(212)
                };
                let bar = Color32::from_rgb(70, 130, 230);
                let off_note = Color32::from_rgb(220, 140, 30);
                let volume_bar = Color32::from_rgb(60, 170, 80);
                painter.rect_filled(pitch_rect, 0.0, back);
                painter.rect_filled(volume_rect, 0.0, back);
                // A line at each C.
                for note in (LOW_NOTE..=HIGH_NOTE).filter(|note| note % 12 == 0) {
                    let y = pitch_rect.top() + f32::from(HIGH_NOTE - note + 1) * NOTE_ROW;
                    painter.hline(pitch_rect.x_range(), y, Stroke::new(1.0_f32, line));
                    painter.text(
                        Pos2::new(pitch_rect.left() + 2.0, y - 1.0),
                        egui::Align2::LEFT_BOTTOM,
                        sfx::note_name(note),
                        egui::FontId::proportional(9.0),
                        visuals.weak_text_color(),
                    );
                }
                for (index, step) in shown.steps.iter().enumerate() {
                    let left = rect.left() + index as f32 * COLUMN;
                    let column = |r: Rect| {
                        Rect::from_x_y_ranges(left + 1.0..=left + COLUMN - 1.0, r.y_range())
                    };
                    if index == self.step || Some(index) == playing {
                        let fill = if Some(index) == playing {
                            visuals.warn_fg_color.gamma_multiply(0.25)
                        } else {
                            visuals.selection.bg_fill.gamma_multiply(0.25)
                        };
                        painter.rect_filled(column(pitch_rect), 0.0, fill);
                        painter.rect_filled(column(volume_rect), 0.0, fill);
                    }
                    if let Some(pitch) = step.pitch {
                        let note = sfx::nearest_note(pitch).clamp(LOW_NOTE, HIGH_NOTE);
                        let top = pitch_rect.top() + f32::from(HIGH_NOTE - note) * NOTE_ROW;
                        let exact = sfx::pitch_note(pitch).is_some();
                        let color = if exact { bar } else { off_note };
                        let color = if step.volume == 0 {
                            color.gamma_multiply(0.4)
                        } else {
                            color
                        };
                        painter.rect_filled(
                            Rect::from_x_y_ranges(
                                left + 3.0..=left + COLUMN - 3.0,
                                top..=pitch_rect.bottom(),
                            ),
                            0.0,
                            color.gamma_multiply(0.35),
                        );
                        painter.rect_filled(
                            Rect::from_x_y_ranges(
                                left + 2.0..=left + COLUMN - 2.0,
                                top..=top + NOTE_ROW,
                            ),
                            0.0,
                            color,
                        );
                        let height = f32::from(step.volume) * VOLUME_ROW;
                        painter.rect_filled(
                            Rect::from_x_y_ranges(
                                left + 3.0..=left + COLUMN - 3.0,
                                volume_rect.bottom() - height..=volume_rect.bottom(),
                            ),
                            0.0,
                            volume_bar,
                        );
                    }
                    if step.ticks != shown.speed {
                        painter.text(
                            Pos2::new(left + COLUMN / 2.0, volume_rect.bottom() + 1.0),
                            egui::Align2::CENTER_TOP,
                            step.ticks.to_string(),
                            egui::FontId::proportional(10.0),
                            visuals.text_color(),
                        );
                    }
                }
                let hovered = response.hover_pos().and_then(|pos| {
                    let column = column_at(pos)?;
                    let step = shown.steps.get(column)?;
                    Some(if pos.y <= pitch_rect.bottom() {
                        format!("{}: {}", column + 1, sfx::note_name(note_at(pos)))
                    } else {
                        match step.pitch {
                            Some(pitch) => format!(
                                "{}: {} volume {}",
                                column + 1,
                                sfx::pitch_text(pitch),
                                step.volume
                            ),
                            None => format!("{}: rest", column + 1),
                        }
                    })
                });
                if let Some(text) = hovered {
                    response.on_hover_text_at_pointer(text);
                }
            });
    }
}

/// An effect of rests at speed 2.
fn new_effect(name: &str) -> Sfx {
    let mut sfx = Sfx::new(name, 2);
    sfx.steps = vec![SfxStep::rest(2); NEW_STEPS];
    sfx
}

#[cfg(test)]
#[path = "sfx_editor_tests.rs"]
mod tests;
