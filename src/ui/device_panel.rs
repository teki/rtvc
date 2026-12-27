//! The device panel and the status-bar device section: the tape, VT-DOS
//! disks and host file folders, and the active `LOAD`/`SAVE` device.
//!
//! The panel stays open between clicks. What it draws from the emulator is in
//! plain functions that return the one action clicked, which `EmuApp` applies.
//! Submenus and `ui.close()` would close it, so the media part has neither.

use super::*;
use crate::devices::{ActiveDevice, Device};

/// Narrower panels put the device list above the media.
const SIDE_BY_SIDE_WIDTH: f32 = 520.0;
const NOT_BOOTED: &str = "Available once the system has booted";

/// The button that the panel hangs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PanelButton {
    MenuBar,
    StatusBar,
}

pub(super) struct DevicePanel {
    open: Option<PanelButton>,
    /// The device whose media show, which need not be the active one.
    shown: Device,
    /// The drive (0 or 1) that the media buttons act on, per slot.
    drive: [usize; 4],
    /// The recent files as they were ordered when the panel opened. Inserting
    /// one moves it to the front, which must not move the rows being clicked.
    order: Vec<String>,
}

impl Default for DevicePanel {
    fn default() -> Self {
        Self {
            open: None,
            shown: Device::Tape,
            drive: [0; 4],
            order: Vec::new(),
        }
    }
}

impl DevicePanel {
    pub(super) fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub(super) fn close(&mut self) {
        self.open = None;
    }

    /// Opens on the active device, or on the tape while there is no single one.
    fn open(&mut self, emu: &Emu, button: PanelButton) {
        self.open = Some(button);
        self.shown = match emu.active_device() {
            ActiveDevice::Single(device) => device,
            _ => Device::Tape,
        };
        self.order = [Target::Tape, Target::Disk(0)]
            .iter()
            .flat_map(|&target| recent_keys(emu, target))
            .map(|(_, key)| key)
            .collect();
    }
}

/// A file in the emulator's lists, by index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Recent(usize),
    BuiltIn(usize),
}

#[derive(Clone, Debug, PartialEq)]
enum Action {
    Show(Device),
    Activate(Device),
    Drive {
        slot: usize,
        drive: usize,
    },
    Open(Target),
    Insert {
        target: Target,
        source: Source,
        /// "Insert + use": the device to make active afterwards.
        activate: Option<Device>,
    },
    InjectFile(Source),
    Inject,
    RebootInject,
    Play,
    Stop,
    Rewind,
    Record(bool),
    Wind(usize),
    Extract(usize),
    SaveTape,
    EjectTape,
    NewDisk(usize, DiskGeometry),
    SaveDisk(usize),
    EjectDisk(usize),
    #[cfg(target_arch = "wasm32")]
    ClearRecent(Target),
}

#[derive(Debug)]
struct MediaRow {
    source: Source,
    label: String,
    inserted: bool,
}

/// The file name of a path, or the whole of a name that is not one.
fn file_label(key: &str) -> String {
    std::path::Path::new(key)
        .file_name()
        .map_or_else(|| key.to_string(), |name| name.to_string_lossy().into())
}

/// The recent files for `target`: the index in the emulator's list and the
/// path (native) or name (web). Built-in files are left out, as they have
/// their own list.
fn recent_keys(emu: &Emu, target: Target) -> Vec<(usize, String)> {
    let system = emu.system();
    let fits = |key: &str| target != Target::Tape || is_tape_for_system(key, system);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let built_in: Vec<String> = (0..emu.progs.len())
            .filter_map(|index| emu.built_in_path(index))
            .map(|path| path.to_string_lossy().into())
            .collect();
        let recents = match target {
            Target::Tape => &emu.recent_tapes,
            Target::Disk(_) => &emu.recent_disks,
        };
        recents
            .iter()
            .enumerate()
            .filter(|(_, path)| fits(path) && !built_in.contains(path))
            .map(|(index, path)| (index, path.clone()))
            .collect()
    }
    #[cfg(target_arch = "wasm32")]
    {
        let built_in = |recent: &crate::emu::WasmRecentFile| {
            (0..emu.progs.len()).any(|index| {
                emu.built_in_file(index)
                    .is_some_and(|file| file.name == recent.name && file.bytes == recent.bytes)
            })
        };
        let recents = match target {
            Target::Tape => &emu.recent_tapes_wasm,
            Target::Disk(_) => &emu.recent_disks_wasm,
        };
        recents
            .iter()
            .enumerate()
            .filter(|(_, recent)| fits(&recent.name) && !built_in(recent))
            .map(|(index, recent)| (index, recent.name.clone()))
            .collect()
    }
}

/// Puts `keys` in the order they have in `order`, new ones first.
fn keep_order(keys: &mut [(usize, String)], order: &[String]) {
    keys.sort_by_key(|(_, key)| order.iter().position(|known| known == key));
}

/// Whether `key` is what `target` holds. It goes by the file inserted, so a
/// tape that has been recorded on is no longer the file it came from.
fn is_inserted(emu: &Emu, target: Target, key: &str) -> bool {
    match target {
        Target::Tape if emu.system() == System::Tvc => {
            emu.loaded_tape_file_name.as_deref() == Some(key)
        }
        Target::Tape => emu.loaded_tape.as_deref() == Some(file_label(key).as_str()),
        Target::Disk(unit) => emu.loaded_disk_file_name[unit].as_deref() == Some(key),
    }
}

fn recent_rows(emu: &Emu, target: Target, order: &[String]) -> Vec<MediaRow> {
    let mut keys = recent_keys(emu, target);
    keep_order(&mut keys, order);
    keys.into_iter()
        .map(|(index, key)| MediaRow {
            source: Source::Recent(index),
            label: file_label(&key),
            inserted: is_inserted(emu, target, &key),
        })
        .collect()
}

fn built_in_rows(emu: &Emu, target: Target) -> Vec<MediaRow> {
    let system = emu.system();
    emu.progs
        .iter()
        .enumerate()
        .filter(|(_, entry)| match target {
            Target::Tape => entry.is_cas && is_tape_for_system(&entry.file_name, system),
            Target::Disk(_) => entry.is_disk,
        })
        .map(|(index, entry)| {
            #[cfg(not(target_arch = "wasm32"))]
            let key = emu
                .built_in_path(index)
                .map(|path| path.to_string_lossy().into_owned());
            #[cfg(target_arch = "wasm32")]
            let key = Some(entry.file_name.clone());
            MediaRow {
                source: Source::BuiltIn(index),
                label: entry.name.clone(),
                inserted: key.is_some_and(|key| is_inserted(emu, target, &key)),
            }
        })
        .collect()
}

/// A listed file by itself: saving unsaved media before it goes in can move
/// the list.
#[cfg(not(target_arch = "wasm32"))]
type MediaFile = std::path::PathBuf;
#[cfg(target_arch = "wasm32")]
type MediaFile = crate::emu::WasmRecentFile;

#[cfg(not(target_arch = "wasm32"))]
fn listed_file(emu: &Emu, target: Target, source: Source) -> Option<MediaFile> {
    match (source, target) {
        (Source::Recent(index), Target::Tape) => emu.recent_tapes.get(index).map(Into::into),
        (Source::Recent(index), Target::Disk(_)) => emu.recent_disks.get(index).map(Into::into),
        (Source::BuiltIn(index), _) => emu.built_in_path(index),
    }
}

#[cfg(target_arch = "wasm32")]
fn listed_file(emu: &Emu, target: Target, source: Source) -> Option<MediaFile> {
    match (source, target) {
        (Source::Recent(index), Target::Tape) => emu.recent_tapes_wasm.get(index),
        (Source::Recent(index), Target::Disk(_)) => emu.recent_disks_wasm.get(index),
        (Source::BuiltIn(index), _) => emu.built_in_file(index),
    }
    .cloned()
}

/// Inserts a file, or injects it, which inserts it as well.
#[cfg(not(target_arch = "wasm32"))]
fn load_file(emu: &mut Emu, target: Target, path: &MediaFile, inject: bool) -> Result<(), String> {
    match target {
        Target::Tape if inject => emu.inject_tape_file_path(path),
        Target::Tape => emu.play_tape_file_path(path),
        Target::Disk(unit) => emu.insert_disk_file_path_drive(unit, path),
    }
    .map_err(|error| error.to_string())
}

#[cfg(target_arch = "wasm32")]
fn load_file(emu: &mut Emu, target: Target, file: &MediaFile, inject: bool) -> Result<(), String> {
    match target {
        Target::Tape if inject => emu.inject_tape_bytes(&file.name, &file.bytes),
        Target::Tape => emu.play_tape_bytes(&file.name, &file.bytes),
        Target::Disk(unit) => emu.insert_disk_bytes_drive(unit, &file.name, &file.bytes),
    }
    .map_err(|error| error.to_string())
}

/// Device name and what is inserted, such as `ex1: VT-DOS  A: x.dsk`.
fn device_summary(emu: &Emu, device: Device) -> String {
    let label = device.label(&emu.machine_type);
    match device {
        Device::Card(slot) if emu.machine_type.slots[slot] == Some(ExpansionCard::HostFile) => {
            format!("{label}: {}", host_folder_label(emu))
        }
        _ => std::iter::once(label)
            .chain(device_media(emu, device))
            .collect::<Vec<_>>()
            .join("  "),
    }
}

fn host_folder_label(emu: &Emu) -> String {
    match emu.host_folder_root_path() {
        Some(path) if path.is_empty() => "(root)".to_string(),
        Some(path) => path,
        None => emu.host_folder().to_string(),
    }
}

/// Decides when the status bar has the tape beside another active device: a
/// game's own loader reads the cassette port whatever the selectors say.
#[derive(Default)]
pub(super) struct TapeShown {
    until: f64,
}

impl TapeShown {
    /// How long the tape stays after its motor stopped, in seconds, so that
    /// the stops between blocks do not make the bar jump.
    const HOLD: f64 = 1.0;

    fn update(&mut self, running: bool, now: f64) -> bool {
        if running {
            self.until = now + Self::HOLD;
        }
        now < self.until
    }
}

/// The devices: **Use** makes one active and shows its media, the name only
/// shows them.
fn device_list(ui: &mut egui::Ui, emu: &Emu, shown: Device) -> Option<Action> {
    let mut action = None;
    let active = emu.active_device();
    let machine = emu.machine_type;
    ui.weak("LOAD/SAVE device");
    for device in emu.devices() {
        ui.horizontal(|ui| {
            if ui
                .selectable_label(shown == device, device.label(&machine))
                .on_hover_text("Show its media")
                .clicked()
            {
                action = Some(Action::Show(device));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if active == ActiveDevice::Single(device) {
                    ui.colored_label(LED_ON, "in use")
                        .on_hover_text("LOAD, SAVE, OPEN and VERIFY use this device");
                } else if ui
                    .add_enabled(active != ActiveDevice::Unknown, egui::Button::new("Use"))
                    .on_hover_text("Make LOAD, SAVE, OPEN and VERIFY use this device")
                    .on_disabled_hover_text(NOT_BOOTED)
                    .clicked()
                {
                    action = Some(Action::Activate(device));
                }
                if let ActiveDevice::Mixed { input, output } = active {
                    // Right to left, so that it reads "in out".
                    for (used, tag) in [(output, "out"), (input, "in")] {
                        if used == device {
                            ui.weak(tag);
                        }
                    }
                }
            });
        });
        let mut lines = device_media(emu, device);
        if emu.default_device() == Some(device) {
            lines.push("default after reset".to_string());
        }
        if !lines.is_empty() {
            ui.indent(("rtvc_device", device.id()), |ui| {
                for line in lines {
                    ui.add(egui::Label::new(egui::RichText::new(line).small()).truncate());
                }
            });
        }
    }
    action
}

/// What is in a device, one line per tape or disk.
fn device_media(emu: &Emu, device: Device) -> Vec<String> {
    match device {
        Device::Tape => emu.loaded_tape.iter().cloned().collect(),
        Device::Card(slot) => (0..emu.disk_unit_count())
            .filter(|&unit| emu.disk_unit_target(unit).is_some_and(|(s, _)| s == slot))
            .filter_map(|unit| {
                let drive = if unit % 2 == 0 { "A:" } else { "B:" };
                Some(format!("{drive} {}", emu.loaded_disk[unit].as_ref()?))
            })
            .collect(),
    }
}

/// The name of what is inserted, with Open file... at the right.
fn media_title(ui: &mut egui::Ui, name: Option<&str>, target: Target) -> Option<Action> {
    let mut action = None;
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), ui.spacing().interact_size.y),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            if ui.button("Open file...").clicked() {
                action = Some(Action::Open(target));
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let text = match name {
                    Some(name) => egui::RichText::new(name).strong(),
                    None => egui::RichText::new("(empty)").weak(),
                };
                ui.add(egui::Label::new(text).truncate());
            });
        },
    );
    action
}

/// The tape: its buttons, its files, and the tapes to insert.
fn tape_media(ui: &mut egui::Ui, emu: &Emu, order: &[String]) -> Option<Action> {
    let tvc = emu.system() == System::Tvc;
    let mut action = media_title(ui, emu.loaded_tape.as_deref(), Target::Tape);
    ui.horizontal_wrapped(|ui| {
        let mut button = |ui: &mut egui::Ui, enabled, text: &str, hint: &str, result| {
            let mut response = ui.add_enabled(enabled, egui::Button::new(text));
            if !hint.is_empty() {
                response = response.on_hover_text(hint);
            }
            if response.clicked() {
                action = Some(result);
            }
        };
        if tvc {
            let injectable = emu.can_inject_tape();
            button(
                ui,
                injectable,
                "Inject",
                "Write the tape's program into memory as the machine is now",
                Action::Inject,
            );
            button(
                ui,
                injectable,
                "Reboot + inject",
                "Cold boot to the BASIC prompt at once, then inject",
                Action::RebootInject,
            );
        }
        let player = emu.tape_player();
        if player.is_some_and(|player| player.is_playing()) {
            button(ui, true, "Stop", "", Action::Stop);
        } else {
            let ready = player.is_some_and(|player| !player.is_finished());
            button(ui, ready, "Play", "", Action::Play);
        }
        button(ui, player.is_some(), "Rewind", "", Action::Rewind);
        if tvc {
            let recording = emu.tape_recording();
            if ui
                .add(egui::Button::new("Record").selected(recording))
                .on_hover_text(
                    "REC and PLAY down: SAVE and OPEN OUTPUT write onto the tape at its \
                     position and record over what follows. With no tape in, a blank \
                     tape goes in. Save as... keeps it.",
                )
                .clicked()
            {
                action = Some(Action::Record(!recording));
            }
        }
        let mut last = |text: &str, hint: &str, result| {
            if ui
                .add_enabled(player.is_some(), egui::Button::new(text))
                .on_hover_text(hint)
                .clicked()
            {
                action = Some(result);
            }
        };
        last(
            "Save as...",
            "The tape as an image file: .tvt on the TVC",
            Action::SaveTape,
        );
        last("Eject", "Take the tape out", Action::EjectTape);
    });
    ui.separator();
    media_scroll(ui, |ui| {
        let files = tape_contents(ui, emu);
        let list = media_list(ui, emu, Target::Tape, Device::Tape, order);
        action = action.take().or(files).or(list);
    });
    action
}

/// The tape's files (TVC) or blocks (Zx82, CPC); a click winds there.
fn tape_contents(ui: &mut egui::Ui, emu: &Emu) -> Option<Action> {
    let player = emu.tape_player()?;
    let position = player.position();
    let tvc = emu.system() == System::Tvc;
    let items: Vec<(usize, String)> = if tvc {
        emu.tape_files()
            .iter()
            .enumerate()
            .map(|(index, found)| (found.segment, tape_file_label(index, &found.file)))
            .collect()
    } else {
        let blocks = player.tape().blocks.iter().enumerate();
        blocks
            .map(|(index, block)| (block.segment, format!("{}. {}", index + 1, block.label)))
            .collect()
    };
    let current = if tvc {
        items.iter().rposition(|(segment, _)| *segment <= position)
    } else {
        player.current_block()
    };
    let mut action = None;
    egui::CollapsingHeader::new(format!("On this tape ({})", items.len()))
        .id_salt(("rtvc_tape_contents", &emu.loaded_tape))
        .default_open(items.len() > 1)
        .show(ui, |ui| {
            for description in &player.tape().descriptions {
                ui.weak(description);
            }
            for (index, (segment, label)) in items.iter().enumerate() {
                let extract = [(
                    "Extract",
                    "Save as a .cas file",
                    Some(Action::Extract(index)),
                )];
                let buttons = if tvc { &extract[..] } else { &[] };
                let row = row(ui, label, current == Some(index), "Wind here", buttons);
                match row {
                    Some(RowClick::Name) => action = Some(Action::Wind(*segment)),
                    Some(RowClick::Button(result)) => action = Some(result),
                    None => {}
                }
            }
        });
    action
}

/// A VT-DOS card: the drive that everything acts on, its buttons, and the
/// disks to insert.
fn disk_media(
    ui: &mut egui::Ui,
    emu: &Emu,
    slot: usize,
    drive: usize,
    order: &[String],
) -> Option<Action> {
    let unit = (0..emu.disk_unit_count())
        .find(|&unit| emu.disk_unit_target(unit) == Some((slot, drive)))?;
    let mut action = None;
    ui.horizontal(|ui| {
        ui.label("Drive");
        for (choice, name) in ["A:", "B:"].into_iter().enumerate() {
            if ui.selectable_label(drive == choice, name).clicked() {
                action = Some(Action::Drive {
                    slot,
                    drive: choice,
                });
            }
        }
    });
    let loaded = emu.loaded_disk[unit].as_deref();
    action = action.or(media_title(ui, loaded, Target::Disk(unit)));
    ui.horizontal_wrapped(|ui| {
        for geometry in [DiskGeometry::TVC_360K, DiskGeometry::TVC_720K] {
            if ui
                .button(format!("New {}", geometry.label))
                .on_hover_text("Insert a new formatted disk")
                .clicked()
            {
                action = Some(Action::NewDisk(unit, geometry));
            }
        }
        for (text, result) in [
            ("Save as...", Action::SaveDisk(unit)),
            ("Eject", Action::EjectDisk(unit)),
        ] {
            if ui
                .add_enabled(loaded.is_some(), egui::Button::new(text))
                .clicked()
            {
                action = Some(result);
            }
        }
    });
    ui.separator();
    media_scroll(ui, |ui| {
        let list = media_list(ui, emu, Target::Disk(unit), Device::Card(slot), order);
        action = action.take().or(list);
    });
    action
}

fn media_scroll(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui)) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, content);
}

/// The recent and built-in files for `target`, which belongs to `device`.
fn media_list(
    ui: &mut egui::Ui,
    emu: &Emu,
    target: Target,
    device: Device,
    order: &[String],
) -> Option<Action> {
    let mut action = None;
    let tvc = emu.system() == System::Tvc;
    let booted = emu.active_device() != ActiveDevice::Unknown;
    let recent = recent_rows(emu, target, order);
    for (title, rows) in [("Recent", recent), ("Built-in", built_in_rows(emu, target))] {
        if rows.is_empty() {
            continue;
        }
        ui.horizontal(|ui| {
            ui.weak(title);
            // Beside the title, away from the rows.
            #[cfg(target_arch = "wasm32")]
            if title == "Recent" && ui.small_button("Clear").clicked() {
                action = Some(Action::ClearRecent(target));
            }
        });
        for item in rows {
            let insert = |activate| Action::Insert {
                target,
                source: item.source,
                activate,
            };
            let mut buttons = Vec::new();
            if tvc {
                buttons.push((
                    "Insert + use",
                    "Insert it and make this the LOAD/SAVE device",
                    booted.then(|| insert(Some(device))),
                ));
            }
            if tvc && target == Target::Tape {
                buttons.push((
                    "Inject",
                    "Insert it and write its program into memory",
                    Some(Action::InjectFile(item.source)),
                ));
            }
            match row(ui, &item.label, item.inserted, "Insert", &buttons) {
                Some(RowClick::Name) if !item.inserted => action = Some(insert(None)),
                Some(RowClick::Button(result)) => action = Some(result),
                _ => {}
            }
        }
    }
    action
}

enum RowClick {
    Name,
    Button(Action),
}

/// A list row: the name, which takes the width that is left, then buttons.
fn row(
    ui: &mut egui::Ui,
    name: &str,
    selected: bool,
    hint: &str,
    buttons: &[(&str, &str, Option<Action>)],
) -> Option<RowClick> {
    let mut click = None;
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), ui.spacing().interact_size.y),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            for (text, hint, action) in buttons.iter().rev() {
                // An action of None is one that waits for the system to boot.
                if ui
                    .add_enabled(action.is_some(), egui::Button::new(*text).small())
                    .on_hover_text(*hint)
                    .on_disabled_hover_text(NOT_BOOTED)
                    .clicked()
                {
                    click = action.clone().map(RowClick::Button);
                }
            }
            let layout = egui::Layout::left_to_right(egui::Align::Center)
                .with_main_align(egui::Align::Min)
                .with_main_justify(true);
            ui.with_layout(layout, |ui| {
                if ui
                    .add(egui::Button::selectable(selected, name).truncate())
                    .on_hover_text(hint)
                    .clicked()
                {
                    click = Some(RowClick::Name);
                }
            });
        },
    );
    click
}

impl EmuApp {
    /// **Devices** in the menu bar.
    pub(super) fn draw_devices_menu(&mut self, ui: &mut egui::Ui) {
        let button = ui.button("Devices");
        self.draw_device_panel(&button, PanelButton::MenuBar);
    }

    /// Opens or closes the panel when `button` was clicked, and draws it when
    /// it hangs on that button.
    fn draw_device_panel(&mut self, button: &egui::Response, from: PanelButton) {
        if button.clicked() {
            if self.device_panel.open == Some(from) {
                self.device_panel.close();
            } else {
                self.device_panel.open(&self.emu, from);
            }
        }
        if self.device_panel.open != Some(from) {
            return;
        }
        // The machine may have changed under the panel, from the TCP debugger.
        if !self.emu.devices().contains(&self.device_panel.shown) {
            self.device_panel.shown = Device::Tape;
        }
        let screen = button.ctx.content_rect();
        let width = (screen.width() - 32.0).min(620.0);
        // With the list above the media, both need the height.
        let most = if width < SIDE_BY_SIDE_WIDTH {
            560.0
        } else {
            400.0
        };
        let height = (screen.height() - 90.0).clamp(160.0, most);
        let mut open = true;
        let mut action = None;
        egui::Popup::new(
            // One id per button: a panel that was open on the last frame
            // takes the click on the other button as one outside it.
            egui::Id::new(("rtvc_device_panel", from == PanelButton::MenuBar)),
            button.ctx.clone(),
            button,
            button.layer_id,
        )
        .open_bool(&mut open)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .align(match from {
            PanelButton::MenuBar => egui::RectAlign::BOTTOM_START,
            PanelButton::StatusBar => egui::RectAlign::TOP_START,
        })
        .show(|ui| {
            ui.set_width(width);
            ui.set_height(height);
            action = self.draw_panel_content(ui);
        });
        // The unsaved-media question lies over the panel; its clicks and its
        // Escape are not meant for it.
        if !open && self.media_prompt.is_none() {
            self.device_panel.close();
        }
        if let Some(action) = action {
            self.apply_device_action(action, &button.ctx);
        }
    }

    fn draw_panel_content(&mut self, ui: &mut egui::Ui) -> Option<Action> {
        if self.emu.system() != System::Tvc {
            return tape_media(ui, &self.emu, &self.device_panel.order);
        }
        let shown = self.device_panel.shown;
        if ui.available_width() < SIDE_BY_SIDE_WIDTH {
            let action = device_list(ui, &self.emu, shown);
            ui.separator();
            return action.or(self.draw_shown_media(ui));
        }
        ui.with_layout(egui::Layout::left_to_right(egui::Align::TOP), |ui| {
            let list = ui
                .vertical(|ui| {
                    ui.set_width(180.0);
                    device_list(ui, &self.emu, shown)
                })
                .inner;
            ui.separator();
            let media = ui.vertical(|ui| self.draw_shown_media(ui)).inner;
            list.or(media)
        })
        .inner
    }

    fn draw_shown_media(&mut self, ui: &mut egui::Ui) -> Option<Action> {
        let order = &self.device_panel.order;
        match self.device_panel.shown {
            Device::Tape => tape_media(ui, &self.emu, order),
            Device::Card(slot) => match self.emu.machine_type.slots[slot] {
                Some(ExpansionCard::VtDos12) => {
                    disk_media(ui, &self.emu, slot, self.device_panel.drive[slot], order)
                }
                Some(ExpansionCard::HostFile) => {
                    self.draw_host_folder(ui);
                    None
                }
                None => None,
            },
        }
    }

    /// The host folder card: its folder, which is the open project's, and the
    /// projects to switch to.
    fn draw_host_folder(&mut self, ui: &mut egui::Ui) {
        ui.strong(host_folder_label(&self.emu));
        ui.weak("The open project's folder; A without a project.");
        ui.separator();
        #[cfg(not(target_arch = "wasm32"))]
        self.draw_root_dir_options(ui);
        #[cfg(target_arch = "wasm32")]
        self.draw_host_file_upload(ui);
        ui.separator();
        media_scroll(ui, |ui| {
            ui.weak("Open project");
            if self.ide.draw_project_choices(ui, &mut self.emu) {
                self.save_app_state();
            }
            #[cfg(target_arch = "wasm32")]
            self.draw_host_file_downloads(ui);
        });
    }

    fn apply_device_action(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::Show(device) => self.device_panel.shown = device,
            Action::Activate(device) => {
                self.activate_device(device);
                self.device_panel.shown = device;
            }
            Action::Drive { slot, drive } => self.device_panel.drive[slot] = drive,
            Action::Open(Target::Tape) => self.load_tape_dialog(ctx.clone()),
            Action::Open(Target::Disk(unit)) => self.load_disk_dialog(unit, ctx.clone()),
            Action::Insert {
                target,
                source,
                activate,
            } => {
                if let Some(file) = listed_file(&self.emu, target, source) {
                    self.replace_media(ctx, vec![target], move |app, ctx| {
                        app.insert_listed_file(target, &file, activate, ctx);
                    });
                }
            }
            Action::InjectFile(source) => {
                if let Some(file) = listed_file(&self.emu, Target::Tape, source) {
                    self.replace_media(ctx, vec![Target::Tape], move |app, ctx| {
                        let result = load_file(&mut app.emu, Target::Tape, &file, true);
                        if result.is_ok() {
                            app.file_loaded(Target::Tape, ctx);
                            app.save_app_state();
                        }
                        app.report_injection(result);
                    });
                }
            }
            Action::Inject => {
                let result = self.emu.inject_tape().map_err(|err| err.to_string());
                self.report_injection(result);
            }
            Action::RebootInject => {
                self.emu_frame_accumulator = 0.0;
                let result = self.emu.reboot_and_inject_tape();
                self.report_injection(result.map_err(|err| err.to_string()));
            }
            Action::Play => {
                if let Some(player) = self.emu.tape_player_mut() {
                    player.play();
                }
            }
            Action::Stop => self.emu.stop_tape(),
            Action::Rewind => {
                // The TVC's and CPC's PLAY key stays down; the motor gates the
                // tape.
                let play_stays_down = self.emu.system() != System::Zx82;
                if let Some(player) = self.emu.tape_player_mut() {
                    player.rewind();
                    if play_stays_down {
                        player.play();
                    }
                }
            }
            Action::Record(on) => self.emu.set_tape_record(on),
            Action::Wind(segment) => self.emu.wind_tape_to(segment),
            Action::Extract(index) => self.extract_tape_file(index),
            Action::SaveTape => self.save_tape_image(),
            Action::EjectTape => self.replace_media(ctx, vec![Target::Tape], |app, _| {
                app.emu.eject_machine_tape();
                app.save_app_state();
            }),
            Action::NewDisk(unit, geometry) => {
                self.replace_media(ctx, vec![Target::Disk(unit)], move |app, _| {
                    match app.emu.insert_empty_disk_drive(unit, geometry) {
                        Ok(()) => app.save_app_state(),
                        Err(err) => app.file_status = Some(format!("Failed to create disk: {err}")),
                    }
                });
            }
            Action::SaveDisk(unit) => self.save_disk_dialog(unit),
            Action::EjectDisk(unit) => {
                self.replace_media(ctx, vec![Target::Disk(unit)], move |app, _| {
                    app.emu.eject_disk(unit);
                    app.save_app_state();
                });
            }
            #[cfg(target_arch = "wasm32")]
            Action::ClearRecent(target) => {
                self.clear_wasm_recents(target.recent_kind(), ctx.clone())
            }
        }
    }

    fn insert_listed_file(
        &mut self,
        target: Target,
        file: &MediaFile,
        activate: Option<Device>,
        ctx: &egui::Context,
    ) {
        match load_file(&mut self.emu, target, file, false) {
            Ok(()) => {
                self.file_loaded(target, ctx);
                self.save_app_state();
                if let Some(device) = activate {
                    self.activate_device(device);
                }
            }
            Err(err) => {
                let kind = match target {
                    Target::Tape => "Tape",
                    Target::Disk(_) => "Disk",
                };
                self.file_status = Some(format!("{kind} load failed: {err}"));
            }
        }
    }

    fn activate_device(&mut self, device: Device) {
        if let Err(err) = self.emu.set_active_device(device) {
            self.file_status = Some(format!("Device change failed: {err}"));
        }
    }

    fn report_injection(&mut self, result: Result<(), String>) {
        self.file_status = Some(match result {
            Ok(()) => format!(
                "Injected tape: {}",
                self.emu.loaded_tape.as_deref().unwrap_or("tape")
            ),
            Err(err) => format!("Tape injection failed: {err}"),
        });
    }

    /// Keeps the file just loaded in the browser's recent files.
    #[cfg(target_arch = "wasm32")]
    fn file_loaded(&self, target: Target, ctx: &egui::Context) {
        let recents = match target {
            Target::Tape => &self.emu.recent_tapes_wasm,
            Target::Disk(_) => &self.emu.recent_disks_wasm,
        };
        if let Some(recent) = recents.first() {
            self.persist_wasm_recent(target.recent_kind(), recent.clone(), ctx.clone());
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn file_loaded(&self, _target: Target, _ctx: &egui::Context) {}

    /// Saves one of the tape's TVC files as a `.cas`.
    fn extract_tape_file(&mut self, index: usize) {
        let Some(file) = self.emu.tape_files().get(index).map(|f| f.file.clone()) else {
            return;
        };
        let name = match file.name_text().to_lowercase() {
            name if name.is_empty() => "tape.cas".to_string(),
            name if name.ends_with(".cas") => name,
            name => format!("{name}.cas"),
        };
        self.save_bytes_dialog(&name, &file.to_cas());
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

    /// The status-bar device section: the active device, which opens the
    /// device panel when clicked, and any other whose motor runs.
    pub(super) fn draw_device_status(&mut self, ui: &mut egui::Ui) {
        let active = self.emu.active_device();
        let tape_active = active == ActiveDevice::Single(Device::Tape);
        let machine = self.emu.machine_type;
        let text = match active {
            ActiveDevice::Single(Device::Tape) => self.tape_status_text(),
            ActiveDevice::Single(device) => device_summary(&self.emu, device),
            ActiveDevice::Mixed { input, output } => format!(
                "In: {}  Out: {}",
                input.label(&machine),
                output.label(&machine)
            ),
            ActiveDevice::Unknown => "Device: —".to_string(),
        };
        let now = ui.input(|i| i.time);
        let tape_running = self.emu.tape_running();
        let tape_shown = self.tape_shown.update(tape_running, now);
        if tape_active {
            draw_tape_led(ui, tape_running, self.emu.get_current_tape_level());
        }
        let active_disk = match active {
            ActiveDevice::Single(Device::Card(slot)) => {
                self.draw_disk_led(ui, slot, now).map(|_| slot)
            }
            _ => None,
        };
        let hover = self.device_hover_text();
        let button = ui.button(text).on_hover_text(hover);
        self.draw_device_panel(&button, PanelButton::StatusBar);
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
        if !tape_active && tape_shown {
            ui.separator();
            draw_tape_led(ui, tape_running, self.emu.get_current_tape_level());
            ui.label(self.tape_status_text());
        }
        if tape_active || tape_shown {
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

    pub(super) fn save_tape_image(&mut self) {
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
        #[cfg(target_arch = "wasm32")]
        {
            self.save_bytes_dialog(&format!("{stem}.{extension}"), &image);
            self.emu.tape_saved(None);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(path) = self.save_bytes_dialog(&format!("{stem}.{extension}"), &image) {
            self.emu.tape_saved(Some(&path));
            self.save_app_state();
        }
    }

    /// Starts a download of `data`.
    #[cfg(target_arch = "wasm32")]
    fn save_bytes_dialog(&mut self, name: &str, data: &[u8]) {
        super::download_file(name, data, "application/octet-stream");
        self.file_status = Some(format!("Download of {name} started"));
    }

    /// Saves `data` through a save dialog and returns the file written.
    #[cfg(not(target_arch = "wasm32"))]
    fn save_bytes_dialog(&mut self, name: &str, data: &[u8]) -> Option<std::path::PathBuf> {
        let path = rfd::FileDialog::new().set_file_name(name).save_file()?;
        let result = std::fs::write(&path, data);
        self.file_status = Some(match &result {
            Ok(()) => format!("Saved: {}", path.display()),
            Err(err) => format!("Save failed: {err}"),
        });
        result.is_ok().then_some(path)
    }
}

#[cfg(target_arch = "wasm32")]
impl Target {
    fn recent_kind(self) -> &'static str {
        match self {
            Target::Tape => "tape",
            Target::Disk(_) => "disk",
        }
    }
}

/// "1. HELLO.CAS, program, 1,234 bytes".
fn tape_file_label(index: usize, file: &crate::tvc_tape::TvcTapeFile) -> String {
    format!("{}. {}", index + 1, file.describe())
}

#[cfg(test)]
#[path = "device_panel_tests.rs"]
mod tests;
