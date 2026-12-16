# Music Editor and Players

One music editor in the IDE that writes songs for more than one TVC player
routine ("engine"), with export to assembly and to BASIC. It extends the
`.sfx` sound editor ([IDE User Guide](../../info/ide.md)).
Backlog entry: [TODO.md](../../TODO.md#developer-workspace).

Status: **implemented**, 2026-12-10 (all nine steps). Leftovers are listed
under Next in the [progress record](music-editor-progress.md#next); the
reference docs are authoritative for the finished behavior.

## Background

The TVC has one programmable square oscillator gating a 4-bit amplitude, and
a direct 4-bit DAC mode; the timer can interrupt at a programmable rate
([Sound and Timer](../../info/tvc.md#sound-and-timer)). One 50 Hz frame is
62,500 T-states. Players on Z80 machines with similar sound fall into tiers by
CPU cost (survey of 2026-12-08):

| Tier | Method | CPU | Examples elsewhere |
|---|---|---|---|
| 0 | hardware oscillator, updated per frame; arpeggio, envelopes, slides | ~1-3% | AY/SN players (PT3, Arkos, WYZTracker), Sharp MZ 8253 |
| 1 | hybrid: DAC drum bursts, or low-rate software mixing | ~5-30% | Arkos digidrums, Szalontai `2ch-fx-crtc` (29%) |
| 2 | full software mixing at 5-8.5 kHz | ~40-100% | Szalontai 3ch players (43-77%), ZX beeper engines (Tritone, Octode, wtbeep) |

Szalontai's package ("Többcsatornás hanggeneráló programcsomag", Béla
Szalontai, Fast & Force, release 1.0, 2024-02-21, MIT for the assembly
sources) has four interrupt players in TVC Developer Tool (`.dt80asm`) syntax,
a shared row format (`DB C2,DISZ3,C3`, `SKIP`, `MUTE`, `FRQINCxx`/`FRQDECxx`,
`ADSRxx`, `WAVExx`, `LOOP`) and a SID converter (`SIDDumpTVC`). Not in the
repository; a local copy was read from `~/Downloads/release package/`.

1tracker (Shiru) is the model for one editor over many engines: a text
module (`.1tm`: `Engine=`, settings, hex instruments, one long row list with
named markers) and AngelScript engine files (`.1te`) that declare columns,
note range, speed range, instrument controls and export formats, and compile
the song with the real Z80 player for playback.

## Decisions

1. **One song format, engine profiles.** A song names its engine. The
   profile sets channel count, note range, timing, which instrument fields
   exist, which per-row effects exist, and the CPU cost. The editor shows only
   what the engine plays and warns about the rest (dropped channel, ignored
   volume, note out of range). Fields an engine ignores are kept, not deleted,
   so switching engines and back loses nothing. Profiles are Rust code, not
   scripts.
2. **First two engines.**
   - **Tier 0** (new, ours): one hardware channel updated from the 50 Hz
     interrupt; instruments with volume curve, arpeggio, pitch slide and
     vibrato; drums as pitch sweeps. Runs in the background beside a game,
     from assembly or BASIC.
   - **Szalontai `3ch_adsr`**: 3 square voices at 8491 Hz, C1-C8, decay
     `ADSR00`-`0F`, `FRQINC`/`FRQDEC` slides, BPM 20-1200, about 75% CPU,
     1104 bytes. For title music. On trial: port it, listen to the converted
     songs, and replace it with our own 3-channel player if the result is
     not good enough. If kept, it is used under its MIT licence with credit
     to Béla Szalontai in the ported source, the include file, and the user
     documentation; we emit its row format. Ported as
     [coding/lib/tvc3ch_adsr.inc](../../coding/lib/tvc3ch_adsr.inc)
     (2026-12-09). Measured in the emulator: about 8% of the CPU is left for
     the main program (Dune Buggy), not the 25% the package states, and the
     decay and song work often overruns the 6-interrupt tick; the original
     nests such ticks, which runs the stack away as soon as the interrupt
     gets slightly longer. The port queues them instead (`TICK_PENDING`).
     The decay and song work took about 22% of the CPU at its 1415 Hz
     rate; the port runs it every 28th interrupt (303 Hz) with a 16-bit
     tempo fraction, leaving about 23% for the main program (sound mixing
     itself is about 68%). Songs are packed per channel by `rtvc-mus3`
     (blocks, order lists, `WAIT` codes): the package's SID conversions
     shrink 3-15 times (Commando 40 KB to 6 KB), so all of them fit,
     and playback is unchanged. A song from the editor would be packed the
     same way.
   - Tier 0 written as [coding/lib/tvcmus0.inc](../../coding/lib/tvcmus0.inc)
     (2026-12-09) with its compiler
     ([src/emulator/mus0.rs](../../src/emulator/mus0.rs)). First version: instruments
     with volume and pitch lists (loops, arpeggio, vibrato as fine steps,
     slide, noise), sections and play order with loop, groove, drums and
     effects on an overlay voice with priorities. Not yet: echo,
     slide-to-note, a release phase, `.sfx` files as effects. Measured:
     about 1900 T per tick (3%) with music and drums; without IX, with the
     divisor computed only when the pitch changes and not for a hidden
     voice, about 1230 T (2%).
3. **Sound effects in the player** come after both engines play music.
   `.sfx` effects play through the music player: on Tier 0 an effect takes
   the channel and the music resumes after it. Only gameplay engines (low
   CPU cost) need effects; title-music engines such as `3ch_adsr` do not.
4. **Storage stays simple.** A plain-text song file in the style of `.sfx`,
   rewritten whole by the editor. Repeats are stored as sections and a play
   order, not copied rows (1tracker's one long row list is the thing to
   avoid). Instrument fields are named, not hex.
5. **Playback is the real player in the emulator**, so what is heard is what
   the TVC plays. The editor does not show CPU cost: the engine choice is
   the cost choice (decided 2026-12-10).
6. **Getting notes in** for users who do not write music comes later, as
   importers into the same format: text notation (MML, possibly ABC, which an
   LLM can write), MIDI with a per-track role dialog (melody, bass, chords as
   arpeggio, drums, ignore) plus quantize and octave folding, and maybe SID
   through Szalontai's converter output. Converted game music is copyrighted;
   the importers should not hide that.

## Song format

Settled when implemented (2026-12-10); the reference is the module comment
of [src/emulator/music.rs](../../src/emulator/music.rs) and
[info/rtvc.md](../../info/rtvc.md#music-songs).

```text
song TITLE engine=3ch_adsr speed=8
instrument bass decay=4
instrument lead decay=9 vol 15 12 | 10

section intro
C2 bass | E4 lead | -
. | . | G4 lead x2
section verse
C4 lead *kick x2  E4 x2      ; channel 1 only: several rows to a line
play intro verse verse loop=verse
```

`.` holds the previous note (`SKIP`), `-` silences (`MUTE`). Speed is ticks
per row for every engine (`3ch_adsr` gets it as BPM). Per-row effects
(`FRQINC`/`FRQDEC` slides) are not in the format yet; the profile would
declare them.

## Tier 0 player options

The tick is the firmware's 50 Hz cursor interrupt. The timer interrupt cannot
give a faster tick while a tone plays: it fires once per oscillator period, so
its rate is the note itself. Port `0x05` bit 5 stays off.

Music features (one channel; every value is updated once per tick):

- Instruments as small tables: volume envelope (4-bit per tick, with a
  sustain loop and release), pitch/arpeggio table (semitone offsets per tick,
  looping), vibrato (depth, speed, delay), slide and slide-to-note.
- Chords as fast arpeggios (two or three notes cycled every tick or two).
- Drums that take the channel for 2-4 ticks and then give it back to the
  melody: kick as a fast downward sweep, snare and hats as random pitches
  with a short volume decay.
- Echo: the last note repeated a few rows later at lower volume.
- Speed in ticks per row, with an optional alternating groove (6/5 swing).
- Song data as sections plus a play order; rows packed to skip empty
  entries.

Game effect features:

- Effects use the same instrument tables, so a `.sfx` effect is an
  instrument played once; add a pitch sweep and random pitch (explosions,
  noise) and a repeat count.
- One effect slot with priorities: a higher or equal priority effect
  replaces the one playing; the music is silent for the effect's length and
  resumes where the song has got to (the song keeps its position).
- Modes: music and effects, effects only (cheapest, typical during play),
  music only.

Not in Tier 0: DAC drum samples. Playing a sample blocks the CPU for its
length (1-2 frames per hit); possible later as a separate Tier 1 engine.

## Assembly export

Follows `INCGFX`/`INCSFX`:

- `INCMUS "title.mus"` emits the song data for its engine and constants
  (`NAME_ENGINE`, length).
- One include file per engine ships the player, as `z80macros.inc` does:
  `MUS_START` (HL = song; sets up and hooks the interrupt), `MUS_STOP`
  (silence, restore the interrupt), `SFX_PLAY` (A = effect).
- Tier 0 hooks the firmware's 50 Hz interrupt through the RAM stub at
  `0x0038` ([Default interrupt handling](../../info/tvc.md#default-interrupt-handling)),
  runs its tick and continues into the ROM handler, so keyboard scanning,
  `TIME` and ROM calls keep working.
- `3ch_adsr` owns the interrupt. While it plays the main program must not
  use IX, IY or the alternate registers, must not call the ROM or `RST 38H`,
  must not move SP outside CALL/PUSH/POP, and reads the keyboard through the
  ports (Szalontai's documented limits). The include file states them.

## BASIC export

The user gives a start line number. The export writes a block there:

- `DATA` lines with the player and song bytes (hex strings to keep the
  listing short), and a loader that copies them once into memory BASIC
  leaves alone.
- Reserving memory: BASIC's `LOMEM address`
  ([BASIC reference](../../info/basic.md#lomem)). It moves the program up so
  that it starts at `address`, freeing `VLOMEM` (standard `19EFH`) up to
  `address` for machine code. It works inside a running program (the line
  and text pointers move with it; `BASIC_LOMEM` in
  [roms/TVC12_D3.64K.asm](../../roms/TVC12_D3.64K.asm)), but it clears all
  variables, so the generated block runs first: the program's first line is
  `GOSUB <line>`, or the block is placed at the start. The player is
  assembled at `19EFH`; the loader checks `VLOMEM` (`PEEK(5920)`,
  `PEEK(5921)`) and stops with a message if it differs.
- The alternative, lowering `HI_MEM` (U0 `0x0B19`) through the kernel's
  `HI_MEM_SET` (`RST 30H` / `71H`, DE = bytes; ROM `C4B7`), is for machine
  code that wants the top of RAM; BASIC has no keyword for it.
- `GOSUB <line>` loads (skipped when already loaded) and sets variables to
  the entry addresses, so the program calls `X=USR(MS)` (start), `X=USR(MX)`
  (stop), and `POKE` + `X=USR(...)` for an effect.
- Nicer alternative: the block writes the entry points into `USRTAB`
  (`0021H`, seven `EXT` slots), so the program says `EXT 0` (start),
  `EXT 1` (stop), `EXT 3,n` (effect n; up to three arguments arrive in HL,
  DE, BC). Avoid slot 2 (VT-DOS's CLI is `EXT 2`) and slots 5-6 (they
  overlap `SOUND`'s volume and duration). BASIC setup operations reset the
  table, so the block fills it after its `LOMEM`.
- BASIC has no hook for new keywords: the keyword table and tokenizer are in
  ROM (VT-DOS adds its disk commands as a separate CLI behind `EXT 2`, not as
  keywords).
- Tier 0 plays in the background while BASIC runs.
- `3ch_adsr` cannot run beside BASIC (BASIC and the ROM use IX, IY and ROM
  calls). In BASIC it is "play until a key is pressed": the `USR` call plays,
  returns on a key, and restores the firmware interrupt. Good enough for a
  title screen.

## Implementation order

1. Song format, parser and writer, with engine profiles for Tier 0 and
   `3ch_adsr`; tests.
2. Port `3ch_adsr` to rtvc-asm and play the package's converted songs in
   the emulator; check its CPU cost. Decision point: keep it, or write our
   own 3-channel player.
3. Write the Tier 0 player; measure its cost.
4. Compile a song to each engine's data; play it in the editor through the
   emulator (play from row, mute channel).
   Done 2026-12-10 ([progress](music-editor-progress.md)).
5. Editor UI: piano-roll style grid per channel, instrument panel with the
   engine's fields, sections and play order, warnings on engine switch.
   Helpers for non-musicians: scale lock, chord/arpeggio helper, preset
   instruments per engine.
   Done 2026-12-10 ([progress](music-editor-progress.md)), except a chord
   helper for three channels. The play mark followed sections from
   2026-12-11.
6. `INCMUS` and the include files; document in
   [info/assembler.md](../../info/assembler.md).
   Done 2026-12-10 ([progress](music-editor-progress.md)).
7. BASIC export.
   Done 2026-12-10 ([progress](music-editor-progress.md)).
8. Sound effects through the player.
   Done 2026-12-10 ([progress](music-editor-progress.md)). Only engines
   for gameplay (low CPU cost, Tier 0) get effects; `3ch_adsr` is for title
   music and needs none (user decision, 2026-12-10).
9. Importers (MML/ABC, MIDI).
   Done 2026-12-10 for MML and MIDI ([progress](music-editor-progress.md));
   ABC and SID are not done.

## Open questions

- Which Tier 0 features make the first version (see Tier 0 player options).
- Whether to add the other Szalontai players (`2ch-fx-crtc` with
  waveforms and in-game effects, `3ch_wavetable`) as later engines, and the
  TVC SID player for waveform plus envelope.
- An unverified idea for a cheap 1.5-voice mode: with the oscillator gating
  the amplitude, switching port `0x06` from a timer interrupt may layer a
  second tone over the hardware one. Test in the emulator before relying on
  it.

## Validation

- Unit tests for the song format round trip and profile warnings.
- Emulator tests that run each player on a short song and check the port
  writes and the T-states per frame.
- Listening comparison of the ported `3ch_adsr` against the original binary
  (`music_3ch_adsr.bin` in the package).
- A BASIC program using the export runs in the emulator: Tier 0 music in the
  background with keyboard input working; `3ch_adsr` stops on a key.
