# rtvc Developer Notes

This document collects practical development findings that are useful while
working on rtvc but do not belong in the implementation-neutral TVC hardware
reference. Add short, verified notes here when an experiment uncovers a workflow
sharp edge, debugger trick, or repository-specific convention.

## CAS Injection and BASIC Startup

The `-i` / `--inject` command-line option writes a TVC CAS payload directly into
the machine's BASIC memory. Without a snapshot it first boots the machine to
the BASIC prompt (`Emu::boot_to_prompt`, a fast boot run at once), so the
program lands in initialized BASIC/VT-DOS state. Injecting before BASIC has
finished cold-start initialization was not reliable: BASIC clears or
reinitializes the program area around `19EFH`. Pick the machine with
`--machine`:

```bash
mkdir -p target/coding
cargo run --bin rtvc-asm -- --format cas \
  coding/tvc-interrupt-raster-probe.asm \
  -o target/coding/tvc-interrupt-raster-probe.cas
cargo run --bin rtvc -- --machine 64kplus,tvc12,ex0:vtdos12 \
  -i target/coding/tvc-interrupt-raster-probe.cas
```

This injects the tokenized BASIC stub and machine-code payload into the
booted machine. A mapped memory read can verify the result:

```text
19EFH: 0F 0A 00 43 9A 55 53 52 96 36 37 30 34 95 FF 00 ...
1A30H: machine-code payload emitted after BASIC_START
```

The first bytes at `19EFH` are the one-line `USR(6704)` BASIC launcher emitted
by `rtvc-asm`; `1A30H` is the machine-code entry point. The maintained probe
source is
[coding/tvc-interrupt-raster-probe.asm](../coding/tvc-interrupt-raster-probe.asm).

Numbered BASIC sources use the same injection path after `rtvc-basic`:

```bash
mkdir -p target/coding
cargo run --bin rtvc-basic -- coding/crtc-register-explorer.bas \
  -o target/coding/crtc-register-explorer.cas
cargo run --bin rtvc -- --machine 64kplus,tvc12,ex0:vtdos12 \
  -i target/coding/crtc-register-explorer.cas
```

### Mixed C80 and BASIC

A TVC C80 `[basic]` region is only a `path`. BASIC always starts at `19EFH`;
its length is the tokenized payload. The linker errors if that range overlaps
a module, `[stack]`, or `[[reserve]]`. Cold BASIC 1.2 keeps `TEXT` at `19EFH`
and `HIMEM` at `BFFFH` with map `70H` (U0 in page 0, SYS in page 3). Tape
injection copies to `19EFH`.

The tutorial mixed, `tvc-usr`, and pong examples keep C80 at `3000H`.
`compile.sh` runs `rtvc-tocas` on those TOMLs. Inject `info/c80/out/mixed.cas`
(or `pong.cas`); `-i` boots the machine to the prompt first:

```bash
cargo run --bin rtvc -- --machine 64kplus,tvc12,ex0:vtdos12 \
  -i info/c80/out/mixed.cas
```

`rtvc-tocas` sets CAS autostart, so `-i` types `RUN`. The flatten owns every byte from `19EFH`
through the highest exclusive end.

`USR(address, param)` passes `param` in `HL` and takes the returned `HL` as a
signed integer. A C80 `@fastcall pub i16 echo(i16 value)` leaf is a valid
callee. TVC BASIC integer literals do not accept `-32768`; use `-32767` as
the negative 16-bit boundary in BASIC source.

Game-porting and VT-DOS software techniques are maintained in the standalone
`tvc-ports` knowledge base. This document retains only emulator-specific
workflow findings.

## C80 Validation and Code Quality

Run the full compiler suite and cassette packaging tests from the repository root.

```sh
cargo test -p rtvc-c80
cargo test --bin rtvc-tocas --no-default-features --features cli-tools
C80_QUALITY_LISTINGS=1 cargo test -p rtvc-c80 --lib quality_table -- --nocapture
```

The conformance suite executes both optimization modes against independent
expected results. Its known-gap lists are empty. The quality tests compare
ordered reads and writes, results, and stack balance against hand-written
Z80. The 15 fixture budgets are in [quality_tests.rs](../c80/src/quality_tests.rs).

| Fixture | Before loop improvements | After loop improvements | Hand-written Z80 |
| --- | ---: | ---: | ---: |
| Shift-add multiply | 80 bytes / 9178 T-states | 29 bytes / 2812 T-states | 21 bytes / 2560 T-states |
| Bubble sort | 159 bytes / 8616 T-states | 114 bytes / 5019 T-states | 27 bytes / 1340 T-states |

The multiply accumulator in HL removed 30 executed static-slot accesses
from the preceding implementation. Byte-index address lowering reduced
sort from 123 to 18 slot accesses and from 87 to 9 pushes and pops each.
The cycle goal for hot loops is roughly 1.3× hand-written Z80. Sort is
still at 3.75×. The remaining work is in the [backlog](../TODO.md#developer-workspace).

After the semantic fixes, 286 compiler tests and eight packaging tests
passed. All 15 quality rows matched the measured baseline, and existing
goldens passed without regeneration. The forward-array regressions cover
both standalone and one-unit project builds. The loop regressions check
that unreachable updates and conditions still report source errors without
adding calls or data. Independent checks covered 24 CLI cases and verified
relocations, ordered effects and stack balance on the Z80 harness.

Pong checks interrupt recovery with a bounded trace. A single sample of
IFF1 at a frame boundary can land inside the ROM interrupt handler. The
[tile workload](../c80/tests/fixtures/tilecheck/README.md) checks 12 ordered
writes and checksum 40 on the flat-bus harness and a cold TVC boot. The
optimized run took 1984 T-states with zero extra stack. Checksum accumulation
was the costliest loop at 945 T-states.

## Music Player Validation

The player tests `player_plays_the_demo_score` and
`player_plays_the_compiled_rows` run against known scores on a bare Z80.
The optimized Tier 0 player matched the previous version's port writes
for 2000 ticks. Use a machine trace when checking live editor playback.
TCP `run_frames` advances TVC frames, which can contain several player
ticks. Start with short windows to keep all writes in the trace.

## PC at the End of a Frame

A TVC step ends when a TV picture completes, which is locked to the cursor
interrupt. The PC after `tick` is therefore often inside the interrupt
handler (for example the expansion-card dispatcher at `F240H`) on every
frame. Do not decide what the program is doing from that one PC. Fast boot
watches for the keyboard wait loop instruction by instruction
(`Tvc::watch_keyboard_wait`), and tests step a few hundred instructions
(`idles_at_prompt`) before checking the PC.

## Web Speed on Phones

An iPhone 15 Pro Max in Safari (Lockdown Mode off) ran a tight JavaScript and
WebAssembly loop about 16x and 9x slower than Mac Safari, and exactly as fast
as the Mac's command-line JavaScriptCore with `--useJIT=false`: Safari there
was running without its compiler. So `jsc --useJIT=false` with
`examples/frame_bench.mjs` (see the development skill) predicts phone frame
times; the phone measured a little slower (33 ms against 28 ms for an
Interleaved frame). Native and V8 profiles still show where the time goes,
but count WebAssembly instructions: an interpreter pays for every one, so
per-pixel and per-instruction loops matter most. The egui UI adds its own
cost on top in the full web build.

## Measuring Cassette Output

To time what the ROM writes to tape, run `SAVE` in a headless emulator and
read the instruction trace over the TCP debugger:

- The default configuration has the VT-DOS disk card, which takes over
  `SAVE`. `POKE 2829,5` sends output back to the cassette (see
  [vt-dos.md](vt-dos.md#cassette-and-floppy-simultaneous-use)).
- Start the trace, press Return on `SAVE "name"`, then repeat
  `run_frames` 5 and `instruction_trace_list` with `port_writes_only` and
  `after_sequence` paging, then `instruction_trace_clear`. Every toggle is an
  `OUT (50H)` at `FA6FH`; its `clock` gives the edge time.
- Keep the windows short. The ROM waits for each half period with `HALT`, and
  every `HALT` cycle is a trace entry, so 20 frames overflow the
  1,000,000-entry trace and the oldest toggles of each window are silently
  dropped. Check the result: a header block has exactly 20,956 toggles for a
  one-character name.
- Start the emulator from the repository folder, or it finds no ROMs and runs
  `NOP`s with every register at `FFFFH`.

## OCR reference corpus

Three books are in this tree, proofread against their scans, in
[books/](../books/README.md):
- the commented system ROM listing (Kaszanyiczki);
- the TVC hardware book (Benedek–Monok), with its figures and an errata list;
- the user guide shipped with the TVC (*Kezelési útmutató*): connector pinouts,
  editor control keys, error messages, the note table and the keyboard code tables.

Other scanned manuals, converted with a local OCR model and not proofread,
live in the sibling [`tvcdocs`](https://github.com/teki/tvcdocs) repository.
Treat all of this text as a working notebook. A fact used by the emulator belongs
in [info/tvc.md](tvc.md) after it has been checked against the hardware or
the ROM.
