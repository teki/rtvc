use eframe::egui::ViewportBuilder;
use rtvc_core::{app_state, emu, ui};

const APP_ICON_PNG: &[u8] = include_bytes!("../../assets/rtvc-app-icon.png");

fn main() -> eframe::Result<()> {
    let mut app_state_file = app_state::AppStateFile::load();
    let machine_type = app_state_file
        .state
        .machine_type
        .unwrap_or_else(|| emu::MachineType::all_types()[0]);
    let mut emu = emu::Emu::new(machine_type);
    if let Some(vid_model) = app_state_file.state.vid_model {
        emu.set_vid_model(vid_model);
    }
    emu.set_fast_boot(app_state_file.state.fast_boot);
    emu.set_warp_loading(app_state_file.state.warp_loading);
    let state = &app_state_file.state;
    if let Some(dir) = &state.root_dir {
        emu.set_root_dir(dir.into());
    }
    // The host file card serves the open project's folder.
    match (&state.project, &state.host_file_dir) {
        (Some(project), _) => emu.set_host_folder(project.clone()),
        (None, Some(dir)) => emu.set_host_file_dir(dir.into()),
        (None, None) => {
            // Keep files saved before the root folder existed.
            let legacy = emu::legacy_host_file_dir();
            if legacy.is_dir() {
                emu.set_host_file_dir(legacy);
            }
        }
    }
    emu.set_default_device(app_state_file.state.default_device);
    emu.load_roms();
    // Command-line arguments parsing
    let args = std::env::args().collect::<Vec<String>>();
    let mut disks_to_mount: Vec<String> = Vec::new();
    let mut tape_to_mount: Option<String> = None;
    let mut tape_to_inject: Option<String> = None;
    let mut snapshot_to_load: Option<String> = None;
    let mut headless = false;
    let mut boot_cpc = false;
    let mut boot_zx82 = false;
    let mut port = 8080u16;
    let mut root_dir: Option<String> = None;
    let mut fast_boot = false;
    let mut machine_id: Option<String> = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "-d" | "--disk" => {
                if i + 1 < args.len() {
                    if disks_to_mount.len() < 2 {
                        disks_to_mount.push(args[i + 1].clone());
                    } else {
                        eprintln!("Error: at most two -d/--disk arguments are supported");
                        std::process::exit(1);
                    }
                    i += 2;
                } else {
                    eprintln!("Error: missing value for {}", args[i]);
                    std::process::exit(1);
                }
            }
            "-t" | "--tape" => {
                if i + 1 < args.len() {
                    tape_to_mount = Some(args[i + 1].clone());
                    i += 2;
                } else {
                    eprintln!("Error: missing value for {}", args[i]);
                    std::process::exit(1);
                }
            }
            "-i" | "--inject" => {
                if i + 1 < args.len() {
                    tape_to_inject = Some(args[i + 1].clone());
                    i += 2;
                } else {
                    eprintln!("Error: missing value for {}", args[i]);
                    std::process::exit(1);
                }
            }
            "--root-dir" => {
                if i + 1 < args.len() {
                    root_dir = Some(args[i + 1].clone());
                    i += 2;
                } else {
                    eprintln!("Error: missing value for {}", args[i]);
                    std::process::exit(1);
                }
            }
            "-m" | "--machine" => {
                if i + 1 < args.len() {
                    machine_id = Some(args[i + 1].clone());
                    i += 2;
                } else {
                    eprintln!("Error: missing value for {}", args[i]);
                    std::process::exit(1);
                }
            }
            "--fast-boot" => {
                fast_boot = true;
                i += 1;
            }
            "--cpc" => {
                boot_cpc = true;
                i += 1;
            }
            "--zx82" => {
                boot_zx82 = true;
                i += 1;
            }
            "-H" | "--headless" => {
                headless = true;
                i += 1;
            }
            "-p" | "--port" => {
                if i + 1 < args.len() {
                    if let Ok(p) = args[i + 1].parse::<u16>() {
                        port = p;
                    } else {
                        eprintln!("Error: invalid port value: {}", args[i + 1]);
                        std::process::exit(1);
                    }
                    i += 2;
                } else {
                    eprintln!("Error: missing value for {}", args[i]);
                    std::process::exit(1);
                }
            }
            "-h" | "--help" => {
                println!(
                    "rtvc v{} - Videoton TV Computer emulator",
                    env!("CARGO_PKG_VERSION")
                );
                println!();
                println!("The Zx82 and CPC machines are there to help port programs to the TVC.");
                println!();
                println!("Usage: rtvc [options] [snapshot.rtvcsnap.zip|game.z80]");
                println!();
                println!("Options:");
                println!("  -d, --disk <path>      Mount a disk (first = A:, second = B:)");
                println!(
                    "  -t, --tape <path>      Mount a tape: CAS on the TVC, TZX/CDT/TAP with --cpc/--zx82"
                );
                println!("  -i, --inject <path>    Inject a CAS tape directly into memory");
                println!(
                    "  --root-dir <path>      Use this rtvc root folder for this run (not saved)"
                );
                println!(
                    "  --fast-boot            Turn on Fast boot for this run: patched boot, warped to the BASIC prompt (not saved)"
                );
                println!(
                    "  -m, --machine <id>     Boot this TVC configuration for this run (not saved),"
                );
                println!(
                    "                         as machine_type in rtvc.toml, e.g. 64kplus,tvc12,ex0:vtdos12"
                );
                println!(
                    "  --cpc                  Boot the experimental Amstrad CPC 464 (for porting)"
                );
                println!("  --zx82                 Boot the Zx82, a ZX Spectrum 48K (for porting)");
                println!("  -H, --headless         Enable headless execution mode");
                println!(
                    "  -p, --port <port>      First TCP port to try for the debugger socket (default: 8080; bumped if busy)"
                );
                println!("  -h, --help             Display this help message");
                std::process::exit(0);
            }
            arg => {
                if arg.starts_with('-') {
                    eprintln!("Error: unknown option {}", arg);
                    std::process::exit(1);
                } else if snapshot_to_load.is_none() {
                    snapshot_to_load = Some(arg.to_string());
                    i += 1;
                } else {
                    eprintln!("Error: multiple positional arguments (only one snapshot allowed)");
                    std::process::exit(1);
                }
            }
        }
    }

    if let Some(dir) = root_dir {
        let dir = std::path::PathBuf::from(dir);
        emu.set_root_dir(dir.clone());
        app_state_file.root_dir_override = Some(dir);
    }

    if fast_boot && !emu.fast_boot() {
        // The boot has not run yet; restart it patched and warped.
        app_state_file.fast_boot_override = true;
        emu.set_fast_boot(true);
        emu.reset();
    }

    let machine = machine_id.map(|id| {
        let Some(machine) = emu::MachineType::from_id(&id) else {
            eprintln!("Error: unknown machine {id} (example: 64kplus,tvc12,ex0:vtdos12)");
            std::process::exit(1);
        };
        if snapshot_to_load.is_some() || boot_cpc || boot_zx82 {
            eprintln!("Error: --machine cannot be combined with a snapshot, --cpc or --zx82");
            std::process::exit(1);
        }
        machine
    });

    let mut loaded_snapshot = false;
    if let Some(snapshot_path) = snapshot_to_load {
        let snapshot_path = std::path::PathBuf::from(snapshot_path);
        if let Err(err) = emu.load_snapshot_file(&snapshot_path) {
            eprintln!("failed to load snapshot {}: {err}", snapshot_path.display());
            std::process::exit(1);
        }
        loaded_snapshot = true;
    }

    if boot_cpc && let Err(err) = emu.switch_to_cpc() {
        eprintln!("failed to boot CPC 464: {err}");
        std::process::exit(1);
    }
    if boot_zx82 && let Err(err) = emu.switch_to_zx82() {
        eprintln!("failed to boot Zx82: {err}");
        std::process::exit(1);
    }

    let on_tvc = !loaded_snapshot && !boot_cpc && !boot_zx82;
    if on_tvc && tape_to_inject.is_some() {
        // Injecting needs a booted machine: boot to the prompt first.
        let machine = machine.unwrap_or(emu.machine_type);
        if let Err(err) = emu.boot_to_prompt(machine) {
            eprintln!("Error: {err}");
            std::process::exit(1);
        }
        emu.running = true;
    } else if let Some(machine) = machine
        && let Err(err) = emu.reload(machine)
    {
        eprintln!("Error: failed to boot {}: {err}", machine.id());
        std::process::exit(1);
    }
    if let Some(machine) = machine {
        app_state_file.machine_override = Some(machine);
    }

    for (drive, disk_path) in disks_to_mount.iter().enumerate() {
        let path = std::path::PathBuf::from(disk_path);
        if let Err(err) = emu.insert_disk_file_path_drive(drive, &path) {
            eprintln!("failed to mount disk {}: {err}", path.display());
        }
    }
    if let Some(tape_path) = tape_to_mount {
        let path = std::path::PathBuf::from(tape_path);
        if let Err(err) = emu.play_tape_file_path(&path) {
            eprintln!("failed to mount tape {}: {err}", path.display());
        }
    }
    if let Some(tape_path) = tape_to_inject {
        let path = std::path::PathBuf::from(tape_path);
        match std::fs::read(&path) {
            Ok(bytes) => {
                if let Err(err) = emu.inject_tape_file_path(&path) {
                    eprintln!("failed to inject tape {}: {err}", path.display());
                    std::process::exit(1);
                }
                if rtvc_core::cas::tvc_cas_autostarts(&bytes) {
                    emu.type_text("RUN\r");
                }
            }
            Err(err) => {
                eprintln!("failed to inject tape {}: {err}", path.display());
                std::process::exit(1);
            }
        }
    }

    if !loaded_snapshot && !boot_cpc && !boot_zx82 {
        if emu.loaded_disk[0].is_none() && app_state_file.state.disk_loaded {
            if let Some(file_name) = &app_state_file.state.disk_file_name {
                emu.insert_disk_by_file_name(file_name);
            }
        }
        if emu.loaded_tape.is_none() && app_state_file.state.tape_loaded {
            if let Some(file_name) = &app_state_file.state.tape_file_name {
                emu.inject_tape_by_file_name(file_name);
            }
        }
    }
    if headless {
        if let Err(err) = rtvc_core::debugger::run_headless(emu, port) {
            eprintln!("Error: failed to bind debugger port {port}: {err}");
            std::process::exit(1);
        }
        return Ok(());
    }

    let debugger = match rtvc_core::debugger::start_debugger_server_from(port) {
        Ok((debugger, _port)) => Some(debugger),
        Err(err) => {
            eprintln!("Error: failed to bind debugger port {port}: {err}");
            std::process::exit(1);
        }
    };
    let app = ui::EmuApp::new(emu, app_state_file, debugger);
    let app_icon =
        eframe::icon_data::from_png_bytes(APP_ICON_PNG).expect("invalid embedded RTVC app icon");

    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([800.0, 600.0])
            .with_resizable(true)
            .with_icon(app_icon)
            .with_title(format!(
                "rtvc v{} - Videoton TV Computer emulator",
                env!("CARGO_PKG_VERSION")
            )),
        ..Default::default()
    };

    eframe::run_native("rtvc", options, Box::new(|_cc| Ok(Box::new(app))))
}
