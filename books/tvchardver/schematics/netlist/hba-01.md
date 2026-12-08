# HBA (32K/64K main board), sheet 1 of 12: CPU, bus buffers, A14/A15 latch, DRAM address mux, RAS/CAS

Source: `hba/hba 01-12.TIF` (drawing 21-5109170002C). HBA-1 (64K) positions in the
hardware book are given in brackets elsewhere; this sheet uses HBA positions.
Status: pilot transcription, read from 6 tiles at 600 dpi. Lines marked `?` are not yet verified.

## Net naming

- `CA0-CA15`, `CD0-CD7`, `NRD`, `NWR`, `NM1`, `NIORQ`, `NMREQ`, `NRFSH`: the CPU's direct pins
  (the drawing calls the data bus D0-D7 and uses no prefix for the address lines on the CPU side).
- `A0-A15`: buffered address bus (drawn as A0-A15 with sheet references 3,6,8,11).
- `BD0-BD7`, `NBRD`, `NBWR`, `NBM1`, `NBIORQ`, `NBMREQ`, `NBRFSH`, `NBRESET`, `BPHI`: buffered bus.
- `DMA` is active high: it is `NBUSAK` inverted by G14.
- `(n)` after a net: the sheet(s) the drawing says it continues on.
- Passives and jumpers: `R38 NETA NETB 220` joins two nets (one per line).

## Parts

| Ref | Type | Function |
| --- | --- | --- |
| E10 | Z80A | CPU |
| C1 | 74LS245 | data bus transceiver CD <-> BD |
| D2 | 74LS244 | address buffer A0-A7 |
| D1 | 74LS244 | address buffer A8-A15 (A14/A15 from E9) |
| F9 | 74LS244 | control buffer |
| E9 | 74LS75 | latch for A14/A15 (paging address), enabled by NBMREQ |
| F3 | 74LS20 (4-in NAND, LS) | "read from a direct-bus device" |
| F6 | 74LS32? (OR, LS) | C1 direction |
| G14 | 74LS00 gate (LS) | NBUSAK inverter -> DMA |
| D8, D9 | 74157 | DRAM row/column address mux -> DA0-DA7 |
| E12 | 74LS74 | CAS delay flip-flop |
| G11 | inverter (N) | MREQ -> RAS path |
| F11 | 3-in NAND? | P1/P2/P3 page-select gating of CAS |
| F12, D12 | OR (LS) | CAS / CAS64 gating |
| R41-R45 | 5.6k/1.8k/5.6k/5.6k/390 | pull-ups on NMI, WAIT, INT, BUSRQ, PHI |

## Netlist (`REF.PIN NET`)

```text
# CPU E10
E10.14 CD0   E10.15 CD1   E10.12 CD2   E10.8 CD3   E10.7 CD4   E10.9 CD5   E10.10 CD6   E10.13 CD7
E10.30 CA0   E10.31 CA1   E10.32 CA2   E10.33 CA3  E10.34 CA4  E10.35 CA5  E10.36 CA6   E10.37 CA7
E10.38 CA8   E10.39 CA9   E10.40 CA10  E10.1 CA11  E10.2 CA12  E10.3 CA13  E10.4 CA14   E10.5 CA15
E10.17 NNMI(11)  E10.24 NWAIT(3)  E10.16 NINT(7)  E10.25 NBUSRQ(11)  E10.6 PHI(2)
E10.23 NBUSAK  E10.21 NRD  E10.22 NWR  E10.27 NM1  E10.20 NIORQ  E10.19 NMREQ  E10.28 NRFSH  E10.26 NRESET(2)
E10.29 GND  E10.11 +5V
# direct strobes continue to: NRD(2,8,11) NWR(3,4,5,7,9) NM1(2,3) NIORQ(6) NMREQ(2,3)
# pull-ups to +5V
R43 NNMI +5V 5.6k
R44 NWAIT +5V 1.8k
R45 NINT +5V 5.6k
R41 NBUSRQ +5V 5.6k
R42 PHI +5V 390

# C1 74LS245: A side = BD (connector side), B side = CPU direct data
C1.2 BD0(3,11)  C1.3 BD1(3,11)  C1.4 BD2(3,11)  C1.5 BD3(3,11)  C1.6 BD4(3,11)  C1.7 BD5(3,11)  C1.8 BD6(3,11)  C1.9 BD7(3,11)
C1.18 CD0 C1.17 CD1 C1.16 CD2 C1.15 CD3 C1.14 CD4 C1.13 CD5 C1.12 CD6 C1.11 CD7
C1.19 DMA            # /G: transceiver off while DMA=1
C1.1 C1_DIR          # DIR: 1 = A->B (towards CPU)
# BD continues to (3,4,5,6,8,9,10,11)
F3.10 NROM(3)  F3.9 NROM5(10)  F3.12 NCART(3)  F3.13 NCRTC(6)  F3.8 DIRECT_RD
F6.1 C1_DIR  F6.2 DIRECT_RD?  F6.3 NRD?      # ? F6 inputs: one is NRD, one DIRECT_RD; +5V near pin 2 needs a closer look

# G14 (74LS00 gate 3): DMA = NOT NBUSAK
G14.10 NBUSAK  G14.9 +5V  G14.8 DMA

# F9 74LS244 control buffer, both halves enabled by DMA=0
F9.1 DMA  F9.19 DMA
F9.2 PHI     F9.18 BPHI(11)
F9.4 NRD     F9.16 NBRD(11)
F9.13 NWR    F9.7 NBWR(11)
F9.6 NM1     F9.14 NBM1(11)
F9.11 NIORQ  F9.9 NBIORQ(11)
F9.8 NMREQ   F9.12 NBMREQ(8,11)
F9.17 NRFSH  F9.3 NBRFSH(11)
F9.15 NRESET F9.5 NBRESET(11)

# D2 74LS244: A0-A7
D2.1 DMA  D2.19 DMA
D2.11 CA0  D2.9 A0(3,11)  D2.8 CA1  D2.12 A1(3,11)  D2.13 CA2  D2.7 A2(3,11)  D2.6 CA3  D2.14 A3(3,11)
D2.15 CA4  D2.5 A4(3,11)  D2.4 CA5  D2.16 A5(3,11)  D2.17 CA6  D2.3 A6(3,11)
D2.2 CA8? D2.18 A8?    # ? the A7/A8 wires cross between D1.2 and D2.2
# D1 74LS244: A8-A15
D1.1 DMA  D1.19 DMA
D1.2 CA7?  D1.18 A7?
D1.15 CA9  D1.5 A9(3,11)  D1.13 CA10 D1.7 A10(3,11)  D1.4 CA11 D1.16 A11(3,11)  D1.17 CA12 D1.3 A12(3,11)
D1.6 CA13  D1.14 A13(3,11)
D1.8 LA14  D1.12 A14(3,11)
D1.11 LA15 D1.9 A15(3,11)
# A0-A7 continue to (3,6,8,11); A8-A13 to (3,8,11)

# E9 74LS75: transparent latch for the paging bits
E9.6 CA14   E9.10 LA14   E9.11 nc
E9.7 CA15   E9.9 LA15    E9.8 nc
E9.4 NBMREQ             # EN3-4, wired to the F9 output, not to the CPU pin
E9.12 GND  E9.5 +5V

# D8/D9 74157: DRAM address mux, SEL = MUX(11), /ST = GND
D8.1 MUX  D9.1 MUX  D8.15 GND  D9.15 GND
D8.4 DA0'  D8.7 DA1'  D8.9 DA2'  D8.12 DA3'  D9.4 DA4'  D9.7 DA5'  D9.9 DA6'  D9.12 DA7'
R28 DA0' DA0(4) 33
R27 DA1' DA1(4) 33
R29 DA2' DA2(4) 33
R30 DA3' DA3(4) 33
R32 DA4' DA4(4) 33
R31 DA5' DA5(4) 33
R33 DA6' DA6(4) 33
R34 DA7' DA7(4) 33
# ? D8/D9 A/B inputs: which buffered address line goes to which input is not yet read at full resolution

# RAS/CAS
G11.1 NBMREQ   G11.2 MREQ_H       # inverter
G11.3 MREQ_H   G11.4 NRAS'        # inverter
R40 NRAS' NRAS(4)
E12.2 MREQ_H   E12.3 PHI?          # D, CK (? CK may be BPHI)
E12.1 NRFSH    E12.4 +5V           # /CLR = direct NRFSH: no CAS during refresh (RAS-only refresh)
E12.5 MUX(11)  E12.6 E12_NQ      # Q = delayed MREQ: switches D8/D9 from row to column address
R38 E12_NQ CAS_DLY 220   C4 CAS_DLY GND 100p
F12.4 NBMREQ   F12.5 CAS_DLY   F12.6 CAS_EN
F12.1 F11_OUT  F12.2 CAS_EN    F12.3 NCAS(4)
F11.13 NP1(3)  F11.1 NP2(3)  F11.2 NP3(3)  F11.12 F11_OUT
D12.11 TB7_C   D12.12 PP0(3)   D12.13 D12_OUT
TB7 TB7_C F11_OUT?   # jumper TB7: common to pin 2 (F11 output) or pin 1 (GND)
F12.12 D12_OUT F12.13 CAS_EN   F12.11 NCAS64(4)
```

## Findings from this sheet

- The paging bits A14/A15 on the buffered bus come from latch E9 through D1. During DMA
  (`DMA=1`), D1 is off, so a bus master on the slot drives the buffered A14/A15 that the page
  decoder on sheet 3 uses.
- RAS and the CAS timing are derived from the buffered `NBMREQ` and the always-running clock, so
  they would work with a slot bus master.
- But the DRAM data inputs and `/W` are on the CPU side (sheet 4: DI <- CD0-CD7, W <- NWR), behind
  C1, which is off during DMA. A slot card therefore cannot write user RAM by DMA. HBA-2
  (64K+, sheet 4) is wired the same way.
