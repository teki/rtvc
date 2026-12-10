# Music Editor and Players — Progress

Plan: [music-editor.md](music-editor.md).

## Status

All nine steps of the implementation order are done:

- `3ch_adsr` ported ([coding/lib/tvc3ch_adsr.inc](../../coding/lib/tvc3ch_adsr.inc),
  `9e23d1c`): port `06H` fix, 303 Hz tick with a 16-bit tempo fraction,
  queued ticks, packed per-channel streams; `rtvc-mus3` packs Szalontai rows.
- Tier 0 player ([coding/lib/tvcmus0.inc](../../coding/lib/tvcmus0.inc),
  `2aeeb39`, `3d2a19a`): about 1230 T per tick (2%).
- One `.mus` format with engine profiles
  ([src/emulator/music.rs](../../src/emulator/music.rs), 2026-12-10):
  parser, canonical writer (round trip tested), up to three channels per
  row, `decay=` beside the Tier 0 tables, `check` warnings per engine.
  `rtvc-mus` (replaces `rtvc-mus0`) compiles for either engine.
- IDE playback (2026-12-10): the `.mus` play row ([src/ui/music_pane.rs](../../src/ui/music_pane.rs),
  [src/emulator/music_play.rs](../../src/emulator/music_play.rs)) plays a
  song in the emulator from the top or the cursor's row, with muted
  channels. Checked in the web build: both engines play, Stop returns to
  BASIC, errors land on their line. Measured with the idle counter: 21-22%
  left with `3ch_adsr`, 88-92% with Tier 0.
- Music editor (2026-12-10, [src/ui/mus_editor.rs](../../src/ui/mus_editor.rs)):
  piano roll per section with three channels, drum lane for Tier 0,
  sections, play order and loop, instrument presets and per-engine fields,
  scale lock, undo; Space plays from the selected row. Checked in the web
  build: new song, place and hold notes, the written text, play from row.
- `INCMUS` (2026-12-10): emits a song's data for its engine with
  `NAME_ENGINE`, `NAME_DATA`, `NAME_SIZE` (and `NAME_BPM` for `3ch_adsr`);
  the players are built in for `INCLUDE` in the IDE and `rtvc-asm`. Tested
  by building both demo songs as IDE projects.
- BASIC export (2026-12-10, [src/emulator/mus_basic.rs](../../src/emulator/mus_basic.rs)):
  Copy BASIC in the editor and `rtvc-mus --basic`; a loader block at the
  program start, letter-pair `DATA` read by a small machine-code decoder
  (about 1 s for 1.7 KB), `EXT 0/1/3`. Emulator tests: Tier 0 plays beside a
  running BASIC loop, a second `RUN` skips loading, `NEW` keeps the player,
  `3ch_adsr` returns on a key.
- Play in the editor (2026-12-10, user request: the edit loop through the
  Screen's machine was slow): a hidden machine of the pane's own runs the
  same play program from a prompt snapshot (starts in about 15 ms), its
  sound mixed into the output; a play mark follows the heard row; placing
  or moving a note plays it alone. **In machine** keeps the old way.
  Stop keeps the mark and Play (or Space) goes on from it; the row
  numbers under the grid move it, also while playing; ⏮ goes back to the
  top. The view follows the mark into the next section; loop mode Loop
  song / Loop section / Play once. Live edits: a changed song with the same
  program layout and timing is patched into the running program, anything
  else plays again from the row heard at the next row.
  Checked in the web build (mark moves and loops, the Screen's machine
  stays at the prompt, 50 FPS).
- Tier 0 channel choice (2026-12-10, user request): `voice=N` on the song
  line, **plays 1 2 3** in the editor; drums stay on the drum lane.
- Importers (2026-12-10): `mus_import` reads MML (channels A-C, loops,
  ties, dots, triplets) and Standard MIDI Files (tracks chosen by role:
  highest, lowest, busiest) onto a sixteenth grid with repeated sections
  shared. `rtvc-mus --import`; pasted MML on the editor's start screen
  (checked in the web build: imported, played on `3ch_adsr`). Mabinogi
  MML (`MML@a,b,c;`, `n` notes, any length, tempo changes, the tempo
  set-up note dropped): all 12 songs of a public Mabinogi MML page import,
  and one played in the web build.
- Effects through the player (2026-12-10): `.sfx` effects convert to Tier 0
  instruments (`instrument_from_sfx`; `INCMUS "x.sfx"`; Copy for songs in
  the sound editor), checked on the bare-Z80 player against the `.sfx`
  pitches. The play row fires any instrument as an effect over a playing
  Tier 0 song (checked in the web build: the effect's envelope and pitch
  cut in), and plays files of instruments only.
- Both players run in tests on a bare Z80 against the score
  (`player_plays_the_demo_score`, `player_plays_the_compiled_rows`).

## Decisions found while implementing

- Only gameplay engines (low CPU cost) get effects; `3ch_adsr` is title
  music and needs none (user decision, 2026-12-10).

- BASIC export: `LOMEM` clears the BASIC stack, so the block cannot be a
  `GOSUB` subroutine; it is placed first. `EXT` through `USRTAB` (set by
  `POKE`) instead of `USR` variables. `READ`/`POKE` loading was measured at
  11 s per KB (numeric `DATA`) and 30 s (hex strings sliced in BASIC); the
  machine-code decoder makes it about 1 s.

- Playback uses the main emulator through Run's path (cold boot, inject,
  `RUN`), not an offline render: what is heard is the real machine.
- The IDE does not show CPU cost (user decision, 2026-12-10): users pick
  a player, and the player choice is the cost choice. The idle counter
  stays in the play program for developers' measurements.
- The editor rewrites the text from the song (as the sound editor does):
  comments are not kept. An edit that changes which instrument an earlier
  note names pins the instrument of every later note that would change.
- Fields an engine ignores stay in the song and in `to_text`; warnings name
  the first line of each problem, one per kind per section.
- `3ch_adsr` gets one pass of the play order; it restarts from the top, so
  `loop=` is a warning. Groove is averaged into the BPM.
- Notes outside an engine's range move by octaves (warned).
- The optimised Tier 0 player was checked against the previous one on a
  bare Z80: identical port output for 2000 ticks. Probing a running machine
  through the TCP debugger was misleading: `run_frames` frames hold several
  player ticks, and the instruction trace seemed to miss rows of the 3ch
  player (per-frame entry counts of exactly 16k/24k).

## Next

- Step 5 leftovers: a chord helper that fills channels 2-3 under a melody
  note; copy and paste of row ranges.
- Importers: ABC notation, SID (through Szalontai's converter output),
  MIDI drums mapped to drum instruments, MIDI chords as arpeggios, and a
  MIDI import (track choice) in the IDE.
- Player effect features from the plan not built yet: random pitch beyond
  noise, a repeat count.
- `INCMUS` does not print `rtvc-mus`'s engine warnings (the assembler has
  no warnings); the IDE editor shows them.
