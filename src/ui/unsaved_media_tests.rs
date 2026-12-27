use super::*;
use std::path::PathBuf;

/// An app whose settings go to a folder of its own under the temporary one.
struct TestApp {
    app: Box<EmuApp>,
    ctx: egui::Context,
    dir: PathBuf,
}

impl Drop for TestApp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl TestApp {
    /// A VT-DOS machine at the prompt with a changed, unsaved disk in A:.
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("rtvc-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let machine = MachineType::from_id("64kplus,tvc12,ex0:vtdos12").unwrap();
        let mut emu = Emu::new(machine);
        emu.cold_boot_to_prompt(machine).unwrap();
        emu.insert_empty_disk_drive(0, DiskGeometry::TVC_360K)
            .unwrap();
        let fdc = emu.tvc_mut().unwrap().bus.extensions.hbf_mut().unwrap();
        let fdc = fdc.get_fdc_mut();
        for (register, value) in [(4, 0x01), (1, 0), (2, 6), (0, 0xA0)] {
            fdc.write(register, value);
        }
        for byte in 0..512 {
            fdc.write(3, byte as u8);
        }
        assert!(emu.disk_dirty(0));
        let settings = AppStateFile {
            path: dir.join("rtvc.toml"),
            state: AppState::default(),
            root_dir_override: None,
            fast_boot_override: false,
            machine_override: None,
        };
        Self {
            app: Box::new(EmuApp::new(emu, settings, None)),
            ctx: egui::Context::default(),
            dir,
        }
    }

    fn frame(&mut self, events: Vec<egui::Event>) -> Vec<(String, egui::Pos2)> {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(600.0, 400.0),
            )),
            events,
            ..Default::default()
        };
        let app = &mut self.app;
        let output = self.ctx.run(input, |ctx| app.draw_media_prompt(ctx));
        output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(shape) => Some((
                    shape.galley.text().to_string(),
                    shape.visual_bounding_rect().center(),
                )),
                _ => None,
            })
            .collect()
    }

    /// The texts of the question.
    fn question(&mut self) -> Vec<String> {
        self.frame(vec![]);
        let texts = self.frame(vec![]);
        texts.into_iter().map(|(text, _)| text).collect()
    }

    fn press(&mut self, text: &str) {
        self.frame(vec![]);
        let texts = self.frame(vec![]);
        let pos = texts.iter().find(|(found, _)| found == text).unwrap().1;
        for pressed in [true, false] {
            self.frame(vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ]);
        }
    }

    fn eject(&mut self, unit: usize) {
        let ctx = self.ctx.clone();
        self.app
            .replace_media(&ctx, vec![Target::Disk(unit)], move |app, _| {
                app.emu.eject_disk(unit)
            });
    }

    fn disk(&self) -> Option<&str> {
        self.app.emu.loaded_disk[0].as_deref()
    }
}

#[test]
fn an_unsaved_disk_goes_only_after_discard() {
    let mut test = TestApp::new("unsaved-eject");
    test.eject(1);
    assert!(test.app.media_prompt.is_none(), "B: has nothing to lose");

    test.eject(0);
    assert!(
        !test.app.machine_keys_enabled(),
        "keys are for the question"
    );
    let name = test.disk().unwrap().to_string();
    let texts = test.question();
    assert!(texts.contains(&format!("{name} has unsaved changes.")));
    test.press("Cancel");
    assert!(test.app.media_prompt.is_none() && test.disk().is_some());

    test.eject(0);
    test.press("Discard");
    assert!(test.app.media_prompt.is_none() && test.disk().is_none());
}

#[test]
fn a_disk_that_was_saved_meanwhile_is_not_asked_about() {
    let mut test = TestApp::new("unsaved-saved");
    test.eject(0);
    test.app.emu.clear_disk_dirty(0);
    test.question();
    assert!(test.app.media_prompt.is_none() && test.disk().is_none());
}

/// A dropped file starts a clean machine, which loses the media of this one.
#[test]
fn a_dropped_file_asks_first() {
    let mut test = TestApp::new("unsaved-drop");
    let ctx = test.ctx.clone();
    let mut other = Emu::new(MachineType::from_id("64k,tvc12").unwrap());
    let snapshot = other.save_snapshot();
    other.running = false;

    test.app.open_media_bytes("Drop", "notes.txt", b"?", &ctx);
    assert!(test.app.media_prompt.is_none(), "not a file rtvc opens");
    assert!(
        test.app
            .file_status
            .take()
            .unwrap()
            .starts_with("Drop failed")
    );

    test.app
        .open_media_bytes("Drop", "a.rtvcsnap", &snapshot, &ctx);
    assert!(test.app.media_prompt.is_some() && test.disk().is_some());
    test.press("Discard");
    assert!(test.disk().is_none());
    assert_eq!(
        test.app.file_status.as_deref(),
        Some("Loaded snapshot: a.rtvcsnap")
    );
}
