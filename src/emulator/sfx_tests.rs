use super::*;

const JUMP: &str = "\
; jump
sfx jump 2      ; two ticks a step
C4 15
E4 12
G4 9 4
- 3
3650 7

sfx Blip
A4 7
";

#[test]
fn notes_match_the_user_guide_table() {
    // The guide's C major scale: middle C to the C above.
    let scale = ["C4", "D4", "E4", "F4", "G4", "A4", "B4", "C5"];
    let pitches: Vec<u16> = scale
        .iter()
        .map(|name| note_pitch(parse_note(name).unwrap()).unwrap())
        .collect();
    assert_eq!(pitches, [3349, 3431, 3503, 3537, 3598, 3652, 3701, 3723]);
    assert_eq!(parse_note("C4"), Some(60));
    assert_eq!(parse_note("c#4"), parse_note("Db4"));
    assert_eq!(parse_note("H4"), None);
    assert_eq!(note_name(61), "C#4");
    assert_eq!(pitch_text(3652), "A4");
    assert_eq!(pitch_text(3650), "3650");
    assert_eq!(nearest_note(3650), 69);
    // The lowest pitch is about 47.7 Hz: G1 (49 Hz) fits, F#1 does not.
    assert!(note_pitch(parse_note("G1").unwrap()).is_some());
    assert!(note_pitch(parse_note("F#1").unwrap()).is_none());
}

#[test]
fn parses_and_writes_back() {
    let file = parse(JUMP).unwrap();
    let jump = &file.effects[0];
    assert_eq!((jump.name.as_str(), jump.speed, jump.line), ("JUMP", 2, 2));
    assert_eq!(jump.steps.len(), 5);
    assert_eq!(
        jump.steps[0],
        SfxStep {
            pitch: Some(3349),
            volume: 15,
            ticks: 2,
            line: 3
        }
    );
    assert_eq!(jump.steps[2].ticks, 4);
    assert_eq!(jump.steps[3].pitch, None);
    assert_eq!(jump.steps[3].ticks, 3);
    assert_eq!(jump.ticks(), 2 + 2 + 4 + 3 + 2);
    assert_eq!(jump.step_at(0), Some(0));
    assert_eq!(jump.step_at(4), Some(2));
    assert_eq!(jump.step_at(13), None);
    assert_eq!(file.effects[1].speed, 1);

    let text = file.to_text();
    assert_eq!(
        text,
        "sfx JUMP 2\nC4 15\nE4 12\nG4 9 4\n- 3\n3650 7\n\nsfx BLIP 1\nA4 7\n"
    );
    let again = parse(&text).unwrap();
    assert_eq!(again.effects[0].steps.len(), 5);
    assert_eq!(again.effects[0].steps[4].pitch, Some(3650));
}

#[test]
fn reports_errors_at_their_line() {
    let error = |text: &str| parse(text).unwrap_err();
    assert_eq!(error("C4 7\n").line, 1);
    assert_eq!(error("sfx A\nC4 16\n").line, 2);
    assert_eq!(error("sfx A\nC4 7 0\n").line, 2);
    assert_eq!(error("sfx A\nC4 7 255\n").line, 2);
    assert_eq!(error("sfx A\n4095 7\n").line, 2);
    assert_eq!(error("sfx A\nC0 7\n").line, 2);
    assert_eq!(error("sfx A\nX4 7\n").line, 2);
    assert_eq!(error("sfx A\n\nsfx a\n").line, 3);
    assert_eq!(error("sfx 1A\n").line, 1);
}

#[test]
fn tables_and_basic_add_the_tick_the_rom_takes_off() {
    let file = parse("sfx BEEP 3\nC4 7\n- 2\nA4 15 5\n").unwrap();
    let lines: Vec<String> = asm_lines(&file).into_iter().map(|(_, text)| text).collect();
    assert_eq!(
        lines,
        [
            "BEEP_LEN EQU 3",
            "BEEP:",
            " DB 4,7",
            " DW 3349",
            " DB 3,0",
            " DW 4095",
            " DB 5,15",
            " DW 3652",
            " DB 0",
        ]
    );
    assert_eq!(
        basic_lines(&file.effects[0], 100, 10),
        [
            "100 SOUND PITCH 3349,VOLUME 7,DURATION 4;PITCH 4095,VOLUME 0,DURATION 3;\
         PITCH 3652,VOLUME 15,DURATION 5",
        ]
    );
    let long = parse("sfx L\nC4 7\nC4 7\nC4 7\nC4 7\n").unwrap();
    let basic = basic_lines(&long.effects[0], 10, 10);
    assert_eq!(basic.len(), 2);
    assert!(basic[1].starts_with("20 SOUND;PITCH 3349,VOLUME 7,DURATION 1"));
}

#[test]
fn renders_each_step_for_its_length() {
    // A4 is about 440 Hz: count rising edges over its 10 ticks (200 ms).
    let sfx = parse("sfx A\nA4 15 10\n- 5\n").unwrap().effects.remove(0);
    let samples = render(&sfx);
    let rate = crate::sound::AUDIO_SAMPLE_RATE as usize;
    // 17 ticks in all, the rest and the tail included.
    assert_eq!(samples.len(), 17 * rate / 50);
    let tone = &samples[..rate / 5];
    let rising = tone
        .windows(2)
        .filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0)
        .count();
    assert!((86..=90).contains(&rising), "{rising} cycles in 200 ms");
    let quiet = &samples[rate / 5 + rate / 50..];
    assert!(quiet.iter().all(|sample| sample.abs() < 0.05));
}
