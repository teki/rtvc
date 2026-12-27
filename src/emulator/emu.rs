use std::collections::HashMap;
use std::io::Read;
use std::io::Write;
use std::path::Path;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::sync::Arc;

use crate::cpc::Cpc;
use crate::devices::{ActiveDevice, Device};
use crate::disasm::DisassembledInstruction;
#[cfg(target_arch = "wasm32")]
use crate::files::MemoryRoot;
#[cfg(not(target_arch = "wasm32"))]
use crate::files::RootDir;
use crate::files::{self, DEFAULT_HOST_FOLDER, DriveStore, FileStore};
#[cfg(not(target_arch = "wasm32"))]
use crate::host_file::DirStore;
use crate::host_file::HostFileStore;
use crate::instruction_trace::{InstructionTrace, InstructionTraceEntry};
use crate::key::{KeyTyper, TypedKeyStep};
use crate::machine::VidModel;
use crate::machine::{DebugRunToIrqResult, FramebufferRef, Machine, System};
use crate::mmu::RomBank;
use crate::snapshot::{self, Reader, Writer};
use crate::tvc::{ExecutionTrace, Tvc};
use crate::tvc_tape::{
    FoundFile, TvcTapeFile, blank_tzx, decode_files, encode_tzx, recording_to_tzx, splice_recording,
};
use crate::tzx::{Tape, TapePlayer};
use crate::z80::Z80State;
use crate::zx82::Zx82;

/// The machine the IDE's Run boots: BASIC 1.2 with the host file card in
/// slot 1, slot 0 left free for an HBF card.
pub const DEV_BOOT_MACHINE: &str = "64kplus,tvc12,ex1:hostfile";
/// The machine Gamebase launches boot: BASIC 1.2 with VT-DOS in slot 0.
pub const GAMEBASE_MACHINE: &str = "64kplus,tvc12,ex0:vtdos12";
/// Frames a warped boot may take before warp gives up. A fast boot reaches
/// the prompt in about 50.
const BOOT_WARP_MAX_FRAMES: u32 = 250;
/// Two drives for each of up to four HBF cards.
pub const MAX_DISK_UNITS: usize = 8;
/// Recent-list length per media kind. TVC, Zx82, and CPC tapes share one
/// list, which each Tape menu filters by extension.
pub const MAX_RECENT_MEDIA: usize = 10;

pub use crate::dsk::DiskGeometry;

use crate::machine_type::place_machine_rom;
pub use crate::machine_type::{CartId, ExpansionCard, MachineType, RomVersion};

#[cfg(test)]
#[path = "emu_tests.rs"]
mod tests;

#[derive(Default)]
struct EmuSnapshotState {
    machine_type: Option<MachineType>,
    selected_prog_file_name: Option<String>,
    loaded_disk_file_names: [Option<String>; MAX_DISK_UNITS],
}

#[derive(Clone)]
pub struct WasmRecentFile {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// A disk on its way from one machine to the next.
struct CarriedDisk {
    name: String,
    file_name: Option<String>,
    /// `None` when the old machine had no drive for it.
    bytes: Option<Vec<u8>>,
    dirty: bool,
    #[cfg(target_arch = "wasm32")]
    media: Option<WasmRecentFile>,
}

#[derive(Clone)]
pub struct ProgEntry {
    pub name: String,
    pub file_name: String,
    pub is_cas: bool,
    pub is_disk: bool,
}

/// Pacing estimate before the first tick has run.
pub const NOMINAL_TICK_SECONDS: f64 = 1.0 / 50.0;

pub struct Emu {
    machine: Machine,
    pub running: bool,
    // Emulated time the last `tick` covered; hosts pace by it.
    last_tick_seconds: f64,
    pub roms_loaded: bool,
    pub machine_type: MachineType,
    pub progs: Vec<ProgEntry>,
    pub selected_prog: usize,
    pub loaded_tape: Option<String>,
    /// The inserted tape as an image file (TZX for the TVC, also when it was
    /// built from a `.cas`), for saving the tape.
    tape_image: Option<Vec<u8>>,
    /// The tape image has recordings that are in no file.
    tape_changed: bool,
    /// The TVC files found on the inserted tape.
    tape_files: Vec<FoundFile>,
    pub loaded_disk: [Option<String>; MAX_DISK_UNITS],
    pub loaded_tape_file_name: Option<String>,
    pub loaded_disk_file_name: [Option<String>; MAX_DISK_UNITS],
    pub recent_tapes: Vec<String>,
    pub recent_disks: Vec<String>,
    #[cfg(target_arch = "wasm32")]
    pub recent_tapes_wasm: Vec<WasmRecentFile>,
    #[cfg(target_arch = "wasm32")]
    pub recent_disks_wasm: Vec<WasmRecentFile>,
    #[cfg(target_arch = "wasm32")]
    loaded_disk_wasm: [Option<WasmRecentFile>; MAX_DISK_UNITS],
    /// Media shipped with the web bundle (`bundled/`), listed in `progs`.
    #[cfg(target_arch = "wasm32")]
    bundled_media: Vec<WasmRecentFile>,
    typer: KeyTyper,
    timed_keys: HashMap<u32, u32>,
    tvc_fast_boot: bool,
    /// Snapshots keep the current video model instead of their own (phones,
    /// which may not run Interleaved at full speed).
    keep_vid_model_on_snapshot: bool,
    warp_loading: bool,
    /// Frames run since the fast boot that is being warped started.
    boot_warp_frames: Option<u32>,
    /// Device set at the BASIC prompt after each reset; `None` leaves the
    /// card init's choice.
    default_device: Option<Device>,
    /// The boot default waits for the BASIC prompt. No time limit: a cold
    /// boot without fast boot waits on the splash screen for a key.
    default_device_pending: bool,
    /// The last IDE build's labels by address, shown by the debugger before
    /// the ROM symbols.
    program_labels: Vec<(u16, String)>,
    /// The rtvc root folder; the host file card serves a folder inside it.
    files: Arc<dyn FileStore>,
    #[cfg(not(target_arch = "wasm32"))]
    root_dir: PathBuf,
    #[cfg(target_arch = "wasm32")]
    files_memory: Arc<MemoryRoot>,
    /// The host file card's folder: the open project's, relative to the root
    /// (or absolute on native, for the legacy single folder).
    host_folder: String,
}

impl Emu {
    pub fn new(machine_type: MachineType) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        let root_dir = default_root_dir();
        #[cfg(not(target_arch = "wasm32"))]
        let files: Arc<dyn FileStore> = Arc::new(RootDir::new(&root_dir));
        #[cfg(target_arch = "wasm32")]
        let files_memory = Arc::new(MemoryRoot::new());
        #[cfg(target_arch = "wasm32")]
        let files: Arc<dyn FileStore> = files_memory.clone();
        let mut emu = Emu {
            machine: Machine::Tvc(Tvc::new(machine_type.is_plus)),
            running: true,
            last_tick_seconds: NOMINAL_TICK_SECONDS,
            roms_loaded: false,
            machine_type,
            progs: Vec::new(),
            selected_prog: 0,
            loaded_tape: None,
            tape_image: None,
            tape_changed: false,
            tape_files: Vec::new(),
            loaded_disk: Default::default(),
            loaded_tape_file_name: None,
            loaded_disk_file_name: Default::default(),
            recent_tapes: Vec::new(),
            recent_disks: Vec::new(),
            #[cfg(target_arch = "wasm32")]
            recent_tapes_wasm: Vec::new(),
            #[cfg(target_arch = "wasm32")]
            recent_disks_wasm: Vec::new(),
            #[cfg(target_arch = "wasm32")]
            loaded_disk_wasm: Default::default(),
            #[cfg(target_arch = "wasm32")]
            bundled_media: Vec::new(),
            typer: KeyTyper::default(),
            timed_keys: HashMap::new(),
            tvc_fast_boot: false,
            keep_vid_model_on_snapshot: false,
            warp_loading: false,
            boot_warp_frames: None,
            default_device: None,
            default_device_pending: false,
            program_labels: Vec::new(),
            files,
            #[cfg(not(target_arch = "wasm32"))]
            root_dir,
            #[cfg(target_arch = "wasm32")]
            files_memory,
            host_folder: DEFAULT_HOST_FOLDER.to_string(),
        };
        emu.scan_progs();
        emu
    }

    /// The rtvc root folder as a file store.
    pub fn files(&self) -> &Arc<dyn FileStore> {
        &self.files
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn root_dir(&self) -> &Path {
        &self.root_dir
    }

    /// Moves the root; a root-relative host folder follows it.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_root_dir(&mut self, dir: PathBuf) {
        self.files = Arc::new(RootDir::new(&dir));
        self.root_dir = dir;
        self.configure_host_file_cards();
    }

    /// Browser-side root, mirrored to IndexedDB by the UI.
    #[cfg(target_arch = "wasm32")]
    pub fn files_memory(&self) -> &Arc<MemoryRoot> {
        &self.files_memory
    }

    /// The host file card's folder, as set: root-relative, or absolute on
    /// native.
    pub fn host_folder(&self) -> &str {
        &self.host_folder
    }

    /// Points the host file card at `folder`: a root-relative path, or an
    /// absolute host path on native. Takes effect immediately; files already
    /// open are written to the new folder on close.
    pub fn set_host_folder(&mut self, folder: String) {
        self.host_folder = folder;
        self.configure_host_file_cards();
    }

    /// The host folder as a root-relative path, or `None` when it is an
    /// absolute host folder outside the root.
    pub fn host_folder_root_path(&self) -> Option<String> {
        let folder = &self.host_folder;
        #[cfg(not(target_arch = "wasm32"))]
        if Path::new(folder).is_absolute() {
            return Path::new(folder)
                .strip_prefix(&self.root_dir)
                .ok()
                .and_then(|rel| files::normalize(&rel.to_string_lossy()).ok());
        }
        files::normalize(folder).ok()
    }

    /// The host folder on the host.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn host_folder_dir(&self) -> PathBuf {
        let folder = Path::new(&self.host_folder);
        if folder.is_absolute() {
            folder.to_path_buf()
        } else {
            self.root_dir.join(folder)
        }
    }

    /// Serves an absolute host folder (the legacy single folder).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_host_file_dir(&mut self, dir: PathBuf) {
        self.set_host_folder(dir.to_string_lossy().into_owned());
    }

    fn host_store(&self) -> Option<Arc<dyn HostFileStore>> {
        #[cfg(not(target_arch = "wasm32"))]
        if Path::new(&self.host_folder).is_absolute() {
            return Some(Arc::new(DirStore::new(&self.host_folder)));
        }
        DriveStore::new(self.files.clone(), &self.host_folder)
            .ok()
            .map(|store| Arc::new(store) as Arc<dyn HostFileStore>)
    }

    /// The device BASIC's `LOAD`/`SAVE` use now, read from the class 5
    /// selectors. Machines other than the TVC only have the tape.
    pub fn active_device(&self) -> ActiveDevice {
        match self.tvc() {
            Some(tvc) => {
                let (input, output) = tvc.device_selectors();
                ActiveDevice::from_selectors(input, output, &self.machine_type)
            }
            None => ActiveDevice::Single(Device::Tape),
        }
    }

    /// The devices of the current machine: Tape, then each fitted card.
    pub fn devices(&self) -> Vec<Device> {
        if self.system() == System::Tvc {
            crate::devices::devices(&self.machine_type)
        } else {
            vec![Device::Tape]
        }
    }

    /// Makes `device` the input and output device of BASIC's file statements.
    /// Refused while the selectors are not set up (during boot) or when the
    /// machine does not have the device.
    pub fn set_active_device(&mut self, device: Device) -> Result<(), String> {
        if self.active_device() == ActiveDevice::Unknown {
            return Err("the BASIC device table is not set up yet".to_string());
        }
        if !self.devices().contains(&device) {
            return Err(format!("{device:?} is not fitted"));
        }
        let tvc = self.tvc_mut().ok_or("only the TVC has a device choice")?;
        tvc.set_device_selector(device.selector());
        Ok(())
    }

    /// Replaces the program labels with one build's, sorted by address.
    pub fn set_program_labels(&mut self, mut labels: Vec<(u16, String)>) {
        labels.sort();
        self.program_labels = labels;
    }

    /// The program label at `addr`, the first by name when there are several.
    pub fn program_label(&self, addr: u16) -> Option<&str> {
        let index = self.program_labels.partition_point(|(at, _)| *at < addr);
        self.program_labels
            .get(index)
            .filter(|(at, _)| *at == addr)
            .map(|(_, name)| name.as_str())
    }

    /// The device set at the BASIC prompt after each reset, or `None`
    /// when the card init decides.
    pub fn default_device(&self) -> Option<Device> {
        self.default_device
    }

    /// Sets the boot default; it applies from the next reset.
    pub fn set_default_device(&mut self, device: Option<Device>) {
        self.default_device = device;
    }

    fn configure_host_file_cards(&mut self) {
        let store = self.host_store();
        if let Some(tvc) = self.machine.tvc_mut() {
            for card in tvc.host_file_cards_mut() {
                card.set_store(store.clone());
            }
        }
    }

    pub fn system(&self) -> System {
        self.machine.system()
    }

    pub fn system_label(&self) -> &'static str {
        self.system().label()
    }

    pub fn tvc(&self) -> Option<&Tvc> {
        self.machine.tvc()
    }

    /// The TVC screen as video bytes, for the image editor's grab.
    pub fn screen_capture(&self) -> Option<crate::tvc_vid::ScreenCapture> {
        self.tvc()
            .map(|tvc| tvc.bus.vid.screen_capture(tvc.bus.mmu.get_vid_mem()))
    }

    pub fn tvc_mut(&mut self) -> Option<&mut Tvc> {
        self.machine.tvc_mut()
    }

    pub fn z80_state(&self) -> &Z80State {
        self.machine.z80_state()
    }

    pub fn clock(&self) -> u64 {
        self.machine.clock()
    }

    pub fn framebuffer(&self) -> FramebufferRef<'_> {
        self.machine.framebuffer()
    }

    pub fn frame_complete(&self) -> bool {
        self.machine.frame_complete()
    }

    pub fn clear_frame_complete(&mut self) {
        self.machine.clear_frame_complete();
    }

    pub fn vid_model(&self) -> VidModel {
        self.machine.vid_model()
    }

    pub fn set_vid_model(&mut self, model: VidModel) {
        self.machine.set_vid_model(model);
    }

    /// Whether the host should run frames as fast as it can while a tape is
    /// loading. The setting is kept across machines and tapes.
    pub fn warp_loading(&self) -> bool {
        self.warp_loading
    }

    pub fn set_warp_loading(&mut self, enabled: bool) {
        self.warp_loading = enabled;
    }

    pub fn tape_loading(&self) -> bool {
        self.machine.tape_loading()
    }

    /// Playing progress of the inserted tape, if any.
    pub fn tape_progress_percent(&self) -> Option<u8> {
        self.tape_player().map(TapePlayer::progress_percent)
    }

    pub fn warp_active(&self) -> bool {
        self.running && (self.warp_loading && self.tape_loading() || self.boot_warping())
    }

    /// Whether a fast boot is being warped to the BASIC prompt right now.
    /// Fast boot warps every power-on and reset on a known BASIC ROM.
    pub fn boot_warping(&self) -> bool {
        self.boot_warp_frames.is_some()
    }

    /// Starts warping the boot that a power-on or reset just began. Not with
    /// a crt in the cartridge socket: a `MOPS` cartridge takes over from the
    /// boot (a game never reaches the BASIC prompt), and telling when is not
    /// simple. Expansion cards, VT-DOS included, are fine.
    fn start_boot_warp(&mut self) {
        if self.machine_type.cart.is_some() {
            self.boot_warp_frames = None;
            self.default_device_pending = false;
            return;
        }
        let boots_fast = self
            .tvc()
            .is_some_and(|tvc| tvc.fast_boot() && tvc.knows_keyboard_wait());
        self.boot_warp_frames = boots_fast.then_some(0);
        if let Some(tvc) = self.tvc_mut() {
            tvc.watch_keyboard_wait(boots_fast);
        }
        self.start_default_device();
    }

    /// Arms the boot default for the reset that just began. Card init
    /// rewrites the device selectors on every reset, so the default is set
    /// once the boot reaches the BASIC prompt.
    fn start_default_device(&mut self) {
        let waits = self.default_device.is_some()
            && self.machine_type.cart.is_none()
            && self.tvc().is_some_and(Tvc::knows_keyboard_wait);
        self.default_device_pending = waits;
        if waits && let Some(tvc) = self.tvc_mut() {
            tvc.watch_keyboard_wait(true);
        }
    }

    /// Sets the boot default once the boot has reached the prompt.
    fn advance_default_device(&mut self) {
        if !self.default_device_pending || !self.tvc().is_some_and(Tvc::keyboard_wait_seen) {
            return;
        }
        self.default_device_pending = false;
        if let Some(device) = self.default_device {
            // A device that is not fitted any more is left alone.
            let _ = self.set_active_device(device);
        }
    }

    /// Ends the boot warp once the ROM waits for a key, or gives up after
    /// `BOOT_WARP_MAX_FRAMES` (a boot that never reaches the prompt).
    fn advance_boot_warp(&mut self) {
        let Some(frames) = self.boot_warp_frames else {
            return;
        };
        let booted = self.tvc().is_some_and(Tvc::keyboard_wait_seen);
        self.boot_warp_frames =
            (!booted && frames + 1 < BOOT_WARP_MAX_FRAMES).then_some(frames + 1);
    }

    pub fn fast_boot(&self) -> bool {
        self.tvc().map_or(self.tvc_fast_boot, Tvc::fast_boot)
    }

    /// Makes TVC snapshots load in the current video model rather than the
    /// one saved in them.
    pub fn set_keep_vid_model_on_snapshot(&mut self, keep: bool) {
        self.keep_vid_model_on_snapshot = keep;
    }

    pub fn set_fast_boot(&mut self, enabled: bool) {
        self.tvc_fast_boot = enabled;
        if let Some(tvc) = self.tvc_mut() {
            tvc.set_fast_boot(enabled);
        }
    }

    pub fn key_down(&mut self, code: u32) -> bool {
        self.machine.key_down(code)
    }

    pub fn key_up(&mut self, code: u32) {
        self.timed_keys.remove(&code);
        self.machine.key_up(code);
    }

    pub fn key_press_frames(&mut self, code: u32, duration: u32) -> Result<(), String> {
        if duration == 0 {
            return Err("key press duration must be at least one frame".to_string());
        }
        if !self.machine.key_down(code) {
            let character = default_character_for_key_code(code)
                .ok_or_else(|| format!("key code {code} has no known mapping"))?;
            self.machine.key_press(character);
        }
        self.timed_keys.insert(code, duration);
        Ok(())
    }

    pub fn key_press(&mut self, ch: char) {
        self.machine.key_press(ch);
    }

    pub fn type_text(&mut self, text: &str) {
        self.queue_typed_text(text);
    }

    /// Queues text after anything still being typed, for keyboards that
    /// deliver characters without a usable key code (phone soft keyboards).
    pub fn append_typed_text(&mut self, text: &str) {
        self.typer.push_str(text);
    }

    /// Sets a TVC joystick port's pressed bits (`key::JOY_*`; port 0 is
    /// keyboard row 8, port 1 row 9).
    pub fn set_joystick(&mut self, port: usize, mask: u8) {
        self.machine.set_joystick(port, mask);
    }

    pub fn focus_change(&mut self, has_focus: bool) {
        if !has_focus {
            self.release_timed_keys();
        }
        self.machine.focus_change(has_focus);
    }

    pub fn sound_sample_rate(&self) -> u32 {
        self.machine.sound_sample_rate()
    }

    pub fn take_audio_samples(&mut self) -> Vec<f32> {
        self.machine.take_audio_samples()
    }

    pub fn set_breakpoint(&mut self, addr: u16) {
        self.machine.set_breakpoint(addr);
    }

    pub fn clear_breakpoint(&mut self, addr: u16) {
        self.machine.clear_breakpoint(addr);
    }

    pub fn clear_all_breakpoints(&mut self) {
        self.machine.clear_all_breakpoints();
    }

    pub fn get_breakpoints(&self) -> Vec<u16> {
        self.machine.get_breakpoints()
    }

    pub fn instruction_trace(&self) -> &InstructionTrace {
        self.machine.instruction_trace()
    }

    pub fn start_instruction_trace(&mut self, capacity: usize) {
        self.machine.instruction_trace_mut().start(capacity);
    }

    pub fn set_instruction_trace_beam(&mut self, enabled: bool) {
        self.machine
            .instruction_trace_mut()
            .set_record_beam(enabled);
    }

    pub fn stop_instruction_trace(&mut self) {
        self.machine.instruction_trace_mut().stop();
    }

    pub fn clear_instruction_trace(&mut self) {
        self.machine.instruction_trace_mut().clear();
    }

    /// Traced instructions for the debugger: the oldest `limit` entries after
    /// sequence `after` when given, otherwise the newest `limit`. With
    /// `port_writes_only`, entries without a port write are skipped.
    pub fn query_instruction_trace(
        &self,
        limit: usize,
        after: Option<u64>,
        port_writes_only: bool,
    ) -> Vec<InstructionTraceEntry> {
        let entries = self.machine.instruction_trace().entries();
        let wanted = |entry: &&InstructionTraceEntry| {
            !port_writes_only || !entry.effects.port_writes.is_empty()
        };
        match after {
            Some(after) => {
                // Sequences increase along the queue.
                let start = entries.partition_point(|entry| entry.sequence <= after);
                entries
                    .range(start..)
                    .filter(wanted)
                    .take(limit)
                    .cloned()
                    .collect()
            }
            None => {
                let mut found: Vec<_> = entries
                    .iter()
                    .rev()
                    .filter(wanted)
                    .take(limit)
                    .cloned()
                    .collect();
                found.reverse();
                found
            }
        }
    }

    pub fn read_mapped_memory(&mut self, addr: u16, len: usize) -> Vec<u8> {
        self.machine.read_mapped(addr, len)
    }

    pub fn write_mapped_memory(&mut self, addr: u16, bytes: &[u8]) {
        self.machine.write_mapped(addr, bytes);
    }

    pub fn write_raw_bank(&mut self, bank: &str, addr: usize, bytes: &[u8]) -> Option<usize> {
        self.machine.write_raw_bank(bank, addr, bytes)
    }

    pub fn set_z80_register(&mut self, name: &str, value: u16) {
        self.machine.z80_mut().set_reg_val(name, value);
    }

    pub fn write_port(&mut self, port: u8, value: u8) -> Result<(), String> {
        let Some(tvc) = self.tvc_mut() else {
            return Err("port writes are currently implemented for TVC only".to_string());
        };
        tvc.bus.write_port(port, value);
        Ok(())
    }

    pub fn disassemble(&mut self, addr: u16, len: usize) -> Vec<DisassembledInstruction> {
        self.machine.disassemble(addr, len)
    }

    pub fn mapping_summary(&self) -> Option<String> {
        let tvc = self.tvc()?;
        let map = tvc.bus.mmu.map_labels();
        Some(format!(
            "MMU {},{},{},{}  paging {:02X}",
            map[0],
            map[1],
            map[2],
            map[3],
            tvc.bus.mmu.get_map_val()
        ))
    }

    /// Physical ROM tracepoints as (bank, bank-offset) pairs; each fires
    /// whenever execution reaches that ROM byte in any paging view.
    pub fn set_tracepoints(&mut self, tracepoints: &[(RomBank, u16)]) {
        if let Some(tvc) = self.tvc_mut() {
            tvc.set_tracepoints(tracepoints);
        }
    }

    pub fn tracepoints_enabled(&self) -> bool {
        self.tvc().is_some_and(Tvc::tracepoints_enabled)
    }

    pub fn take_trace_events(&mut self) -> Vec<ExecutionTrace> {
        self.tvc_mut()
            .map(Tvc::take_trace_events)
            .unwrap_or_default()
    }

    pub fn log_entries(&self) -> &[crate::log::LogEntry] {
        self.tvc().map(Tvc::log_entries).unwrap_or(&[])
    }

    pub fn clear_log(&mut self) {
        if let Some(tvc) = self.tvc_mut() {
            tvc.clear_log();
        }
    }

    pub fn load_z80_bytes(&mut self, data: &[u8]) -> Result<(), String> {
        self.clear_typed_text();
        self.release_timed_keys();
        let mut zx82 = Zx82::new_with_vid_model(self.vid_model());
        load_zx82_rom(&mut zx82)?;
        zx82.load_z80(data)?;
        self.activate_zx82(zx82);
        Ok(())
    }

    pub fn switch_to_zx82(&mut self) -> Result<(), String> {
        self.clear_typed_text();
        self.release_timed_keys();
        let mut zx82 = Zx82::new_with_vid_model(self.vid_model());
        load_zx82_rom(&mut zx82)?;
        self.activate_zx82(zx82);
        Ok(())
    }

    pub fn switch_to_cpc(&mut self) -> Result<(), String> {
        self.clear_typed_text();
        self.release_timed_keys();
        let mut cpc = Cpc::new_with_vid_model(self.vid_model());
        load_cpc_roms(&mut cpc)?;
        self.activate_machine(Machine::Cpc(cpc));
        Ok(())
    }

    fn activate_zx82(&mut self, zx82: Zx82) {
        self.activate_machine(Machine::Zx82(zx82));
    }

    fn activate_machine(&mut self, machine: Machine) {
        self.tvc_fast_boot = self.fast_boot();
        self.boot_warp_frames = None;
        self.default_device_pending = false;
        self.machine = machine;
        self.roms_loaded = true;
        self.loaded_tape = None;
        self.loaded_disk = Default::default();
        self.loaded_tape_file_name = None;
        self.loaded_disk_file_name = Default::default();
    }

    pub fn load_z80_file(&mut self, path: &Path) -> Result<(), String> {
        let data = std::fs::read(path)
            .map_err(|error| format!("failed to read {}: {error}", path.display()))?;
        self.load_z80_bytes(&data)
            .map_err(|error| format!("failed to load {}: {error}", path.display()))
    }

    pub fn tick(&mut self) -> bool {
        if !self.running {
            return false;
        }
        self.advance_typed_text();
        let start = self.machine.clock();
        let hit_breakpoint = self.machine.run_frame();
        let elapsed = self.machine.clock().wrapping_sub(start);
        if elapsed > 0 {
            self.last_tick_seconds = elapsed as f64 / self.machine.cpu_clock_hz() as f64;
        }
        if !hit_breakpoint {
            self.advance_timed_keys();
            self.advance_boot_warp();
            self.advance_default_device();
        }
        self.write_tape_recordings();
        hit_breakpoint
    }

    /// Emulated seconds the last `tick` ran: one TV picture on the TVC
    /// (about 20.1 ms), 19.968 ms on the Spectrum and CPC. Hosts subtract
    /// this from elapsed real time so the emulation runs at the machine's
    /// own frame rate instead of exactly 50 Hz.
    pub fn last_tick_seconds(&self) -> f64 {
        self.last_tick_seconds
    }

    pub fn reset(&mut self) {
        self.clear_typed_text();
        self.release_timed_keys();
        // Read before the reset: RAM survives it, and the ROM decides warm or
        // cold from these flags.
        let cold = self.reset_boots_cold();
        self.machine.reset();
        if cold {
            self.start_boot_warp();
        } else {
            self.boot_warp_frames = None;
            // A warm reset runs the card init too.
            self.start_default_device();
        }
    }

    /// Whether a TVC reset now boots cold. The ROM boots warm when `WARM_FLAG`
    /// (U0 `0B21H`) is clear, and its warm path waits about half a second so
    /// that a second RESET finds the flag set and boots cold ("press RESET
    /// twice"). Warping a warm boot would close that window, so only cold
    /// boots warp: `WARM_FLAG` set, or `COLD_FLAG` (U0 `0B22H`) forcing it.
    /// A trashed RAM bridge also boots cold; that boot is just not warped.
    fn reset_boots_cold(&self) -> bool {
        self.read_raw_bank("u0", 0x0B21, 2)
            .is_some_and(|flags| flags[0] != 0 || flags[1] == 0xFF)
    }

    fn clear_typed_text(&mut self) {
        if let Some(code) = self.typer.clear() {
            self.machine.key_up(code);
        }
    }

    fn queue_typed_text(&mut self, text: &str) {
        self.clear_typed_text();
        self.typer.push_str(text);
    }

    fn advance_typed_text(&mut self) {
        // The TVC ROM reads no keys while its tape motor runs (interrupts
        // are off during a block), so typing waits: `LOAD ""` then `RUN`
        // types RUN after the load.
        if self.tvc().is_some_and(|tvc| tvc.bus.tape_motor_on()) {
            return;
        }
        match self.typer.step() {
            TypedKeyStep::Idle => {}
            TypedKeyStep::Release(code) => self.machine.key_up(code),
            TypedKeyStep::Press(ch) => {
                let code = self.machine.press_char(ch);
                self.typer.pressed(code);
            }
        }
    }

    fn advance_timed_keys(&mut self) {
        let mut released = Vec::new();
        for (&code, remaining) in &mut self.timed_keys {
            if *remaining <= 1 {
                released.push(code);
            } else {
                *remaining -= 1;
            }
        }
        for code in released {
            self.timed_keys.remove(&code);
            self.machine.key_up(code);
        }
    }

    fn release_timed_keys(&mut self) {
        for code in self.timed_keys.drain().map(|(code, _)| code) {
            self.machine.key_up(code);
        }
    }

    pub fn save_snapshot(&self) -> Vec<u8> {
        let tvc = match &self.machine {
            Machine::Tvc(tvc) => tvc,
            Machine::Zx82(zx82) => return zx82.save_snapshot(),
            Machine::Cpc(cpc) => return cpc.save_snapshot(),
        };
        let core_snapshot = tvc.save_snapshot();
        let Ok(core_chunks) = snapshot::read_file(&core_snapshot) else {
            return core_snapshot;
        };
        let mut chunks: Vec<_> = core_chunks
            .into_iter()
            .map(|chunk| (chunk.id, chunk.data.to_vec()))
            .collect();
        chunks.push((*b"EMUT", self.machine_type.write_snapshot_chunk()));
        let mut writer = Writer::new();
        writer.string(
            self.progs
                .get(self.selected_prog)
                .map(|entry| entry.file_name.as_str())
                .unwrap_or(""),
        );
        let units = self
            .loaded_disk_file_name
            .iter()
            .rposition(Option::is_some)
            .map_or(2, |last| (last + 1).max(2));
        for name in &self.loaded_disk_file_name[..units] {
            writer.string(name.as_deref().unwrap_or(""));
        }
        chunks.push((*b"EMUI", writer.into_inner()));
        snapshot::write_file(&chunks)
    }

    pub fn capture_debug_snapshot(&self) -> Result<Vec<u8>, String> {
        if self.system() != System::Tvc {
            return Err("frame history is currently available only for TVC".to_string());
        }
        Ok(self.save_snapshot())
    }

    pub fn restore_debug_snapshot(&mut self, data: &[u8]) -> Result<(), String> {
        self.running = false;
        self.clear_typed_text();
        self.release_timed_keys();
        self.machine.focus_change(false);
        if self.tape_recording() {
            self.set_tape_record(false);
        }
        // The media do not go back in time. A snapshot takes the tape out and
        // marks the disks as saved, so put the tape back and mark them again.
        let dirty: Vec<usize> = (0..MAX_DISK_UNITS)
            .filter(|&unit| self.disk_dirty(unit))
            .collect();
        let position = self.tape_player().map(TapePlayer::position);
        let tape = self
            .tape_image()
            .and_then(|image| Tape::parse(image).ok())
            .zip(position);
        let tvc = self
            .machine
            .tvc_mut()
            .ok_or_else(|| "frame history is currently available only for TVC".to_string())?;
        let result = tvc.load_snapshot(data).map_err(|err| err.to_string());
        tvc.refresh_framebuffer_from_state();
        if let Some((tape, position)) = tape {
            self.machine.insert_tape(tape);
            if let Some(player) = self.tape_player_mut() {
                player.seek_segment(position);
            }
        }
        for unit in dirty {
            self.set_disk_dirty(unit, true);
        }
        result?;
        Ok(())
    }

    pub fn load_snapshot(&mut self, data: &[u8]) -> crate::snapshot::Result<()> {
        self.clear_typed_text();
        self.release_timed_keys();
        if let Some(tag) = snapshot::system_tag(&snapshot::read_file(data)?) {
            return self.load_machine_snapshot(tag, data);
        }
        let fast_boot = self.fast_boot();
        let kept_vid_model = self.keep_vid_model_on_snapshot.then(|| self.vid_model());
        let snapshot_state = Self::read_emu_snapshot_state(data)?;
        #[cfg(target_arch = "wasm32")]
        let snapshot_disks: [Option<WasmRecentFile>; MAX_DISK_UNITS] =
            std::array::from_fn(|unit| {
                snapshot_state.loaded_disk_file_names[unit]
                    .as_ref()
                    .and_then(|name| {
                        self.loaded_disk_wasm
                            .iter()
                            .flatten()
                            .chain(self.recent_disks_wasm.iter())
                            .find(|media| recent_media_key(&media.name) == recent_media_key(name))
                            .cloned()
                    })
            });
        let machine_type = snapshot_state.machine_type.unwrap_or_else(|| {
            self.machine.tvc().map_or(self.machine_type, |tvc| {
                MachineType::for_snapshot(
                    tvc.is_plus(),
                    tvc.has_hbf(),
                    self.machine_type.rom_version,
                )
            })
        });
        self.machine_type = machine_type;
        self.machine = Machine::Tvc(Tvc::new(machine_type.is_plus));
        self.roms_loaded = false;
        self.load_roms();
        let tvc = self.machine.tvc_mut().expect("new TVC machine");
        tvc.set_fast_boot(fast_boot);
        self.tvc_fast_boot = fast_boot;
        tvc.load_snapshot(data)?;
        if let Some(vid_model) = kept_vid_model {
            tvc.set_vid_model(vid_model);
        }
        self.boot_warp_frames = None;
        self.default_device_pending = false;
        self.loaded_tape = None;
        self.loaded_disk = Default::default();
        self.loaded_tape_file_name = None;
        self.loaded_disk_file_name = Default::default();
        #[cfg(target_arch = "wasm32")]
        {
            self.loaded_disk_wasm = Default::default();
        }
        if let Some(file_name) = snapshot_state
            .selected_prog_file_name
            .as_deref()
            .filter(|name| !name.is_empty())
        {
            self.select_prog_by_file_name(&file_name);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut any_disk_restored = false;
            for drive in 0..MAX_DISK_UNITS {
                if let Some(file_name) = snapshot_state.loaded_disk_file_names[drive].clone() {
                    self.insert_disk_by_file_name_drive(drive, &file_name);
                    any_disk_restored = true;
                }
            }
            if !any_disk_restored {
                self.restore_accessible_selected_media();
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let mut any_disk_restored = false;
            for drive in 0..MAX_DISK_UNITS {
                if let Some(media) = snapshot_disks[drive].clone() {
                    let _ = self.insert_disk_bytes_drive(drive, &media.name, &media.bytes);
                    any_disk_restored = true;
                }
            }
            if !any_disk_restored {
                self.restore_accessible_selected_media();
            }
        }
        Ok(())
    }

    /// Loads a Zx82 or CPC snapshot into a fresh machine. Kept out of
    /// `load_snapshot` so debug builds do not reserve stack for every
    /// machine type in one frame.
    #[inline(never)]
    fn load_machine_snapshot(&mut self, tag: u8, data: &[u8]) -> crate::snapshot::Result<()> {
        let invalid = snapshot::SnapshotError::InvalidData;
        let machine = match tag {
            snapshot::SYSTEM_ZX82 => {
                let mut zx82 = Zx82::new_with_vid_model(self.vid_model());
                load_zx82_rom(&mut zx82).map_err(invalid)?;
                zx82.load_snapshot(data)?;
                Machine::Zx82(zx82)
            }
            snapshot::SYSTEM_CPC => {
                let mut cpc = Cpc::new_with_vid_model(self.vid_model());
                load_cpc_roms(&mut cpc).map_err(invalid)?;
                cpc.load_snapshot(data)?;
                Machine::Cpc(cpc)
            }
            _ => return Err(invalid(format!("unknown snapshot machine {tag}"))),
        };
        self.activate_machine(machine);
        Ok(())
    }

    fn read_emu_snapshot_state(data: &[u8]) -> crate::snapshot::Result<EmuSnapshotState> {
        let chunks = snapshot::read_file(data)?;
        let mut state = EmuSnapshotState::default();
        for chunk in chunks {
            match &chunk.id {
                b"EMUT" => state.machine_type = Some(MachineType::from_snapshot_chunk(chunk.data)?),
                b"EMUI" => {
                    let mut reader = Reader::new(chunk.data);
                    state.selected_prog_file_name = Some(reader.string()?);
                    let disk_file_name_0 = reader.string()?;
                    if !disk_file_name_0.is_empty() {
                        state.loaded_disk_file_names[0] = Some(disk_file_name_0);
                    }
                    // Later disk units are absent in older snapshots.
                    for unit in 1..MAX_DISK_UNITS {
                        let Ok(name) = reader.string() else {
                            break;
                        };
                        if !name.is_empty() {
                            state.loaded_disk_file_names[unit] = Some(name);
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(state)
    }

    pub fn save_snapshot_file(&self, path: &std::path::Path) -> std::io::Result<()> {
        let snapshot = self.save_snapshot();
        if is_zip_path(path) {
            std::fs::write(path, zip_snapshot(&snapshot)?)
        } else {
            std::fs::write(path, snapshot)
        }
    }

    pub fn load_snapshot_file(
        &mut self,
        path: &std::path::Path,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("z80"))
        {
            return self.load_z80_file(path).map_err(Into::into);
        }
        let mut data = std::fs::read(path)?;
        if is_zip_data(&data) {
            data = unzip_snapshot(&data)?;
        }
        self.load_snapshot(&data)?;
        Ok(())
    }

    pub fn toggle_running(&mut self) {
        self.running = !self.running;
    }

    pub fn debug_step(&mut self, count: u32) {
        self.running = false;
        for _ in 0..count {
            self.machine.debug_step_instruction();
        }
    }

    pub fn debug_run_to_interrupt(&mut self) -> DebugRunToIrqResult {
        self.running = false;
        self.machine.debug_run_to_interrupt()
    }

    /// Powers on `machine_type`. The inserted disks and tape are carried over
    /// as they are in memory, unsaved changes included; the tape is rewound.
    /// Disks stay with their card's slot, see [`Emu::disks_without_drive`] for
    /// those that are ejected.
    pub fn reload(&mut self, machine_type: MachineType) -> Result<(), String> {
        let fast_boot = self.fast_boot();
        let disks = self.take_disks(&machine_type);
        let tape = self.take_tvc_tape();

        self.machine_type = machine_type;
        self.machine = Machine::Tvc(Tvc::new(machine_type.is_plus));
        self.machine
            .tvc_mut()
            .expect("new TVC machine")
            .set_fast_boot(fast_boot);
        self.tvc_fast_boot = fast_boot;
        self.roms_loaded = false;
        self.load_roms();

        let mut errors = Vec::new();
        for (unit, disk) in disks {
            let name = disk.name.clone();
            if !self.put_disk(unit, disk) {
                errors.push(format!("disk restore failed: {name}"));
            }
        }
        if let Some(tape) = tape {
            self.machine.insert_tape(tape);
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }

    /// Takes every disk out of its drive, with the unit it goes to in
    /// `machine`; disks with no drive there are dropped.
    fn take_disks(&mut self, machine: &MachineType) -> Vec<(usize, CarriedDisk)> {
        let units = self.disk_units_in(machine);
        let mut disks = Vec::new();
        for (unit, target) in units.into_iter().enumerate() {
            if let Some(target) = target
                && let Some(name) = self.loaded_disk[unit].clone()
            {
                disks.push((
                    target,
                    CarriedDisk {
                        name,
                        file_name: self.loaded_disk_file_name[unit].clone(),
                        bytes: self.save_disk_bytes(unit),
                        dirty: self.disk_dirty(unit),
                        #[cfg(target_arch = "wasm32")]
                        media: self.loaded_disk_wasm[unit].clone(),
                    },
                ));
            }
            self.eject_disk(unit);
        }
        disks
    }

    fn put_disk(&mut self, unit: usize, disk: CarriedDisk) -> bool {
        let Some(bytes) = disk.bytes else {
            // Chosen while the machine had no drive for it: open it now.
            #[cfg(target_arch = "wasm32")]
            return disk.media.is_some_and(|media| {
                self.insert_disk_bytes_drive(unit, &media.name, &media.bytes)
                    .is_ok()
            });
            #[cfg(not(target_arch = "wasm32"))]
            return disk
                .file_name
                .is_some_and(|name| self.insert_disk_by_file_name_drive(unit, &name));
        };
        if self.load_disk_unit(unit, &disk.name, &bytes).is_err() {
            return false;
        }
        self.set_disk_dirty(unit, disk.dirty);
        self.loaded_disk[unit] = Some(disk.name);
        self.loaded_disk_file_name[unit] = disk.file_name;
        #[cfg(target_arch = "wasm32")]
        {
            self.loaded_disk_wasm[unit] = disk.media;
        }
        true
    }

    /// The TVC's tape, to put into another TVC. The names, image and file
    /// list stay; with no TVC tape in, they are cleared.
    fn take_tvc_tape(&mut self) -> Option<Tape> {
        if self.tape_recording() {
            self.set_tape_record(false);
        }
        let tape = self
            .tvc()
            .and_then(|_| self.tape_image())
            .and_then(|image| Tape::parse(image).ok());
        if tape.is_none() {
            self.eject_machine_tape();
        }
        tape
    }

    /// The disk unit each inserted disk has in `machine`. Disks stay with
    /// their slot; those of a removed VT-DOS card go to a card that `machine`
    /// adds, so that moving the card keeps its disks.
    fn disk_units_in(&self, machine: &MachineType) -> [Option<usize>; MAX_DISK_UNITS] {
        let old_cards = self.machine_type.slots_with(ExpansionCard::VtDos12);
        let new_cards = machine.slots_with(ExpansionCard::VtDos12);
        let mut added = (0..new_cards.len()).filter(|&card| !old_cards.contains(&new_cards[card]));
        let mut units = [None; MAX_DISK_UNITS];
        for (card, pair) in units.chunks_mut(2).enumerate() {
            let used = |drive: usize| self.loaded_disk[card * 2 + drive].is_some();
            if !used(0) && !used(1) {
                continue;
            }
            let target = old_cards
                .get(card)
                .and_then(|slot| new_cards.iter().position(|new| new == slot))
                .or_else(|| added.next());
            for (drive, unit) in pair.iter_mut().enumerate() {
                *unit = target
                    .filter(|_| used(drive))
                    .map(|target| target * 2 + drive);
            }
        }
        units
    }

    /// The units whose disk has no drive in `machine`: [`Emu::reload`] ejects
    /// them.
    pub fn disks_without_drive(&self, machine: &MachineType) -> Vec<usize> {
        let units = self.disk_units_in(machine);
        (0..MAX_DISK_UNITS)
            .filter(|&unit| self.loaded_disk[unit].is_some() && units[unit].is_none())
            .collect()
    }

    /// Those of `units` whose disk has changes that are in no file. On native,
    /// disks that came from a `.dsk` file are written back first.
    pub fn unsaved_disks(&mut self, units: &[usize]) -> Vec<usize> {
        #[cfg(not(target_arch = "wasm32"))]
        let _ = self.flush_dirty_disk_files();
        units
            .iter()
            .copied()
            .filter(|&unit| self.disk_dirty(unit))
            .collect()
    }

    /// Refuses a change to `machine` that would lose unsaved disk changes.
    fn check_unsaved_disks(&mut self, machine: &MachineType) -> Result<(), String> {
        let lost = self.disks_without_drive(machine);
        let names: Vec<&str> = self
            .unsaved_disks(&lost)
            .into_iter()
            .filter_map(|unit| self.loaded_disk[unit].as_deref())
            .collect();
        if names.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "Unsaved disk {}: {} has no drive for it. Save or eject it first.",
                names.join(", "),
                machine.id()
            ))
        }
    }

    pub fn select_prog_by_file_name(&mut self, file_name: &str) -> bool {
        if let Some(index) = self
            .progs
            .iter()
            .position(|entry| entry.file_name == file_name)
        {
            self.selected_prog = index;
            true
        } else {
            false
        }
    }

    fn restore_accessible_selected_media(&mut self) {
        if self.progs.is_empty() || self.selected_prog >= self.progs.len() {
            return;
        }
        if self.progs[self.selected_prog].is_disk {
            self.insert_selected_disk();
        }
    }

    /// Loads the machine's ROMs into a freshly created TVC: a power-on.
    pub fn load_roms(&mut self) {
        self.place_roms();
        self.start_boot_warp();
    }

    fn place_roms(&mut self) {
        let jobs = self.machine_type.rom_uses();
        let machine_type = self.machine_type;
        machine_type.attach_builtin_cards(self.tvc_mut().expect("TVC card setup"));
        self.configure_host_file_cards();
        #[cfg(target_arch = "wasm32")]
        {
            let tvc = self.tvc_mut().expect("TVC ROM loading");
            for (name, use_) in jobs {
                if let Some(data) = builtin_rom(&name) {
                    place_machine_rom(tvc, &name, data, use_);
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.roms_loaded = true;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let roms_dir = data_dir("roms");
            if !roms_dir.exists() && roms_dir == Path::new("roms") {
                std::fs::create_dir_all(&roms_dir).ok();
            }
            let mut any_loaded = false;
            {
                let tvc = self.tvc_mut().expect("TVC ROM loading");
                for (name, use_) in jobs {
                    if let Ok(data) = std::fs::read(roms_dir.join(&name)) {
                        place_machine_rom(tvc, &name, &data, use_);
                        any_loaded = true;
                    }
                }
            }
            if any_loaded {
                self.roms_loaded = true;
            }
        }
    }

    pub fn scan_progs(&mut self) {
        #[cfg(target_arch = "wasm32")]
        {
            let files: Vec<(String, &[u8])> = self
                .bundled_media
                .iter()
                .map(|media| (media.name.clone(), media.bytes.as_slice()))
                .collect();
            self.progs = prog_entries(files);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.progs.clear();
            let dir = data_dir("progs");
            let Ok(rd) = std::fs::read_dir(&dir) else {
                return;
            };
            let files: Vec<(String, Vec<u8>)> = rd
                .filter_map(|e| e.ok())
                .filter_map(|e| {
                    let file_name = e.file_name().to_string_lossy().to_string();
                    let ext = media_extension(&file_name)?;
                    // Only ZIP classification needs the contents.
                    let bytes = if ext == "zip" {
                        std::fs::read(e.path()).unwrap_or_default()
                    } else {
                        Vec::new()
                    };
                    Some((file_name, bytes))
                })
                .collect();
            self.progs = prog_entries(
                files
                    .iter()
                    .map(|(name, bytes)| (name.clone(), bytes.as_slice())),
            );
        }
        if self.selected_prog >= self.progs.len() {
            self.selected_prog = 0;
        }
    }

    /// Replaces the media shipped with the web bundle and rebuilds `progs`.
    #[cfg(target_arch = "wasm32")]
    pub fn set_bundled_media(&mut self, files: Vec<WasmRecentFile>) {
        self.bundled_media = files;
        self.scan_progs();
    }

    /// The bundled file of a `progs` entry (web builds have no `progs/` dir).
    #[cfg(target_arch = "wasm32")]
    pub fn built_in_file(&self, index: usize) -> Option<&WasmRecentFile> {
        let entry = self.progs.get(index)?;
        self.bundled_media
            .iter()
            .find(|media| media.name == entry.file_name)
    }

    /// The path of a `progs` entry.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn built_in_path(&self, index: usize) -> Option<std::path::PathBuf> {
        Some(data_dir("progs").join(&self.progs.get(index)?.file_name))
    }

    /// Whether the inserted tape has a TVC file to inject.
    pub fn can_inject_tape(&self) -> bool {
        self.system() == System::Tvc && !self.tape_files().is_empty()
    }

    /// The inserted tape's file at the tape's position as a CAS image.
    fn cas_at_tape_position(&self) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let position = self.tape_player().map_or(0, TapePlayer::position);
        let found = file_at(self.tape_files(), position).ok_or("no TVC file on the tape")?;
        Ok(found.file.to_cas())
    }

    /// Writes the inserted tape's file at the tape's position into memory.
    /// The tape and the active device stay as they are.
    pub fn inject_tape(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let cas = self.cas_at_tape_position()?;
        self.load_cas(&cas)
    }

    /// Cold-boots this machine to the BASIC prompt at once, whatever the fast
    /// boot setting, then injects the inserted tape. The media stay, and the
    /// machine runs afterwards.
    pub fn reboot_and_inject_tape(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        // Read first: the boot may move the tape.
        let cas = self.cas_at_tape_position()?;
        let booted = self.cold_boot_to_prompt(self.machine_type);
        self.running = true;
        booted?;
        self.load_cas(&cas)
    }

    fn load_cas(&mut self, cas: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
        let tvc = self
            .tvc_mut()
            .ok_or("tape injection is available only on TVC")?;
        if tvc.load_cas(cas) {
            Ok(())
        } else {
            Err("Failed to inject CAS data into memory".into())
        }
    }

    pub fn insert_selected_disk(&mut self) {
        if self.progs.is_empty() || self.selected_prog >= self.progs.len() {
            return;
        }
        let entry = &self.progs[self.selected_prog];
        if !entry.is_disk {
            return;
        }
        #[cfg(target_arch = "wasm32")]
        let result = match self.built_in_file(self.selected_prog).cloned() {
            Some(media) => self.insert_disk_bytes_drive(0, &media.name, &media.bytes),
            None => return,
        };
        #[cfg(not(target_arch = "wasm32"))]
        let result = {
            let path = data_dir("progs").join(&entry.file_name);
            self.insert_disk_file_path_drive(0, &path)
        };
        if let Err(err) = result {
            eprintln!("failed to insert selected disk: {err}");
        }
    }

    /// Inserts the tape saved in the settings: a path, or a name in `progs/`.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn insert_tape_by_file_name(&mut self, file_name: &str) -> bool {
        let path = Path::new(file_name);
        if path.is_file() {
            self.play_tape_file_path(path).is_ok()
        } else {
            self.play_tape_file_path(&data_dir("progs").join(file_name))
                .is_ok()
        }
    }

    pub fn insert_disk_by_file_name(&mut self, file_name: &str) -> bool {
        self.insert_disk_by_file_name_drive(0, file_name)
    }

    pub fn insert_disk_by_file_name_drive(&mut self, drive: usize, file_name: &str) -> bool {
        let path = Path::new(file_name);
        if path.exists() && path.is_file() {
            if self.insert_disk_file_path_drive(drive, path).is_ok() {
                return true;
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(recent_path) = self
            .recent_disks
            .iter()
            .find(|recent| {
                recent_media_key(recent) == recent_media_key(file_name)
                    && Path::new(recent).is_file()
            })
            .cloned()
        {
            if self
                .insert_disk_file_path_drive(drive, Path::new(&recent_path))
                .is_ok()
            {
                return true;
            }
        }
        if drive == 0 {
            if self.select_prog_by_file_name(file_name) {
                self.insert_selected_disk();
                self.loaded_disk_file_name[0].as_deref() == Some(file_name)
            } else {
                false
            }
        } else {
            false
        }
    }

    pub fn play_tape(&mut self) {
        if self.progs.is_empty() || self.selected_prog >= self.progs.len() {
            return;
        }
        let entry = &self.progs[self.selected_prog];
        if !entry.is_cas {
            return;
        }
        #[cfg(target_arch = "wasm32")]
        let result = match self.built_in_file(self.selected_prog).cloned() {
            Some(media) => self.play_tape_bytes(&media.name, &media.bytes),
            None => return,
        };
        #[cfg(not(target_arch = "wasm32"))]
        let result = {
            let path = data_dir("progs").join(&entry.file_name);
            self.play_tape_file_path(&path)
        };
        if let Err(err) = result {
            eprintln!("failed to play selected tape: {err}");
        }
    }

    pub fn play_tape_file_path(&mut self, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
        if self.system() != System::Tvc {
            let bytes = std::fs::read(path)?;
            let name = path
                .file_name()
                .map_or_else(|| path.to_string_lossy(), |name| name.to_string_lossy());
            self.insert_machine_tape(&name, &bytes)?;
            self.add_recent_tape(path.to_string_lossy().to_string());
            return Ok(());
        }
        let bytes = std::fs::read(path)?;
        let name = path.file_name().ok_or("Invalid path")?.to_string_lossy();
        self.insert_machine_tape(&name, &bytes)?;
        let path_str = path.to_string_lossy().to_string();
        self.loaded_tape_file_name = Some(path_str.clone());
        self.add_recent_tape(path_str);
        Ok(())
    }

    /// Injects a tape file and leaves it as the inserted tape.
    pub fn inject_tape_file_path(&mut self, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
        let file_name = path.file_name().ok_or("Invalid path")?.to_string_lossy();
        self.inject_and_insert(&file_name, &std::fs::read(path)?)?;
        let path_str = path.to_string_lossy().to_string();
        if self.tape_player().is_some() {
            self.loaded_tape_file_name = Some(path_str.clone());
        }
        self.add_recent_tape(path_str);
        Ok(())
    }

    /// Writes a tape image's program into memory and makes it the inserted
    /// tape. A tape that is already in stays where it is wound to, and the
    /// file there is the one injected. An image that memory accepts but no
    /// tape can be made from leaves the deck empty.
    fn inject_and_insert(
        &mut self,
        name: &str,
        bytes: &[u8],
    ) -> Result<(), Box<dyn std::error::Error>> {
        let inserted = self.tape_image().is_some_and(|image| {
            tvc_tape_image(name, bytes).is_ok_and(|new| new.as_slice() == image)
        });
        let position = match self.tape_player() {
            Some(player) if inserted => player.position(),
            _ => 0,
        };
        let cas = cas_to_inject(name, bytes, position)?;
        self.load_cas(&cas)?;
        if !inserted && self.insert_machine_tape(name, bytes).is_err() {
            self.eject_machine_tape();
        }
        Ok(())
    }

    pub fn insert_disk_file_path(&mut self, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
        self.insert_disk_file_path_drive(0, path)
    }

    pub fn insert_disk_file_path_drive(
        &mut self,
        drive: usize,
        path: &Path,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let (display_name, buf) = read_dsk_data(path)?;
        self.load_disk_unit(drive, &display_name, &buf)?;
        self.loaded_disk[drive] = Some(display_name);
        let path_str = path.to_string_lossy().to_string();
        self.loaded_disk_file_name[drive] = Some(path_str.clone());
        self.add_recent_disk(path_str);
        Ok(())
    }

    /// Takes the disk out of its drive; unsaved changes are lost.
    pub fn eject_disk(&mut self, drive: usize) {
        if let Some((slot, slot_drive)) = self.disk_unit_target(drive)
            && let Some(tvc) = self.tvc_mut()
        {
            tvc.eject_disk(slot, slot_drive);
        }
        self.loaded_disk[drive] = None;
        self.loaded_disk_file_name[drive] = None;
        #[cfg(target_arch = "wasm32")]
        {
            self.loaded_disk_wasm[drive] = None;
        }
    }

    /// HBF slot and drive behind disk unit `unit`: two drives per HBF card,
    /// numbered in slot order, so units 0 and 1 are the first card's A: and B:.
    pub fn disk_unit_target(&self, unit: usize) -> Option<(usize, usize)> {
        let slot = *self
            .machine_type
            .slots_with(ExpansionCard::VtDos12)
            .get(unit / 2)?;
        Some((slot, unit % 2))
    }

    /// Number of disk units provided by the configured HBF cards.
    pub fn disk_unit_count(&self) -> usize {
        (self.machine_type.slots_with(ExpansionCard::VtDos12).len() * 2).min(MAX_DISK_UNITS)
    }

    /// Menu label for a disk unit: `A:`/`B:`, prefixed by the slot when
    /// more than one HBF card is configured.
    pub fn disk_unit_label(&self, unit: usize) -> String {
        let drive = if unit % 2 == 0 { "A:" } else { "B:" };
        match self.disk_unit_target(unit) {
            Some((slot, _)) if self.disk_unit_count() > 2 => format!("ex{slot} {drive}"),
            _ => drive.to_string(),
        }
    }

    fn load_disk_unit(
        &mut self,
        unit: usize,
        name: &str,
        data: &[u8],
    ) -> Result<(), Box<dyn std::error::Error>> {
        if unit >= MAX_DISK_UNITS {
            return Err(format!("disk unit {unit} is out of range").into());
        }
        let target = self.disk_unit_target(unit);
        let tvc = self
            .tvc_mut()
            .ok_or("disk loading is available only on TVC")?;
        if let Some((slot, drive)) = target {
            tvc.load_disk(slot, drive, name, data);
        }
        Ok(())
    }

    pub fn save_disk_bytes(&self, drive: usize) -> Option<Vec<u8>> {
        let (slot, drive) = self.disk_unit_target(drive)?;
        let ext = self.tvc()?.bus.extensions.hbf_at(slot)?;
        ext.disk_bytes(drive).map(|b| b.to_vec())
    }

    pub fn disk_dirty(&self, drive: usize) -> bool {
        self.disk_unit_target(drive)
            .zip(self.tvc())
            .is_some_and(|((slot, drive), tvc)| tvc.disk_dirty(slot, drive))
    }

    pub fn clear_disk_dirty(&mut self, drive: usize) {
        self.set_disk_dirty(drive, false);
    }

    fn set_disk_dirty(&mut self, drive: usize, dirty: bool) {
        if let Some((slot, drive)) = self.disk_unit_target(drive)
            && let Some(tvc) = self.tvc_mut()
        {
            tvc.set_disk_dirty(slot, drive, dirty);
        }
    }

    pub fn save_disk_file(
        &mut self,
        drive: usize,
        path: &Path,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let bytes = self.save_disk_bytes(drive).ok_or("no disk in drive")?;
        std::fs::write(path, bytes)?;
        self.clear_disk_dirty(drive);
        let path_str = path.to_string_lossy().to_string();
        if drive < self.loaded_disk_file_name.len() {
            self.loaded_disk_file_name[drive] = Some(path_str.clone());
            if let Some(file_name) = path.file_name().and_then(|name| name.to_str()) {
                self.loaded_disk[drive] = Some(file_name.to_string());
            }
        }
        self.add_recent_disk(path_str);
        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn flush_dirty_disk_files(&mut self) -> Vec<String> {
        let mut errors = Vec::new();
        for drive in 0..self.loaded_disk_file_name.len() {
            if !self.disk_dirty(drive) {
                continue;
            }
            let Some(path_str) = self.loaded_disk_file_name[drive].clone() else {
                continue;
            };
            let path = Path::new(&path_str);
            if !path.exists()
                || !path
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("dsk"))
            {
                continue;
            }
            let Some(bytes) = self.save_disk_bytes(drive) else {
                continue;
            };
            match std::fs::write(path, bytes) {
                Ok(()) => self.clear_disk_dirty(drive),
                Err(err) => {
                    errors.push(format!("Disk auto-save failed: {}: {err}", path.display()))
                }
            }
        }
        errors
    }

    /// Inserts a tape with PLAY pressed: on the TVC a `.tvt`, or a `.cas`
    /// or ZIP made into a tape; on the Zx82 and CPC a TZX, CDT, or TAP
    /// image. Callers that load from a file add it to the recent-tape list.
    pub fn insert_machine_tape(&mut self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let tvc = self.system() == System::Tvc;
        let image = if tvc {
            tvc_tape_image(name, bytes).map_err(|error| format!("{name}: {error}"))?
        } else {
            bytes.to_vec()
        };
        let tape = Tape::parse(&image).map_err(|error| format!("{name}: {error}"))?;
        self.tape_files = if tvc {
            decode_files(&tape).0
        } else {
            Vec::new()
        };
        // Changing the cassette releases REC, or what the motor is recording
        // would go onto the new tape.
        if let Some(tvc) = self.tvc_mut() {
            tvc.bus.set_tape_record(false);
            tvc.bus.take_tape_recordings();
        }
        self.machine.insert_tape(tape);
        self.tape_image = Some(image);
        self.tape_changed = false;
        self.loaded_tape = Some(name.to_string());
        Ok(())
    }

    /// The inserted tape as a file: a `.tvt` on the TVC, else the image
    /// that was opened.
    pub fn tape_image(&self) -> Option<&[u8]> {
        self.tape_player().and(self.tape_image.as_deref())
    }

    /// The TVC files on the inserted tape, with where each starts.
    pub fn tape_files(&self) -> &[FoundFile] {
        if self.tape_player().is_some() {
            &self.tape_files
        } else {
            &[]
        }
    }

    /// Winds the tape to `segment` with PLAY down, as rewinding a cassette
    /// to a counter position.
    pub fn wind_tape_to(&mut self, segment: usize) {
        if let Some(player) = self.tape_player_mut() {
            player.seek_segment(segment);
            player.play();
        }
    }

    pub fn eject_machine_tape(&mut self) {
        self.machine.eject_tape();
        self.loaded_tape = None;
        self.loaded_tape_file_name = None;
        self.tape_image = None;
        self.tape_changed = false;
        self.tape_files.clear();
    }

    pub fn tape_player(&self) -> Option<&TapePlayer> {
        self.machine.tape_player()
    }

    pub fn tape_player_mut(&mut self) -> Option<&mut TapePlayer> {
        self.machine.tape_player_mut()
    }

    pub fn stop_tape(&mut self) {
        self.set_tape_record(false);
        if let Some(player) = self.tape_player_mut() {
            player.stop();
        }
    }

    /// Presses (with PLAY) or releases REC on the TVC's deck: while it is
    /// down, each run of the motor is written onto the tape at its position
    /// and what followed is recorded over. With no tape in, a blank one goes
    /// in first.
    pub fn set_tape_record(&mut self, on: bool) {
        if self.system() != System::Tvc {
            return;
        }
        if on && self.tape_player().is_none() {
            self.machine.insert_tape(Tape::default());
            self.tape_image = Some(blank_tzx());
            self.tape_changed = false;
            self.tape_files.clear();
            self.loaded_tape = Some("new tape.tvt".to_string());
            self.loaded_tape_file_name = None;
        }
        if let Some(tvc) = self.tvc_mut() {
            tvc.bus.set_tape_record(on);
        }
        self.write_tape_recordings();
    }

    /// Whether REC is down.
    pub fn tape_recording(&self) -> bool {
        self.tvc().is_some_and(|tvc| tvc.bus.tape_recording())
    }

    /// Whether the inserted tape has recordings that are in no file.
    pub fn tape_unsaved(&self) -> bool {
        self.tape_player().is_some()
            && (self.tape_changed
                || self
                    .tvc()
                    .is_some_and(|tvc| tvc.bus.tape_has_new_recording()))
    }

    /// The tape image was saved, to `path` where there is one: that is the
    /// file of a TVC tape from now on.
    pub fn tape_saved(&mut self, path: Option<&Path>) {
        self.tape_changed = false;
        if let Some(path) = path
            && self.system() == System::Tvc
        {
            let path_str = path.to_string_lossy().to_string();
            if let Some(name) = path.file_name() {
                self.loaded_tape = Some(name.to_string_lossy().into_owned());
            }
            self.loaded_tape_file_name = Some(path_str.clone());
            self.add_recent_tape(path_str);
        }
    }

    /// Writes the motor runs recorded since the last call onto the tape
    /// image, then winds the tape to the end of what was written.
    fn write_tape_recordings(&mut self) {
        let Some(tvc) = self.tvc_mut() else {
            return;
        };
        let recordings = tvc.bus.take_tape_recordings();
        if recordings.is_empty() {
            return;
        }
        let (Some(mut image), Some(mut position)) = (
            self.tape_image.clone(),
            self.tape_player().map(TapePlayer::position),
        ) else {
            return;
        };
        let mut tape = Tape::parse(&image).unwrap_or_default();
        for edges in recordings {
            image = splice_recording(&image, &tape, position, &recording_to_tzx(&edges));
            tape = Tape::parse(&image).unwrap_or_default();
            position = tape.segments.len();
        }
        self.tape_files = decode_files(&tape).0;
        self.machine.insert_tape(tape);
        if let Some(player) = self.tape_player_mut() {
            player.seek_segment(position);
        }
        self.tape_image = Some(image);
        self.tape_changed = true;
        // The tape no longer matches the file it came from.
        if let Some(name) = &self.loaded_tape
            && !name.to_lowercase().ends_with(".tvt")
        {
            let stem = Path::new(name).file_stem().map_or_else(
                || "new tape".to_string(),
                |stem| stem.to_string_lossy().into_owned(),
            );
            self.loaded_tape = Some(format!("{stem}.tvt"));
        }
        self.loaded_tape_file_name = None;
    }

    pub fn get_current_tape_level(&self) -> f32 {
        if let Some(player) = self.tape_player()
            && player.is_playing()
        {
            return if player.level() { 1.0 } else { 0.0 };
        }
        0.5
    }

    pub fn add_recent_tape(&mut self, path_str: String) {
        let key = recent_media_key(&path_str);
        self.recent_tapes
            .retain(|existing| recent_media_key(existing) != key);
        self.recent_tapes.insert(0, path_str);
        self.recent_tapes.truncate(MAX_RECENT_MEDIA);
    }

    pub fn add_recent_disk(&mut self, path_str: String) {
        let key = recent_media_key(&path_str);
        self.recent_disks
            .retain(|existing| recent_media_key(existing) != key);
        self.recent_disks.insert(0, path_str);
        self.recent_disks.truncate(MAX_RECENT_MEDIA);
    }

    pub fn get_screenshot_png(&self) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let frame = self.framebuffer();
        let (out_w, out_h) = match self.system() {
            System::Tvc => (768, 576),
            System::Zx82 => (frame.width * 2, frame.height * 2),
            System::Cpc => (frame.width, frame.height * 2),
        };

        let mut buf = Vec::new();
        {
            let writer = std::io::Cursor::new(&mut buf);
            let mut encoder = png::Encoder::new(writer, out_w as u32, out_h as u32);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut png_writer = encoder.write_header()?;

            let mut pixels = vec![0; out_w * out_h * 4];
            for y in 0..out_h {
                let src_y = y * frame.height / out_h;
                for x in 0..out_w {
                    let src_x = x * frame.width / out_w;
                    let rgba = frame.pixels[src_y * frame.width + src_x].to_ne_bytes();
                    let offset = (y * out_w + x) * 4;
                    pixels[offset..offset + 4].copy_from_slice(&rgba);
                }
            }

            png_writer.write_image_data(&pixels)?;
        }
        Ok(buf)
    }

    pub fn save_screenshot(&self, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
        let png = self.get_screenshot_png()?;
        std::fs::write(path, png)?;
        Ok(())
    }

    pub fn play_tape_bytes(
        &mut self,
        name: &str,
        bytes: &[u8],
    ) -> Result<(), Box<dyn std::error::Error>> {
        if self.system() != System::Tvc {
            self.insert_machine_tape(name, bytes)?;
            #[cfg(target_arch = "wasm32")]
            self.add_recent_tape_wasm(name.to_string(), bytes.to_vec());
            return Ok(());
        }
        self.insert_machine_tape(name, bytes)?;
        self.loaded_tape_file_name = Some(name.to_string());
        #[cfg(target_arch = "wasm32")]
        {
            self.add_recent_tape_wasm(name.to_string(), bytes.to_vec());
        }
        Ok(())
    }

    /// Injects a tape image and leaves it as the inserted tape.
    pub fn inject_tape_bytes(
        &mut self,
        name: &str,
        bytes: &[u8],
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.inject_and_insert(name, bytes)?;
        if self.tape_player().is_some() {
            self.loaded_tape_file_name = Some(name.to_string());
        }
        #[cfg(target_arch = "wasm32")]
        self.add_recent_tape_wasm(name.to_string(), bytes.to_vec());
        Ok(())
    }

    pub fn insert_disk_bytes(
        &mut self,
        name: &str,
        bytes: &[u8],
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.insert_disk_bytes_drive(0, name, bytes)
    }

    pub fn insert_disk_bytes_drive(
        &mut self,
        drive: usize,
        name: &str,
        bytes: &[u8],
    ) -> Result<(), Box<dyn std::error::Error>> {
        let (display_name, buf) = unpack_dsk_bytes(name, bytes)?;
        self.load_disk_unit(drive, &display_name, &buf)?;
        self.loaded_disk[drive] = Some(display_name);
        self.loaded_disk_file_name[drive] = Some(name.to_string());
        #[cfg(target_arch = "wasm32")]
        {
            let media = WasmRecentFile {
                name: name.to_string(),
                bytes: bytes.to_vec(),
            };
            self.loaded_disk_wasm[drive] = Some(media.clone());
            self.add_recent_disk_wasm(media.name, media.bytes);
        }
        Ok(())
    }

    pub fn insert_empty_disk_drive(
        &mut self,
        drive: usize,
        geometry: DiskGeometry,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let disk_data = crate::dsk::DskImage::new(geometry)?.into_bytes();

        self.load_disk_unit(drive, geometry.file_name, &disk_data)?;

        self.loaded_disk[drive] = Some(geometry.file_name.to_string());
        self.loaded_disk_file_name[drive] = None;
        #[cfg(target_arch = "wasm32")]
        {
            let media = WasmRecentFile {
                name: geometry.file_name.to_string(),
                bytes: disk_data,
            };
            self.loaded_disk_wasm[drive] = Some(media.clone());
            self.add_recent_disk_wasm(media.name, media.bytes);
        }
        Ok(())
    }

    pub fn load_game_archive_bytes(
        &mut self,
        file_to_run: &str,
        archive_bytes: &[u8],
    ) -> Result<(), Box<dyn std::error::Error>> {
        let bytes = extract_game_archive_member(file_to_run, archive_bytes)?;
        self.start_gamebase_media_bytes(file_to_run, &bytes)
    }

    pub fn start_gamebase_media_bytes(
        &mut self,
        file_to_run: &str,
        bytes: &[u8],
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.load_gamebase_boot()?;
        let lower_name = file_to_run.to_ascii_lowercase();
        if lower_name.ends_with(".cas") {
            self.inject_tape_bytes(file_to_run, bytes)?;
            self.finish_gamebase_start("RUN\r");
        } else if lower_name.ends_with(".tvt") {
            self.play_tape_bytes(file_to_run, bytes)?;
            self.load_from_tape_and_run()?;
        } else if lower_name.ends_with(".dsk") {
            self.insert_disk_bytes(file_to_run, bytes)?;
            self.finish_gamebase_start("LOAD \"*\"\r");
        } else {
            return Err(format!("Unsupported game media: {file_to_run}").into());
        }
        Ok(())
    }

    pub fn start_gamebase_media_file(
        &mut self,
        file_to_run: &str,
        path: &Path,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.load_gamebase_boot()?;
        let lower_name = file_to_run.to_ascii_lowercase();
        if lower_name.ends_with(".cas") {
            self.inject_tape_file_path(path)?;
            self.finish_gamebase_start("RUN\r");
        } else if lower_name.ends_with(".tvt") {
            self.play_tape_file_path(path)?;
            self.load_from_tape_and_run()?;
        } else if lower_name.ends_with(".dsk") {
            self.insert_disk_file_path(path)?;
            self.finish_gamebase_start("LOAD \"*\"\r");
        } else {
            return Err(format!("Unsupported game media: {file_to_run}").into());
        }
        Ok(())
    }

    /// Makes the tape the LOAD/SAVE device and types `LOAD ""` (the first
    /// file) and `RUN`, so a multi-file tape plays on from there.
    fn load_from_tape_and_run(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.set_active_device(Device::Tape)?;
        self.finish_gamebase_start("LOAD \"\"\rRUN\r");
        Ok(())
    }

    fn load_gamebase_boot(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let machine = MachineType::from_id(GAMEBASE_MACHINE).ok_or("bad Gamebase machine id")?;
        Ok(self.boot_to_prompt(machine)?)
    }

    /// Boots the dev boot machine to the BASIC prompt, stopped. The host
    /// file card gets the current A: and B: mounts.
    pub fn load_dev_boot(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let machine = MachineType::from_id(DEV_BOOT_MACHINE).ok_or("bad dev boot machine id")?;
        Ok(self.boot_to_prompt(machine)?)
    }

    /// Powers on a fresh `machine` with no media and runs its fast boot to
    /// the BASIC prompt right away (about 50 frames), leaving it stopped
    /// there. Fast boot is used for this boot whatever the setting is; the
    /// setting is restored afterwards.
    pub fn boot_to_prompt(&mut self, machine: MachineType) -> Result<(), String> {
        let fast_boot = self.fast_boot();
        self.clear_typed_text();
        self.release_timed_keys();
        self.running = false;
        self.machine_type = machine;
        self.machine = Machine::Tvc(Tvc::new(machine.is_plus));
        self.tvc_mut().expect("new TVC machine").set_fast_boot(true);
        self.tvc_fast_boot = true;
        self.roms_loaded = false;
        self.load_roms();
        self.loaded_tape = None;
        self.loaded_disk = Default::default();
        self.loaded_tape_file_name = None;
        self.loaded_disk_file_name = Default::default();
        #[cfg(target_arch = "wasm32")]
        {
            self.loaded_disk_wasm = Default::default();
        }
        self.finish_boot_to_prompt(fast_boot)
    }

    /// Run's boot: a cold boot of `machine` to the BASIC prompt, as
    /// `boot_to_prompt`, but the inserted disks, tape and host folder stay.
    /// The same machine is cold-reset in place; another one is built with
    /// [`Emu::reload`], which inserts the media again.
    pub fn cold_boot_to_prompt(&mut self, machine: MachineType) -> Result<(), String> {
        let fast_boot = self.fast_boot();
        self.clear_typed_text();
        self.release_timed_keys();
        self.running = false;
        if self.system() == System::Tvc && self.machine_type == machine && self.roms_loaded {
            self.set_fast_boot(true);
            // COLD_FLAG: the ROM boots cold, as after power-on.
            self.write_raw_bank("u0", 0x0B22, &[0xFF]);
            self.reset();
        } else {
            self.set_fast_boot(true);
            // A medium that cannot be inserted again is left out: the status
            // bar shows what is inserted.
            let _ = self.reload(machine);
        }
        self.finish_boot_to_prompt(fast_boot)
    }

    /// Runs the boot that just started until the ROM waits for a key, then
    /// stops the machine there and restores the fast boot setting.
    fn finish_boot_to_prompt(&mut self, fast_boot: bool) -> Result<(), String> {
        self.running = true;
        let mut booted = false;
        if let Some(tvc) = self.tvc_mut() {
            tvc.watch_keyboard_wait(true);
        }
        for _ in 0..BOOT_WARP_MAX_FRAMES {
            self.tick();
            if self.tvc().is_some_and(Tvc::keyboard_wait_seen) {
                booted = true;
                break;
            }
        }
        if let Some(tvc) = self.tvc_mut() {
            tvc.watch_keyboard_wait(false);
        }
        self.running = false;
        self.boot_warp_frames = None;
        self.set_fast_boot(fast_boot);
        if booted {
            Ok(())
        } else {
            Err(format!(
                "{} did not reach the BASIC prompt",
                self.machine_type.id()
            ))
        }
    }

    /// The IDE's Run: injects a built CAS image and types `RUN`. With a
    /// `machine`, cold-boots it to the prompt first, keeping the inserted
    /// media; without one the program goes into the current machine, which
    /// must be a TVC at the BASIC prompt. The inserted tape stays: the
    /// program may load from it.
    pub fn run_program(
        &mut self,
        name: &str,
        cas: &[u8],
        machine: Option<MachineType>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.prepare_run(machine)?;
        self.load_cas(&cas_to_inject(name, cas, 0)?)?;
        self.finish_gamebase_start("RUN\r");
        Ok(())
    }

    /// The IDE's Run for `run = "load"`: makes the host file card the
    /// LOAD/SAVE device and types `LOAD "<name>"` and `RUN`, so the program
    /// is loaded from the host folder as BASIC would. `machine` is as for
    /// [`Emu::run_program`].
    pub fn run_program_from_host_folder(
        &mut self,
        name: &str,
        machine: Option<MachineType>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.prepare_run(machine)?;
        let slot = self
            .machine_type
            .slots
            .iter()
            .position(|card| *card == Some(ExpansionCard::HostFile))
            .ok_or("run = \"load\" needs a host file card in the machine")?;
        self.set_active_device(Device::Card(slot))?;
        let name = name.replace('"', "").to_ascii_uppercase();
        self.finish_gamebase_start(&format!("LOAD \"{name}\"\rRUN\r"));
        Ok(())
    }

    /// Inserts a DSK image into the first VT-DOS drive and cold-boots the
    /// machine, which then boots from it.
    pub fn boot_disk(
        &mut self,
        name: &str,
        bytes: &[u8],
    ) -> Result<(), Box<dyn std::error::Error>> {
        if self.disk_unit_count() == 0 {
            return Err("the machine has no VT-DOS card".into());
        }
        self.insert_disk_bytes_drive(0, name, bytes)?;
        // COLD_FLAG: the ROM boots cold, as after power-on.
        self.write_raw_bank("u0", 0x0B22, &[0xFF]);
        self.reset();
        self.running = true;
        Ok(())
    }

    fn prepare_run(&mut self, machine: Option<MachineType>) -> Result<(), String> {
        match machine {
            Some(machine) => {
                self.check_unsaved_disks(&machine)?;
                self.cold_boot_to_prompt(machine)
            }
            None if self.tvc().is_none() => Err("Run without reset needs a TVC machine".into()),
            None => Ok(()),
        }
    }

    fn finish_gamebase_start(&mut self, command: &str) {
        self.queue_typed_text(command);
        self.running = true;
    }

    #[cfg(target_arch = "wasm32")]
    pub fn add_recent_tape_wasm(&mut self, name: String, bytes: Vec<u8>) {
        self.recent_tapes_wasm.retain(|x| x.name != name);
        self.recent_tapes_wasm
            .insert(0, WasmRecentFile { name, bytes });
        self.recent_tapes_wasm.truncate(MAX_RECENT_MEDIA);
    }

    #[cfg(target_arch = "wasm32")]
    pub fn add_recent_disk_wasm(&mut self, name: String, bytes: Vec<u8>) {
        self.recent_disks_wasm.retain(|x| x.name != name);
        self.recent_disks_wasm
            .insert(0, WasmRecentFile { name, bytes });
        self.recent_disks_wasm.truncate(MAX_RECENT_MEDIA);
    }

    pub fn read_raw_bank(&self, bank: &str, addr: usize, len: usize) -> Option<Vec<u8>> {
        self.tvc()?.bus.mmu.read_raw_bank(bank, addr, len)
    }
}

/// The file a tape at `position` is in or past, else the first one.
fn file_at(files: &[FoundFile], position: usize) -> Option<&FoundFile> {
    files
        .iter()
        .rev()
        .find(|found| found.segment <= position)
        .or(files.first())
}

/// The CAS image to inject from a `.cas`, ZIP or `.tvt` file; from a `.tvt`
/// the file at `position`.
fn cas_to_inject(
    file_name: &str,
    data: &[u8],
    position: usize,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    if !file_name.to_lowercase().ends_with(".tvt") {
        return Ok(unpack_cas_bytes(file_name, data)?.1);
    }
    let (files, _) = decode_files(&Tape::parse(data)?);
    let found = file_at(&files, position).ok_or("no TVC file on the tape")?;
    Ok(found.file.to_cas())
}

fn load_zx82_rom(zx82: &mut Zx82) -> Result<(), String> {
    #[cfg(target_arch = "wasm32")]
    let rom = include_bytes!("../../roms/48.rom").as_slice();
    #[cfg(not(target_arch = "wasm32"))]
    let rom = std::fs::read(data_dir("roms").join("48.rom"))
        .map_err(|error| format!("failed to read ZX Spectrum ROM roms/48.rom: {error}"))?;

    zx82.load_rom(&rom)
}

fn load_cpc_roms(cpc: &mut Cpc) -> Result<(), String> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = cpc;
        Err("the CPC 464 is not available in the web build".to_string())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let read = |name: &str| {
            std::fs::read(data_dir("roms").join(name))
                .map_err(|error| format!("failed to read CPC ROM roms/{name}: {error}"))
        };
        cpc.load_roms(&read("CPC_OS_464.ROM")?, &read("CPC_BASIC_1.0.ROM")?)
    }
}

pub fn extract_game_archive_member(
    file_to_run: &str,
    archive_bytes: &[u8],
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let reader = std::io::Cursor::new(archive_bytes);
    let mut archive = zip::ZipArchive::new(reader)?;
    let target_name = file_to_run.replace('\\', "/");
    let target_file_name = target_name.rsplit('/').next().unwrap_or(&target_name);

    for index in 0..archive.len() {
        let mut file = archive.by_index(index)?;
        let entry_name = file.name()?.replace('\\', "/");
        let entry_file_name = entry_name.rsplit('/').next().unwrap_or(&entry_name);
        if entry_name.eq_ignore_ascii_case(&target_name)
            || entry_file_name.eq_ignore_ascii_case(target_file_name)
        {
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes)?;
            return Ok(bytes);
        }
    }

    Err(format!("{file_to_run} was not found in the game archive").into())
}

pub enum DroppedMedia {
    /// Uncompressed `.rtvcsnap` bytes.
    Snapshot(Vec<u8>),
    Z80(Vec<u8>),
    /// A `.cas` or `.dsk` image to start through the clean VT-DOS boot snapshot.
    Launch {
        name: String,
        bytes: Vec<u8>,
    },
}

/// Classifies a dropped file by name; ZIP archives resolve to their first
/// `.rtvcsnap` member, otherwise to their first `.cas` or `.dsk` member.
pub fn classify_dropped_media(
    name: &str,
    bytes: &[u8],
) -> Result<DroppedMedia, Box<dyn std::error::Error>> {
    // A name without an extension (a download link such as
    // `.../dust-off-tvc-cas`) is typed by its content instead.
    let sniffed;
    let name = if has_extension(name) {
        name
    } else if let Some(ext) = sniff_media_extension(bytes) {
        sniffed = format!("{name}.{ext}");
        &sniffed
    } else {
        return Err(format!("Unsupported file: {name} (not a CAS, DSK, or ZIP image)").into());
    };
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".z80") {
        return Ok(DroppedMedia::Z80(bytes.to_vec()));
    }
    if lower.ends_with(".rtvcsnap") {
        return Ok(DroppedMedia::Snapshot(bytes.to_vec()));
    }
    if lower.ends_with(".cas") || lower.ends_with(".tvt") || lower.ends_with(".dsk") {
        return Ok(DroppedMedia::Launch {
            name: name.to_string(),
            bytes: bytes.to_vec(),
        });
    }
    if !lower.ends_with(".zip") {
        return Err(
            format!("Unsupported file: {name} (expected CAS, TVT, DSK, ZIP, or snapshot)").into(),
        );
    }

    if let Ok(snapshot) = unzip_snapshot(bytes) {
        return Ok(DroppedMedia::Snapshot(snapshot));
    }
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
    for index in 0..archive.len() {
        let mut file = archive.by_index(index)?;
        let entry_name = file.name()?.replace('\\', "/");
        let entry_lower = entry_name.to_ascii_lowercase();
        if entry_lower.ends_with(".cas") || entry_lower.ends_with(".dsk") {
            let mut media = Vec::new();
            file.read_to_end(&mut media)?;
            let file_name = entry_name.rsplit('/').next().unwrap_or(&entry_name);
            return Ok(DroppedMedia::Launch {
                name: file_name.to_string(),
                bytes: media,
            });
        }
    }
    Err(format!("{name} contains no .rtvcsnap, .cas, or .dsk file").into())
}

fn has_extension(name: &str) -> bool {
    let file_name = name.rsplit(['/', '\\']).next().unwrap_or(name);
    file_name
        .rsplit_once('.')
        .is_some_and(|(stem, ext)| !stem.is_empty() && !ext.is_empty())
}

/// Smallest raw disk image (40 tracks, 1 side, 8 sectors of 512 bytes).
const MIN_DSK_BYTES: usize = 160 * 1024;

/// Guesses `zip`, `cas`, or `dsk` from file content. ZIP has a signature; a
/// CAS starts with file type 11H or 01H and its header's block count and
/// final block size give the file's length, allowing up to 127 bytes of
/// trailing padding; a raw DSK has no header,
/// so any other whole number of 512-byte sectors of at least 160 KB is taken
/// as one.
pub fn sniff_media_extension(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06") {
        return Some("zip");
    }
    if bytes.len() >= crate::cas::TVC_CAS_HEADER_LEN
        && matches!(
            bytes[0],
            crate::cas::TVC_CAS_TYPE_UNBUFFERED | crate::cas::TVC_CAS_TYPE_BUFFERED
        )
    {
        let blocks = usize::from(u16::from_le_bytes([bytes[2], bytes[3]]));
        let last = usize::from(u16::from_le_bytes([bytes[4], bytes[5]]));
        let size = blocks * 128 + last;
        // Some files are padded past the header's size, mostly to a whole
        // 128-byte block.
        if size >= crate::cas::TVC_CAS_HEADER_LEN && (size..size + 128).contains(&bytes.len()) {
            return Some("cas");
        }
    }
    if bytes.len() >= MIN_DSK_BYTES && bytes.len() % 512 == 0 {
        return Some("dsk");
    }
    None
}

/// Tape image extensions the given system loads.
pub fn tape_extensions(system: System) -> &'static [&'static str] {
    match system {
        System::Tvc => &["cas", "zip", "tvt"],
        System::Zx82 => &["tzx", "tap"],
        System::Cpc => &["tzx", "cdt"],
    }
}

/// Whether a recent-tape entry can be loaded on the given system.
pub fn is_tape_for_system(name: &str, system: System) -> bool {
    std::path::Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            tape_extensions(system)
                .iter()
                .any(|known| ext.eq_ignore_ascii_case(known))
        })
}

fn recent_media_key(path: &str) -> String {
    Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(path)
        .to_lowercase()
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn builtin_rom(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "TVC12_D3.64K" => include_bytes!("../../roms/TVC12_D3.64K"),
        "TVC12_D4.64K" => include_bytes!("../../roms/TVC12_D4.64K"),
        "TVC12_D7.64K" => include_bytes!("../../roms/TVC12_D7.64K"),
        "TVC22_D4.64K" => include_bytes!("../../roms/TVC22_D4.64K"),
        "TVC22_D6.64K" => include_bytes!("../../roms/TVC22_D6.64K"),
        "TVC22_D7.64K" => include_bytes!("../../roms/TVC22_D7.64K"),
        "VT-DOS12-DISK.ROM" => include_bytes!("../../roms/VT-DOS12-DISK.ROM"),
        "VT-DOS12-CART.crt" => include_bytes!("../../roms/VT-DOS12-CART.crt"),
        "pack_man.crt" => include_bytes!("../../roms/pack_man.crt"),
        _ => return None,
    })
}

pub fn cartridge_stems() -> Vec<String> {
    #[cfg(target_arch = "wasm32")]
    {
        vec!["VT-DOS12-CART".to_string(), "pack_man".to_string()]
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut stems = Vec::new();
        let dir = data_dir("roms");
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                let Some(extension) = path.extension().and_then(|ext| ext.to_str()) else {
                    continue;
                };
                if !extension.eq_ignore_ascii_case("crt") {
                    continue;
                }
                let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
                    continue;
                };
                if CartId::new(stem).is_some() {
                    stems.push(stem.to_string());
                }
            }
        }
        stems.sort_by(|left, right| left.to_ascii_lowercase().cmp(&right.to_ascii_lowercase()));
        stems
    }
}

/// `~/Documents/rtvc`, or `rtvc/` beside `roms/` without a home folder.
#[cfg(not(target_arch = "wasm32"))]
pub fn default_root_dir() -> PathBuf {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
    match home {
        Some(home) => PathBuf::from(home).join("Documents").join("rtvc"),
        None => data_dir("roms")
            .parent()
            .map_or_else(|| PathBuf::from("rtvc"), |parent| parent.join("rtvc")),
    }
}

/// The pre-root default host file folder (`files/` beside `roms/`), still
/// mounted on A: when it exists and the settings name no drive A: folder.
#[cfg(not(target_arch = "wasm32"))]
pub fn legacy_host_file_dir() -> PathBuf {
    let dir = data_dir("files");
    if dir.exists() {
        return dir;
    }
    data_dir("roms")
        .parent()
        .map_or(dir, |parent| parent.join("files"))
}

#[cfg(not(target_arch = "wasm32"))]
fn data_dir(name: &str) -> PathBuf {
    let cwd_dir = PathBuf::from(name);
    if cwd_dir.exists() {
        return cwd_dir;
    }

    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|parent| parent.join(name)))
        .filter(|path| path.exists())
        .unwrap_or(cwd_dir)
}

fn default_character_for_key_code(code: u32) -> Option<char> {
    match code {
        48..=57 => char::from_u32(code),
        65..=90 => char::from_u32(code + 32),
        _ => None,
    }
}

fn is_zip_path(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("zip"))
        .unwrap_or(false)
}

pub fn is_zip_data(data: &[u8]) -> bool {
    data.starts_with(b"PK\x03\x04")
}

pub fn zip_snapshot(snapshot: &[u8]) -> std::io::Result<Vec<u8>> {
    let cursor = std::io::Cursor::new(Vec::new());
    let mut archive = zip::ZipWriter::new(cursor);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    archive.start_file("snapshot.rtvcsnap", options)?;
    archive.write_all(snapshot)?;
    Ok(archive.finish()?.into_inner())
}

pub fn unzip_snapshot(data: &[u8]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let reader = std::io::Cursor::new(data);
    let mut archive = zip::ZipArchive::new(reader)?;

    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        let name = file.name()?.to_ascii_lowercase();
        if name.ends_with(".rtvcsnap") {
            let mut snapshot = Vec::new();
            file.read_to_end(&mut snapshot)?;
            return Ok(snapshot);
        }
    }

    Err("zip archive does not contain a .rtvcsnap file".into())
}

fn read_dsk_data(path: &Path) -> Result<(String, Vec<u8>), Box<dyn std::error::Error>> {
    let file_name = path
        .file_name()
        .ok_or("Invalid path")?
        .to_string_lossy()
        .to_string();
    let data = std::fs::read(path)?;
    unpack_dsk_bytes(&file_name, &data)
}

/// Lower-case extension of a supported media file name (`cas`, `dsk`, `zip`).
fn media_extension(file_name: &str) -> Option<&'static str> {
    let lower = file_name.to_ascii_lowercase();
    ["cas", "dsk", "zip"]
        .into_iter()
        .find(|ext| lower.ends_with(&format!(".{ext}")))
}

/// Builds sorted media-menu entries; ZIP archives are classified by the
/// `.cas` / `.dsk` files they contain.
fn prog_entries<'a>(files: impl IntoIterator<Item = (String, &'a [u8])>) -> Vec<ProgEntry> {
    let mut progs: Vec<ProgEntry> = files
        .into_iter()
        .filter_map(|(file_name, bytes)| {
            let ext = media_extension(&file_name)?;
            let (is_cas, is_disk) = match ext {
                "cas" => (true, false),
                "dsk" => (false, true),
                _ => zip_media_kinds(bytes),
            };
            let name = file_name[..file_name.len() - ext.len() - 1].to_string();
            Some(ProgEntry {
                name,
                file_name,
                is_cas,
                is_disk,
            })
        })
        .collect();
    progs.sort_by(|a, b| a.file_name.cmp(&b.file_name));
    progs
}

fn zip_media_kinds(bytes: &[u8]) -> (bool, bool) {
    let (mut is_cas, mut is_disk) = (false, false);
    let Ok(archive) = zip::ZipArchive::new(std::io::Cursor::new(bytes)) else {
        return (false, false);
    };
    for entry_name in archive.file_names().flatten() {
        let entry_name = entry_name.to_ascii_lowercase();
        is_cas |= entry_name.ends_with(".cas");
        is_disk |= entry_name.ends_with(".dsk");
    }
    (is_cas, is_disk)
}

/// The CAS files in a `.cas` or a ZIP (all its `.cas` members, in name
/// order), with their file names.
pub fn unpack_cas_files(
    file_name: &str,
    data: &[u8],
) -> Result<Vec<(String, Vec<u8>)>, Box<dyn std::error::Error>> {
    if !file_name.to_lowercase().ends_with(".zip") {
        return Ok(vec![unpack_cas_bytes(file_name, data)?]);
    }
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(data))?;
    let mut files = Vec::new();
    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        let entry_name = file.name()?.to_string();
        if entry_name.to_lowercase().ends_with(".cas") {
            let mut buf = Vec::new();
            file.read_to_end(&mut buf)?;
            let name = Path::new(&entry_name)
                .file_name()
                .unwrap_or(entry_name.as_ref())
                .to_string_lossy()
                .to_string();
            files.push((name, buf));
        }
    }
    if files.is_empty() {
        return Err("No .cas file found in zip archive".into());
    }
    files.sort_by_key(|(name, _)| name.to_lowercase());
    Ok(files)
}

/// A TVC tape image (TZX): a `.tvt` as it is, or one built from a `.cas`
/// or a ZIP of `.cas` files (one file each, in name order).
pub fn tvc_tape_image(file_name: &str, data: &[u8]) -> Result<Vec<u8>, String> {
    if file_name.to_lowercase().ends_with(".tvt") {
        return Ok(data.to_vec());
    }
    let files = unpack_cas_files(file_name, data)
        .map_err(|err| err.to_string())?
        .iter()
        .map(|(name, cas)| TvcTapeFile::from_cas(name, cas))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(encode_tzx(&files, None))
}

pub fn unpack_cas_bytes(
    file_name: &str,
    data: &[u8],
) -> Result<(String, Vec<u8>), Box<dyn std::error::Error>> {
    if file_name.to_lowercase().ends_with(".cas") {
        Ok((file_name.to_string(), data.to_vec()))
    } else if file_name.to_lowercase().ends_with(".zip") {
        let reader = std::io::Cursor::new(data);
        let mut archive = zip::ZipArchive::new(reader)?;
        for i in 0..archive.len() {
            let mut file = archive.by_index(i)?;
            let entry_name = file.name()?.to_string();
            if entry_name.to_lowercase().ends_with(".cas") {
                let mut buf = Vec::new();
                file.read_to_end(&mut buf)?;
                let display_name = std::path::Path::new(&entry_name)
                    .file_name()
                    .unwrap_or(entry_name.as_ref())
                    .to_string_lossy()
                    .to_string();
                return Ok((display_name, buf));
            }
        }
        Err("No .cas file found in zip archive".into())
    } else {
        Err("Unsupported file format (expected .cas or .zip)".into())
    }
}

pub fn unpack_dsk_bytes(
    file_name: &str,
    data: &[u8],
) -> Result<(String, Vec<u8>), Box<dyn std::error::Error>> {
    if file_name.to_lowercase().ends_with(".dsk") {
        Ok((file_name.to_string(), data.to_vec()))
    } else if file_name.to_lowercase().ends_with(".zip") {
        let reader = std::io::Cursor::new(data);
        let mut archive = zip::ZipArchive::new(reader)?;
        for i in 0..archive.len() {
            let mut file = archive.by_index(i)?;
            let entry_name = file.name()?.to_string();
            if entry_name.to_lowercase().ends_with(".dsk") {
                let mut buf = Vec::new();
                file.read_to_end(&mut buf)?;
                let display_name = std::path::Path::new(&entry_name)
                    .file_name()
                    .unwrap_or(entry_name.as_ref())
                    .to_string_lossy()
                    .to_string();
                return Ok((display_name, buf));
            }
        }
        Err("No .dsk file found in zip archive".into())
    } else {
        Err("Unsupported file format (expected .dsk or .zip)".into())
    }
}
