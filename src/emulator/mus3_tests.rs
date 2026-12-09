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
    let asm = emit_asm(&pack(&rows), "SONG");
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
