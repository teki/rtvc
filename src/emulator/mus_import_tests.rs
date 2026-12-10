use super::*;
use crate::music::{check, parse, to_text};

fn notes(song: &Song, ch: usize) -> Vec<Kind> {
    song.play
        .iter()
        .flat_map(|&s| song.sections[s].rows.iter().map(move |r| r.cells[ch].kind))
        .collect()
}

#[test]
fn mml_notes_land_on_sixteenths() {
    let song = import_mml("#TITLE Test\nt150 l8 o4\nc d16e16 f4 r8 >c<b- &b-\n").unwrap();
    assert_eq!(song.name, "TEST");
    assert_eq!(song.engine, Engine::Tier0);
    assert_eq!(song.speed, 5);
    use Kind::*;
    assert_eq!(
        notes(&song, 0),
        vec![
            Note(60),
            Hold,
            Note(62),
            Note(64),
            Note(65),
            Hold,
            Hold,
            Hold,
            Rest,
            Hold,
            Note(72),
            Hold,
            Note(70),
            Hold,
            Hold,
            Hold
        ]
    );
    // The text parses back to the same song, and the engine plays it all.
    assert_eq!(parse(&to_text(&song)).unwrap().play, song.play);
    assert!(check(&song).is_empty(), "{:?}", check(&song));
}

#[test]
fn mml_channels_loops_and_repeated_sections() {
    let text = "t120\nA l16 [cdefgab>c<]16\nB o2 l4 [c g]16\nC l2 o3 r1\n";
    let song = import_mml(text).unwrap();
    assert_eq!(song.engine, Engine::Adsr3);
    assert_eq!(song.instruments.len(), 3);
    // 16 loops of 8 sixteenths: 128 rows, two identical sections of 64.
    assert_eq!(song.play, vec![0, 0]);
    assert_eq!(song.sections.len(), 1);
    assert_eq!(song.instrument_at(0, 0, 1), 1, "bass on its instrument");
    assert_eq!(
        notes(&song, 1)[..5],
        [
            Kind::Note(36),
            Kind::Hold,
            Kind::Hold,
            Kind::Hold,
            Kind::Note(43)
        ]
    );
    let back = parse(&to_text(&song)).unwrap();
    assert_eq!(to_text(&back), to_text(&song));
}

#[test]
fn mml_errors_name_the_line() {
    let err = import_mml("c d\nc x\n").unwrap_err();
    assert_eq!(err.line, 2);
    assert!(import_mml("[c d\n").is_err());
    assert!(import_mml("r4\n").is_err(), "no notes");
}

/// A MIDI file: format 1, 96 ticks a quarter, tempo 100, a melody with a
/// chord, a bass track and drums.
fn midi_bytes() -> Vec<u8> {
    fn vlq(mut v: u32, out: &mut Vec<u8>) {
        let mut bytes = vec![(v & 0x7F) as u8];
        v >>= 7;
        while v > 0 {
            bytes.push((v & 0x7F) as u8 | 0x80);
            v >>= 7;
        }
        out.extend(bytes.iter().rev());
    }
    fn track(events: &[(u32, Vec<u8>)]) -> Vec<u8> {
        let mut body = Vec::new();
        for (delta, event) in events {
            vlq(*delta, &mut body);
            body.extend(event);
        }
        body.extend([0, 0xFF, 0x2F, 0]);
        let mut out = b"MTrk".to_vec();
        out.extend((body.len() as u32).to_be_bytes());
        out.extend(body);
        out
    }
    let mut out = b"MThd".to_vec();
    out.extend([0, 0, 0, 6, 0, 1, 0, 3, 0, 96]);
    // Tempo 100: 600000 us a quarter; a name.
    out.extend(track(&[
        (0, vec![0xFF, 0x51, 3, 0x09, 0x27, 0xC0]),
        (0, vec![0xFF, 0x03, 5, b'L', b'e', b'a', b'd', b'!']),
        (0, vec![0x90, 72, 100]),
        (0, vec![76, 100]), // running status: a chord
        (48, vec![0x80, 72, 0]),
        (0, vec![76, 0]),
        (0, vec![0x90, 74, 100]),
        (96, vec![0x90, 74, 0]), // note on, velocity 0: off
    ]));
    out.extend(track(&[(0, vec![0x90, 36, 90]), (192, vec![0x80, 36, 0])]));
    out.extend(track(&[(0, vec![0x99, 36, 100]), (24, vec![0x89, 36, 0])]));
    out
}

#[test]
fn midi_tracks_become_channels() {
    let midi = parse_midi(&midi_bytes()).unwrap();
    assert_eq!(midi.ppq, 96);
    assert!((midi.bpm - 100.0).abs() < 0.01);
    assert_eq!(midi.tracks.len(), 3);
    assert_eq!(midi.tracks[0].name, "Lead!");
    assert_eq!(midi.tracks[0].notes.len(), 3);
    assert_eq!(midi.tracks[2].drums, 1);
    assert_eq!(default_tracks(&midi), vec![0, 1]);
    let lines = describe_tracks(&midi);
    assert!(
        lines[0].starts_with("1: Lead!, 3 notes, C5-E5"),
        "{lines:?}"
    );
    let song = import_midi(&midi, &[0, 1], "my tune").unwrap();
    assert_eq!(song.name, "MYTUNE");
    assert_eq!(song.engine, Engine::Adsr3);
    assert_eq!(song.speed, 8); // 750 / 100
    use Kind::*;
    // The chord keeps its top note (E5) for an eighth, then D5 a quarter.
    assert_eq!(
        notes(&song, 0),
        vec![Note(76), Hold, Note(74), Hold, Hold, Hold, Rest, Hold]
    );
    assert_eq!(
        notes(&song, 1)[..8],
        [Note(36), Hold, Hold, Hold, Hold, Hold, Hold, Hold]
    );
    assert!(parse_midi(b"RIFF....").is_err());
}

#[test]
fn mml_tempo_changes_stretch_on_the_main_tempo() {
    // Two bars at 120 (the main tempo), then a quarter at 60: twice as long.
    let song = import_mml("t120 l4 cdef gab>c< t60 c\n").unwrap();
    assert_eq!(song.speed, 6);
    let kinds = notes(&song, 0);
    assert_eq!(kinds.len(), 32 + 8);
    assert_eq!(kinds[32], Kind::Note(60));
    assert!(kinds[33..].iter().all(|&k| k == Kind::Hold));
    assert!(import_mml("c17\n").is_ok(), "any length 1-192");
    assert!(import_mml("c0\n").is_err());
}

#[test]
fn mabinogi_mml_reads_its_channels_and_drops_the_setup_note() {
    // A tempo set-up note tied 16 times, a rest, then the song at t150;
    // n note numbers, an odd length and a stray character.
    let text = "MML@t200l16c&c&c&c&c&c&c&c&c&c&c&c&c&c&c&c r8 t150 l8 o4 cn52 g17 x e,\
                r1r8 o2 l4 c,;";
    let song = import_mml(text).unwrap();
    assert_eq!(song.engine, Engine::Adsr3);
    assert_eq!(song.speed, 5); // 750 / 150
    use Kind::*;
    assert_eq!(
        notes(&song, 0)[..6],
        [Note(60), Hold, Note(64), Hold, Note(67), Note(64)]
    );
    assert_eq!(notes(&song, 1)[..2], [Note(36), Hold]);
    // Without the set-up note nothing is dropped.
    let plain = import_mml("MML@l4 c d,e;").unwrap();
    assert_eq!(notes(&plain, 0)[0], Note(60));
    assert_eq!(notes(&plain, 1)[0], Note(64));
    assert!(import_mml("MML@c,d,e,f;").is_err(), "four channels");
}
