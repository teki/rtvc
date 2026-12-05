use super::*;
use crate::tvc_tape::{TvcTapeFile, encode_tzx};

fn tape() -> Tape {
    let file = TvcTapeFile {
        name: b"TEST".to_vec(),
        file_type: 0x01,
        protect: 0,
        stream: vec![1, 2, 3],
    };
    Tape::parse(&encode_tzx(&[file], None)).unwrap()
}

#[test]
fn tape_plays_only_while_the_motor_is_on() {
    let mut tape_interface = TapeInterface::new();
    tape_interface.insert(tape());

    // 1,046 ms of silence, then the pilot.
    tape_interface.advance(10_000_000);
    assert_eq!(tape_interface.cycles(), 10_000_000);
    assert_eq!(tape_interface.player().unwrap().position(), 0);

    tape_interface.set_motor_from_port5(0x40);
    tape_interface.advance(3_270_000);
    let position = tape_interface.player().unwrap().position();
    assert!(position > 0);
    let mut seen = [false; 2];
    for _ in 0..100 {
        tape_interface.advance(100);
        seen[tape_interface.input_bit() as usize] = true;
    }
    assert_eq!(seen, [true, true], "the pilot toggles the input");

    tape_interface.set_motor_from_port5(0x00);
    let position = tape_interface.player().unwrap().position();
    tape_interface.advance(100_000);
    assert_eq!(tape_interface.player().unwrap().position(), position);
    assert_eq!(
        tape_interface.input_bit(),
        0,
        "no signal with the motor off"
    );
}

#[test]
fn tape_progress_runs_to_the_end_and_stops() {
    let mut tape_interface = TapeInterface::new();
    tape_interface.insert(tape());
    assert_eq!(tape_interface.progress_percent(), Some(0));
    tape_interface.set_motor_from_port5(0x40);
    tape_interface.advance(3_125_000 * 4);
    let percent = tape_interface.progress_percent().unwrap();
    assert!(percent > 0 && percent < 100, "{percent}");
    tape_interface.advance(3_125_000 * 60);
    assert!(!tape_interface.is_active(), "PLAY pops up at the end");
    assert_eq!(tape_interface.progress_percent(), None);

    tape_interface.player_mut().unwrap().rewind();
    tape_interface.player_mut().unwrap().play();
    assert!(tape_interface.is_active());
    tape_interface.stop();
    assert!(!tape_interface.is_active());
    tape_interface.eject();
    assert!(tape_interface.player().is_none());
}
