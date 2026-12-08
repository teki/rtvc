# HBA sheet 11 of 12: expansion slots and cartridge connector (with HBA-2 differences)

Source: `hba/hba 11-12.TIF` (drawing 21-5109170000A); HBA-2: `hba-2/hba-2 11-11.TIF`
(21-5119670001B). Slots are CH1-CH4 (slot 0-3), sides A ("A oldal") and B ("B oldal").
Bussed rows connect all four slots; per-slot signals are listed separately.

Status: slot rows read from tiles. Cartridge wires were followed with
[tools/trace.py](../tools/trace.py) (all 22 on HBA; 11 on HBA-2, all agreeing with HBA).

## Expansion slot, bussed signals (HBA)

| Pin | Signal | Pin | Signal |
| --- | --- | --- | --- |
| A1 | GND | B1 | GND |
| A2 | +5V | B2 | +5V |
| A3 | +12V | B3 | +12V |
| A4 | -12V | B4 | -12V |
| A5 | -5V | B5 | -5V |
| A6 | NHSYNC(7) | B6 | - |
| A7 | NVSYNC(7) | B7 | 3M125(2) |
| A8 | BORDER(7) | B8 | - |
| A9 | - | B9 | LPEN(7) |
| A10 | MUX(1) | B10 | DEB(2) |
| A11 | A3 | B11 | 6M25(2) |
| A12 | EC3(9) | B12 | A1 |
| A13 | EC1(9) | B13 | EC0(9) |
| A14 | EC2(9) | B14 | NEXTC(9) |
| A15 | TX/RXCLK(5) | B15 | NPHANTOM(3) |
| A16 | SOUND(5,9) | B16 | **CD0** (direct CPU data) |
| A17-A23 | **CD1-CD7** (direct CPU data) | B17-B24 | BD0-BD7 |
| A24 | A15 | B25 | A14 |
| A25 | A5 | B26 | A8 |
| A26 | A12 | B27 | A7 |
| A27 | A6 | B28 | A9 |
| A28 | A11 | B29 | A4 |
| A29 | A10 | B30 | A13 |
| A30 | A2 | B31 | NVIDLSB(8) |
| A31 | A0 | B32 | NEXP(3) |
| A32 | NP3(3) | B33 | - |
| A33 | NBUSRQ(1) | B34 | NP2(3) |
| A34 | NSLOWEXP(3) | B35 | per slot: NCLRINTn(6) |
| A35 | NRESET(2) | B36 | per slot: IDAn(10) |
| A36 | NNMI(1) | B37 | per slot: INTn(10) |
| A37 | NWAIT(3) | B38 | per slot: IDBn(10) |
| A38 | NINT(7) | B39 | per slot: NEXPn(10) |
| A39 | per slot: NSLOTn(6) | B40 | NBM1(1) |
| A40 | NBIORQ(1) | B41 | NBRESET(1) |
| A41 | BPHI(1) | B42 | NBWR(1) |
| A42 | NBMREQ(1) | B43 | NBRD(1) |
| A43 | NBRFSH(1) | | |

Per-slot net names on the drawing: CH1 = `CLRINT`, `IDA0`, `INT0`, `IDB0`, `EXP1`(sic), `SLOT0`;
CH2 = `CLRINT`(sic), `IDA1`, `INT1`, `IDB1`, `EXP1`, `SLOT1`; CH3 = `CLRINT2`, `IDA2`, `INT2`,
`IDB2`, `EXP2`, `SLOT2`; CH4 = `CLRINT3`, `IDA3`, `INT3`, `IDB3`, `EXP3`, `SLOT3`.
HBA-2 numbers them `CLRINT0-3`, `EXP1-4`.

### HBA-2 (64K+) differences

- B5 (-5V), B16 and A17-A23 (direct data), A34 (`NSLOWEXP`) are not connected.
- B8 = `DMA` (= inverted `NBUSAK`, active high; see sheet 1).
- A38 `NINT` is referenced to sheet 11 instead of 7.

## Cartridge connector (2 x 25)

The drawing marks side B as "alul" (bottom) and A as "felül" (top), with pin 25 towards the
front of the machine ("gép eleje").

```text
B1-B8    GND
B9       -
B10-B17  +5V
B18-B22  -
B23      NCART(3)
B24      NRD (direct CPU, HBA) | NBRD (HBA-2)
B25      FAST(3) (HBA, wait request) | - (HBA-2)

A1  A3     A14 A5      (address lines are the buffered A0-A13)
A2  A1     A15 A8
A3  D7     A16 A12
A4  D0     A17 A7
A5  D1     A18 A6
A6  D2     A19 A9
A7  D3     A20 A11
A8  D4     A21 A4
A9  D5     A22 A10
A10 D6     A23 A13
A11 -      A24 A2
A12 -      A25 A0
A13 -
```

Data pins: HBA = direct CPU data CD0-CD7; HBA-2 = buffered BD0-BD7.

## Findings

- The HBA slots carry the CPU's direct data bus (B16, A17-A23) next to the buffered BD bus.
  The user-manual pinout (and the 64K+) leaves these pins unconnected, so a card must not rely
  on them.
- The cartridge is a plain 16 KiB ROM port: A0-A13, D0-D7, `/CART`, `/RD`, and on 32K/64K
  a `FAST` wait request. No write strobe, no I/O select, no `/MREQ`.
