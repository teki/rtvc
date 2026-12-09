use super::*;
use crate::music::parse;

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
fn notes_out_of_range_move_by_octaves() {
    let song = parse("song S\ninstrument i note=C1\nsection a\nC1 C9\nplay a\n").unwrap();
    assert_eq!(section_codes(&song, 0), vec![0xC0, 36, 108, 0xFF]);
    assert!(
        emit_asm(&song, "S")
            .unwrap()
            .contains("S_I_I:\n        DB 0,36,0\n")
    );
}

/// Runs `coding/lib/tvcmus0.inc` (or `$MUS0_LIB/tvcmus0.inc`) on a bare Z80
/// and returns each tick's (volume, divisor) output.
pub(crate) fn run_player(
    lib_dir: &str,
    song_inc: &str,
    label: &str,
    ticks: usize,
) -> Vec<(u8, Option<u16>)> {
    use crate::asm::{AsmFileKind, AsmFiles, assemble_program_with};
    use crate::bus::CpuBus;
    use crate::z80::Z80;

    struct Files<'a> {
        lib: String,
        song: &'a str,
    }
    impl AsmFiles for Files<'_> {
        fn read(
            &self,
            path: &str,
            _from: &str,
            _kind: AsmFileKind,
        ) -> Result<(String, Vec<u8>), String> {
            if path == "song.inc" {
                return Ok((path.into(), self.song.as_bytes().to_vec()));
            }
            let p = format!("{}/{path}", self.lib);
            std::fs::read(&p).map(|b| (p, b)).map_err(|e| e.to_string())
        }
    }
    struct Bus {
        mem: Vec<u8>,
        out: Vec<(u8, u8)>,
    }
    impl CpuBus for Bus {
        fn r8(&mut self, addr: u16) -> u8 {
            self.mem[addr as usize]
        }
        fn w8(&mut self, addr: u16, val: u8) {
            self.mem[addr as usize] = val;
        }
        fn out8(&mut self, port: u8, val: u8, _expected: u8) {
            self.out.push((port, val));
        }
        fn in8(&mut self, port: u8, val: u8) -> u8 {
            if port == 0x59 { 0x00 } else { val }
        }
    }

    let source = format!(
        "        ORG 4000H\nSTART:  LD HL,{label}\n        CALL MUS0_START\n        HALT\nTICK:   PUSH AF\n        JP MUS0_IRQ\n        INCLUDE \"tvcmus0.inc\"\n        INCLUDE \"song.inc\"\n"
    );
    let files = Files {
        lib: lib_dir.to_string(),
        song: song_inc,
    };
    let program =
        assemble_program_with(&source, 0x4000, "harness.asm", Some(&files)).expect("assembles");
    let mut bus = Bus {
        mem: vec![0; 0x10000],
        out: Vec::new(),
    };
    let start = program.origin as usize;
    bus.mem[start..start + program.bytes.len()].copy_from_slice(&program.bytes);
    bus.mem[0x3D] = 0xC3;
    bus.mem[0x3E] = 0xF0;
    bus.mem[0x3F] = 0xFF;
    bus.mem[0xFFF0] = 0xF1; // POP AF
    bus.mem[0xFFF1] = 0x76; // HALT
    bus.mem[0x0B13] = 0x80;
    let mut cpu = Z80::new();
    let run = |cpu: &mut Z80, bus: &mut Bus, pc: u16| {
        cpu.state.pc = pc;
        cpu.state.halted = 0;
        for _ in 0..100_000 {
            cpu.step(bus, 0);
            if cpu.state.halted != 0 {
                return;
            }
        }
        panic!("no HALT");
    };
    cpu.state.sp = 0xF000;
    run(&mut cpu, &mut bus, program.symbols["START"]);
    let mut out = Vec::new();
    for _ in 0..ticks {
        bus.out.clear();
        run(&mut cpu, &mut bus, program.symbols["TICK"]);
        let mut vol = 0;
        let mut div = 0u16;
        let mut wrote = false;
        for &(port, v) in &bus.out {
            match port {
                0x06 => vol = (v >> 2) & 15,
                0x04 => div = (div & 0xF00) | u16::from(v),
                0x05 => {
                    div = (div & 0xFF) | (u16::from(v & 15) << 8);
                    wrote = true;
                }
                _ => {}
            }
        }
        out.push((vol, (vol != 0 && wrote).then_some(div)));
    }
    out
}

#[test]
fn player_plays_the_demo_score() {
    let root = env!("CARGO_MANIFEST_DIR");
    let text = std::fs::read_to_string(format!("{root}/coding/music/tier0-demo.mus")).unwrap();
    let song = parse(&text).unwrap();
    let asm = emit_asm(&song, "SONG").unwrap();
    let ticks = run_player(&format!("{root}/coding/lib"), &asm, "SONG", 30);
    let pitch = |n: u8| crate::sfx::note_pitch(n);
    // Row 0: A3 minor with a kick (C3, falling 4 semitones a tick).
    let kick: Vec<_> = ticks[..5].iter().map(|t| t.0).collect();
    assert_eq!(kick, vec![15, 13, 10, 6, 0]);
    assert_eq!(ticks[0].1, pitch(48));
    assert_eq!(ticks[1].1, pitch(44));
    // The arpeggio went on under the kick: A3 C4 E4 A4, phase 5.
    let arp = [pitch(57), pitch(60), pitch(64), pitch(69)];
    for t in 5..24 {
        assert_eq!(ticks[t], (9, arp[t % 4]), "tick {t}");
    }
    // Row 4: a snare (noise pitch).
    assert_eq!(ticks[24].0, 14);
    assert_eq!(ticks[28].0, 2);
    assert_eq!(ticks[29], (9, arp[29 % 4]));
}

#[test]
fn sfx_effects_play_their_pitches() {
    // Notes, a PITCH that is no note, a rest and a long step.
    let sfx = crate::sfx::parse("sfx ZAP 2\nC5 15\n3650 12\n- 1\nG3 9 3\nA6 6\n").unwrap();
    let effect = &sfx.effects[0];
    let instrument = crate::music::instrument_from_sfx(effect);
    let ticks: usize = effect.steps.iter().map(|s| usize::from(s.ticks)).sum();
    // Played as the music voice on its base note, one row a tick.
    let mut song = crate::music::Song::new("S", crate::music::Engine::Tier0, 1);
    song.speed = 1;
    song.groove = 1;
    let base = instrument.note;
    song.instruments.push(instrument);
    song.sections[0].rows[0].cells[0].kind = crate::music::Kind::Note(base);
    song.sections[0]
        .rows
        .extend((1..ticks).map(|_| crate::music::Song::empty_row()));
    let asm = emit_asm(&song, "SONG").unwrap();
    let root = env!("CARGO_MANIFEST_DIR");
    let out = run_player(&format!("{root}/coding/lib"), &asm, "SONG", ticks);
    let mut tick = 0;
    for step in &effect.steps {
        for _ in 0..step.ticks {
            let (vol, div) = out[tick];
            match step.pitch {
                Some(pitch) => {
                    assert_eq!(vol, step.volume, "tick {tick}");
                    let div = div.unwrap();
                    // Within half a fine step of the wanted PITCH.
                    let unit = (4096 - u32::from(pitch)) / 128;
                    assert!(
                        u32::from(div.abs_diff(pitch)) <= unit / 2 + 1,
                        "tick {tick}: {div} for {pitch}"
                    );
                }
                None => assert_eq!(vol, 0, "tick {tick}"),
            }
            tick += 1;
        }
    }
}
