use super::*;
use crate::music::{parse, to_text};

const SONG: &str = "\
song S engine=3ch_adsr speed=6
instrument lead decay=11
instrument bass decay=6
section a
C4 lead | C2 bass | .
. | . | .
E4 | . | .
- | . | .
play a
";

fn editor(text: &str) -> MusEditor {
    let mut editor = MusEditor::default();
    editor.load(text);
    editor
}

fn kinds(editor: &mut MusEditor, ch: usize) -> Vec<Kind> {
    editor.song().sections[0]
        .rows
        .iter()
        .map(|r| r.cells[ch].kind)
        .collect()
}

#[test]
fn a_new_song_round_trips() {
    for engine in Engine::ALL {
        let song = new_song(engine);
        let text = to_text(&song);
        let back = parse(&text).unwrap();
        assert_eq!(back.engine, engine);
        assert_eq!(back.sections[0].rows.len(), NEW_ROWS);
        assert_eq!(back.instruments.len(), 2);
        assert_eq!(to_text(&back), text);
    }
}

#[test]
fn presets_parse() {
    for engine in Engine::ALL {
        for (label, text) in presets(engine) {
            let song = parse(text).unwrap_or_else(|e| panic!("{label}: {e}"));
            assert_eq!(song.instruments.len(), 1, "{label}");
        }
    }
}

#[test]
fn placing_a_note_keeps_the_others_instruments() {
    let mut e = editor(SONG);
    e.instrument = 1; // bass
    e.set_note(1, 0, 67);
    let song = e.song().clone();
    assert_eq!(song.instrument_at(0, 0, 0), 0);
    assert_eq!(song.instrument_at(0, 1, 0), 1);
    // E4 after it still plays with lead.
    assert_eq!(song.instrument_at(0, 2, 0), 0);
    assert_eq!(kinds(&mut e, 0)[1], Kind::Note(67));
    // And the text reads back the same.
    let back = parse(&to_text(&song)).unwrap();
    assert_eq!(back.instrument_at(0, 2, 0), 0);
}

#[test]
fn erasing_a_note_holds_the_one_before() {
    let mut e = editor(SONG);
    e.erase(2, 0);
    assert_eq!(e.song().sounding(0, 2, 0), Some((60, 0)));
    e.set_rest(1, 0);
    assert_eq!(e.song().sounding(0, 2, 0), None);
}

#[test]
fn dragging_extends_a_note_over_later_notes() {
    let mut e = editor(SONG);
    e.extend(1, 3, 0);
    assert_eq!(
        kinds(&mut e, 0),
        vec![Kind::Note(60), Kind::Hold, Kind::Hold, Kind::Hold]
    );
}

#[test]
fn shifting_moves_the_sounding_note() {
    let mut e = editor(SONG);
    e.shift_note(1, 0, 12);
    assert_eq!(kinds(&mut e, 0)[0], Kind::Note(72));
    e.shift_note(3, 0, 1); // a rest: nothing
    assert_eq!(kinds(&mut e, 0)[3], Kind::Rest);
}

#[test]
fn sections_and_play_order() {
    let mut e = editor(SONG);
    e.add_section(true);
    assert_eq!(e.section, 1);
    assert_eq!(e.song().play, vec![0, 1]);
    assert_eq!(e.song().sections[1].name, "b");
    // The copy's first note keeps its instrument after the edit.
    assert_eq!(e.song().instrument_at(1, 0, 1), 1);
    e.move_play(1, -1);
    assert_eq!(e.song().play, vec![1, 0]);
    e.section = 0;
    e.delete_section();
    assert_eq!(e.song().play, vec![0]);
    assert_eq!(e.song().sections.len(), 1);
    e.delete_section();
    assert_eq!(e.song().sections.len(), 1);
}

#[test]
fn an_instrument_in_use_is_kept() {
    let mut e = editor(SONG);
    e.instrument = 0;
    e.delete_instrument();
    assert_eq!(e.song().instruments.len(), 2);
    assert!(e.message.is_some());
}

#[test]
fn drums_toggle() {
    let mut e = editor(
        "song S\ninstrument lead\ninstrument kick priority=1 note=C3\nsection a\nC4 lead x4\nplay a\n",
    );
    e.drum = 1;
    e.toggle_drum(2);
    assert_eq!(e.song().sections[0].rows[2].cells[0].drums, vec![1]);
    let back = parse(&to_text(e.song())).unwrap();
    assert_eq!(back.sections[0].rows[2].cells[0].drums, vec![1]);
    e.toggle_drum(2);
    assert!(e.song().sections[0].rows[2].cells[0].drums.is_empty());
}

#[test]
fn scales_snap() {
    // D minor: D E F G A Bb C.
    assert!(Scale::Minor.contains(2, 65));
    assert!(!Scale::Minor.contains(2, 66));
    assert_eq!(Scale::Minor.snap(2, 66), 65);
    assert_eq!(Scale::Off.snap(0, 61), 61);
    assert_eq!(Scale::Pentatonic.snap(0, 65), 64);
}

#[test]
fn undo_restores() {
    let mut e = editor(SONG);
    e.edit();
    e.set_note(1, 0, 70);
    e.undo_step();
    assert_eq!(kinds(&mut e, 0)[1], Kind::Hold);
    e.redo_step();
    assert_eq!(kinds(&mut e, 0)[1], Kind::Note(70));
}

#[test]
fn an_effects_file_is_not_a_song() {
    let e = editor("instrument bang\nvol 15 0\n");
    assert!(e.song.is_none());
    assert!(e.error.is_some());
}
