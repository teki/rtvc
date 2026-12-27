//! The Devices menu and the status-bar device section: the tape, VT-DOS
//! disks and host file folders, and the active `LOAD`/`SAVE` device.

use super::*;
use crate::devices::{ActiveDevice, Device};

impl EmuApp {
    /// The Devices menu of the menu bar.
    pub(super) fn draw_devices_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("Devices", |ui| self.draw_device_list(ui));
    }

    /// One submenu per device, shared by the menu bar and the status bar.
    fn draw_device_list(&mut self, ui: &mut egui::Ui) {
        if self.emu.system() != System::Tvc {
            ui.menu_button(self.device_summary(Device::Tape), |ui| {
                self.draw_machine_tape_menu(ui)
            });
            return;
        }
        let active = self.emu.active_device();
        let devices = self.emu.devices();
        self.draw_default_device_menu(ui, &devices);
        ui.separator();
        for &device in &devices {
            let mark = if active.uses(device) { "●" } else { "○" };
            ui.menu_button(format!("{mark} {}", self.device_summary(device)), |ui| {
                self.draw_active_device_item(ui, device, active);
                self.draw_make_default_item(ui, device);
                ui.separator();
                match device {
                    Device::Tape => self.draw_tvc_tape_items(ui),
                    Device::Card(slot) => match self.emu.machine_type.slots[slot] {
                        Some(ExpansionCard::VtDos12) => self.draw_disk_image_entries(ui),
                        Some(ExpansionCard::HostFile) => self.draw_host_folder_items(ui),
                        None => {}
                    },
                }
            });
        }
        if devices.len() == 1 {
            ui.separator();
            ui.add_enabled(
                false,
                egui::Label::new("No disk or folder device (Machine › Machine settings)"),
            );
        }
    }

    /// The "Active device" choice at the top of a device submenu.
    fn draw_active_device_item(&mut self, ui: &mut egui::Ui, device: Device, active: ActiveDevice) {
        let selected = active == ActiveDevice::Single(device);
        let response = ui
            .add_enabled(
                active != ActiveDevice::Unknown,
                egui::RadioButton::new(selected, "Active device"),
            )
            .on_hover_text("LOAD, SAVE, OPEN and VERIFY use this device")
            .on_disabled_hover_text("Available once the system has booted");
        if response.clicked() && !selected {
            if let Err(err) = self.emu.set_active_device(device) {
                self.file_status = Some(format!("Device change failed: {err}"));
            }
            ui.close();
        }
    }

    /// "Make default after reset": sets the boot default and the active
    /// device at once.
    fn draw_make_default_item(&mut self, ui: &mut egui::Ui, device: Device) {
        let is_default = self.emu.default_device() == Some(device);
        if ui
            .add(egui::RadioButton::new(
                is_default,
                "Make default after reset",
            ))
            .on_hover_text("Set this device again whenever a reset reaches the BASIC prompt")
            .clicked()
            && !is_default
        {
            self.emu.set_default_device(Some(device));
            // Still booting: the default is set at the prompt anyway.
            let _ = self.emu.set_active_device(device);
            self.save_app_state();
            ui.close();
        }
    }

    /// The "Default after reset" line at the top of the Devices menu.
    fn draw_default_device_menu(&mut self, ui: &mut egui::Ui, devices: &[Device]) {
        let machine = self.emu.machine_type;
        let current = self.emu.default_device();
        let title = match current {
            Some(device) => format!("Default after reset: {}", device.label(&machine)),
            None => "Default after reset: card decides".to_string(),
        };
        ui.menu_button(title, |ui| {
            let mut choice = None;
            if ui
                .radio(current.is_none(), "Card decides")
                .on_hover_text("The last card that sets itself up at boot wins, as on a real TVC")
                .clicked()
            {
                choice = Some(None);
            }
            for &device in devices {
                if ui
                    .radio(current == Some(device), device.label(&machine))
                    .clicked()
                {
                    choice = Some(Some(device));
                }
            }
            if let Some(default) = choice {
                self.emu.set_default_device(default);
                self.save_app_state();
                ui.close();
            }
        });
    }

    /// Device name and what is inserted, such as `ex1: VT-DOS  A: x.dsk`.
    fn device_summary(&self, device: Device) -> String {
        let label = device.label(&self.emu.machine_type);
        match device {
            Device::Tape => match self.emu.loaded_tape.as_deref() {
                Some(name) => format!("{label}: {name}"),
                None => label,
            },
            Device::Card(slot) => match self.emu.machine_type.slots[slot] {
                Some(ExpansionCard::VtDos12) => {
                    let mut text = label;
                    for (unit, name) in self.emu.loaded_disk.iter().enumerate() {
                        if let Some(name) = name {
                            text.push_str(&format!("  {} {name}", self.emu.disk_unit_label(unit)));
                        }
                    }
                    text
                }
                Some(ExpansionCard::HostFile) => {
                    format!("{label}: {}", self.host_folder_label())
                }
                None => label,
            },
        }
    }

    /// The tape status text: name and loading progress.
    fn tape_status_text(&self) -> String {
        let name = self.emu.loaded_tape.as_deref().unwrap_or("(none)");
        if self.emu.tape_recording() {
            return format!("Tape: {name} REC");
        }
        match self.tape_percent() {
            Some(percent) => format!("Tape: {name} {percent}%"),
            None => format!("Tape: {name}"),
        }
    }

    fn tape_percent(&self) -> Option<u8> {
        self.emu
            .tape_player()
            .filter(|player| player.is_playing())
            .map(|player| player.progress_percent())
            .or_else(|| {
                self.emu
                    .tvc()
                    .and_then(|tvc| tvc.bus.tape_progress_percent())
            })
    }

    /// Whether a tape is playing, on any machine.
    fn tape_playing(&self) -> bool {
        self.emu
            .tape_player()
            .is_some_and(|player| player.is_playing())
            || self.emu.tvc().is_some_and(|tvc| tvc.bus.tape_play_active())
    }

    /// The status-bar device section: the active device, which opens the
    /// device list when clicked, and the tape while it plays.
    pub(super) fn draw_device_status(&mut self, ui: &mut egui::Ui) {
        let active = self.emu.active_device();
        let tape_active = active == ActiveDevice::Single(Device::Tape);
        let machine = self.emu.machine_type;
        let text = match active {
            ActiveDevice::Single(Device::Tape) => self.tape_status_text(),
            ActiveDevice::Single(device) => self.device_summary(device),
            ActiveDevice::Mixed { input, output } => format!(
                "In: {}  Out: {}",
                input.label(&machine),
                output.label(&machine)
            ),
            ActiveDevice::Unknown => "Device: —".to_string(),
        };
        if tape_active {
            draw_tape_led(ui, self.tape_playing(), self.emu.get_current_tape_level());
        }
        let now = ui.input(|i| i.time);
        let active_disk = match active {
            ActiveDevice::Single(Device::Card(slot)) => {
                self.draw_disk_led(ui, slot, now).map(|_| slot)
            }
            _ => None,
        };
        let hover = self.device_hover_text();
        ui.menu_button(text, |ui| self.draw_device_list(ui))
            .response
            .on_hover_text(hover);
        // A running drive is shown even when another device is active: a
        // program that loaded from disk with interrupts off leaves the
        // motor on until VT-DOS gets its interrupt to stop it.
        for slot in self
            .emu
            .tvc()
            .map(|tvc| tvc.hbf_slots())
            .unwrap_or_default()
        {
            if Some(slot) == active_disk {
                continue;
            }
            let running = self
                .emu
                .tvc()
                .and_then(|tvc| tvc.drive_activity(slot))
                .is_some_and(|a| a.motor_on);
            let flashing = self.disk_leds[slot].flash_until > now;
            if running || flashing {
                ui.separator();
                self.draw_disk_led(ui, slot, now);
                ui.label(Device::Card(slot).label(&machine));
            }
        }
        if !tape_active && self.tape_playing() {
            // A game's own loader reads the cassette port whatever the
            // selectors say, so a playing tape is always shown.
            ui.separator();
            draw_tape_led(ui, true, self.emu.get_current_tape_level());
            ui.label(self.tape_status_text());
        }
        if tape_active || self.tape_playing() {
            self.draw_warp_checkbox(ui);
        }
    }

    /// The floppy LED of the HBF card in `slot`: green while the motor
    /// bit is set, yellow for a moment after each controller command.
    /// Returns `None`, drawing nothing, when the slot holds no HBF card.
    fn draw_disk_led(&mut self, ui: &mut egui::Ui, slot: usize, now: f64) -> Option<()> {
        let activity = self.emu.tvc()?.drive_activity(slot)?;
        let led = &mut self.disk_leds[slot];
        if activity.accesses != led.accesses {
            led.accesses = activity.accesses;
            led.flash_until = now + 0.12;
        }
        let flashing = led.flash_until > now;
        if flashing {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(40));
        }
        let color = if flashing {
            LED_BRIGHT
        } else if activity.motor_on {
            LED_ON
        } else {
            LED_OFF
        };
        let drive = match activity.selected {
            Some(0) => "A: selected".to_string(),
            Some(1) => "B: selected".to_string(),
            Some(drive) => format!("DS{drive} selected"),
            None => "no drive selected".to_string(),
        };
        let motor = if activity.motor_on { "on" } else { "off" };
        draw_led(ui, color).on_hover_text(format!(
            "Floppy: motor {motor}, {drive}\n\
             Yellow: controller command, green: motor on"
        ));
        Some(())
    }

    fn draw_warp_checkbox(&mut self, ui: &mut egui::Ui) {
        let mut warp = self.emu.warp_loading();
        if ui
            .add_enabled(
                self.emu.tape_loading(),
                egui::Checkbox::new(&mut warp, "Warp"),
            )
            .on_hover_text("Run at full speed while the tape is loading")
            .on_disabled_hover_text("Available while a tape is loading")
            .changed()
        {
            self.emu.set_warp_loading(warp);
            self.save_app_state();
        }
    }

    fn device_hover_text(&self) -> String {
        match self.emu.tvc() {
            Some(tvc) => {
                let (input, output) = tvc.device_selectors();
                let machine = self.emu.machine_type;
                let default = match self.emu.default_device() {
                    Some(device) => device.label(&machine),
                    None => "card decides".to_string(),
                };
                format!(
                    "LOAD/SAVE device. Click to change it.\n\
                     Selectors 0B05H/0B0DH = {input:02X}H/{output:02X}H\n\
                     Default after reset: {default}"
                )
            }
            None => "Tape".to_string(),
        }
    }

    /// The host folder card's items: its folder, which is the open
    /// project's, and the projects to switch to.
    fn draw_host_folder_items(&mut self, ui: &mut egui::Ui) {
        ui.label(format!("Host folder: {}", self.host_folder_label()));
        ui.add_enabled(
            false,
            egui::Label::new("The open project's folder; A without a project."),
        );
        ui.separator();
        ui.menu_button("Open project", |ui| {
            if self.ide.draw_project_choices(ui, &mut self.emu) {
                self.save_app_state();
            }
        });
        ui.separator();
        #[cfg(not(target_arch = "wasm32"))]
        self.draw_root_dir_options(ui);
        #[cfg(target_arch = "wasm32")]
        self.draw_wasm_host_file_menu(ui);
    }

    fn host_folder_label(&self) -> String {
        match self.emu.host_folder_root_path() {
            Some(path) if path.is_empty() => "(root)".to_string(),
            Some(path) => path,
            None => self.emu.host_folder().to_string(),
        }
    }

    /// TVC tape items: open, recent and built-in tapes, Inject, Play/Stop.
    fn draw_tvc_tape_items(&mut self, ui: &mut egui::Ui) {
        {
            if ui.button("Open Tape File...").clicked() {
                self.load_tape_dialog(ui.ctx().clone());
                ui.close();
            }

            self.draw_recent_tapes(ui);

            ui.separator();

            let entries = media_entries(&self.emu.progs, |entry| entry.is_cas);
            if entries.is_empty() {
                ui.add_enabled(false, egui::Label::new("No tape images"));
            } else {
                for (index, name) in entries {
                    if ui
                        .selectable_label(self.emu.selected_prog == index, name)
                        .clicked()
                    {
                        self.emu.selected_prog = index;
                        self.emu.play_tape();
                        self.save_app_state();
                        ui.close();
                    }
                }
            }

            ui.separator();
            let tape_selected = selected_media_matches(&self.emu, |entry| entry.is_cas);
            let tape_injectable = self.emu.can_inject_tape();
            let inject = ui
                .add_enabled(tape_injectable, egui::Button::new("Inject"))
                .on_hover_text("Write the tape's program into memory as the machine is now")
                .clicked();
            let reboot = ui
                .add_enabled(tape_injectable, egui::Button::new("Reboot + inject"))
                .on_hover_text("Cold boot to the BASIC prompt at once, then inject")
                .clicked();
            if inject || reboot {
                let result = if reboot {
                    self.emu_frame_accumulator = 0.0;
                    self.emu.reboot_and_inject_tape()
                } else {
                    self.emu.inject_tape()
                };
                self.file_status = Some(match result {
                    Ok(()) => format!(
                        "Injected tape: {}",
                        self.emu.loaded_tape.as_deref().unwrap_or("tape")
                    ),
                    Err(err) => format!("Tape injection failed: {err}"),
                });
                ui.close();
            }

            if self.emu.tape_player().is_some() {
                self.draw_tape_controls(ui);
            } else if ui
                .add_enabled(tape_selected, egui::Button::new("Play"))
                .clicked()
            {
                self.emu.play_tape();
                self.save_app_state();
                ui.close();
            }
            let mut record = self.emu.tape_recording();
            if ui
                .checkbox(&mut record, "Record")
                .on_hover_text(
                    "REC and PLAY down: SAVE and OPEN OUTPUT write onto the tape at its \
                     position and record over what follows. With no tape in, a blank \
                     tape goes in. Save tape as... keeps it.",
                )
                .changed()
            {
                self.emu.set_tape_record(record);
                ui.close();
            }
        }
    }

    /// Play/Stop, Rewind, Eject, Wind to, Save tape as and, on the TVC,
    /// Extract file, for the inserted tape.
    fn draw_tape_controls(&mut self, ui: &mut egui::Ui) {
        let Some(player) = self.emu.tape_player() else {
            return;
        };
        let (playing, finished) = (player.is_playing(), player.is_finished());
        // The TVC's and CPC's PLAY key stays down; the motor gates the tape.
        let play_stays_down = self.emu.system() != System::Zx82;
        if playing {
            if ui.button("Stop").clicked() {
                self.emu.stop_tape();
                ui.close();
            }
        } else if ui
            .add_enabled(!finished, egui::Button::new("Play"))
            .clicked()
        {
            if let Some(player) = self.emu.tape_player_mut() {
                player.play();
            }
            ui.close();
        }
        if ui.button("Rewind").clicked() {
            if let Some(player) = self.emu.tape_player_mut() {
                player.rewind();
                if play_stays_down {
                    player.play();
                }
            }
            ui.close();
        }
        ui.menu_button("Wind to", |ui| self.draw_wind_items(ui));
        if self.emu.system() == System::Tvc {
            ui.menu_button("Extract file", |ui| self.draw_extract_items(ui));
        }
        if ui
            .button("Save tape as...")
            .on_hover_text("The tape as an image file: .tvt on the TVC")
            .clicked()
        {
            self.save_tape_image();
            ui.close();
        }
        if ui.button("Eject").clicked() {
            self.emu.eject_machine_tape();
            self.save_app_state();
            ui.close();
        }
    }

    /// The tape's files (TVC) or blocks (Zx82, CPC); a click winds there.
    fn draw_wind_items(&mut self, ui: &mut egui::Ui) {
        let Some(player) = self.emu.tape_player() else {
            return;
        };
        let position = player.position();
        let mut wind = None;
        if ui
            .selectable_label(position == 0, "Start of the tape")
            .clicked()
        {
            wind = Some(0);
        }
        if self.emu.system() == System::Tvc {
            let files = self.emu.tape_files();
            if files.is_empty() {
                ui.add_enabled(false, egui::Label::new("No TVC files found"));
            }
            let current = files.iter().rposition(|found| found.segment <= position);
            for (index, found) in files.iter().enumerate() {
                if ui
                    .selectable_label(current == Some(index), tape_file_label(index, &found.file))
                    .clicked()
                {
                    wind = Some(found.segment);
                }
            }
        } else {
            let current = player.current_block();
            egui::ScrollArea::vertical()
                .max_height(400.0)
                .show(ui, |ui| {
                    for (index, block) in player.tape().blocks.iter().enumerate() {
                        let label = format!("{}. {}", index + 1, block.label);
                        if ui.selectable_label(current == Some(index), label).clicked() {
                            wind = Some(block.segment);
                        }
                    }
                });
        }
        if let Some(segment) = wind {
            self.emu.wind_tape_to(segment);
            ui.close();
        }
    }

    /// One item per TVC file on the tape; a click saves it as a `.cas`.
    fn draw_extract_items(&mut self, ui: &mut egui::Ui) {
        let files: Vec<_> = self
            .emu
            .tape_files()
            .iter()
            .map(|found| found.file.clone())
            .collect();
        if files.is_empty() {
            ui.add_enabled(false, egui::Label::new("No TVC files found"));
        }
        for (index, file) in files.iter().enumerate() {
            if ui
                .button(tape_file_label(index, file))
                .on_hover_text("Save as a .cas file")
                .clicked()
            {
                let name = match file.name_text().to_lowercase() {
                    name if name.is_empty() => "tape.cas".to_string(),
                    name if name.ends_with(".cas") => name,
                    name => format!("{name}.cas"),
                };
                self.save_bytes_dialog(&name, &file.to_cas());
                ui.close();
            }
        }
    }

    fn save_tape_image(&mut self) {
        let Some(image) = self.emu.tape_image().map(<[u8]>::to_vec) else {
            return;
        };
        let loaded = self
            .emu
            .loaded_tape
            .clone()
            .unwrap_or_else(|| "tape".to_string());
        let stem = loaded
            .rsplit_once('.')
            .map_or(loaded.as_str(), |(stem, _)| stem)
            .to_string();
        let extension = match self.emu.system() {
            System::Tvc => "tvt",
            _ => loaded.rsplit_once('.').map_or("tzx", |(_, ext)| ext),
        };
        self.save_bytes_dialog(&format!("{stem}.{extension}"), &image);
    }

    /// Saves `data` through a save dialog (native) or a download (web).
    fn save_bytes_dialog(&mut self, name: &str, data: &[u8]) {
        #[cfg(target_arch = "wasm32")]
        {
            super::download_file(name, data, "application/octet-stream");
            self.file_status = Some(format!("Download of {name} started"));
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(path) = rfd::FileDialog::new().set_file_name(name).save_file() {
            self.file_status = Some(match std::fs::write(&path, data) {
                Ok(()) => format!("Saved: {}", path.display()),
                Err(err) => format!("Save failed: {err}"),
            });
        }
    }

    /// Recent tapes that the current system can load.
    fn draw_recent_tapes(&mut self, ui: &mut egui::Ui) {
        let system = self.emu.system();

        #[cfg(target_arch = "wasm32")]
        {
            let recents: Vec<_> = self
                .emu
                .recent_tapes_wasm
                .iter()
                .filter(|recent| is_tape_for_system(&recent.name, system))
                .cloned()
                .collect();
            if !recents.is_empty() {
                ui.separator();
                ui.label("Recent Tapes:");
                for recent in recents {
                    if ui.button(&recent.name).clicked() {
                        if let Err(err) = self.emu.play_tape_bytes(&recent.name, &recent.bytes) {
                            self.file_status = Some(format!("Tape load failed: {}", err));
                        } else {
                            self.persist_wasm_recent("tape", recent, ui.ctx().clone());
                        }
                        ui.close();
                    }
                }
                if ui.button("Clear Recent Tapes").clicked() {
                    self.clear_wasm_recents("tape", ui.ctx().clone());
                    ui.close();
                }
            }
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            let recents: Vec<_> = self
                .emu
                .recent_tapes
                .iter()
                .filter(|path| is_tape_for_system(path, system))
                .cloned()
                .collect();
            if !recents.is_empty() {
                ui.separator();
                ui.label("Recent Tapes:");
                for path_str in recents {
                    let display_name = std::path::Path::new(&path_str)
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| path_str.clone());

                    if ui.button(display_name).clicked() {
                        let path = std::path::Path::new(&path_str);
                        if let Err(err) = self.emu.play_tape_file_path(path) {
                            self.file_status = Some(format!("Tape load failed: {}", err));
                        } else {
                            self.save_app_state();
                        }
                        ui.close();
                    }
                }
            }
        }
    }

    /// Tape menu for the Zx82 and CPC, which play TZX/CDT/TAP images.
    fn draw_machine_tape_menu(&mut self, ui: &mut egui::Ui) {
        if ui.button("Open Tape File...").clicked() {
            self.load_tape_dialog(ui.ctx().clone());
            ui.close();
        }
        self.draw_recent_tapes(ui);
        let Some(player) = self.emu.tape_player() else {
            ui.separator();
            ui.add_enabled(false, egui::Label::new("No tape inserted"));
            return;
        };
        ui.separator();
        for description in &player.tape().descriptions {
            ui.label(description);
        }
        self.draw_tape_controls(ui);
    }

    /// Ejects a disk, asking first when it has unsaved changes.
    fn request_disk_eject(&mut self, drive: usize) {
        #[cfg(not(target_arch = "wasm32"))]
        for error in self.emu.flush_dirty_disk_files() {
            self.file_status = Some(error);
        }
        if self.emu.disk_dirty(drive) {
            self.disk_eject_prompt = Some(drive);
        } else {
            self.emu.eject_disk(drive);
            self.save_app_state();
        }
    }

    /// Save, discard or keep a disk with unsaved changes that is to be
    /// ejected.
    pub(super) fn draw_disk_eject_prompt(&mut self, ctx: &egui::Context) {
        let Some(drive) = self.disk_eject_prompt else {
            return;
        };
        let name = self.emu.loaded_disk[drive].clone().unwrap_or_default();
        let (mut save, mut discard, mut cancel) = (false, false, false);
        egui::Modal::new(egui::Id::new("rtvc_eject_unsaved")).show(ctx, |ui| {
            ui.heading("Unsaved disk");
            ui.label(format!("{name} has unsaved changes."));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                save = ui.button("Save...").clicked();
                discard = ui.button("Eject Without Saving").clicked();
                cancel =
                    ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape));
            });
        });
        if save {
            self.save_disk_dialog(drive);
        }
        // Still dirty after Save: the file dialog was cancelled or it failed.
        if discard || (save && !self.emu.disk_dirty(drive)) {
            self.emu.eject_disk(drive);
            self.save_app_state();
            cancel = true;
        }
        if cancel {
            self.disk_eject_prompt = None;
        }
    }

    fn draw_disk_image_entries(&mut self, ui: &mut egui::Ui) {
        {
            for drive in 0..self.emu.disk_unit_count().max(2) {
                ui.menu_button(format!("Drive {}", self.emu.disk_unit_label(drive)), |ui| {
                    if ui.button("Open Disk File...").clicked() {
                        self.load_disk_dialog(drive, ui.ctx().clone());
                        ui.close();
                    }
                    for geometry in [DiskGeometry::TVC_360K, DiskGeometry::TVC_720K] {
                        if ui.button(format!("New {} Disk", geometry.label)).clicked() {
                            if let Err(err) = self.emu.insert_empty_disk_drive(drive, geometry) {
                                self.file_status = Some(format!("Failed to create disk: {}", err));
                            } else {
                                self.save_app_state();
                            }
                            ui.close();
                        }
                    }

                    let has_disk = self.emu.loaded_disk[drive].is_some();
                    if ui
                        .add_enabled(has_disk, egui::Button::new("Save Disk..."))
                        .clicked()
                    {
                        self.save_disk_dialog(drive);
                        ui.close();
                    }
                    if ui
                        .add_enabled(has_disk, egui::Button::new("Eject"))
                        .clicked()
                    {
                        self.request_disk_eject(drive);
                        ui.close();
                    }

                    #[cfg(target_arch = "wasm32")]
                    {
                        if !self.emu.recent_disks_wasm.is_empty() {
                            ui.separator();
                            ui.label("Recent Disks:");
                            for recent in self.emu.recent_disks_wasm.clone() {
                                if ui.button(&recent.name).clicked() {
                                    if let Err(err) = self.emu.insert_disk_bytes_drive(
                                        drive,
                                        &recent.name,
                                        &recent.bytes,
                                    ) {
                                        self.file_status =
                                            Some(format!("Disk load failed: {}", err));
                                    } else {
                                        self.persist_wasm_recent("disk", recent, ui.ctx().clone());
                                    }
                                    ui.close();
                                }
                            }
                        }
                        if !self.emu.recent_disks_wasm.is_empty() {
                            if ui.button("Clear Recent Disks").clicked() {
                                self.clear_wasm_recents("disk", ui.ctx().clone());
                                ui.close();
                            }
                        }
                    }

                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        if !self.emu.recent_disks.is_empty() {
                            ui.separator();
                            ui.label("Recent Disks:");
                            for path_str in self.emu.recent_disks.clone() {
                                let display_name = std::path::Path::new(&path_str)
                                    .file_name()
                                    .map(|n| n.to_string_lossy().to_string())
                                    .unwrap_or_else(|| path_str.clone());

                                if ui.button(display_name).clicked() {
                                    let path = std::path::Path::new(&path_str);
                                    if let Err(err) =
                                        self.emu.insert_disk_file_path_drive(drive, path)
                                    {
                                        self.file_status =
                                            Some(format!("Disk load failed: {}", err));
                                    } else {
                                        self.save_app_state();
                                    }
                                    ui.close();
                                }
                            }
                        }
                    }

                    if let Some(name) = self.emu.loaded_disk[drive].clone() {
                        ui.separator();
                        ui.label(format!("Loaded: {name}"));
                    }
                });
            }

            ui.separator();

            let entries = media_entries(&self.emu.progs, |entry| entry.is_disk);
            if entries.is_empty() {
                ui.add_enabled(false, egui::Label::new("No built-in disk images"));
            } else {
                ui.label("Built-in Disks:");
                for (index, name) in entries {
                    if ui
                        .selectable_label(self.emu.selected_prog == index, name)
                        .clicked()
                    {
                        self.emu.selected_prog = index;
                        self.emu.insert_selected_disk();
                        self.save_app_state();
                        ui.close();
                    }
                }
            }

            ui.separator();
            let disk_selected = selected_media_matches(&self.emu, |entry| entry.is_disk);
            if ui
                .add_enabled(disk_selected, egui::Button::new("Insert"))
                .clicked()
            {
                self.emu.insert_selected_disk();
                self.save_app_state();
                ui.close();
            }
        }
    }
}

/// "1. HELLO.CAS, program, 1,234 bytes".
fn tape_file_label(index: usize, file: &crate::tvc_tape::TvcTapeFile) -> String {
    format!("{}. {}", index + 1, file.describe())
}
