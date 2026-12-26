# TVC Video Timing Progress

Plan: [tvc-video-timing.md](tvc-video-timing.md)

## Completed

- Sections 1 and 2 (MC6845 counters, addresses, display enable and raw VSYNC)
  in [crtc.rs](../../src/emulator/crtc.rs), with pin-level tests in
  [crtc_tests.rs](../../src/emulator/crtc_tests.rs). Each test names its basis:
  the Motorola datasheet or the CPC CRTC Compendium.
- The HD6845S path is unchanged. `hd6845s_output_is_frozen` compares it with a
  digest taken from the code before the change.

## Decisions

- With firmware registers the CRTC output is as before, except that MA
  continues at `0x1380` in the adjust lines instead of repeating row 77.
- VSYNC starts once per visit to a row. A row longer than 16 lines does not
  start a second pulse.
- HSYNC counts as covering C0=0 also when R2+R3 = R0+1.
- R6=0 blanks the frame's first line. The compendium has DE alternating within
  each character there; which half is high was not available, because the
  compendium's chapter 18 could not be read. Check it and correct
  `r6_match_turns_display_off_for_the_frame` if needed.

## Next

Sections 3 and 4 of the plan. The open hardware questions are in
[info/tvc.md](../../info/tvc.md#mc6845-variant-behavior-relevant-to-tvc).
