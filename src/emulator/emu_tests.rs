use super::*;
use fatfs::{FileSystem, FormatVolumeOptions, FsOptions};
use std::io::{Cursor, Read};

fn formatted_disk(geometry: DiskGeometry) -> Vec<u8> {
    let mut disk = vec![0u8; geometry.bytes];
    let mut cursor = Cursor::new(&mut disk);
    let options = FormatVolumeOptions::new()
        .bytes_per_sector(512)
        .bytes_per_cluster(1024)
        .fats(2)
        .max_root_dir_entries(112)
        .total_sectors(geometry.total_sectors)
        .media(geometry.media)
        .sectors_per_track(9)
        .heads(geometry.heads);
    fatfs::format_volume(&mut cursor, options).unwrap();
    disk
}

fn root_dir_sector_with_file() -> [u8; 512] {
    let mut sector = [0u8; 512];
    sector[0..11].copy_from_slice(b"FFF     CAS");
    sector[11] = 0x20;
    sector[26..28].copy_from_slice(&2u16.to_le_bytes());
    sector[28..32].copy_from_slice(&4u32.to_le_bytes());
    sector
}

#[test]
fn zipped_snapshot_round_trips() {
    let mut emu = Emu::new(MachineType::standard(true, RomVersion::V2_2, true));
    emu.load_roms();
    emu.tvc_mut().unwrap().z80.state.pc = 0xBEEF;
    let zipped = zip_snapshot(&emu.save_snapshot()).unwrap();
    assert!(zipped.len() < emu.save_snapshot().len());

    let raw = unzip_snapshot(&zipped).unwrap();
    let mut restored = Emu::new(MachineType::standard(false, RomVersion::V1_2, false));
    restored.load_snapshot(&raw).unwrap();
    assert_eq!(restored.machine_type, emu.machine_type);
    assert_eq!(restored.tvc().unwrap().z80.state.pc, 0xBEEF);
}

#[test]
fn snapshot_sets_video_model_unless_kept() {
    let mut saved = Emu::new(MachineType::standard(true, RomVersion::V1_2, false));
    saved.load_roms();
    saved.set_vid_model(VidModel::Interleaved);
    let snapshot = saved.save_snapshot();

    let mut emu = Emu::new(MachineType::standard(true, RomVersion::V1_2, false));
    emu.set_vid_model(VidModel::FastFrame);
    emu.load_snapshot(&snapshot).unwrap();
    assert_eq!(emu.vid_model(), VidModel::Interleaved);

    let mut phone = Emu::new(MachineType::standard(true, RomVersion::V1_2, false));
    phone.set_vid_model(VidModel::FastFrame);
    phone.set_keep_vid_model_on_snapshot(true);
    phone.load_snapshot(&snapshot).unwrap();
    assert_eq!(phone.vid_model(), VidModel::FastFrame);
}

#[test]
fn snapshot_restores_selected_program() {
    let mut emu = Emu::new(MachineType::standard(true, RomVersion::V1_2, false));
    emu.progs = vec![
        ProgEntry {
            name: "First".to_string(),
            file_name: "first.cas".to_string(),
            is_cas: true,
            is_disk: false,
        },
        ProgEntry {
            name: "Second".to_string(),
            file_name: "second.cas".to_string(),
            is_cas: true,
            is_disk: false,
        },
    ];
    emu.selected_prog = 1;

    let snapshot = emu.save_snapshot();
    let mut restored = Emu::new(emu.machine_type);
    restored.progs = emu.progs.clone();
    restored.selected_prog = 0;
    restored.load_snapshot(&snapshot).unwrap();

    assert_eq!(restored.selected_prog, 1);
}

#[test]
fn debug_snapshot_restores_in_place_and_clears_typed_input() {
    let machine_type = MachineType::standard(false, RomVersion::V1_2, false);
    let mut emu = Emu::new(machine_type);
    emu.tvc_mut().unwrap().bus.mmu.set_map(0x10);
    emu.set_z80_register("PC", 0x4567);
    assert_eq!(emu.write_raw_bank("u0", 0x1234, &[0xA5]), Some(1));
    let snapshot = emu.capture_debug_snapshot().unwrap();

    emu.set_z80_register("PC", 0x9999);
    assert_eq!(emu.write_raw_bank("u0", 0x1234, &[0x5A]), Some(1));
    emu.queue_typed_text("RUN\r");
    emu.running = true;

    emu.restore_debug_snapshot(&snapshot).unwrap();

    assert!(!emu.running);
    assert_eq!(emu.z80_state().pc, 0x4567);
    assert_eq!(emu.read_mapped_memory(0x1234, 1), vec![0xA5]);
    assert!(emu.typer.is_idle());
    assert!(emu.frame_complete());
}

fn any_tvc_key_pressed(emu: &mut Emu) -> bool {
    let key = &mut emu.tvc_mut().unwrap().bus.key;
    (0..11).any(|row| {
        key.select_row(row);
        key.read_row() != 0xFF
    })
}

#[test]
fn timed_key_press_releases_after_requested_frames() {
    let mut emu = Emu::new(MachineType::standard(false, RomVersion::V1_2, false));

    emu.key_press_frames(49, 2).unwrap();
    assert!(any_tvc_key_pressed(&mut emu));
    assert_eq!(emu.timed_keys.get(&49), Some(&2));

    emu.tick();
    assert!(any_tvc_key_pressed(&mut emu));
    assert_eq!(emu.timed_keys.get(&49), Some(&1));

    emu.tick();
    assert!(!any_tvc_key_pressed(&mut emu));
    assert!(!emu.timed_keys.contains_key(&49));
}

#[test]
fn timed_key_press_rejects_zero_duration_and_unknown_codes() {
    let mut emu = Emu::new(MachineType::standard(false, RomVersion::V1_2, false));

    assert!(emu.key_press_frames(49, 0).is_err());
    assert!(emu.key_press_frames(999, 1).is_err());
    assert!(!any_tvc_key_pressed(&mut emu));
}

#[test]
fn appended_text_follows_queued_text_and_releases_every_key() {
    let mut emu = Emu::new(MachineType::standard(false, RomVersion::V1_2, false));

    // A physical key that cached a mapping must not affect soft-keyboard text.
    emu.key_down(65);
    emu.key_press('a');
    emu.key_up(65);

    emu.type_text("a");
    emu.append_typed_text("A\x08\r");
    assert_eq!(emu.typer.queued(), "aA\x08\r");

    let mut pressed_frames = 0;
    for _ in 0..32 {
        emu.tick();
        if any_tvc_key_pressed(&mut emu) {
            pressed_frames += 1;
        }
    }
    assert!(emu.typer.is_idle());
    assert!(!any_tvc_key_pressed(&mut emu));
    assert_eq!(pressed_frames, 4 * crate::key::TYPED_KEY_HOLD_FRAMES);
}

#[test]
fn typed_text_presses_and_releases_each_tvc_key() {
    let mut emu = Emu::new(MachineType::standard(false, RomVersion::V1_2, false));

    emu.type_text("a\r");
    assert!(!any_tvc_key_pressed(&mut emu));

    emu.tick();
    assert!(any_tvc_key_pressed(&mut emu));

    emu.tick();
    assert!(any_tvc_key_pressed(&mut emu));

    emu.tick();
    assert!(any_tvc_key_pressed(&mut emu));

    emu.tick();
    assert!(!any_tvc_key_pressed(&mut emu));

    emu.tick();
    assert!(!any_tvc_key_pressed(&mut emu));

    emu.tick();
    assert!(any_tvc_key_pressed(&mut emu));

    emu.tick();
    assert!(any_tvc_key_pressed(&mut emu));

    emu.tick();
    assert!(any_tvc_key_pressed(&mut emu));

    emu.tick();
    assert!(!any_tvc_key_pressed(&mut emu));
}

#[test]
fn game_archive_uses_exact_requested_media() {
    let archive = game_archive(&[
        ("OTHER.CAS", b"wrong"),
        ("folder/TARGET.CAS", b"correct"),
        ("disk.dsk", b"disk"),
    ]);

    assert_eq!(
        extract_game_archive_member("TARGET.CAS", &archive).unwrap(),
        b"correct"
    );
    assert_eq!(
        extract_game_archive_member("folder\\target.cas", &archive).unwrap(),
        b"correct"
    );
}

#[test]
fn game_archive_reports_missing_media() {
    let archive = game_archive(&[("OTHER.CAS", b"wrong")]);
    let error = extract_game_archive_member("MISSING.CAS", &archive)
        .unwrap_err()
        .to_string();
    assert!(error.contains("MISSING.CAS"));
}

#[test]
fn recent_media_replaces_same_display_name() {
    let mut emu = Emu::new(MachineType::standard(false, RomVersion::V1_2, false));
    emu.recent_tapes = vec![
        "progs/TVBALL.CAS".to_string(),
        "old-cache/TVBALL.CAS".to_string(),
    ];

    emu.add_recent_tape("rtvc-media/tapes/tvball/TVBALL.CAS".to_string());

    assert_eq!(
        emu.recent_tapes,
        vec!["rtvc-media/tapes/tvball/TVBALL.CAS".to_string()]
    );
}

#[test]
fn recent_tapes_are_filtered_by_system() {
    use crate::emu::is_tape_for_system;
    use crate::machine::System;

    assert!(is_tape_for_system("progs/TVBALL.CAS", System::Tvc));
    assert!(!is_tape_for_system("progs/TVBALL.CAS", System::Cpc));
    assert!(is_tape_for_system("tapes/Manic.TAP", System::Zx82));
    assert!(!is_tape_for_system("tapes/Manic.TAP", System::Cpc));
    assert!(is_tape_for_system("tapes/Laser Squad.cdt", System::Cpc));
    assert!(is_tape_for_system("tapes/Game.tzx", System::Cpc));
    assert!(is_tape_for_system("tapes/Game.tzx", System::Zx82));
    assert!(!is_tape_for_system("tapes/README", System::Zx82));
}

#[test]
fn gamebase_cas_starts_from_clean_boot_and_queues_run() {
    let mut emu = Emu::new(MachineType::standard(false, RomVersion::V2_2, false));
    let cas = small_cas("10 PRINT 1\n");

    emu.start_gamebase_media_bytes("TEST.CAS", &cas).unwrap();

    assert_eq!(
        emu.machine_type,
        MachineType::standard(true, RomVersion::V1_2, true)
    );
    assert!(emu.running);
    assert_eq!(emu.typer.queued(), "RUN\r");
    assert_eq!(emu.loaded_tape.as_deref(), Some("TEST.CAS"));
}

#[test]
fn gamebase_disk_starts_from_clean_boot_and_queues_load() {
    let mut emu = Emu::new(MachineType::standard(false, RomVersion::V2_2, false));
    let disk = vec![0; 368_640];

    emu.start_gamebase_media_bytes("TEST.DSK", &disk).unwrap();

    assert!(emu.running);
    assert_eq!(emu.typer.queued(), "LOAD \"*\"\r");
    assert_eq!(emu.loaded_disk[0].as_deref(), Some("TEST.DSK"));
}

#[test]
fn dirty_file_backed_disk_flushes_to_host_file() {
    let path = std::env::temp_dir().join(format!("rtvc-dirty-disk-{}.dsk", std::process::id()));
    std::fs::write(&path, formatted_disk(DiskGeometry::TVC_360K)).unwrap();

    let mut emu = Emu::new(MachineType::standard(true, RomVersion::V1_2, true));
    emu.load_roms();
    emu.insert_disk_file_path_drive(0, &path).unwrap();

    let fdc = emu
        .tvc_mut()
        .unwrap()
        .bus
        .extensions
        .hbf_mut()
        .unwrap()
        .get_fdc_mut();
    fdc.write(4, 0x01);
    fdc.write(1, 0);
    fdc.write(2, 6);
    fdc.write(0, 0xA0);
    for byte in root_dir_sector_with_file() {
        fdc.write(3, byte);
    }
    assert!(emu.disk_dirty(0));

    assert!(emu.flush_dirty_disk_files().is_empty());
    assert!(!emu.disk_dirty(0));

    let bytes = std::fs::read(&path).unwrap();
    let fs = FileSystem::new(Cursor::new(bytes), FsOptions::new()).unwrap();
    let mut file = fs.root_dir().open_file("FFF.CAS").unwrap();
    let mut contents = Vec::new();
    file.read_to_end(&mut contents).unwrap();
    assert_eq!(contents.len(), 4);

    let _ = std::fs::remove_file(path);
}

#[test]
fn basic_save_writes_file_to_new_disk() {
    let mut emu = Emu::new(MachineType::standard(false, RomVersion::V2_2, false));
    emu.boot_to_prompt(MachineType::from_id(GAMEBASE_MACHINE).unwrap())
        .unwrap();
    emu.insert_empty_disk_drive(0, DiskGeometry::TVC_360K)
        .unwrap();
    emu.queue_typed_text("SAVE \"DW\"\r");
    emu.running = true;

    for _ in 0..1500 {
        emu.tick();
    }

    let bytes = emu.save_disk_bytes(0).unwrap();
    let fs = FileSystem::new(Cursor::new(bytes), FsOptions::new()).unwrap();
    assert!(fs.root_dir().open_file("DW.CAS").is_ok());
}

#[test]
fn new_720k_disk_uses_double_sided_geometry() {
    let mut emu = Emu::new(MachineType::standard(false, RomVersion::V2_2, false));
    emu.boot_to_prompt(MachineType::from_id(GAMEBASE_MACHINE).unwrap())
        .unwrap();
    emu.insert_empty_disk_drive(0, DiskGeometry::TVC_720K)
        .unwrap();

    let bytes = emu.save_disk_bytes(0).unwrap();
    assert_eq!(bytes.len(), DiskGeometry::TVC_720K.bytes);
    assert_eq!(u16::from_le_bytes([bytes[19], bytes[20]]), 1440);
    assert_eq!(bytes[21], 0xf9);
    assert_eq!(u16::from_le_bytes([bytes[24], bytes[25]]), 9);
    assert_eq!(u16::from_le_bytes([bytes[26], bytes[27]]), 2);

    let fs = FileSystem::new(Cursor::new(bytes), FsOptions::new()).unwrap();
    assert!(fs.root_dir().iter().next().is_none());
}

#[test]
fn basic_save_writes_file_to_new_720k_disk() {
    let mut emu = Emu::new(MachineType::standard(false, RomVersion::V2_2, false));
    emu.boot_to_prompt(MachineType::from_id(GAMEBASE_MACHINE).unwrap())
        .unwrap();
    emu.insert_empty_disk_drive(0, DiskGeometry::TVC_720K)
        .unwrap();
    emu.queue_typed_text("SAVE \"DW\"\r");
    emu.running = true;

    for _ in 0..1500 {
        emu.tick();
    }

    let bytes = emu.save_disk_bytes(0).unwrap();
    let fs = FileSystem::new(Cursor::new(bytes), FsOptions::new()).unwrap();
    assert!(fs.root_dir().open_file("DW.CAS").is_ok());
}

fn game_archive(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let cursor = std::io::Cursor::new(Vec::new());
    let mut archive = zip::ZipWriter::new(cursor);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, bytes) in entries {
        archive.start_file(*name, options).unwrap();
        archive.write_all(bytes).unwrap();
    }
    archive.finish().unwrap().into_inner()
}

#[test]
fn dropped_zip_launches_first_cas_or_dsk_member() {
    let zip = game_archive(&[("README.TXT", b"hi"), ("Games/Ball.CAS", &[0x11, 0x22])]);

    let Ok(DroppedMedia::Launch { name, bytes }) = classify_dropped_media("ball.zip", &zip) else {
        panic!("expected launchable media");
    };

    assert_eq!(name, "Ball.CAS");
    assert_eq!(bytes, vec![0x11, 0x22]);
}

#[test]
fn dropped_zip_prefers_snapshot_member() {
    let zip = game_archive(&[("GAME.DSK", &[0; 4]), ("state.rtvcsnap", b"SNAP")]);

    let Ok(DroppedMedia::Snapshot(bytes)) = classify_dropped_media("state.zip", &zip) else {
        panic!("expected snapshot");
    };

    assert_eq!(bytes, b"SNAP");
}

#[test]
fn dropped_files_classify_by_extension() {
    assert!(matches!(
        classify_dropped_media("GAME.dsk", &[1]),
        Ok(DroppedMedia::Launch { .. })
    ));
    assert!(matches!(
        classify_dropped_media("game.z80", &[1]),
        Ok(DroppedMedia::Z80(_))
    ));
    assert!(classify_dropped_media("notes.txt", &[1]).is_err());
    assert!(classify_dropped_media("empty.zip", &game_archive(&[("a.txt", b"")])).is_err());
}

#[test]
fn dropped_files_without_extension_classify_by_content() {
    let mut cas = vec![0; 27_745];
    cas[0] = 0x11;
    cas[2..4].copy_from_slice(&216u16.to_le_bytes());
    cas[4] = 97;
    let Ok(DroppedMedia::Launch { name, .. }) = classify_dropped_media("dust-off-tvc-cas", &cas)
    else {
        panic!("expected a CAS launch");
    };
    assert_eq!(name, "dust-off-tvc-cas.cas");

    let Ok(DroppedMedia::Launch { name, .. }) =
        classify_dropped_media("disk", &vec![0; 720 * 1024])
    else {
        panic!("expected a DSK launch");
    };
    assert_eq!(name, "disk.dsk");

    let zip = game_archive(&[("GAME.CAS", &cas)]);
    let Ok(DroppedMedia::Launch { name, .. }) = classify_dropped_media("download", &zip) else {
        panic!("expected the ZIP's CAS");
    };
    assert_eq!(name, "GAME.CAS");

    // Padding past the header's size is accepted, as in TVBALL.CAS.
    let mut padded = cas.clone();
    padded.resize(27_745 + 95, 0);
    assert!(matches!(
        classify_dropped_media("padded", &padded),
        Ok(DroppedMedia::Launch { .. })
    ));
    // A CAS whose header size does not match is not guessed.
    assert!(classify_dropped_media("broken", &cas[..1000]).is_err());
    // Named files keep extension-based typing.
    assert!(classify_dropped_media("notes.txt", &cas).is_err());
}

#[test]
fn dropped_cas_bytes_boot_vtdos_and_queue_run() {
    let mut emu = Emu::new(MachineType::standard(false, RomVersion::V2_2, false));
    let mut cas = vec![0; 145];
    cas[0] = 0x11;
    let zip = game_archive(&[("GAME.CAS", &cas)]);

    let Ok(DroppedMedia::Launch { name, bytes }) = classify_dropped_media("game.zip", &zip) else {
        panic!("expected launchable media");
    };
    emu.start_gamebase_media_bytes(&name, &bytes).unwrap();

    assert_eq!(
        emu.machine_type,
        MachineType::standard(true, RomVersion::V1_2, true)
    );
    assert_eq!(emu.typer.queued(), "RUN\r");
}

#[test]
fn load_tape_snapshot_restores_selection_and_can_play() {
    let snapshot_path = std::path::Path::new("snapshots/load_tape.rtvcsnap.zip");
    if !snapshot_path.exists() {
        return;
    }
    let snapshot_data = unzip_snapshot(&std::fs::read(snapshot_path).unwrap()).unwrap();
    if snapshot::read_file(&snapshot_data).is_err() {
        return;
    }

    let mut emu = Emu::new(MachineType::standard(true, RomVersion::V1_2, true));
    emu.load_snapshot_file(snapshot_path).unwrap();
    assert_eq!(
        emu.progs
            .get(emu.selected_prog)
            .map(|entry| entry.file_name.as_str()),
        Some("TVBALL.CAS")
    );

    assert!(emu.tvc().unwrap().bus.tape_motor_on());
    emu.play_tape();
    assert!(emu.tvc().unwrap().bus.tape_play_active());
    for _ in 0..60 {
        emu.tvc_mut().unwrap().run_for_a_frame();
    }
    assert!(
        emu.tape_player().unwrap().position() > 0,
        "the motor plays the tape"
    );
}

#[test]
fn z80_state_switches_system_and_exposes_mapped_debug_memory() {
    let mut snapshot = vec![0; 30 + 0xC000];
    snapshot[6..8].copy_from_slice(&0x1234u16.to_le_bytes());
    snapshot[30 + 0x4000] = 0xA5;

    let mut emu = Emu::new(MachineType::standard(false, RomVersion::V1_2, false));
    emu.load_z80_bytes(&snapshot).unwrap();

    assert_eq!(emu.system(), System::Zx82);
    assert_eq!(emu.z80_state().get_reg16(11), 0x1234);
    assert_eq!(emu.read_mapped_memory(0x8000, 1), vec![0xA5]);

    emu.write_mapped_memory(0x8000, &[0x5A]);
    assert_eq!(emu.read_mapped_memory(0x8000, 1), vec![0x5A]);
}

#[test]
fn zx82_switch_and_state_load_preserve_running_state() {
    let machine_type = MachineType::standard(false, RomVersion::V1_2, false);
    let mut snapshot = vec![0; 30 + 0xC000];
    snapshot[6..8].copy_from_slice(&0x1234u16.to_le_bytes());

    let mut running = Emu::new(machine_type);
    running.switch_to_zx82().unwrap();
    assert!(running.running);
    running.load_z80_bytes(&snapshot).unwrap();
    assert!(running.running);

    let mut paused = Emu::new(machine_type);
    paused.running = false;
    paused.switch_to_zx82().unwrap();
    assert!(!paused.running);
    paused.load_z80_bytes(&snapshot).unwrap();
    assert!(!paused.running);
}

#[test]
fn machine_ids_round_trip_presets_and_custom_mixes() {
    for machine in MachineType::all_types() {
        assert_eq!(MachineType::from_id(&machine.id()), Some(machine));
        assert!(machine.preset_label().is_some());
    }
    assert_eq!(
        MachineType::from_id("64k-plus-1.2-vtdos"),
        Some(MachineType::standard(true, RomVersion::V1_2, true))
    );
    let custom = MachineType::standard(false, RomVersion::V1_2, false)
        .with_slot(1, Some(ExpansionCard::VtDos12))
        .with_cart("pack_man");
    assert_eq!(custom.id(), "64k,tvc12,ex1:vtdos12,cart:pack_man");
    assert_eq!(MachineType::from_id(&custom.id()), Some(custom));
    assert!(custom.preset_label().is_none());
    assert!(MachineType::from_id("64kplus,tvc12,ex1:vtdos12,ex1:hostfile").is_none());
    assert!(MachineType::from_id("64kplus,tvc12,ex1:floppy").is_none());
    assert!(MachineType::from_id("64k,tvc12,ex4:vtdos12").is_none());
    assert!(MachineType::from_id("64kplus,tvc13").is_none());
    assert!(MachineType::from_id("64kplus").is_none());
    // The +-separated ids written up to 0.8.11 still load.
    assert_eq!(
        MachineType::from_id("64k+tvc12+ex0:vtdos12"),
        Some(MachineType::standard(true, RomVersion::V1_2, true))
    );
    assert_eq!(
        MachineType::from_id("64ktvc12+ex1:vtdos12+cart:pack_man"),
        Some(custom)
    );
    assert_eq!(
        MachineType::from_id("64k,tvc12,cart:vtdos12")
            .and_then(|machine| machine.cart)
            .map(|cart| cart.as_str().to_string()),
        Some("VT-DOS12-CART".to_string())
    );
}

#[test]
fn machine_ids_and_emut_round_trip_multiple_cards() {
    let machine = MachineType::standard(true, RomVersion::V1_2, true)
        .with_slot(1, Some(ExpansionCard::VtDos12))
        .with_slot(3, Some(ExpansionCard::HostFile));
    assert_eq!(
        machine.id(),
        "64kplus,tvc12,ex0:vtdos12,ex1:vtdos12,ex3:hostfile"
    );
    assert_eq!(MachineType::from_id(&machine.id()), Some(machine));
    assert_eq!(machine.slots_with(ExpansionCard::VtDos12), vec![0, 1]);
    assert!(machine.preset_label().is_none());
    let chunk = machine.write_snapshot_chunk();
    assert_eq!(chunk[2], 1);
    assert_eq!(&chunk[chunk.len() - 4..], &[1, 1, 0, 2]);
    assert_eq!(MachineType::from_snapshot_chunk(&chunk).unwrap(), machine);

    let host_only = MachineType::standard(true, RomVersion::V2_2, false)
        .with_slot(0, Some(ExpansionCard::HostFile));
    let chunk = host_only.write_snapshot_chunk();
    assert_eq!(chunk[2], 0);
    assert_eq!(MachineType::from_snapshot_chunk(&chunk).unwrap(), host_only);
    assert!(MachineType::from_snapshot_chunk(&[1, 0, 0, 2, 0, 3, 0, 0, 0]).is_err());
}

#[test]
fn two_hbf_cards_get_separate_disk_units() {
    let machine = MachineType::standard(true, RomVersion::V1_2, true)
        .with_slot(2, Some(ExpansionCard::VtDos12));
    let mut emu = Emu::new(machine);
    emu.load_roms();
    assert_eq!(emu.disk_unit_count(), 4);
    assert_eq!(emu.disk_unit_target(3), Some((2, 1)));
    assert_eq!(emu.disk_unit_label(2), "ex2 A:");
    let disk = formatted_disk(DiskGeometry::TVC_360K);
    emu.insert_disk_bytes_drive(2, "second.dsk", &disk).unwrap();
    assert_eq!(emu.save_disk_bytes(2).unwrap(), disk);
    assert!(emu.save_disk_bytes(0).is_none());

    let snapshot = emu.save_snapshot();
    let state = Emu::read_emu_snapshot_state(&snapshot).unwrap();
    assert_eq!(
        state.loaded_disk_file_names[2].as_deref(),
        Some("second.dsk")
    );
    assert_eq!(state.machine_type, Some(machine));
}

fn host_file_emu(name: &str, hbf_slot0: bool) -> (Box<Emu>, PathBuf) {
    let dir = std::env::temp_dir().join(format!("rtvc-hostcard-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let machine = MachineType::standard(true, RomVersion::V1_2, hbf_slot0)
        .with_slot(1, Some(ExpansionCard::HostFile));
    let mut emu = Box::new(Emu::new(machine));
    emu.set_host_file_dir(dir.clone());
    emu.set_fast_boot(true);
    emu.load_roms();
    emu.running = true;
    (emu, dir)
}

fn run_frames(emu: &mut Emu, frames: usize) {
    for _ in 0..frames {
        emu.tick();
    }
}

#[test]
fn host_file_card_is_registered_as_file_device_at_boot() {
    for hbf_slot0 in [false, true] {
        let (mut emu, dir) = host_file_emu(&format!("boot{hbf_slot0}"), hbf_slot0);
        run_frames(&mut emu, if hbf_slot0 { 700 } else { 300 });
        assert_eq!(
            emu.read_raw_bank("u0", 0x0070, 5).unwrap(),
            b"\x04FILE",
            "hbf in slot 0: {hbf_slot0}"
        );
        // INIT routes channel 5 to the card in slot 1.
        assert_eq!(emu.read_raw_bank("u0", 0x0B05, 1).unwrap(), vec![0x81]);
        assert_eq!(emu.read_raw_bank("u0", 0x0B0D, 1).unwrap(), vec![0x81]);
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn basic_save_and_load_go_through_the_host_file_card() {
    let (mut emu, dir) = host_file_emu("saveload", false);
    run_frames(&mut emu, 300);
    emu.type_text("10 PRINT 42\r");
    run_frames(&mut emu, 100);
    emu.type_text("SAVE \"HELLO\"\r");
    run_frames(&mut emu, 200);

    let saved = std::fs::read(dir.join("hello.cas")).expect("SAVE created hello.cas");
    let (file_type, stream) = crate::cas::decode_cas_container(&saved).unwrap();
    assert_eq!(file_type, crate::cas::TVC_CAS_TYPE_UNBUFFERED);
    let payload = &saved[crate::cas::TVC_CAS_HEADER_LEN..];
    assert!(stream.len() > 16 && payload.contains(&0x0A));
    assert!(
        crate::tvc_tape::TvcTapeFile::from_cas("hello.cas", &saved).is_ok(),
        "saved file is not a valid tape image"
    );

    let program = emu.read_raw_bank("u0", 0x19EF, payload.len()).unwrap();
    assert_eq!(program, payload);

    emu.type_text("NEW\r");
    run_frames(&mut emu, 100);
    assert_ne!(
        emu.read_raw_bank("u0", 0x19EF, payload.len()).unwrap(),
        payload
    );
    emu.type_text("LOAD \"HELLO\"\r");
    run_frames(&mut emu, 200);
    assert_eq!(
        emu.read_raw_bank("u0", 0x19EF, payload.len()).unwrap(),
        payload
    );

    emu.type_text("NEW\r");
    run_frames(&mut emu, 100);
    assert!(emu.tvc_mut().unwrap().load_cas(&saved));
    assert_eq!(
        emu.read_raw_bank("u0", 0x19EF, payload.len()).unwrap(),
        payload
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn existing_cas_program_loads_through_the_host_file_card() {
    let (mut emu, dir) = host_file_emu("tvball", false);
    let cas = std::fs::read("progs/TVBALL.CAS").unwrap();
    std::fs::write(dir.join("TVBALL.CAS"), &cas).unwrap();
    run_frames(&mut emu, 300);
    emu.type_text("LOAD \"tvball\"\r");
    run_frames(&mut emu, 300);
    let (_, stream) = crate::cas::decode_cas_container(&cas).unwrap();
    // TVBALL autostarts and rewrites later lines, so compare only the first line.
    let payload = &stream[16..32];
    assert_eq!(
        emu.read_raw_bank("u0", 0x19EF, payload.len()).unwrap(),
        payload
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn relocating_asm_cas_runs_at_its_org() {
    let source =
        "ORG A000H\nSTART: LD (SPSAVE),SP\nLD A,5AH\nLD (MARK),A\nRET\nSPSAVE: DW 0\nMARK: DB 0\n";
    let program = crate::asm::assemble_program(source, 0).unwrap();
    let payload = crate::asm::tvc_cas_payload(&program, None).unwrap();
    let cas = crate::cas::encode_tvc_cas(&payload, crate::cas::TVC_CAS_TYPE_BASIC, 0xFF, 0x19EF);
    let (mut emu, dir) = host_file_emu("reloc", false);
    std::fs::write(dir.join("RELOC.CAS"), &cas).unwrap();
    run_frames(&mut emu, 300);
    emu.type_text("LOAD \"reloc\"\r");
    run_frames(&mut emu, 300);
    // Autostart runs the BASIC line, whose USR call copies and enters the code.
    let code = &program.segments[0].bytes;
    let copied = emu.read_raw_bank("u2", 0x2000, code.len()).unwrap();
    assert_eq!(&copied[..10], &code[..10], "program copied to A000H");
    assert_eq!(copied[12], 0x5A, "program ran");
    let sp = u16::from_le_bytes([copied[10], copied[11]]);
    // The BASIC stack sits below the program text, so a copy anywhere from
    // the stub's end to BFFFH leaves it intact.
    assert!(sp < 0x19EF, "SP during USR is {sp:04X}H");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn vt_dos_system_disk_lists_a_directory() {
    let mut emu =
        Emu::new(MachineType::standard(true, RomVersion::V2_2, true).with_cart("VT-DOS12-CART"));
    emu.set_fast_boot(true);
    emu.load_roms();
    emu.insert_disk_file_path(std::path::Path::new("progs/VTDOS-SYSTEM.DSK"))
        .unwrap();
    emu.running = true;
    for _ in 0..700 {
        emu.tick();
    }
    emu.type_text("DIR\r");
    for _ in 0..250 {
        emu.tick();
    }
    let colored = emu
        .framebuffer()
        .pixels
        .iter()
        .filter(|px| *px & 0x00ff_ffff != 0)
        .count();
    assert!(
        colored > 2_000,
        "vt-dos did not list the system disk, pc={:04X}, colored={colored}",
        emu.z80_state().pc
    );
}

#[test]
fn pack_man_cart_autostarts_into_ram() {
    let mut emu =
        Emu::new(MachineType::standard(false, RomVersion::V1_2, false).with_cart("pack_man"));
    emu.set_fast_boot(true);
    emu.load_roms();
    assert_eq!(emu.read_raw_bank("cart", 0, 4).unwrap(), b"MOPS");

    let cart = std::fs::read("roms/pack_man.crt").unwrap();
    for _ in 0..4000 {
        emu.tvc_mut().unwrap().run_for_a_frame();
        if (0x2000..0x4000).contains(&emu.z80_state().pc) {
            // The cart copies itself to 0x2000 and then runs. One frame of that
            // code rewrites the loader, so compare a later slice of the image.
            let copied = emu.read_raw_bank("u0", 0x2100, 32).unwrap();
            assert_eq!(copied, cart[0x500..0x520]);
            return;
        }
    }
    panic!("pack_man did not reach RAM, pc={:04X}", emu.z80_state().pc);
}

#[test]
fn legacy_three_byte_machine_chunk_is_slot0_without_cart() {
    let machine = MachineType::from_snapshot_chunk(&[1, 0, 1]).unwrap();
    assert_eq!(machine, MachineType::standard(true, RomVersion::V1_2, true));
}

#[test]
fn custom_machine_snapshot_keeps_cart_and_hbf_slot() {
    let machine = MachineType::standard(false, RomVersion::V1_2, false)
        .with_slot(1, Some(ExpansionCard::VtDos12))
        .with_cart("VT-DOS12-CART");
    let mut emu = Emu::new(machine);
    emu.load_roms();
    assert!(emu.roms_loaded);
    assert!(emu.tvc().unwrap().card_kind(0).is_none());
    assert!(emu.tvc().unwrap().hbf_slots() == vec![1]);
    let cart = std::fs::read("roms/VT-DOS12-CART.crt").unwrap();
    assert_eq!(emu.read_raw_bank("cart", 0, 16).unwrap(), cart[..16]);

    let snapshot = emu.save_snapshot();
    let mut restored = Emu::new(MachineType::standard(true, RomVersion::V2_2, true));
    restored.load_snapshot(&snapshot).unwrap();
    assert_eq!(restored.machine_type, machine);
    assert!(restored.tvc().unwrap().card_kind(0).is_none());
    assert!(restored.tvc().unwrap().hbf_slots() == vec![1]);
    assert_eq!(restored.read_raw_bank("cart", 0, 16).unwrap(), cart[..16]);

    let disk = formatted_disk(DiskGeometry::TVC_360K);
    restored.insert_disk_bytes("slot1.dsk", &disk).unwrap();
    assert_eq!(restored.save_disk_bytes(0).unwrap(), disk);
}

#[test]
fn zx82_and_cpc_snapshots_reopen_on_their_machine() {
    let machine_type = MachineType::standard(false, RomVersion::V1_2, false);
    let mut source = Emu::new(machine_type);
    let mut target = Emu::new(machine_type);
    for switch in [Emu::switch_to_zx82, Emu::switch_to_cpc] {
        if switch(&mut source).is_err() {
            continue; // ROMs not present
        }
        for _ in 0..20 {
            source.tick();
        }
        source.write_mapped_memory(0x8000, &[0xA5]);
        let data = source.save_snapshot();
        target.load_snapshot(&data).unwrap();
        assert_eq!(target.system(), source.system());
        assert_eq!(target.z80_state(), source.z80_state());
        assert_eq!(target.read_mapped_memory(0x8000, 1), vec![0xA5]);
    }

    // TVC snapshots still carry no system chunk and load as TVC.
    let tvc = Emu::new(machine_type).save_snapshot();
    let chunks = crate::snapshot::read_file(&tvc).unwrap();
    assert_eq!(crate::snapshot::system_tag(&chunks), None);
    target.load_snapshot(&tvc).unwrap();
    assert_eq!(target.system(), System::Tvc);
}

#[test]
fn prog_entries_classify_bundled_media_including_zip_contents() {
    let mut zip_bytes = Vec::new();
    {
        let mut writer = zip::ZipWriter::new(Cursor::new(&mut zip_bytes));
        writer
            .start_file("game/GAME.DSK", zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut writer, b"disk").unwrap();
        writer.finish().unwrap();
    }
    let progs = prog_entries([
        ("lasersqd_tvc.zip".to_string(), zip_bytes.as_slice()),
        ("TVBALL.CAS".to_string(), &[][..]),
        ("notes.txt".to_string(), &[][..]),
    ]);
    let summary: Vec<_> = progs
        .iter()
        .map(|p| (p.name.as_str(), p.file_name.as_str(), p.is_cas, p.is_disk))
        .collect();
    assert_eq!(
        summary,
        [
            ("TVBALL", "TVBALL.CAS", true, false),
            ("lasersqd_tvc", "lasersqd_tvc.zip", false, true),
        ]
    );
}

#[test]
fn host_file_card_serves_the_host_folder() {
    let root = std::env::temp_dir().join(format!("rtvc-hostcard-folder-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let machine = MachineType::standard(true, RomVersion::V1_2, false)
        .with_slot(1, Some(ExpansionCard::HostFile));
    let mut emu = Box::new(Emu::new(machine));
    emu.set_root_dir(root.clone());
    emu.set_host_folder("games/x".to_string());
    assert_eq!(emu.host_folder_dir(), root.join("games/x"));
    emu.set_fast_boot(true);
    emu.load_roms();
    emu.running = true;
    run_frames(&mut emu, 300);
    emu.type_text("10 PRINT 42\r");
    run_frames(&mut emu, 100);
    emu.type_text("SAVE \"B:TWO\"\r");
    run_frames(&mut emu, 200);
    assert!(
        root.join("games/x/two.cas").is_file(),
        "a drive prefix is dropped"
    );

    emu.type_text("NEW\r");
    run_frames(&mut emu, 100);
    emu.type_text("LOAD \"TWO\"\r");
    run_frames(&mut emu, 200);
    let saved = std::fs::read(root.join("games/x/two.cas")).unwrap();
    let payload = &saved[crate::cas::TVC_CAS_HEADER_LEN..];
    assert_eq!(
        emu.read_raw_bank("u0", 0x19EF, payload.len()).unwrap(),
        payload
    );
    assert_eq!(emu.host_folder_root_path().as_deref(), Some("games/x"));
    emu.set_host_file_dir(root.join("A"));
    assert_eq!(emu.host_folder_root_path().as_deref(), Some("A"));
    emu.set_host_file_dir(std::env::temp_dir());
    assert_eq!(emu.host_folder_root_path(), None);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn dev_boot_runs_basic_with_the_host_folder() {
    let root = std::env::temp_dir().join(format!("rtvc-devboot-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut emu = Box::new(Emu::new(MachineType::standard(
        false,
        RomVersion::V2_2,
        false,
    )));
    emu.set_root_dir(root.clone());
    emu.set_host_folder("work".to_string());
    emu.load_dev_boot().unwrap();
    assert_eq!(emu.machine_type.id(), DEV_BOOT_MACHINE);
    assert!(!emu.running);

    // Typed straight away: the boot stops at the BASIC prompt.
    emu.type_text("10 PRINT 42\rSAVE \"DEV\"\r");
    emu.running = true;
    run_frames(&mut emu, 200);
    let saved = std::fs::read(root.join("work/dev.cas")).unwrap();
    let payload = &saved[crate::cas::TVC_CAS_HEADER_LEN..];
    assert_eq!(
        payload[1..3],
        [10, 0],
        "line 10 was typed whole: no keys were lost"
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn run_program_starts_basic_and_asm_builds_from_the_dev_boot() {
    let files = crate::files::MemoryRoot::new();
    let mut emu = Box::new(Emu::new(MachineType::standard(
        false,
        RomVersion::V2_2,
        false,
    )));
    emu.set_root_dir(std::env::temp_dir().join(format!("rtvc-run-{}", std::process::id())));

    let basic = crate::studio::build(&files, "A/poke.bas", "10 POKE 12288,77\n").unwrap();
    emu.run_program("poke.cas", &basic.cas, Some(dev_machine()))
        .unwrap();
    assert_eq!(emu.machine_type.id(), DEV_BOOT_MACHINE);
    run_frames(&mut emu, 150);
    assert_eq!(emu.read_raw_bank("u0", 0x3000, 1).unwrap(), [77]);

    let asm = "  ORG 4000H\n  LD A,99\n  LD (3001H),A\n  RET\n";
    let asm = crate::studio::build(&files, "A/poke.asm", asm).unwrap();
    emu.run_program("poke.cas", &asm.cas, None).unwrap();
    run_frames(&mut emu, 150);
    assert_eq!(emu.read_raw_bank("u0", 0x3000, 2).unwrap(), [77, 99]);

    emu.run_program("poke.cas", &basic.cas, Some(dev_machine()))
        .unwrap();
    run_frames(&mut emu, 150);
    assert_eq!(
        emu.read_raw_bank("u0", 0x3001, 1).unwrap(),
        [0],
        "Run resets to the dev boot"
    );
}

#[test]
fn hungarian_letters_reach_basic_12_with_their_tvc_codes() {
    // Accented letters fold to 00H-08H outside strings, as the ROM tokenizer
    // does, so names ignore their case; strings keep the 80H-88H and
    // 90H-98H codes. A name cannot start with one.
    let files = crate::files::MemoryRoot::new();
    let mut emu = Box::new(Emu::new(MachineType::standard(
        false,
        RomVersion::V2_2,
        false,
    )));
    emu.set_root_dir(std::env::temp_dir().join(format!("rtvc-hu-{}", std::process::id())));
    let source = "10 VÍZű=77:VÍZÉ=5:POKE 12288,víZŰ\n\
                  20 A$=\"ő\":B$=\"Ű\":POKE 12289,ORD(A$):POKE 12290,ORD(B$)\n";
    let basic = crate::studio::build(&files, "A/hu.bas", source).unwrap();
    emu.run_program("hu.cas", &basic.cas, Some(dev_machine()))
        .unwrap();
    run_frames(&mut emu, 150);
    assert_eq!(
        emu.read_raw_bank("u0", 0x3000, 3).unwrap(),
        [77, 0x95, 0x88]
    );
}

fn boot_warp_emu(id: &str, fast_boot: bool) -> Box<Emu> {
    let machine = MachineType::from_id(id).expect("machine id");
    let mut emu = Box::new(Emu::new(machine));
    emu.set_root_dir(std::env::temp_dir().join("rtvc-boot-warp-test"));
    emu.set_fast_boot(fast_boot);
    emu.load_roms();
    emu.running = true;
    emu
}

/// Whether the TVC is idling in the BASIC keyboard wait loop. A frame can end
/// at the same raster every time, inside the interrupt handler, so this steps
/// a few hundred instructions instead of checking the PC once.
fn idles_at_prompt(emu: &mut Emu) -> bool {
    let tvc = emu.tvc_mut().unwrap();
    (0..500).any(|_| {
        tvc.debug_step_instruction();
        tvc.at_keyboard_wait()
    })
}

/// Ticks while the boot warps; returns the frames it took.
fn warp_boot(emu: &mut Emu) -> u32 {
    let mut frames = 0;
    while emu.warp_active() {
        assert!(frames < BOOT_WARP_MAX_FRAMES, "boot warp did not end");
        emu.tick();
        frames += 1;
    }
    frames
}

#[test]
fn fast_boot_warps_to_the_prompt() {
    for id in [
        "64kplus,tvc12",
        "64kplus,tvc22",
        "64kplus,tvc12,ex1:vtdos12,ex2:hostfile",
    ] {
        let mut emu = boot_warp_emu(id, true);
        assert!(emu.boot_warping(), "{id}: power-on starts the warp");
        let frames = warp_boot(&mut emu);
        assert!(frames < 100, "{id}: warp took {frames} frames");
        assert!(idles_at_prompt(&mut emu), "{id}: ended at the prompt");

        // One reset boots warm: not warped, so the ROM's half-second window
        // for a second RESET stays. That second reset boots cold and warps.
        emu.reset();
        assert!(!emu.boot_warping(), "{id}: a warm reset does not warp");
        for _ in 0..5 {
            emu.tick();
        }
        emu.reset();
        assert!(emu.boot_warping(), "{id}: the second reset warps");
        warp_boot(&mut emu);
        assert!(
            idles_at_prompt(&mut emu),
            "{id}: prompt after the cold reset"
        );
    }
}

#[test]
fn slow_boot_does_not_warp() {
    let mut emu = boot_warp_emu("64kplus,tvc12", false);
    assert!(!emu.boot_warping());
    assert!(!emu.warp_active());
    emu.reset();
    assert!(!emu.boot_warping());
}

#[test]
fn fast_boot_does_not_warp_with_a_cart() {
    // A crt in the cartridge socket can take over from the ROM boot
    // (pack_man never reaches BASIC), so no crt warps, including the
    // cartridge image of VT-DOS. VT-DOS on an expansion card does warp.
    for id in [
        "64kplus,tvc12,cart:pack_man",
        "64kplus,tvc12,cart:VT-DOS12-CART",
    ] {
        let mut emu = boot_warp_emu(id, true);
        assert!(!emu.boot_warping(), "{id}: power-on");
        emu.reset();
        assert!(!emu.boot_warping(), "{id}: reset");
    }
}

#[test]
fn double_reset_still_boots_cold_with_fast_boot() {
    let mut emu = boot_warp_emu("64kplus,tvc12", true);
    warp_boot(&mut emu);
    for _ in 0..20 {
        emu.tick();
    }
    emu.write_raw_bank("u0", 0x3000, b"KEEP").unwrap();

    // A single reset is warm: RAM is kept.
    emu.reset();
    for _ in 0..200 {
        emu.tick();
    }
    assert!(idles_at_prompt(&mut emu));
    assert_eq!(emu.read_raw_bank("u0", 0x3000, 4).unwrap(), b"KEEP");

    // Two quick resets: the second finds WARM_FLAG set and boots cold.
    emu.reset();
    for _ in 0..5 {
        emu.tick();
    }
    emu.reset();
    assert!(emu.boot_warping());
    warp_boot(&mut emu);
    assert_eq!(emu.read_raw_bank("u0", 0x3000, 4).unwrap(), [0; 4]);
}

#[test]
fn snapshot_load_ends_boot_warp() {
    let mut emu = boot_warp_emu("64kplus,tvc12", true);
    warp_boot(&mut emu);
    let snapshot = emu.save_snapshot();
    emu.reset();
    emu.tick();
    emu.reset();
    assert!(emu.boot_warping());
    emu.load_snapshot(&snapshot).expect("snapshot loads");
    assert!(!emu.boot_warping());
}

#[test]
fn active_device_follows_card_init_and_pokes() {
    use crate::devices::{ActiveDevice, Device};
    for (id, expected) in [
        ("64kplus,tvc12", Device::Tape),
        ("64kplus,tvc22", Device::Tape),
        ("64kplus,tvc12,ex1:vtdos12", Device::Card(1)),
        ("64kplus,tvc12,ex1:vtdos12,ex2:hostfile", Device::Card(2)),
    ] {
        let mut emu = boot_warp_emu(id, true);
        assert_eq!(
            emu.active_device(),
            ActiveDevice::Unknown,
            "{id}: before boot"
        );
        assert!(
            emu.set_active_device(Device::Tape).is_err(),
            "{id}: refused during boot"
        );
        warp_boot(&mut emu);
        assert_eq!(emu.active_device(), ActiveDevice::Single(expected), "{id}");
    }

    let mut emu = boot_warp_emu("64kplus,tvc12,ex1:vtdos12", true);
    warp_boot(&mut emu);
    emu.write_raw_bank("u0", crate::devices::INPUT_SELECTOR, &[0x05]);
    assert_eq!(
        emu.active_device(),
        ActiveDevice::Mixed {
            input: Device::Tape,
            output: Device::Card(1)
        },
        "POKE 2821,5"
    );
    emu.set_active_device(Device::Tape).unwrap();
    assert_eq!(emu.active_device(), ActiveDevice::Single(Device::Tape));
    assert!(
        emu.set_active_device(Device::Card(3)).is_err(),
        "empty slot"
    );
    emu.set_active_device(Device::Card(1)).unwrap();
    assert_eq!(emu.active_device(), ActiveDevice::Single(Device::Card(1)));
}

#[test]
fn save_goes_to_the_chosen_device() {
    use crate::devices::Device;
    let dir = std::env::temp_dir().join(format!("rtvc-save-device-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let machine = MachineType::from_id("64kplus,tvc12,ex1:vtdos12,ex2:hostfile").unwrap();
    let mut emu = Box::new(Emu::new(machine));
    emu.set_host_file_dir(dir.clone());
    emu.set_fast_boot(true);
    emu.load_roms();
    emu.running = true;
    warp_boot(&mut emu);
    emu.insert_empty_disk_drive(0, DiskGeometry::TVC_360K)
        .unwrap();
    emu.type_text("10 PRINT 42\r");
    run_frames(&mut emu, 100);

    emu.set_active_device(Device::Card(1)).unwrap();
    emu.type_text("SAVE \"DSK\"\r");
    run_frames(&mut emu, 300);
    let bytes = emu.save_disk_bytes(0).unwrap();
    let fs = FileSystem::new(Cursor::new(bytes), FsOptions::new()).unwrap();
    assert!(fs.root_dir().open_file("DSK.CAS").is_ok(), "VT-DOS disk");
    drop(fs);

    emu.set_active_device(Device::Card(2)).unwrap();
    emu.type_text("SAVE \"HOST\"\r");
    run_frames(&mut emu, 200);
    assert!(dir.join("host.cas").exists(), "host folder");

    emu.set_active_device(Device::Tape).unwrap();
    assert!(!emu.tvc().unwrap().bus.tape_motor_on());
    emu.type_text("SAVE \"TAPE\"\r");
    run_frames(&mut emu, 100);
    assert!(
        emu.tvc().unwrap().bus.tape_motor_on(),
        "the cassette motor runs"
    );
    assert!(!dir.join("tape.cas").exists());

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn boot_default_device_is_set_after_each_reset() {
    use crate::devices::{ActiveDevice, Device};
    // Ticks until `expected` is active; the frames it took, if it got there.
    fn frames_until(emu: &mut Emu, expected: Device) -> Option<u32> {
        (0..BOOT_WARP_MAX_FRAMES).find(|_| {
            emu.tick();
            emu.active_device() == ActiveDevice::Single(expected)
        })
    }
    let mut emu = boot_warp_emu("64kplus,tvc12,ex1:vtdos12,ex2:hostfile", true);
    warp_boot(&mut emu);
    // Auto: the card init decides, so the host folder in ex2 wins.
    assert_eq!(emu.active_device(), ActiveDevice::Single(Device::Card(2)));

    // Cold resets with fast boot, then warm resets with and without it.
    for (fast_boot, resets) in [(true, 2), (true, 1), (false, 1)] {
        emu.set_fast_boot(fast_boot);
        for default in [Device::Tape, Device::Card(1)] {
            emu.set_default_device(Some(default));
            for _ in 0..resets {
                emu.reset();
                emu.tick();
            }
            let frames = frames_until(&mut emu, default);
            assert!(
                frames.is_some(),
                "{default:?}, fast boot {fast_boot}, resets {resets}"
            );
            run_frames(&mut emu, 300);
            assert!(idles_at_prompt(&mut emu));
            assert_eq!(
                emu.active_device(),
                ActiveDevice::Single(default),
                "it stays"
            );
        }
    }

    // Back to auto: the card init's choice stays.
    emu.set_default_device(None);
    emu.reset();
    assert!(frames_until(&mut emu, Device::Card(2)).is_some());
}

#[test]
fn project_asm_starter_runs_and_returns_to_basic() {
    use crate::project::{Project, Starter};
    let store = crate::files::MemoryRoot::new();
    let project = Project::create(&store, "", "Hello", Starter::Asm).unwrap();
    let entry = project.entry_path().unwrap();
    let source = String::from_utf8(store.read(&entry).unwrap()).unwrap();
    let output = crate::studio::build(&store, &entry, &source).unwrap();
    let mut emu = Box::new(Emu::new(MachineType::standard(
        false,
        RomVersion::V1_2,
        false,
    )));
    emu.run_program("main.cas", &output.cas, Some(dev_machine()))
        .unwrap();
    run_frames(&mut emu, 200);
    assert!(idles_at_prompt(&mut emu), "back at the BASIC prompt");
}

fn dev_machine() -> MachineType {
    MachineType::from_id(DEV_BOOT_MACHINE).unwrap()
}

#[test]
fn run_on_the_same_machine_keeps_the_disk() {
    let machine = MachineType::from_id(GAMEBASE_MACHINE).unwrap();
    let mut emu = Box::new(Emu::new(MachineType::standard(
        false,
        RomVersion::V1_2,
        false,
    )));
    emu.boot_to_prompt(machine).unwrap();
    emu.insert_empty_disk_drive(0, DiskGeometry::TVC_360K)
        .unwrap();
    emu.write_raw_bank("u0", 0x3000, b"OLD").unwrap();
    let basic = crate::studio::build(
        &crate::files::MemoryRoot::new(),
        "x.bas",
        "10 SAVE \"KEPT\"\n",
    )
    .unwrap();
    emu.run_program("x.cas", &basic.cas, Some(machine)).unwrap();
    assert_ne!(
        emu.read_raw_bank("u0", 0x3000, 3).unwrap(),
        b"OLD",
        "a cold boot clears RAM"
    );
    run_frames(&mut emu, 400);
    let bytes = emu.save_disk_bytes(0).expect("the disk is still inserted");
    let fs = FileSystem::new(Cursor::new(bytes), FsOptions::new()).unwrap();
    assert!(
        fs.root_dir().open_file("KEPT.CAS").is_ok(),
        "the program saved to it"
    );
}

#[test]
fn run_from_the_host_folder_loads_then_runs() {
    let root = std::env::temp_dir().join(format!("rtvc-runload-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("p")).unwrap();
    // Long enough that the load takes a while; RUN must wait for it.
    let mut source = String::new();
    for line in 1..=60 {
        source.push_str(&format!("{} REM {}\n", line * 10, "X".repeat(60)));
    }
    source.push_str("1000 POKE 12288,123\n");
    let output =
        crate::studio::build(&crate::files::MemoryRoot::new(), "p/main.bas", &source).unwrap();
    std::fs::write(root.join("p/main.cas"), &output.cas).unwrap();

    // The VT-DOS card would be the boot default; the host file card wins.
    let machine = MachineType::from_id("64kplus,tvc12,ex0:vtdos12,ex1:hostfile").unwrap();
    let mut emu = Box::new(Emu::new(machine));
    emu.set_root_dir(root.clone());
    emu.set_host_folder("p".to_string());
    emu.run_program_from_host_folder("main", Some(machine))
        .unwrap();
    assert_eq!(emu.active_device(), ActiveDevice::Single(Device::Card(1)));
    run_frames(&mut emu, 300);
    assert_eq!(emu.read_raw_bank("u0", 0x3000, 1).unwrap(), [123]);

    let no_card = MachineType::from_id(GAMEBASE_MACHINE).unwrap();
    assert!(
        emu.run_program_from_host_folder("main", Some(no_card))
            .is_err()
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn boot_disk_inserts_and_cold_boots() {
    let disk = formatted_disk(DiskGeometry::TVC_360K);
    let mut emu = Box::new(Emu::new(dev_machine()));
    emu.load_roms();
    assert!(emu.boot_disk("x.dsk", &disk).is_err(), "no VT-DOS card");

    let mut emu = Box::new(Emu::new(MachineType::standard(
        false,
        RomVersion::V2_2,
        false,
    )));
    emu.boot_to_prompt(MachineType::from_id(GAMEBASE_MACHINE).unwrap())
        .unwrap();
    emu.set_fast_boot(true);
    emu.boot_disk("x.dsk", &disk).unwrap();
    assert!(emu.running);
    assert_eq!(emu.loaded_disk[0].as_deref(), Some("x.dsk"));
    run_frames(&mut emu, 600);
    assert!(idles_at_prompt(&mut emu), "VT-DOS booted to the prompt");
}

/// The grab reads what the screen shows: BASIC's 4-colour mode, 64 bytes by
/// 240 lines, with the `ok` prompt drawn in it.
#[test]
fn screen_capture_reads_the_displayed_screen() {
    let machine = MachineType::standard(false, RomVersion::V1_2, false);
    let mut emu = Box::new(Emu::new(machine));
    emu.boot_to_prompt(machine).unwrap();
    let capture = emu.screen_capture().unwrap();
    assert_eq!(
        (capture.mode & 3, capture.width_bytes, capture.lines),
        (1, 64, 240)
    );
    assert_eq!(capture.bytes.len(), 64 * 240);
    assert!(capture.bytes.iter().any(|&b| b != 0), "the prompt is drawn");
    let vram = emu.read_raw_bank("vid", 0, 64 * 240);
    if let Some(vram) = vram {
        assert_eq!(
            capture.bytes[..64],
            vram[..64],
            "line 0 is the first 64 bytes"
        );
    }
}

fn small_cas(source: &str) -> Vec<u8> {
    crate::studio::build(&crate::files::MemoryRoot::new(), "x.bas", source)
        .unwrap()
        .cas
}

fn hbf_machine(slots: &[usize]) -> MachineType {
    slots.iter().fold(
        MachineType::standard(true, RomVersion::V1_2, false),
        |machine, &slot| machine.with_slot(slot, Some(ExpansionCard::VtDos12)),
    )
}

/// Writes one sector through the controller, as the TVC does.
fn write_root_dir_sector(emu: &mut Emu, slot: usize) {
    let hbf = emu
        .tvc_mut()
        .unwrap()
        .bus
        .extensions
        .hbf_at_mut(slot)
        .unwrap();
    let fdc = hbf.get_fdc_mut();
    fdc.write(4, 0x01);
    fdc.write(1, 0);
    fdc.write(2, 6);
    fdc.write(0, 0xA0);
    for byte in root_dir_sector_with_file() {
        fdc.write(3, byte);
    }
}

#[test]
fn eject_empties_the_drive() {
    let mut emu = Box::new(Emu::new(hbf_machine(&[0])));
    emu.load_roms();
    emu.insert_empty_disk_drive(0, DiskGeometry::TVC_360K)
        .unwrap();
    write_root_dir_sector(&mut emu, 0);
    assert!(emu.disk_dirty(0));

    emu.eject_disk(0);
    assert!(emu.loaded_disk[0].is_none());
    assert!(emu.save_disk_bytes(0).is_none(), "the drive is empty");
    assert!(!emu.disk_dirty(0));
}

#[test]
fn going_back_a_frame_keeps_the_disk_unsaved() {
    let mut emu = Box::new(Emu::new(hbf_machine(&[0])));
    emu.load_roms();
    emu.insert_empty_disk_drive(0, DiskGeometry::TVC_360K)
        .unwrap();
    let earlier = emu.save_snapshot();
    write_root_dir_sector(&mut emu, 0);
    let written = emu.save_disk_bytes(0);

    emu.restore_debug_snapshot(&earlier).unwrap();
    assert_eq!(emu.save_disk_bytes(0), written);
    assert!(emu.disk_dirty(0));
}

#[test]
fn unsaved_disk_changes_survive_a_machine_change() {
    let mut emu = Box::new(Emu::new(hbf_machine(&[0])));
    emu.load_roms();
    emu.insert_empty_disk_drive(1, DiskGeometry::TVC_720K)
        .unwrap();
    emu.insert_empty_disk_drive(0, DiskGeometry::TVC_360K)
        .unwrap();
    write_root_dir_sector(&mut emu, 0);
    let written = emu.save_disk_bytes(0).unwrap();
    let second = emu.save_disk_bytes(1).unwrap();
    let name = emu.loaded_disk[0].clone();

    let mut other_rom = emu.machine_type;
    other_rom.rom_version = RomVersion::V2_2;
    // The card moves to another slot in the second change.
    for machine in [other_rom, hbf_machine(&[2])] {
        assert!(emu.check_unsaved_disks(&machine).is_ok());
        emu.reload(machine).unwrap();
        assert_eq!(emu.save_disk_bytes(0).unwrap(), written);
        assert_eq!(emu.save_disk_bytes(1).unwrap(), second);
        assert_eq!(emu.loaded_disk[0], name);
        assert!(emu.disk_dirty(0), "still to be saved");
        assert!(!emu.disk_dirty(1));
    }
}

#[test]
fn disks_stay_with_their_slot() {
    let first = formatted_disk(DiskGeometry::TVC_360K);
    let second = formatted_disk(DiskGeometry::TVC_720K);
    let mut emu = Box::new(Emu::new(hbf_machine(&[0, 2])));
    emu.load_roms();
    emu.insert_disk_bytes_drive(0, "first.dsk", &first).unwrap();
    emu.insert_disk_bytes_drive(2, "second.dsk", &second)
        .unwrap();

    // Without the ex0 card, only its own disk goes.
    let only_second = hbf_machine(&[2]);
    assert_eq!(emu.disks_without_drive(&only_second), [0]);
    emu.reload(only_second).unwrap();
    assert_eq!(emu.loaded_disk[0].as_deref(), Some("second.dsk"));
    assert_eq!(emu.save_disk_bytes(0).unwrap(), second);
    assert!(emu.loaded_disk[1..].iter().all(Option::is_none));

    // A card added before it does not take its disk.
    emu.reload(hbf_machine(&[0, 2])).unwrap();
    assert!(emu.save_disk_bytes(0).is_none());
    assert_eq!(emu.loaded_disk[2].as_deref(), Some("second.dsk"));
    assert_eq!(emu.save_disk_bytes(2).unwrap(), second);
}

#[test]
fn losing_an_unsaved_disk_is_refused() {
    let mut emu = Box::new(Emu::new(hbf_machine(&[0])));
    emu.load_roms();
    emu.insert_empty_disk_drive(0, DiskGeometry::TVC_360K)
        .unwrap();
    let no_card = hbf_machine(&[]);
    assert!(
        emu.check_unsaved_disks(&no_card).is_ok(),
        "nothing written yet"
    );
    write_root_dir_sector(&mut emu, 0);
    assert!(emu.check_unsaved_disks(&no_card).is_err());
    assert_eq!(emu.unsaved_disks(&[0, 1]), [0]);

    let cas = small_cas("10 PRINT 1\n");
    assert!(emu.run_program("x.cas", &cas, Some(no_card)).is_err());
    assert!(emu.save_disk_bytes(0).is_some(), "Run left the disk alone");
}

#[test]
fn inject_leaves_its_tape_in_the_deck() {
    let machine = hbf_machine(&[0]);
    let mut emu = Box::new(Emu::new(machine));
    emu.boot_to_prompt(machine).unwrap();
    let active = emu.active_device();
    let (one, two) = (small_cas("10 PRINT 1\n"), small_cas("20 PRINT 22\n"));
    emu.play_tape_bytes("one.cas", &one).unwrap();
    emu.inject_tape_bytes("two.cas", &two).unwrap();

    assert_eq!(emu.loaded_tape.as_deref(), Some("two.cas"));
    assert_eq!(emu.tape_files()[0].file.to_cas(), two);
    assert_eq!(emu.active_device(), active, "the device does not change");
    let program = emu.read_raw_bank("u0", 0x19EF, 8).unwrap();
    assert_eq!(program, two[144..152]);

    // The IDE's Run puts its program in memory only.
    emu.run_program("built.cas", &one, None).unwrap();
    assert_eq!(emu.loaded_tape.as_deref(), Some("two.cas"));
    assert_eq!(emu.read_raw_bank("u0", 0x19EF, 8).unwrap(), one[144..152]);

    // The tape goes along to another machine.
    emu.reload(hbf_machine(&[])).unwrap();
    assert_eq!(emu.loaded_tape.as_deref(), Some("two.cas"));
    assert!(emu.can_inject_tape());

    emu.eject_machine_tape();
    assert!(!emu.can_inject_tape());
    assert!(emu.inject_tape().is_err());
}

#[test]
fn reboot_and_inject_starts_from_a_clean_prompt() {
    let machine = hbf_machine(&[0]);
    let mut emu = Box::new(Emu::new(machine));
    emu.boot_to_prompt(machine).unwrap();
    emu.set_fast_boot(false);
    emu.insert_empty_disk_drive(0, DiskGeometry::TVC_360K)
        .unwrap();
    let cas = small_cas("10 POKE 12288,99\n");
    emu.play_tape_bytes("poke.cas", &cas).unwrap();
    emu.write_raw_bank("u0", 0x3000, b"OLD").unwrap();

    emu.reboot_and_inject_tape().unwrap();
    assert!(emu.running);
    assert!(!emu.fast_boot(), "the setting is restored");
    assert_ne!(emu.read_raw_bank("u0", 0x3000, 3).unwrap(), b"OLD");
    assert!(emu.save_disk_bytes(0).is_some(), "the disk stays");
    assert_eq!(emu.loaded_tape.as_deref(), Some("poke.cas"));
    assert_eq!(emu.typer.queued(), "", "RUN is left to the user");

    emu.type_text("RUN\r");
    run_frames(&mut emu, 200);
    assert_eq!(emu.read_raw_bank("u0", 0x3000, 1).unwrap(), [99]);
}
