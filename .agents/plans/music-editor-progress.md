# Music Editor and Players — Progress

Plan: [music-editor.md](music-editor.md).

## Status

Steps 1-4 of the implementation order are done:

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
- Both players run in tests on a bare Z80 against the score
  (`player_plays_the_demo_score`, `player_plays_the_compiled_rows`).

## Decisions found while implementing

- Playback uses the main emulator through Run's path (cold boot, inject,
  `RUN`), not an offline render: what is heard is the real machine.
- The IDE does not show CPU cost (user decision, 2026-12-10): users pick
  a player, and the player choice is the cost choice. The idle counter
  stays in the play program for developers' measurements.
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

- Step 5: editor UI on top of `music::Song` and `to_text`, reusing the
  play row; show the playing row (the program could publish its row).
- Steps 6-9: `INCMUS`, BASIC export, effects through the player, importers.
