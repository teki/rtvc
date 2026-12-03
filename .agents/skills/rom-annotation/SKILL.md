---
name: rom-annotation
description: "Use when annotating or correcting the hand-maintained ROM listings in roms/ (TVC12_D3/D4/D7 BASIC 1.2, VT-DOS12-DISK pages): inline comments, labels, EQUs, decoding data vs code, and checking claims in the emulator. Covers the comment style, the byte-identical check, symbol regeneration, the emulator probe client, known pitfalls, and progress."
---

# ROM Listing Annotation

The listings in [roms/](../../../roms/README.md) are hand-maintained source
files that must assemble byte-identical to the ROM images. The goal is a
listing that reads like `roms/48.rom.asm`: the explanation is next to the
instructions, not only in a header.

## Rules

- **Bytes are the authority.** Every edit must keep the listing
  byte-identical. Run the check after every edit, not at the end.
- **Do not trust old prose.** Header text that came from OCR'd books or the
  first automated pass was wrong in several places (examples below). Before
  keeping or rewriting a claim, read the code; if it is still unclear, check
  it in the emulator. Say in the listing when a claim was checked in the
  emulator.
- **Do not regenerate listings** with `rtvc-disasm` over `roms/*.asm`: it
  discards all annotation.
- Commit only when the user asks (AGENTS.md policy).

## Style

Follow the annotated parts of `roms/TVC12_D4.64K.asm` (`IRQ_HANDLER`,
`RST30_DISPATCH`, the keyboard and video drivers) and the D3 runtime core.

- A short header per routine: the dashed title box, a few sentences on what
  it does and why, `Entry:` / `Exit:` lines. Leave out what the inline
  comments already say.
- A comment on almost every instruction, starting at column 41 (instruction
  `ljust(36)` + ` ; `). Say what the instruction achieves, not what it is
  ("A = 80H if enabled", not "rotate right").
- Section summary blocks (`; ====`) for shared data formats: the stack number
  format, video RAM layout, the cassette recording format.
- Name labels by meaning (`KB_INT_DECODE`, `LINE_LEFT`); replace `Lxxxx` when
  you annotate a routine. Keep an old wrong-but-published name as a second
  label on the same line if other tools may use it
  (`CHANNEL_CHAR_IO:` + `PRINT_NUMBER_OR_SPECIAL:`).
- Data is `DB` / `DW` / `DS`: jump tables as `DW` with the target name and a
  comment per entry; strings as `DB 08H, "VIDEOTON"`; long fills as `DS`.
- Inline operands are `DB` with a decoding comment: `RST 08H` + error code,
  `RST 18H` + bytecode (one `DB` per operation: `PUSH_X`, `CONST 35: PI/2`,
  `MUL (last)`), `RST 30H` + function byte, inline counted text.
- A byte that hides an entry point (the `LD A,n` / `LD BC,nn` skip idiom)
  stays `DB xxH ; = <instruction> when run from here, hiding the entry below`.
- RAM cells get `EQU` names in the block before `ORG`; keep the block sorted
  by address. Calls into the other SYS half use names imported as `EQU`.
- `LD HL,nnnn` feeding the `FFF0H` page-and-jump gateway targets the other
  ROM bank: keep it hex and name the target in a comment.

## Workflow per chunk

1. Read the chunk without its old comments:
   `sed -n 'A,Bp' roms/X.asm | grep -v '^;' | grep -v '^$'`.
2. Find callers of each internal label (`grep -n '\bLxxxx\b' roms/*.asm`) to
   learn the calling convention before naming it.
3. Check unclear behaviour in the emulator (below).
4. Write the new section to a scratch file and splice it in by line range
   (replace from a unique start line up to a unique stop line). Keep the
   section's instruction sequence identical; only labels and comments
   change.
5. Rename references to the replaced `Lxxxx` labels **in that file only**
   (see pitfalls), and update gateway comments in the other listings.
6. Check, regenerate symbols, test:

```bash
python3 scripts/check_rom_listings.py
```

```bash
cargo xtask rom-symbols
```

```bash
cargo xtask rom-symbols --check
```

```bash
cargo test --release --lib
```

7. Update [roms/README.md](../../../roms/README.md) (the list of annotated
   ranges) and the `CHANGES.md` Unreleased entry.

`cargo xtask rom-symbols` only covers the three TVC12 listings. New named
labels become symbol stubs; moving a label to another address drops its
curated prose (acceptable, but say so). EQU names are skipped.

## Checking in the emulator

Build and start a headless emulator, then drive it with
[scripts/rtvc_probe.py](../../../scripts/rtvc_probe.py):

```bash
cargo build --release --bin rtvc --bin rtvc-asm
```

```bash
./target/release/rtvc --headless --port 8765
```

```python
import sys; sys.path.insert(0, "scripts")
from rtvc_probe import Probe
p = Probe(8765); p.wait_boot()
p.run_asm("""
        LD IY,7F00H
        LD HL,1234
        CALL 0FA2BH             ; INTEGER_TO_STACK
""")
print(p.mem(0x7F00 - 9, 9))
p.breakpoint(0xC412); print(p.continue_to_break())   # registers at a hit
p.type_text("PRINT 6*7\n"); p.screenshot("/tmp/shot.png")
```

Techniques that worked:

- **Call a ROM routine directly** from a test program with registers set up,
  then read memory (number format, `CH_POS`, `CH_DEF`, the block I/O bug).
- **Breakpoints plus `status`** to see register values at a ROM address over
  several hits (interrupt path, `PAINT` flags). Log values in a loop.
- **Type BASIC and take a screenshot** to see user-visible behaviour, then
  read the image. Read stored program bytes from `TEXT_START` (1722H) to see
  tokenization.
- **Key presses** with `key_tap(code, mods)` (JS codes: 16 SHIFT, 17 CTRL,
  18 ALT, 20 LOCK) and RAM reads to watch keyboard state.

Pitfalls of the probe:

- Each test program must set SP (`run_asm` does); otherwise it inherits
  whatever SP the CPU was paused with and can end up halted.
- `instruction_trace_list` hangs on large traces: use breakpoints.
- Typing too fast drops keys while BASIC is busy (keep the 0.15 s delay).
- Kill the emulator when done; each run needs its own port if an old one is
  still shutting down.

## Pitfalls found so far

- **Renames across files.** D3, D4 and D7 each have their own `Lxxxx`
  labels; the same address name in D7 is a different routine. Rename only in
  the file that owns the label, then fix gateway comments by hand.
- **Mechanical symbolization mistakes.** The first pass named `LD BC/DE`
  immediates that matched RAM addresses; some are counts or screen
  coordinates (`LD BC,USRTAB+7` was `LD BC,0028H`). Check `LD rr,NAME` lines
  that feed `LDIR`, `ADD`, `RST 30H` or `CAS_WRITE_PERIODS`.
- **The other ROM bank.** In SYS code, `LD HL,Fxxx` into the gateway and
  `JP F000H` after `OUT (02H),C0H` reach the EXT ROM.
- **Wrong old prose found and fixed:** the RST 30H direction bit (bit 7 set
  = input), `V_FLAG` bits, `CH_DEF` range (80H-DFH), `CH_POS`, keyboard lock
  modes, `CAS_BORDER_SAVE`, misplaced labels (`CASSETTE_STATUS_STRINGS`,
  `BASIC_ERROR_MESSAGES`), misnamed routines (`PRINT_NUMBER_OR_SPECIAL`,
  `EXPANSION_INPUT/OUTPUT_DISPATCH`).
- **ROM bugs worth recording:** `OUT_CHARS_SAFE` / `IN_CHARS_SAFE` return
  into BC instead of reporting FAH when a block is above HI_MEM.
  `FP_DIV` has no exponent overflow check (`1E60/1E-10` prints 0).
  `XOR` computes the high byte with OR (`256 XOR 256` is 256).

## Sources

- The ROM images and the code: authoritative.
- [books/tvc_rom-kaszanyiczki.md](../../../books/tvc_rom-kaszanyiczki.md):
  Kaszanyiczki's commented ROM listing, with per-line Hungarian comments that
  are good for routine purposes. It is proofread against the scans, so
  addresses, bytes and comments are reliable as a transcription. The author's
  claims still need checking against the code. Find an address with
  `grep -n '^C4D0 ' books/tvc_rom-kaszanyiczki.md`.
  It numbers the RST 18H arithmetic operations 0 add, 1 divide, 2 multiply,
  3 subtract, 4 negate. Its "left/right" for digit shifts follows the
  written number, so "left" is towards higher digits.
- [books/tvchardver/tvchardver.md](../../../books/tvchardver/tvchardver.md):
  the TVC hardware book (ports, paging, interrupts, timing, CRTC, Z80 tables).
  Corrections to the print are in `books/tvchardver/ERRATA.md`.
- [books/kezelesiutmutato/kezelesiutmutato.md](../../../books/kezelesiutmutato/kezelesiutmutato.md):
  the user guide shipped with the TVC: editor control keys, BASIC usage,
  the error message list and the keyboard code tables, useful for naming
  editor, error and keyboard routines. See
  [books/README.md](../../../books/README.md) for how the books are laid out.
- `/Users/teki/dev/tvcdocs/TVC_ROM/TVC_ROM.md` (Lüdányi: explanations; leaves
  some routines, such as `PAINT`, unexplained). This is a raw OCR conversion of
  poor quality, so use it only as a hint.
- [info/tvc.md](../../../info/tvc.md) for hardware ports and formats.

## Tracing code boundaries

[tools/rom_trace.py](tools/rom_trace.py) follows control flow from entry
points and reports where a listing hides code in `DB`, decodes data as code,
or splits instructions wrongly. It knows the TVC inline-operand conventions
(`RST 08H`/`18H`/`30H`); add handlers for other conventions (for example
`CALL PRINT_INLINE_TEXT` + counted string) through `Image.inline_calls`.
Computed jumps are invisible to it: add their targets with `--entry`,
`--counted-table` or `--word-table`.

```bash
python3 .agents/skills/rom-annotation/tools/rom_trace.py roms/VT-DOS12-DISK.ROM --origin C000H --length 1000H --entry C21CH --counted-table C00DH --listing roms/VT-DOS12-DISK.page0.asm
```

The TVC12 mechanical pass used this tracer plus a one-off emitter that
rebuilt each listing from the trace (keeping comments and named labels by
address, re-decoding code with `rtvc-disasm`, symbolizing operands) and was
checked byte-identical. For VT-DOS, either fix the reported places by hand
or write a similar emitter for the page listings.

## VT-DOS

The same workflow applies to the four `VT-DOS12-DISK.pageN.asm` listings, with
these differences:

- They have not had the tracing pass yet; `rom_trace.py` on page 0 already
  shows code inside `DB` lines. Do that first, page by page. Each page is a
  4 KiB window at C000H; calls to other pages go through the card's page
  register and look like ordinary calls into C000H-CFFFH, so trace each page
  with its own entry points.
- `cargo xtask rom-symbols` does not cover them; they only have
  `comments.json` files. There is no symbol regeneration step.
- D000H-DFFFH is the card's RAM (`DBC1H` is the IRQ vector target), not ROM.
- In the emulator, VT-DOS needs the HBF disk card in a slot and a disk image.

## Progress

Annotated inline (see roms/README.md for the exact ranges):

- D4: interrupt path, RST 30H dispatcher, kernel, keyboard, printer, sound,
  cassette forwarders, block I/O helpers, video and graphics (including
  PAINT), jump tables.
- D7: cassette motor, text, physical block read/write, timing, CRC.
- D3: runtime core (FB5BH-FFFFH), number conversion and BASIC-stack helpers
  (F80EH-FB5AH).
- D3: floating-point arithmetic (F48EH-F7CDH). Found: strings compare by
  length first; FP_DIV turns an exponent overflow into 0; the largest
  exponent is 7EH.
- D3: expression evaluator and symbol table (F0A4H-F48DH). Found: XOR ORs
  the high bytes; ^ is left to right; a DEF function argument cannot start
  with an operator or "(".
- D3: built-in functions and RST 18H operations (EA68H-F0A3H), D4 RST 18H
  operation table and numbered constants. All D3 RST 18H bytecode is one
  `DB` per operation with the operation name (mnemonics in the D3 summary
  block); a small decoder (op names, CONST n names) did the conversion.
- D3: statements (E000H-EA67H); D4 statement-loop exits named
  (`RUN_STATEMENT`, `STATEMENT_END`, `STATEMENT_END_A`, `RUN_FROM_LINE`).
  Found: ELSE needs ":" before it; INPUT PROMPT/#n need ":" after them;
  only the last point of a comma-separated PLOT is plotted; `SET n,...`
  calls any RST 30H function; SOUND's volume/duration live in USRTAB
  entries 5-6. Comments were attached by address from a spec file (a
  label-per-line assembly gives each line's address), so no instruction was
  retyped.
- D4: screen editor (`EDITOR_JUMP_TABLE` .. `EDITOR_SHIFT_RIGHT`). Rows are
  40H/20H/10H characters (64/32/16) in 2/4/16 colour mode; `0E4FH+row`
  holds the row's character count with bit 7 for a continued row. Found:
  CR only returns to column 1 (it does not clear the row); LF keeps the
  column; TAB from column 1 moves to column 9.
- D4: startup, command loop, tokenizer, program lines, LIST/DELETE, RUN,
  TRACE (D9EFH-DFFFH); keyword table one `DB` per token. Found: line
  numbers are 1-9999 (fractions dropped, others run at once); no word
  boundaries in tokenizing (TOTAL = TO + "TAL"); DATA/REM text keeps its
  case; editing a line makes CONTINUE fail. 171CH is `TEMP_PTR`, 1706H
  `TRACE_CLASS`, 1703H `NEW_PENDING`.
- D7: cassette file layer (F3D8H-F6DDH, `EXT_CAS_CHIN_OUT` .. `CAS_BKOUT`).
  The ROM tape path can be tried in the emulator with `-t file.cas` after
  `POKE 2821,5:POKE 2829,5` (the host file card otherwise owns channel 5).
  Found: LOAD prints "Found:" for other files and keeps searching; names
  are upper-cased; buffered files are one tape block per 256 bytes.

Planned order for the rest:

1. D7 card handling and serial driver (F000H-F3D7H), then D7 PRINT USING
   (`LFCB5`/`LFF9C`, returns into D3 PRINT) and the rest from FD00H.
2. VT-DOS pages.

Update this list when a chunk is committed.
