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
                        Some(ExpansionCard::HostFile) => self.draw_host_drive_menus(ui),
                        None => {}
                    },
                }
            });
        }
        if devices.len() == 1 {
            ui.separator();
            ui.add_enabled(
                false,
                egui::Label::new("No disk or folder device (Machine › Expansion)"),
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
                    format!("{label}  A: {}", self.drive_mount_label(0))
                }
                None => label,
            },
        }
    }

    /// The tape status text: name and loading progress.
    fn tape_status_text(&self) -> String {
        let name = self.emu.loaded_tape.as_deref().unwrap_or("(none)");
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
        let hover = self.device_hover_text();
        ui.menu_button(text, |ui| self.draw_device_list(ui))
            .response
            .on_hover_text(hover);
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

    /// Folder entries for host file drives A: and B:, shown at the top of the
    /// Disk menu while a host file card is fitted.
    fn draw_host_drive_menus(&mut self, ui: &mut egui::Ui) {
        for drive in 0..DRIVES {
            let letter = (b'A' + drive as u8) as char;
            let title = format!("{letter}: {}", self.drive_mount_label(drive));
            ui.menu_button(title, |ui| {
                ui.label("Mount folder:");
                let files = self.emu.files().clone();
                // The default drive folders always exist, so the list is never empty.
                for folder in crate::files::DRIVE_FOLDERS {
                    if let Err(err) = files.mkdir(folder) {
                        ui.label(format!("Root folder unavailable: {err}"));
                        break;
                    }
                }
                let current = self.emu.drive_root_path(drive);
                if let Some(chosen) =
                    draw_folder_choices(ui, files.as_ref(), "", current.as_deref(), 0)
                {
                    self.mount_drive(drive, chosen);
                    ui.close();
                }
                #[cfg(not(target_arch = "wasm32"))]
                if ui.button("Other folder...").clicked() {
                    ui.close();
                    if let Some(dir) = rfd::FileDialog::new()
                        .set_directory(self.emu.drive_host_dir(drive))
                        .pick_folder()
                    {
                        let mount = match dir.strip_prefix(self.emu.root_dir()) {
                            Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
                            Err(_) => dir.to_string_lossy().into_owned(),
                        };
                        self.mount_drive(drive, mount);
                    }
                }
                ui.separator();
                let default = crate::files::DRIVE_FOLDERS[drive];
                if ui
                    .add_enabled(
                        self.emu.drive_mount(drive) != default,
                        egui::Button::new(format!("Reset to {default}")),
                    )
                    .clicked()
                {
                    self.mount_drive(drive, default.to_string());
                    ui.close();
                }
            });
        }
        ui.label("Unprefixed names use A:; LOAD \"B:NAME\" uses B:.");
    }

    fn drive_mount_label(&self, drive: usize) -> String {
        match self.emu.drive_root_path(drive) {
            Some(path) if path.is_empty() => "(root)".to_string(),
            Some(path) => path,
            None => self.emu.drive_mount(drive).to_string(),
        }
    }

    fn mount_drive(&mut self, drive: usize, mount: String) {
        if crate::files::normalize(&mount).is_ok() {
            let _ = self.emu.files().mkdir(&mount);
        }
        self.emu.set_drive_mount(drive, mount);
        self.save_app_state();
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
            if ui
                .add_enabled(tape_injectable, egui::Button::new("Inject"))
                .clicked()
            {
                match self.emu.inject_tape() {
                    Ok(()) => {
                        self.file_status = self
                            .emu
                            .loaded_tape
                            .as_ref()
                            .map(|name| format!("Injected tape: {name}"));
                        self.save_app_state();
                    }
                    Err(err) => {
                        self.file_status = Some(format!("Tape injection failed: {err}"));
                    }
                }
                ui.close();
            }

            if self.emu.tvc().is_some_and(|tvc| tvc.bus.tape_play_active()) {
                if ui.button("Stop").clicked() {
                    self.emu.stop_tape();
                    self.save_app_state();
                    ui.close();
                }
            } else if ui
                .add_enabled(tape_selected, egui::Button::new("Play"))
                .clicked()
            {
                self.emu.play_tape();
                self.save_app_state();
                ui.close();
            }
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
        let (playing, finished) = (player.is_playing(), player.is_finished());
        ui.separator();
        for description in &player.tape().descriptions {
            ui.label(description);
        }
        if playing {
            if ui.button("Stop").clicked() {
                if let Some(player) = self.emu.tape_player_mut() {
                    player.stop();
                }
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
            let is_cpc = self.emu.system() == System::Cpc;
            if let Some(player) = self.emu.tape_player_mut() {
                player.rewind();
                if is_cpc {
                    // The CPC's PLAY key stays down; the motor relay gates it.
                    player.play();
                }
            }
            ui.close();
        }
        if ui.button("Eject").clicked() {
            self.emu.eject_machine_tape();
            ui.close();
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
                        self.emu.eject_disk(drive);
                        self.save_app_state();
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
