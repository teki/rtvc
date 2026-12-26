use super::*;

/// R0..R9 for a small 10-character, 8-row, 1-raster frame with VSYNC on row 4.
fn configure(crtc: &mut Crtc, r3: u8) {
    for (index, value) in [9, 4, 6, r3, 7, 0, 4, 4, 0, 0].into_iter().enumerate() {
        crtc.select(index as u8);
        crtc.write(value);
    }
}

/// Lengths of the HSYNC and VSYNC pulses seen over two frames, in character
/// clocks and lines.
fn sync_lengths(crtc: &mut Crtc) -> (usize, usize) {
    let (mut hsync, mut vsync_lines) = (0, 0);
    let (mut max_hsync, mut max_vsync) = (0, 0);
    for _ in 0..2 * 10 * 8 {
        let tick = crtc.tick();
        hsync = if tick.raw_hsync { hsync + 1 } else { 0 };
        max_hsync = usize::max(max_hsync, hsync);
        if tick.line_start {
            vsync_lines = if tick.raw_vsync { vsync_lines + 1 } else { 0 };
            max_vsync = usize::max(max_vsync, vsync_lines);
        }
    }
    (max_hsync, max_vsync)
}

#[test]
fn mc6845_vsync_is_always_16_lines() {
    let mut crtc = Crtc::new(CrtcVariant::Mc6845);
    configure(&mut crtc, 0x22);
    // The 8-line frame retriggers VSYNC before 16 lines expire.
    let (hsync, vsync) = sync_lengths(&mut crtc);
    assert_eq!(hsync, 2);
    assert!(vsync > 2);
}

#[test]
fn hd6845s_vsync_width_comes_from_r3_high_nibble() {
    let mut crtc = Crtc::new(CrtcVariant::Hd6845s);
    configure(&mut crtc, 0x22);
    assert_eq!(sync_lengths(&mut crtc), (2, 2));
}

#[test]
fn zero_hsync_width_differs_by_variant() {
    let mut mc = Crtc::new(CrtcVariant::Mc6845);
    configure(&mut mc, 0x20);
    // Sixteen clocks overrun the 10-clock line and retrigger at R2.
    assert!(sync_lengths(&mut mc).0 >= 10);

    let mut hd = Crtc::new(CrtcVariant::Hd6845s);
    configure(&mut hd, 0x20);
    assert_eq!(sync_lengths(&mut hd).0, 0);
}

#[test]
fn write_only_registers_read_back_by_variant() {
    let mut mc = Crtc::new(CrtcVariant::Mc6845);
    let mut hd = Crtc::new(CrtcVariant::Hd6845s);
    for crtc in [&mut mc, &mut hd] {
        crtc.select(12);
        crtc.write(0xF0);
    }
    assert_eq!(mc.read(), 0x30);
    assert_eq!(hd.read(), 0x30);
    mc.select(1);
    hd.select(1);
    assert_eq!(mc.read(), 0xFF);
    assert_eq!(hd.read(), 0x00);
}

/// The CPC's HD6845S path must not change with MC6845 work. The digest was
/// taken from the code before the two variants were separated, over a run of
/// random live register writes.
#[test]
fn hd6845s_output_is_frozen() {
    let mut crtc = Crtc::new(CrtcVariant::Hd6845s);
    let mut seed = 0x1234_5678u32;
    let mut random = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    let mut digest = 0xcbf2_9ce4_8422_2325u64;
    let firmware = [
        63, 40, 46, 0x8e, 38, 0, 25, 30, 0, 7, 0, 7, 0x30, 0, 0x30, 5,
    ];
    for clock in 0..400_000u32 {
        if clock % 40_000 == 0 {
            for (index, value) in firmware.into_iter().enumerate() {
                crtc.select(index as u8);
                crtc.write(value);
            }
        } else if clock % 40_000 > 20_000 && random() % 200 == 0 {
            let index = (random() % 16) as u8;
            crtc.select(index);
            crtc.write(random() as u8 & if index == 0 { 0x3f } else { 0x1f });
        }
        let tick = crtc.tick();
        let sample = tick.ma as u64
            | (tick.ra as u64) << 16
            | (tick.display_enable as u64) << 24
            | (tick.raw_hsync as u64) << 25
            | (tick.raw_vsync as u64) << 26
            | (tick.line_start as u64) << 27
            | (tick.cursor as u64) << 28;
        digest = (digest ^ sample).wrapping_mul(0x0000_0100_0000_01b3);
    }
    assert_eq!(digest, 1769903067380977761);
}

// MC6845 pin-level tests. "Datasheet" is Motorola's MC6845 data sheet.
// "Compendium" is the Amstrad CPC CRTC Compendium's account of the MC6845
// ("CRTC 2"); it fills in what the datasheet leaves open and has not been confirmed on a TVC. Section numbers
// are those of v1.8.

/// R0..R15 as the TVC firmware sets them.
const TVC: [u8; 16] = [
    99, 64, 75, 0x32, 77, 2, 60, 66, 0, 3, 3, 3, 0, 0, 0x0e, 0xff,
];

fn set(crtc: &mut Crtc, index: u8, value: u8) {
    crtc.select(index);
    crtc.write(value);
}

fn tvc_crtc(changes: &[(u8, u8)]) -> Crtc {
    let mut crtc = Crtc::new(CrtcVariant::Mc6845);
    for (index, value) in TVC.into_iter().enumerate() {
        set(&mut crtc, index as u8, value);
    }
    for &(index, value) in changes {
        set(&mut crtc, index, value);
    }
    crtc
}

/// Runs until the next character is `(C4, C9, C0)`.
fn run_to(crtc: &mut Crtc, position: (u16, u16, u16)) {
    for _ in 0..1_000_000 {
        if crtc.position() == position {
            return;
        }
        crtc.tick();
    }
    panic!("{position:?} not reached, at {:?}", crtc.position());
}

/// The rest of the current line, up to the next C0=0.
fn line(crtc: &mut Crtc) -> Vec<CrtcTick> {
    let mut ticks = vec![crtc.tick()];
    while crtc.position().2 != 0 {
        ticks.push(crtc.tick());
    }
    ticks
}

/// Lines until the next frame's first character, from the start of a line.
fn lines_to_frame_end(crtc: &mut Crtc) -> usize {
    let mut lines = 0;
    loop {
        line(crtc);
        lines += 1;
        if crtc.position() == (0, 0, 0) {
            return lines;
        }
        assert!(lines < 10_000, "the frame never ends");
    }
}

fn displayed(ticks: &[CrtcTick]) -> usize {
    ticks.iter().filter(|tick| tick.display_enable).count()
}

/// Clocks at which VS rises and falls, counted from now.
fn vsync_edges(crtc: &mut Crtc, clocks: usize) -> Vec<(usize, bool)> {
    let mut level = crtc.vsync();
    let mut edges = Vec::new();
    for clock in 0..clocks {
        let next = crtc.tick().raw_vsync;
        if next != level {
            edges.push((clock, next));
            level = next;
        }
    }
    edges
}

/// Datasheet: R0 and R4 hold the total minus one, R5 adds scan lines, R9 is
/// the highest raster address, R1 and R6 give the displayed area.
#[test]
fn firmware_frame_is_100_clocks_by_314_lines() {
    let mut crtc = tvc_crtc(&[]);
    for _frame in 0..2 {
        for number in 0..314u16 {
            let ticks = line(&mut crtc);
            assert_eq!(ticks.len(), 100);
            let (row, raster) = (number / 4, number % 4);
            for (c0, tick) in ticks.iter().enumerate() {
                assert_eq!(tick.ma, row * 64 + c0 as u16, "line {number} C0={c0}");
                assert_eq!(tick.ra as u16, raster);
                assert_eq!(tick.display_enable, row < 60 && c0 < 64);
                assert_eq!(tick.raw_hsync, (75..77).contains(&c0));
                assert_eq!(tick.raw_vsync, (264..280).contains(&number));
                assert_eq!(tick.cursor, (number, c0) == (239, 63));
            }
        }
        assert_eq!(crtc.position(), (0, 0, 0));
    }
}

/// Datasheet: the vertical sync width is fixed at 16 scan lines.
#[test]
fn mc6845_vsync_is_16_lines_whatever_r3_holds() {
    for r3 in [0x02, 0x32, 0xf2] {
        let mut crtc = tvc_crtc(&[(3, r3)]);
        assert_eq!(
            vsync_edges(&mut crtc, 31_400),
            [(26_400, true), (28_000, false)]
        );
    }
}

/// Datasheet (later edition): MA and RA run on during vertical retrace.
/// Compendium: C4 keeps counting through vertical adjust.
#[test]
fn adjust_lines_are_a_further_row() {
    let mut crtc = tvc_crtc(&[]);
    run_to(&mut crtc, (78, 0, 0));
    assert!(crtc.in_adjust());
    for raster in 0..2 {
        assert_eq!(crtc.position(), (78, raster, 0));
        let ticks = line(&mut crtc);
        assert_eq!(ticks[0].ma, 0x1380);
        assert_eq!(displayed(&ticks), 0);
    }
    assert_eq!(crtc.position(), (0, 0, 0));
}

/// Compendium: rows reached in adjust match R6 and R7 like any other.
#[test]
fn adjust_row_can_display_and_start_vsync() {
    let mut crtc = tvc_crtc(&[(5, 6), (6, 79), (7, 78)]);
    run_to(&mut crtc, (78, 0, 0));
    let ticks = line(&mut crtc);
    assert_eq!(displayed(&ticks), 64);
    assert!(ticks[0].raw_vsync);
    run_to(&mut crtc, (79, 0, 0));
    assert_eq!(displayed(&line(&mut crtc)), 0);
}

/// Datasheet: R12-R13 give the first address after vertical blanking.
/// Compendium: they are taken at C0=R1 of the frame's last line.
#[test]
fn start_address_is_taken_at_r1_of_the_last_line() {
    // With adjust the last line is (78, 1); without it, (77, 3).
    for (r5, row, raster) in [(2, 78, 1), (0, 77, 3)] {
        for (c0, taken) in [(63, true), (64, true), (65, false)] {
            let mut crtc = tvc_crtc(&[(5, r5)]);
            run_to(&mut crtc, (row, raster, c0));
            set(&mut crtc, 12, 0x02);
            run_to(&mut crtc, (0, 0, 0));
            let expected = if taken { 0x0200 } else { 0 };
            assert_eq!(crtc.tick().ma, expected, "R5={r5} C0={c0}");
            run_to(&mut crtc, (1, 0, 0));
            run_to(&mut crtc, (0, 0, 0));
            assert_eq!(crtc.tick().ma, 0x0200, "one frame later");
        }
    }
}

/// Datasheet: as above. A running frame keeps its address.
#[test]
fn start_address_write_at_frame_start_waits_for_the_next_frame() {
    let mut crtc = tvc_crtc(&[]);
    crtc.tick();
    run_to(&mut crtc, (0, 0, 0));
    set(&mut crtc, 12, 0x02);
    assert_eq!(crtc.tick().ma, 0);
    run_to(&mut crtc, (1, 0, 0));
    assert_eq!(crtc.tick().ma, 64);
    run_to(&mut crtc, (0, 0, 0));
    assert_eq!(crtc.tick().ma, 0x0200);
}

/// Compendium: the next row's address is MA when C0 meets R1 on the row's
/// last raster, so only the R1 in force at that point counts.
#[test]
fn row_address_follows_r1_at_the_match() {
    let mut crtc = tvc_crtc(&[]);
    run_to(&mut crtc, (0, 3, 10));
    set(&mut crtc, 1, 40);
    run_to(&mut crtc, (0, 3, 41));
    set(&mut crtc, 1, 64);
    run_to(&mut crtc, (0, 3, 65));
    set(&mut crtc, 1, 80);
    run_to(&mut crtc, (0, 3, 81));
    set(&mut crtc, 1, 64);
    run_to(&mut crtc, (1, 0, 0));
    assert_eq!(crtc.tick().ma, 80, "the last match wins");

    let mut crtc = tvc_crtc(&[]);
    run_to(&mut crtc, (0, 3, 65));
    set(&mut crtc, 1, 32);
    run_to(&mut crtc, (1, 0, 0));
    assert_eq!(crtc.tick().ma, 64, "too late for this row");
}

/// The datasheet requires R0 > R1. Compendium: with R1 > R0 no row address is
/// saved, and DE still drops for the end of the line.
#[test]
fn r1_beyond_r0_repeats_the_row_and_borders_the_last_character() {
    let mut crtc = tvc_crtc(&[(1, 100)]);
    crtc.tick();
    set(&mut crtc, 12, 0x02);
    for position in [(1, 0, 0), (40, 2, 0), (0, 0, 0)] {
        run_to(&mut crtc, position);
        let ticks = line(&mut crtc);
        assert_eq!(ticks[0].ma, 0);
        assert_eq!(displayed(&ticks), 99);
        assert!(!ticks[99].display_enable);
    }
}

/// Datasheet: R1 is the number of displayed characters. Compendium 17.4.3:
/// the saved address is then due at C0=0 and never moves on, and at the start
/// of a frame R12-R13 are only ANDed into it.
#[test]
fn r1_zero_blanks_the_line_and_holds_the_address() {
    let mut crtc = tvc_crtc(&[(1, 0)]);
    for _ in 0..240 {
        let ticks = line(&mut crtc);
        assert_eq!(displayed(&ticks), 0);
        assert_eq!((ticks[0].ma, ticks[99].ma), (0, 99));
    }
    set(&mut crtc, 12, 0x02);
    run_to(&mut crtc, (0, 0, 0));
    assert_eq!(crtc.tick().ma, 0, "no bit can be set");

    let mut crtc = tvc_crtc(&[(12, 0x03)]);
    line(&mut crtc);
    set(&mut crtc, 1, 0);
    set(&mut crtc, 12, 0x02);
    run_to(&mut crtc, (77, 3, 0));
    assert_eq!(crtc.tick().ma, 0x0300);
    run_to(&mut crtc, (0, 0, 0));
    assert_eq!(crtc.tick().ma, 0x0200, "bits can be cleared");
}

/// Compendium: R1 is compared on every character.
#[test]
fn r1_written_within_a_line() {
    let mut crtc = tvc_crtc(&[]);
    run_to(&mut crtc, (5, 0, 20));
    set(&mut crtc, 1, 20);
    assert_eq!(displayed(&line(&mut crtc)), 0, "seen by the same character");
    run_to(&mut crtc, (6, 0, 20));
    let mut crtc = tvc_crtc(&[]);
    run_to(&mut crtc, (5, 0, 21));
    set(&mut crtc, 1, 20);
    assert_eq!(displayed(&line(&mut crtc)), 99 - 21, "match already missed");
}

/// Datasheet: R6 is the number of displayed rows. Compendium: a match turns
/// the display off until the next frame.
#[test]
fn r6_match_turns_display_off_for_the_frame() {
    let mut crtc = tvc_crtc(&[]);
    run_to(&mut crtc, (10, 1, 30));
    set(&mut crtc, 6, 10);
    assert_eq!(displayed(&line(&mut crtc)), 0);
    set(&mut crtc, 6, 60);
    assert_eq!(displayed(&line(&mut crtc)), 0);
    run_to(&mut crtc, (11, 0, 0));
    assert_eq!(displayed(&line(&mut crtc)), 0);
    run_to(&mut crtc, (0, 0, 0));
    assert_eq!(displayed(&line(&mut crtc)), 64);
}

/// Compendium 18.3.2: with R6=0, DE on the frame's first line is high in the
/// first half of each character and low in the second. The TVC samples the
/// second, so the line is border. Raising R6 brings the paper back on that
/// line, but once C0 meets R1 the display is off for the frame.
#[test]
fn r6_zero_on_the_first_line() {
    let mut crtc = tvc_crtc(&[(6, 0)]);
    assert_eq!(displayed(&line(&mut crtc)), 0);
    assert_eq!(displayed(&line(&mut crtc)), 0);

    let mut crtc = tvc_crtc(&[(6, 0)]);
    run_to(&mut crtc, (0, 0, 20));
    set(&mut crtc, 6, 60);
    assert_eq!(displayed(&line(&mut crtc)), 64 - 20);
    assert_eq!(displayed(&line(&mut crtc)), 0);

    let mut crtc = tvc_crtc(&[(1, 100), (6, 0)]);
    run_to(&mut crtc, (0, 0, 20));
    set(&mut crtc, 6, 60);
    line(&mut crtc);
    assert_eq!(displayed(&line(&mut crtc)), 99, "C0 did not meet R1");
}

/// Compendium 12.4.1: the end of the frame is decided at C0=0 and then kept.
#[test]
fn frame_end_survives_r4_and_r9_writes() {
    for (index, value) in [(4, 100), (9, 7)] {
        let mut crtc = tvc_crtc(&[(5, 0)]);
        run_to(&mut crtc, (77, 3, 1));
        set(&mut crtc, index, value);
        line(&mut crtc);
        assert_eq!(crtc.position(), (0, 0, 0));

        // 11.2.5: with adjust lines to come, C9 still follows the new R9.
        let mut crtc = tvc_crtc(&[]);
        run_to(&mut crtc, (77, 3, 1));
        set(&mut crtc, index, value);
        line(&mut crtc);
        assert!(crtc.in_adjust());
        let next = if index == 9 { (77, 4, 0) } else { (78, 0, 0) };
        assert_eq!(crtc.position(), next);
        assert_eq!(lines_to_frame_end(&mut crtc), 2);
    }
}

/// Compendium 12.4.1: a line cannot end the frame if the previous one did, so
/// frames of one line fail and C4 runs on. R9 changed during the end of HSYNC
/// and restored after it gets around that (12.4.2).
#[test]
fn one_line_frames_do_not_repeat() {
    let one_line = [(4, 0), (5, 0), (9, 0)];
    let mut crtc = tvc_crtc(&one_line);
    line(&mut crtc);
    assert_eq!(crtc.position(), (0, 0, 0));
    line(&mut crtc);
    assert_eq!(crtc.position(), (1, 0, 0));

    let mut crtc = tvc_crtc(&one_line);
    line(&mut crtc);
    for _ in 0..3 {
        run_to(&mut crtc, (0, 0, 76));
        set(&mut crtc, 9, 1);
        crtc.tick();
        set(&mut crtc, 9, 0);
        line(&mut crtc);
        assert_eq!(crtc.position(), (0, 0, 0));
    }
}

/// Compendium: an R4 or R9 write arms the frame end outside HSYNC only, and
/// not on the frame's first line.
#[test]
fn r4_and_r9_writes_can_end_the_frame() {
    // (register, value, row, raster) with R5=0
    for (index, value, row, raster) in [(4, 20, 20, 3), (9, 1, 77, 1)] {
        for (c0, arms) in [(30, true), (75, false), (76, false), (77, true)] {
            let mut crtc = tvc_crtc(&[(5, 0)]);
            run_to(&mut crtc, (row, raster, c0));
            set(&mut crtc, index, value);
            line(&mut crtc);
            let next = if arms { (0, 0, 0) } else { (row + 1, 0, 0) };
            assert_eq!(crtc.position(), next, "R{index} at C0={c0}");
        }
    }
    let mut crtc = tvc_crtc(&[(5, 0), (9, 0)]);
    run_to(&mut crtc, (0, 0, 30));
    set(&mut crtc, 4, 0);
    line(&mut crtc);
    assert_eq!(crtc.position(), (1, 0, 0));
}

/// Compendium: C5 is compared for equality and is 5 bits wide.
#[test]
fn r5_written_during_adjust() {
    let mut crtc = tvc_crtc(&[(5, 10)]);
    run_to(&mut crtc, (79, 0, 0)); // C5=4
    set(&mut crtc, 5, 5);
    assert_eq!(lines_to_frame_end(&mut crtc), 1);

    let mut crtc = tvc_crtc(&[(5, 10)]);
    run_to(&mut crtc, (79, 0, 0));
    set(&mut crtc, 5, 2);
    assert_eq!(lines_to_frame_end(&mut crtc), 30); // C5=4..31, 0, 1
}

/// The datasheet gives the register widths; compendium: the counters are
/// compared for equality and wrap.
#[test]
fn lowered_r9_and_r4_let_the_counters_wrap() {
    let mut crtc = tvc_crtc(&[(9, 7)]);
    run_to(&mut crtc, (10, 5, 0));
    set(&mut crtc, 9, 3);
    let mut rasters = Vec::new();
    while crtc.position().0 == 10 {
        rasters.push(line(&mut crtc)[0].ra);
    }
    let expected: Vec<u8> = (5..32).chain(0..4).collect();
    assert_eq!(rasters, expected);

    let mut crtc = tvc_crtc(&[]);
    run_to(&mut crtc, (50, 0, 0));
    set(&mut crtc, 4, 20);
    // Rows 50-127, then 0-20 and two adjust lines.
    let mut lines = 0;
    while !crtc.in_adjust() {
        line(&mut crtc);
        lines += 1;
    }
    assert_eq!(lines, (78 + 21) * 4);
}

/// Compendium: C0 never runs past R0.
#[test]
fn lowered_r0_ends_the_line_at_once() {
    let mut crtc = tvc_crtc(&[]);
    run_to(&mut crtc, (3, 0, 90));
    set(&mut crtc, 0, 80);
    assert_eq!(line(&mut crtc).len(), 1);
    assert_eq!(line(&mut crtc).len(), 81);
}

/// Outside the datasheet's R2+R3 < R0. Compendium 15.6: with HSYNC on C0=0,
/// DE stays off and C4 runs past R4. VSYNC is lost one character earlier, when
/// HSYNC ends just before C0=0, but appears with R2=0.
#[test]
fn hsync_at_the_line_start() {
    // (R2, R3, HSYNC on C0=0, VSYNC)
    for (r2, r3, covers, vsync) in [
        (97, 2, false, true),
        (98, 2, false, false),
        (98, 3, true, false),
        (0, 6, true, true),
    ] {
        let mut crtc = tvc_crtc(&[(2, r2), (3, r3)]);
        line(&mut crtc);
        let expected = if covers { 0 } else { 64 };
        assert_eq!(displayed(&line(&mut crtc)), expected, "R2={r2} R3={r3}");
        run_to(&mut crtc, (66, 0, 0));
        assert_eq!(!vsync_edges(&mut crtc, 1_700).is_empty(), vsync);
        run_to(&mut crtc, (78, 0, 0));
        assert_eq!(crtc.in_adjust(), !covers);
    }
}

/// Datasheet: R7 is the row of the vertical sync. Compendium: C4 is compared
/// on every character, and the pulse is counted in line ends.
#[test]
fn vsync_starting_within_a_line_ends_early() {
    let mut crtc = tvc_crtc(&[]);
    run_to(&mut crtc, (10, 1, 30));
    set(&mut crtc, 7, 10);
    assert_eq!(vsync_edges(&mut crtc, 5_000), [(0, true), (1_570, false)]);
}

/// Compendium: R7 has no effect while the pulse runs.
#[test]
fn r7_writes_during_vsync_are_ignored() {
    let mut crtc = tvc_crtc(&[]);
    run_to(&mut crtc, (66, 1, 0));
    set(&mut crtc, 7, 68);
    assert_eq!(vsync_edges(&mut crtc, 4_000), [(1_500, false)]);
}

/// Compendium 16.3: C4 = R7 gives one pulse until the equality ends.
#[test]
fn vsync_does_not_repeat_while_c4_stays_on_r7() {
    // C4 stays 0 in frames of one row.
    let mut crtc = tvc_crtc(&[(4, 0), (5, 0), (9, 19), (7, 0)]);
    assert_eq!(vsync_edges(&mut crtc, 6_000), [(0, true), (1_600, false)]);

    let mut crtc = tvc_crtc(&[(4, 9), (9, 31), (7, 5)]);
    run_to(&mut crtc, (5, 0, 0));
    assert_eq!(vsync_edges(&mut crtc, 3_200), [(0, true), (1_600, false)]);
}

/// Compendium: a match during HSYNC runs the timer without driving VS, and
/// blocks a real pulse meanwhile.
#[test]
fn vsync_match_during_hsync_is_a_ghost() {
    let mut crtc = tvc_crtc(&[]);
    run_to(&mut crtc, (10, 0, 76));
    set(&mut crtc, 7, 10);
    crtc.tick();
    set(&mut crtc, 7, 12);
    assert_eq!(vsync_edges(&mut crtc, 4_000), []);
    // The timer has expired, so the next frame has a normal pulse.
    run_to(&mut crtc, (12, 0, 0));
    assert_eq!(vsync_edges(&mut crtc, 3_000), [(0, true), (1_600, false)]);
}

/// Compendium: R2=0 is the exception and still gives a VSYNC.
#[test]
fn vsync_with_r2_zero_reaches_the_pin() {
    let mut crtc = tvc_crtc(&[(2, 0)]);
    run_to(&mut crtc, (66, 0, 0));
    assert_eq!(vsync_edges(&mut crtc, 3_000), [(0, true), (1_600, false)]);
}
