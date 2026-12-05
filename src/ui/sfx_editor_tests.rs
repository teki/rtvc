use super::*;

fn editor(text: &str) -> SfxEditor {
    let mut editor = SfxEditor::default();
    editor.load(text);
    editor
}

fn text_of(editor: &mut SfxEditor) -> String {
    editor.file().to_text()
}

#[test]
fn notes_rests_and_volumes() {
    let mut editor = editor("sfx A 2\n- \n- \nC4 7\n");
    editor.volume = 12;
    editor.set_note(0, 64);
    editor.set_note(2, 67);
    editor.set_volume(1, 9);
    assert_eq!(text_of(&mut editor), "sfx A 2\nE4 12\n-\nG4 7\n");
    editor.set_rest(0);
    editor.step = 2;
    editor.shift_note(12);
    assert_eq!(text_of(&mut editor), "sfx A 2\n-\n-\nG5 7\n");
    // Below G1 the TVC has no tone, so the note stays.
    editor.set_note(2, 30);
    assert_eq!(text_of(&mut editor), "sfx A 2\n-\n-\nG5 7\n");
}

#[test]
fn speed_and_step_count() {
    let mut editor = editor("sfx A 2\nC4 7\nC4 7 5\n");
    editor.set_speed(3);
    assert_eq!(text_of(&mut editor), "sfx A 3\nC4 7\nC4 7 5\n");
    assert_eq!(editor.file().effects[0].steps[0].ticks, 3);
    editor.set_step_count(4);
    assert_eq!(text_of(&mut editor), "sfx A 3\nC4 7\nC4 7 5\n-\n-\n");
    editor.set_step_count(1);
    assert_eq!(text_of(&mut editor), "sfx A 3\nC4 7\n");
    editor.set_step_count(0);
    assert_eq!(editor.file().effects[0].steps.len(), 1);
}

#[test]
fn insert_delete_and_undo() {
    let mut editor = editor("sfx A 2\nC4 7\nE4 7\n");
    editor.step = 0;
    editor.edit();
    editor.insert_step();
    assert_eq!(editor.step, 1);
    assert_eq!(text_of(&mut editor), "sfx A 2\nC4 7\nC4 7\nE4 7\n");
    editor.edit();
    editor.step = 2;
    editor.delete_step();
    assert_eq!(text_of(&mut editor), "sfx A 2\nC4 7\nC4 7\n");
    editor.undo_step();
    assert_eq!(text_of(&mut editor), "sfx A 2\nC4 7\nC4 7\nE4 7\n");
    editor.undo_step();
    assert_eq!(text_of(&mut editor), "sfx A 2\nC4 7\nE4 7\n");
    editor.redo_step();
    assert_eq!(text_of(&mut editor), "sfx A 2\nC4 7\nC4 7\nE4 7\n");
    // The last step stays.
    let mut single = self::editor("sfx A 2\nC4 7\n");
    single.delete_step();
    assert_eq!(text_of(&mut single), "sfx A 2\nC4 7\n");
}

#[test]
fn effects_are_added_and_deleted() {
    let mut editor = editor("sfx SFX1 2\nC4 7\n");
    editor.add_effect();
    assert_eq!(editor.effect, 1);
    let file = editor.file().clone();
    assert_eq!(file.effects[1].name, "SFX2");
    assert_eq!(file.effects[1].steps.len(), NEW_STEPS);
    editor.delete_effect();
    assert_eq!(editor.effect, 0);
    assert_eq!(editor.file().effects.len(), 1);
}

#[test]
fn play_renders_the_effect_and_stop_clears_it() {
    let mut editor = editor("sfx A 2\nA4 15\n");
    editor.toggle_play();
    let Some(SfxAction::Play(samples)) = editor.action.take() else {
        panic!("no play action");
    };
    // Two ticks of tone and two of the tail, at 44.1 kHz.
    assert_eq!(samples.len(), 4 * 882);
    assert!(samples.iter().any(|sample| sample.abs() > 0.1));
    editor.toggle_play();
    assert_eq!(editor.action.take(), Some(SfxAction::Play(Vec::new())));
}

#[test]
fn draws_a_new_file_and_writes_the_text() {
    let ctx = egui::Context::default();
    let mut editor = SfxEditor::default();
    let mut text = String::new();
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            editor.ui(ui, egui::Id::new("sfx"), &mut text);
        });
    });
    assert!(text.is_empty());
    let mut file = SfxFile::default();
    file.effects.push(new_effect("SFX1"));
    text = file.to_text();
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            editor.ui(ui, egui::Id::new("sfx"), &mut text);
        });
    });
    assert!(text.starts_with("sfx SFX1 2\n-\n"));
}
