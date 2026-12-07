use super::*;

fn assert_all_released(key: &Key) {
    assert_eq!(key.state, [0xFF; 11]);
    assert_eq!(key.mod_state, 0);
}

#[test]
fn synthesized_shift_is_released_with_host_key() {
    let mut key = Key::new();

    key.key_down(65);
    key.key_press('A');
    assert_ne!(key.state, [0xFF; 11]);

    key.key_up(65);
    assert_all_released(&key);
}

#[test]
fn early_physical_shift_release_does_not_leave_matrix_keys_stuck() {
    let mut key = Key::new();

    key.key_down(KC_SHIFT);
    key.key_down(65);
    key.key_press('a');
    key.key_up(KC_SHIFT);
    key.key_up(65);

    assert_all_released(&key);
}

#[test]
fn altgr_character_mapping_releases_cleanly() {
    let mut key = Key::new();

    key.key_down(KC_ALTGR);
    key.key_down(81);
    key.key_press('@');
    key.key_up(81);
    key.key_up(KC_ALTGR);

    assert_all_released(&key);
}

#[test]
fn f9_and_insert_press_ins_and_leave_backtick_typeable() {
    for code in [120, 45] {
        let mut key = Key::new();
        key.key_down(code);
        assert_eq!(key.state[8], 0xFF & !1);
        key.key_up(code);
        assert_all_released(&key);
    }

    let mut key = Key::new();
    key.key_down(192);
    key.key_press('`');
    assert_eq!(key.state[8], 0xFF);
    assert_ne!(key.state[2], 0xFF);
    key.key_up(192);
    assert_all_released(&key);
}

#[test]
fn press_char_types_without_a_host_key_and_releases_cleanly() {
    let mut key = Key::new();

    let code = key.press_char('a');
    assert_ne!(key.state, [0xFF; 11]);
    key.key_up(code);
    assert_all_released(&key);

    // Synthesized Shift for an uppercase character is released with it.
    let code = key.press_char('A');
    assert_eq!(key.state[6] & (1 << 3), 0);
    key.key_up(code);
    assert_all_released(&key);
}

#[test]
fn press_char_is_independent_of_cached_host_key_mappings() {
    let mut key = Key::new();

    // Physical KeyA (code 65) typing 'a' caches 'a' under code 65 and marks
    // 'a' as mapped; neither may affect a later soft-keyboard 'A' or 'a'.
    key.key_down(65);
    key.key_press('a');
    let a_state = key.state;
    key.key_up(65);
    assert_all_released(&key);

    let code = key.press_char('a');
    assert_eq!(key.state, a_state);
    key.key_up(code);
    assert_all_released(&key);

    let code = key.press_char('A');
    assert_eq!(
        key.state[6] & (1 << 3),
        0,
        "uppercase needs synthesized Shift"
    );
    key.key_up(code);
    assert_all_released(&key);
}

#[test]
fn press_char_maps_return_and_backspace() {
    let mut key = Key::new();

    for ch in ['\r', '\n', '\x08', ' '] {
        let code = key.press_char(ch);
        assert_ne!(key.state, [0xFF; 11], "{ch:?} should press a key");
        key.key_up(code);
        assert_all_released(&key);
    }
}

#[test]
fn key_typer_holds_releases_and_separates_repeated_characters() {
    let mut typer = KeyTyper::default();
    typer.push_str("ll");

    assert_eq!(typer.step(), TypedKeyStep::Press('l'));
    typer.pressed(7);
    for _ in 1..TYPED_KEY_HOLD_FRAMES {
        assert_eq!(typer.step(), TypedKeyStep::Idle);
    }
    assert_eq!(typer.step(), TypedKeyStep::Release(7));
    for _ in 0..TYPED_KEY_GAP_FRAMES {
        assert_eq!(typer.step(), TypedKeyStep::Idle);
    }
    assert_eq!(typer.step(), TypedKeyStep::Press('l'));
    typer.pressed(7);
    assert_eq!(typer.clear(), Some(7));
    assert_eq!(typer.step(), TypedKeyStep::Idle);
}

fn read(key: &mut Key, row: u8) -> u8 {
    key.select_row(row);
    key.read_row()
}

#[test]
fn joystick_ports_clear_bits_on_rows_8_and_9() {
    let mut key = Key::new();
    key.set_joystick(0, JOY_UP | JOY_FIRE);
    key.set_joystick(1, JOY_LEFT | JOY_ACCEL);
    assert_eq!(read(&mut key, 8), !(JOY_UP | JOY_FIRE));
    assert_eq!(read(&mut key, 9), !(JOY_LEFT | JOY_ACCEL));
    assert_eq!(read(&mut key, 7), 0xFF);
    assert_eq!(key.state, [0xFF; 11], "the key matrix itself is untouched");
}

#[test]
fn joystick_mask_ignores_non_joystick_bits_and_ports() {
    let mut key = Key::new();
    key.set_joystick(0, 0xFF);
    key.set_joystick(2, JOY_UP);
    assert_eq!(read(&mut key, 8), !JOY_MASK, "Ins (column 0) stays a key");
    assert_eq!(read(&mut key, 10), 0xFF);
}

#[test]
fn joystick_and_arrow_key_combine_and_release_independently() {
    let mut key = Key::new();
    key.key_down(38); // Up arrow: row 8, column 1
    key.set_joystick(0, JOY_UP | JOY_RIGHT);
    for _ in 0..JOY_HOLD_FRAMES {
        key.joystick_frame();
    }
    key.set_joystick(0, JOY_RIGHT);
    assert_eq!(
        read(&mut key, 8),
        !(JOY_UP | JOY_RIGHT),
        "arrow still holds Up"
    );
    key.key_up(38);
    assert_eq!(read(&mut key, 8), !JOY_RIGHT);
    key.reset();
    assert_eq!(key.joystick(0), JOY_RIGHT, "machine reset keeps the stick");
    key.release_joysticks();
    assert_eq!(read(&mut key, 8), 0xFF);
}

#[test]
fn joystick_tap_lasts_the_minimum_hold() {
    let mut key = Key::new();
    key.set_joystick(1, JOY_FIRE);
    key.set_joystick(1, 0);
    for _ in 0..JOY_HOLD_FRAMES {
        assert_eq!(read(&mut key, 9), !JOY_FIRE, "a tap is still down");
        key.joystick_frame();
    }
    assert_eq!(read(&mut key, 9), 0xFF);

    key.set_joystick(1, JOY_FIRE);
    for _ in 0..JOY_HOLD_FRAMES + 2 {
        key.joystick_frame();
    }
    assert_eq!(
        read(&mut key, 9),
        !JOY_FIRE,
        "a long press lasts while held"
    );
    key.set_joystick(1, 0);
    assert_eq!(
        read(&mut key, 9),
        0xFF,
        "and releases at once after the hold"
    );
}
