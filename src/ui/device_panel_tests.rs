use super::*;

fn emu(id: &str) -> Emu {
    let mut emu = Emu::new(MachineType::from_id(id).unwrap());
    emu.scan_progs();
    emu
}

/// The same, run to the BASIC prompt, where the cards are set up.
fn booted(id: &str) -> Emu {
    let mut emu = emu(id);
    emu.cold_boot_to_prompt(emu.machine_type).unwrap();
    emu
}

fn built_in(emu: &Emu, file_name: &str) -> Source {
    let index = emu.progs.iter().position(|p| p.file_name == file_name);
    Source::BuiltIn(index.unwrap())
}

fn insert_file(emu: &mut Emu, target: Target, source: Source) {
    let file = listed_file(emu, target, source).unwrap();
    load_file(emu, target, &file, false).unwrap();
}

/// Draws `content` headless and returns its action after a click on the
/// `nth` widget whose text is `text`.
fn click(
    text: &str,
    nth: usize,
    mut content: impl FnMut(&mut egui::Ui) -> Option<Action>,
) -> Option<Action> {
    let ctx = egui::Context::default();
    let mut frame = |events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(600.0, 600.0),
            )),
            events,
            ..Default::default()
        };
        let mut action = None;
        let output = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| action = content(ui));
        });
        (output, action)
    };
    frame(vec![]);
    let (output, _) = frame(vec![]);
    let pos = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => {
                Some(shape.visual_bounding_rect().center())
            }
            _ => None,
        })
        .nth(nth)
        .unwrap_or_else(|| panic!("no \"{text}\" in the panel"));
    let mut action = None;
    for pressed in [true, false] {
        let (_, result) = frame(vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            },
        ]);
        action = action.or(result);
    }
    action
}

#[test]
fn inserting_a_recent_file_does_not_move_the_rows() {
    let order = ["a", "b", "c"].map(String::from);
    let mut keys = ["new", "c", "a", "b"].map(|key| (0, key.to_string()));
    keep_order(&mut keys, &order);
    assert_eq!(keys.map(|(_, key)| key), ["new", "a", "b", "c"]);
}

#[test]
fn the_mark_follows_what_is_inserted() {
    let mut emu = emu("64kplus,tvc12,ex0:vtdos12");
    let marked = |emu: &Emu, target| -> Vec<String> {
        built_in_rows(emu, target)
            .into_iter()
            .chain(recent_rows(emu, target, &[]))
            .filter(|row| row.inserted)
            .map(|row| row.label)
            .collect()
    };
    let (tape, disk) = (built_in(&emu, "TVBALL.CAS"), built_in(&emu, "tvball.dsk"));
    insert_file(&mut emu, Target::Tape, tape);
    insert_file(&mut emu, Target::Disk(1), disk);
    // Listed once: a built-in file is not repeated under Recent.
    assert_eq!(marked(&emu, Target::Tape).len(), 1);
    assert_eq!(marked(&emu, Target::Disk(1)).len(), 1);
    assert!(marked(&emu, Target::Disk(0)).is_empty());
    assert_eq!(
        device_media(&emu, Device::Card(0)),
        [format!("B: {}", emu.loaded_disk[1].as_ref().unwrap())]
    );
    emu.eject_machine_tape();
    assert!(marked(&emu, Target::Tape).is_empty());
}

#[test]
fn injecting_a_listed_tape_inserts_it_and_keeps_the_device() {
    let mut emu = booted("64kplus,tvc12,ex0:vtdos12");
    let active = emu.active_device();
    assert_eq!(active, ActiveDevice::Single(Device::Card(0)));
    let tape = built_in(&emu, "TVBALL.CAS");
    let file = listed_file(&emu, Target::Tape, tape).unwrap();
    load_file(&mut emu, Target::Tape, &file, true).unwrap();
    assert!(emu.can_inject_tape());
    assert_eq!(emu.active_device(), active);
}

#[test]
fn tape_rows_and_buttons_give_their_actions() {
    let mut emu = booted("64kplus,tvc12,ex0:vtdos12");
    emu.recent_tapes = vec!["/tapes/one.cas".into(), "/tapes/two.cas".into()];
    let press = |text: &str, nth| click(text, nth, |ui| tape_media(ui, &emu, &[]));
    let insert = |index, activate| Action::Insert {
        target: Target::Tape,
        source: Source::Recent(index),
        activate,
    };
    assert_eq!(press("two.cas", 0), Some(insert(1, None)));
    assert_eq!(
        press("Insert + use", 1),
        Some(insert(1, Some(Device::Tape)))
    );
    // The first Inject is the header's, for the tape in the deck: none yet.
    assert_eq!(press("Inject", 0), None);
    assert_eq!(
        press("Inject", 1),
        Some(Action::InjectFile(Source::Recent(0)))
    );
    assert_eq!(press("Record", 0), Some(Action::Record(true)));

    let tape = built_in(&emu, "TVBALL.CAS");
    insert_file(&mut emu, Target::Tape, tape);
    let press = |text: &str| click(text, 0, |ui| tape_media(ui, &emu, &[]));
    assert_eq!(press("Inject"), Some(Action::Inject));
    assert_eq!(press("Reboot + inject"), Some(Action::RebootInject));
    assert_eq!(press("Eject"), Some(Action::EjectTape));
}

#[test]
fn disk_buttons_act_on_the_drive_of_the_card() {
    // The second card's B: is unit 3.
    let emu = booted("64kplus,tvc12,ex0:vtdos12,ex2:vtdos12");
    let press = |text: &str| click(text, 0, |ui| disk_media(ui, &emu, 2, 1, &[]));
    assert_eq!(press("A:"), Some(Action::Drive { slot: 2, drive: 0 }));
    assert_eq!(
        press("New 720K"),
        Some(Action::NewDisk(3, DiskGeometry::TVC_720K))
    );
    assert_eq!(press("Open file..."), Some(Action::Open(Target::Disk(3))));
    assert!(matches!(
        press("Insert + use"),
        Some(Action::Insert {
            target: Target::Disk(3),
            activate: Some(Device::Card(2)),
            ..
        })
    ));
    // Empty drive.
    assert_eq!(press("Eject"), None);
}

#[test]
fn a_device_name_shows_its_media_and_leaves_the_active_device() {
    let emu = booted("64kplus,tvc12,ex0:vtdos12");
    assert_eq!(
        click("Tape", 0, |ui| device_list(ui, &emu, Device::Card(0))),
        Some(Action::Show(Device::Tape))
    );
    // The card is in use, so the only button is the tape's.
    assert_eq!(
        click("Use", 0, |ui| device_list(ui, &emu, Device::Card(0))),
        Some(Action::Activate(Device::Tape))
    );
}

#[test]
fn nothing_can_be_made_active_before_the_system_has_booted() {
    let emu = emu("64kplus,tvc12,ex0:vtdos12");
    assert_eq!(emu.active_device(), ActiveDevice::Unknown);
    assert_eq!(
        click("Insert + use", 0, |ui| tape_media(ui, &emu, &[])),
        None
    );
}

#[test]
fn the_status_bar_names_only_the_active_card_and_its_disks() {
    let mut emu = emu("64kplus,tvc12,ex0:vtdos12,ex2:vtdos12");
    for unit in [1, 2] {
        emu.insert_empty_disk_drive(unit, DiskGeometry::TVC_360K)
            .unwrap();
        emu.loaded_disk[unit] = Some(format!("disk{unit}.dsk"));
    }
    assert_eq!(
        device_summary(&emu, Device::Card(0)),
        "ex0: VT-DOS  B: disk1.dsk"
    );
    assert_eq!(
        device_summary(&emu, Device::Card(2)),
        "ex2: VT-DOS  A: disk2.dsk"
    );
}

/// PLAY stays down on an inserted tape, which must not keep it in the bar.
#[test]
fn the_tape_shows_beside_another_device_while_its_motor_runs() {
    let mut emu = booted("64kplus,tvc12,ex0:vtdos12");
    let tape = built_in(&emu, "TVBALL.CAS");
    insert_file(&mut emu, Target::Tape, tape);
    emu.running = true;
    emu.tick();
    assert!(emu.tape_player().unwrap().is_playing() && !emu.tape_running());

    emu.set_active_device(Device::Tape).unwrap();
    emu.type_text("LOAD\r");
    let mut frames = 0;
    while !emu.tape_running() {
        emu.tick();
        frames += 1;
        assert!(frames < 200);
    }

    // On an empty tape the player is at its end, but REC moves the tape.
    let mut emu = booted("64kplus,tvc12");
    emu.set_tape_record(true);
    assert!(!emu.tape_running());
    emu.running = true;
    emu.type_text("10 REM\rSAVE \"A\"\r");
    let mut frames = 0;
    while !emu.tape_running() {
        emu.tick();
        frames += 1;
        assert!(frames < 200);
    }

    let mut shown = TapeShown::default();
    assert!(!shown.update(false, 0.0));
    assert!(shown.update(true, 5.0));
    assert!(shown.update(false, 5.9), "a gap between blocks");
    assert!(!shown.update(false, 6.1));
}
