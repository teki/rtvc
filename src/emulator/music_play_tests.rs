use super::*;
use crate::music::{Kind, parse};

const SONG: &str = "\
song S engine=tier0 speed=6
instrument a
instrument b
section intro
C4 a | E4 b
D4 b
E4
section verse
F4 | G4
A4
play intro verse loop=verse
section spare
B4
";

fn notes(song: &Song, section: usize, ch: usize) -> Vec<Kind> {
    song.sections[section]
        .rows
        .iter()
        .map(|r| r.cells[ch].kind)
        .collect()
}

#[test]
fn whole_song_without_a_line() {
    let song = parse(SONG).unwrap();
    assert_eq!(excerpt(&song, PlayOptions::default()), song);
    // Outside every section (instruments) or past a section's rows.
    for line in [2, 11] {
        let options = PlayOptions {
            from_line: Some(line),
            ..Default::default()
        };
        assert_eq!(excerpt(&song, options).play, song.play);
    }
}

#[test]
fn starts_inside_a_section_with_its_instruments() {
    let song = parse(SONG).unwrap();
    let out = excerpt(
        &song,
        PlayOptions {
            from_line: Some(6),
            ..Default::default()
        },
    );
    let from = out.sections.len() - 1;
    assert_eq!(out.sections[from].name, "intro_from");
    assert_eq!(notes(&out, from, 0), vec![Kind::Note(62), Kind::Note(64)]);
    // D4 names b itself; channel 2 keeps b from the first row.
    assert_eq!(out.sections[from].rows[0].cells[0].instrument, Some(1));
    assert_eq!(out.sections[from].rows[0].cells[1].instrument, Some(1));
    // Then verse, then the whole song with its loop.
    assert_eq!(out.play, vec![from, 1, 0, 1]);
    assert_eq!(out.loop_at, 3);

    let header = excerpt(
        &song,
        PlayOptions {
            from_line: Some(8),
            ..Default::default()
        },
    );
    assert_eq!(header.play, vec![1, 0, 1]);
    assert_eq!(header.sections.len(), song.sections.len());
}

#[test]
fn starts_at_a_given_row() {
    let song = parse(SONG).unwrap();
    let options = PlayOptions {
        from_row: Some((1, 1)),
        from_line: Some(5),
        ..Default::default()
    };
    let out = excerpt(&song, options);
    let from = out.sections.len() - 1;
    assert_eq!(out.sections[from].name, "verse_from");
    assert_eq!(notes(&out, from, 0), vec![Kind::Note(69)]);
    assert_eq!(out.play, vec![from, 0, 1]);
}

#[test]
fn a_section_outside_play_loops_alone() {
    let song = parse(SONG).unwrap();
    let out = excerpt(
        &song,
        PlayOptions {
            from_line: Some(12),
            ..Default::default()
        },
    );
    assert_eq!((out.play.clone(), out.loop_at), (vec![2], 0));
    let out = excerpt(
        &song,
        PlayOptions {
            from_line: Some(13),
            ..Default::default()
        },
    );
    assert_eq!((out.play.clone(), out.loop_at), (vec![2], 0));
}

#[test]
fn muted_channels_hold() {
    let song = parse(SONG).unwrap();
    let out = excerpt(
        &song,
        PlayOptions {
            muted: [true, false, false],
            ..Default::default()
        },
    );
    assert!(notes(&out, 0, 0).iter().all(|&k| k == Kind::Hold));
    assert_eq!(notes(&out, 0, 1)[0], Kind::Note(64));
}

#[test]
fn builds_for_both_engines() {
    for engine in Engine::ALL {
        let mut song = parse(SONG).unwrap();
        song.engine = engine;
        let program = build(
            &song,
            PlayOptions {
                from_line: Some(6),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(program.engine, engine);
        assert_eq!(program.stop, program.counter + 2);
        assert!(program.cas.len() > 1000);
    }
    let effects = parse("instrument a\n").unwrap();
    assert!(build(&effects, PlayOptions::default()).is_err());
}

#[test]
fn free_share_counts_idle_loops() {
    assert_eq!(free_share(0, 0), 0.0);
    assert!((free_share(1000, 67_000) - 1.0).abs() < 1e-9);
    assert!((free_share(250, 67_000) - 0.25).abs() < 1e-9);
}

/// Writes the demo songs' play programs for a manual check in a running
/// machine: `PLAY_OUT=dir cargo test --lib write_demo_programs -- --ignored`.
#[test]
#[ignore]
fn write_demo_programs() {
    let dir = std::env::var("PLAY_OUT").unwrap();
    let root = env!("CARGO_MANIFEST_DIR");
    for name in ["tier0-demo", "adsr-demo"] {
        let text = std::fs::read_to_string(format!("{root}/coding/music/{name}.mus")).unwrap();
        let program = build(&parse(&text).unwrap(), PlayOptions::default()).unwrap();
        std::fs::write(format!("{dir}/{name}.cas"), &program.cas).unwrap();
        std::fs::write(
            format!("{dir}/{name}.txt"),
            format!("{} {} {}", program.counter, program.stop, program.alive),
        )
        .unwrap();
    }
}
