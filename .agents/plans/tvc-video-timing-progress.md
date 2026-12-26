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
- The rules were checked against the compendium v1.8 (chapters 10-13, 15-18 and
  20). Where this plan's section 1 or 2 differs, the code follows the
  compendium: HSYNC must be active at C0=0 to affect DE and the frame end
  (R2+R3 > R0+1, or R2=0), and R9 written on the last line before adjust still
  counts.
- Added from the compendium: one-line frames, R1=0 ANDing the start address,
  one VSYNC while C4 stays on R7, and R6=0 on the first line.
- The compendium says an R1 write during C0=R1 comes too late, but accepts an
  R12 write there. rtvc uses one rule for all writes: character *n* sees them.

## Next

Sections 3 and 4 of the plan. The open hardware questions are in
[info/tvc.md](../../info/tvc.md#mc6845-variant-behavior-relevant-to-tvc).
