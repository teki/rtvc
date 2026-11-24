use super::*;

const SHIP: &str = "\
; ship
mode 4
palette SHIP_PAL 0 12 10 9   ; green, red, blue

sprite ship 8x2
..1111..
.322221.
";

#[test]
fn parses_and_writes_back() {
    let file = parse(SHIP).unwrap();
    assert_eq!(file.mode, GfxMode::Four);
    let palette = file.palette.as_ref().unwrap();
    assert_eq!(palette.name.as_deref(), Some("SHIP_PAL"));
    assert_eq!(palette.colors, [0, 12, 10, 9]);
    let ship = &file.sprites[0];
    assert_eq!(
        (ship.name.as_str(), ship.width, ship.height),
        ("SHIP", 8, 2)
    );
    assert_eq!(ship.line, 5);
    assert_eq!(ship.row_lines, [6, 7]);
    assert_eq!(ship.get(1, 1), 3);
    let text = file.to_text();
    assert_eq!(
        text,
        "mode 4\npalette SHIP_PAL 0 12 10 9\n\nsprite SHIP 8x2\n..1111..\n.322221.\n"
    );
    let again = parse(&text).unwrap();
    assert_eq!(again.sprites[0].pixels, ship.pixels);
}

#[test]
fn packs_each_mode_like_the_video_hardware() {
    // 2 colours: bit 7 is the leftmost pixel.
    assert_eq!(pack_byte(GfxMode::Two, &[1, 0, 0, 0, 0, 0, 0, 1]), 0x81);
    // 4 colours: pixel 0 = bit 7 (low) and bit 3 (high).
    assert_eq!(pack_byte(GfxMode::Four, &[1, 2, 3, 0]), 0b1010_0110);
    // 16 colours: left IGRB on bits 7,5,3,1, right on 6,4,2,0.
    assert_eq!(pack_byte(GfxMode::Sixteen, &[15, 0]), 0xAA);
    assert_eq!(pack_byte(GfxMode::Sixteen, &[0, 9]), 0x41);
    for mode in GfxMode::ALL {
        for byte in 0..=255u8 {
            assert_eq!(pack_byte(mode, &unpack_byte(mode, byte)), byte);
        }
    }
    assert_eq!(port_value(15), 0x55);
    assert_eq!(port_value(12), 0x50);
    assert_eq!(color_rgb(10), [0xFF, 0, 0]);
    assert_eq!(color_rgb(4), [0, 0x7F, 0]);
}

#[test]
fn errors_name_the_line() {
    let err = |text: &str| parse(text).unwrap_err();
    assert_eq!(err("mode 3\n").message, "mode must be 2, 4 or 16");
    let e = err("mode 4\nsprite A 6x1\n......\n");
    assert_eq!(e.line, 2);
    assert!(e.message.contains("multiple of 4"), "{e}");
    let e = err("mode 2\nsprite A 8x1\n...2....\n");
    assert_eq!(
        (e.line, e.message.as_str()),
        (3, "pixel 2 is out of range in 2-colour mode")
    );
    let e = err("mode 4\nsprite A 4x2\n....\nsprite B 4x1\n");
    assert_eq!(
        (e.line, e.message.as_str()),
        (4, "sprite A has 1 of 2 rows")
    );
    let e = err("mode 4\nsprite A 4x1\n.....\n");
    assert_eq!(e.line, 3);
    assert_eq!(err("mode 4\n....\n").message, "pixel row outside a sprite");
    assert_eq!(
        err("mode 4\npalette 0 1\n").message,
        "a 4-colour palette needs 4 colours"
    );
    assert_eq!(
        err("mode 16\npalette 0 1\n").message,
        "16-colour mode has no palette"
    );
    let e = err("mode 4\nsprite A 4x1\n....\nsprite a 4x1\n....\n");
    assert_eq!((e.line, e.message.as_str()), (4, "duplicate name A"));
    assert_eq!(err("sprite A 4x1\n").message, "sprite before mode");
    assert_eq!(err("; nothing\n").message, "missing mode line");
}

#[test]
fn asm_lines_follow_the_gfx_lines() {
    let lines = asm_lines(&parse(SHIP).unwrap());
    assert_eq!(
        lines,
        [
            (3, "SHIP_PAL: DB 0,80,68,65".to_string()),
            (5, "SHIP_W EQU 8".to_string()),
            (5, "SHIP_H EQU 2".to_string()),
            (5, "SHIP_BW EQU 2".to_string()),
            (5, "SHIP:".to_string()),
            (6, " DB 48,192".to_string()),
            (7, " DB 71,44".to_string()),
        ]
    );
}
