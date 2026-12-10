use super::*;

const DEMO: &str = "\
song DEMO speed=6 groove=5
instrument lead decay=7
vol 15 13 10x3 | 9 8
pitch 0 | 0:1 0 0:-1
instrument kick priority=2 note=C3 slide=-4
vol 15 8 0
pitch n -2
instrument bass
section a
C4 lead *kick x2
E4 . -
section b
G4 kick | C2 bass | E5 x3
. | - | Bb4
play a b a loop=b
";

#[test]
fn parses_a_song() {
    let song = parse(DEMO).unwrap();
    assert_eq!(song.engine, Engine::Tier0);
    assert_eq!((song.speed, song.groove), (6, 5));
    let lead = &song.instruments[0];
    assert_eq!(lead.decay, Some(7));
    assert_eq!(lead.vol, vec![(15, 1), (13, 1), (10, 3), (9, 1), (8, 1)]);
    assert_eq!(lead.vol_loop, Some(3));
    assert_eq!(lead.pitch_loop, Some(1));
    let kick = &song.instruments[1];
    assert_eq!((kick.priority, kick.note, kick.slide), (2, 48, -4));
    assert_eq!(kick.pitch[0], (Semitones::Noise, 0));
    let a = &song.sections[0].rows;
    assert_eq!(a.len(), 5);
    assert_eq!(a[0].cells[0].drums, vec![1]);
    assert_eq!(a[0].cells[0].instrument, Some(0));
    assert!(a[1].is_empty());
    assert_eq!(a[4].cells[0].kind, Kind::Rest);
    let b = &song.sections[1].rows;
    assert_eq!(b.len(), 4);
    assert_eq!(b[0].cells[1].kind, Kind::Note(36));
    assert_eq!(b[0].cells[1].instrument, Some(2));
    assert_eq!(b[0].cells[2].kind, Kind::Note(76));
    assert!(b[1].is_empty() && b[2].is_empty());
    assert_eq!(b[3].cells[1].kind, Kind::Rest);
    assert_eq!(b[3].cells[2].kind, Kind::Note(70));
    assert_eq!(song.play, vec![0, 1, 0]);
    assert_eq!(song.loop_at, 1);
    assert_eq!(song.rows(), 14);
}

#[test]
fn text_round_trips() {
    let song = parse(DEMO).unwrap();
    let text = to_text(&song);
    let again = parse(&text).unwrap();
    assert_eq!(to_text(&again), text);
    // Same music, apart from source lines.
    let strip = |mut s: Song| {
        s.line = 0;
        for i in &mut s.instruments {
            i.line = 0;
        }
        for sec in &mut s.sections {
            sec.line = 0;
            for r in &mut sec.rows {
                r.line = 0;
            }
        }
        s
    };
    assert_eq!(strip(again), strip(song));
    assert!(
        text.contains("section a\nC4 lead *kick x2\nE4 x2\n-\n"),
        "{text}"
    );
    assert!(
        text.contains("G4 kick | C2 bass | E5 x3\n. | - | A#4\n"),
        "{text}"
    );
    assert!(text.contains("play a b a loop=b\n"));
}

#[test]
fn effects_files_round_trip() {
    let text = "instrument bang priority=5 note=C2\nvol 15 10 5\npitch n\n\n";
    let song = parse(text).unwrap();
    assert!(song.play.is_empty());
    assert_eq!(to_text(&song), text);
}

#[test]
fn engine_warnings() {
    let tier0 = check(&parse(DEMO).unwrap());
    let messages: Vec<&str> = tier0.iter().map(|w| w.message.as_str()).collect();
    assert_eq!(tier0.len(), 2, "{messages:?}");
    assert!(messages[0].contains("lead: tier0 ignores decay="));
    assert!(
        messages[1]
            .contains("section b: tier0 plays channel 1 (voice=); channels 2 and 3 are dropped")
    );

    let adsr = check(&parse(&DEMO.replace("groove=5", "groove=5 engine=3ch_adsr")).unwrap());
    let messages: Vec<&str> = adsr.iter().map(|w| w.message.as_str()).collect();
    assert!(
        messages.iter().any(|m| m.contains("no groove")),
        "{messages:?}"
    );
    assert!(
        messages
            .iter()
            .any(|m| m.contains("restarts the song from the top"))
    );
    assert!(
        messages
            .iter()
            .any(|m| m.contains("lead: 3ch_adsr plays only decay="))
    );
    assert!(
        messages
            .iter()
            .any(|m| m.contains("kick: 3ch_adsr plays only decay="))
    );
    assert!(!messages.iter().any(|m| m.contains("bass")));
    assert!(
        messages
            .iter()
            .any(|m| m.contains("section a: 3ch_adsr has no drums"))
    );
    assert!(!messages.iter().any(|m| m.contains("dropped")));
}

#[test]
fn notes_fold_by_octaves() {
    assert_eq!(fold_note(12, 31, 108), 36);
    assert_eq!(fold_note(120, 31, 108), 108);
    assert_eq!(fold_note(60, 31, 108), 60);
}

#[test]
fn reports_mistakes_with_lines() {
    let cases = [
        ("song S\ninstrument C4\n", 2),
        ("song S engine=sid\n", 1),
        ("instrument a\nvol 16\n", 2),
        ("instrument a decay=16\n", 1),
        ("instrument a\nvol 1 |\n", 2),
        ("song S\ninstrument a\nsection s\nC4 nope\nplay s\n", 4),
        ("song S\ninstrument a\nsection s\na\nplay s\n", 4),
        (
            "song S\ninstrument a\nsection s\nC4 | D4 | E4 | F4\nplay s\n",
            4,
        ),
        ("song S\ninstrument a\nsection s\nC4 D4 | E4\nplay s\n", 4),
        ("song S\ninstrument a\nsection s\nC4\nplay s t\n", 5),
        ("song S\ninstrument a\nsection s\nplay s\n", 3),
        ("song S\ninstrument a\nsection s\nC4\n", 3),
        ("song S\ninstrument a\n", 1),
        ("song S\ninstrument a\nsection s\nC4\nplay s loop=t\n", 5),
        ("blah\n", 1),
    ];
    for (text, line) in cases {
        let e = parse(text).expect_err(text);
        assert_eq!(e.line, line, "{text}: {e}");
    }
}

#[test]
fn tier0_plays_the_voice_channel() {
    let text = "song S engine=tier0 voice=2\ninstrument a\ninstrument b\nsection s\nC4 a *a | E4 b\nD4 | F4\nplay s\n";
    let song = parse(text).unwrap();
    assert_eq!(song.voice, 1);
    assert!(song.plays_channel(1) && !song.plays_channel(0));
    assert_eq!(to_text(&parse(&to_text(&song)).unwrap()), to_text(&song));
    assert!(to_text(&song).starts_with("song S engine=tier0 speed=6 voice=2\n"));
    let warnings: Vec<String> = check(&song).iter().map(|w| w.message.clone()).collect();
    assert_eq!(
        warnings,
        ["section s: tier0 plays channel 2 (voice=); channel 1 is dropped"]
    );
    // Channel 2's notes with b, and the drum from the drum lane.
    let codes = crate::mus0::section_codes(&song, 0);
    let mut one = song.clone();
    one.voice = 0;
    assert_ne!(codes, crate::mus0::section_codes(&one, 0));
    assert!(parse("song S voice=4\n").is_err());
}
