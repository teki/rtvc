//! The Machine settings dialog: everything that needs a reboot, edited as a
//! draft and applied at once.

use super::*;
use crate::devices::{Device, devices};

/// What the dialog edits. Nothing reaches the emulator until it is saved.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct MachineDraft {
    system: System,
    machine: MachineType,
    default_device: Option<Device>,
    /// Stems of the `roms/*.crt` images, read once when the dialog opens.
    carts: Vec<String>,
    /// Save was pressed while unsaved disks would be ejected: the buttons ask
    /// what to do with them.
    asking: bool,
}

/// The running machine, which the draft is compared with.
struct Current<'a> {
    system: System,
    machine: MachineType,
    default_device: Option<Device>,
    /// Names of the media that saving the draft ejects.
    ejected: &'a [String],
    /// Those of them with unsaved changes.
    unsaved: &'a [String],
    show_system: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    Cancel,
    Save,
    SaveDisk,
    Discard,
    Back,
}

impl MachineDraft {
    fn new(system: System, machine: MachineType, default_device: Option<Device>) -> Self {
        let mut carts = cartridge_stems();
        if let Some(cart) = machine.cart
            && !carts.iter().any(|stem| stem == cart.as_str())
        {
            carts.push(cart.as_str().to_string());
        }
        Self {
            system,
            machine,
            default_device: fitted_default(default_device, &machine),
            carts,
            asking: false,
        }
    }

    /// Whether saving boots a machine; else only the boot default changes.
    fn needs_reboot(&self, system: System, machine: &MachineType) -> bool {
        self.system != system || (self.system == System::Tvc && self.machine != *machine)
    }

    /// Draws the dialog and returns the button pressed.
    fn show(&mut self, ctx: &egui::Context, current: &Current) -> Option<Choice> {
        let mut choice = None;
        let modal = egui::Modal::new(egui::Id::new("rtvc_machine_settings")).show(ctx, |ui| {
            ui.set_width(360.0);
            ui.heading("Machine settings");
            ui.add_space(4.0);
            ui.add_enabled_ui(!self.asking, |ui| self.draw_rows(ui, current));
            ui.add_space(4.0);
            ui.separator();
            // Always one line, so that the rows stay put when it fills.
            let warning = if self.asking {
                format!("Unsaved changes: {}", current.unsaved.join(", "))
            } else if current.ejected.is_empty() {
                String::new()
            } else {
                format!("Will be ejected: {}", current.ejected.join(", "))
            };
            let warning = egui::RichText::new(warning).color(ui.visuals().warn_fg_color);
            ui.add(egui::Label::new(warning).truncate());
            ui.add_space(4.0);
            choice = self.draw_buttons(ui, current);
        });
        // Not `should_close`, which a click beside the dialog also sets: that
        // would throw the edits away. Escape closes an open list first.
        if modal.is_top_modal
            && !modal.any_popup_open
            && ctx.input(|i| i.key_pressed(egui::Key::Escape))
        {
            choice = Some(if self.asking {
                Choice::Back
            } else {
                Choice::Cancel
            });
        }
        choice
    }

    fn draw_buttons(&self, ui: &mut egui::Ui, current: &Current) -> Option<Choice> {
        let buttons: &[(&str, Choice)] = if self.asking {
            &[
                ("Save disk...", Choice::SaveDisk),
                ("Discard and reboot", Choice::Discard),
                ("Back", Choice::Back),
            ]
        } else if self.needs_reboot(current.system, &current.machine) {
            &[
                ("Save and reboot", Choice::Save),
                ("Cancel", Choice::Cancel),
            ]
        } else {
            &[("Save", Choice::Save), ("Cancel", Choice::Cancel)]
        };
        ui.horizontal(|ui| {
            let mut choice = None;
            for &(text, value) in buttons {
                if ui.button(text).clicked() {
                    choice = Some(value);
                }
            }
            choice
        })
        .inner
    }

    fn draw_rows(&mut self, ui: &mut egui::Ui, current: &Current) {
        egui::Grid::new("rtvc_machine_rows")
            .num_columns(3)
            .min_col_width(60.0)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                if current.show_system {
                    ui.label("System");
                    ui.horizontal(|ui| {
                        for (system, text) in [
                            (System::Tvc, "TVC"),
                            (System::Zx82, "Zx82"),
                            (System::Cpc, "CPC 464"),
                        ] {
                            ui.selectable_value(&mut self.system, system, text);
                        }
                    });
                    changed_mark(ui, self.system != current.system);
                    ui.end_row();
                }
                if self.system == System::Tvc {
                    self.draw_tvc_rows(ui, current);
                }
            });
    }

    fn draw_tvc_rows(&mut self, ui: &mut egui::Ui, current: &Current) {
        // With another system running there is no TVC to differ from.
        let running = (current.system == System::Tvc).then_some(current.machine);
        let machine = &mut self.machine;

        ui.label("Preset");
        combo(
            ui,
            "preset",
            machine.preset_label().unwrap_or("Custom"),
            |ui| {
                for preset in MachineType::all_types() {
                    ui.selectable_value(machine, preset, preset.label());
                }
            },
        );
        ui.end_row();

        ui.label("Memory");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut machine.is_plus, false, "64k");
            ui.selectable_value(&mut machine.is_plus, true, "64k+");
        });
        changed_mark(ui, running.is_some_and(|m| m.is_plus != machine.is_plus));
        ui.end_row();

        ui.label("System ROM");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut machine.rom_version, RomVersion::V1_2, "1.2");
            ui.selectable_value(&mut machine.rom_version, RomVersion::V2_2, "2.2");
        });
        changed_mark(
            ui,
            running.is_some_and(|m| m.rom_version != machine.rom_version),
        );
        ui.end_row();

        ui.label("Cartridge");
        let cart = machine.cart;
        combo(
            ui,
            "cart",
            cart.as_ref().map_or("(none)", CartId::as_str),
            |ui| {
                ui.selectable_value(&mut machine.cart, None, "(none)");
                for stem in &self.carts {
                    if let Some(cart) = CartId::new(stem) {
                        ui.selectable_value(&mut machine.cart, Some(cart), stem);
                    }
                }
            },
        );
        changed_mark(ui, running.is_some_and(|m| m.cart != machine.cart));
        ui.end_row();

        for slot in 0..machine.slots.len() {
            ui.label(format!("ex{slot}")).on_hover_text(format!(
                "Expansion connector CH{}, I/O {}0h",
                slot + 1,
                slot + 1
            ));
            let card = &mut machine.slots[slot];
            let text = card.map_or("(none)", ExpansionCard::label);
            combo(ui, &format!("ex{slot}"), text, |ui| {
                ui.selectable_value(card, None, "(none)");
                for choice in ExpansionCard::ALL {
                    ui.selectable_value(card, Some(choice), choice.label());
                }
            });
            changed_mark(
                ui,
                running.is_some_and(|m| m.slots[slot] != machine.slots[slot]),
            );
            ui.end_row();
        }

        self.default_device = fitted_default(self.default_device, machine);
        ui.label("Device after reset")
            .on_hover_text("The LOAD/SAVE device set whenever a reset reaches the BASIC prompt");
        let text = self
            .default_device
            .map_or("Card decides".to_string(), |d| d.label(machine));
        let default = &mut self.default_device;
        combo(ui, "default", &text, |ui| {
            ui.selectable_value(default, None, "Card decides")
                .on_hover_text("The last card that sets itself up at boot wins, as on a real TVC");
            for device in devices(machine) {
                ui.selectable_value(default, Some(device), device.label(machine));
            }
        });
        changed_mark(ui, self.default_device != current.default_device);
        ui.end_row();
    }
}

/// The boot default, or "card decides" when `machine` lacks that card.
fn fitted_default(device: Option<Device>, machine: &MachineType) -> Option<Device> {
    device.filter(|device| devices(machine).contains(device))
}

fn combo(ui: &mut egui::Ui, id: &str, text: &str, content: impl FnOnce(&mut egui::Ui)) {
    egui::ComboBox::from_id_salt(("rtvc_machine", id))
        .selected_text(text)
        .width(170.0)
        .show_ui(ui, content);
}

fn changed_mark(ui: &mut egui::Ui, changed: bool) {
    ui.weak(if changed { "changed" } else { "" });
}

impl EmuApp {
    pub(super) fn open_machine_dialog(&mut self) {
        self.release_screen_capture();
        self.machine_dialog = Some(MachineDraft::new(
            self.emu.system(),
            self.emu.machine_type,
            self.emu.default_device(),
        ));
    }

    /// The disk units that saving `draft` ejects.
    fn units_lost_by(&self, draft: &MachineDraft) -> Vec<usize> {
        if self.emu.system() != System::Tvc {
            Vec::new()
        } else if draft.system == System::Tvc {
            self.emu.disks_without_drive(&draft.machine)
        } else {
            (0..self.emu.loaded_disk.len())
                .filter(|&unit| self.emu.loaded_disk[unit].is_some())
                .collect()
        }
    }

    pub(super) fn draw_machine_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut draft) = self.machine_dialog.take() else {
            return;
        };
        let lost = self.units_lost_by(&draft);
        let name = |unit: &usize| self.emu.loaded_disk[*unit].clone().unwrap_or_default();
        let mut ejected: Vec<String> = lost.iter().map(name).collect();
        if draft.system != self.emu.system() {
            ejected.extend(self.emu.loaded_tape.clone());
        }
        let unsaved: Vec<String> = lost
            .iter()
            .filter(|&&unit| self.emu.disk_dirty(unit))
            .map(name)
            .collect();
        let choice = draft.show(
            ctx,
            &Current {
                system: self.emu.system(),
                machine: self.emu.machine_type,
                default_device: self.emu.default_device(),
                ejected: &ejected,
                unsaved: &unsaved,
                // The Zx82 and CPC are game-conversion aids, so the choice is
                // a developer tool. It also shows while one of them runs, as
                // the way back. The web build has neither.
                show_system: cfg!(not(target_arch = "wasm32"))
                    && (self.workspace.is_developer() || self.emu.system() != System::Tvc),
            },
        );
        match choice {
            None => {}
            Some(Choice::Cancel) => return,
            Some(Choice::Back) => draft.asking = false,
            Some(Choice::Discard) => return self.apply_machine_draft(&draft),
            Some(Choice::SaveDisk) => {
                if let Some(&unit) = self.emu.unsaved_disks(&lost).first() {
                    self.save_disk_dialog(unit);
                }
                // Disks left over, or a cancelled file dialog, keep asking.
                if self.emu.unsaved_disks(&lost).is_empty() {
                    return self.apply_machine_draft(&draft);
                }
            }
            Some(Choice::Save) => {
                if self.emu.unsaved_disks(&lost).is_empty() {
                    return self.apply_machine_draft(&draft);
                }
                draft.asking = true;
            }
        }
        self.machine_dialog = Some(draft);
    }

    fn apply_machine_draft(&mut self, draft: &MachineDraft) {
        if draft.system == System::Tvc {
            // Before the boot, which uses it.
            self.emu.set_default_device(draft.default_device);
        }
        if draft.needs_reboot(self.emu.system(), &self.emu.machine_type) {
            let vid_model = self.emu.vid_model();
            let result = match draft.system {
                System::Tvc => self.emu.reload(draft.machine),
                System::Zx82 => self.emu.switch_to_zx82(),
                System::Cpc => self.emu.switch_to_cpc(),
            };
            self.emu.set_vid_model(vid_model);
            self.emu_frame_accumulator = 0.0;
            self.file_status = Some(match result {
                Ok(()) => format!("Booted {}", self.machine_label()),
                Err(err) => err,
            });
        }
        self.save_app_state();
    }

    /// The running machine's name for the status bar.
    pub(super) fn machine_label(&self) -> String {
        if self.emu.system() == System::Tvc {
            self.emu.machine_type.label()
        } else {
            self.emu.system_label().to_string()
        }
    }
}

#[cfg(test)]
#[path = "machine_dialog_tests.rs"]
mod tests;
