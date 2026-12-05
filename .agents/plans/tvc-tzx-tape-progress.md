# TVC Tapes as TZX: Progress

Plan: [tvc-tzx-tape.md](tvc-tzx-tape.md).

Steps 1-7 are implemented (2026-12-05), not yet committed. Step 8 (WAV
import) and the snapshot tape position are open.

- **Step 1:** [info/tvc.md](../../info/tvc.md#files-and-blocks): files and
  blocks (unbuffered and buffered layouts) and the TZX representation,
  measured from what the ROM writes in rtvc, not only read from the listing.
- **Step 2:** [tvc_tape.rs](../../src/emulator/tvc_tape.rs): `decode_edges`
  (edge times to block bytes, as the ROM reader measures), `Block::parse`
  (framing and CRCs), `TvcTapeFile` (`from_cas`, `to_cas`, `blocks`,
  `describe`, `cas_file_name`), `encode_tzx`, `decode_files`,
  `read_tape_files`.
- **Step 3:** [tzx.rs](../../src/emulator/tzx.rs) `TapeBlock` (segment,
  byte offset, id, label) for TZX and TAP; `TapePlayer::seek_segment`,
  `seek_block`, `position`, `current_block`.
- **Step 4:** [tape.rs](../../src/emulator/tape.rs) holds a `TapePlayer`;
  `Emu::insert_machine_tape` takes `.tvt`, `.cas` and ZIP (`tvc_tape_image`);
  injection takes the file at the tape position; typed keys wait while the
  motor runs.
- **Step 5:** Devices > Tape: Wind to, Extract file, Save tape as..., shared
  with the Zx82 and CPC (`draw_tape_controls`).
- **Step 6:** `rtvc-cas2wav` renders from `tape_edges` (`wav_samples`,
  `wav_bytes` in the library), takes several `.cas` or a `.tvt`, `--name` or
  the old third argument. New `rtvc-tape` (`list`, `build`, `extract`), in
  the release workflow. `TapeBitstreamGenerator` is gone.
- **Step 7:** Record (`TapeInterface::set_record`, `Emu::set_tape_record`):
  each motor run's output edges go onto the image at the tape position
  (`recording_to_tzx`, `splice_recording`); blank tape when none is in;
  `REC` in the status bar.
- **Docs:** info/rtvc.md and info.hu/rtvc.md ("Cassette playback"), both
  READMEs ("Tapes"), CHANGES.md, the development skill, TODO.md.

## Findings

- TZX bits are most significant first; the TVC sends the least significant
  first, so turbo block bytes are bit-reversed. The plan said otherwise.
- Parity with the old generator: data blocks were identical byte for byte;
  header blocks differed only in the autostart byte, CAS bytes `87H`/`88H`
  (the old generator wrote zeros) and so the CRC. The old timings were not
  the ROM's; the new ones are.
- Typed BASIC lines can lose the first key of the next line (`30 CLOSE`
  arrived as `0 CLOSE`, `RUN` as `UN`). Tests keep lines short, or type a
  spare Return before `RUN`.
- A file is about 9.6 s of tape (two motor starts, the 4.8 s and 2.4 s
  pilots), so ROM load tests run 700 frames or more.

## Checked

- Tests: SAVE to a blank tape loads back; a buffered `OPEN OUTPUT` file of
  two data blocks reads back with `INPUT#`; splicing keeps earlier files and
  drops later ones; undecodable edges stay as `13H` pulses; the WAV's
  samples decode to the same files; tapes 5 % fast and slow load.
- CLI: build/list/extract of two programs round-trips byte for byte.
- Web full build: Record inserts "new tape.tvt" and shows the tape controls.

## Not done

- Step 8, WAV import (optional).
- Snapshot resume: the plan's block index plus offset, so re-inserting the
  same tape after loading a snapshot resumes there.
