//! The IDE's row for `.mus` songs: plays the song in the emulator with its
//! engine's player ([`crate::music_play`]), from the top or from the row
//! under the text cursor, with channels muted.

use crate::emu::{Emu, MachineType};
use crate::music::{self, MusicError};
use crate::music_play::{self, ALIVE, PlayOptions, PlayProgram};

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
}

struct Playing {
    program: PlayProgram,
    /// The program was seen running.
    seen: bool,
}

#[derive(Default)]
pub struct MusicPane {
    pub muted: [bool; music::CHANNELS],
    playing: Option<Playing>,
}

impl MusicPane {
    /// Notices when the program stopped or the machine was reset; call
    /// once per frame.
    pub fn poll(&mut self, emu: &mut Emu) {
        let Some(playing) = &mut self.playing else {
            return;
        };
        let alive = emu.read_mapped_memory(playing.program.alive, 2);
        if u16::from_le_bytes([alive[0], alive[1]]) == ALIVE {
            playing.seen = true;
        } else if playing.seen {
            self.playing = None;
        }
    }

    /// Draws Play, Play from cursor, Stop and the mute toggles.
    pub fn ui(&mut self, ui: &mut egui::Ui, from: PlayFrom) -> Option<MusicCommand> {
        let mut command = None;
        ui.horizontal(|ui| {
            if ui
                .button("Play")
                .on_hover_text("Build the song for its engine's player and play it in the emulator")
                .clicked()
            {
                command = Some(MusicCommand::Play(None));
            }
            let (label, hint) = match from {
                PlayFrom::Line(_) => (
                    "Play from cursor",
                    "Start at the row under the text cursor (in its section)",
                ),
                PlayFrom::Row(..) => ("Play from row", "Start at the selected row (Space)"),
            };
            if ui.button(label).on_hover_text(hint).clicked() {
                command = Some(MusicCommand::Play(Some(from)));
            }
            if ui
                .add_enabled(self.playing.is_some(), egui::Button::new("Stop"))
                .on_hover_text("Stop the player and go back to BASIC")
                .clicked()
            {
                command = Some(MusicCommand::Stop);
            }
            ui.separator();
            ui.weak("Mute");
            for (ch, muted) in self.muted.iter_mut().enumerate() {
                ui.toggle_value(muted, format!("{}", ch + 1))
                    .on_hover_text(format!(
                        "Leave channel {} out the next time you play",
                        ch + 1
                    ));
            }
        });
        command
    }

    /// Builds the song in `text` and runs it on `machine` (cold boot).
    /// Returns a status line, or the error in the song.
    pub fn play(
        &mut self,
        emu: &mut Emu,
        text: &str,
        from: Option<PlayFrom>,
        machine: MachineType,
    ) -> Result<String, MusicError> {
        let song = music::parse(text)?;
        let options = PlayOptions {
            from_line: match from {
                Some(PlayFrom::Line(line)) => Some(line),
                _ => None,
            },
            from_row: match from {
                Some(PlayFrom::Row(section, row)) => Some((section, row)),
                _ => None,
            },
            muted: self.muted,
        };
        let program = music_play::build(&song, options).map_err(|message| MusicError {
            line: song.line.max(1),
            message,
        })?;
        self.stop(emu);
        if let Err(err) = emu.run_program("song.cas", &program.cas, Some(machine)) {
            return Ok(format!("Play failed: {err}"));
        }
        let engine = program.engine.profile();
        let warnings = music::check(&song);
        self.playing = Some(Playing {
            program,
            seen: false,
        });
        let mut status = format!("Playing {} with {}", song.name, engine.name);
        match warnings.as_slice() {
            [] => {}
            [only] => status.push_str(&format!("; {only}")),
            [first, rest @ ..] => {
                status.push_str(&format!("; {first} (and {} more warnings)", rest.len()))
            }
        }
        Ok(status)
    }

    /// Asks the program to stop the player and return to BASIC.
    pub fn stop(&mut self, emu: &mut Emu) {
        if let Some(playing) = self.playing.take()
            && playing.seen
        {
            emu.write_mapped_memory(playing.program.stop, &[1]);
        }
    }
}
