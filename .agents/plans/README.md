# Implementation Plans

This directory contains detailed, actionable plans for substantial emulator
work.

[TODO.md](../../TODO.md) is the high-level backlog: it records what should be
added or fixed. A plan in this directory explains how a selected item should be
implemented, including scope, design decisions, integration points,
implementation order, limitations, and focused validation.

## Conventions

- Use a short descriptive kebab-case filename, such as
  `instruction-trace.md`.
- Link to the corresponding [TODO.md](../../TODO.md) entry when one exists.
- Prefer clear module boundaries and explicit integration points over detailed
  pseudocode that will quickly become stale.
- Record significant scope and design decisions so later agents do not need to
  rediscover them.
- Update the plan when implementation changes an important decision. Keep
  user-facing and implementation reference documentation authoritative for
  completed behavior.
- When a plan is done, check that the reference docs cover it, move any
  leftovers to [TODO.md](../../TODO.md), and delete the plan and its progress
  record. Git history keeps them.
- When implementation begins, create a sibling `<plan-name>-progress.md` file.
  Keep it as a concise continuation record: current status, completed work,
  decisions discovered during implementation, validation already run, and the
  next concrete steps. Update it whenever a work session materially changes
  the implementation state.

## Current Plans

The C80 plans are a separate track: C80 is not part of the IDE yet.

- [C80 Compiler and Integrated Source View](c80-compiler.md)
  ([Terra execution plan](c80-compiler-execution.md),
  [status](c80-compiler-progress.md), [findings](c80-compiler-findings.md))
- [C80 Compiler Hardening](c80-hardening.md) — correctness, spills, shifts,
  code quality, tests, and documentation fixes from the 2026-11-12 review
  (done; [progress](c80-hardening-progress.md))
- [C80 correctness and Z80 code generation](c80-correctness-codegen.md) —
  Terra execution plan for the 2026-12-16 review, R0–R8 (planned)
- [C80 Compile-Time Functions and Tables](c80-comptime-tables.md) —
  `@comptime` functions, `@table` initializers, `const` arrays, and `*`/`/`/`%`
  in constant expressions (design)
- [Music Editor and Players](music-editor.md) — one song format over
  several TVC player engines, assembly and BASIC export, sound effects and
  MML/MIDI import (implemented; leftovers in the
  [progress record](music-editor-progress.md#next))
- [Focused Execution Trace](instruction-trace.md) — resumable focused
  capture, export, historical memory maps and compact output for the
  instruction trace (proposed;
  [existing implementation progress](instruction-trace-progress.md))
- [rtvc-asm Repetition and Cycle Timing](rtvc-asm-repetition-and-timing.md)
  — `REPT` (done), `CYCLES` and `DELAY` (open;
  [progress](rtvc-asm-repetition-and-timing-progress.md))
- [TVC Tapes as TZX (`.tvt`)](tvc-tzx-tape.md) — TZX-based TVC tape images
  with several named files, buffered blocks, a block list with seeking,
  `SAVE` recording, and `.cas` kept as an input format (steps 1-7 done;
  WAV import and snapshot resume open,
  [progress](tvc-tzx-tape-progress.md))
- [TVC Video Signal Pipeline and Television Sync](tvc-video-signal-pipeline.md)
  — implemented; hardware verification open
  ([progress](tvc-video-signal-pipeline-progress.md))
- [TVC Video Timing Corrections](tvc-video-timing.md) — Motorola address and
  display timing, TVC blanking, and television sync (planned)
