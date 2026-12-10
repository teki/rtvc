//! The IDE's row for `.mus` songs: plays the song with its engine's player
//! ([`crate::music_play`]), from the top or from the row under the text
//! cursor, with channels muted. While Tier 0 plays, any of the file's
//! instruments can be played over it as an effect.
//!
//! Songs play in the editor by default: a hidden machine of its own runs the
//! same program as in the machine, from a snapshot taken at the BASIC
//! prompt, so play starts at once, the Screen's machine is left alone, and
//! its sound goes to the audio output beside the TVC's. **In machine**
//! plays in the Screen's machine instead, cold-booted, as before.

use std::collections::VecDeque;

use crate::emu::{Emu, MachineType};
use crate::music::{self, MusicError};
use crate::music_play::{self, ALIVE, LoopMode, PlayOptions, PlayProgram};

/// Where play can start besides the top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayFrom {
    /// The text cursor's line.
    Line(usize),
    /// A row of a section (the music editor's selection).
    Row(usize, usize),
}

/// What the row asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusicCommand {
    /// Play from here, or from the top.
    Play(Option<PlayFrom>),
    Stop,
    /// Play this instrument as an effect over the music.
    Effect(usize),
}

/// Frames a playing program may take to start.
const START_FRAMES: usize = 300;

/// Sound kept queued ahead of the output, in seconds.
const LEAD: f64 = 0.12;

struct Playing {
    program: PlayProgram,
    /// The program was seen running.
    seen: bool,
    /// The instruments that can be played as effects (Tier 0).
    effects: Vec<String>,
    /// In the hidden machine: the song and options, for the play position.
    preview: Option<(music::Song, PlayOptions)>,
    /// Frames the hidden machine ran since the music started.
    frames: u64,
    /// Stop after this many frames (a note played on its own).
    stop_after: Option<u64>,
    /// The text last given for the song (the song plays as it says, or
    /// will after a pending restart).
    text: String,
}

/// The editor's own machine, booted once.
struct Preview {
    emu: Box<Emu>,
    machine: MachineType,
    /// A snapshot at the BASIC prompt.
    prompt: Vec<u8>,
}

#[derive(Default)]
pub struct MusicPane {
    pub muted: [bool; music::CHANNELS],
    /// Play in the Screen's machine rather than in the editor.
    pub in_machine: bool,
    playing: Option<Playing>,
    preview: Option<Preview>,
    /// The audio output should drop what it has queued from the editor.
    restart_audio: bool,
    /// The effect the row plays.
    effect: usize,
    /// Where play in the editor goes on from: where Stop left it, or where
    /// the play mark was moved to.
    pub cue: Option<(usize, usize)>,
    /// The row heard last, while a song plays in the editor.
    heard: Option<(usize, usize)>,
    /// The place in the play order `heard` is at.
    heard_order: Option<usize>,
    /// The place in the play order of the play mark, when Stop left it
    /// there (for a section the order plays more than once).
    cue_order: Option<((usize, usize), usize)>,
    /// How play goes on after the end.
    pub mode: LoopMode,
    /// The section the music editor shows (for looping one section).
    page: Option<usize>,
    /// A song played once reached its end.
    ended: bool,
    /// An edit changed the song's layout: play again from the row heard
    /// when the next row starts.
    restart: bool,
}

impl MusicPane {
    /// Notices when the program stopped or the machine was reset; call
    /// once per frame.
    pub fn poll(&mut self, emu: &mut Emu) {
        let Some(playing) = &mut self.playing else {
            return;
        };
        if playing.preview.is_some() {
            return;
        }
        let alive = emu.read_mapped_memory(playing.program.alive, 2);
        if u16::from_le_bytes([alive[0], alive[1]]) == ALIVE {
            playing.seen = true;
        } else if playing.seen {
            self.playing = None;
        }
    }

    /// Whether a song plays in the editor.
    pub fn previewing(&self) -> bool {
        self.playing.as_ref().is_some_and(|p| p.preview.is_some())
    }

    /// Whether a song played once reached its end since the last call.
    pub fn take_ended(&mut self) -> bool {
        std::mem::take(&mut self.ended)
    }

    /// Whether anything plays (in the editor or the machine).
    pub fn is_playing(&self) -> bool {
        self.playing.is_some()
    }

    /// Moves the play mark; returns whether a song plays in the editor, to
    /// be played again from there.
    pub fn seek(&mut self, section: usize, row: usize) -> bool {
        self.cue = Some((section, row));
        self.playing
            .as_ref()
            .is_some_and(|p| p.preview.is_some() && p.stop_after.is_none())
    }

    /// Whether the audio output should drop the editor's queued sound
    /// (play started again or stopped).
    pub fn take_restart_audio(&mut self) -> bool {
        std::mem::take(&mut self.restart_audio)
    }

    /// Runs the editor's machine until `queue` holds `LEAD` seconds of its
    /// sound at `rate` samples a second.
    pub fn fill_audio(&mut self, queue: &mut VecDeque<f32>, rate: u32) {
        let (Some(playing), Some(preview)) = (&mut self.playing, &mut self.preview) else {
            return;
        };
        if playing.preview.is_none() {
            return;
        }
        let wanted = (f64::from(rate) * LEAD) as usize;
        // At most a quarter second a frame, so a slow frame does not stall.
        for _ in 0..12 {
            if queue.len() >= wanted {
                break;
            }
            if playing.stop_after.is_some_and(|end| playing.frames >= end) {
                self.playing = None;
                return;
            }
            preview.emu.tick();
            queue.extend(preview.emu.take_audio_samples());
            playing.frames += 1;
        }
        let place = self.place(queue.len(), rate);
        let heard = place.map(|(position, _)| position);
        let order = place.and_then(|(_, order)| order);
        let next_row = (heard, order) != (self.heard, self.heard_order);
        self.heard = heard;
        self.heard_order = order;
        if self.restart && next_row && heard.is_some() {
            self.live_restart();
            return;
        }
        // Played once: stop when the end is heard (the mark stays where
        // play started).
        if let Some(playing) = &self.playing
            && let Some((_, options)) = &playing.preview
            && options.mode == LoopMode::Once
            && playing.stop_after.is_none()
            && self.heard.is_none()
        {
            self.playing = None;
            self.ended = true;
        }
    }

    /// The section and row heard now, when a song plays in the editor;
    /// `queued` is the editor's sound not yet played, in samples at `rate`.
    pub fn position(&self, queued: usize, rate: u32) -> Option<(usize, usize)> {
        self.place(queued, rate).map(|(position, _)| position)
    }

    /// [`Self::position`] and its place in the play order.
    fn place(&self, queued: usize, rate: u32) -> Option<((usize, usize), Option<usize>)> {
        let playing = self.playing.as_ref()?;
        let (song, options) = playing.preview.as_ref()?;
        if playing.stop_after.is_some() {
            return None; // a note on its own
        }
        let behind = (queued as f64 / f64::from(rate.max(1)) * 50.0) as u64;
        music_play::place_at(song, *options, playing.frames.saturating_sub(behind))
    }

    /// Draws Play, Play from cursor, Stop, the mute toggles and In machine.
    pub fn ui(&mut self, ui: &mut egui::Ui, from: PlayFrom) -> Option<MusicCommand> {
        let mut command = None;
        self.page = match from {
            PlayFrom::Row(section, _) => Some(section),
            PlayFrom::Line(_) => None,
        };
        ui.horizontal(|ui| {
            let place = if self.in_machine {
                "in the Screen's machine (cold boot)"
            } else {
                "in the editor"
            };
            if ui
                .button("⏮")
                .on_hover_text("Back to the start: the next Play starts at the top")
                .clicked()
            {
                self.cue = None;
                if self.previewing() {
                    command = Some(MusicCommand::Play(None));
                }
            }
            let resume = if self.in_machine {
                ""
            } else {
                ", from the play mark (Space)"
            };
            if ui
                .button("Play")
                .on_hover_text(format!(
                    "Build the song for its engine's player and play it {place}{resume}"
                ))
                .clicked()
            {
                command = Some(MusicCommand::Play(None));
            }
            let (label, hint) = match from {
                PlayFrom::Line(_) => (
                    "Play from cursor",
                    "Start at the row under the text cursor (in its section)",
                ),
                PlayFrom::Row(..) => ("Play from row", "Start at the selected row"),
            };
            if ui.button(label).on_hover_text(hint).clicked() {
                command = Some(MusicCommand::Play(Some(from)));
            }
            if ui
                .add_enabled(self.playing.is_some(), egui::Button::new("Stop"))
                .on_hover_text("Stop the player")
                .clicked()
            {
                command = Some(MusicCommand::Stop);
            }
            egui::ComboBox::from_id_salt(ui.id().with("music_loop"))
                .selected_text(match self.mode {
                    LoopMode::Song => "Loop song",
                    LoopMode::Section => "Loop section",
                    LoopMode::Once => "Play once",
                })
                .width(90.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.mode, LoopMode::Song, "Loop song")
                        .on_hover_text("Play the play order, then the song's own loop (loop=)");
                    ui.selectable_value(&mut self.mode, LoopMode::Section, "Loop section")
                        .on_hover_text("Play the section again and again");
                    ui.selectable_value(&mut self.mode, LoopMode::Once, "Play once")
                        .on_hover_text("Play to the end of the play order, then stop");
                })
                .response
                .on_hover_text("How play goes on after the end (next Play)");
            ui.separator();
            ui.weak("Mute");
            for (ch, muted) in self.muted.iter_mut().enumerate() {
                ui.toggle_value(muted, format!("{}", ch + 1))
                    .on_hover_text(format!(
                        "Leave channel {} out the next time you play",
                        ch + 1
                    ));
            }
            ui.separator();
            ui.checkbox(&mut self.in_machine, "In machine")
                .on_hover_text(
                    "Play in the Screen's machine, cold-booted, instead of in the editor's own \
                 hidden machine",
                );
            if let Some(playing) = self.playing.as_ref().filter(|p| !p.effects.is_empty()) {
                ui.separator();
                let names = &playing.effects;
                self.effect = self.effect.min(names.len() - 1);
                egui::ComboBox::from_id_salt(ui.id().with("music_effect"))
                    .selected_text(&names[self.effect])
                    .width(80.0)
                    .show_ui(ui, |ui| {
                        for (index, name) in names.iter().enumerate() {
                            ui.selectable_value(&mut self.effect, index, name);
                        }
                    });
                if ui
                    .button("Play effect")
                    .on_hover_text(
                        "Play this instrument once over the music, as a game would \
                         (MUS0_SFX): it cuts in if its priority is the same or higher",
                    )
                    .clicked()
                {
                    command = Some(MusicCommand::Effect(self.effect));
                }
            }
        });
        command
    }

    /// Plays instrument `index` as an effect in the running program.
    pub fn effect(&mut self, emu: &mut Emu, index: usize) {
        let Some(playing) = &self.playing else {
            return;
        };
        if !playing.seen || index >= 255 {
            return;
        }
        let target = match (&playing.preview, &mut self.preview) {
            (Some(_), Some(preview)) => &mut *preview.emu,
            (Some(_), None) => return,
            (None, _) => emu,
        };
        target.write_mapped_memory(playing.program.effect, &[index as u8 + 1]);
    }

    /// Builds the song in `text` and plays it in the editor or, with
    /// [`Self::in_machine`], on `machine` (cold boot). Returns a status
    /// line, or the error in the song.
    pub fn play(
        &mut self,
        emu: &mut Emu,
        text: &str,
        from: Option<PlayFrom>,
        machine: MachineType,
    ) -> Result<String, MusicError> {
        let song = music::parse(text)?;
        // In the editor, Play goes on from the play mark.
        let from = match (from, self.cue) {
            (None, Some((section, row))) if !self.in_machine => Some(PlayFrom::Row(section, row)),
            (from, _) => from,
        };
        if let Some(PlayFrom::Row(section, row)) = from {
            self.cue = Some((section, row));
        }
        // Looping a section from the top: the section the editor shows.
        let from = match (from, self.mode, self.page) {
            (None, LoopMode::Section, Some(page)) => Some(PlayFrom::Row(page, 0)),
            (from, ..) => from,
        };
        let options = PlayOptions {
            from_line: match from {
                Some(PlayFrom::Line(line)) => Some(line),
                _ => None,
            },
            from_row: match from {
                Some(PlayFrom::Row(section, row)) => Some((section, row)),
                _ => None,
            },
            // Going on where Stop left the mark: at its place in the order.
            from_order: match (from, self.cue_order) {
                (Some(PlayFrom::Row(section, row)), Some((cue, order)))
                    if cue == (section, row) =>
                {
                    Some(order)
                }
                _ => None,
            },
            muted: self.muted,
            mode: self.mode,
        };
        let program = music_play::build(&song, options).map_err(|message| MusicError {
            line: song.line.max(1),
            message,
        })?;
        self.stop(emu);
        let engine = program.engine.profile();
        let effects = if program.engine == music::Engine::Tier0 {
            song.instruments.iter().map(|i| i.name.clone()).collect()
        } else {
            Vec::new()
        };
        let place = if self.in_machine {
            if let Err(err) = emu.run_program("song.cas", &program.cas, Some(machine)) {
                return Ok(format!("Play failed: {err}"));
            }
            self.playing = Some(Playing {
                program,
                seen: false,
                effects,
                preview: None,
                frames: 0,
                stop_after: None,
                text: text.to_string(),
            });
            "in the machine"
        } else {
            if let Err(err) =
                self.start_preview(program, machine, effects, (&song, options), None, text)
            {
                return Ok(format!("Play failed: {err}"));
            }
            "in the editor"
        };
        let warnings = music::check(&song);
        let mut status = if song.play.is_empty() {
            format!("Ready to play the effects with {} {place}", engine.name)
        } else {
            format!("Playing {} with {} {place}", song.name, engine.name)
        };
        match warnings.as_slice() {
            [] => {}
            [only] => status.push_str(&format!("; {only}")),
            [first, rest @ ..] => {
                status.push_str(&format!("; {first} (and {} more warnings)", rest.len()))
            }
        }
        Ok(status)
    }

    /// Plays the note at `row` of `section` on channel `ch` on its own in
    /// the editor, as long as it is held (a second at most). Nothing
    /// happens while a song plays.
    pub fn audition(&mut self, text: &str, section: usize, row: usize, ch: usize) {
        if self.playing.is_some() {
            return;
        }
        let Ok(mut song) = music::parse(text) else {
            return;
        };
        let Some(rows) = song.sections.get(section).map(|s| &s.rows) else {
            return;
        };
        // The rows the note is held for.
        let held = 1 + rows
            .iter()
            .skip(row + 1)
            .take_while(|r| r.cells[ch].kind == music::Kind::Hold)
            .count();
        let ticks = (held as u64 * u64::from(song.speed)).clamp(8, 50);
        // Only this channel; Tier 0 plays it as its voice, without drums.
        song.voice = ch;
        if song.engine == music::Engine::Tier0 {
            for row in song.sections.iter_mut().flat_map(|s| s.rows.iter_mut()) {
                row.cells[0].drums.clear();
            }
        }
        let mut muted = [true; music::CHANNELS];
        muted[ch] = false;
        let options = PlayOptions {
            from_line: None,
            from_row: Some((section, row)),
            from_order: None,
            muted,
            mode: LoopMode::Song,
        };
        let Ok(program) = music_play::build(&song, options) else {
            return;
        };
        let machine = self
            .preview
            .as_ref()
            .map_or_else(default_machine, |p| p.machine);
        let _ = self.start_preview(
            program,
            machine,
            Vec::new(),
            (&song, options),
            Some(ticks),
            text,
        );
    }

    /// The song's text changed while it plays in the editor. If the song
    /// data keeps its layout and the timing (tempo, play order, rows per
    /// section) stays, the changed bytes are written into the running
    /// program and play goes on undisturbed: the change is heard when the
    /// player reads it. Otherwise play starts again from the row heard when
    /// the next row starts (notes sounding then start their envelopes
    /// again). Text that does not parse is skipped until it does.
    pub fn update(&mut self, text: &str) {
        let Some(playing) = &mut self.playing else {
            return;
        };
        let Some((old, options)) = &playing.preview else {
            return;
        };
        if playing.stop_after.is_some() || playing.text == text {
            return;
        }
        playing.text = text.to_string();
        let Ok(song) = music::parse(text) else {
            return;
        };
        let rows = |s: &music::Song| s.sections.iter().map(|x| x.rows.len()).collect::<Vec<_>>();
        let same_timing = song.engine == old.engine
            && song.speed == old.speed
            && song.groove == old.groove
            && song.play == old.play
            && song.loop_at == old.loop_at
            && rows(&song) == rows(old);
        let options = *options;
        if same_timing
            && let Ok(program) = music_play::build(&song, options)
            && let Some(runs) = music_play::patch(&playing.program, &program)
            && let Some(preview) = &mut self.preview
        {
            for (addr, bytes) in runs {
                preview.emu.write_mapped_memory(addr, &bytes);
            }
            playing.program = program;
            playing.preview = Some((song, options));
            return;
        }
        self.restart = true;
    }

    /// Plays the edited song again from the row heard (see [`Self::update`]).
    fn live_restart(&mut self) {
        self.restart = false;
        let Some(playing) = &self.playing else {
            return;
        };
        let Some((_, options)) = playing.preview else {
            return;
        };
        let text = playing.text.clone();
        let Ok(song) = music::parse(&text) else {
            return;
        };
        // The row heard, if the edit kept it; else the top of its section,
        // or of the song.
        let from_row = self.heard.and_then(|(section, row)| {
            let rows = song.sections.get(section)?.rows.len();
            Some((section, if row < rows { row } else { 0 }))
        });
        let options = PlayOptions {
            from_line: None,
            from_row,
            from_order: self.heard_order,
            ..options
        };
        let Ok(program) = music_play::build(&song, options) else {
            return; // the old song plays on
        };
        let effects = if program.engine == music::Engine::Tier0 {
            song.instruments.iter().map(|i| i.name.clone()).collect()
        } else {
            Vec::new()
        };
        let Some(machine) = self.preview.as_ref().map(|p| p.machine) else {
            return;
        };
        let _ = self.start_preview(program, machine, effects, (&song, options), None, &text);
    }

    fn start_preview(
        &mut self,
        program: PlayProgram,
        machine: MachineType,
        effects: Vec<String>,
        (song, options): (&music::Song, PlayOptions),
        stop_after: Option<u64>,
        text: &str,
    ) -> Result<(), String> {
        let preview = self.preview_machine(machine)?;
        let emu = &mut preview.emu;
        emu.load_snapshot(&preview.prompt)
            .map_err(|err| err.to_string())?;
        emu.run_program("song.cas", &program.cas, None)
            .map_err(|err| err.to_string())?;
        let mut started = false;
        for _ in 0..START_FRAMES {
            emu.tick();
            let _ = emu.take_audio_samples();
            let alive = emu.read_mapped_memory(program.alive, 2);
            if u16::from_le_bytes([alive[0], alive[1]]) == ALIVE {
                started = true;
                break;
            }
        }
        if !started {
            return Err("the player did not start".to_string());
        }
        self.playing = Some(Playing {
            program,
            seen: true,
            effects,
            preview: Some((song.clone(), options)),
            frames: 0,
            stop_after,
            text: text.to_string(),
        });
        self.restart_audio = true;
        Ok(())
    }

    /// The editor's machine for `machine`, booted to the prompt.
    fn preview_machine(&mut self, machine: MachineType) -> Result<&mut Preview, String> {
        if self.preview.as_ref().is_none_or(|p| p.machine != machine) {
            let mut emu = Box::new(Emu::new(machine));
            emu.set_vid_model(crate::machine::VidModel::FastFrame);
            emu.cold_boot_to_prompt(machine)?;
            let prompt = emu.save_snapshot();
            self.preview = Some(Preview {
                emu,
                machine,
                prompt,
            });
        }
        Ok(self.preview.as_mut().unwrap_or_else(|| unreachable!()))
    }

    /// Stops the player: in the editor at once, in the machine by asking
    /// the program to return to BASIC.
    pub fn stop(&mut self, emu: &mut Emu) {
        self.restart = false;
        if let Some(playing) = self.playing.take() {
            if playing.preview.is_some() {
                self.restart_audio = true;
                // Play goes on from where the music stopped.
                if playing.stop_after.is_none()
                    && let Some(heard) = self.heard.take()
                {
                    self.cue = Some(heard);
                    self.cue_order = self.heard_order.map(|order| (heard, order));
                }
            } else if playing.seen {
                emu.write_mapped_memory(playing.program.stop, &[1]);
            }
        }
    }
}

fn default_machine() -> MachineType {
    MachineType::from_id(crate::emu::DEV_BOOT_MACHINE).unwrap_or(MachineType::all_types()[0])
}

#[cfg(test)]
#[path = "music_pane_tests.rs"]
mod tests;
