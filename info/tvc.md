# TVC Technical Reference

Videoton TV Computer hardware information for emulator authors and low-level
software developers.

This is an implementation-neutral description of the TVC machine. It documents
the memory and I/O maps, timing relationships, interrupt wiring, video data
path, keyboard matrix, sound/tape hardware, and expansion devices. It does not
repeat the generic Z80, MC6845, or FD1793 specifications; consult the original
component documentation for behavior not changed by the TVC wiring.

The companion [rtvc Implementation Reference](rtvc.md) describes how this
repository models the machine, including renderer choices, snapshots, debugger
interfaces, UI behavior, and build targets.

[![TVC block diagram](tvc-block-diagram.svg)](https://raw.githubusercontent.com/teki/rtvc/refs/heads/master/info/tvc-block-diagram.svg)

The [block diagram](https://raw.githubusercontent.com/teki/rtvc/refs/heads/master/info/tvc-block-diagram.svg) shows the main units and buses,
drawn from figures 1, 3, 7, 11 and 28 of the TVC hardware book. The CPU drives
a direct data bus (D0-D7) and, through a 74LS245, a buffered data bus
(BD0-BD7). The diagram also shows the cursor interrupt and the MA9 blanking
latch described below.

## Contents

**Overview**

- [Technical data](#technical-data)
- [Machine variants](#machine-variants)
- [Clock and timing](#clock-and-timing)
- [Reset state](#reset-state)

**Hardware programming**

- [CPU and bus conventions](#cpu-and-bus-conventions)
- [Memory map](#memory-map)
- [I/O map](#io-map)
- [Interrupt system](#interrupt-system)
- [Video system](#video-system)
- [Keyboard](#keyboard)
- [Sound and timer](#sound-and-timer)
- [Cassette interface](#cassette-interface)
- [Printer interface](#printer-interface)
- [Expansion system](#expansion-system)
- [HBF floppy interface](#hbf-floppy-interface)
- [Connectors](#connectors)

**Media and firmware**

- [CAS cassette representation](#cas-cassette-representation)
- [Raw DSK images](#raw-dsk-images)
- [System ROM placement](#system-rom-placement)
- [Firmware](#firmware)

**Implementation notes**

- [Minimum emulator model](#minimum-emulator-model)
- [Accuracy-sensitive behavior](#accuracy-sensitive-behavior)
- [External component references](#external-component-references)

---

## Technical Data

| Item | TVC value |
| --- | --- |
| CPU | Zilog Z80-compatible CPU |
| CPU clock | 3,125,000 Hz |
| CPU T-state | 320 ns |
| CPU address space | 64 KiB, divided into four 16 KiB paging windows |
| CPU I/O space | TVC devices use the low 8-bit port address |
| Base RAM | 32 KiB (U0-U1) on the 32K model, 64 KiB (U0-U3) on 64K and 64K+ |
| Video RAM | One 16 KiB bank on standard machines; four banks on TVC 64K+ |
| System ROM | 16 KiB SYS bank plus 8 KiB EXTH; the user manual gives 20 KiB fitted, 24 KiB maximum |
| Cartridge ROM window | 16 KiB CART bank |
| Extension ROM | 8 KiB EXTH bank at the high half of the EXT mapping |
| Video controller | MC6845-compatible CRTC used as a timing/address generator |
| CRTC character clock | 1,562,500 Hz, exactly one clock per two CPU T-states |
| Normal line period | 64 us, 200 CPU T-states (15,625 Hz) |
| Normal frame | 314 lines, 62,800 CPU T-states, 20.096 ms (49.76 Hz) |
| Normal active picture | 512 x 240 source pixels |
| TVC color space | 16 colors encoded as intensity, green, red, blue |
| Sound | One programmable divider/counter channel plus 4-bit amplitude/DAC |
| Keyboard | 10 rows x 8 columns, active-low (rows 8-9 carry joysticks) |
| Cassette | Two connectors; software-decoded input, software-toggled output, two motor outputs |
| Printer | Centronics-type 8-bit parallel output with strobe and acknowledge |
| Expansion | Four I/O slots and one selected 8 KiB memory window |
| Video outputs | UHF RF (PAL), composite video, RGB with composite sync |
| CPU interrupt mode | IM 1 (`RST 38H`), set by firmware |

The Z80 and MC6845 are ordinary components from the CPU's point of view. The
TVC-specific behavior lies in the memory mapper, port decode, CRTC-to-VRAM
address wiring, pixel serializer, palette, and interrupt connections.

## Machine Variants

The TVC was built in three variants, each on its own main board:

| Variant | Board | User RAM | Page 0 selection `11b` | Video RAM |
| --- | --- | --- | --- | --- |
| TVC 32K | HBA | U0-U1 on the board; U2-U3 only on a RAM expansion | U3 (on the expansion) | One 16 KiB bank, VID0 |
| TVC 64K | HBA-1 | U0-U3 | U0 unless the board is modified | One 16 KiB bank, VID0 |
| TVC 64K+ | HBA-2 | U0-U3 | U3 | Four 16 KiB banks, VID0-VID3 |

The 32K and 64K differ only in the amount of user RAM, so a 32K machine with a
RAM expansion behaves as a 64K machine. The paging circuit drives the U2 and U3
selects (`NP2`, `NP3`) onto the expansion connector for that purpose. On a 32K
machine without the expansion, pages that select U2 or U3 address no memory.

Other differences between the boards:

- The paging register has 5 bits on 32K and 64K and 6 bits on 64K+. Bit 2
  (page 1 video) exists only on 64K+; elsewhere page 1 is always U1.
- The 32K and 64K boards have the opcode-fetch `/WAIT` circuit (see
  [Opcode fetch wait state](#opcode-fetch-wait-state-on-32k-and-64k-boards)).
  The 64K+ board has none; a card can still drive `/WAIT` itself.
- On 32K and 64K the cartridge ROM drives the direct data bus. On 64K+ it
  drives the buffered bus.
- The 64K+ puts the bus-acknowledge signal on the expansion connector.

ROM revisions such as BASIC 1.2 and BASIC 2.2 change firmware, not the core bus
architecture described here. VT-DOS systems add an HBF expansion card and DOS
ROM rather than changing the base machine.

## Clock and Timing

The 3.125 MHz CPU clock is the useful master time base for emulation:

```text
CPU T-state          1 / 3,125,000 s = 320 ns
CRTC character clock 1,562,500 Hz    = 2 CPU T-states
normal scanline      64 us            = 200 CPU T-states
normal frame         314 lines        = 62,800 CPU T-states
                     20.096 ms        = 49.76 Hz
```

All three variants derive their clocks from one 25 MHz oscillator, including
the 6.25 MHz `6M25` and the 3.125 MHz `3M125` CPU clock. Both are also on the
expansion connector.

With the normal firmware CRTC programming, a line contains 100 character
clocks. A character clock fetches one byte and serializes it into eight output
pixel periods. The standard active area is 64 characters by 60 character rows,
with four raster lines per row: 512 by 240 source pixels.

The frame length follows from the firmware CRTC values: 78 rows of 4 lines
plus 2 adjust lines give 314 lines, which the user manual confirms as
"15625 Hz, 314 lines/frame, 49.76 Hz". Software can reprogram the CRTC, so
display timing must be derived from CRTC state rather than from these
defaults.

## Reset State

At hardware reset:

- the Z80 begins from its normal reset state: `PC=0`, interrupts disabled,
  interrupt mode 0, `I=R=0`;
- the main paging register is effectively `0x00`;
- the video paging register is cleared to `0x00`;
- the border register is cleared to black;
- the printer data register is cleared to `0x00`, and the printer ready
  latch (status bit 7) is set to 1;
- page 0 contains SYS ROM;
- page 1 contains U1 RAM;
- page 2 contains VID0;
- page 3 contains CART ROM;
- the selected expansion memory slot is slot 0;
- pending interrupt inputs are inactive;
- the hardware book does not give reset values for the sound, tape motor,
  keyboard row, palette, and video mode registers; the MC6845 has no reset
  input that clears its registers.

Firmware programs the CRTC, palette, paging, interrupt mode (IM 1), and
interrupt timing during boot. Power-on RAM contents are not specified and
should not be relied upon by software.

The RESET button only pulls the reset line; RAM is not cleared. The BASIC
firmware treats a single press as a warm start that keeps the program in
memory, and two presses in quick succession as a cold start that clears it
(user manual, section 1.4). At reset the firmware also reads the
colour-killer switch (status bit 6) to choose its default colours.

## CPU and Bus Conventions

### Z80 use

The TVC does not modify the Z80 instruction set. CPU emulators should implement
normal Z80 interrupt, HALT, refresh, and I/O semantics. This reference only
describes the devices visible through memory and I/O.

The base machine raises only the maskable `/INT`; `/NMI` is driven only by
expansion cards. The firmware runs in interrupt mode 1, so every maskable
interrupt calls `0x0038`, and the handler reads the status port `0x59` to find
the source (hardware book, section 2.2.4). Nothing on the main board drives the
data bus during the interrupt acknowledge cycle, so software that switches to
IM 2 cannot rely on a vector byte.

### I/O cycle timing

Devices see a port access during the I/O machine cycle, not at the end of the
instruction. The Z80 I/O cycle starts after the instruction's opcode and
operand cycles (T7 for `OUT (n),A` and `IN A,(n)`, T8 for `IN r,(C)` and
`OUT (C),r`, T9 for `INI`-type and T12 for `OUTI`-type instructions; add four
T-states per index prefix), and the device latches or drives the data bus
about three T-states into that cycle: the I/O cycle is T1, T2, an automatic
wait state TW, and T3. The Zilog manual's cycle list for `INI`/`INIR`
(4, 5, 3, 4) is inconsistent with its own description; the port read comes
first, as (4, 5, 4, 3), which the FUSE vectors confirm. A border, palette, or sound-timer access
therefore takes effect 10-15 T-states into an 11-16 T-state instruction, which
in raster-timed effects is a shift of five to seven character positions.

### Video RAM wait states

Video RAM is time-multiplexed between the CPU and the CRTC. The DEB signal
(CCLK, the character clock) gives the CPU the first 320 ns of every 640 ns
character clock and the CRTC the second; each access cycle latches the
addressed byte into a shared output register at the end of its half. A CPU
cycle that addresses a video bank therefore has to read the register after the
end of a CPU half that it was able to address, and before the following CRTC
half overwrites it.

The TVC does not use the Z80 `/WAIT` input for this: `/WAIT` can only insert
whole T-states. Instead a clock-stretch circuit stops the CPU clock for one to
four 160 ns half T-states:

- in a memory read or write, the high phase of T3 is held until the falling
  edge of T3, where the Z80 samples read data, follows a DEB 1-to-0 edge;
- in an opcode fetch (M1), the low phase of T2 is held until the rising edge
  of T3, where the Z80 samples the opcode, follows a DEB 1-to-0 edge. The M1
  path needs half a clock less setup.

The stretch depends only on where T1 of the cycle falls relative to DEB. With
T1 starting 0, 1, 2, or 3 half T-states after DEB rises:

| T1 offset from DEB rising | 0 | 1 | 2 | 3 |
| --- | --- | --- | --- | --- |
| memory read or write stretch | 2 | 1 | 4 | 3 |
| opcode fetch stretch | 3 | 2 | 1 | 4 |

Counting the CPU clock in half T-states (`h`, taken at T1 of the memory cycle,
with `h mod 4 == 0` where DEB falls, at the character clock boundary), this is:

```text
memory read or write   4 - (h & 3)        half T-states
opcode fetch (M1)      4 - ((h + 3) & 3)  half T-states
```

Every video RAM access costs between half a T-state and two T-states, and code
running from video RAM settles at six T-states per `NOP`. Other memory and I/O
cycles are not stretched. Source: Benedek–Monok, *TV-Computer hardver* (1988; [books/tvchardver](../books/tvchardver/tvchardver.md)),
section 2.2.4 and figures 18–22 (clock-stretch circuit and its timing
diagrams); ep128emu implements the same rule.

### Opcode fetch wait state on 32K and 64K boards

The HBA and HBA-1 main boards (32K and 64K machines) also have a real `/WAIT`
circuit. A flip-flop arms for one CPU clock on every M1, and `/WAIT` is
asserted (one whole wait state) only if a slow source requests it at the same
time: the cartridge (`FAST`), an expansion card (`NSLOWEXP`), or the system ROM
when board jumper TB1 (16 KiB part) or TB9 (8 KiB extension) is fitted. The
HBA-2 (64K+) board has no such circuit. The jumper fitting of shipped machines
is not documented here, so the effect on normal ROM execution is unknown.

### Port decode

TVC peripheral descriptions use an 8-bit port number. For a Z80 implementation
that exposes the full 16-bit I/O address, route devices from the low byte unless
a particular expansion card documents additional decoding.

The main-board I/O decoder uses A4-A7 for its primary decode and is enabled
only when A7 is 0, `/IORQ` is low, and `/M1` is high. The interrupt acknowledge
cycle (`/IORQ` and `/M1` both low) therefore selects no device. Ports
`0x80-0xFF` select nothing on the main board; the hardware book reserves
`0x80-0x9F` for the video game module and leaves `0xA0-0xFF` unused. Within a
16-port group, only groups 0 and 5 are decoded further by A0-A3, read, and
write. Other devices see the whole group and use only the address lines they
need, which produces the mirrors listed in the [I/O map](#io-map).

The hardware book does not say what a read of a write-only or unused port
returns.

### Byte order

The Z80 is little-endian. A 16-bit word at address `A` stores the low byte at
`A` and the high byte at `A+1`.

## Memory Map

### CPU paging windows

The 64 KiB CPU address space is divided into four fixed 16 KiB windows:

| Page | CPU range | Main paging controls |
| --- | --- | --- |
| 0 | `0x0000-0x3FFF` | bits 3-4 |
| 1 | `0x4000-0x7FFF` | bit 2, plus video-map bits 0-1 |
| 2 | `0x8000-0xBFFF` | bit 5, plus video-map bits 2-3 |
| 3 | `0xC000-0xFFFF` | bits 6-7 |

Port `0x02` is the main paging register. Let its value be `M`.

### Main paging register, port `0x02`

| CPU window | Selection | Mapping |
| --- | --- | --- |
| Page 0 | `M & 0x18 == 0x00` | SYS ROM |
| Page 0 | `M & 0x18 == 0x08` | CART ROM |
| Page 0 | `M & 0x18 == 0x10` | U0 RAM |
| Page 0 | `M & 0x18 == 0x18` | U3 on 64K+, U0 on standard TVC |
| Page 1 | `M & 0x04 == 0x00` | U1 RAM |
| Page 1 | `M & 0x04 == 0x04` | selected video RAM on 64K+; U1 otherwise |
| Page 2 | `M & 0x20 == 0x00` | selected video RAM; VID0 on standard TVC |
| Page 2 | `M & 0x20 == 0x20` | U2 RAM |
| Page 3 | `M & 0xC0 == 0x00` | CART ROM |
| Page 3 | `M & 0xC0 == 0x40` | SYS ROM |
| Page 3 | `M & 0xC0 == 0x80` | U3 RAM |
| Page 3 | `M & 0xC0 == 0xC0` | EXT/EXTH split mapping |

ROM writes have no effect. RAM and video RAM are read/write.

### EXT/EXTH split mapping

When page 3 selects EXT:

```text
0xC000-0xDFFF  selected expansion card memory window, 8 KiB
0xE000-0xFFFF  EXTH ROM, 8 KiB
```

The active card for the low 8 KiB window is selected by port `0x03` bits 6-7.
An absent card normally reads as `0xFF`; writes are ignored.

### Video paging register, ports `0x0C-0x0F`

The four ports are mirrors. Let the written value be `V`. The register affects
TVC 64K+ machines only.

| Use | Bits | Selection |
| --- | --- | --- |
| Video RAM mapped into page 1 | `V & 0x03` | `0`: VID0, `1`: VID1, `2`: VID2, `3`: VID3 |
| Video RAM mapped into page 2 | `(V >> 2) & 0x03` | `0`: VID0, `1`: VID1, `2`: VID2, `3`: VID3 |
| Video RAM displayed by the video circuit | `(V >> 4) & 0x03` | `0`: VID0, `1`: VID1, `2`: VID2, `3`: VID3 |

CPU-visible video memory and displayed video memory are selected independently.
This allows drawing into one bank while another bank is being scanned out.

## I/O Map

### Summary

| Port | Read | Write |
| --- | --- | --- |
| `0x00` | unspecified | border color |
| `0x01` | unspecified | printer data |
| `0x02` | unspecified | main memory paging |
| `0x03` | unspecified | keyboard row and expansion memory slot |
| `0x04` | unspecified | sound divisor bits 0-7 |
| `0x05` | unspecified | sound divisor bits 8-11, sound controls, cassette motors |
| `0x06` | unspecified | video mode, sound amplitude, printer strobe |
| `0x07` | unspecified | clear shared cursor/sound interrupt |
| `0x08-0x0B` | unused | unused |
| `0x0C-0x0F` | unspecified | 64K+ video paging |
| `0x10-0x1F` | slot 0 registers | slot 0 registers |
| `0x20-0x2F` | slot 1 registers | slot 1 registers |
| `0x30-0x3F` | slot 2 registers | slot 2 registers |
| `0x40-0x4F` | slot 3 registers | slot 3 registers |
| `0x50-0x57` | toggle cassette output, return bus value | toggle cassette output |
| `0x58`, `0x5C` | selected keyboard row | slot 0 interrupt enable/clear (bit 7) |
| `0x59`, `0x5D` | interrupt and system status | slot 1 interrupt enable/clear (bit 7) |
| `0x5A`, `0x5E` | expansion type identifiers | slot 2 interrupt enable/clear (bit 7) |
| `0x5B`, `0x5F` | restart sound divider/counter | slot 3 interrupt enable/clear (bit 7) |
| `0x60-0x6F` | unspecified | palette registers 0-3, mirrored every four ports |
| `0x70-0x7F` | mirrored CRTC access | mirrored CRTC access |
| `0x80-0x9F` | reserved for the video game module | reserved for the video game module |
| `0xA0-0xFF` | unused | unused |

The slot interrupt controls are described under
[Interrupts and identification](#interrupts-and-identification). Other bits of
those writes are not characterized here; preserve them as unknown.

### Port `0x03`

```text
bits 0-3  keyboard matrix row, 0-9
bits 4-5  unused
bits 6-7  expansion card selected for the EXT memory window
```

The expansion I/O ranges are fixed per slot and are not affected by bits 6-7.

### Port `0x06`

Port `0x06` is shared by three functions. Software must keep the bits of the
other functions when it writes one of them.

```text
bit 7     printer strobe: 0 drives NDSTRB low (see Printer interface)
bit 6     unused
bits 2-5  sound amplitude
bits 0-1  video mode
```

Port `0x05` is shared in the same way: divisor bits 8-11, sound and timer
enables, and the two cassette motors (see [Sound and timer](#sound-and-timer)
and [Cassette interface](#cassette-interface)).

### Status ports `0x59` and `0x5D`

```text
bit 7  printer ready (SB7): 1 when the printer can take a byte
bit 6  colour-killer switch
bit 5  cassette input level (ECIN)
bit 4  shared cursor/sound interrupt, active low
bits 0-3 expansion slot interrupt inputs, active low
```

The two addresses are mirrors.

Bit 6 reports the colour-killer push switch on the case. Pressed, it removes
the PAL colour subcarrier for black-and-white sets, and the firmware picks
grey-distinguishable default colours at reset; BASIC `GRAPHICS` also honours
it. The hardware book does not state which level means pressed.

### Expansion identification, `0x5A` and `0x5E`

The status byte contains a two-bit card type for each slot:

```text
bits 1-0  slot 0
bits 3-2  slot 1
bits 5-4  slot 2
bits 7-6  slot 3
```

The identifier lines are wired on each card:

| Bits | Card class | OS name |
| --- | --- | --- |
| `00` | serial (RS232) | `RS232` |
| `01` | video game module | `VGB` |
| `10` | floppy interface | `DISK` |
| `11` | empty slot, or a card that identifies itself through a `MOPS` ROM header | from the header |

An unoccupied slot reports type `3` (`11b`). The HBF card reports type `2`
(`10b`). See [Operating system card discovery](#operating-system-card-discovery).

## Interrupt System

The status bits in port `0x59`/`0x5D` are active low:

| Bit | Source |
| --- | --- |
| 0 | expansion slot 0 |
| 1 | expansion slot 1 |
| 2 | expansion slot 2 |
| 3 | expansion slot 3 |
| 4 | shared CRTC cursor or sound timer |

The CRTC cursor output and sound timer share bit 4 and the CPU interrupt input.
Software must use its own device state and timing expectations to determine the
source. The request is latched on the falling edge of the cursor pulse or of
the enabled sound counter's bit 3: a one-character cursor raises it one
character clock after the cursor character, not when the cursor starts.
CURSOR is high for the cursor character on every raster from R10 to R11, so
a cursor more than one raster high requests the interrupt once per raster.
Dust Off relies on this: with R10=2 and R11=3 its raster-interrupt table
expects two interrupts on consecutive lines.

The usual frame interrupt is not generated by the CRTC VSYNC output. Firmware
programs the CRTC cursor address and cursor raster line so that CURSOR becomes
active at the final byte of the visible picture. That pulse requests the shared
interrupt at approximately 50 Hz.

Writing any value to port `0x07` acknowledges and clears the shared bit-4
request. Expansion cards have card-specific acknowledgement rules.

The CPU sees all these sources through one `/INT` line and runs in IM 1, so
the handler at `0x0038` reads `0x59` to tell them apart. Software enables or
disables the cursor interrupt by writing the cursor mode bits of CRTC R10
(bits 5-6; `01` turns the cursor and thus the interrupt off), and the sound
interrupt with port `0x05` bit 5. The hardware book lists the R10 write as
part of interrupt handling for this reason.

The request stays latched until it is acknowledged, so it is not lost while
the CPU has interrupts disabled. The CPU takes it according to the normal Z80
interrupt-enable rules.

## Video System

### TVC use of the MC6845

The MC6845 supplies character/raster counters, memory addresses, display enable,
sync, and cursor timing. It does not define TVC pixel formats or colors. TVC
logic:

1. transforms the CRTC memory and raster address into a 14-bit VRAM address;
2. reads one byte from the selected display VRAM bank;
3. serializes that byte according to the TVC video mode;
4. maps pixel values through four palette registers or direct 16-color bits;
5. uses the CRTC CURSOR output as an interrupt source.

Generic MC6845 counter and register behavior should come from a component
reference. The details below are the TVC-specific connection.

### CRTC ports

Only address line A0 reaches the CRTC, so the pair is mirrored:

```text
0x70, 0x72, ... 0x7E  CRTC address register
0x71, 0x73, ... 0x7F  selected CRTC data register
```

The TVC hardware documentation permits CPU reads of the start-address pair
R12-R13. R14-R15 are readable/writable cursor address registers; R16-R17 are
read-only light-pen latches. Reads of write-only registers should return an
open-bus value such as `0xFF`. High address-register values are not valid CRTC
register selections. A genuine MC6845 differs from this description. It
cannot read R12-R13, it returns `0x00` for non-readable registers, and it
aliases selections 32-255 onto 0-31. See
[MC6845 variant behavior relevant to TVC](#mc6845-variant-behavior-relevant-to-tvc).

### Normal firmware CRTC programming

The operating system initializes the MC6845 through ports `0x70` and `0x71`.
The following values explain the normal TVC display geometry and cursor
interrupt setup. They are useful as a reference trace, not immutable hardware
constants.

| Register | TVC value | MC6845 meaning | TVC use/comment |
| --- | ---: | --- | --- |
| R0 | 99 | Horizontal total, in character clocks, minus one | 100 character clocks per line |
| R1 | 64 | Horizontal displayed character count | 64 displayed bytes, 512 source pixels |
| R2 | 75 | Horizontal sync position | Places TVC horizontal timing relative to the displayed area |
| R3 | `0x32` | Sync width register | Horizontal sync width 2 character clocks; on an MC6845 the high nibble is ignored and VS is always 16 lines, and TVC reshapes both pulses externally |
| R4 | 77 | Vertical total, in character rows, minus one | 78 character rows per generated frame before vertical adjust |
| R5 | 2 | Vertical total adjust, in scanlines | Adds 2 scanlines to the frame |
| R6 | 60 | Vertical displayed character-row count | 60 displayed character rows, 240 active scanlines |
| R7 | 66 | Vertical sync position | Places vertical sync after the active display |
| R8 | 0 | Interlace mode and display/cursor skew | Non-interlaced operation; skew features are not used |
| R9 | 3 | Maximum raster address within a character row | Four scanlines per displayed character row |
| R10 | 3 | Cursor start raster address plus cursor mode bits | Cursor starts on raster line 3; cursor output is used as a timing interrupt source |
| R11 | 3 | Cursor end raster address | Same as R10 so the cursor pulse is one scanline high |
| R12-R13 | 0 | Start address: first CRTC refresh-memory address after vertical blanking | Display begins at TVC video memory address 0 |
| R14-R15 | `0x0EFF` | Cursor address: CRTC refresh-memory address compared against MA | Startup firmware uses this address with R10/R11 to request the normal frame interrupt |
| R16-R17 | read-only | Light pen address latch | Routed to the expansion connector; not used by normal TVC firmware |

These values yield `(77 + 1) * (3 + 1) + 2 = 314` generated scanlines.

With the normal 64-byte line width, the final displayed character address is:

```text
(60 displayed character rows * 64 characters per row) - 1 = 3839 = 0x0EFF
```

Splitting this CRTC memory address into cursor registers gives `R14=0x0E` and
`R15=0xFF`. Since `R9=3` and `R10=3`, this cursor position requests the normal
shared interrupt on raster line 3 of the last displayed character row: the last
active scanline.

Not all software keeps this cursor address. After a VT-DOS 1.2 boot, for
example, `R14-R15 = 0x0AFF` with the same `R10=3`, which places the cursor
interrupt at character row 43, column 63, raster line 3. The VT-DOS disk ROM
writes this value from a DOS table while it is temporarily mapped at `0xC000`,
replacing the startup firmware's `0x0EFF`.

The difference is visible to raster-timed code. A program that changes the
border or palette from the cursor interrupt and expects the interrupt on the
last active paper line behaves correctly after the plain firmware setup, but
will trigger much earlier after VT-DOS has changed R14-R15 unless the program
reprograms the CRTC itself. Games and ports that inherit the current CRTC state
must either tolerate the live cursor position or explicitly restore the
expected CRTC cursor registers.

### VRAM address wiring

Let:

- `MA` be the low 12 bits of the CRTC memory address;
- `RA` be the raster address within the character row.

The physical offset in a 16 KiB video bank is:

```text
vram = ((RA & 0x03) << 6)
     |  (MA & 0x003F)
     | ((MA & 0x0FC0) << 2)
```

Equivalently, VRAM bits 0-5 receive MA0-MA5, bits 6-7 receive RA0-RA1,
and bits 8-13 receive MA6-MA11.

With the normal 64-byte line width, each group of four adjacent raster lines is
stored in one contiguous 256-byte block:

```text
row 0 raster 0: offsets 0x0000-0x003F
row 0 raster 1: offsets 0x0040-0x007F
row 0 raster 2: offsets 0x0080-0x00BF
row 0 raster 3: offsets 0x00C0-0x00FF
row 1 raster 0: offsets 0x0100-0x013F
...
```

At the published normal cursor position, `MA=0x0EFF` and `RA=3` produce VRAM
offset `0x3BFF`, the final byte of the 512 x 240 picture.

### Video mode, port `0x06` bits 0-1

| Bits | Mode | Pixels per byte | Color source |
| --- | --- | ---: | --- |
| `00` | 2-color | 8 | palette entries 0-1 |
| `01` | 4-color | 4 | palette entries 0-3 |
| `10` | 16-color | 2 | pixel contains direct IGRB color |
| `11` | 16-color | 2 | same serializer class as mode 2 |

#### Two-color byte

Bits are emitted from bit 7 to bit 0. A zero selects palette 0 and a one
selects palette 1.

#### Four-color byte

The two bits of each pixel are split between nibbles:

```text
pixel 0 = (bit3 << 1) | bit7
pixel 1 = (bit2 << 1) | bit6
pixel 2 = (bit1 << 1) | bit5
pixel 3 = (bit0 << 1) | bit4
```

#### Sixteen-color byte

The left pixel uses odd-numbered bits and the right pixel uses even-numbered
bits:

```text
left  = [bit7 intensity, bit5 green, bit3 red, bit1 blue]
right = [bit6 intensity, bit4 green, bit2 red, bit0 blue]
```

Each source pixel is normally repeated horizontally so every fetched byte
occupies eight output pixel periods in all three modes.

### Palette and color encoding

Ports `0x60-0x63` hold palette entries 0-3. TVC color values use:

```text
bit 6  intensity
bit 4  green
bit 2  red
bit 0  blue
```

The unused alternating bits are ignored for palette colors. Only data lines
BD0, BD2, BD4, and BD6 reach the 4-bit palette registers, and A0-A1 select the
register, so each register repeats every four ports through `0x60-0x6F`.

Intensity scales every lit channel: on the RGB output, into 75 ohms, a lit
channel is 1 V with intensity set and 0.6 V with it clear; black is 0 V. The
user manual's colour table gives the relative levels as 1 and 0.57, and the
luminance a monochrome set shows:

| Colour | Palette byte | G | R | B | Y |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 0 black | `0x00` | 0 | 0 | 0 | 0 |
| 1 dark blue | `0x01` | 0 | 0 | 0.57 | 0.06 |
| 2 dark red | `0x04` | 0 | 0.57 | 0 | 0.17 |
| 3 dark magenta | `0x05` | 0 | 0.57 | 0.57 | 0.23 |
| 4 dark green | `0x10` | 0.57 | 0 | 0 | 0.34 |
| 5 dark cyan | `0x11` | 0.57 | 0 | 0.57 | 0.40 |
| 6 dark yellow | `0x14` | 0.57 | 0.57 | 0 | 0.51 |
| 7 grey | `0x15` | 0.57 | 0.57 | 0.57 | 0.57 |
| 8 black | `0x40` | 0 | 0 | 0 | 0 |
| 9 blue | `0x41` | 0 | 0 | 1 | 0.11 |
| 10 red | `0x44` | 0 | 1 | 0 | 0.30 |
| 11 magenta | `0x45` | 0 | 1 | 1 | 0.41 |
| 12 green | `0x50` | 1 | 0 | 0 | 0.59 |
| 13 cyan | `0x51` | 1 | 0 | 1 | 0.70 |
| 14 yellow | `0x54` | 1 | 1 | 0 | 0.89 |
| 15 white | `0x55` | 1 | 1 | 1 | 1 |

Intensity with no colour bit set is still black.

Port `0x00` sets the border color. Bits 7, 5, 3, and 1 of the written value are
the significant intensity, green, red, and blue bits; each is duplicated into
the adjacent low bit in the internal border register:

```text
value written         = IxGxRxB
border register value = IIGGRRBB
```

### Output pipeline, blanking, and sync

The CRTC does not drive a television directly. Its MA/RA, display-enable,
horizontal-sync, and vertical-sync outputs feed the TVC display circuitry:

1. MA/RA select a video-memory byte and the color shifter serializes it;
2. the palette or direct-color path resolves that byte to final IGRB levels;
3. display enable controls the WSE border flip-flop, selecting paper while DE
   is active and the border latch otherwise;
4. NVRCL clears the final video register during horizontal or vertical
   retrace;
5. the raw CRTC HS and VS outputs trigger separate SN74LS123 monostables for
   horizontal blanking, horizontal sync and vertical sync;
6. the shaped sync signals are combined by a NOR gate to form active-low
   composite sync (NCSYNC) for the PAL/RGB output circuitry.

The main board schematic (sheet 7, the same circuit on HBA and HBA-2; see the
[netlist](../books/tvchardver/schematics/netlist/hba-07.md)) gives the triggers
and timing parts:

| Pulse | Trigger | R x C | Calculated width | Firmware position |
| --- | --- | --- | --- | --- |
| Horizontal blanking | HS rising | 6.8 kOhm x 4.7 nF | 11.8-14.4 µs (18.5-22.5 characters) | C0=75 to about 93-97 |
| HSYNC | HS falling | 10 kOhm x 1 nF | 3.7-4.5 µs (6-7 characters) | C0=77 to about 83-84 |
| VSYNC | VS rising | 30 kOhm x 10 nF | 111-135 µs (1.7-2.1 lines) | from scanline 264, C0=0 |

The widths are calculated as `K * R * C`, with K from 0.37 to 0.45 depending on
the SN74LS123 datasheet; they have not been measured on a TVC. The hardware book
quotes 25.26 µs for horizontal blanking, but that cannot be the width: only
23.04 µs of a firmware line lies outside paper.

HSYNC starts when raw HS ends. The raw width in R3 therefore moves HSYNC and
the picture. With the firmware's width of 2, blanking leads HSYNC by 1.28 µs,
which serves as the front porch.

NCSYNC is NOR(HSYNC, VSYNC), without serrations. VSYNC hides the one or two
HSYNC pulses that fall inside it, and its own leading edge comes at C0=0
rather than at the usual HSYNC position. A television has to hold horizontal
lock through this.

Vertical blanking is latched when VS starts. CRTC address output MA9 resets the
blanking latch and permits video again. This makes blanking a property of the
TVC circuitry driven by CRTC signals, rather than a palette color or an
implicit range of normal firmware register values.

The hardware book (page 73) describes the latch as the R-S
flip-flop in unit 8 of figure 28. VS sets it, which drives NVRCL low and clears
the final video register. "A suitably chosen CRTC address line (MA9)" resets
it. MA9 is therefore a timer that happens to fit the firmware geometry, not a
frame-structure signal.

MA counts through the whole line, border and retrace included, so MA9 is low
for 512 addresses (8 rows of 64) and then high for 512. Where the release
falls therefore depends on the start address S in R12-R13. With normal
firmware timing, VS starts at row 66 (scanline 264):

| S | MA9 when VS starts | Blanking after VS start |
| --- | --- | ---: |
| `0x0000` (firmware) | low; rises at row 71, C0=64 | about 21 scanlines |
| `0x0200` | already high | none |
| `0x0380` | just went low | about 29 scanlines (maximum) |

In general, vertical blanking lasts from 0 to about 29 scanlines and changes
when software scrolls with R12-R13. The 16-scanline VS pulse and the paper area
are not affected: the next paper area still starts 50 scanlines after VS
begins. The extra blanking falls in the television's vertical retrace and top
overscan, so it is probably not visible on a real set. An emulator that shows
a larger top border can show it, as up to about 7 black lines or as border
color where blanking is normally expected.

The schematic shows that the latch is two cross-coupled NOR gates, set by the
shaped VSYNC level, not by raw VS:

- While MA9 is high, vertical blanking is off, even during VSYNC.
- While VSYNC is high and MA9 is low, vertical blanking is on. If MA9 falls
  during the pulse, blanking starts at that point.
- With both low, the latch keeps its state. MA9 is the only release.

If MA9 never rises, for example with R1 at 0 or 1 and a zero start address, the
circuit keeps the output black after the first VSYNC. This follows from the
drawing and has not been checked on hardware. The book also gives VS as
starting on TV line 268, and how that number counts lines is not stated.

Display enable reaches the border/paper selector through a flip-flop clocked
once per character, at the rising edge of DEB. That is also the falling edge
of the CRTC clock, where the CRTC moves to the next character, so the
flip-flop takes the level DE had at the end of the character. A DE change in
mid-character therefore shows as a whole character of border or paper, not
half of one. This is derived from the drawing, not measured.

Software may reprogram the CRTC. The counters and address generator continue
to run even when a programmed sync-position comparison is unreachable; that
output simply produces no pulse. A television-facing emulator must therefore
derive picture lock from the shaped output sync signals, not from R0/R2 or
R4/R7 values and not from the normal 100-by-314 firmware geometry.

### Cursor interrupt

The hardware cursor is primarily used as a timing signal. Normal software
draws its text and visible cursor into bitmap memory itself. R14-R15 and the
cursor raster setting define where CURSOR requests the shared interrupt.
Startup firmware places the cursor at the final byte of the active display,
but software may move it, and the interrupt moves with it.

VT-DOS is a normal example of such software-visible state: it may leave
R14-R15 at `0x0AFF`, moving the shared cursor/sound interrupt from the last
active paper line to row 43. Programs that do not reprogram the CRTC inherit
that timing.

### MC6845 variant behavior relevant to TVC

The 6845 family is not uniform, and raster-timed or register-rewriting
software can see the differences. The points below describe component behavior
of the Motorola MC6845 and close relatives. People measured it on real IBM
CGA, BBC Micro, and Amstrad CPC hardware. The most detailed source is the
Amstrad CPC CRTC Compendium (checked against v1.8), which treats the MC6845 as CPC "CRTC type 2".
None of this has been confirmed on a TVC yet, so treat it as the expected
model, not verified TVC fact. Sources are listed under
[External Component References](#external-component-references).

The text uses the compendium's counter names:

- C0: horizontal character counter, 0 to R0;
- C9: raster counter within a row, 5 bits;
- C4: row counter, 7 bits;
- C5: vertical-adjust line counter.

Which part is fitted matters:

| Part | CPC type | Differences that matter to TVC software |
| --- | ---: | --- |
| Motorola MC6845; Hitachi HD6845R (HD46505R) | 2 | Fixed 16-line VSYNC; R3=0 gives a 16-character HSYNC; no skew bits in R8; R12-R13 write-only; ghost VSYNC during HSYNC; R7 rewrite glitch |
| Hitachi HD6845S, UMC UM6845 | 0 | Programmable VSYNC width (R3 bits 4-7, 0 means 16); R3=0 gives no HSYNC; R8 skew bits; readable R12-R13 |
| UMC UM6845R | 1 | Fixed 16-line VSYNC; R3=0 gives no HSYNC; status register; reloads the start address throughout row 0 |
| MC6845-1 | — | Programmable VSYNC width and R8 skew bits, per the compendium's comparison tables |

The HD6845R appears in this row because the CGA research found it matches the
MC6845's R7 behavior. The compendium did not test it. The CGA research also
says the HD6845S has a programmable VSYNC width, and the compendium agrees,
but another CPC reference (Grim) says only the ASIC-based types 3 and 4 do.

**Register access.** The compendium measured these on a CPC with an MC6845:

- The address register uses only its low 5 bits, so selections 32-255 alias
  registers 0-31.
- Only the cursor registers R14-R15 and the light-pen registers R16-R17 read
  back. Its identification chapter lists only R16-R17.
- Reads of any other register, R12-R13 included, return `0x00`.
- The MC6845 has no status register.

Two points in [CRTC ports](#crtc-ports) differ from this: TVC documentation
permits R12-R13 reads, and `0xFF` is suggested for write-only registers.
Either TVC used a different part, or the TVC bus reads differently from the
CPC. Which CRTC part each TVC board revision carries is still open, so
software should not rely on reading R12-R13.

The TVC hardware book points both ways. Its circuit chapters call the part
"M 6845", but its CRTC chapter (6.2.2) uses Hitachi pin names (DISPTMG,
CUDISP) and says R3 bits 4-7 set the VSYNC width in scanlines, 0 meaning 16.
That is HD6845S behavior. With the firmware's R3=`0x32` such a part would give
a 3-line VS instead of 16. The width reaches the television only through the
VS monostable, but it limits how long further R7 matches are ignored.

**Sync widths.** On the MC6845, VS always lasts 16 scanlines, whatever R3 bits
4-7 hold. So the TVC's R3 value of `0x32` sets only the 2-character horizontal
sync. An R3 low nibble of 0 gives a 16-character HSYNC; the MC6845 cannot
suppress HSYNC. While VS is active, further R7 matches are ignored, and
moving R7 does not cut the pulse short. On TVC the raw HS and VS pulses are
reshaped by external monostables. The VS width does not reach the television,
but the HS width does matter: HSYNC starts when raw HS ends (see [Output pipeline, blanking, and sync](#output-pipeline-blanking-and-sync)).

**When VSYNC starts.** The MC6845 checks C4 against R7 on every character
clock, not only at the start of a row:

- VS starts as soon as C4 reaches R7.
- VS also starts if R7 is rewritten to the current C4. It then counts as if it
  had begun at the start of that scanline, so the pulse ends early by the
  part of the line already gone.
- A row reached during vertical adjust can also match R7.
- C4=R7 gives one pulse. It can give another only after the two have differed,
  so a frame that stays on row R7 has no second VSYNC.

**Ghost VSYNC during HSYNC.** If the R7 match happens while HSYNC is active
(from C0=R2 through C0=R2+R3), the MC6845 makes a "ghost" VSYNC. It runs the
16-line VSYNC timer, so a real VSYNC cannot start, but it never drives the VS
pin. So with `R2 + R3 > R0` (HSYNC still active at the end of the line),
there is no VSYNC at all. Normal TVC values (R2=75, R3=2, R0=99) are far from
this. Raster code that moves R2 or R3 toward the end of the line can lose
the TVC's vertical sync and the VS-triggered blanking latch. R2=0 is a
documented exception: VSYNC still happens there.

**Other effects of HSYNC on the MC6845:**

- If HSYNC is active at C0=0, display enable is not turned back on at the line
  start.
- If HSYNC is active at C0=0, the end-of-frame check is skipped, so C4 runs
  past R4 instead of returning to 0.
- An R4 or R9 write during HSYNC cannot arm the end-of-frame state.

These need `R2 + R3 > R0 + 1`, or R2=0. VSYNC is lost one character earlier,
from `R2 + R3 = R0 + 1`.

**End-of-frame decision.** At C0=0 the MC6845 sets a "last line" state when
C4=R4 and C9=R9. Once set, it cannot be undone: the next line restarts at
C4=C9=0, even if R4 or R9 is rewritten during the rest of that line. Outside
HSYNC, a write to R4 or R9 during a line can also set the state, except on
the frame's first line. A line cannot end the frame if C4=R4 and C9=R9 still
held at the last HSYNC character of the line before. Frames of one line
(R4=R9=0) therefore fail and C4 runs on, unless R9 or R4 differs at that
character and is restored after it. BBC Micro research on Hitachi parts found a similar
window: the decision is latched about two character clocks into the last
scanline.

**Counter wraparound.** The compendium documents C9 wrapping. If R9 is
lowered below the current C9, C9 does not stop. It keeps counting to 31,
wraps to 0, and then counts up to the new R9. C4 behaves the same way as a
7-bit counter. So lowering R4 below the current row makes the frame run past
row 127 before it wraps. VSYNC still starts on any reached row that matches
R7. These are run-on frames, not short ones. A
television-facing model must let them break vertical lock, not clamp them.

**Vertical adjust.** The MC6845 counts adjust lines with a separate C5
counter, and C4 keeps advancing. With the TVC values (R4=77, R9=3, R5=2), the
two adjust lines have C4=78 and C9=0-1. A row that matches R7 or R6 during
adjust works like any other row. If R4 or R9 is rewritten on the last line
before adjust, C9 follows the new R9. Rewriting R5 during adjust to C5+1 ends the
adjust at once. A smaller value makes C5 wrap.

**Start address and row addresses.** On TVC, a new start address takes effect
only at the start of the next video frame. The TVC hardware book says so, and
it matches TVC behavior. A write to R12-R13 never changes the frame being
displayed. TVC software can therefore write the start address at any time
during the frame and expect it to apply from the next frame's first row.

The compendium shows how this happens inside the MC6845. The chip keeps a
row-start pointer (VMA') separate from the running address (MA):

- On the last raster of each row, the pointer takes the current MA when C0
  reaches R1. Every raster line of the next row starts from it.
- On the frame's last line, the pointer is loaded from R12-R13 at C0=R1
  instead. The next frame starts from it.
- With normal TVC values, that last line is the second vertical-adjust line,
  which is not displayed. A write after its C0=R1 point (the last 36
  character clocks of the frame) is too late, so the new address appears one
  frame later.
- If R1 > R0, C0 never meets R1. The pointer never advances and R12-R13 are
  never loaded, so every row repeats the same address.
- With R1=0, C0 meets R1 before the last-line state is known. The pointer then
  takes R12-R13 at the first line of the next frame instead, and by a bug it
  only ANDs them into the old address: bits can be cleared but not set. With
  R1=0, a zero address stays zero whatever R12-R13 hold.
- Other parts reload directly from R12-R13 at C4=C9=C0=0. The UM6845R does
  this throughout row 0, which TVC hardware does not do.

**Display enable (R1, R6, R8).**

- R1=0 blanks the whole line.
- The R1 and R6 matches are checked on every character clock, so rewriting
  them takes effect within the current line.
- C4=R6 turns paper off until the next frame and overrides R1. Exception: the
  frame's first line, where R6=0 makes display enable high in the first half
  of each character and low in the second. The TVC samples the second half, so
  this line should be border. Raising R6 on that line restores the paper, but
  once C0 meets R1 the display is off for the frame.
- With R1 > R0, the MC6845 still drops display enable for half a character
  before C0 returns to 0. On CPC that is one border byte.
- R8 has only the interlace bits on the MC6845. Display and cursor skew do
  not exist, so this border fragment cannot be avoided.

**R0 values.** The compendium says the MC6845 accepts any R0 value, down to
0, without upsetting its other counters. A new R0 value is used at once, and
C0 never runs past it. This differs from Hitachi parts. BBC and CPC research
found their counter handling fragile below R0=2-3: R0=1 tricks need writes
inside a two-character-clock window.

**Phantom VSYNC when writing R7.** Writing R7 on an MC6845 or HD6845R can
produce a spurious vertical sync for one frame, even when the current row
matches neither the old nor the new R7 value. Measured on IBM CGA cards, the
glitch produced a 16-scanline black bar that started mid-scanline. The new
R7 value still applies, and the next real VSYNC falls on the programmed row.
The glitch depends on when the CPU write lands relative to the character
clock, so it is intermittent and sensitive to temperature. The suspected
cause is that the comparator sees a partly updated R7. For the MC6845, all
glitching cases fitted these conditions, with `r` = current row counter,
`f` = old R7, `t` = new R7 (all 7-bit):

```text
(r & 7) == (f & 7)
(r & ~f & 0x78) == 0
(f & (t ^ r) & 0x78) == 0
(r & ~t & 0x0F) == 0
```

For a given `(f, t)` pair, only one row can glitch:

```text
r_glitch = (f & t & 0x78) | (f & 7)
```

Rows above R4 are never reached in a normal frame, so a pair whose `r_glitch`
is greater than R4 (77 with normal firmware values) is safe. Row 0 is the
worst case. The HD6845R glitches on a strict superset of the MC6845's cases.
Other clones vary, and at least one does not glitch at all. Hitachi's later
datasheets describe register rewrites during operation as outside their
guarantee.

On TVC, a phantom VS would set the vertical blanking latch until MA9 resets
it, and it would trigger the vertical sync monostable. The likely effect is a
blanked band and a disturbed vertical lock for one frame. This consequence is
an inference from the TVC circuitry, not an observation. Software that changes
R7 should write it while the current row cannot be `r_glitch`, or should accept
a one-frame disturbance.

**Unresolved variant cases.** The same CGA research saw oddities when
rewriting R6 and suspects the same cause. BBC tests show that R6=0, R1=0, and
R1=255 behave differently between Hitachi and VLSI parts. Some Hitachi parts
never display the last character of a row; a VL68C45 does. These cases are
not characterized for the MC6845 beyond what is written above.

**What the datasheet itself says.** Two editions of Motorola's MC6845
datasheet were read, one from 1977 (Advance Information) and a later one. They
define the register meanings and widths, a VSYNC fixed at 16 scanlines, and
R12-R13 as the first address after vertical blanking. They require
R1 < R0, R2 > R1, R2+R3 < R0, R6 < R4 and R6 <= R7 <= R4, and do not say what
happens outside those limits or when registers are rewritten in a running
frame. Those answers above come from the compendium and the other research.

The editions disagree with each other or with the research in two places:

- The 1977 edition says the chip freezes MA at R1 x R6 during vertical
  retrace, with a design change pending. The later one says MA and RA keep
  running.
- The later edition says an R3 width of 0 gives no HSYNC. The compendium
  measured 16 characters.

**Questions for a test on a real TVC.** None of these affects the firmware
picture on a chip that runs MA through retrace.

1. Does MA run during vertical retrace? On a chip that freezes it, the
   firmware setup holds MA at `0x0F00`, so MA9 stays high and there is no
   vertical blanking at all.
2. Does R3=0 give no HSYNC or a 16-character one?
3. On which line are R12-R13 taken when R5 is not 0: the last adjust line, or
   the last line of row R4? The compendium says "the last line of the frame"
   and defines it by C4=R4 and C9=R9, but does not show the adjust case. A
   write between the two lines tells them apart. On either line, a write after
   C0=R1 is too late.
4. Is CURSOR held low outside the displayed area? This decides whether a
   cursor address in the border still gives an interrupt.

### Interlace, skew, and light pen

Normal TVC output is non-interlaced. A genuine MC6845 has no display or cursor
skew bits in R8; only the interlace bits exist. Interlace behavior differs by
CRTC type and is uncommon in TVC software. The light-pen strobe is routed to
the expansion connector and should latch the current refresh address into
R16-R17 when implemented.

## Keyboard

The keyboard is a 10 x 8 active-low matrix (hardware book §3.3.2, Figure 10):

- write the row number to port `0x03` bits 0-3;
- read the eight column bits from port `0x58`;
- a zero bit means pressed;
- a one bit means released;
- an unconnected row (10-15) reads `0xFF`.

### Matrix

| Row | C0 | C1 | C2 | C3 | C4 | C5 | C6 | C7 |
| ---: | --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | `5` | `3` | `2` | `0` | `6` | `í` | `1` | `4` |
| 1 | `^` | `8` | `9` | `ü` | `*` | `ó` | `ö` | `7` |
| 2 | `t` | `e` | `w` | `;` | `z` | `@` | `q` | `r` |
| 3 | `]` | `i` | `o` | `ő` | `[` | `ú` | `p` | `u` |
| 4 | `g` | `d` | `s` | `\` | `h` | `<` | `a` | `f` |
| 5 | Backspace/Delete | `k` | `l` | `á` | Return | `ű` | `é` | `j` |
| 6 | `b` | `c` | `x` | Shift | `n` | Lock | `y` | `v` |
| 7 | Alt | `,` | `.` | Esc | Ctrl | Space | `-` | `m` |
| 8 | Ins | Up | Down | Fire | Accel | Right | Left | - |
| 9 | - | Up | Down | Fire | Accel | Right | Left | - |

Rows 8 and 9 are the joystick rows; Ins is the only keyboard key on them. Row 8
is shared by the keyboard's built-in joystick (up/down/left/right only, no fire
or accelerator) and one external joystick port. Row 9 is the other external
port. The hardware book is inconsistent about which port (CH6 left, CH7 right)
is on which row: the text and Figure 10 put the right joystick on row 8, while
the connector table and block diagram put CH6 on row 8 and CH7 on row 9.
Rows 10-15 select nothing and read `0xFF`.

Host keyboard auto-mapping, Unicode input, AltGr handling, and stuck-key
prevention are emulator UI concerns and are documented in
[rtvc.md](rtvc.md#keyboard-input).

## Sound and Timer

### Registers

The sound path uses three writes:

```text
port 0x04 bits 0-7   frequency divisor low byte
port 0x05 bits 0-3   frequency divisor high nibble
port 0x05 bit 4      route timer oscillator to amplitude control
port 0x05 bit 5      enable timer interrupt
port 0x06 bits 2-5   four-bit amplitude/DAC value
```

The same divider chain also produces `Tx/RxCLK`, the baud clock for a serial
card, on the expansion connector. Changing the divisor therefore changes the
serial rate as well.

Let `n` be the 12-bit divisor:

```text
n = ((port05 & 0x0F) << 8) | port04
```

The audible oscillator frequency is:

```text
f = 3,125,000 / 16 / (4096 - n)
  = 195,312.5 / (4096 - n) Hz
```

`n = 0xFFF` stops the oscillator.

### Divider and output

The programmable stage counts `4096-n` CPU clocks. Its carry advances a
four-bit counter. Bit 3 of that counter is the square-wave output, producing
eight low carries followed by eight high carries.

When port `0x05` bit 4 is set, that square wave gates the four-bit amplitude.
When bit 4 is clear, the amplitude value is presented directly as a DAC level,
allowing software-generated stepped waveforms.

The amplitude stage is unipolar; the output is AC coupled, so a static DAC
level produces no lasting signal. The sound also reaches the RF modulator and
pin 5 of the composite video connector.

### Analog output stage

The amplitude stage is a resistor DAC driven by four CD4001 NOR gates
(HBA `B3`, HBA-2 `A3`). Each gate has one input on the latched amplitude
bit and the other on the gated square wave, which is held low in direct DAC
mode. Each gate output feeds one resistor into a common node with 12 kOhm to
ground; that node is the `SOUND` signal. The Benedek–Monok text gives
1.2 kOhm, but the schematic sheet reads 12 kOhm.

```text
port 0x06 bit 2   82 kOhm   (LSB)
port 0x06 bit 3   39 kOhm
port 0x06 bit 4   20 kOhm
port 0x06 bit 5   10 kOhm   (MSB)
load              12 kOhm to ground
```

Every resistor always sees either 0 V or +5 V, so the loading is the same for
every code, and the level is proportional to the summed conductance of the high
bits. The weights are 12.2 : 25.6 : 50 : 100 instead of an exact 12.5 : 25 : 50 : 100,
so the 16 steps are nearly but not exactly even. Code 15 is about 3.5 V, ignoring the
CMOS output resistance. The node's source impedance is about 3.7 kOhm.

The only capacitor on the main board at `SOUND` is a small filter to ground
next to the AV connector: HBA-2 `C11`, 1 nF; the matching HBA `C107` has no
value printed. With the 3.7 kOhm source, this is a pole near 43 kHz, so the
signal leaving the computer is still essentially square. The visible rounding
and droop come from outside: the RF path enters the modulator (HBC board,
TDA5660 FM sound input) through the series `C2`–`R8` coupling, and the TV's
FM sound receiver applies its standard de-emphasis (50 µs in PAL regions)
and its own AC coupling. The AV connector feeds the monitor's audio input
directly, so only that input's coupling applies. The HBC drawings carry no
component values.

### Timer restart and interrupt

Reading port `0x5B` or `0x5F`:

- reloads the programmable divider from the current divisor;
- clears/restarts the four-bit counter phase;
- returns an unused/open-bus value.

The restart happens during the `IN` instruction's I/O cycle (see
[I/O cycle timing](#io-cycle-timing)), so the clocks of that instruction
before the port access still count toward the old period.

If port `0x05` bit 5 is enabled, a full wrap of the four-bit counter requests
the shared cursor/sound interrupt. The cassette firmware uses this as a roughly
20 ms timing source with an appropriate divisor.

Raster-timed programs can use the timer as a line interrupt: divisor `0xFE7`
gives a 25-clock period and an interrupt every 400 T-states, two normal
scanlines. Such an effect lands at the hardware raster position only if the
port accesses, the falling-edge cursor interrupt that starts the timer, and
interrupt acknowledge are all timed within the instruction.

## Cassette Interface

The cassette hardware is intentionally simple; ROM software performs the
modulation and decoding.

### Input

The amplified, squared cassette input appears as ECIN at status-port bit 5:

```text
IN 0x59 or 0x5D
bit 5 = current cassette input level
```

Loading software measures transition intervals to distinguish the FSK tones,
so each level change matters at CPU-cycle resolution.

### Output

Any I/O access, read or write, to `0x50-0x57` toggles the cassette output
flip-flop. Software controls the interval between toggles to generate the
recording waveform.

### Analog paths

Both paths are on main board sheet 5 (HBA part names first, HBA-2 in
brackets). The values match on both boards, except the input op-amp's
supply.

**Output.** `NMFCK` clocks a 74LS109 J-K flip-flop, `E7` (`J20`), with J high and
K̄ low, so it toggles on the rising edge that ends the I/O access. Its `Q`
drives a divider and filter into pin 1 of both tape connectors:

```text
Q --R9 (R34) 12k--+-- tape out (pin 1)
                  |
        R8 (R35) 1k to ground, C110 (C4) 47 nF to ground
```

An LS-TTL high level of about 3.4 V gives about 0.26 V at the connector; the
manual quotes 200 mVpp. The source impedance is 12k‖1k = 923 Ohm, so the
47 nF makes a first-order low-pass with τ = 43 µs (136 CPU cycles), a corner
near 3.7 kHz. The output is unipolar (about 0 to 0.26 V), so the recorder's
input coupling removes the DC.

**Input.** Pin 3 of both connectors goes to a µA741 comparator with hysteresis,
`A3` (`A7`):

```text
tape in (pin 3) --C9 (C10) 100n--R13 (R76) 12k--+-- inverting input
                                                |
                     R11 (R75) 12k to ground, C21 (C23) 4.7 nF to ground

non-inverting input: R12 (R74) 12k to ground, R54 (R73) 1M from the output
output --R10 (R72) 12k-- ECIN (status bit 5, through the sheet 10 buffer)
```

- **Band-pass.** The input divider halves the signal. With the 100 nF into
  24 kOhm, it high-passes at about 66 Hz, before the recorder's own output
  impedance is added. The 6 kOhm Thevenin source into 4.7 nF low-passes with
  τ = 28 µs (88 cycles), a corner near 5.6 kHz.
- **Inverted output.** The signal enters the inverting input, so `ECIN` is
  the inverse of the tape signal's polarity. Recorders invert freely anyway,
  and the ROM reader uses only transition intervals.
- **Hysteresis.** Positive feedback through 1M against 12k sets the
  thresholds at ±1.2 % of the op-amp's output swing, measured at the
  inverting input; at the connector they are twice that, because of the
  divider. HBA runs the op-amp from ±5 V: a swing of about ±3.5 V gives
  about ±85 mV at the connector, a band of about 0.17 Vpp. HBA-2 runs it from
  ±12 V: about ±10.5 V gives about ±250 mV, a band of about 0.5 Vpp. A signal
  must exceed this band after filtering. The manual specifies 0.8-5 Vpp.
- **Edge delay.** The µA741 slews at about 0.5 V/µs, so `ECIN` crosses the
  TTL threshold some time after the comparator switches. On HBA that is about
  10 µs rising and 4 µs falling; on HBA-2 about 24 µs and 18 µs. The rising
  and falling delays differ, so each half period is lengthened or shortened
  by a few µs, while a full period, rising edge to rising edge, keeps its
  length. The delay is in addition to the filter's.

**Speed limits.** These follow from the time constants, not from a
measurement. One first-order stage delays an edge that follows a settled
level by 0.69 τ. An edge that follows a short half period h comes earlier,
by up to τ·e^(-h/τ)/2 roughly, so mixed half-period lengths become
pattern-dependent jitter.

- **Clean region.** With the output's τ = 136 cycles and the input's 88 cycles, half periods
  above about 400 cycles (128 µs, tones below about 3.9 kHz) keep this jitter
  to a few cycles. The ROM's shortest half period, 603 cycles for a 1 bit,
  is about 4.4 output τ.
- **Degradation.** Below about 200 cycles (64 µs, tones above about 7.8 kHz),
  the recorded amplitude falls, and the edge shift grows to tens of cycles.
  The input's hysteresis then needs a strong signal, and the slew delay of
  the input comparator becomes a sizable part of each half period.
- **The recorder.** Ordinary cassette decks pass up to about 8-12 kHz and add
  wow, flutter and azimuth errors, so the recorder is often the tighter limit
  for a turbo format. A practical ceiling is therefore half periods of
  roughly 200-300 cycles, two to three times the ROM's speed, with the
  shortest and longest half period kept far enough apart to survive the
  jitter.

### Motor

Port `0x05` bits 6 and 7 drive the cassette motor-control outputs. The tape
transport advances while either output is active:

```text
motor_on = (port05 & 0xC0) != 0
```

Each output is an open-collector transistor on one of the two tape
connectors (see [Tape](#tape-6-7)).

## Printer Interface

The printer port is an output-only Centronics-type interface: eight data
lines, a strobe (`NDSTRB`) to the printer, and an acknowledge (`NACK`) from it.
It has no BUSY or paper-out input.

- Port `0x01` write loads the 8-bit data register. Reset clears it, so the
  printer sees NUL.
- Every write to port `0x06` loads bit 7 into the strobe D flip-flop. A 0
  drives `NDSTRB` low, and a 1 leaves or returns it high. While `NDSTRB` is
  low the ready latch is held clear, so status bit 7 reads 0.
- The printer's low `NACK` pulse returns `NDSTRB` high, so the CPU does not
  have to end the strobe.
- The rising edge of `NACK` sets the ready latch, and status bit 7 reads 1
  again. Reset also sets it.

A driver therefore writes the byte to `0x01`, writes `0x06` with bit 7 clear
(keeping the mode and amplitude bits), and waits for bit 7 of `0x59` before
sending the next byte. Because any port `0x06` write with bit 7 clear starts a
strobe, other software keeps bit 7 set when it changes the video mode or the
amplitude. With no printer attached, nothing pulses `NACK`, so the ready bit
presumably stays 0 after the first strobe; the book does not say.

## Expansion System

The TVC has four logical expansion slots.

### I/O windows

| Slot | I/O range | Card-local register |
| ---: | --- | --- |
| 0 | `0x10-0x1F` | low nibble |
| 1 | `0x20-0x2F` | low nibble |
| 2 | `0x30-0x3F` | low nibble |
| 3 | `0x40-0x4F` | low nibble |

Each slot receives 16 card-local port offsets. Missing devices normally read
`0xFF` and ignore writes.

### Memory window

Only one card at a time appears in the `0xC000-0xDFFF` EXT window. Port `0x03`
bits 6-7 select slots 0-3. The `0xE000-0xFFFF` half remains EXTH ROM.

### Connector signals

Each connector carries the full address bus, the buffered data bus, the
buffered strobes, reset, and clocks, plus these per-slot signals (pinout in
[Expansion slots](#expansion-slots-10)):

| Signal | Meaning for a card |
| --- | --- |
| `NSLOTn` | I/O select for the slot's 16 ports; the card decodes the low address bits. |
| `NEXPn` | memory select for `0xC000-0xDFFF` while page 3 maps EXT and port `0x03` bits 6-7 select the slot |
| `IDNA`, `IDNB` | the two identifier bits read through `0x5A`/`0x5E` |
| `INTn` | interrupt request, visible in `0x59`/`0x5D` bits 0-3 |
| `NCLRINTn` | pulse from the main board when software writes the slot's `0x58-0x5B` port |
| `NINT`, `NWAIT`, `NBUSRQ` | the CPU's own inputs, bused to all slots |
| `NNMI` | non-maskable interrupt request |
| `NSLOWEXP` | opcode-fetch wait-state request (32k/64k boards; see [Opcode fetch wait state](#opcode-fetch-wait-state-on-32k-and-64k-boards)) |
| `NPHANTOM` | low disables the page decoder, so no on-board ROM, RAM, video RAM, cartridge or EXT answers; the transceiver then passes the card's `BD` to the CPU on reads. The decoder uses A14/A15 latched while `NBMREQ` is low. No factory card uses it (HBA sheets 1 and 3; hardware book, memory paging) |

Port assignment is positional: the same card answers on `0x11` in slot 0 and on
`0x21` in slot 1. Card firmware must therefore discover its own slot.

### Bus request from a card

A card can take the bus with `NBUSRQ`. On bus acknowledge the address, control
and data buffers between the CPU and the rest of the board all float, so the
card drives the buffered address bus and `NBMREQ`, `NBRD` and `NBWR`. That is
not enough for a general DMA master (HBA and HBA-2 schematics, sheets 1, 3
and 4):

- The paging bits come from the buffered A14/A15, and RAS/CAS from `NBMREQ`
  and the free-running clock, so user RAM is addressed and strobed correctly.
- But the user RAM data inputs sit on the CPU's direct data bus, behind the
  disabled transceiver, and the RAM write enable comes from the CPU's own
  `/WR`. A card cannot write user RAM.
- The system ROM, cartridge and EXT selects are qualified by the CPU's own
  `/MREQ`, so a card cannot read them either.
- DRAM refresh stops while the CPU holds the bus released.

### Interrupts and identification

Each slot has one active-low status/interrupt bit in port `0x59`/`0x5D`.
Writing to `0x58`/`0x59`/`0x5A`/`0x5B` controls slot 0/1/2/3: bit 7 set
enables that slot's request, bit 7 clear disables and clears it. The
BASIC 1.2 system ROM's interrupt handler writes only to the ports of slots
that are requesting service: `0x80` when its IRQ-STAT mask at `0x0B1F`
enables that slot, `0x00` when it does not. It then calls the interrupt
vector of every requesting card, enabled or not.
Port `0x5A`/`0x5E` reports the two-bit card type identifiers described in the
I/O map.

### Operating system card discovery

The BASIC 1.2 system ROM (EXT bank, `F050`-`F13A` in the commented listing)
discovers cards at boot:

1. It reads `0x5A` and, for each slot, selects the slot's IOMEM with port
   `0x03` and fills a 0x30-byte card table entry at `0x0040 + slot * 0x30`
   (`0x0040`, `0x0070`, `0x00A0`, `0x00D0`, in U0).
2. Identifiers `00`/`01`/`10` produce the built-in names `RS232`/`VGB`/`DISK`
   without reading card memory. Identifier `11` makes the ROM look for `MOPS`
   at `0xC000`; if found, the length-prefixed name that follows is copied into
   the entry, otherwise the entry starts with `0xFF` (no card).
3. Entries with identical names get increasing unit numbers at entry `+7`.
4. For each identified non-serial card, the ROM pages the card in, sets
   `IX` to the entry address, and calls the address stored at `0xC00B`
   through the `0xFFF9` gateway with page map `U0 U1 U2 EXT`.

A `MOPS` ROM header therefore has a fixed layout:

| Address | Contents |
| --- | --- |
| `0xC000` | `"MOPS"` |
| `0xC004` | name length, `4` |
| `0xC005` | 4-character device name |
| `0xC009` | word, interrupt routine |
| `0xC00B` | word, init routine |
| `0xC00D` | function count; must exceed the highest function number used |
| `0xC00E` | words, function 0, 1, ... routine addresses |

Function 0 is also the interrupt entry: the expansion IRQ dispatcher reads the
vector at `0xC00E` for each requesting slot. Init code can compute its slot
from `IX`: `slot = ((IX & 0xF0) - 0x10) >> 6`, giving port base
`0x10 + slot * 0x10`. Bytes from entry `+0x0F` onward are not used by the OS.

Device I/O reaches a card through `RST 30H`. The class selector bytes at
`0x0B00-0x0B07` (input) and `0x0B08-0x0B0F` (output) name the device for each
class; `0x80 | slot` selects a card, so cassette class 5 is redirected by
`0x0B05`/`0x0B0D`. The ROM validates the slot, pages the card in, looks up the
requested routine in the counted table, and calls it with:

- `A` = the function byte (bit 7 set for input), flags from `OR A`;
- `BC`, `DE` = the caller's values, returned to the caller;
- `IX` = card table entry `+8` for the slot (`0x0048 + slot * 0x30`);
- page map `U0 U1 U2 EXT`, so U0 system variables are addressable.

The routine returns a status in `A` (`0` for success). An out-of-range
function number returns `0xFF`, and a missing card resets the selector to its
default. Cassette-class routines are: 1 character I/O (`C` = byte), 2 block
I/O (`DE` address, `BC` length; returns the next address and remaining count),
3 open input / create output (`DE` = length-prefixed name), 4 close,
5 verify. The cassette routines keep the buffered-file flag at `0x0B6B` and
the end-of-file flag at `0x0B6E`.

Status codes used by the cassette routines include `0xE7` (read failure or
invalid header), `0xE8` (verify mismatch), `0xE9` (file not open), `0xEB`
(already open) and `0xEC` (end of file). VT-DOS uses `0xA1` for "File not
found" and `0xAD` for "Disk operation aborted". BASIC 1.2 prints unknown OS
codes as `System error NNN`, for example `System error 161` for `0xA1`.

VT-DOS 1.2 works from a non-zero slot: with the HBF card in slot 1 or 2 it
drives the FDC through that slot's ports and lists a disk directory.

## HBF Floppy Interface

The HBF card normally occupies slot 0 and provides VT-DOS boot support. It
contains:

- a 16 KiB ROM divided into four 4 KiB pages;
- 4 KiB private RAM;
- an FD1793-compatible floppy controller;
- drive/side control and fast status logic.

Generic FD1793 command timing and status semantics should come from the
controller datasheet. The following is the HBF-specific connection.

### HBF memory window

When HBF is the selected EXT card:

```text
0xC000-0xCFFF  selected 4 KiB page of the 16 KiB HBF ROM
0xD000-0xDFFF  HBF private RAM
```

ROM writes are ignored. Private RAM is read/write.

### HBF I/O registers

The table gives card-local offsets. Add the slot base, normally `0x10`.

| Offset | Read | Write |
| ---: | --- | --- |
| 0 | FDC status; acknowledges/clears INTRQ as defined by card/controller | FDC command |
| 1 | FDC track | FDC track |
| 2 | FDC sector | FDC sector |
| 3 | FDC data; transfer handshake affects DRQ | FDC data |
| 4 | fast status: bit 7 DRQ, bit 0 INTRQ | HBF drive parameter register |
| 8 | unspecified | HBF ROM page selector |

### Drive parameter register, offset 4 write

```text
bit 7    side select
bit 6    motor on
bit 5    density control (DDEN)
bit 4    head-load control
bits 3-0 drive selects DS3-DS0
```

### ROM page selector, offset 8 write

```text
bits 5-4 = 00 ROM page 0
bits 5-4 = 01 ROM page 1
bits 5-4 = 10 ROM page 2
bits 5-4 = 11 ROM page 3
```

## Connectors

Pinouts come from the TVC user manual (*Kezelési útmutató*, technical data
section 7, with the drawings on page 56). The drawings show each connector
from outside the case. Signal names starting with `N` are active low. Pins
marked `-` are unused, and the manual forbids using them.

The back panel carries, in the manual's numbering: antenna (2), RGB (4),
composite video (5), two tape connectors (6, 7), power (8), printer (9),
four expansion slots under snap-off covers (10), cartridge (11), and the left
and right joystick connectors (12, 13). The colour-killer switch (3) and the
RESET button (1) are on the case.

### Antenna (2)

UHF channels 25-40, PAL colour, sound carrier at vision carrier + 6.5 MHz
(FM). The colour subcarrier can be switched off with the colour-killer switch.

### RGB output (4)

Five-pin DIN socket:

| Pin | Signal |
| ---: | --- |
| 1 | blue |
| 2 | ground |
| 3 | red |
| 4 | composite sync |
| 5 | green |

R, G, and B are positive, into 75 ohms: 1 V for bright colours, 0.6 V for
dark colours, 0 V for black. Sync is 1.4 Vpp into 75 ohms, negative.

### Composite video output (5)

| Pin | Signal |
| ---: | --- |
| 1 (centre) | ground |
| 2 | composite video |
| 3 | composite video through a coupling capacitor |
| 4 | +12 V |
| 5 | sound, at most 1.1 Vpp |

The video is 1 Vpp into 75 ohms, positive with negative sync, with switchable
PAL colour. On the DC-coupled pin 2 the black level is about +2 V into
75 ohms.

### Tape (6, 7)

Both connectors carry the same output and input; each has its own motor
line, so two recorders can be controlled independently.

| Pin | Signal |
| ---: | --- |
| 1 | output, 200 mVpp |
| 2 | ground |
| 3 | input, 0.8-5 Vpp |
| 4 | +5 V |
| 5 | motor control |

Motor control is the collector of a grounded-emitter transistor (30 V, 300 mA
maximum). The manual warns that it does not suit every recorder's remote input
and suggests a relay. Which motor bit of port `0x05` drives which connector is
not stated.

### Power (8)

| Pins | Supply |
| --- | --- |
| 1, 2 | +5 V |
| 4, 5 | -12 V |
| 6, 7 | ground |
| 9, 10 | +12 V |

Pins 3 and 8 are not listed. Pins 1-5 are the top row and 6-10 the bottom
row.

### Printer (9)

Card-edge connector. The A side is the solder side, the B side the component
side.

| Pin | Signal |
| --- | --- |
| A1-A8 | D7-D0 (A1 = D7, A8 = D0) |
| A23 | NDSTRB |
| A25 | NACK |
| B1-B25 | ground |

See [Printer interface](#printer-interface).

### Joystick (12, 13)

Nine-pin connector, pins 1-5 in the bottom row and 6-9 in the top row:

| Pin | Signal |
| ---: | --- |
| 1 | up |
| 2 | down |
| 3 | left |
| 4 | right |
| 5 | unused |
| 6 | fire |
| 7 | unused |
| 8 | common |
| 9 | accelerate, or second fire |

The manual tells a single player to use the right-hand connector (13). The
directions and buttons read through keyboard rows 8 and 9 (see
[Keyboard](#keyboard)).

### Expansion slots (10)

Each of the four slots has the same 2 x 43 pin card-edge connector. Pins
with `n` carry the slot's own signal (slot 0-3); the others are bused.

| Pin | Signal | Pin | Signal |
| --- | --- | --- | --- |
| A01 | GND | B01 | GND |
| A02 | +5 V | B02 | +5 V |
| A03 | +12 V | B03 | +12 V |
| A04 | -12 V | B04 | -12 V |
| A05 | -5 V | B05 | -5 V |
| A06 | HSYNC | B06 | - |
| A07 | VSYNC | B07 | 3M125 |
| A08 | BORDER | B08 | - |
| A09 | - | B09 | LPEN |
| A10 | MUX | B10 | DEB |
| A11 | A3 | B11 | 6M25 |
| A12 | EC3 | B12 | A1 |
| A13 | EC1 | B13 | EC0 |
| A14 | EC2 | B14 | NEXTC |
| A15 | Tx/RxCLK | B15 | NPHANTOM |
| A16 | SOUND | B16 | - |
| A17 | - | B17 | BD0 |
| A18 | - | B18 | BD1 |
| A19 | - | B19 | BD2 |
| A20 | - | B20 | BD3 |
| A21 | - | B21 | BD4 |
| A22 | - | B22 | BD5 |
| A23 | - | B23 | BD6 |
| A24 | A15 | B24 | BD7 |
| A25 | A5 | B25 | A14 |
| A26 | A12 | B26 | A8 |
| A27 | A6 | B27 | A7 |
| A28 | A11 | B28 | A9 |
| A29 | A10 | B29 | A4 |
| A30 | A2 | B30 | A13 |
| A31 | A0 | B31 | NVIDLSB |
| A32 | NP3 | B32 | NEXP |
| A33 | NBUSRQ | B33 | - |
| A34 | NSLOWEXP | B34 | NP2 |
| A35 | NRESET | B35 | NCLRINTn |
| A36 | NNMI | B36 | IDNA |
| A37 | NWAIT | B37 | INTn |
| A38 | NINT | B38 | IDNB |
| A39 | NSLOTn | B39 | NEXPn |
| A40 | NBIORQ | B40 | NBMI (printed; probably NBM1) |
| A41 | BO (printed; probably B0) | B41 | BRES |
| A42 | NBMREQ | B42 | NBWR |
| A43 | NBRFSH | B43 | NBRD |

The data bus on the slots is the buffered BD0-BD7, and the strobes are the
buffered `NBIORQ`, `NBMREQ`, `NBRD`, `NBWR`, and `NBRFSH`.

The table follows the user manual. The main board schematics differ on a few
pins:

- On the HBA board (32K, 64K), B16 and A17-A23 carry the CPU's direct data bus
  D0 and D1-D7. A card should not rely on them: HBA-2 leaves them unconnected.
- On the HBA-2 board (64K+), B8 is `DMA`, the inverted `NBUSAK` (high while
  the CPU has released the bus). B5 (-5 V) and A34 (`NSLOWEXP`) are not
  connected there.
- The per-slot `INTn`, `IDNA`, `IDNB`, `NCLRINTn`, `NEXPn` and `NSLOTn` are
  confirmed at B37, B36, B38, B35, B39 and A39. See
[Connector signals](#connector-signals) for what the per-slot signals do. The
video timing signals (HSYNC, VSYNC, BORDER, DEB, MUX, EC0-EC3, NVIDLSB) and
`SOUND` let a card such as the video game module mix into the picture and
sound; the user manual does not describe them further.

### Cartridge (11)

The user manual gives no pinout for the cartridge connector. A cartridge is a
16 KiB ROM selected by `NCART`. It can request an opcode-fetch wait state
through `FAST` on 32K and 64K boards.

The main board schematics (sheet 11) show a 2 x 25 pin connector. Side B is
the bottom row and side A the top row, and pin 25 is towards the front of the
machine.

| Pin | Signal | Pin | Signal |
| --- | --- | --- | --- |
| B1-B8 | ground | A1 | A3 |
| B9 | - | A2 | A1 |
| B10-B17 | +5 V | A3 | D7 |
| B18-B22 | - | A4-A10 | D0-D6 |
| B23 | `NCART` | A11-A13 | - |
| B24 | `NRD` (HBA: CPU direct; HBA-2: buffered) | A14 | A5 |
| B25 | `FAST` (HBA only) | A15 | A8 |
| | | A16 | A12 |
| | | A17 | A7 |
| | | A18 | A6 |
| | | A19 | A9 |
| | | A20 | A11 |
| | | A21 | A4 |
| | | A22 | A10 |
| | | A23 | A13 |
| | | A24 | A2 |
| | | A25 | A0 |

The address lines are the buffered A0-A13. The data lines are the CPU's direct
data bus on HBA and the buffered BD0-BD7 on HBA-2. There is no write strobe, no
I/O select and no `NMREQ`: `NCART` already includes `NMREQ`.

## CAS Cassette Representation

This section describes the common TVC `.cas` preservation format and the
waveform produced by the historical converter. It is a media representation,
not a register-level hardware requirement.

The format is VT-DOS's own disk file format, not a tape capture. When BASIC
`SAVE`, `OPEN OUTPUT` or `LOAD`/`OPEN` touches a file whose extension is
`.CAS`, VT-DOS 1.2 reads or writes the 128-byte container block and passes the
rest of the file to the cassette routines as the cassette byte stream. A `.cas`
therefore carries no filename, sector framing, CRC or pilot; a tape converter
regenerates them.

### Container layout

A normal CAS file has a 144-byte file header followed by payload:

```text
offset 0x000-0x07F  128-byte container block (VT-DOS)
offset 0x080-0x08F  16-byte program header (tape header block fields)
offset 0x090...      payload
```

Container block fields:

```text
0x000      file kind: 0x11 non-buffered, 0x01 buffered
0x001      0x00
0x002-003  file length in whole 128-byte records, little-endian
0x004      bytes in the final partial record (0x00-0x7F)
0x005-07F  0x00
```

The file length covers the whole file, container block included:

```text
file_size = record_count * 128 + final_record_bytes
payload_size = file_size - 144
```

VT-DOS 1.2 (HBF disk ROM page 0: the open is function 3 at `C35BH`, with the
container check after `C415H`; the close writes the container at
`C56DH-C5B0H`) behaves as follows:

- On open for input it reads the first 128 bytes and rejects the file with
  error `E7H` unless byte `0x000` is `11H` or `01H`. It accepts `80H` in byte
  `0x004` as one more full record.
- Internally it tracks the stream in 256-byte tape-style sectors. It halves
  the record count into a sector count, and the odd record adds `80H` to the
  final-sector byte count.
- On close of an output it rewrites the container block at the start of the
  file with byte `0x000` = `11H`, the record count and final-record bytes
  rebuilt from its sector count, and zeros elsewhere. It writes `11H` even for
  a buffered file.

Counting file length in 128-byte records plus a final-record byte count
follows CP/M. CP/M 2.2 records a file's size only in 128-byte records, and
CP/M 3 adds an optional last-record byte count to the directory entry. VT-DOS
uses a FAT-style disk that already stores exact byte sizes, so the record count
is redundant there. This suggests the container comes from the UPM/CP/M side
of the TVC's disk history, but nothing found so far confirms where it came from.

Bytes are serialized least-significant bit first.

### ROM write timing

The BASIC 1.2 ROM times the tape signal with the sound timer (see
[Sound and Timer](#sound-and-timer)), not with instruction loops. The block
writer at `F972H` disables other interrupts, replaces the `0x0038` handler with
a `RET`, sets the divisor high nibble to `0xF` and enables the timer
interrupt. Each half period then is:

```text
FA6D  EI
FA6E  HALT            ; wait for the timer interrupt
FA6F  OUT (50H),A     ; toggle the cassette output
FA71  EX AF,AF'
FA72  OUT (04H),A     ; divisor low byte for the next half period
FA74  IN A,(5BH)      ; restart the divider
```

A half period is the timer period for the divisor that was loaded, plus the
fixed path from the interrupt to the restart. That path is the interrupt
acknowledge, the `RET` at `0x0038`, `OUT (50H)`, `EX AF,AF'`, `OUT (04H)` and
the `IN (5BH)` up to its I/O cycle, about 60 cycles in rtvc:

```text
half_period = 16 * (4096 - n) + overhead,   n = 0xF00 | low_byte
```

The low bytes are the table at `FAF3H`:

| Signal | Table | Low byte | `16 * (4096 - n)` | Measured half period |
| --- | --- | ---: | ---: | ---: |
| pilot | `FAF3H` | `D6H` | 672 cycles | 731-732 cycles (734 rarely) |
| data bit 1 | `FAF4H` | `DEH` | 544 cycles | 603-606 cycles |
| data bit 0 | `FAF5H` | `CEH` | 800 cycles | 859-862 cycles |
| sync | `FAF6H` | `BCH` | 1,088 cycles | 1,148-1,150 cycles |

The measured values come from running `SAVE` in rtvc and logging the cycle of
every `OUT (50H)`. The overhead varies by a few cycles with the interrupt
latency out of `HALT`; MAME's TVC cassette format uses a fixed 62. Both halves of a period use the same divisor, so a bit is one full
period of its length. A byte is eight periods, least significant bit first.

Each block is written as:

- **Motor start delay:** a `BC = 0` loop with no signal after the motor is
  switched on. Measured from the motor-on write to the first pilot edge it is
  about 3,269,000 cycles, about 1.05 s. The motor stops about 800 cycles after
  the last edge of a block.
- **Pilot:** `C` × 256 periods, with `C = 40` for a header block (10,240
  periods) and `C = 20` for a data block (5,120 periods).
- **Sync:** one period at the sync length.
- **Bytes:** as listed in [Header block](#header-block) and
  [Data block and sectors](#data-block-and-sectors).
- **Tail:** five pilot periods.

The CRC seed `MUDDLE` at `0x0B6F` is cleared when a file is opened or closed,
so the CRC starts from zero.

### Historical converter pulse lengths

The historical 44.1 kHz `cas2wav` converter uses whole-sample half periods
(9, 17, 11 and 8 samples). At a 3.125 MHz CPU time base they are:

| Signal | High half | Low half | Period |
| --- | ---: | ---: | ---: |
| pilot/pre-sound | 638 cycles | 638 cycles | 1,276 cycles |
| sync | 1,205 cycles | 1,205 cycles | 2,410 cycles |
| data bit 0 | 779 cycles | 779 cycles | 1,558 cycles |
| data bit 1 | 567 cycles | 567 cycles | 1,134 cycles |

These differ from the ROM timing above: the pilot and bits are shorter and
the sync is longer. Tapes made this way still load because the reader adapts
(see below).

The historical converter's "nominal second" of silence is 22,052 samples at
44.1 kHz, about 0.5 s (1,562,630 cycles at 3.125 MHz), not a full second.
The gaps below are given in these nominal seconds: two nominal seconds is
about 1 s and one is about 0.5 s.

The BASIC 1.2 ROM reader adapts to the recording speed instead of using fixed
thresholds. It requires 1,024 consecutive pilot periods within a few counts of
their own average and uses that average as the bit threshold: a period shorter
than the pilot is a 1, a longer one is a 0. It then measures the two pilot
half periods separately and treats a half period clearly longer than the
pilot's as the sync. A signal with consistent timing therefore still loads when
it is somewhat faster or slower than the ROM's own timing.

### CRC

The tape format uses a bitwise 16-bit CRC:

```text
crc = 0

for each data bit:
    carry = ((((crc >> 8) & 0xFF) XOR (bit ? 0x80 : 0x00)) & 0x80) != 0
    if carry: crc = crc XOR 0x0810
    crc = (crc << 1) & 0xFFFF
    if carry: crc = crc OR 1
```

### Header block

```text
2 nominal seconds silence (about 1 s)
10,240 pilot pulses
1 sync pulse
0x00, excluded from CRC
CRC reset
0x6A start
0xFF header block type
0x11 non-buffered flag
0x00 write-protection flag
0x01 sector count
0x00 sector number
header-sector byte count
filename length
filename, up to 16 bytes
0x00 filler
file type
payload length, little-endian
autostart byte
10 filler bytes
version
last-sector flag
CRC, little-endian
5 pilot pulses
```

The 16 bytes from the `0x00` filler through the version byte correspond to
the CAS application metadata at `0x080-0x08F`: `0x080` is the filler, `0x081`
the file type, `0x082-0x083` the payload length and `0x084` the autostart byte.
The historical converter writes zero for the generated autostart field instead
of copying `0x084`; emulator authors seeking exact compatibility with existing
WAVs should account for that behavior.

### Data block and sectors

```text
1 nominal second silence (about 0.5 s)
5,120 pilot pulses
1 sync pulse
0x00, excluded from CRC
CRC reset
0x6A start
0x00 data block type
0x11 non-buffered flag
0x00 write-protection flag
sector count
```

Each sector then contains:

```text
sector number
size byte: 0 means 256 bytes, otherwise exact final-sector size
payload bytes
end-of-file flag: 0xFF on the last sector of the file's final block, else 0x00
CRC, little-endian
```

The ROM writes `EOF_FLAG` (`0x0E2B`) after the last sector of a block and
`0x00` after the others. `CAS_CLOSE_OUT` sets it to `0xFF` before writing the
final block, so the flag marks the end of the file, not a partial sector. The
historical converter instead writes `0x00` after every full sector and `0xFF`
after a partial one, which differs when the payload is a multiple of 256
bytes.

Sector 1 continues the CRC from the data-block header. CRC resets before each
later sector. The stream ends with five pilot pulses and two nominal seconds
(about 1 s) of silence.

### Files and blocks

The cassette file layer (BASIC 1.2 `TVC12_D7`, `CAS_CREATE_WRITE`,
`CAS_CHOUT`, `CAS_BKOUT`, `CAS_WRITE_PHYSICAL_BLOCK`) decides what goes into
the blocks. Every block has its own motor start, pilot and tail, and the
same layout: `00H`, `6AH`, block type, file type, protection, sector count,
then the sectors.

- **Header block** (type `FFH`, 10,240 pilot periods): one sector, number 0.
  Its data is the counted file name (length byte, then at most 16
  characters, upper-cased) followed by whatever the program wrote with
  character output before the first block output.
- **Unbuffered file** (file type `11H`): BASIC `SAVE` writes the 16-byte
  program header as characters, so the header sector is the name plus those
  16 bytes; then one block output writes the payload as a single data block
  (5,120 pilot periods), 256 bytes per sector, sectors numbered from 1. That
  is the layout in [Header block](#header-block) and
  [Data block and sectors](#data-block-and-sectors).
- **Buffered file** (file type `01H`, opened with `OPEN OUTPUT`, which sets
  `CAS_BUFFER`, `0B6BH`): the first character written writes the header
  block at once, holding only the name. Characters then collect in a
  256-byte buffer, and the buffer is written as a data block of **one
  sector** when the next character arrives, or at `CLOSE`. The sector
  numbers continue from block to block (1, 2, 3, ...; the counter at `0E31H`
  is one byte and wraps). The last block's sector has the end byte `FFH`;
  a file whose length is a multiple of 256 ends with a full sector, not an
  empty one. A file closed without any data is a lone header block with the
  end byte `FFH`.

Each sector's CRC covers the sector, and the first sector's also the block
fields from `6AH`; the seed is `MUDDLE` (`0B6FH`), which is zero after an
open or close. Between the blocks of a buffered file the motor stops, so
the gaps depend on how fast the program writes.

Measured in rtvc: `OPEN OUTPUT "DATA"`, 300 characters, `CLOSE OUTPUT` gives
a header block whose sector is `04H "DATA"`, a data block with sector 1
(256 bytes, end `00H`) and one with sector 2 (44 bytes, end `FFH`); all
three are file type `01H`. `SAVE "S"` of `10 PRINT 1` gives a header sector
of 18 bytes (`01H "S"` and the program header) and one data block with
sector 1 (8 bytes, end `FFH`), file type `11H`.

A `.cas` file holds the bytes a file's blocks carry after the header's
name: for an unbuffered file the 16-byte program header and the payload,
for a buffered file the data. The container block records the file type
(see [Container layout](#container-layout)).

### TZX representation

A TVC tape can be stored as a TZX 1.20 file, as the CPC's `.cdt` files are.
TZX times everything in 3.5 MHz T-states, 1.12 times the TVC's 3.125 MHz
cycles, and counts pilot pulses as half periods. Each TVC block becomes:

1. a pause block (`20H`) of 1,046 ms, the motor-start delay (a pause of 0
   would mean "stop the tape");
2. a turbo-speed data block (`11H`) with the values below, holding the
   block's bytes from the `00H` after the sync through the last CRC, with
   8 used bits in the last byte and a pause of 0;
3. a pure-tone block (`12H`) of 10 pulses of 819 T-states: the five tail
   periods.

| Turbo block field | T-states (3.5 MHz) | TVC (3.125 MHz cycles) |
| --- | ---: | ---: |
| pilot pulse | 819 | half period 731.5 |
| sync first and second pulse | 1,287 | half period 1,149 |
| zero bit pulse | 964 | half period 860.5 |
| one bit pulse | 677 | half period 604.5 |
| pilot pulses, header block | 20,480 | 10,240 periods |
| pilot pulses, data block | 10,240 | 5,120 periods |

The values are the measured ROM write timing (see
[ROM write timing](#rom-write-timing)); the scaling error is under 0.1 %.
TZX bits are most significant bit first, and the TVC sends the least
significant bit first, so each byte is stored with its bits reversed. TZX
has no hardware-type entry for the TVC, so no `33H` block is needed. The
ROM reader measures periods, not levels, so the polarity is free.

## Raw DSK Images

TVC-DOS disk images commonly use flat sector dumps. Geometry can be obtained
from a FAT12-compatible boot sector:

```text
offset 11-12  bytes per sector
offset 19-20  total sectors
offset 21     media descriptor (`F8` for 360 KiB, `F9` for 720 KiB)
offset 24-25  sectors per track
offset 26-27  number of heads
```

For zero-based track and side and one-based sector:

```text
byte_offset =
    (track * sectors_per_track * heads
     + side * sectors_per_track
     + sector - 1)
    * bytes_per_sector
```

The HBF/FD1793 interface still exposes controller-level transfers; parsing a
flat image is an emulator storage decision.

## System ROM Placement

The logical ROM banks are:

| Bank | Size | CPU visibility |
| --- | ---: | --- |
| SYS | 16 KiB | any page selected as SYS |
| CART | 16 KiB | page 0 or page 3 when selected |
| EXTH | 8 KiB | `0xE000-0xFFFF` when page 3 selects EXT |

Common dump filenames, given only to clarify placement:

| Firmware | Placement |
| --- | --- |
| `TVC12_D4.64K` | SYS low 16 KiB image |
| `TVC12_D3.64K` | SYS upper 8 KiB overlay at bank offset `0x2000` |
| `TVC12_D7.64K` | EXTH |
| `TVC22_D6.64K` | SYS low 16 KiB image |
| `TVC22_D4.64K` | SYS upper 8 KiB overlay at bank offset `0x2000` |
| `TVC22_D7.64K` | EXTH |
| `VT-DOS12-DISK.ROM` | HBF card ROM |
| `VT-DOS12-CART.crt` | CART bank |

These names are preservation conventions, not hardware identifiers.

## Firmware

This section describes what the BASIC 1.2 system ROM sets up: the boot
sequence, the default interrupt handler, the U0 RAM workspace, and the calling
conventions other software relies on. It was read from the ROM code, using the
annotated listings [TVC12_D4.64K.asm](../roms/TVC12_D4.64K.asm),
[TVC12_D3.64K.asm](../roms/TVC12_D3.64K.asm), and
[TVC12_D7.64K.asm](../roms/TVC12_D7.64K.asm). Addresses are for BASIC 1.2;
BASIC 2.2 has not been checked.

### Paging values used by the firmware

The firmware uses a handful of port `0x02` values. Each lists pages 0-3:

| Value | Page 0 | Page 1 | Page 2 | Page 3 | Use |
| --- | --- | --- | --- | --- | --- |
| `0x70` | U0 | U1 | U2 | SYS | normal BASIC running map |
| `0xF0` | U0 | U1 | U2 | EXT | extension ROM and cards |
| `0x50` | U0 | U1 | VID | SYS | video access |
| `0x40` | SYS | U1 | VID | SYS | reset, running from page 0 |
| `0xC0` | SYS | U1 | VID | EXT | reset, calling the extension ROM |
| `0xD0` | U0 | U1 | VID | EXT | extension ROM initialization |
| `0x80` | SYS | U1 | VID | U3 | U3 memory test |
| `0x20` | SYS | U1 | U2 | CART | cartridge check and entry |

The firmware keeps the current value in `P_SAVE` (U0 `0x0003`), because port
`0x02` cannot be read back. Code that changes the map and may be interrupted
must update `P_SAVE` first: the interrupt handler restores the map from it.

Both upper ROM halves end with the same gateway, so code can switch between
SYS and EXT at the same address:

```text
SYS FFF0H: PUSH AF / LD A,F0H / LD (0003H),A / OUT (02H),A / POP AF / JP (HL)
EXT FFF0H: PUSH AF / LD A,70H / LD (0003H),A / OUT (02H),A / POP AF / JP (HL)
FFF9H:     JP (HL)  (in both halves)
```

A call through `FFF0H` with `HL` = target lands in the other ROM half. A jump
to `FFF9H` calls `HL` without changing the map; the card discovery code uses it
to enter card ROM.

### Boot sequence

At reset page 0 holds SYS, so the CPU starts in the ROM:

1. `0x0000`: `JP 0229H`. The code runs `DI` and `IM 1`, then maps EXT and
   calls the extension ROM's integrity check (EXT `F13DH`).
2. **Warm or cold.** The check compares the RAM bridge code at U0
   `0x0B23-0x0B40` with its ROM template. A good copy means RAM survived a
   RESET. If `WARM_FLAG` (U0 `0x0B21`) is clear it is set to
   `0xFF` and the boot goes warm; if it is already set, or the copy is bad,
   the flag is cleared and the boot goes cold. After power-on the copy is
   garbage, so the first boot is always cold.
3. **Both paths:** map `0x50`, clear palette registers `0x60-0x63` to black,
   program CRTC R15 down to R0 (the values in
   [Normal firmware CRTC programming](#normal-firmware-crtc-programming)),
   and write `0x80` to port `0x06` (2-colour mode, amplitude 0, printer strobe
   inactive).
4. **Cold path, memory test.** Each 16 KiB page is filled with `0x55`, checked,
   filled with `0xAA`, checked, and left cleared to `0x00`:
   - U0 first. If U0 fails, the ROM loops forever writing a changing value to
     the border port, so the border flickers.
   - Video RAM, then U1 and U2. `HI_MEM` (U0 `0x0B19`) is set to the last
     good address: `0xBFFF` with 64 KiB, `0x7FFF` on a 32K machine without
     the RAM expansion.
   - U3, mapped into page 3. The result goes to `U3_STAT` (U0 `0x0B1B`):
     `0x00` good, `0xFF` failed or missing.
5. **Warm path.** No RAM is tested or cleared. The ROM waits in a 65,536-pass
   loop, about half a second. A second RESET in this window, or any time
   before BASIC clears `WARM_FLAG` again, finds the flag set and so boots
   cold. This is the "press RESET twice to clear memory" behaviour of the
   user manual.
6. **Extension ROM initialization** (EXT `F000H`, map `0xD0`, `SP = 0x16AC`):
   - copies 32 ten-byte character matrices to U0 `0x0740` and clears the
     next 64 (both paths, so user-defined characters do not survive a warm
     reset);
   - copies the default device assignments to `0x0B00-0x0B0F`, the RST and
     interrupt stubs to `0x0030-0x003F`, and the bridge code to
     `0x0B23-0x0B48` (see [U0 workspace](#u0-workspace));
   - sets `INT_DES = 0xFC`, `PORT06_MIRROR = 0x80`, `IRQ_STAT = 0x01`, and the
     paint stack floor to `0x0F10`;
   - discovers expansion cards and calls their init routines (see
     [Operating system card discovery](#operating-system-card-discovery)).
7. **Hardware reset in SYS** (`C2D3H`): port `0x03 = 0`, a write to `0x07`
   clears the cursor/sound request, `0x00` to ports `0x58-0x5B` disables and
   clears all four slot interrupts, border black, port `0x06 = 0x80`. Then the
   built-in devices are initialized in order: video (4-colour mode, default
   palette, screen cleared), keyboard, sound (nothing to do), cassette.
8. **Cartridge check** (map `0x20`): if the cartridge starts with the ASCII
   bytes `MOPS`, the ROM jumps to cartridge address `0xC004` (see
   [Cartridge autostart](#cartridge-autostart)).
9. Otherwise map `0x70`, `P_SAVE = 0x70`, `EI`, and BASIC starts. A cold
   start clears the BASIC workspace from `0x1700`, copies the RST 08H-18H
   stubs to U0 `0x0008-0x002E`, and shows the animated sign-on screen until a
   key is pressed. A warm start skips this and goes straight to the BASIC
   prompt with the program intact. BASIC then clears `WARM_FLAG`.

The default palette depends on status bit 6 (the colour-killer switch). With
bit 6 = 1 the 4-colour palette is black, green, red, blue (`0x00`, `0x50`,
`0x44`, `0x41`). With bit 6 = 0 it is black, white, green, red (`0x00`,
`0x55`, `0x50`, `0x44`), which stay distinguishable as greys. This suggests
that bit 6 reads 1 when the switch is in the colour position.

### Default interrupt handling

The firmware runs in IM 1 and the CRTC cursor interrupt is its 50 Hz tick
(see [Interrupt system](#interrupt-system)). During normal running page 0 is
U0, so `0x0038` is RAM. The stub there, copied at reset, is:

```text
0038H  PUSH AF
       LD A,70H        ; U0 U1 U2 SYS (P_SAVE is left alone)
       OUT (02H),A
       JP C412H        ; IRQ_HANDLER in SYS
```

The handler saves `P_SAVE` and every register, including IX, IY, and the
alternate set, and then:

1. sets `INT_FLAG` (U0 `0x0B20`) to `0xFF` for the duration;
2. increments the 16-bit `TIME` counter (U0 `0x0B1D`);
3. rewrites the border port from `BORDER` (U0 `0x0B4F`), so a border colour
   written straight to port `0x00` lasts only until the next tick;
4. reads `0x59` and writes `0x07` to clear the cursor/sound request;
5. if bit 4 was active, calls function 0 of each internal device whose bit in
   `INT_DES` (U0 `0x0B10`) is 0:

   | `INT_DES` bit | Device | Function 0 |
   | ---: | --- | --- |
   | 0 | video | nothing |
   | 1 | keyboard | scans the matrix, auto-repeat, CTRL+ESC |
   | 2 | editor | blinks the cursor; enabled only while waiting for a key |
   | 3 | sound | counts down a timed `SOUND` and stops it |
   | 4-7 | cards 0-3 | card function 0, through the extension ROM |

   The reset value `0xFC` enables video and keyboard;
6. for every slot requesting service in `0x59` bits 0-3, writes `0x80` (or
   `0x00` if `IRQ_STAT` does not enable that slot) to its port `0x58-0x5B`,
   then calls the card's interrupt routine (see
   [Interrupts and identification](#interrupts-and-identification));
7. clears `INT_FLAG`, restores the registers, and returns through the U0 tail
   at `0x0B41`: `LD (0003H),A / OUT (02H),A / POP AF / EI / RET`.

The cassette routines replace the first byte of the `0x0038` stub with their
own handler while loading or saving and keep the original at U0 `0x0BF2`.

Software that keeps the firmware's interrupt running must leave U0 in page 0
whenever interrupts are enabled, keep the stub, the bridges, and the
workspace below `0x0B49` intact, and keep `P_SAVE` equal to the current map.

### Cartridge autostart

After the built-in devices are initialized, the ROM maps the cartridge into
page 3 (map `0x20`: SYS, U1, U2, CART) and compares `0xC000-0xC003` with
`MOPS`. On a match it jumps to `0xC004` with:

- interrupts disabled and IM 1;
- SYS ROM in page 0, so `0x0038` is ROM, not the firmware's interrupt stub;
- U0 initialized (assignments, bridges, card table) but not mapped;
- `SP = 0x16AC`, which with SYS in page 0 points into ROM, so the cartridge
  must load its own `SP` before it pushes anything;
- BASIC not initialized.

A cartridge that wants interrupts must map U0 into page 0 first or bring its
own handler. If the signature is missing, the boot continues to BASIC.

### U0 workspace

U0 is the RAM page the firmware maps into page 0 while BASIC runs. The main
areas:

| Address | Contents |
| --- | --- |
| `0x0003` | `P_SAVE`, the current port `0x02` value |
| `0x0008-0x002E` | RST 08H, 10H, 18H stubs and `USRTAB` (`0x0021`), copied by BASIC |
| `0x0030-0x0032` | `JP 0B23H`: the RST 30H system call entry |
| `0x0038-0x003F` | interrupt stub (above) |
| `0x0040-0x00FF` | expansion card table, `0x30` bytes per slot |
| `0x0740-0x0AFF` | character matrices for codes `0x80-0xDF`, 10 bytes each |
| `0x0B00-0x0B0F` | device assignment table (input `0x0B00`, output `0x0B08`) |
| `0x0B10-0x0B22` | interrupt masks, port mirrors, `HI_MEM`, `TIME`, reset flags |
| `0x0B23-0x0B48` | RST 30H bridge (`0x0B23`), its return (`0x0B37`), interrupt return tail (`0x0B41`) |
| `0x0B49-0x0BEF` | video, graphics, keyboard, sound, and serial variables |
| `0x0BF0-0x0E32` | cassette variables and two 256-byte buffers |
| `0x0E48-0x0E96` | editor and cursor state |
| `0x0EAC-0x16AB` | CPU stack, top at `0x16AC` |
| `0x1700-0x19EE` | BASIC variables and buffers |
| `0x19EF` | start of the BASIC program |

Selected variables:

| Address | Name | Meaning |
| --- | --- | --- |
| `0x0B10` | `INT_DES` | active-low tick service mask (see above) |
| `0x0B11` | `PORT03_MIRROR` | last value written to port `0x03` |
| `0x0B12` | `PORT05_MIRROR` | last value written to port `0x05` |
| `0x0B13` | `PORT06_MIRROR` | last value written to port `0x06` |
| `0x0B16` | `STOP_FLAG` | `0xFF` after CTRL+ESC |
| `0x0B19` | `HI_MEM` | highest RAM address BASIC may use |
| `0x0B1B` | `U3_STAT` | `0x00` if U3 passed the memory test |
| `0x0B1D` | `TIME` | 16-bit tick counter |
| `0x0B1F` | `IRQ_STAT` | bits 2-5 enable card interrupts for slots 0-3 |
| `0x0B20` | `INT_FLAG` | `0xFF` while the interrupt handler runs |
| `0x0B21` | `WARM_FLAG` | `0xFF` from a warm reset until BASIC is ready |
| `0x0B22` | `COLD_FLAG` | `0xFF` forces the next reset to be cold |
| `0x0B4F` | `BORDER` | border value rewritten on every tick |
| `0x0B73` | `COLOR_MODE` | `0`, `1`, `2` for 2, 4, 16 colours |

Ports `0x02`, `0x03`, `0x05`, and `0x06` cannot be read, so the firmware keeps
mirrors. Software that writes one of these ports directly should update the
mirror too, or the next firmware call will undo the change: for example,
stopping a tape motor or changing the video mode back.

### System calls

`RST 30H` followed by a function byte calls the operating system:

```text
bit 7     1 = input, 0 = output
bits 6-4  class: 0 video, 1 keyboard, 2 editor, 3 sound, 4 printer,
          5 cassette, 6 expansion cards, 7 kernel
bits 3-0  function number
```

Parameters go in `BC` and `DE`; `A` returns the status, `0x00` for success.
The U0 bridge at `0x0B23` saves `P_SAVE`, maps `0x70`, dispatches, and
restores the caller's map on return, so the call works from any map that has
U0 in page 0. For classes 0-5, the assignment table at `0x0B00-0x0B0F` can
redirect functions 0-2 (interrupt, character, block I/O) to another class or
to an expansion card. [Operating system card discovery](#operating-system-card-discovery)
describes the redirection to cards and the cassette functions.

`RST 08H`, `10H`, and `18H` are BASIC's error and bytecode entries and exist
only after BASIC has initialized.

### Firmware tones

Sound function 3, `TONE_SET` (`RST 30H` / `0x33`, at `0xD961`), starts a tone:
`DE` is the 12-bit divisor (BASIC's `PITCH`), `C` bits 0-3 the volume and `B`
the duration in ticks of the 50 Hz cursor interrupt. It writes port `0x06`
(volume in bits 2-5), port `0x05` (the divisor's high nibble, bit 4 set, bit 5
cleared, bits 6-7 kept) and port `0x04`, keeping copies in U0 `0x0B13` and
`0x0B12`, stores the duration in U0 `0x0BEF`, sets `SND_ACTIVE` (U0 `0x0B14`)
to `0xFF` and clears `INT_DES` bit 3. A duration of 0 stops the sound at once.
Each tick the sound device's function 0 decrements `0x0BEF`; at 0 it clears
port `0x05` bits 4 and 5, `SND_ACTIVE`, and sets `INT_DES` bit 3 again.

`SND_IRQ` (U0 `0x0B15`) decides what happens to a tone still playing. At
`0xFF` the new tone replaces it. Otherwise `TONE_SET` waits while `0x0BEF` is 2
or more, so the next tone starts when one tick is left and a tone that
another follows is heard for one tick less than its duration. The first tone
starts between two ticks and loses part of its first one. BASIC's `SOUND` sets
`SND_IRQ` to `0xFF` for its first tone and to 0 after each `;`, so
`SOUND PITCH 3349,DURATION 3;PITCH 3431,DURATION 1;PITCH 3503,DURATION 2;PITCH 3537,DURATION 3`
sounds for about 1.9, 0.2, 0.8 and 3 ticks (measured in rtvc on BASIC 1.2).
Its defaults, set again at every `SOUND`, are `PITCH 3349`, `VOLUME 7` and
`DURATION 50`; a value given once lasts to the end of the statement.

## Minimum Emulator Model

A practical first implementation should:

1. run a conforming Z80 core at a 3.125 MHz logical clock;
2. implement all four 16 KiB memory windows and both paging registers;
3. route the complete low-byte I/O map, including mirrors;
4. advance the MC6845 by one character clock per two CPU T-states;
5. apply the TVC VRAM address transform and three pixel serializers;
6. latch and acknowledge the active-low shared interrupt correctly;
7. scan the active-low keyboard matrix;
8. advance sound and tape state from elapsed CPU cycles;
9. provide absent expansion bus values and HBF routing when configured.

A frame-at-once renderer can boot ordinary software, but raster effects and
cursor-interrupt timing require interleaved CRTC advancement.

Practical consequences of the hardware described above:

- Schedule host work in whole frames if convenient, but derive the cursor
  interrupt and the picture from the live CRTC registers, not from a fixed
  frame boundary or the firmware geometry.
- Change the cassette input bit at the recorded pulse boundaries, not at
  audio-buffer boundaries, and freeze the tape while both motor bits are
  clear.
- Remove DC from the sound output: the DAC level is unipolar before AC
  coupling, so a static amplitude is not a permanent speaker displacement.
- A digital renderer can use `0x99` and `0xFF` (0.6 and 1.0) for the dim and
  bright channel levels.

## Accuracy-Sensitive Behavior

- CPU-visible and displayed video banks are independent on TVC 64K+.
- CRTC ports are mirrored throughout `0x70-0x7F`.
- The CRTC cursor, not VSYNC, is the normal frame interrupt source.
- Cursor and sound timer share one active-low pending bit, latched on the
  falling edge of either source.
- Port accesses take effect inside the I/O machine cycle, not at the end of
  the instruction.
- CPU accesses to video RAM are stretched to the CRTC character clock.
- Tape input and output transitions are CPU-cycle-sensitive.
- Reading `0x5B`/`0x5F` changes sound timer phase.
- Any read or write in `0x50-0x57` toggles cassette output.
- The EXT page is split: card memory below `0xE000`, EXTH ROM above it.
- On a genuine MC6845: VSYNC is a fixed 16 lines; R12-R13 are write-only; an
  R7 match during HSYNC gives a ghost VSYNC with no VS pulse; and writing R7
  during operation can produce a phantom VSYNC.
- A new start address (R12-R13) takes effect only at the start of the next
  frame, never mid-frame.
- Unknown or unimplemented hardware behavior should remain visibly marked as
  uncertain instead of being inferred from a single emulator.

## External Component References

- [Zilog Z80 CPU User Manual](https://www.zilog.com/docs/z80/um0080.pdf)
- Motorola MC6845 datasheet for generic CRTC counter and register behavior:
  [1977 Advance Information](https://www.shot.org/mirrors/misc/mindcandydvd.com/pub/drivers/Motorola/mc6845.pdf)
  and a [later edition](https://cdn.hackaday.io/files/1670897148735776/6845.pdf)
- VileR, [CGA: the 6845 CRTC phantom VSYNC glitch](https://int10h.org/blog/2023/03/cga-6845-crtc-phantom-vsync-glitch/)
  and [More CRTC glitching: HD6845 vs. MC6845](https://int10h.org/blog/2023/04/more-crtc-glitching-hd6845-vs-mc6845/):
  measurements of R7 rewrites on IBM CGA cards, plus variant notes
- Stardot forum, [6845 Quirks (and FPGA implementation)](https://stardot.org.uk/forums/viewtopic.php?f=3&t=22008):
  BBC Micro findings on frame-end latching, small R0 values, R1/R6 edge
  cases; related tests in [tom-seddon/6845-tests](https://github.com/tom-seddon/6845-tests)
  and [beebjit display tests](https://github.com/scarybeasts/beebjit/tree/master/test/display)
- Longshot / Logon System, *The Amstrad CPC CRTC Compendium* (v1.8, April
  2024, [PDF](https://www.cpcwiki.eu/imgs/4/4a/ACCC1.8-EN.pdf); v1.3, November
  2022, [archived PDF](https://web.archive.org/web/20230220193942/http://logonsystem.fr/down/ACCC1.3-EN.pdf)):
  measured per-type CRTC behavior, with the MC6845 as type 2. Chapters 10-21
  cover counters, sync, display enable, and register reads. v1.5 is
  [also archived](https://web.archive.org/web/20230531002502/http://logonsystem.fr/down/ACCC1.5-EN.pdf),
  but the archived copy is truncated.
- Grim, [The Mighty CRTC 6845](https://cpcrulez.fr/coding_grimware-the_mighty_crtc_6845.htm):
  Amstrad CPC CRTC types 0-4, register readability, MA reload, VSYNC width
- Western Digital FD1793 datasheet for generic floppy-controller commands,
  timing, and status semantics
- SN74LS123 datasheets for the pulse-width factor K:
  [Motorola/ON Semi](https://zh.datasheetq.com/pdf-html/116847/Motorola/2page/SN74LS123.html)
  (0.45) and an [older sheet](https://ee6131b.mit.edu/document/74ls123.pdf)
  (about 0.37)
- Original TVC hardware manuals and schematics for electrical details and
  expansion signals

This reference should be updated when a TVC-specific behavior is verified or
corrected. Generic component material should remain in the component manuals.
