# TODO

Open issues and planned improvements for the TVC emulator.

## CPU Emulation

- [ ] Emulate the 32K/64K boards' one-T-state opcode-fetch `/WAIT` for slow
  cartridges, expansion cards (`NSLOWEXP`), and jumpered system ROM, once the
  factory jumper fitting is known. See
  [Opcode fetch wait state](info/tvc.md#opcode-fetch-wait-state-on-32k-and-64k-boards).
- [ ] Sample `/INT` at the rising edge of an instruction's final T-state, as the
  Zilog manual specifies. rtvc currently accepts a request raised up to the
  very end of the instruction, so one arriving during the last T-state is
  taken one instruction earlier than on hardware. The shift is at most one
  instruction and does not affect the `tvc-timer` raster test.

## Video Emulation

- [ ] Correct Motorola MC6845 address latching and display-enable timing,
  then refine TVC blanking and television sync. See the
  [TVC video timing plan](.agents/plans/tvc-video-timing.md).
- [ ] Verify the video signal pipeline against hardware.
  - Measure the SN74LS123 pulse widths on a real board. Widths calculated from
    the schematic are in the [hardware reference](info/tvc.md#output-pipeline-blanking-and-sync).
  - Run the [MA9 blanking test](.agents/plans/tvc-video-timing.md#ma9-test-on-a-real-tvc)
    on a real TVC.
  - Compare boot, VT-DOS, and Laser Squad captures with real hardware.
  - Add a video throughput benchmark if profiling shows the signal ring matters.
  See the [progress record](.agents/plans/tvc-video-signal-pipeline-progress.md).

## Multi-System Architecture

- [ ] Extend the experimental CPC 464 beyond booting to BASIC and loading
  CDT tapes: AY-3-8912 audio, CPC snapshot (`.sna`) loading, exact
  Gate Array wait-state timing instead of 4 T-state rounding, and the web
  build (ROMs are currently read from `roms/` on native only).

## Developer Workspace

- [ ] Keep more developer state in IDE projects (`project.toml` exists, see
  [info/rtvc.md](info/rtvc.md#ide-and-projects)).
  - Store bank-aware breakpoint definitions, including enabled state and
    user-defined labels.
  - Store open buffers and other editor state without coupling them to the
    global dock layout.
  - Recent projects.

- [ ] Extend the IDE.
  - Add a source-level debugger: breakpoints in the editor gutter and the
    current line marked. It shares the source-to-address mapping with phase 2
    of the C80 plan below.
  - A richer code editor component, once the web download can afford it.

- [ ] Extend the music editor and player tooling.
  - Add a three-channel chord helper and copy and paste of row ranges.
  - Add ABC and SID import, MIDI drum mapping and chord arpeggiation,
    and MIDI track selection in the IDE.
  - Add random pitch beyond noise and an effect repeat count.
  - Surface player engine warnings from `INCMUS`.
  - Evaluate other TVC player engines and the proposed second voice over
    the hardware oscillator before adding a song format or player option.

- [ ] Finish remaining `rtvc-asm` timing and workflow items.
  - Add cycle counting (`CYCLES`, instruction T-states, listing column) and
    `DELAY` per the
    [repetition and timing plan](.agents/plans/rtvc-asm-repetition-and-timing.md).
  - Let `rtvc-tocas` read files, so `INCLUDE`, `INCBIN` and `IMPORT` work
    there as in `rtvc-asm` (use `rtvc-asm --format cas` until then).
  - Make the debugger's `asmfile` command send the source path, so the
    debugger can resolve includes.
  - Macro overloads by operand shape (`reg8`, `reg16`, `imm`, `mem`,
    `index`), once plain macros have been used in real ports.

- [ ] Mature the C80 compiler. See the
  [C80 Compiler and Integrated Source View plan](.agents/plans/c80-compiler.md).
  - Improve address reuse and register allocation in hot loops. Test
    pointer induction against index wrap, writes and live-out counters.
    Bubble sort takes 3.75× the cycles of hand-written Z80.
    See the [code quality measurements](info/developer.md#c80-validation-and-code-quality).
  - Use C80 for real programs; it is still work in progress and untested
    outside its own test suite and tutorial examples.
  - Language, ABI and tooling follow-ups:
    - `*` by a compile-time constant (shift-add, no runtime helper).
    - Arrays of pointers.
    - Calling ASM exports from C80, with a declared contract and stack bound
      (F-029).
    - Interrupt handlers and a re-entrancy policy for static slots.
    - Explicit `save` blocks and a `repeat` loop.
    - Cycle budgets in the source and profiling against emulator timing.
    - A Hungarian C80 reference in `info.hu/`.
  - Compile-time functions and lookup tables (`@comptime`, `@table`,
    `const` arrays). See the
    [C80 Compile-Time Functions and Tables plan](.agents/plans/c80-comptime-tables.md).
  - Reject or properly expand `REPT` and macros in inline `asm`: the body
    checker does not see them, so stack checks can be bypassed or the build
    fails with `cg-internal`.
  - Phase 2: integrated source/assembly view that preserves
    source-to-assembly-to-address provenance for editor and debugger
    integration, and shows generated bytes and static T-state information
    without blocking real-time emulation.

## Debugger

- [ ] Extend instruction tracing with resumable focused capture, file export,
  historical memory maps and mapping changes, compact block-instruction output,
  and verified negligible disabled overhead. See the
  [Focused Execution Trace plan](.agents/plans/instruction-trace.md).

- [ ] Unify debugger infrastructure across the dock UI and TCP interface.
  - Move event generation and buffering out of the integrated UI into a shared
    debugger core.
  - Expose the same breakpoint, control, ROM trace, and future event streams to
    both dock and TCP clients.
  - Give each consumer an independent cursor or subscription so one client
    cannot drain events before another receives them.
  - Support event-category filters and explicit subscription controls to avoid
    tracing overhead when no consumer requests a stream.
  - Keep event records structured and bank-aware, with sequence, address,
    cycle/timing, and summary fields where applicable.
  - Make debugger commands and state mutations use shared core operations so
    dock and TCP behavior remain consistent.
  - Extend the newline-delimited TCP protocol and Python client with event
    subscription and structured asynchronous notifications.
  - Decide whether TCP step and continue commands truncate a rewound Frame
    History timeline, as the integrated controls already do.

- [ ] Improve breakpoint management.
  - Make breakpoint identity bank-aware rather than address-only.
  - Allow individual breakpoints to be enabled and disabled without deleting
    them.
  - Save breakpoints as part of a developer project.
  - Allow breakpoints to have user-defined labels.
  - Show active breakpoints as red dots in the disassembly view.

- [ ] Improve address navigation and bank handling across debugger views.
  - Define a consistent bank-qualified address model because the same CPU
    address can refer to different physical memory.
  - Decide how mapped CPU addresses, raw banks, breakpoints, user labels, and
    editor symbols refer to one another.
  - Persist user-defined labels as part of the developer project.
  - Add a jump-target dropdown to memory-interpreting views such as
    Disassembly and Memory.
  - Include CPU register values, breakpoints, and user-defined labels as jump
    targets.
  - Do not include ROM database labels in this general jump-target dropdown.
  - Make navigation preserve or explicitly select the intended memory bank.

- [ ] Support multiple independent Disassembly panes for reverse engineering.
  - Give each pane its own address, bank context, and follow-PC state.
  - Allow panes to be opened, closed, docked, and persisted independently.
  - Reuse the shared bank-aware navigation and project labels.

- [ ] Add layered visual debugging overlays to the TVC screen.
  - Render overlays above the TVC framebuffer with configurable translucency,
    initially around 0.5 alpha.
  - Make each information layer independently toggleable.
  - Clear transient overlay state at the start of every new TVC frame.
  - Begin with scanline granularity.
  - Highlight the current CRTC scanline in blue.
  - Highlight scanlines traversed while the CPU is halted in red.
  - Add a video-memory-write layer that records both the CRTC beam line at the
    time of each CPU write and the destination video line affected by that
    write. This should make it visually obvious when drawing code is behind the
    raster beam.
  - Initially highlight destination video lines in white and corresponding beam
    lines in green, using scanline granularity before increasing spatial and
    timing precision.
  - Support overlays in both fast-frame and interleaved video modes.
  - Explore aggregation, decay, sampling, or pause-only presentation so
    continuous execution remains readable when many video-memory writes occur.

## Storage And Expansion

- [ ] Replace the device menus with one device panel that stays open, and move
  machine changes into a dialog with one reboot. Includes fixes for disk eject
  and for unsaved disk changes lost on a machine change. See the
  [device panel plan](.agents/plans/device-panel.md).

- [ ] Add UPM cartridge support.

- [ ] Host file card: check where BASIC 2.2 keeps its card table, and test
  the Devices menu's host folder options and the web upload and download
  by hand.

- [ ] TVC tapes: import WAV recordings of real tapes, and resume the tape
  position when a snapshot is loaded and the same tape inserted again. See
  the [TVC TZX Tape plan](.agents/plans/tvc-tzx-tape.md) (steps 1-7 done).

- [ ] TVC tape audio input: feed live audio (line-in or microphone) and WAV
  imports into `ECIN` through a model of the real input stage, instead of a
  plain zero-crossing slicer. The model is the 66 Hz-5.6 kHz band-pass, the
  comparator with hysteresis scaled to the input level, the inverted
  polarity and the op-amp's slew delay, from the HBA (±5 V) or HBA-2 (±12 V)
  values in [Cassette Interface](info/tvc.md#analog-paths). Optionally,
  WAV export can pass the output through the 3.7 kHz output low-pass. Use it
  to check how far turbo loaders can be pushed.

- [ ] Upgrade egui past 0.33 once a later release is worth its size. egui 0.34+
  renders text with `skrifa`, `vello_cpu` and `harfrust`, adding about
  0.6 MB to the compressed full web download
  ([egui#8328](https://github.com/emilk/egui/issues/8328)). Upgrade when web
  text gets lighter (browser-drawn text is proposed in
  [egui#5828](https://github.com/emilk/egui/issues/5828)) or a needed feature
  justifies the cost. The IDE's own `TextEdit` editor no longer needs the
  editor crates.

## Web On Phones

- [ ] A configurable row of TVC key buttons for games that use keys instead of
  the joystick, settable per game from the URL beside `?run=`.
- [ ] Full web on narrow screens: Simple mode, larger UI scale, a collapsible
  menu bar, and a fullscreen button with landscape lock where supported.
- [ ] Installable web app (manifest, offline service worker).
- [ ] Verify on real iOS Safari and Android Chrome: soft keyboard, audio
  start, and Fast frame performance on mid-range phones (phones already
  default to Fast frame). The on-screen joystick works in iPhone Safari;
  gamepads (over https) and Android are untested, and in landscape the
  D-pad overlaps the picture by a few pixels on 19.5:9 phones.

## Help

- [ ] Extend the integrated help with topics beyond its Keyboard, BASIC,
  Assembly and VT-DOS tabs.

- [ ] Re-translate [info.hu/tvc.md](info.hu/tvc.md) from
  [info/tvc.md](info/tvc.md). It has fallen behind: for example it has no CAS
  section and still links the removed `cas.md` and `hbf.md`.
