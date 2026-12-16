# Implementation Plans

This directory contains detailed, actionable plans for substantial emulator
work.

[TODO.md](../../TODO.md) is the high-level backlog: it records what should be
added or fixed. A plan in this directory explains how a selected item should be
implemented, including scope, design decisions, integration points,
implementation order, limitations, and focused validation.

## Conventions

- Use a short descriptive kebab-case filename, such as
  `frame-history-debugger.md`.
- Link to the corresponding [TODO.md](../../TODO.md) entry when one exists.
- Prefer clear module boundaries and explicit integration points over detailed
  pseudocode that will quickly become stale.
- Record significant scope and design decisions so later agents do not need to
  rediscover them.
- Update the plan when implementation changes an important decision. Keep
  user-facing and implementation reference documentation authoritative for
  completed behavior.
- When implementation begins, create a sibling `<plan-name>-progress.md` file.
  Keep it as a concise continuation record: current status, completed work,
  decisions discovered during implementation, validation already run, and the
  next concrete steps. Update it whenever a work session materially changes
  the implementation state.

## Implementation Order

Decided 2026-12-05 for the device, workspace and tape work:

1. [Devices Menu and Active Device](devices-menu.md) (done).
2. [Play and Developer Views, Projects](workspace-modes.md) (done).
3. [TVC Tapes as TZX](tvc-tzx-tape.md). Step 5 (block list, Save tape) goes
   into the Devices menu's Tape entry.
4. The remaining [Integrated Editors](editors-progress.md) work (image
   editor select/move, grab from screen; done).

The C80 plans are a separate track: C80 is not part of the IDE yet.

## Current Plans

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
- [Integrated Editors](editors.md) — PICO-8-style IDE
  panes (the A:/B: panes are superseded by the workspace plan), one rtvc root folder, a
  two-panel file manager with DSK support, a dev boot snapshot for Run, and
  later image, sound, and source-level debugging (design)
- [Music Editor and Players](music-editor.md) ([progress](music-editor-progress.md)) — one song format over
  several TVC player engines (Tier 0 hardware oscillator, Szalontai's
  `3ch_adsr`), assembly and BASIC export, sound effects through the player,
  and later MIDI/MML import (design)
- [Play and Developer Views, Projects](workspace-modes.md) — one machine,
  Play and Developer views with Debug/IDE layout presets, one IDE pane,
  projects with `project.toml` and an entry file, the host file card on the
  project folder, a LOAD/SAVE device selector, and Run on the project's
  machine (implemented; [progress](workspace-modes-progress.md))
  ([user stories](workspace-modes-stories.md))
- [Devices Menu and Active Device](devices-menu.md) — one Devices menu (Tape,
  VT-DOS, host folder), the active `LOAD`/`SAVE` device in the status bar,
  choosing it through the class 5 selectors, and a boot default
  (implemented; [progress](devices-menu-progress.md))
- [Web Joystick](web-joystick.md) — on-screen D-pad and gamepads on TVC
  joystick rows 8 and 9 in both web bundles
  (implemented; [progress](web-joystick-progress.md))
- [Expansion Card Abstraction and Host File Device](expansion-cards-and-host-file-device.md)
  ([progress](expansion-cards-and-host-file-device-progress.md))
- [Frame History Debugger](frame-history-debugger.md)
  ([progress](frame-history-debugger-progress.md))
- [Focused Execution Trace](instruction-trace.md)
  ([existing implementation progress](instruction-trace-progress.md))
- [rtvc-asm Repetition and Cycle Timing](rtvc-asm-repetition-and-timing.md)
  ([progress](rtvc-asm-repetition-and-timing-progress.md))
- [rtvc-asm Workflow Improvements](rtvc-asm-workflow-improvements.md) —
  expressions, `PHASE`, includes and symbol import, debugger breakpoints,
  CAS output, local labels, structs, and macros, ranked from a survey of
  popular 8-bit assemblers
  ([progress](rtvc-asm-workflow-improvements-progress.md))
- [TVC Tapes as TZX (`.tvt`)](tvc-tzx-tape.md) — TZX-based TVC tape images
  with several named files, buffered blocks, a block list with seeking,
  `SAVE` recording, and `.cas` kept as an input format (steps 1-7 done;
  WAV import and snapshot resume open,
  [progress](tvc-tzx-tape-progress.md))
- [TVC Video Signal Pipeline and Television Sync](tvc-video-signal-pipeline.md)
- [TVC Video Timing Corrections](tvc-video-timing.md) — Motorola address and
  display timing, TVC blanking, and television sync (planned)
