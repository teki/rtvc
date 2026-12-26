# HBA sheet 7 of 12: CRTC, sync and blanking monostables, border and interrupt flip-flops

Source: `hba/hba 07-12.TIF` (drawing 21-5109170002D), compared with `hba-2/hba-2 07-12.TIF`
(drawing 21-5119670001B). Naming as in [hba-01.md](hba-01.md).
Status: pins, component values and wiring read from enlarged tiles. The power connector and
decoupling capacitors on the same sheet are not transcribed.

## Parts

| Ref | Type | HBA-2 ref | Function |
| --- | --- | --- | --- |
| E14 | MC6845 (drawn as "6845") | D11 | CRTC |
| C10 | 74LS123 | J22 | 1: horizontal blanking, 2: HSYNC |
| B12 | 74LS123 (half) | H13 | VSYNC |
| C11 | 74LS02 | J21 | vertical blanking latch, NVRCL gate |
| D12 | 74LS02 (two gates) | C12 | composite sync, interrupt clock |
| D11 | 74LS04 (two gates) | C11 | CRTC E, NVSYNC |
| G15 | 74LS74 | D13 | 1: border/paper select, 2: interrupt request |
| F12 | 74LS32 (gate) | J18 | interrupt merge |
| E11 | 74LS00 (gate) | J16 | NINT driver |
| R23, C2 | 6.8k, 4.7n | R38, C6 | horizontal blanking width |
| R24, C3 | 10k, 1n | R37, C5 | HSYNC width |
| R22, C1 | 30k, 10n | R39, C7 | VSYNC width |

## Netlist (`REF.PIN NET`, HBA references)

```text
# CRTC
E14.1 GND  E14.20 +5V  E14.2 +5V  E14.25 GND      # /RESET tied high, /CS tied low
E14.33 D0(1,3,4,8,11)  E14.32 D1(1,3,4,8,11)  E14.31 D2(1,3,4,8,11)  E14.30 D3(1,3,4,8,11)
E14.29 D4(1,3,4,8,11)  E14.28 D5(1,3,4,8,11)  E14.27 D6(1,3,4,8,11)  E14.26 D7(1,3,4,8,11)
E14.21 NCCLK(2)  E14.22 NWR(1)  E14.24 A0(1)  E14.3 LPEN(11)
D11.9 NCRTC(6)  D11.8 CRTC_E  E14.23 CRTC_E
E14.4 MA0(8)  E14.5 MA1(8)  E14.6 MA2(8)  E14.7 MA3(8)  E14.8 MA4(8)  E14.9 MA5(8)
E14.10 MA6(8)  E14.11 MA7(8)  E14.12 MA8(8)  E14.13 MA9(8)  E14.14 MA10(8)  E14.15 MA11(8)
E14.16 nc  E14.17 nc                              # MA12, MA13
E14.38 RA0(8)  E14.37 RA1(8)  E14.36 nc  E14.35 nc  E14.34 nc
E14.39 HS  E14.40 VS  E14.19 CURSOR  E14.18 DE

# Horizontal blanking: triggered by the rising edge of HS
C10.1 GND  C10.2 HS  C10.3 +5V  C10.15 HB_RC  C10.14 GND  C10.4 nc  C10.13 HBLANK
R23 +5V HB_RC 6.8k
C2 HB_RC GND 4.7n

# HSYNC: triggered by the falling edge of HS
C10.9 HS  C10.10 +5V  C10.11 +5V  C10.7 HS_RC  C10.6 GND  C10.12 NHSYNC(11)  C10.5 HSYNC(9)
R24 +5V HS_RC 10k
C3 HS_RC GND 1n

# VSYNC: triggered by the rising edge of VS
B12.9 GND  B12.10 VS  B12.11 +5V  B12.7 VS_RC  B12.6 GND  B12.12 nc  B12.5 VSYNC
R22 +5V VS_RC 30k
C1 VS_RC GND 10n
D11.11 VSYNC  D11.10 NVSYNC(9)

# Composite sync
D12.6 HSYNC(9)  D12.5 VSYNC  D12.4 NCSYNC(9)

# Vertical blanking latch and NVRCL (drawn without the bar as VRCL)
C11.6 MA9(8)  C11.5 VB_N   C11.4 VBLANK
C11.3 VBLANK  C11.2 VSYNC  C11.1 VB_N
C11.12 HBLANK  C11.11 VBLANK  C11.13 NVRCL(9)     # clears video register A6

# Border/paper select
G15.2 DE  G15.3 DEB(2)  G15.1 +5V  G15.4 +5V  G15.6 WSE(9)  G15.5 BORDER(11)

# Interrupt request
D12.2 CURSOR  D12.3 NSDINT(5)  D12.1 INT_CLK
G15.11 INT_CLK  G15.12 +5V  G15.10 +5V  G15.13 NWR7(6)  G15.8 NCURINT(10)  G15.9 INT_Q
F12.9 INT_Q  F12.10 NEXPINT(10)  F12.8 INT_OR
E11.4 INT_OR  E11.5 INT_OR  E11.6 NINT(1,11)
```

## Function

```text
HBLANK = 74LS123 pulse from HS rising
HSYNC  = 74LS123 pulse from HS falling
VSYNC  = 74LS123 pulse from VS rising
NCSYNC = NOR(HSYNC, VSYNC)
VBLANK = NOR(MA9, VB_N),  VB_N = NOR(VBLANK, VSYNC)
NVRCL  = NOR(HBLANK, VBLANK)
```

| VSYNC | MA9 | VBLANK |
| --- | --- | --- |
| 1 | 0 | 1 (set) |
| any | 1 | 0 (MA9 wins) |
| 0 | 0 | keeps its state |

## Pulse widths

With `tw = K x R x C` for the 74LS123. Datasheets give K as about 0.37 (older) or 0.45
(Motorola/ON Semi), for C of 1000 pF and up. These are calculated widths, not measurements,
and part tolerances come on top.

| Pulse | R x C | K = 0.37 | K = 0.45 | In character clocks (0.64 us) |
| --- | ---: | ---: | ---: | ---: |
| HBLANK | 31.96 us | 11.8 us | 14.4 us | 18.5 - 22.5 |
| HSYNC | 10 us | 3.7 us | 4.5 us | 5.8 - 7.0 |
| VSYNC | 300 us | 111 us | 135 us | 173 - 211 (1.7 - 2.1 lines) |

## Findings

- HSYNC starts when raw HS **ends**. The low nibble of R3 therefore moves HSYNC, and with it
  the picture, relative to the start of blanking.
- The vertical blanking latch is set by the shaped VSYNC level, not by raw VS. MA9 is its only
  release: nothing else, including reset, clears it.
- The book's 25.26 us for horizontal blanking ([../../tvchardver.md](../../tvchardver.md), the
  description of unit 6 in figure 28) does not follow from these parts with either K. It is
  also longer than the 23.04 us outside paper on a firmware line, so it cannot be the width.
- G15 samples DE once per character, at the rising edge of DEB. DEB and NCCLK are the two
  outputs of one flip-flop (sheet 2), so this is also the falling edge of the CRTC clock.
- The interrupt flip-flop is clocked by NOR(CURSOR, sound interrupt), so it sets when the last
  active one of the two goes low. NWR7 clears it.

## HBA-2 differences

- Same monostable values, trigger inputs and latch. R38 (blanking) looks like 68k at low
  magnification, but the 600 dpi scan has a decimal point: 6.8k.
- CRTC `/RESET` and the G15 (D13) preset/clear inputs that HBA ties to +5V are on a reset net
  with pull-up R69 (1k). On HBA the CRTC has no hardware reset.
- LPEN has a 5.6k pull-up (R85) and an inverter before the CRTC strobe; HBA connects it directly.
- NVSYNC is also labelled for sheet 11.
