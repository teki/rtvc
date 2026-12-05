use super::*;
use crate::emu::RomVersion;

#[test]
fn parses_minimal_app_state() {
    let state = parse_state(
        r#"
machine_type = "64k-plus-2.2-vtdos"
video_model = "fast-frame"
fast_boot = true

[tape]
selected = "TVBALL.CAS"
loaded = true
recent = ["TVBALL.CAS", "TVBALL2.CAS"]

[disk]
selected = "VT-DOS \"Games\".dsk"
loaded = false
recent = ["Games.dsk"]
"#,
    );

    assert_eq!(
        state.machine_type,
        Some(MachineType::standard(true, RomVersion::V2_2, true))
    );
    assert_eq!(state.vid_model, Some(VidModel::FastFrame));
    assert!(state.fast_boot);
    assert_eq!(state.tape_file_name.as_deref(), Some("TVBALL.CAS"));
    assert!(state.tape_loaded);
    assert_eq!(
        state.recent_tapes,
        vec!["TVBALL.CAS".to_string(), "TVBALL2.CAS".to_string()]
    );
    assert_eq!(
        state.disk_file_name.as_deref(),
        Some("VT-DOS \"Games\".dsk")
    );
    assert!(!state.disk_loaded);
    assert_eq!(state.recent_disks, vec!["Games.dsk".to_string()]);
}

#[test]
fn parses_custom_machine_id() {
    let state = parse_state("machine_type = \"64k,tvc12,ex1:vtdos12,cart:vtdos12\"\n");
    assert_eq!(
        state.machine_type,
        Some(
            MachineType::standard(false, RomVersion::V1_2, false)
                .with_slot(1, Some(crate::emu::ExpansionCard::VtDos12))
                .with_cart("VT-DOS12-CART")
        )
    );
}

#[test]
fn host_file_settings_round_trip_beside_machine_id() {
    let state = AppState {
        machine_type: Some(
            MachineType::standard(true, RomVersion::V1_2, false)
                .with_slot(1, Some(crate::emu::ExpansionCard::HostFile)),
        ),
        host_file_dir: Some("C:\\TVC \"files\"".to_string()),
        default_device: Some(crate::devices::Device::Tape),
        ..AppState::default()
    };
    let text = host_file_lines(&state);
    assert_eq!(
        text,
        "host_file_dir = \"C:\\\\TVC \\\"files\\\"\"\ndefault_device = \"tape\"\n"
    );
    let parsed = parse_state(&format!(
        "machine_type = \"{}\"\n{text}",
        machine_type_id(state.machine_type)
    ));
    assert_eq!(parsed.machine_type, state.machine_type);
    assert_eq!(parsed.host_file_dir, state.host_file_dir);
    assert_eq!(parsed.default_device, Some(crate::devices::Device::Tape));
    assert_eq!(parse_state("").default_device, None);
    assert_eq!(
        parse_state("default_device = \"auto\"\n").default_device,
        None
    );
}

#[test]
fn root_and_project_round_trip() {
    let state = AppState {
        root_dir: Some("/Users/x/Documents/rtvc".to_string()),
        project: Some("games/laser".to_string()),
        project_file: Some("games/laser/main.asm".to_string()),
        ..AppState::default()
    };
    let text = host_file_lines(&state);
    assert_eq!(
        text,
        "root_dir = \"/Users/x/Documents/rtvc\"\nproject = \"games/laser\"\nproject_file = \"games/laser/main.asm\"\n"
    );
    let parsed = parse_state(&text);
    assert_eq!(parsed.root_dir, state.root_dir);
    assert_eq!(parsed.project, state.project);
    assert_eq!(parsed.project_file, state.project_file);
}

#[test]
fn ide_a_file_migrates_to_the_project_file() {
    let parsed = parse_state("ide_a_file = \"A/x.asm\"\nide_b_file = \"B/y.bas\"\n");
    assert_eq!(parsed.project_file.as_deref(), Some("A/x.asm"));
    let parsed = parse_state("project_file = \"new.asm\"\nide_a_file = \"A/x.asm\"\n");
    assert_eq!(parsed.project_file.as_deref(), Some("new.asm"));
}

#[test]
fn host_file_default_migrates_to_default_device() {
    use crate::devices::Device;
    let parse = |machine: &str, value: bool| {
        parse_state(&format!(
            "machine_type = \"{machine}\"\nhost_file_default = {value}\n"
        ))
        .default_device
    };
    assert_eq!(parse("64kplus,tvc12,ex1:hostfile", true), None);
    assert_eq!(
        parse("64kplus,tvc12,ex1:hostfile", false),
        Some(Device::Tape)
    );
    assert_eq!(
        parse("64kplus,tvc12,ex1:vtdos12,ex2:hostfile", false),
        Some(Device::Card(1))
    );
    let both = "machine_type = \"64kplus,tvc12,ex1:hostfile\"\n\
                host_file_default = false\ndefault_device = \"auto\"\n";
    assert_eq!(parse_state(both).default_device, None, "the new key wins");
}

#[test]
fn drive_a_migrates_to_the_project_or_the_host_folder() {
    let parsed = parse_state("drive_a = \"games/laser\"\ndrive_b = \"B\"\n");
    assert_eq!(parsed.project.as_deref(), Some("games/laser"));
    let parsed = parse_state("drive_a = \"A\"\n");
    assert_eq!(parsed.project, None);
    let parsed = parse_state("drive_a = \"/Users/x/tvc\"\n");
    assert_eq!(parsed.project, None);
    assert_eq!(parsed.host_file_dir.as_deref(), Some("/Users/x/tvc"));
    let parsed = parse_state("project = \"mine\"\ndrive_a = \"games/laser\"\n");
    assert_eq!(parsed.project.as_deref(), Some("mine"));
}
