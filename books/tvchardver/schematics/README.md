# TVC main board schematics, as text

Transcriptions of the Videoton drawings attached to Benedek–Monok, *TV-Computer hardver*
([../tvchardver.md](../tvchardver.md)). The scans (600 dpi TIFF, about 100 MB) are not in the
repository. They are at <https://tvc.homeserver.hu/html/tvc_hardvertervrajzok.html>:

| Download | Content |
| --- | --- |
| `hba.zip` | HBA main board (32K and 64K), 11 A3 sheets, drawing 21-5109170002C |
| `hba-2.zip` | HBA-2 main board (64K+), 11 A3 sheets, drawing 21-5119670001B |
| `hbf.zip`, `tvcfloppy.zip` | HBF floppy card |
| `*_beult*.tif` | board layouts; HBC, HBE, HBT-01 and HPB cards |

Like the book, these are a secondary source: promote a fact into [info/tvc.md](../../../info/tvc.md)
once it is cross-checked (against the book text, another sheet, the ROM or the emulator).

## Sheets

| File | Sheet | Content | Status |
| --- | --- | --- | --- |
| [netlist/hba-01.md](netlist/hba-01.md) | HBA 1 | CPU, bus buffers, A14/A15 paging latch, DRAM address mux, RAS/CAS | pins read; a few `?` |
| [netlist/hba-03.md](netlist/hba-03.md) | HBA 3 | system ROMs, port `0x02` register, page/ROM/CART/EXP decode, opcode-fetch wait | decode checked against port `0x02`; wait logic partly `?` |
| [netlist/hba-07.md](netlist/hba-07.md) | HBA 7 (+ HBA-2 7) | CRTC, sync and blanking monostables, vertical blanking latch, border and interrupt flip-flops | pins and values read; pulse widths calculated |
| [netlist/hba-11.md](netlist/hba-11.md) | HBA 11 (+ HBA-2 11) | expansion slot and cartridge connector pinouts | slots read; cartridge traced with `trace.py` |

Not yet transcribed: HBA sheets 2, 4-6 and 8-10 (clock, user RAM, I/O decode, video, keyboard,
sound, cassette, interrupts), HBA-2, and the card drawings. Sheet 4 (user RAM) was looked at
for one question: the DRAM data inputs are on the CPU's direct data bus and `/W` comes from the
direct `/WR`, on HBA and HBA-2 alike.

## Format

Each sheet file has net naming rules, a parts table, a netlist and findings.

- Netlist lines in ```` ```text ```` blocks: `REF.PIN NET` pairs, several per line, `#` comments.
- `NET(3,11)`: the drawing says the net continues on sheets 3 and 11.
- `R38 NETA NETB 220`: a passive or jumper (`R`, `C`, `TB`) joining two nets, one per line.
- `?` after a net or in a comment: not verified at full resolution.
- Direct CPU pins are `CA0-CA15`, `CD0-CD7`, `NRD`, `NMREQ`, ...; the buffered bus is
  `A0-A15`, `BD0-BD7`, `NBRD`, `NBMREQ`, ... as on the drawings. A leading `N` is active low.

## Tools

The tools need Python 3 and Pillow (`pip install pillow`).

- [tools/tile.py](tools/tile.py), [tools/crop.py](tools/crop.py): cut a sheet or a region
  into overlapping tiles of at most 1800 px. Tiles of about a sixth of a sheet read reliably.
- [tools/trace.py](tools/trace.py): follows a wire through crossings to where it ends. Use it
  for wire bundles that are hard to follow by eye, such as the cartridge connector.
- [tools/check.py](tools/check.py): checks the netlists. It reports a pin given two nets, a pin
  number beyond the part's pin count, and nets with a single pin and no cross-sheet reference.
  Run `python3 tools/check.py`.
