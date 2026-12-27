//! The question before a disk or tape with unsaved changes leaves the machine.
//!
//! Everything in the UI that ejects or replaces media goes through
//! [`EmuApp::replace_media`], which holds the step back until the question is
//! answered.

use super::*;

/// Where a disk or tape goes in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Target {
    Tape,
    /// A disk unit, see [`Emu::disk_unit_target`].
    Disk(usize),
}

impl Target {
    /// The tape and every disk, which starting a machine without media drops.
    pub(super) fn all() -> Vec<Target> {
        (0..crate::emu::MAX_DISK_UNITS)
            .map(Target::Disk)
            .chain([Target::Tape])
            .collect()
    }
}

/// The question, and what to do once nothing in `media` is unsaved or the
/// user gave it up.
pub(super) struct MediaPrompt {
    media: Vec<Target>,
    then: Box<dyn FnOnce(&mut EmuApp, &egui::Context)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    Save,
    Discard,
    Cancel,
}

/// Those of `media` with changes that are in no file, with their names.
pub(super) fn unsaved_media(emu: &Emu, media: &[Target]) -> Vec<(Target, String)> {
    media
        .iter()
        .filter_map(|&target| {
            let (unsaved, name) = match target {
                Target::Tape => (emu.tape_unsaved(), &emu.loaded_tape),
                Target::Disk(unit) => (emu.disk_dirty(unit), &emu.loaded_disk[unit]),
            };
            unsaved.then(|| (target, name.clone().unwrap_or_default()))
        })
        .collect()
}

fn ask(ctx: &egui::Context, unsaved: &[(Target, String)]) -> Option<Answer> {
    let mut answer = None;
    egui::Modal::new(egui::Id::new("rtvc_unsaved_media")).show(ctx, |ui| {
        ui.heading(match unsaved {
            [(Target::Tape, _)] => "Unsaved tape",
            [(Target::Disk(_), _)] => "Unsaved disk",
            _ => "Unsaved media",
        });
        for (target, name) in unsaved {
            ui.label(match target {
                Target::Tape => format!("{name} has an unsaved recording."),
                Target::Disk(_) => format!("{name} has unsaved changes."),
            });
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            for (text, value) in [
                ("Save...", Answer::Save),
                ("Discard", Answer::Discard),
                ("Cancel", Answer::Cancel),
            ] {
                if ui.button(text).clicked() {
                    answer = Some(value);
                }
            }
        });
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            answer = Some(Answer::Cancel);
        }
    });
    answer
}

impl EmuApp {
    /// Runs `then`, which takes `media` out of the machine; first asks when
    /// any of it is unsaved. Cancel drops `then`. A second request while the
    /// question is up takes the place of the first.
    pub(super) fn replace_media(
        &mut self,
        ctx: &egui::Context,
        media: Vec<Target>,
        then: impl FnOnce(&mut EmuApp, &egui::Context) + 'static,
    ) {
        // Disks from a `.dsk` file are saved by themselves.
        #[cfg(not(target_arch = "wasm32"))]
        for error in self.emu.flush_dirty_disk_files() {
            self.file_status = Some(error);
        }
        if unsaved_media(&self.emu, &media).is_empty() {
            then(self, ctx);
        } else {
            self.release_machine_keys();
            self.media_prompt = Some(MediaPrompt {
                media,
                then: Box::new(then),
            });
        }
    }

    pub(super) fn draw_media_prompt(&mut self, ctx: &egui::Context) {
        let Some(prompt) = self.media_prompt.take() else {
            return;
        };
        let unsaved = unsaved_media(&self.emu, &prompt.media);
        let answer = if unsaved.is_empty() {
            Some(Answer::Discard)
        } else {
            ask(ctx, &unsaved)
        };
        let go_on = match answer {
            None => false,
            Some(Answer::Cancel) => return,
            Some(Answer::Discard) => true,
            // False when a file dialog was cancelled or a save failed: the
            // question stays.
            Some(Answer::Save) => unsaved.iter().all(|&(target, _)| self.save_media(target)),
        };
        if go_on {
            (prompt.then)(self, ctx);
        } else {
            self.media_prompt = Some(prompt);
        }
    }

    /// Saves a disk or the tape under a name the user picks, and returns
    /// whether that was done.
    pub(super) fn save_media(&mut self, target: Target) -> bool {
        match target {
            Target::Tape => {
                // Ends a recording under way, so that the file has it.
                self.emu.set_tape_record(false);
                self.save_tape_image();
            }
            Target::Disk(unit) => self.save_disk_dialog(unit),
        }
        unsaved_media(&self.emu, &[target]).is_empty()
    }
}

#[cfg(test)]
#[path = "unsaved_media_tests.rs"]
mod tests;
