# rtvc Developer Notes

This document collects practical development findings that are useful while
working on rtvc but do not belong in the implementation-neutral TVC hardware
reference. Add short, verified notes here when an experiment uncovers a workflow
sharp edge, debugger trick, or repository-specific convention.

## CAS Injection and BASIC Startup

The `-i` / `--inject` command-line option writes a TVC CAS payload directly into
the active machine's BASIC memory before normal emulation starts. For
`BASIC_START` helper programs this means:

```bash
mkdir -p target/coding
cargo run --bin rtvc-asm -- --format cas \
  coding/tvc-interrupt-raster-probe.asm \
  -o target/coding/tvc-interrupt-raster-probe.cas
cargo run --bin rtvc -- -i target/coding/tvc-interrupt-raster-probe.cas
```

is not reliable from a cold boot. The CAS bytes are injected before BASIC has
finished cold-start initialization, and BASIC may later clear or reinitialize
the program area around `19EFH`.

Use a booted snapshot when testing injected `BASIC_START` programs:

```bash
cargo run --bin rtvc -- snapshots/boot12dos.rtvcsnap.zip \
  -i target/coding/tvc-interrupt-raster-probe.cas
```

This starts from initialized BASIC/VT-DOS state and then injects the tokenized
BASIC stub and machine-code payload. A mapped memory read can verify the result:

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
cargo run --bin rtvc -- snapshots/boot12dos.rtvcsnap.zip \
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
(or `pong.cas`) into a booted snapshot:

```bash
cargo run --bin rtvc -- snapshots/boot12dos.rtvcsnap.zip \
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
