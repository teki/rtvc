use super::*;
use crate::cas::{TVC_CAS_TYPE_BASIC, encode_tvc_cas};
use crate::emu::{Emu, MachineType, RomVersion};

/// Types `program` and `command` at a fresh BASIC 1.2 prompt (the tape is
/// the LOAD/SAVE device) and decodes what the ROM writes to the cassette.
fn record(program: &str, command: &str, frames: usize) -> Vec<RawBlock> {
    let machine = MachineType::standard(false, RomVersion::V1_2, false);
    let mut emu = Box::new(Emu::new(machine));
    emu.boot_to_prompt(machine).unwrap();
    emu.tvc_mut().unwrap().bus.tape.start_recording();
    emu.type_text(&format!("{program}{command}"));
    emu.running = true;
    for _ in 0..frames {
        emu.tick();
    }
    let edges = emu.tvc_mut().unwrap().bus.tape.take_recording();
    decode_edges(&edges)
}

fn blocks(raw: &[RawBlock]) -> Vec<Block> {
    raw.iter()
        .map(|raw| Block::parse(&raw.bytes).unwrap())
        .collect()
}

fn sector(number: u8, data: &[u8], end: u8) -> Sector {
    Sector {
        number,
        data: data.to_vec(),
        end,
    }
}

#[test]
fn rom_writes_a_buffered_file_as_one_block_per_256_bytes() {
    let raw = record(
        "10 OPEN OUTPUT \"DATA\"\r20 FORI=1TO150:PRINT#5:\"AB\";:NEXT\r30 CLOSE OUTPUT\r",
        "RUN\r",
        2500,
    );
    assert_eq!(
        raw.iter().map(|raw| raw.pilot_periods).collect::<Vec<_>>(),
        [10_240, 5_120, 5_120]
    );
    let ab: Vec<u8> = b"AB".repeat(150);
    let data = |number, data: &[u8], end| Block {
        block_type: BLOCK_DATA,
        file_type: 0x01,
        protect: 0,
        sectors: vec![sector(number, data, end)],
    };
    assert_eq!(
        blocks(&raw),
        [
            Block {
                block_type: BLOCK_HEADER,
                file_type: 0x01,
                protect: 0,
                // The header holds only the counted name.
                sectors: vec![sector(0, b"\x04DATA", 0x00)],
            },
            data(1, &ab[..256], 0x00),
            data(2, &ab[256..], 0xFF),
        ]
    );
    assert_encodes_like_the_rom(&raw);
}

/// The file the ROM wrote, encoded again, gives the same block bytes.
fn assert_encodes_like_the_rom(raw: &[RawBlock]) {
    let (files, errors) = decode_raw_files(raw);
    assert!(errors.is_empty(), "{errors:?}");
    let [found] = files.as_slice() else {
        panic!("one file, found {}", files.len());
    };
    let encoded: Vec<Vec<u8>> = found.file.blocks().iter().map(Block::to_bytes).collect();
    assert_eq!(encoded.len(), raw.len());
    for (encoded, raw) in encoded.iter().zip(raw) {
        assert_eq!(encoded[..], raw.bytes[..encoded.len()]);
    }
}

#[test]
fn rom_save_puts_the_program_header_in_the_header_block() {
    let raw = record("10 PRINT 1\r", "SAVE \"S\"\r", 1500);
    let blocks = blocks(&raw);
    assert_eq!(blocks.len(), 2);
    let header = &blocks[0];
    assert_eq!((header.block_type, header.file_type), (BLOCK_HEADER, 0x11));
    assert_eq!(
        header.sectors,
        [sector(
            0,
            &[1, b'S', 0, 1, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            0x00
        )]
    );
    let data = &blocks[1];
    assert_eq!((data.block_type, data.file_type), (BLOCK_DATA, 0x11));
    assert_eq!(
        data.sectors,
        [sector(1, &[7, 10, 0, 0xDD, b' ', b'1', 0xFF, 0], 0xFF)]
    );
    assert_encodes_like_the_rom(&raw);
}

#[test]
fn crc_matches_the_reference_bit_loop() {
    // A block's CRC covers 6AH onwards; a bad byte is reported.
    let mut bytes = vec![
        0x00,
        BLOCK_MARKER,
        BLOCK_DATA,
        0x11,
        0x00,
        0x01,
        1,
        2,
        9,
        8,
        0xFF,
    ];
    let crc = crc_bytes(0, &bytes[1..]);
    bytes.extend(crc.to_le_bytes());
    assert_eq!(
        Block::parse(&bytes).unwrap().sectors,
        [sector(1, &[9, 8], 0xFF)]
    );
    bytes[8] ^= 1;
    assert!(Block::parse(&bytes).unwrap_err().contains("CRC"));
}

fn buffered(name: &str, len: usize) -> TvcTapeFile {
    TvcTapeFile {
        name: name.as_bytes().to_vec(),
        file_type: 0x01,
        protect: 0,
        stream: (0..len).map(|i| i as u8).collect(),
    }
}

#[test]
fn cas_round_trips_through_a_tape_file() {
    let cas = encode_tvc_cas(&[1, 2, 3], TVC_CAS_TYPE_BASIC, 0xFF, 0x19EF);
    let file = TvcTapeFile::from_cas("hello.cas", &cas).unwrap();
    assert_eq!(file.name, b"HELLO.CAS");
    assert_eq!(file.file_type, 0x11);
    assert_eq!(file.stream, cas[128..]);
    assert_eq!(file.to_cas(), cas);
    assert_eq!(
        TvcTapeFile::from_cas("a-very-long-name-here.cas", &cas)
            .unwrap()
            .name,
        b"A-VERY-LONG-NAME"
    );
    assert!(TvcTapeFile::from_cas("x", &[0; 10]).is_err());
}

#[test]
fn files_survive_tzx_encoding() {
    let program = TvcTapeFile::from_cas(
        "prog.cas",
        &encode_tvc_cas(&vec![0x55; 600], TVC_CAS_TYPE_BASIC, 0, 0x19EF),
    )
    .unwrap();
    let files = [
        program,
        buffered("DATA", 300),
        buffered("EVEN", 512),
        buffered("EMPTY", 0),
    ];
    let tzx = encode_tzx(&files, Some("Test tape"));
    let tape = Tape::parse(&tzx).unwrap();
    let (found, errors) = decode_files(&tape);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        found
            .iter()
            .map(|found| found.file.clone())
            .collect::<Vec<_>>(),
        files
    );
    // Header and data blocks: 2, 1 + 2, 1 + 2, 1.
    assert_eq!(
        found.iter().map(|found| found.block).collect::<Vec<_>>(),
        [0, 2, 5, 8]
    );
    // Each file's segment is its header's first pilot pulse, the start of
    // the turbo block after the pause.
    for found in &found {
        let block = tape
            .blocks
            .iter()
            .find(|block| block.segment == found.segment)
            .unwrap();
        assert_eq!(block.id, 0x11);
    }
}

#[test]
fn tzx_timing_is_the_rom_timing() {
    let tzx = encode_tzx(&[buffered("T", 1)], None);
    let edges = tape_edges(&Tape::parse(&tzx).unwrap());
    let halves: Vec<u64> = edges.windows(2).map(|w| w[1] - w[0]).collect();
    // 1,046 ms of silence, then 20,480 pilot halves of 731.25 cycles, and
    // the two sync halves of 1,149.
    assert_eq!(edges[0], 1046 * 3_125);
    assert!(
        halves[..20_479]
            .iter()
            .all(|&half| (731..=732).contains(&half))
    );
    assert!(
        halves[20_480..20_482]
            .iter()
            .all(|&half| (1149..=1150).contains(&half))
    );
    let raw = decode_edges(&edges);
    assert_eq!(raw[0].pilot_periods, 10_240);
    assert_eq!(raw[1].pilot_periods, 5_120);
}

#[test]
fn a_damaged_block_is_reported_and_skipped() {
    let files = [buffered("ONE", 10), buffered("TWO", 10)];
    let mut raw: Vec<RawBlock> = files
        .iter()
        .flat_map(TvcTapeFile::blocks)
        .map(|block| RawBlock {
            start: 0,
            first_edge: 0,
            pilot_periods: 0,
            bytes: block.to_bytes(),
        })
        .collect();
    raw[1].bytes[10] ^= 0x40;
    let (found, errors) = decode_raw_files(&raw);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].file, files[1]);
    assert_eq!(errors.len(), 2, "{errors:?}");
}

fn program(line: &str) -> TvcTapeFile {
    let out = crate::studio::build(&crate::files::MemoryRoot::new(), "p.bas", line).unwrap();
    TvcTapeFile::from_cas("p.cas", &out.cas).unwrap()
}

fn tvc_at_prompt() -> Box<Emu> {
    let machine = MachineType::standard(false, RomVersion::V1_2, false);
    let mut emu = Box::new(Emu::new(machine));
    emu.boot_to_prompt(machine).unwrap();
    emu.running = true;
    emu
}

/// Types `LOAD ""` and returns the first bytes of the program area once the
/// load is over.
fn load_next(emu: &mut Emu, len: usize) -> Vec<u8> {
    // A file is about 9.6 s of tape: two motor starts, the 4.8 s and 2.4 s
    // pilots, and the bytes.
    emu.type_text("LOAD \"\"\r");
    for _ in 0..700 {
        emu.tick();
    }
    emu.read_raw_bank("u0", 0x19EF, len).unwrap()
}

#[test]
fn rom_loads_each_file_of_a_two_file_tape() {
    let one = program("10 PRINT 1\n");
    let two = program("20 PRINT 22\n");
    let mut one_named = one.clone();
    one_named.name = b"ONE".to_vec();
    let mut two_named = two.clone();
    two_named.name = b"TWO".to_vec();
    let tvt = encode_tzx(&[one_named.clone(), two_named.clone()], Some("Two"));

    let mut emu = tvc_at_prompt();
    emu.insert_machine_tape("two.tvt", &tvt).unwrap();
    let payload = |file: &TvcTapeFile| file.stream[16..].to_vec();
    assert_eq!(load_next(&mut emu, 8), payload(&one)[..8]);
    assert_eq!(load_next(&mut emu, 9), payload(&two)[..9]);

    // Rewound, a name skips the first file.
    emu.tape_player_mut().unwrap().rewind();
    emu.tape_player_mut().unwrap().play();
    emu.type_text("NEW\rLOAD \"TWO\"\r");
    for _ in 0..1200 {
        emu.tick();
    }
    assert_eq!(
        emu.read_raw_bank("u0", 0x19EF, 9).unwrap(),
        payload(&two)[..9]
    );
}

#[test]
fn rom_loads_tapes_five_percent_fast_and_slow() {
    let file = program("10 PRINT 1\n");
    let tvt = encode_tzx(std::slice::from_ref(&file), None);
    for percent in [95, 105] {
        let mut tape = Tape::parse(&tvt).unwrap();
        for segment in &mut tape.segments {
            if let crate::tzx::Segment::Pulse(t) = segment {
                *t = *t * percent / 100;
            }
        }
        let mut emu = tvc_at_prompt();
        emu.tvc_mut().unwrap().bus.insert_tape(tape);
        assert_eq!(
            load_next(&mut emu, 8),
            file.stream[16..24],
            "{percent}% speed"
        );
    }
}

#[test]
fn a_dropped_tvt_loads_and_runs_its_first_file() {
    let file = program("10 POKE 12288,99\n");
    let tvt = encode_tzx(&[file], None);
    let mut emu = Box::new(Emu::new(MachineType::standard(
        false,
        RomVersion::V1_2,
        false,
    )));
    emu.start_gamebase_media_bytes("game.tvt", &tvt).unwrap();
    assert_eq!(emu.loaded_tape.as_deref(), Some("game.tvt"));
    for _ in 0..800 {
        emu.tick();
    }
    assert_eq!(
        emu.read_raw_bank("u0", 0x3000, 1).unwrap(),
        [99],
        "RUN waited for LOAD"
    );
}

#[test]
fn emu_lists_winds_and_injects_tape_files() {
    let mut one = program("10 PRINT 1\n");
    one.name = b"ONE".to_vec();
    let mut two = program("20 PRINT 22\n");
    two.name = b"TWO".to_vec();
    let tvt = encode_tzx(&[one.clone(), two.clone()], None);
    let mut emu = tvc_at_prompt();
    emu.play_tape_bytes("two.tvt", &tvt).unwrap();
    assert_eq!(emu.tape_image(), Some(&tvt[..]));
    let files: Vec<_> = emu
        .tape_files()
        .iter()
        .map(|found| found.file.clone())
        .collect();
    assert_eq!(files, [one.clone(), two.clone()]);

    // Inject takes the file at the tape's position.
    emu.inject_tape_bytes("two.tvt", &tvt).unwrap();
    assert_eq!(
        emu.read_raw_bank("u0", 0x19EF, 8).unwrap(),
        one.stream[16..24]
    );
    let second = emu.tape_files()[1].segment;
    emu.wind_tape_to(second);
    assert!(emu.tape_player().unwrap().is_playing());
    emu.inject_tape_bytes("two.tvt", &tvt).unwrap();
    assert_eq!(
        emu.read_raw_bank("u0", 0x19EF, 9).unwrap(),
        two.stream[16..25]
    );

    // A .cas becomes a one-file tape image.
    emu.insert_machine_tape("one.cas", &one.to_cas()).unwrap();
    assert_eq!(emu.tape_files().len(), 1);
    assert_eq!(emu.tape_files()[0].file.name, b"ONE.CAS");
    assert!(emu.tape_image().unwrap().starts_with(b"ZXTape!"));

    emu.eject_machine_tape();
    assert!(emu.tape_files().is_empty());
    assert!(emu.tape_image().is_none());
}

/// The WAV a real TVC is fed decodes to the same files: the edges taken
/// back from 44.1 kHz samples still measure as the ROM expects.
#[test]
fn wav_samples_decode_to_the_same_files() {
    let files = vec![program("10 PRINT 1"), program("20 PRINT 2")];
    let tape = Tape::parse(&encode_tzx(&files, None)).unwrap();
    let samples = wav_samples(&tape_edges(&tape));

    let mut edges = Vec::new();
    let mut previous = 0x80;
    for (index, &sample) in samples.iter().enumerate() {
        if sample != 0x80 && sample != previous {
            edges.push(index as u64 * TVC_CLOCK_HZ / WAV_SAMPLE_RATE);
        }
        previous = sample;
    }
    let (found, errors) = decode_raw_files(&decode_edges(&edges));

    assert!(errors.is_empty(), "{errors:?}");
    let decoded: Vec<TvcTapeFile> = found.into_iter().map(|f| f.file).collect();
    assert_eq!(decoded, files);
    assert_eq!(&wav_bytes(&samples)[..4], b"RIFF");
}

fn run_frames(emu: &mut Emu, frames: usize) {
    for _ in 0..frames {
        emu.tick();
    }
}

/// REC down: a `SAVE` goes onto a blank tape as turbo blocks, and `LOAD`
/// reads it back once the tape is rewound.
#[test]
fn save_records_onto_a_blank_tape_that_loads_back() {
    let mut emu = tvc_at_prompt();
    emu.set_tape_record(true);
    assert!(emu.tape_recording());
    assert_eq!(emu.tape_image(), Some(&blank_tzx()[..]));
    emu.type_text("10 PRINT 7\rSAVE \"REC\"\r");
    run_frames(&mut emu, 800);

    let files: Vec<TvcTapeFile> = emu.tape_files().iter().map(|f| f.file.clone()).collect();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].name, b"REC");
    let image = emu.tape_image().unwrap().to_vec();
    let tape = Tape::parse(&image).unwrap();
    assert!(
        tape.blocks.iter().all(|block| block.id != 0x13),
        "every block decoded: {:?}",
        tape.blocks
    );
    assert_eq!(emu.tape_player().unwrap().position(), tape.segments.len());

    let saved = emu.read_raw_bank("u0", 0x19EF, 8).unwrap();
    emu.set_tape_record(false);
    emu.wind_tape_to(0);
    emu.type_text("NEW\r");
    run_frames(&mut emu, 20);
    assert_eq!(load_next(&mut emu, 8), saved);
}

/// A recording is unsaved from its first edge until it is saved, also when
/// the debugger goes back to an earlier frame.
#[test]
fn a_recording_is_unsaved_until_it_is_saved() {
    let mut emu = tvc_at_prompt();
    let earlier = emu.save_snapshot();
    emu.set_tape_record(true);
    assert!(!emu.tape_unsaved(), "a blank tape");
    emu.type_text("10 PRINT 7\rSAVE \"REC\"\r");
    let mut frames = 0;
    while !emu.tape_unsaved() {
        emu.tick();
        frames += 1;
        assert!(frames < 800);
    }
    assert!(emu.tape_files().is_empty(), "still being recorded");
    run_frames(&mut emu, 800);
    assert_eq!(emu.tape_files().len(), 1);
    assert!(emu.tape_unsaved());

    emu.restore_debug_snapshot(&earlier).unwrap();
    assert!(emu.tape_player().is_some() && emu.tape_unsaved());

    emu.tape_saved(Some(std::path::Path::new("/tapes/mine.tvt")));
    assert!(!emu.tape_unsaved());
    assert_eq!(emu.loaded_tape.as_deref(), Some("mine.tvt"));
    assert_eq!(emu.recent_tapes, ["/tapes/mine.tvt"]);
}

/// The motor keeps running when the cassette is changed, but not onto the new
/// tape.
#[test]
fn a_new_tape_is_not_recorded_over() {
    let mut emu = tvc_at_prompt();
    emu.set_tape_record(true);
    emu.type_text("10 PRINT 7\rSAVE \"REC\"\r");
    while !emu.tape_unsaved() {
        emu.tick();
    }
    let image = encode_tzx(&[program("10 PRINT 1\n")], None);
    emu.insert_machine_tape("other.tvt", &image).unwrap();
    assert!(!emu.tape_recording() && !emu.tape_unsaved());
    run_frames(&mut emu, 800);
    assert_eq!(emu.tape_image(), Some(&image[..]));
    assert!(!emu.tape_unsaved());
}

/// A buffered file written with REC down reads back with `INPUT#`.
#[test]
fn buffered_data_records_and_reads_back() {
    let mut emu = tvc_at_prompt();
    emu.set_tape_record(true);
    emu.type_text(
        "10 OPEN OUTPUT \"NUMS\"\r20 FORI=1TO100:PRINT#5:I\r25 NEXT\r30 CLOSE OUTPUT\rRUN\r",
    );
    run_frames(&mut emu, 2500);
    let files = emu.tape_files();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].file.file_type, 0x01);
    assert!(files[0].file.stream.len() > 256, "more than one data block");

    emu.set_tape_record(false);
    emu.wind_tape_to(0);
    // The spare Return takes the key a long line can lose.
    emu.type_text(
        "NEW\r10 OPEN INPUT \"NUMS\"\r20 FORI=1TO100:INPUT#5:A\r25 S=S+A:NEXT\r30 POKE 12288,S-5000\r\rRUN\r",
    );
    run_frames(&mut emu, 1600);
    assert_eq!(emu.read_raw_bank("u0", 0x3000, 1).unwrap(), [50]);
}

/// Recording over the middle of a tape keeps what came before and drops
/// what came after; edges that do not decode stay as pulses.
#[test]
fn recording_splices_at_the_position() {
    let one = program("10 PRINT 1\n");
    let two = program("20 PRINT 2\n");
    let image = encode_tzx(&[one.clone(), two], None);
    let tape = Tape::parse(&image).unwrap();
    let (found, _) = decode_files(&tape);
    let second = found[1].segment;

    let three = program("30 PRINT 3\n");
    let three_tape = Tape::parse(&encode_tzx(std::slice::from_ref(&three), None)).unwrap();
    let recorded = recording_to_tzx(&tape_edges(&three_tape));
    let spliced = splice_recording(&image, &tape, second, &recorded);
    let files: Vec<_> = decode_files(&Tape::parse(&spliced).unwrap())
        .0
        .into_iter()
        .map(|f| f.file)
        .collect();
    assert_eq!(files, [one, three]);

    let noise = recording_to_tzx(&[0, 1000, 2500, 3000]);
    assert_eq!(noise[..3], [0x20, 0x16, 0x04]);
    assert_eq!(noise[3..5], [0x13, 4]);
    let pulses = Tape::parse(&splice_recording(&blank_tzx(), &Tape::default(), 0, &noise)).unwrap();
    assert_eq!(
        tape_edges(&pulses),
        [3_268_750, 3_269_750, 3_271_250, 3_271_750]
    );
}
