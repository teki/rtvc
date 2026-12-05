# TVC Tapes as TZX (`.tvt`)

Backlog entry: [TODO.md](../../TODO.md), Storage And Expansion, "TVC tapes as
TZX".

## Why

A `.cas` is not a tape image. It is VT-DOS's disk file format: a 128-byte
container block, the 16-byte program header, and the payload of **one** file
(see [CAS Cassette Representation](../../info/tvc.md#cas-cassette-representation)).
It has no filename, sectors, CRCs, pilot or gaps. rtvc makes up all of these
when it converts a CAS to a signal in
[cas.rs](../../src/emulator/cas.rs) (`TapeBitstreamGenerator`).

As a result rtvc cannot represent:

- several named files on one tape (multi-load games, data tapes);
- buffered data files written with `OPEN OUTPUT` (`01H` blocks);
- custom loaders, fast loaders or protected tapes;
- a tape that a program wrote to with `SAVE`;
- real cassettes digitised as audio.

TZX can represent all of these. It already describes non-Spectrum tapes: CPC
`.cdt` files are TZX with nothing changed. rtvc already parses and plays TZX
for the Zx82 and CPC in [tzx.rs](../../src/emulator/tzx.rs).

## Decisions

- **Container:** TZX 1.20, unchanged. The signature is `ZXTape!`, and all
  timings are in 3.5 MHz Spectrum T-states, rescaled to the TVC's 3.125 MHz
  clock on playback, as the CPC does with `.cdt`.
- **Extension:** `.tvt` ("TVC tape"), following the CPC's `.cdt`. It is only
  a naming convention: the Tape menu uses the extension to decide which
  machine lists a file. Plain `.tzx` stays a Zx82 or CPC file: the TVC does
  not open `.tzx`, even one that would decode as a TVC tape.
- **`.cas` stays an input format.** Opening a `.cas` builds a one-file TVC
  tape in memory, with the same encoder that writes `.tvt`. A ZIP with several
  `.cas` members, or several `.cas` files selected together, builds one tape
  with the files in name order. Existing images, recent-tape entries and
  `?run=` URLs keep working.
- **One player.** The TVC drops `TapeInterface`'s private
  `TapeBitstreamGenerator` and uses the shared `TapePlayer` with
  `clock_hz = 3_125_000`, gated by the port `0x05` motor bits. CAS → TZX →
  `Tape` replaces CAS → pulse intervals.
- **Autostart byte.** A generated header carries the CAS autostart byte
  (`0x084`), as a real `SAVE` would. The historical converter wrote zero
  instead. Exact WAV compatibility with that converter remains available
  through `rtvc-cas2wav`, which keeps the old generator until the
  comparison test below passes and a flag covers the difference.
- **Hardware ID.** TZX's hardware-type block (`0x33`) has no TVC entry. The
  writer leaves it out and adds an archive-info block (`0x32`) with the title
  only.

## Encoding a TVC file in TZX

One TVC file is two TVC blocks (header and data). Each becomes one turbo-speed
data block (`0x11`). Pilot periods and bits are full periods with equal
halves, which is how TZX stores pilot tones and bits; TZX counts pilot
*pulses* (half periods), so the counts double.

The values below are the ROM's write timing; see
[Reference timings](#reference-timings).

| TVC signal (3.125 MHz cycles) | TZX field (3.5 MHz T-states, × 1.12) |
| --- | --- |
| pilot half 731.5 | pilot pulse 819 |
| sync half 1,149 | sync 1 = sync 2 = 1,287 |
| bit 0 half 860.5 | zero pulse 964 |
| bit 1 half 604.5 | one pulse 677 |
| header pilot 10,240 periods | 20,480 pilot pulses |
| data pilot 5,120 periods | 10,240 pilot pulses |

The data bytes of each turbo block are the bytes the TVC sends after sync,
starting with the `00H` byte outside the CRC and ending with the last CRC,
each with its bits reversed: TZX plays bits most significant first, the TVC
sends the least significant first.
They include the `6AH` start byte, block type, buffering flag, sector headers
and end-of-file flags, exactly as listed in
[Header block](../../info/tvc.md#header-block) and
[Data block and sectors](../../info/tvc.md#data-block-and-sectors). The
trailing five pilot periods follow as a pure-tone block (`0x12`, 10 pulses of
819). The turbo block's own pause is 0 ms, so the tone follows at once. Each
block is preceded by a pause block (`0x20`) of 1,046 ms, the ROM's motor-start
delay.

A pause block (`0x20`) of 0 means "stop the tape", so those must be
non-zero; a data block's pause field of 0 only means no gap.
TZX starts each block low and toggles on each pulse. The TVC ROM measures
periods, not levels, so polarity should not matter, but the tests below check
it.

The rounding error from the × 1.12 scaling is under 0.1 %, well inside the
tolerance of the ROM loader, which adapts to tape speed.

### Reference timings

The ROM settles the timing. The BASIC 1.2 block writer times each half period
with the sound timer, using divisor low bytes from the table at `FAF3H`; see
[ROM write timing](../../info/tvc.md#rom-write-timing). The source is
Kaszanyiczki László, *A Videoton TV-Computer ROM listája* (1988), routines
`F972H-FA7BH` ([books/tvc_rom-kaszanyiczki.md](../../books/tvc_rom-kaszanyiczki.md)),
and the annotated listing [roms/TVC12_D7.64K.asm](../../roms/TVC12_D7.64K.asm).

| Signal (half period, 3.125 MHz cycles) | ROM, measured in rtvc | MAME `tvc_cas.cpp` | rtvc / historical `cas2wav` |
| --- | ---: | ---: | ---: |
| pilot | 731-732 | 734 | 638 |
| sync | 1,148-1,150 | 1,150 | 1,205 |
| bit 0 | 859-862 | 862 | 779 |
| bit 1 | 603-606 | 606 | 567 |

The measurement ran `SAVE "T"` on a one-line program in the master build,
with output redirected to cassette (`POKE 2829,5`), and logged the cycle of
every `OUT (50H)`. The header block had 20,480 pilot half periods, a one-period
sync, 29 bytes and a 5-period tail; the data block had 10,240 pilot half
periods and the same framing. The decoded bytes match
[Header block](../../info/tvc.md#header-block) and
[Data block and sectors](../../info/tvc.md#data-block-and-sectors), with
`0xFF` after the data block's last sector and `0x00` after the header's.

MAME's frequencies are the ROM timing with a fixed 62-cycle overhead; rtvc's
are whole 44.1 kHz samples from the old converter. The TZX table and the
`.cas` conversion use the measured averages: pilot 819, sync 1,287, bit 0 964,
bit 1 677 T-states at 3.5 MHz.

Before every block, header and data alike, the ROM switches the motor on and
waits about 3,269,000 cycles (about 1,046 ms) with no signal. The encoder uses
a 1,046 ms pause instead of the old converter's 1 s / 0.5 s / 1 s.

The ROM writes `0xFF` after the last sector of the file's final block and
`0x00` after the others. The old converter writes `0xFF` only after a partial
sector, so the two differ when the payload is a multiple of 256 bytes. The
encoder follows the ROM.

Other MAME details, from the
[tvc_cas.cpp](https://github.com/mamedev/mame/blob/master/src/lib/formats/tvc_cas.cpp)
and [videoton/tvc.cpp](https://github.com/mamedev/mame/blob/master/src/mame/videoton/tvc.cpp)
sources:

- The cassette accepts only `.cas` (no WAV or TZX format of its own) and
  quickload also takes `.cas`. Both require byte 0 to be `11H`, so buffered
  files are rejected. There is no save support.
- Pilot counts match rtvc: 10,240 periods before the header and 5,120 before
  the data, with 5 periods after each block.
- Silence is 0.5 s at the start (the source comment says "2 sec"), then 1 s
  between header and data and 1 s at the end. rtvc uses about 1 s, 0.5 s and
  1 s.
- It copies the CAS autostart byte (`0x84`) into the tape header, as this plan
  does, and writes a one-space filename.
- When the payload is a multiple of 256 bytes, it emits one extra empty
  sector that the sector count does not include. rtvc should not copy this.

Buffered files (`01H`) are described in
[Files and blocks](../../info/tvc.md#files-and-blocks): a header block with
only the name, then one single-sector data block per 256 bytes, sector
numbers continuing across blocks. So a `TvcTapeFile` is a name, a file
type, a protection byte and a byte stream; for an unbuffered file the first
16 stream bytes go into the header sector, and the rest into one data block.

## Module Layout

- **`tvc_tape.rs`** (new, under `src/emulator/`): the TVC tape format.
  - `TvcTapeFile { name, file_type, protect, stream }`, where `stream` is
    what a `.cas` holds after its container block.
  - `TvcTapeFile::from_cas(name, &[u8])` and `to_cas()`, built on
    `decode_cas_container` and `encode_tvc_cas` in
    [cas.rs](../../src/emulator/cas.rs).
  - `encode_tzx(&[TvcTapeFile], title) -> Vec<u8>`: writes a `.tvt`.
  - `decode_files(&Tape) -> Vec<(block index, TvcTapeFile)>`: finds turbo
    blocks with TVC timings, checks the CRCs, and rebuilds the files. It is
    used for the block list, for injection, and for extracting `.cas`.
- **[tzx.rs](../../src/emulator/tzx.rs):** keep block boundaries.
  - `Tape` gains `blocks: Vec<TapeBlock { segment, id, label }>`, filled by
    the parser. TVC labels come from `decode_files`.
  - `TapePlayer` gains `seek_block(index)` and `current_block()`. Zx82 and
    CPC get the same block list for free.
  - Keep the raw bytes of each turbo block, so `decode_files` does not need to
    decode pulses again.
- **[tape.rs](../../src/emulator/tape.rs):** `TapeInterface` keeps the motor
  bits, the output flip-flop and the snapshot fields, and wraps a
  `TapePlayer` instead of a `TapeBitstreamGenerator`. `input_bit` reads
  `player.level()` while the motor is on.
- **[emu.rs](../../src/emulator/emu.rs):** `play_tape_file_path` and
  `play_tape_bytes` route `.cas`, ZIP and `.tvt` on the TVC to one
  `insert_tvc_tape(name, Tape)`. Injection (`inject_tape_file_path`) takes
  the file at the current block from `decode_files`, or the first file when
  the tape is at its start.
- **cas.rs:** `TapeBitstreamGenerator` stays only for `rtvc-cas2wav` until
  step 6, then goes.

## UI

- The Tape menu opens `.cas`, `.zip` and `.tvt` on the TVC.
- A tape block list, shared by all machines: block number, label (TVC file
  name and kind, or the TZX block type) and length. A double-click seeks to
  the start of that block. This replaces the "list of CAS files" idea for
  multi-load games: the player picks the next file the way one would wind a
  cassette.
- **Save tape as…** writes the current tape as `.tvt`. **Extract file…**
  writes the selected TVC file as `.cas`.
- The progress display and Warp While Loading are unchanged: they already use
  `TapePlayer` for the other machines.

## Recording (`SAVE` to tape)

The TVC writes to tape by toggling the cassette output with any access to
ports `0x50-0x57` ([info/tvc.md](../../info/tvc.md#cassette-interface)); rtvc
only logs this today.

- Add a **Record** state to the TVC tape: with the motor on, each output
  toggle stores its cycle time.
- When the motor stops, decode the edges with the same thresholds as the ROM
  (pilot average, sync, bits). If the result is a valid TVC block, append a
  turbo block. Otherwise append the raw edges as pulse-sequence blocks
  (`0x13`) so nothing is lost.
- Recording appends at the current position and drops later blocks, like a
  cassette deck.

## Command-Line Tools

- `rtvc-cas2wav` also accepts `.tvt` and a list of `.cas` files.
- A new `rtvc-tape` tool, in the `cli-tools` feature:
  - `rtvc-tape list tape.tvt`: lists blocks and decoded files;
  - `rtvc-tape build out.tvt a.cas b.cas …`: builds a tape;
  - `rtvc-tape extract tape.tvt [index]`: writes `.cas` files.
- Importing WAV recordings of real tapes (to turbo blocks, or direct-recording
  blocks `0x15` when decoding fails) is a later step, after recording, since
  it reuses the same edge decoder.

## Snapshots

The tape image is not part of a snapshot today, and this plan keeps it that
way. The TVC snapshot keeps its motor and output fields. The position becomes
a block index plus the offset into that block, so re-inserting the same tape
after loading a snapshot resumes where it was. This needs a snapshot version
bump for the TVC tape section.

## Implementation Order

1. Document the buffered-file block layout in [info/tvc.md](../../info/tvc.md), and add a
   "TZX representation" subsection with the final table.
2. Add `tvc_tape.rs` with CAS ↔ `TvcTapeFile`, `encode_tzx` and
   `decode_files`, plus unit tests.
3. Add block boundaries to `Tape` and `seek_block` to `TapePlayer`.
4. Switch the TVC's `TapeInterface` to `TapePlayer`. Route `.cas`, ZIP and
   `.tvt` through `insert_tvc_tape`, and update injection.
5. Add the Tape menu entries and the block list.
6. Update the CLI tools and retire `TapeBitstreamGenerator`.
7. Add recording.
8. Add WAV import (optional).

Steps 1-4 make multi-file tapes loadable. Step 5 makes them usable.

## Validation

- **Signal parity:** for every `.cas` in the test data, CAS → `.tvt` →
  `TapePlayer` at 3.125 MHz gives the same bytes and edge order as
  `TapeBitstreamGenerator`, apart from the autostart byte. Edge times match
  within a tolerance, since step 1 may change the timings.
- **Round trip:** `.cas` → `.tvt` → `decode_files` → `.cas` gives the same
  bytes.
- **ROM loads:** extend the `hello.cas` test in
  [emu_tests.rs](../../src/emulator/emu_tests.rs) to load the same program
  from a `.tvt`. Add a two-file tape and check that two `LOAD`s in a row load
  each file.
- **Buffered data:** `OPEN OUTPUT`/`PRINT#`/`CLOSE` to a recorded tape, then
  rewind, `OPEN`/`INPUT#`, and read the values back.
- **Speed tolerance:** a tape encoded 5 % fast and 5 % slow still loads.
- **Other machines:** the Zx82 and CPC TZX tests keep passing with block
  boundaries added.

## Documentation

- [info/tvc.md](../../info/tvc.md): buffered blocks and the TZX
  representation (step 1).
- [info/rtvc.md](../../info/rtvc.md): media handling, the TVC tape player,
  `.tvt`, the block list, recording, snapshots, and the CLI tools.
- [README.md](../../README.md) and [README.en.md](../../README.en.md): opening
  and saving `.tvt`.
- [.agents/skills/development/SKILL.md](../skills/development/SKILL.md): the
  new `rtvc-tape` command.
- [CHANGES.md](../../CHANGES.md): the release note.

## Open Questions

- Resolved: the extension is `.tvt`; the TVC does not open plain `.tzx`;
  MAME's TVC cassette was checked (see
  [Reference timings](#reference-timings)).
- Resolved: the ROM's `SAVE` timing, measured in rtvc, matches MAME within a
  few cycles, not the old converter.
