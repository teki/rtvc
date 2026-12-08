# HBA sheet 3 of 12: system ROMs, paging register, memory decode, opcode-fetch wait state

Source: `hba/hba 03-12.TIF` (drawing 21-5109170002C). Naming as in [hba-01.md](hba-01.md).
Status: pins read from tiles; wire routing in the decode block traced by eye and cross-checked
against the documented port `0x02` behaviour (see "Function"). `?` = not yet verified.

## Parts

| Ref | Type | Function |
| --- | --- | --- |
| D3 | 2732/2764/27128 (28-pin socket) | system ROM socket, jumper TB8 selects type |
| D4, D7 | 2732/2764 (28-pin socket) | system ROM sockets |
| D5, D6 | 2732 (24-pin) | system ROMs |
| C2 | 74LS175 | port `0x02` bits 4-7 |
| H1 | 74LS74 (half) | port `0x02` bit 3 |
| G10 | 74LS139 | 1: page-0 source decode, 2: page-3 source decode |
| F8 | 74LS139 | 1: page decode from A14/A15, 2: system ROM chip select |
| E8 | 74LS32 | NP2, NVRAM, NCART, NROM gating |
| G2 | 74LS08 | U3 select (NP3), CART select merge |
| G12 | 74LS08 | SYS ROM select merge |
| A4 | 74LS32 (gate) | NEXP gating |
| D11 | inverter/buffer gate | P0 (page 0 is U0, active high) |
| B1 | inverter | PHANTOM -> F8 enable |
| E11 | 74LS00 | wait-state logic |
| F5 | 74LS10 (3-in NAND) | slow-source request |
| E7 | 74LS109 | M1 wait flip-flop |
| R47 5.6k, R50 1k | pull-ups | FAST/SLOWEXP, E11.3 |
| TB1-TB4, TB8, TB9 | jumpers | ROM type / wait-source options |

## Netlist (`REF.PIN NET`)

```text
# Paging register (port 0x02 write strobe NWR2 comes from sheet 6)
H1.12 BD3(1)  H1.11 NWR2(6)  H1.13 NRESET(2)  H1.10 +5V  H1.8 PG_B3_N  H1.9 nc
C2.4 BD4(1)   C2.5 BD5(1)   C2.12 BD6(1)   C2.13 BD7(1)   C2.9 NWR2(6)   C2.1 NRESET(2)
C2.3 PG_B4_N   C2.7 PG_B5   C2.6 PG_B5_N   C2.10 PG_B6   C2.15 PG_B7
C2.2 nc  C2.11 nc  C2.14 nc

# Page decode from the buffered (latched) A14/A15
B1.3 NPHANTOM(10,11)  B1.4 F8_1G_N      # the drawing also labels this input net H7(10)
F8.1 F8_1G_N  F8.2 A14(1)  F8.3 A15(1)
F8.4 PAGE0_N  F8.5 NP1(1)  F8.6 PAGE2_N  F8.7 PAGE3_N
# ? PAGE0_N/PAGE3_N -> G10.1/G10.15 by routing; consistent with function, not traced pixel by pixel

# Page 0 source: 1A = /bit4, 1B = /bit3
G10.1 PAGE0_N  G10.2 PG_B4_N  G10.3 PG_B3_N
G10.4 P0_U3_N     # bits 4,3 = 11
G10.5 P0_CART_N   # bits 4,3 = 01
G10.6 P0_U0_N     # bits 4,3 = 10
G10.7 P0_SYS_N    # bits 4,3 = 00
# Page 3 source: 2A = bit6, 2B = bit7
G10.15 PAGE3_N  G10.14 PG_B6  G10.13 PG_B7
G10.12 P3_CART_N  # bits 7,6 = 00
G10.11 P3_SYS_N   # 01
G10.10 P3_U3_N    # 10
G10.9  P3_EXT_N   # 11

D11.13 P0_U0_N  D11.12 PP0(1)              # active-high "page 0 is U0"
G2.10 P0_U3_N   G2.9 P3_U3_N   G2.8 NP3(1,11)
G2.12 P0_CART_N G2.13 P3_CART_N G2.11 CART_SEL_N
E8.4 CART_SEL_N E8.5 NMREQ(1)  E8.6 NCART(11)
G12.9 P0_SYS_N  G12.10 P3_SYS_N G12.8 SYS_SEL_N
E8.9 SYS_SEL_N  E8.10 NMREQ(1) E8.8 NROM
A4.3 P3_EXT_N   A4.2 NMREQ(1)  A4.1 NEXP(10,11)
E8.2 PAGE2_N    E8.1 PG_B5_N   E8.3 NP2(1,11)     # page 2 = U2 when bit5 = 1
E8.13 PAGE2_N   E8.12 PG_B5    E8.11 NVRAM(2,8)   # page 2 = video RAM when bit5 = 0

# System ROM chip select: second half of F8, enabled by NROM, address from A12/A13 via jumpers
F8.15 NROM  F8.14 F8_2A?  F8.13 F8_2B?   # TB2/TB3/TB4 pick A12, A13 or +5V
F8.12 ROMCS0_N?  F8.11 ROMCS1_N?  F8.10 ROMCS2_N?  F8.9 ROMCS3_N?   # -> D3/D4/D7/D5/D6 /CE
# ROM /OE: direct NRD(1); NROM5(10) also selects a ROM ?

# Opcode-fetch wait state
E7.1 +5V  E7.5 +5V  E7.2 +5V   # /CLR, /PR, J
E7.3 NM1(1)  E7.4 PHI(2)  E7.7 E7_NQ  E7.6 nc
F5.9 FAST(11)  F5.10 NSLOWEXP(11)  F5.11 TB1_C  F5.8 SLOW_REQ
R47 FAST(11) +5V 5.6k
E11.1 ROMSEL_X  E11.2 ROMSEL_X  E11.3 E11_3      # ? ROMSEL_X is a system ROM chip select
R50 E11_3 +5V 1k
E11.12 E11_3  E11.13 E11_3  E11.11 E11_11
TB9 E11_11 NSLOWEXP(11)   # jumper: system ROM access requests the wait state
TB1 TB1_C E11_3?          # jumper: F5.11 to E11.3 (pos. 1) or +5V (pos. 2)
E11.9 E7_NQ?  E11.10 SLOW_REQ?  E11.8 NWAIT(1,11)
```

## Function (checked against info/tvc.md, port `0x02`)

```text
page select from latched A15,A14:  00 -> PAGE0_N, 01 -> NP1 (U1), 10 -> PAGE2_N, 11 -> PAGE3_N
page 0, bits 4,3:  00 SYS ROM | 01 CART | 10 U0 (PP0) | 11 U3 (NP3)     [HBA board]
page 2, bit 5:     0 video RAM (NVRAM) | 1 U2 (NP2)
page 3, bits 7,6:  00 CART | 01 SYS ROM | 10 U3 (NP3) | 11 EXT (NEXP)
NROM  = SYS_SEL_N  | NMREQ     (direct CPU MREQ)
NCART = CART_SEL_N | NMREQ
NEXP  = P3_EXT_N   | NMREQ
NWAIT = NAND(E7 /Q, slow request), E7 armed by /M1 and clocked by PHI
```

All of this matches the documented mapping, including page 0 `11` = U3 on the 32K board.

## Findings

- ROM, cartridge and EXT selects are qualified by the CPU's direct `/MREQ`, not `NBMREQ`.
  A slot bus master (DMA) therefore cannot read the system ROM, the cartridge or EXT card
  memory. RAM selects (`NP1`-`NP3`, `PP0`) are not qualified here; RAS/CAS come from `NBMREQ`
  on sheet 1.
- `NPHANTOM` disables the page decoder F8 (through B1), so a card pulling it low removes every
  on-board memory from the bus.
