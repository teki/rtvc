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
    // Effects only: Tier 0 plays them, 3ch_adsr has no effects.
    let mut effects = parse("instrument a\n").unwrap();
    assert!(build(&effects, PlayOptions::default()).is_ok());
    effects.engine = crate::music::Engine::Adsr3;
    assert!(build(&effects, PlayOptions::default()).is_err());
}

#[test]
fn free_share_counts_idle_loops() {
    assert_eq!(free_share(0, 0), 0.0);
    assert!((free_share(1000, 91_000) - 1.0).abs() < 1e-9);
    assert!((free_share(250, 91_000) - 0.25).abs() < 1e-9);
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

#[test]
fn effects_only_files_play_for_tier0() {
    let song = parse("instrument bang priority=3 note=C2\nvol 15 8 0\ninstrument zap\n").unwrap();
    let program = build(&song, PlayOptions::default()).unwrap();
    assert_eq!(program.effect, program.stop + 1);
    let mut adsr = song.clone();
    adsr.engine = crate::music::Engine::Adsr3;
    assert!(build(&adsr, PlayOptions::default()).is_err());
}

#[test]
fn effects_fire_over_a_playing_song() {
    use crate::emu::{DEV_BOOT_MACHINE, Emu, MachineType};
    let root = env!("CARGO_MANIFEST_DIR");
    let song =
        parse(&std::fs::read_to_string(format!("{root}/coding/music/tier0-demo.mus")).unwrap())
            .unwrap();
    let program = build(&song, PlayOptions::default()).unwrap();
    let machine = MachineType::from_id(DEV_BOOT_MACHINE).unwrap();
    let mut emu = Box::new(Emu::new(machine));
    emu.set_root_dir(std::env::temp_dir().join(format!("rtvc-fx-{}", std::process::id())));
    emu.run_program("song.cas", &program.cas, Some(machine))
        .unwrap();
    let tick = |emu: &mut Emu, frames: usize| {
        (0..frames).for_each(|_| {
            emu.tick();
        })
    };
    let word = |emu: &mut Emu, addr: u16| {
        let b = emu.read_mapped_memory(addr, 2);
        u16::from_le_bytes([b[0], b[1]])
    };
    tick(&mut emu, 200);
    assert_eq!(word(&mut emu, program.alive), ALIVE);
    // The last instrument (a game effect in the demo).
    let index = song.instruments.len() - 1;
    emu.write_mapped_memory(program.effect, &[index as u8 + 1]);
    let before = word(&mut emu, program.counter);
    tick(&mut emu, 5);
    assert_eq!(
        emu.read_mapped_memory(program.effect, 1),
        [0],
        "the loop took it"
    );
    assert_eq!(word(&mut emu, program.alive), ALIVE);
    assert_ne!(word(&mut emu, program.counter), before, "the loop runs on");
    // Out of range: ignored.
    emu.write_mapped_memory(program.effect, &[200]);
    tick(&mut emu, 5);
    assert_eq!(emu.read_mapped_memory(program.effect, 1), [0]);
    emu.write_mapped_memory(program.stop, &[1]);
    tick(&mut emu, 5);
    assert_ne!(word(&mut emu, program.alive), ALIVE, "stopped");
}

#[test]
fn position_follows_the_play_order() {
    // speed 6: every row 6 ticks; intro 3 rows, verse 2, loop at verse.
    let song = parse(SONG).unwrap();
    let at = |ticks| position_at(&song, PlayOptions::default(), ticks);
    assert_eq!(at(0), Some((0, 0)));
    assert_eq!(at(17), Some((0, 2)));
    assert_eq!(at(18), Some((1, 0)));
    assert_eq!(at(30), Some((1, 0)), "looped to verse");
    let from = PlayOptions {
        from_row: Some((0, 1)),
        ..Default::default()
    };
    assert_eq!(position_at(&song, from, 0), Some((0, 1)));
    assert_eq!(position_at(&song, from, 12), Some((1, 0)));
    assert_eq!(
        position_at(&parse("instrument a\n").unwrap(), from, 0),
        None
    );
}

#[test]
fn loop_modes_shape_the_play_order() {
    // intro 3 rows, verse 2 (6 ticks a row); play intro verse loop=verse.
    let song = parse(SONG).unwrap();
    let with = |mode, from_row| PlayOptions {
        from_row,
        mode,
        ..Default::default()
    };
    // Loop section: the section, again and again.
    let section = with(LoopMode::Section, Some((1, 0)));
    assert_eq!(excerpt(&song, section).play, vec![1]);
    assert_eq!(position_at(&song, section, 12), Some((1, 0)));
    let inside = with(LoopMode::Section, Some((0, 1)));
    let out = excerpt(&song, inside);
    assert_eq!((out.play.len(), out.loop_at), (2, 1));
    assert_eq!(
        position_at(&song, inside, 12),
        Some((0, 0)),
        "then the whole section"
    );
    // Play once: the play order, then silence, and no position.
    let once = with(LoopMode::Once, None);
    let out = excerpt(&song, once);
    assert_eq!(out.play.len(), 3);
    assert_eq!(out.sections[out.play[2]].name, "end");
    assert_eq!(position_at(&song, once, 29), Some((1, 1)));
    assert_eq!(position_at(&song, once, 30), None);
    // From a row of the verse, once: the rest of the verse, then the end.
    let verse = with(LoopMode::Once, Some((1, 1)));
    assert_eq!(position_at(&song, verse, 0), Some((1, 1)));
    assert_eq!(position_at(&song, verse, 6), None);
    // Both engines build every mode.
    for engine in Engine::ALL {
        let mut song = song.clone();
        song.engine = engine;
        for mode in [LoopMode::Song, LoopMode::Section, LoopMode::Once] {
            build(&song, with(mode, Some((0, 1)))).unwrap();
        }
    }
}

#[test]
fn patch_writes_changed_bytes_when_the_layout_stays() {
    let song = parse(SONG).unwrap();
    let options = PlayOptions::default();
    for engine in Engine::ALL {
        let mut a = song.clone();
        a.engine = engine;
        let old = build(&a, options).unwrap();
        assert_eq!(
            patch(&old, &old),
            Some(Vec::new()),
            "{engine:?}: nothing changed"
        );
        // Another pitch: the same layout, a few bytes in the song data.
        let mut b = a.clone();
        let first = b.sections[0].rows[0].cells[0].kind;
        b.sections[0].rows[0].cells[0].kind = match first {
            Kind::Note(n) => Kind::Note(n + 2),
            other => panic!("{other:?}"),
        };
        let new = build(&b, options).unwrap();
        let runs = patch(&old, &new).expect("same layout");
        let changed: usize = runs.iter().map(|(_, bytes)| bytes.len()).sum();
        assert!((1..=4).contains(&changed), "{engine:?}: {runs:?}");
        for (addr, bytes) in &runs {
            let at = usize::from(addr - new.image.0);
            assert_eq!(&new.image.1[at..at + bytes.len()], &bytes[..]);
        }
        // A new section moves the data after it: no patch.
        let mut c = a.clone();
        c.sections.push(c.sections[0].clone());
        c.sections.last_mut().unwrap().name = "more".to_string();
        c.play.push(c.sections.len() - 1);
        assert_eq!(
            patch(&old, &build(&c, options).unwrap()),
            None,
            "{engine:?}"
        );
    }
}

#[test]
fn a_section_played_twice_starts_at_its_place() {
    // a: 2 rows, b and c: 1 row; 6 ticks a row.
    let text = "song S speed=6\ninstrument i\nsection a\nC4 i\nD4\nsection b\nE4\nsection c\nG4\nplay a b a c\n";
    let song = parse(text).unwrap();
    // From the top: the second a is the third place.
    let top = PlayOptions::default();
    assert_eq!(place_at(&song, top, 0), Some(((0, 0), Some(0))));
    assert_eq!(place_at(&song, top, 12), Some(((1, 0), Some(1))));
    assert_eq!(place_at(&song, top, 18), Some(((0, 0), Some(2))));
    // From row 1 of the second a: then c, not b.
    let second = PlayOptions {
        from_row: Some((0, 1)),
        from_order: Some(2),
        ..Default::default()
    };
    assert_eq!(place_at(&song, second, 0), Some(((0, 1), Some(2))));
    assert_eq!(place_at(&song, second, 6), Some(((2, 0), Some(3))));
    assert_eq!(
        place_at(&song, second, 12),
        Some(((0, 0), Some(0))),
        "looped"
    );
    // Without the place, or with a place of another section: the first a.
    for from_order in [None, Some(1)] {
        let first = PlayOptions {
            from_order,
            ..second
        };
        assert_eq!(place_at(&song, first, 6), Some(((1, 0), Some(1))));
    }
    for mode in [LoopMode::Section, LoopMode::Once] {
        build(&song, PlayOptions { mode, ..second }).unwrap();
    }
    let once = PlayOptions {
        mode: LoopMode::Once,
        ..second
    };
    assert_eq!(place_at(&song, once, 6), Some(((2, 0), Some(3))));
    assert_eq!(place_at(&song, once, 12), None);
}
