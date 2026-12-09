use super::*;

fn cell(code: u8) -> Cell {
    Cell {
        prefixes: Vec::new(),
        code,
    }
}

fn expand(rows: &[Row], channel: usize) -> Vec<Cell> {
    rows.iter().map(|r| r[channel].clone()).collect()
}

#[test]
fn symbols_match_the_player_constants() {
    assert_eq!(symbol_value("C1"), Some(1));
    assert_eq!(symbol_value("DISZ3"), Some(28));
    assert_eq!(symbol_value("B7"), Some(84));
    assert_eq!(symbol_value("C8"), Some(85));
    assert_eq!(symbol_value("D8"), None);
    assert_eq!(symbol_value("MUTE"), Some(MUTE));
    assert_eq!(symbol_value("FRQINC0F"), Some(102));
    assert_eq!(symbol_value("FRQDEC00"), Some(103));
    assert_eq!(symbol_value("ADSR0F"), Some(134));
    assert_eq!(symbol_value("$FF"), Some(LOOP));
}

#[test]
fn parses_rows_with_adsr_prefixes_up_to_loop() {
    let text = "; song\n\t\tDB\tADSR03,C2,SKIP,MUTE\nX: DB SKIP,ADSR01,ADSR02,E4,G4\n DB LOOP\n DB C1,C1,C1\n";
    let rows = parse_rows(text).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(
        rows[0][0],
        Cell {
            prefixes: vec![ADSR00 + 3],
            code: 13
        }
    );
    assert_eq!(rows[0][2], cell(MUTE));
    assert_eq!(
        rows[1][1],
        Cell {
            prefixes: vec![ADSR00 + 1, ADSR00 + 2],
            code: 41
        }
    );
}

#[test]
fn rejects_incomplete_rows() {
    assert!(parse_rows(" DB C1,C2\n").is_err());
    assert!(parse_rows(" DB C1,C2,WHAT\n").is_err());
}

#[test]
fn skip_runs_become_waits() {
    let mut rows = vec![[cell(13), cell(SKIP), cell(SKIP)]];
    for _ in 0..200 {
        rows.push([cell(SKIP), cell(SKIP), cell(SKIP)]);
    }
    let run = encode_run(&rows, 0);
    assert_eq!(run, vec![13, WAIT_BASE + MAX_WAIT, WAIT_BASE + 80]);
    assert_eq!(encode_run(&rows[..2], 0), vec![13, SKIP]);
}

#[test]
fn packed_song_plays_back_the_same_rows() {
    // A repeating pattern with prefixes, slides and long holds.
    let mut rows = Vec::new();
    for bar in 0..40 {
        for step in 0..16 {
            let a = if step % 4 == 0 {
                cell(13 + (bar % 3) as u8)
            } else {
                cell(SKIP)
            };
            let b = if step == 0 {
                Cell {
                    prefixes: vec![ADSR00 + 5],
                    code: 41,
                }
            } else if step < 6 {
                cell(FRQINC00 + 1)
            } else {
                cell(SKIP)
            };
            let c = if bar % 8 == 7 && step == 8 {
                cell(MUTE)
            } else {
                cell(SKIP)
            };
            rows.push([a, b, c]);
        }
    }
    let song = pack(&rows);
    for ch in 0..3 {
        let channel = &song.channels[ch];
        assert!(channel.blocks.len() <= 255);
        assert_eq!(
            unpack_channel(channel, rows.len()),
            expand(&rows, ch),
            "channel {ch}"
        );
        // It loops back to the start.
        let twice = unpack_channel(channel, rows.len() * 2);
        assert_eq!(
            twice[rows.len()..],
            expand(&rows, ch)[..],
            "channel {ch} loop"
        );
    }
    assert!(song.size() < rows.len() * 3 / 4, "size {}", song.size());
}

#[test]
fn emits_header_and_tables() {
    let rows = vec![[cell(13), cell(SKIP), cell(MUTE)]; 4];
    let asm = emit_asm(&pack(&rows), "SONG", 500);
    assert!(asm.contains("SONG:\n        DW SONG_O1,SONG_T1\n"));
    assert!(asm.contains("SONG_T3:\n        DW SONG_3_0\n"));
    assert!(asm.contains("SONG_O2:\n        DB 0,255\n"));
}

#[test]
fn binary_songs_split_into_rows() {
    let rows = rows_from_codes(&[ADSR00, 13, SKIP, MUTE, 1, 2, 3, LOOP, 9]).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(
        rows[0][0],
        Cell {
            prefixes: vec![ADSR00],
            code: 13
        }
    );
    assert_eq!(rows[1][2], cell(3));
}

/// Runs `coding/lib/tvc3ch_adsr.inc` on a bare Z80 with a row on every
/// tick, and returns each channel's fetched codes (prefixes included) for
/// `rows` rows.
fn run_player(song_inc: &str, rows: usize) -> Vec<[Vec<u8>; 3]> {
    use crate::asm::{AsmFileKind, AsmFiles, assemble_program_with};
    use crate::bus::CpuBus;
    use crate::z80::Z80;

    struct Files<'a>(&'a str);
    impl AsmFiles for Files<'_> {
        fn read(
            &self,
            path: &str,
            _from: &str,
            _kind: AsmFileKind,
        ) -> Result<(String, Vec<u8>), String> {
            if path == "song.inc" {
                return Ok((path.into(), self.0.as_bytes().to_vec()));
            }
            let p = format!("{}/coding/lib/{path}", env!("CARGO_MANIFEST_DIR"));
            std::fs::read(&p).map(|b| (p, b)).map_err(|e| e.to_string())
        }
    }
    struct Bus(Vec<u8>);
    impl CpuBus for Bus {
        fn r8(&mut self, addr: u16) -> u8 {
            self.0[addr as usize]
        }
        fn w8(&mut self, addr: u16, val: u8) {
            self.0[addr as usize] = val;
        }
    }

    let mut source = String::new();
    for name in [
        "MUS3_IRQ_ENTER",
        "MUS3_IRQ_LEAVE",
        "MUS3_TICK_ENTER",
        "MUS3_TICK_LEAVE",
    ] {
        let _ = writeln!(source, "        MACRO {name}\n        ENDM");
    }
    source.push_str(
        "        ORG 4000H\nSTART:  LD HL,SONG\n        LD BC,0FFFFH\n        CALL MUS3_START\n        HALT\n        INCLUDE \"tvc3ch_adsr.inc\"\n        INCLUDE \"song.inc\"\n",
    );
    let program = assemble_program_with(&source, 0x4000, "harness.asm", Some(&Files(song_inc)))
        .expect("assembles");
    let sym = |name: &str| program.symbols[name];
    let mut bus = Bus(vec![0; 0x10000]);
    let start = program.origin as usize;
    bus.0[start..start + program.bytes.len()].copy_from_slice(&program.bytes);
    bus.0[0xFFF0] = 0x76; // HALT
    let fetched = [sym("MP_CH1") + 3, sym("MP_CH2") + 3, sym("MP_CH3") + 3];
    let mut cpu = Z80::new();
    cpu.state.sp = 0xF000;
    let mut out: Vec<[Vec<u8>; 3]> = Vec::new();
    let call = |cpu: &mut Z80, bus: &mut Bus, pc: u16, out: &mut Vec<[Vec<u8>; 3]>| {
        cpu.state.pc = pc;
        cpu.state.halted = 0;
        for _ in 0..100_000 {
            if let Some(ch) = fetched.iter().position(|&a| a == cpu.state.pc) {
                if ch == 0
                    && out
                        .last()
                        .is_none_or(|r| !r[0].is_empty() && !r[2].is_empty())
                {
                    out.push(Default::default());
                }
                out.last_mut().expect("a row")[ch].push(cpu.state.r8[0]);
            }
            cpu.step(bus, 0);
            if cpu.state.halted != 0 {
                return;
            }
        }
        panic!("no HALT");
    };
    call(&mut cpu, &mut bus, sym("START"), &mut out);
    while out.len() <= rows {
        bus.0[sym("DURATION_COUNTER") as usize + 1] = 1;
        bus.0[0xEFFE] = 0xF0; // return to the HALT
        bus.0[0xEFFF] = 0xFF;
        cpu.state.sp = 0xEFFE;
        call(&mut cpu, &mut bus, sym("MUS3_IRQ"), &mut out);
    }
    out.truncate(rows);
    out
}

#[test]
fn player_plays_the_compiled_rows() {
    let root = env!("CARGO_MANIFEST_DIR");
    let text = std::fs::read_to_string(format!("{root}/coding/music/adsr-demo.mus")).unwrap();
    let song = crate::music::parse(&text).unwrap();
    let rows = rows_from_song(&song);
    let packed = pack(&rows);
    let played = run_player(&emit_asm(&packed, "SONG", song_bpm(&song)), rows.len() * 2);
    for (i, got) in played.iter().enumerate() {
        let row = &rows[i % rows.len()];
        for ch in 0..3 {
            let mut want = row[ch].prefixes.clone();
            want.push(row[ch].code);
            assert_eq!(got[ch], want, "row {i} channel {}", ch + 1);
        }
    }
}
