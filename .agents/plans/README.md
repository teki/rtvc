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
- When a plan is done, preserve useful validation in the relevant docs,
  move remaining work to [TODO.md](../../TODO.md), and remove the plan
  and its progress record.
- When implementation begins, create a sibling `<plan-name>-progress.md` file.
  Keep it as a concise continuation record: current status, completed work,
  decisions discovered during implementation, validation already run, and the
  next concrete steps. Update it whenever a work session materially changes
  the implementation state.

## Current Plans

The C80 plans are a separate track: C80 is not part of the IDE yet.

- [C80 Compiler and Integrated Source View](c80-compiler.md)
  ([Terra execution plan](c80-compiler-execution.md),
  [status](c80-compiler-progress.md), [findings](c80-compiler-findings.md)) —
  standalone compiler through E13 complete. Phase 2 IDE integration and
  optional E14 CAS compression are open.
- [C80 Compile-Time Functions and Tables](c80-comptime-tables.md) —
  `@comptime` functions, `@table` initializers, `const` arrays, and `*`/`/`/`%`
  in constant expressions (design)
- [Device Panel and Machine Settings Dialog](device-panel.md) — one panel for
  media and the active device, and a dialog for machine changes that need a
  reboot (in progress, [progress](device-panel-progress.md))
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
