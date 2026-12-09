use super::*;

const DEMO: &str = "\
song DEMO speed=6 groove=5
instrument lead
vol 15 13 10x3 | 9 8
pitch 0 | 0:1 0 0:-1
instrument kick priority=2 note=C3 slide=-4
vol 15 8 0
section a
C4 lead *kick x2
E4 . -
section b
G4 kick . . x3
play a b a loop=b
";

#[test]
fn parses_a_song() {
    let song = parse(DEMO).unwrap();
    assert_eq!((song.speed, song.groove), (6, 5));
    assert_eq!(song.instruments.len(), 2);
    let lead = &song.instruments[0];
    assert_eq!(lead.vol, vec![(15, 1), (13, 1), (10, 3), (9, 1), (8, 1)]);
    assert_eq!(lead.vol_loop, Some(3));
    assert_eq!(lead.pitch_loop, Some(1));
    let kick = &song.instruments[1];
    assert_eq!((kick.priority, kick.note, kick.slide), (2, 48, -4));
    assert_eq!(song.sections[0].rows.len(), 5);
    assert_eq!(song.sections[0].rows[0].drums, vec![1]);
    assert_eq!(song.sections[1].rows.len(), 5);
    assert_eq!(song.play, vec![0, 1, 0]);
    assert_eq!(song.loop_at, 1);
    assert_eq!(song.rows(), 15);
}

#[test]
fn volume_and_pitch_tables() {
    let song = parse(DEMO).unwrap();
    assert_eq!(
        vol_table(&song.instruments[0]).unwrap(),
        vec![15, 13, 10, 0x42, 9, 8, 0x80 + 4]
    );
    let held = parse("instrument pad\nvol 15 12 | 10\npitch 0 | 7\n").unwrap();
    assert_eq!(
        vol_table(&held.instruments[0]).unwrap(),
        vec![15, 12, 10, 0x7F, 0x80 + 3]
    );
    assert_eq!(
        pitch_table(&held.instruments[0]).unwrap(),
        vec![0, 0, 7, 0, 0x81]
    );
    assert_eq!(
        vol_table(&song.instruments[1]).unwrap(),
        vec![15, 8, 0, 0xFF]
    );
    assert_eq!(
        pitch_table(&song.instruments[0]).unwrap(),
        vec![0, 0, 0, 1, 0, 0, 0, 0xFF, 0x80, 2]
    );
    let long = parse("instrument pad\nvol 9x130\npitch n:3 -12\n").unwrap();
    assert_eq!(
        vol_table(&long.instruments[0]).unwrap(),
        vec![9, 0x7F, 0x7F, 0x43, 0xFF]
    );
    assert_eq!(
        pitch_table(&long.instruments[0]).unwrap(),
        vec![0x7F, 3, 0xF4, 0, 0x81]
    );
}

#[test]
fn section_codes_select_instruments_and_merge_holds() {
    let song = parse(DEMO).unwrap();
    // C4 with lead and a kick, hold, E4, hold, rest.
    assert_eq!(
        section_codes(&song, 0),
        vec![0xE1, 0xC0, 60, 0, 64, 0, 0x80, 0xFF]
    );
    // G4 with kick, then four holds.
    assert_eq!(section_codes(&song, 1), vec![0xC1, 67, 0x83, 0xFF]);
    let long = parse("song S\ninstrument i\nsection a\nC4 x100\nplay a\n").unwrap();
    assert_eq!(
        section_codes(&long, 0),
        vec![0xC0, 60, 0xBF, 0x7F + 35, 0xFF]
    );
}

#[test]
fn emits_header_tables_and_instruments() {
    let song = parse(DEMO).unwrap();
    let asm = emit_asm(&song, "SONG").unwrap();
    assert!(asm.contains(
        "SONG:\n        DB 6,5\n        DW SONG_ITAB,SONG_ORDER,SONG_ORDER+1,SONG_BTAB\n"
    ));
    assert!(asm.contains("SONG_ITAB:\n        DW SONG_I_LEAD,SONG_I_KICK\n"));
    assert!(asm.contains("SONG_ORDER:\n        DB 0,1,0,255\n"));
    assert!(
        asm.contains("SONG_I_KICK:\n        DB 2,48,252\n        DW SONG_I_KICK_V,SONG_FLAT\n")
    );
    assert!(asm.contains("SONG_FLAT:\n        DB 129\n"));
}

#[test]
fn effects_only_file_has_no_header() {
    let song = parse("instrument bang priority=5 note=C2\nvol 15 10 5\npitch n\n").unwrap();
    let asm = emit_asm(&song, "FX").unwrap();
    assert!(!asm.contains("FX:\n"));
    assert!(asm.contains("FX_I_BANG:\n"));
}

#[test]
fn reports_mistakes_with_lines() {
    let cases = [
        ("song S\ninstrument C4\n", 2),
        ("instrument a\nvol 16\n", 2),
        ("instrument a\nvol 1 |\n", 2),
        ("song S\ninstrument a\nsection s\nC0\nplay s\n", 4),
        ("song S\ninstrument a\nsection s\nC4 nope\nplay s\n", 4),
        ("song S\ninstrument a\nsection s\nlead\nplay s\n", 4),
        ("song S\ninstrument a\nsection s\nC4\nplay s t\n", 5),
        ("song S\ninstrument a\nsection s\nplay s\n", 3),
        ("song S\ninstrument a\nsection s\nC4\n", 3),
        ("song S\ninstrument a\nsection s\nC4\nplay s loop=t\n", 5),
        ("blah\n", 1),
    ];
    for (text, line) in cases {
        let e = parse(text).expect_err(text);
        assert_eq!(e.line, line, "{text}: {e}");
    }
}
