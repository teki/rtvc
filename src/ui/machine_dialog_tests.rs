use super::*;

fn draft(id: &str) -> MachineDraft {
    MachineDraft::new(System::Tvc, MachineType::from_id(id).unwrap(), None)
}

/// Runs frames of the dialog headless and returns the button pressed, after
/// clicking the widget whose text is `click`.
fn press(draft: &mut MachineDraft, current: &Current, click: &str) -> Option<Choice> {
    let ctx = egui::Context::default();
    let input = |events: Vec<egui::Event>| egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(800.0, 600.0),
        )),
        events,
        ..Default::default()
    };
    // The first frames measure and place the dialog.
    let mut at = None;
    for _ in 0..4 {
        let output = ctx.run(input(vec![]), |ctx| {
            assert_eq!(draft.show(ctx, current), None);
        });
        at = output.shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == click => {
                Some(text.visual_bounding_rect().center())
            }
            _ => None,
        });
    }
    let pos = at.unwrap_or_else(|| panic!("no \"{click}\" in the dialog"));
    let mut choice = None;
    for pressed in [true, false] {
        let events = vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            },
        ];
        let _ = ctx.run(input(events), |ctx| {
            choice = choice.or(draft.show(ctx, current));
        });
    }
    choice
}

fn current(machine: MachineType) -> Current<'static> {
    Current {
        system: System::Tvc,
        machine,
        default_device: None,
        ejected: &[],
        unsaved: &[],
        show_system: true,
    }
}

#[test]
fn only_a_changed_machine_reboots() {
    let mut draft = draft("64kplus,tvc12,ex0:vtdos12");
    let running = draft.machine;
    assert!(!draft.needs_reboot(System::Tvc, &running));
    draft.default_device = Some(Device::Tape);
    assert!(!draft.needs_reboot(System::Tvc, &running));
    draft.machine.rom_version = RomVersion::V2_2;
    assert!(draft.needs_reboot(System::Tvc, &running));
    // Back to the TVC boots it even as it was.
    draft.machine = running;
    assert!(draft.needs_reboot(System::Zx82, &running));
    // TVC rows edited before choosing the running Zx82 do not count.
    draft.machine.is_plus = false;
    draft.system = System::Zx82;
    assert!(!draft.needs_reboot(System::Zx82, &running));
}

#[test]
fn a_removed_card_is_not_the_boot_default() {
    let machine = MachineType::from_id("64kplus,tvc12,ex1:hostfile").unwrap();
    let card = Some(Device::Card(1));
    assert_eq!(fitted_default(card, &machine), card);
    assert_eq!(fitted_default(card, &machine.with_slot(1, None)), None);
    let tape = Some(Device::Tape);
    assert_eq!(fitted_default(tape, &machine.with_slot(1, None)), tape);
}

#[test]
fn a_cartridge_without_its_image_stays_listed() {
    let draft = draft("64kplus,tvc12,cart:no_such_image");
    assert!(draft.carts.iter().any(|stem| stem == "no_such_image"));
}

#[test]
fn rows_edit_the_draft_and_save_reboots() {
    let mut draft = draft("64kplus,tvc12,ex0:vtdos12");
    let running = draft.machine;
    let current = current(running);
    assert_eq!(press(&mut draft, &current, "Save"), Some(Choice::Save));
    assert_eq!(press(&mut draft, &current, "Cancel"), Some(Choice::Cancel));
    assert_eq!(press(&mut draft, &current, "2.2"), None);
    assert_eq!(draft.machine.rom_version, RomVersion::V2_2);
    assert_eq!(press(&mut draft, &current, "64k"), None);
    assert!(!draft.machine.is_plus);
    assert_eq!(
        press(&mut draft, &current, "Save and reboot"),
        Some(Choice::Save)
    );
    assert_eq!(press(&mut draft, &current, "CPC 464"), None);
    assert_eq!(draft.system, System::Cpc);
}

#[test]
fn unsaved_disks_are_asked_about() {
    let mut draft = draft("64kplus,tvc12");
    draft.asking = true;
    let names = ["new.dsk".to_string()];
    let mut current = current(MachineType::from_id("64kplus,tvc12,ex0:vtdos12").unwrap());
    current.ejected = &names;
    current.unsaved = &names;
    for (text, choice) in [
        ("Save disk...", Choice::SaveDisk),
        ("Discard and reboot", Choice::Discard),
        ("Back", Choice::Back),
    ] {
        assert_eq!(press(&mut draft, &current, text), Some(choice));
    }
    // The rows are locked while it asks.
    assert_eq!(press(&mut draft, &current, "2.2"), None);
    assert_eq!(draft.machine.rom_version, RomVersion::V1_2);
}
