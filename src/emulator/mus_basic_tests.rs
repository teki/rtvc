use super::*;
use crate::emu::{DEV_BOOT_MACHINE, Emu, MachineType};
use crate::music::parse;

fn demo(name: &str) -> Song {
    let root = env!("CARGO_MANIFEST_DIR");
    parse(&std::fs::read_to_string(format!("{root}/coding/music/{name}")).unwrap()).unwrap()
}

/// Boots the dev machine, runs `program` and returns the emulator.
fn run(program: &str, frames: usize) -> Box<Emu> {
    let files = crate::files::MemoryRoot::new();
    let machine = MachineType::from_id(DEV_BOOT_MACHINE).unwrap();
    let mut emu = Box::new(Emu::new(machine));
    emu.set_root_dir(std::env::temp_dir().join(format!("rtvc-musbasic-{}", std::process::id())));
    let basic = crate::studio::build(&files, "A/music.bas", program).unwrap();
    emu.run_program("music.cas", &basic.cas, Some(machine))
        .unwrap();
    tick(&mut emu, frames);
    emu
}

fn tick(emu: &mut Emu, frames: usize) {
    for _ in 0..frames {
        emu.tick();
    }
}

fn u0(emu: &Emu, addr: usize, len: usize) -> Vec<u8> {
    emu.read_raw_bank("u0", addr, len).unwrap()
}

/// Test markers at 9000H (U2), above the program and its variables.
const MARK: usize = 0x1000;

fn mark(emu: &Emu, index: usize) -> u8 {
    emu.read_raw_bank("u2", MARK + index, 1).unwrap()[0]
}

fn clear_mark(emu: &mut Emu) {
    emu.write_raw_bank("u2", MARK, &[0, 0, 0]);
}

fn player_bytes(song: &Song) -> Vec<u8> {
    let label = song_label(song, "MUSIC");
    let data: String = incmus_lines(song, "MUSIC")
        .unwrap()
        .into_iter()
        .map(|(_, t)| t + "\n")
        .collect();
    assemble(&player_source(song, &label), &Files { song: &data }).unwrap()
}

#[test]
fn lines_fit_basic() {
    for name in ["tier0-demo.mus", "adsr-demo.mus"] {
        let export = basic_lines(&demo(name), BasicOptions::default()).unwrap();
        for line in &export.lines {
            assert!(line.len() <= 240, "{name}: {} chars", line.len());
        }
        let program: String = export.lines.iter().map(|l| format!("{l}\n")).collect();
        crate::studio::build(&crate::files::MemoryRoot::new(), "A/m.bas", &program).unwrap();
    }
}

#[test]
fn tier0_loads_and_plays_beside_basic() {
    let song = demo("tier0-demo.mus");
    let export = basic_lines(&song, BasicOptions::default()).unwrap();
    let mut program: String = export.lines.iter().map(|l| format!("{l}\n")).collect();
    program.push_str("10 EXT 0:POKE 36864,1\n20 EXT 3,5:POKE 36865,1\n30 I=I+1:POKE 36866,I-256*INT(I/256):GOTO 30\n");
    let mut emu = run(&program, 400);
    let code = player_bytes(&song);
    // The player's variables change while it plays: compare the jump
    // table and code at the start, and the song data at the end.
    let loaded = u0(&emu, BASE as usize, code.len());
    assert_eq!(loaded[..200], code[..200], "decoded");
    let tail = code.len() - 300;
    assert_eq!(loaded[tail..], code[tail..], "decoded");
    let top = BASE as usize + export.reserved;
    assert_eq!(
        u0(&emu, 0x1720, 2),
        [(top & 0xFF) as u8, (top >> 8) as u8],
        "VLOMEM"
    );
    assert_eq!(
        (mark(&emu, 0), mark(&emu, 1)),
        (1, 1),
        "EXT 0 and EXT 3 returned"
    );
    let count = mark(&emu, 2);
    tick(&mut emu, 50);
    assert_ne!(mark(&emu, 2), count, "BASIC runs on");
    // The player hooked the interrupt and plays: it differs from the image.
    assert_ne!(loaded, code, "the player's variables moved");
}

#[test]
fn a_second_run_keeps_the_player() {
    let song = demo("tier0-demo.mus");
    let export = basic_lines(&song, BasicOptions::default()).unwrap();
    let mut program: String = export.lines.iter().map(|l| format!("{l}\n")).collect();
    program.push_str("10 EXT 0:POKE 36864,1\n");
    let mut emu = run(&program, 400);
    assert_eq!(mark(&emu, 0), 1);
    clear_mark(&mut emu);
    emu.type_text("RUN\r");
    // Far too short to load again: it must skip the loading.
    tick(&mut emu, 60);
    assert_eq!(mark(&emu, 0), 1);
}

/// Frames until the first marker is set, in steps of 5.
fn frames_until_marker(emu: &mut Emu, limit: usize) -> Option<usize> {
    (1..=limit / 5).find_map(|step| {
        tick(emu, 5);
        (mark(emu, 0) != 0).then_some(step * 5)
    })
}

#[test]
fn adsr_plays_until_a_key() {
    let song = demo("adsr-demo.mus");
    let export = basic_lines(&song, BasicOptions::default()).unwrap();
    let mut program: String = export.lines.iter().map(|l| format!("{l}\n")).collect();
    program.push_str("10 POKE 36865,1:EXT 0:POKE 36864,1\n");
    let mut emu = run(&program, 0);
    let mut loaded = None;
    for step in 1..200 {
        tick(&mut emu, 5);
        if mark(&emu, 1) != 0 {
            loaded = Some(step * 5);
            break;
        }
    }
    println!(
        "3ch: {} bytes reserved, EXT 0 after {loaded:?} frames",
        export.reserved
    );
    assert!(loaded.is_some());
    tick(&mut emu, 200);
    assert_eq!(mark(&emu, 0), 0, "still playing");
    emu.type_text(" ");
    assert!(
        frames_until_marker(&mut emu, 200).is_some(),
        "a key stops it"
    );
    // BASIC runs again and reads the keyboard.
    tick(&mut emu, 20);
    clear_mark(&mut emu);
    emu.type_text("POKE 36864,7\r");
    tick(&mut emu, 100);
    assert_eq!(mark(&emu, 0), 7);
}

#[test]
fn tier0_load_time() {
    let song = demo("tier0-demo.mus");
    let export = basic_lines(&song, BasicOptions::default()).unwrap();
    let mut program: String = export.lines.iter().map(|l| format!("{l}\n")).collect();
    program.push_str("10 POKE 36864,1\n");
    let mut emu = run(&program, 0);
    let frames = frames_until_marker(&mut emu, 2000);
    println!(
        "tier0: {} bytes reserved, loaded after {frames:?} frames",
        export.reserved
    );
    assert!(frames.is_some_and(|f| f < 400), "{frames:?}");
}

#[test]
fn new_keeps_the_playing_player() {
    let song = demo("tier0-demo.mus");
    let export = basic_lines(&song, BasicOptions::default()).unwrap();
    let mut program: String = export.lines.iter().map(|l| format!("{l}\n")).collect();
    program.push_str("10 EXT 0:POKE 36864,1\n");
    let mut emu = run(&program, 300);
    assert_eq!(mark(&emu, 0), 1);
    let player = u0(&emu, BASE as usize, 200);
    emu.type_text("NEW\r");
    tick(&mut emu, 50);
    emu.type_text("10 POKE 36865,9\rRUN\r");
    tick(&mut emu, 150);
    assert_eq!(mark(&emu, 1), 9, "a new program runs");
    assert_eq!(
        u0(&emu, BASE as usize, 200),
        player,
        "below it, the player is kept"
    );
}
