# TVC Video Timing Corrections

This follow-up to the [video signal pipeline plan](tvc-video-signal-pipeline.md)
covers the [video emulation backlog](../../TODO.md#video-emulation). Apply the
phases in order. Review each phase against its own signal-level tests and
the normal TVC firmware picture. Sections 1 and 2 are done; see the
[progress record](tvc-video-timing-progress.md).

## Scope

TVC targets the Motorola MC6845. CPC keeps its current HD6845S (type 0) path.
Preserve the 608 × 288 public surface, Fast frame's simplified rendering, and
the existing snapshot formats. TVC snapshots continue to restart the video
pipeline. CPC snapshots continue to resume their saved beam position.

Keep the existing boundaries. The CRTC emits MA, RA, DE, raw sync and CURSOR.
The TVC generator produces final colors, blanking and shaped sync. The
receiver works from that signal stream.

The rules to implement are in two sections of the hardware reference. This
plan names the cases and expected values and does not repeat the rules:

- [MC6845 variant behavior](../../info/tvc.md#mc6845-variant-behavior-relevant-to-tvc),
  the expected component model, not confirmed on a TVC;
- [Output pipeline, blanking, and sync](../../info/tvc.md#output-pipeline-blanking-and-sync),
  taken from the board schematic
  ([netlist](../../books/tvchardver/schematics/netlist/hba-07.md)).

### MA9 test on a real TVC

By the schematic, MA9 is the only release of the vertical blanking latch. This
BASIC program checks that on hardware. It has not been run on a real TVC yet.
Run it before settling the latch in Phase 3.

```basic
10 SET BORDER 4
20 OUT 112,1:OUT 113,1
30 FOR I=1 TO 3000:NEXT I
40 OUT 112,12:OUT 113,2
50 FOR I=1 TO 3000:NEXT I
60 OUT 112,12:OUT 113,0
70 OUT 112,1:OUT 113,64
```

Each of the two stages lasts about 4 seconds. Line 20 sets R1 to 1, so the
picture is border except for the first column, and MA9 stays low. An earlier
version set R1 to 0. Then the MC6845 cannot take a new start address (it only
clears address bits), and the second stage would stay black on a good circuit.
Line 40 sets R12 to 2, which moves
the start address to `0x0200` and holds MA9 high. Lines 60 and 70 restore the
firmware values.

| First stage | Second stage | Meaning |
| --- | --- | --- |
| Black | Red | The schematic is right |
| Red | Red | The latch has a release we do not know about |
| Black | Black | Our model of the start address is wrong; recheck Phase 1 too |

rtvc currently gives the first result: with
these register values the output is black, then border color.

### Out of scope

| Item | Reason |
| --- | --- |
| Phantom VSYNC on R7 rewrites | Intermittent and temperature-dependent; not the same as an ordinary mid-line R7 match, which Phase 2 covers |
| Interlace, light-pen strobe (R16-R17) | Existing [CRTC policy](../../info/rtvc.md#current-crtc-policy) |
| R8 skew | Does not exist on the MC6845; the CPC path is frozen |
| CPC CRTC types 1-4 and the type 1 status register | Not TVC parts |
| R12-R13 readback | rtvc deliberately keeps them readable, as the TVC documentation says |
| R10 cursor blink modes | rtvc treats them as a steady cursor. On hardware they would also gate the interrupt; revisit if software uses them |
| TVC snapshot of counters and receiver lock | Restart is the chosen behavior |

## 1. Motorola counters, addresses and display enable

Work in [crtc.rs](../../src/emulator/crtc.rs). All of this is
Motorola-only. Keep the new state out of `Crtc::write_state`, whose layout is
the CPC snapshot format, and leave the HD6845S results unchanged.

1. **Vertical adjust.** Count adjust lines in C5 and let C4 keep advancing.
   Today `advance()` holds `row` at R4, and `in_adjust` suppresses DE and R7
   matches. Rows reached during adjust must match R6 and R7 like any other.
2. **Last-line decision.** Make it at C0=0 and keep it once armed. Model the
   R4/R9 write windows: a write can arm it outside HSYNC, except on the
   frame's first line, and cannot arm it during HSYNC. If HSYNC covers C0=0,
   skip the end-of-frame check.
3. **Counter wrap.** C9 and C4 run on and wrap when R9 or R4 is lowered below
   them. Today they already compare for equality; keep that. C0 must not run
   past a lowered R0, which today it does.
4. **Row address.** Replace the row-end addition of R1 with a saved row-start
   address, captured from MA at C0=R1 on the last raster of the row. On the
   frame's last line, capture R12/R13 there instead, including when that line
   is an adjust line. If C0 never meets R1, keep the saved address. MA keeps
   advancing through paper, border and retrace.
5. **Initial setup.** `Crtc::write()` reloads the address on any R12/R13 write
   at C0=C4=C9=0, which also catches live writes. Limit that to setup before
   the first tick and to snapshot restore.
6. **Display enable.** Replace the range checks with horizontal and vertical
   display state driven by the R1 and R6 comparators. If HSYNC covers C0=0,
   DE does not turn back on.
7. **DE within a character.** The board samples DE once per character, at the
   end of it. Let `CrtcTick::display_enable` mean that sampled value. No
   half-character output is needed: with R1 > R0 the last character of the
   line becomes border. For R6=0 on the first line, take the value of the
   second half of each character from the compendium and record it in the test.
8. **Write ordering.** `io_cycle_start` in [tvc.rs](../../src/emulator/tvc.rs)
   runs the video up to the I/O access before the register changes. State the
   resulting rule, whether a write in character *n* is seen by the comparison
   of *n* or *n*+1, in `info/rtvc.md`, and test it at the same character clock.

CURSOR stays gated by DE, as today; whether the MC6845 does this is
unverified. The firmware cursor sits on the last displayed character, so check
that the DE change does not move its falling edge.

Pin-level tests in [crtc_tests.rs](../../src/emulator/crtc_tests.rs), asserting
MA, RA and DE at the relevant clocks:

| Case | Expected |
| --- | --- |
| Firmware registers | 100 clocks per line, 314 lines, paper from MA 0, cursor interrupt unmoved |
| Firmware adjust lines (R4=77, R9=3, R5=2) | C4=78, C9=0 then 1; MA starts at `0x1380` (78 × 64) on both |
| R5=0 | The last raster of row R4 is the last line and captures R12/R13 |
| R5 rewritten during adjust | C5+1 ends adjust at once; a smaller value makes C5 wrap |
| R12/R13 written before and after C0=R1 on the last line | Next frame; one frame later |
| R12/R13 written at C0=C4=C9=0 of a running frame | The current frame does not change |
| R1 changed on both sides of the latch point | The capture follows the R1 in force at the match |
| R0=99, R1=100 | Every row repeats the same address, R12/R13 are not loaded, the last character is border |
| R1=0; R6=0; R6 written to the current row | Line blank; first-line case; DE off until the next frame |
| R4/R9 rewritten after the decision | The frame still ends |
| R4/R9 written to match, outside and during HSYNC | Arms; does not arm |
| R4, R9 lowered below the counter | Run-on through the 7-bit and 5-bit wrap |
| R0 lowered below C0 | The line ends without running to 255 |
| HSYNC covering C0=0 | DE stays off and C4 runs past R4 |

Also verify that CPC still produces 312 lines and six interrupts per firmware
frame and that its mid-frame snapshot test passes.

## 2. Raw vertical sync

Also in `crtc.rs`, and before the generator work, because the generator's
VSYNC and blanking latch depend on this edge.

1. Compare C4 with R7 on every character clock. A match partway through a
   line starts VS at that clock, but the pulse counts from the start of the
   scanline and so ends early by the part already gone.
2. During the 16 lines, ignore further matches. Moving R7 does not cut the
   pulse short.
3. Allow a match on a row reached during vertical adjust.
4. A match while HSYNC is active is a ghost VSYNC: it runs the 16-line timer,
   which blocks a real VSYNC, but never drives the pin. With R2+R3 > R0 there
   is no VSYNC at all. R2=0 is the exception and still gives one.

Test the raw pin for each case, separately from the shaped pulses.

## 3. TVC blanking and sync shaping

Work in the generator in [tvc_vid.rs](../../src/emulator/tvc_vid.rs). Replace
the shared 8-character HSYNC/blanking and the 4-line VSYNC with three
monostables and the latch from the schematic:

| Signal | Trigger | Schematic estimate | Constant to use |
| --- | --- | --- | --- |
| Horizontal blanking | HS rising | 18.5-22.5 characters | 22 character clocks |
| HSYNC | HS **falling** | 5.8-7.0 characters | 7 character clocks |
| VSYNC | VS rising | 173-211 characters | 211 character clocks |

The constants take the K=0.45 end of the range. Name them as calculated
values, not measurements. Count VSYNC in character clocks, not lines, so a
mid-line VS edge gets the right width. A new trigger edge during a pulse
restarts it, as the 74LS123 is retriggerable.

Do not use the book's 25.26 µs. It is about 39.5 characters, and a firmware
line has only 36 outside paper, so no trigger edge makes it fit.

The latch is `VBLANK = NOR(MA9, NOR(VBLANK, VSYNC))`, evaluated on every
character with the shaped VSYNC. MA9 wins while high. Output is black while
horizontal blanking or VBLANK is active.

HSYNC now starts at C0=77 instead of 75. Change `H_APERTURE_AFTER_SYNC` from
19 to 17 so that the picture stays where it is. The aperture then starts at
C0=94, and blanking up to C0=97 leaves about three black characters at its
left edge. Compare this with a photo or capture of a real TVC if one is
available; otherwise keep it and document it, without moving the aperture.

**BORDERLINES.** This demo switches R1 between 0 and 1 with a zero start
address. In the scenes traced so far MA9 never rises, so by the schematic the
picture stays black. Do not add a fallback that releases the latch without
MA9. The demo is not a reference for correct behavior, because it may never
have been tested on a real TVC. After Phase 1, trace MA9 again, as the new
address capture may change MA. Change the latch model only on evidence from
hardware, such as the [MA9 test](#ma9-test-on-a-real-tvc).

Drive the generator directly with raw HS, VS and MA9 sequences and assert
HSYNC, VSYNC, blanking and output color independently:

- firmware HS: blanking C0=75-96, HSYNC C0=77-83;
- R3 low nibble 0 and 2: HSYNC moves, the start of blanking does not;
- MA9 high throughout VSYNC: no vertical blanking;
- MA9 falling during VSYNC: blanking starts there;
- MA9 rising after VSYNC: blanking ends there;
- MA9 low from one VSYNC to the next and beyond: the output stays black until
  MA9 rises.

At the picture level, check normal paper and border, a relocated HS pulse, and
the two stages of the MA9 test.

## 4. The CRT receiver

1. **Aperture.** `(H_APERTURE_AFTER_SYNC + character) % period` wraps into the
   start of the same line when the line is shorter than the aperture's end
   (95 clocks today, 93 with an offset of 17), and so copies HSYNC pixels into
   the picture. Sample successive times from the scanline origin instead and
   fill uncovered output with black. Keep frame completion independent of
   whether every output column has a sample. Test 90, 92, 94, 95, 100 and 110
   clocks with tagged samples, so that filled black can be told apart from
   copied HSYNC pixels, and confirm that 80 is still rejected.
2. **Horizontal oscillator.** Give the receiver an independent oscillator. Use
   HSYNC edges to acquire lock and make bounded phase corrections, drive
   scanline capture from the oscillator, and distinguish an isolated missing
   pulse from sustained loss. Use
   [Reenigne's phase-lock discussion](https://www.reenigne.org/blog/crtc-emulation-for-mess/#:~:text=Phase%2Dlocked%20loop)
   as a behavioral reference.
3. **Composite sync.** A television gets only NCSYNC. VSYNC hides the one or
   two HSYNC pulses inside it, and its leading edge comes at C0=0, 23
   characters after the previous HSYNC. The oscillator must coast through both
   without moving the picture. Feed it from the composite signal, or keep the
   separate signals and document that as a simplification.
4. **Policy.** Record the correction rate and timeout as receiver policy
   unless measured on a representative TV. Keep the vertical hold, free-run
   and rephase behavior. Discontinuities discard incomplete rasters, and only
   complete frames are published.

Test a stable line train, the sync gap around a normal VSYNC, an isolated
one-clock HSYNC shift, a sustained phase step, one missing pulse, sustained
loss and recovery, and a signal ring discontinuity. Check that the aperture
settles after a phase step without jumping immediately and that a signal drop
cannot publish a partial frame. Retain the Dust Off early-VSYNC and
missing-VSYNC tests and the receiver tests for Laser Squad and normal firmware.

The PAL coder and UHF modulator need no work. They re-encode the finished
signal and do not change its line or frame timing.

## Validation and documentation

During each phase run `cargo test --lib crtc::tests` for the pin-level tests,
then `cargo test --lib tvc_vid`, `cargo test --lib tvc::tests` and
`cargo test --lib cpc`. Before closing the work, run the full library suite
and compare Interleaved throughput with the starting commit:

```bash
cargo run --release --example frame_bench -- snapshot.rtvcsnap 3000 interleaved
```

Compare boot, VT-DOS, Laser Squad and Dust Off where ROM or media fixtures are
available. Use the debugger's beam and video state to diagnose differences
before changing expected images.

Record hardware behavior in [info/tvc.md](../../info/tvc.md), keeping apart
what component references say, what the schematic shows, and what has been
confirmed on a TVC. Put implementation details, approximations and receiver
policy in [info/rtvc.md](../../info/rtvc.md#video-emulation). Update the
[development skill](../skills/development/SKILL.md) if test workflows
change. Create the sibling progress record when implementation begins.
