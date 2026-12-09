; tvc3ch_adsr.inc: three-channel square-wave music player with volume decay.
;
; Ported to rtvc-asm from 3ch_adsr.dt80asm in "Tobbcsatornas hanggeneralo
; programcsomag VIDEOTON TV COMPUTER-re jatekfejlesztoknek", release 1.0
; (2024-02-21), by Bela Szalontai (Fast & Force). The player code is his; the
; port changes only the syntax, takes the song address and speed as
; parameters, places the note table with DS instead of a fixed ORG, adds
; profiling hooks, and runs a tick that comes due while the previous one is
; still running after it instead of nested inside it (TICK_PENDING). The
; original nests such ticks; that happens several times a second and runs
; the stack away when anything makes the interrupt longer. Port 06H writes
; keep the video mode from the firmware's mirror and bit 7 set; the original
; wrote OR 1, which forced 4-colour mode and started a printer strobe on
; every sample. The decay and song work runs every 28th interrupt instead of
; every 6th, with a 16-bit tempo fraction. Songs are packed per channel
; (blocks, order lists, WAIT codes) by rtvc-mus3 instead of three bytes per
; row.
;
; Copyright (c) 2023-2024 Bela Szalontai (Fast & Force)
;
; Permission is hereby granted, free of charge, to any person obtaining a copy
; of this software and associated documentation files (the "Software"), to deal
; in the Software without restriction, including without limitation the rights
; to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
; copies of the Software, and to permit persons to whom the Software is
; furnished to do so, subject to the following conditions:
;
; The above copyright notice and this permission notice shall be included in
; all copies or substantial portions of the Software.
;
; THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
; IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
; FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
; AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
; LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
; OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
; SOFTWARE.
;
; Usage (INCLUDE "tvc3ch_adsr.inc": built into rtvc-asm and the IDE):
;
;       DI
;       LD HL,SONG                      ; packed song (INCMUS or rtvc-mus3)
;       LD BC,SONG_BPM*MUS3_STEP_KBPM/1000 ; tempo: BPM 1-3000
;       CALL MUS3_START                 ; hooks 0038H, enables interrupts
;       ...
;       CALL MUS3_STOP                  ; silence, restore the interrupt
;
; Songs are written as rows of three channel codes: a note (C1-C8, with CISZ,
; DISZ, FISZ, GISZ, AISZ sharps), SKIP (keep playing), MUTE, FRQINCxx or
; FRQDECxx (bend the playing note). ADSRxx before a note sets that channel's
; decay length. DB LOOP ends the song. BPM 500 is one row per 20 ms, the rate
; of the SID conversions. INCMUS "song.mus" packs a .mus song (engine=3ch_adsr)
; and defines SONG_BPM from its speed. rtvc-mus3 packs a row file:
;
;       cargo run --bin rtvc-mus3 -- song.txt -o song.inc --label SONG
;
; Packed, each channel is an order list of block indices (ending in
; MUS3_END), a table of block addresses, and blocks of codes ending in
; MUS3_END, where MUS3_WAIT+n holds the channel for n rows. SONG is
; DW order1,table1,order2,table2,order3,table3. The channels restart their
; order lists together at the end.
;
; Define four macros before the INCLUDE; leave them empty for no profiling.
; The sound interrupt leaves only about 75 T of each 368 T period free, and
; the decay and song work must fit in those gaps, so keep hooks short
; (one border write, 18 T, is fine; 36 T per interrupt starves the work):
;
;       MACRO MUS3_IRQ_ENTER            ; interrupt entry; may change A
;       ENDM
;       MACRO MUS3_IRQ_LEAVE            ; sound-only exit; may change A, not F
;       ENDM                            ; (MUS3_LEAVE_HOOK labels it)
;       MACRO MUS3_TICK_ENTER           ; every 28th interrupt: decay and rows,
;       ENDM                            ; may change A and F
;       MACRO MUS3_TICK_LEAVE           ; end of that work; may change A, F
;       ENDM
;
; tvc3ch-adsr-demo.asm uses them to colour the border.
;
; While it plays: the timer interrupt runs at about 8492 Hz and takes about
; 77% of the CPU (Dune Buggy, measured in rtvc). The main program must not use IX, IY or the alternate
; registers, must not call the ROM or RST 38H, must keep interrupts enabled,
; and reads the keyboard through the ports. The CRTC cursor interrupt is
; off, so the firmware's 50 Hz tick (keyboard scan, TIME) stops.

;******************************************************************
; INTERRUPT HANDLER
; Execution time: 280 cycle
; Interrupt Frequency: ~ 8491.847826086956 Hz
; CPU load by sound generator: ~ 77%
;
; EXX IX = channel 1 phase accumulator
; EXX IY = channel 2 phase accumulator
; EXX HL = channel 3 phase accumulator
;
; EXX BC = local variable for calculation
; EXX DE = local variable for mixing
;******************************************************************
MUS3_IRQ:
IT_HANDLER:             ex      af,af'
                        exx
                        out     (7),a                   ; ack interrupt
                        MUS3_IRQ_ENTER                  ; profiling hook

; alter phase accumulator counter for channel 1
PAC1:                   ld      BC,$0000
                        add     IX,BC                   ; IX = IX + phase accumulator freq const

; alter phase accumulator counter for channel 2
PAC2:                   ld      BC,$0000
                        add     IY,BC                   ; IY = IY + phase accumulator freq const

; alter phase accumulator counter for channel 3
PAC3:                   ld      BC,$0000
                        add     HL,BC                   ; HL = HL + phase accumulator freq const

; set mixed value for channel 1 based on pac1 msb
                        ld      C,80h
                        ld      A,IXH
                        cp      C                       ; check highest bit of PAC1
                        sbc     A,A
CH1_VOLUME:             and     MASTER_VOLUME_CH1       ; $1C for 2 ch, $14 for 3 ch (can be: $14,$10,$0C,$08,$04,$00)

                        ld      B,A                     ; STORE CH1

; set mixed value for channel 2 based on pac2 msb
                        ld      A,IYH
                        cp      C                       ; check highest bit of PAC2
                        sbc     A,A
CH2_VOLUME:             and     MASTER_VOLUME_CH2
                        add     A,B                     ; MIX CH1 + CH2
                        ld      B,A                     ; STORE CH1 + CH2

; set mixed value for channel 3 based on pac3 msb
                        ld      A,H
                        cp      C                       ; check highest bit of PAC3
                        sbc     A,A
CH3_VOLUME:             and     MASTER_VOLUME_CH3
                        add     A,B                     ; MIX CH1 + CH2 + CH3

PORT6_BITS:             or      81h                     ; rtvc port: video mode bits and printer strobe idle (bit 7), set by MUS3_START
                        out     (6),A                   ; write to sound port

DURATION_COUNTER:       ld      A,DURATION_IRQ_CONST    ; 06h -> 1 ms, 55h -> 10 ms
                        dec     A
                        ld      (DURATION_COUNTER+1),A
                        jr      Z,MUSIC_PROCESSOR       ; music processor is part of interrupt

MUS3_LEAVE_HOOK:        MUS3_IRQ_LEAVE                  ; profiling hook
                        exx
                        ex      AF,af'
                        ei
                        ret

;------------------------------------------------------------------
MUSIC_PROCESSOR:        ld      A,DURATION_IRQ_CONST    ; reset duration counter (06h -> 1 ms, 55h -> 10 ms)
                        ld      (DURATION_COUNTER+1),A
; rtvc port: the work below runs between sound interrupts and can take
; longer than the interrupts until the next tick. A tick that comes due
; while one is running only counts itself; the running tick repeats until
; the count is done (END_INT), so no tick nests and none is lost.
TICK_PENDING:           ld      A,0                     ; ticks due, including the running one
                        inc     A
                        ld      (TICK_PENDING+1),A
                        dec     A
                        jr      NZ,MUS3_LEAVE_HOOK      ; a tick is running: it will do this one
;------------------------------------------------------------------
                        exx
                        ex      AF,af'
                        ei                              ; interrupt is enabled but not finished. running on (the next interrupt) is not a problem
                        push    AF                      ; running in the interrupt -> normal registers are need to be saved
                        push    BC
                        push    DE
                        push    HL
TICK_BODY:              MUS3_TICK_ENTER                 ; profiling hook

; Handling ADSR for channels (only volume release)
CH1_VOL_RELEASE_CNT:    ld      bc,0
                        dec     bc
                        ld      (CH1_VOL_RELEASE_CNT+1),bc
                        ld      a,b
                        or      c
                        jr      nz,CH2_VOL_RELEASE_CNT
CH1_VOL_RELEASE:        ld      bc,0                    ; reset counter
                        ld      (CH1_VOL_RELEASE_CNT+1),bc
                        ld      a,(CH1_VOLUME+1)
                        sub     4                       ; decrease volume from 14h to 00h in 5 steps
                        jr      c,CH2_VOL_RELEASE_CNT
                        ld      (CH1_VOLUME+1),a

CH2_VOL_RELEASE_CNT:    ld      bc,0
                        dec     bc
                        ld      (CH2_VOL_RELEASE_CNT+1),bc
                        ld      a,b
                        or      c
                        jr      nz,CH3_VOL_RELEASE_CNT
CH2_VOL_RELEASE:        ld      bc,0                    ; reset counter
                        ld      (CH2_VOL_RELEASE_CNT+1),bc
                        ld      a,(CH2_VOLUME+1)
                        sub     4                       ; decrease volume from 14h to 00h in 5 steps
                        jr      c,CH3_VOL_RELEASE_CNT
                        ld      (CH2_VOLUME+1),a

CH3_VOL_RELEASE_CNT:    ld      bc,0
                        dec     bc
                        ld      (CH3_VOL_RELEASE_CNT+1),bc
                        ld      a,b
                        or      c
                        jr      nz,BPM_COUNTER
CH3_VOL_RELEASE:        ld      bc,0                    ; reset counter
                        ld      (CH3_VOL_RELEASE_CNT+1),bc
                        ld      a,(CH3_VOLUME+1)
                        sub     4                       ; decrease volume from 14h to 00h in 5 steps
                        jr      c,BPM_COUNTER
                        ld      (CH3_VOLUME+1),a

; process BPM counter (rtvc port: a 16-bit fraction, a row on each carry)
BPM_COUNTER:            ld      hl,0
BPM_STEP:               ld      bc,0
                        add     hl,bc
                        ld      (BPM_COUNTER+1),hl
                        jp      NC,END_INT

; parse record (rtvc port: each channel reads its own packed stream)
                        ld      d,HIGH(SOUND_TABLE)     ; high address of sound frequency constant lookup table
MP_CH1:                 call    CH1_FETCH               ; next code of channel 1
; check control codes for channel 1
MP_SKIP:                cp      SKIP
                        jr      z,MP_CH2                ; SKIP -> skip channel 1
                        cp      FRQINC00
                        jr      c,MP_CH1_NEXT1
                        cp      FRQINC0F + 1
                        jr      nc,MP_CH1_NEXT1
; INCFREQ0x -> increment frequency
                        sub     FRQINC00                ; A = freq delta / 16
                        rlca
                        push    hl
                        ld      hl,(PAC1+1)
                        ld      b,0
                        ld      c,a
                        add     hl,bc
                        ld      (PAC1+1),hl
                        pop     hl
                        jr      MP_CH2
MP_CH1_NEXT1:           cp      FRQDEC00
                        jr      c,MP_CH1_NEXT2
                        cp      FRQDEC0F + 1
                        jr      nc,MP_CH1_NEXT2
; DECFREQ0x -> decrement frequency
                        sub     FRQDEC00                ; A = freq delta / 16
                        rlca
                        push    hl
                        ld      hl,(PAC1+1)
                        ld      b,0
                        ld      c,a
                        or      a                       ; clear CY
                        sbc     hl,bc
                        ld      (PAC1+1),hl
                        pop     hl
                        jr      MP_CH2
MP_CH1_NEXT2:           call    CHECK_RELEASE_CONTROL
                        jr      nz,MP_CH1_NEXT3
                        ld      (CH1_VOL_RELEASE+1),bc
                        jr      MP_CH1
; handle normal musical note on CH1
MP_CH1_NEXT3:           ld      e,a
                        sla     e                       ; low address of sound frequency constant lookup table = control code * 2
                        ld      a,(de)                  ; load frequ constant for CH1
                        inc     de
                        ld      c,a
                        ld      a,(de)
                        ld      b,a
                        ld      (PAC1+1),BC             ; put into CH1 freq constant in irq handler
                        ld      a,MASTER_VOLUME_CH1     ; new sound -> new volume
                        ld      (CH1_VOLUME+1),a
                        ld      bc,(CH1_VOL_RELEASE+1)
                        ld      (CH1_VOL_RELEASE_CNT+1),bc

MP_CH2:                 call    CH2_FETCH
; check control codes for channel 2
                        cp      SKIP
                        jr      z,MP_CH3                ; SKIP -> skip channel 2
                        cp      FRQINC00
                        jr      c,MP_CH2_NEXT1
                        cp      FRQINC0F + 1
                        jr      nc,MP_CH2_NEXT1
; INCFREQ0x -> increment frequency
                        sub     FRQINC00                ; A = freq delta / 16
                        rlca
                        push    hl
                        ld      hl,(PAC2+1)
                        ld      b,0
                        ld      c,a
                        add     hl,bc
                        ld      (PAC2+1),hl
                        pop     hl
                        jr      MP_CH3
MP_CH2_NEXT1:           cp      FRQDEC00
                        jr      c,MP_CH2_NEXT2
                        cp      FRQDEC0F + 1
                        jr      nc,MP_CH2_NEXT2
; DECFREQ0x -> decrement frequency
                        sub     FRQDEC00                ; A = freq delta / 16
                        rlca
                        push    hl
                        ld      hl,(PAC2+1)
                        ld      b,0
                        ld      c,a
                        or      a                       ; clear CY
                        sbc     hl,bc
                        ld      (PAC2+1),hl
                        pop     hl
                        jr      MP_CH3
MP_CH2_NEXT2:           call    CHECK_RELEASE_CONTROL
                        jr      nz,MP_CH2_NEXT3
                        ld      (CH2_VOL_RELEASE+1),bc
                        jr      MP_CH2
; handle normal musical note on CH2
MP_CH2_NEXT3:           ld      e,a
                        sla     e                       ; low address of sound frequency constant lookup table
                        ld      a,(de)                  ; load frequ constant for CH2
                        inc     de
                        ld      c,a
                        ld      a,(de)
                        ld      b,a
                        ld      (PAC2+1),BC             ; put into CH2 freq constant in irq handler
                        ld      a,MASTER_VOLUME_CH2     ; new sound -> new volume
                        ld      (CH2_VOLUME+1),a
                        ld      bc,(CH2_VOL_RELEASE+1)
                        ld      (CH2_VOL_RELEASE_CNT+1),bc

MP_CH3:                 call    CH3_FETCH
; check control codes for channel 3
                        cp      SKIP
                        jr      z,MP_END                ; SKIP -> skip channel 3
                        cp      FRQINC00
                        jr      c,MP_CH3_NEXT1
                        cp      FRQINC0F + 1
                        jr      nc,MP_CH3_NEXT1
; INCFREQ0x -> increment frequency
                        sub     FRQINC00                ; A = freq delta / 16
                        rlca
                        push    hl
                        ld      hl,(PAC3+1)
                        ld      b,0
                        ld      c,a
                        add     hl,bc
                        ld      (PAC3+1),hl
                        pop     hl
                        jr      MP_END
MP_CH3_NEXT1:           cp      FRQDEC00
                        jr      c,MP_CH3_NEXT2
                        cp      FRQDEC0F + 1
                        jr      nc,MP_CH3_NEXT2
; DECFREQ0x -> decrement frequency
                        sub     FRQDEC00                ; A = freq delta / 16
                        rlca
                        push    hl
                        ld      hl,(PAC3+1)
                        ld      b,0
                        ld      c,a
                        or      a                       ; clear CY
                        sbc     hl,bc
                        ld      (PAC3+1),hl
                        pop     hl
                        jr      MP_END
MP_CH3_NEXT2:           call    CHECK_RELEASE_CONTROL
                        jr      nz,MP_CH3_NEXT3
                        ld      (CH3_VOL_RELEASE+1),bc
                        jr      MP_CH3
; handle normal musical note on CH3
MP_CH3_NEXT3:           ld      e,a
                        sla     e                       ; low address of sound frequency constant lookup table
                        ld      a,(de)                  ; load frequ constant for CH3
                        inc     de
                        ld      c,a
                        ld      a,(de)
                        ld      b,a
                        ld      (PAC3+1),BC             ; put into CH3 freq constant in irq handler
                        ld      a,MASTER_VOLUME_CH3     ; new sound -> new volume
                        ld      (CH3_VOLUME+1),a
                        ld      bc,(CH3_VOL_RELEASE+1)
                        ld      (CH3_VOL_RELEASE_CNT+1),bc

MP_END:
END_INT:                MUS3_TICK_LEAVE                 ; profiling hook
                        di                              ; rtvc port: no new tick until RET
                        ld      A,(TICK_PENDING+1)
                        dec     A
                        ld      (TICK_PENDING+1),A
                        jr      Z,TICK_DONE
                        ei                              ; another tick came due meanwhile
                        jp      TICK_BODY
TICK_DONE:              pop     HL
                        pop     DE
                        pop     BC
                        pop     AF
                        ei                              ; takes effect after the RET
                        ret
;------------------------------------------------------------------
; rtvc port: packed song streams (built by rtvc-mus3). A = the channel's
; code for this row, SKIP while a WAIT holds; keeps D.

CH1_FETCH:
CH1_WAIT:               ld      a,0                     ; rows a WAIT still holds
                        or      a
                        jr      z,CH1_PTR
                        dec     a
                        ld      (CH1_WAIT+1),a
                        xor     a                       ; SKIP
                        ret
CH1_PTR:                ld      hl,0                    ; next code in the block
CH1_READ:               ld      a,(hl)
                        inc     hl
                        cp      MUS3_END
                        jr      z,CH1_ORDER
                        ld      (CH1_PTR+1),hl
                        cp      MUS3_WAIT+1
                        ret     c                       ; a channel code
                        sub     MUS3_WAIT+1             ; WAIT n: this row and n-1 more
                        ld      (CH1_WAIT+1),a
                        xor     a
                        ret
CH1_ORDER:              ld      hl,0                    ; next order list entry
                        ld      a,(hl)
                        inc     hl
                        cp      MUS3_END
                        jr      nz,CH1_BLOCK
CH1_ORDER_START:        ld      hl,0                    ; end of the order list: start again
                        ld      a,(hl)
                        inc     hl
CH1_BLOCK:              ld      (CH1_ORDER+1),hl
                        ld      l,a                     ; HL = block table + 2 * index
                        ld      h,0
                        add     hl,hl
CH1_TABLE:              ld      bc,0
                        add     hl,bc
                        ld      a,(hl)
                        inc     hl
                        ld      h,(hl)
                        ld      l,a
                        jr      CH1_READ

CH2_FETCH:
CH2_WAIT:               ld      a,0                     ; rows a WAIT still holds
                        or      a
                        jr      z,CH2_PTR
                        dec     a
                        ld      (CH2_WAIT+1),a
                        xor     a                       ; SKIP
                        ret
CH2_PTR:                ld      hl,0                    ; next code in the block
CH2_READ:               ld      a,(hl)
                        inc     hl
                        cp      MUS3_END
                        jr      z,CH2_ORDER
                        ld      (CH2_PTR+1),hl
                        cp      MUS3_WAIT+1
                        ret     c                       ; a channel code
                        sub     MUS3_WAIT+1             ; WAIT n: this row and n-1 more
                        ld      (CH2_WAIT+1),a
                        xor     a
                        ret
CH2_ORDER:              ld      hl,0                    ; next order list entry
                        ld      a,(hl)
                        inc     hl
                        cp      MUS3_END
                        jr      nz,CH2_BLOCK
CH2_ORDER_START:        ld      hl,0                    ; end of the order list: start again
                        ld      a,(hl)
                        inc     hl
CH2_BLOCK:              ld      (CH2_ORDER+1),hl
                        ld      l,a                     ; HL = block table + 2 * index
                        ld      h,0
                        add     hl,hl
CH2_TABLE:              ld      bc,0
                        add     hl,bc
                        ld      a,(hl)
                        inc     hl
                        ld      h,(hl)
                        ld      l,a
                        jr      CH2_READ

CH3_FETCH:
CH3_WAIT:               ld      a,0                     ; rows a WAIT still holds
                        or      a
                        jr      z,CH3_PTR
                        dec     a
                        ld      (CH3_WAIT+1),a
                        xor     a                       ; SKIP
                        ret
CH3_PTR:                ld      hl,0                    ; next code in the block
CH3_READ:               ld      a,(hl)
                        inc     hl
                        cp      MUS3_END
                        jr      z,CH3_ORDER
                        ld      (CH3_PTR+1),hl
                        cp      MUS3_WAIT+1
                        ret     c                       ; a channel code
                        sub     MUS3_WAIT+1             ; WAIT n: this row and n-1 more
                        ld      (CH3_WAIT+1),a
                        xor     a
                        ret
CH3_ORDER:              ld      hl,0                    ; next order list entry
                        ld      a,(hl)
                        inc     hl
                        cp      MUS3_END
                        jr      nz,CH3_BLOCK
CH3_ORDER_START:        ld      hl,0                    ; end of the order list: start again
                        ld      a,(hl)
                        inc     hl
CH3_BLOCK:              ld      (CH3_ORDER+1),hl
                        ld      l,a                     ; HL = block table + 2 * index
                        ld      h,0
                        add     hl,hl
CH3_TABLE:              ld      bc,0
                        add     hl,bc
                        ld      a,(hl)
                        inc     hl
                        ld      h,(hl)
                        ld      l,a
                        jr      CH3_READ

MUS3_END_BYTE:          db      MUS3_END

;------------------------------------------------------------------
; check and set release control code
; INPUT:        A = control code to be look up
; OUTPUT:       BC = VOL RELEASE COUNTER if RELEASE00..RELEASE0F code is found
;               Z = 1 if found
;------------------------------------------------------------------
CHECK_RELEASE_CONTROL:  cp      ADSR00
                        jr      nz,MP_CH1_NEXT21
                        ld      bc,MAX(1,(2*6+DURATION_IRQ_CONST/2)/DURATION_IRQ_CONST) ; ~ 7ms originally
                        ret
MP_CH1_NEXT21:          cp      ADSR01
                        jr      nz,MP_CH1_NEXT22
                        ld      bc,MAX(1,(7*6+DURATION_IRQ_CONST/2)/DURATION_IRQ_CONST) ; ~ 24ms originally
                        ret
MP_CH1_NEXT22:          cp      ADSR02
                        jr      nz,MP_CH1_NEXT23
                        ld      bc,MAX(1,(14*6+DURATION_IRQ_CONST/2)/DURATION_IRQ_CONST) ; ~ 49ms originally
                        ret
MP_CH1_NEXT23:          cp      ADSR03
                        jr      nz,MP_CH1_NEXT24
                        ld      bc,MAX(1,(21*6+DURATION_IRQ_CONST/2)/DURATION_IRQ_CONST) ; ~ 74ms originally
                        ret
MP_CH1_NEXT24:          cp      ADSR04
                        jr      nz,MP_CH1_NEXT25
                        ld      bc,MAX(1,(33*6+DURATION_IRQ_CONST/2)/DURATION_IRQ_CONST) ; ~ 116ms originally
                        ret
MP_CH1_NEXT25:          cp      ADSR05
                        jr      nz,MP_CH1_NEXT26
                        ld      bc,MAX(1,(48*6+DURATION_IRQ_CONST/2)/DURATION_IRQ_CONST) ; ~ 169ms originally
                        ret
MP_CH1_NEXT26:          cp      ADSR06
                        jr      nz,MP_CH1_NEXT27
                        ld      bc,MAX(1,(58*6+DURATION_IRQ_CONST/2)/DURATION_IRQ_CONST) ; ~ 204ms originally
                        ret
MP_CH1_NEXT27:          cp      ADSR07
                        jr      nz,MP_CH1_NEXT28
                        ld      bc,MAX(1,(68*6+DURATION_IRQ_CONST/2)/DURATION_IRQ_CONST) ; ~ 240ms originally
                        ret
MP_CH1_NEXT28:          cp      ADSR08
                        jr      nz,MP_CH1_NEXT29
                        ld      bc,MAX(1,(85*6+DURATION_IRQ_CONST/2)/DURATION_IRQ_CONST) ; ~ 300ms originally
                        ret
MP_CH1_NEXT29:          cp      ADSR09
                        jr      nz,MP_CH1_NEXT2A
                        ld      bc,MAX(1,(213*6+DURATION_IRQ_CONST/2)/DURATION_IRQ_CONST) ; ~ 752ms originally
                        ret
MP_CH1_NEXT2A:          cp      ADSR0A
                        jr      nz,MP_CH1_NEXT2B
                        ld      bc,MAX(1,(425*6+DURATION_IRQ_CONST/2)/DURATION_IRQ_CONST) ; ~ 1501ms originally
                        ret
MP_CH1_NEXT2B:          cp      ADSR0B
                        jr      nz,MP_CH1_NEXT2C
                        ld      bc,MAX(1,(680*6+DURATION_IRQ_CONST/2)/DURATION_IRQ_CONST) ; ~ 2402ms originally
                        ret
MP_CH1_NEXT2C:          cp      ADSR0C
                        jr      nz,MP_CH1_NEXT2D
                        ld      bc,MAX(1,(850*6+DURATION_IRQ_CONST/2)/DURATION_IRQ_CONST) ; ~ 3002ms originally
                        ret
MP_CH1_NEXT2D:          cp      ADSR0D
                        jr      nz,MP_CH1_NEXT2E
                        ld      bc,MAX(1,(2548*6+DURATION_IRQ_CONST/2)/DURATION_IRQ_CONST) ; ~ 9001ms originally
                        ret
MP_CH1_NEXT2E:          cp      ADSR0E
                        jr      nz,MP_CH1_NEXT2F
                        ld      bc,MAX(1,(4246*6+DURATION_IRQ_CONST/2)/DURATION_IRQ_CONST) ; ~ 15000ms originally
                        ret
MP_CH1_NEXT2F:          cp      ADSR0F
                        ret     nz
                        ld      bc,MAX(1,(6794*6+DURATION_IRQ_CONST/2)/DURATION_IRQ_CONST) ; ~ 24001ms originally
                        ret

;******************************************************************
; INIT MUSIC MIXER INTERRUPT HANDLER
; HL = packed song (rtvc-mus3 output), BC = tempo step (BPM*MUS3_STEP_KBPM/1000)
;******************************************************************
IT_HANDLER_1:           db      00h
IT_HANDLER_2:           dw      0000h

MUS3_START:
START_MUSIC_MIXER:      ld      (BPM_STEP+1),BC
                        ld      A,DURATION_IRQ_CONST
                        ld      (DURATION_COUNTER+1),A
                        ld      e,(hl)                  ; channel 1: order list, block table
                        inc     hl
                        ld      d,(hl)
                        inc     hl
                        ld      (CH1_ORDER+1),de
                        ld      (CH1_ORDER_START+1),de
                        ld      e,(hl)
                        inc     hl
                        ld      d,(hl)
                        inc     hl
                        ld      (CH1_TABLE+1),de
                        ld      e,(hl)                  ; channel 2: order list, block table
                        inc     hl
                        ld      d,(hl)
                        inc     hl
                        ld      (CH2_ORDER+1),de
                        ld      (CH2_ORDER_START+1),de
                        ld      e,(hl)
                        inc     hl
                        ld      d,(hl)
                        inc     hl
                        ld      (CH2_TABLE+1),de
                        ld      e,(hl)                  ; channel 3: order list, block table
                        inc     hl
                        ld      d,(hl)
                        inc     hl
                        ld      (CH3_ORDER+1),de
                        ld      (CH3_ORDER_START+1),de
                        ld      e,(hl)
                        inc     hl
                        ld      d,(hl)
                        inc     hl
                        ld      (CH3_TABLE+1),de
                        ld      HL,MUS3_END_BYTE        ; the first fetch starts each order list
                        ld      (CH1_PTR+1),HL
                        ld      (CH2_PTR+1),HL
                        ld      (CH3_PTR+1),HL
                        xor     A
                        ld      (CH1_WAIT+1),A
                        ld      (CH2_WAIT+1),A
                        ld      (CH3_WAIT+1),A
                        ld      HL,0
                        ld      (BPM_COUNTER+1),HL
                        ld      A,(PORT06_MIRROR)       ; rtvc port: keep the current video mode
                        and     03h
                        or      80h                     ; bit 7 set: no printer strobe
                        ld      (PORT6_BITS+1),A
                        ld      A,10                    ; disable CRTC CURSOR IT
                        out     (112),A
                        ld      A,35
                        out     (113),A
                        ld      A,$E9                   ; Sound IT counter divider LO
                        out     (4),A                   ; (4096 - 23 = 4073 = $0FE9)
                        ld      A,32+$0F                ; Sound IT enabled, sound is OFF + divider HI
                        out     (5),A                   ; IT frequency = Fsys / 16 / 23 = ~ 8491,847826 Hz
                        ld      A,(0038h)               ; SAVE IT HANDLER
                        ld      (IT_HANDLER_1),A
                        ld      HL,(0039h)
                        ld      (IT_HANDLER_2),HL
                        ld      A,0C3h                  ; @038h -> JP Address_of_IT_HANDLER
                        ld      (0038h),A
                        ld      HL,IT_HANDLER
                        ld      (0039H),HL
                        ei                              ; enable interrupt
                        ret

;******************************************************************
; RESTORE INTERRUPT HANDLER
;******************************************************************
MUS3_STOP:
STOP_MUSIC_MIXER:       di
                        ld      A,10                    ; restore the original interrupt
                        out     (112),A
                        ld      A,3
                        out     (113),A                 ; CURSOR IT enabled
                        xor     A
                        out     (4),A
                        out     (5),A                   ; Sound IT disabled, Sound is OFF
                        ld      A,(PORT06_MIRROR)       ; rtvc port: put back mode, amplitude, strobe
                        out     (6),A
                        ld      A,(IT_HANDLER_1)        ; RESTORE IT HANDLER
                        ld      (0038h),A
                        ld      HL,(IT_HANDLER_2)
                        ld      (0039h),HL
                        ei
                        ret

MASTER_VOLUME_CH1:      equ     $14                     ; can be: $14,$10,$0C,$08,$04,$00
MASTER_VOLUME_CH2:      equ     $14                     ; can be: $14,$10,$0C,$08,$04,$00
MASTER_VOLUME_CH3:      equ     $14                     ; can be: $14,$10,$0C,$08,$04,$00

PORT06_MIRROR:          equ     0B13h                   ; firmware's copy of port 06H (U0)

; rtvc port: the decay and song work runs every 28th interrupt (about
; 303 Hz) instead of every 6th (1415 Hz); it took about 22% of the CPU at the
; old rate. Decay lengths are scaled from the original counts (6 per
; DURATION_IRQ_CONST), so ADSR00 and ADSR01 land on 3.3 ms steps.
DURATION_IRQ_CONST:     equ     28
; Tempo: a 16-bit fraction of a row added every tick. MUS3_STEP_KBPM is the
; step for 1000 BPM, where BPM 500 is 50 rows a second (one per 20 ms, as in
; the original, which gave 50.5).
MUS3_STEP_KBPM:         equ     (65536*DURATION_IRQ_CONST*1000)/84918   ; 84918 = 10 x interrupt rate in Hz

; Freq divider table for musical sounds (address must be divisible by 256)
                        ds      (256 - ($ & 255)) & 255
SOUND_TABLE:            dw      0                       ; 0.00 Hz
                        dw      252                     ; 32.7 Hz
                        dw      267                     ; 34.65 Hz
                        dw      283                     ; 36.71 Hz
                        dw      300                     ; 38.89 Hz
                        dw      318                     ; 41.2 Hz
                        dw      337                     ; 43.65 Hz
                        dw      357                     ; 46.25 Hz
                        dw      378                     ; 49 Hz
                        dw      401                     ; 51.91 Hz
                        dw      424                     ; 55 Hz
                        dw      450                     ; 58.27 Hz
                        dw      476                     ; 61.74 Hz
                        dw      505                     ; 65.41 Hz
                        dw      535                     ; 69.3 Hz
                        dw      567                     ; 73.42 Hz
                        dw      600                     ; 77.78 Hz
                        dw      636                     ; 82.41 Hz
                        dw      674                     ; 87.31 Hz
                        dw      714                     ; 92.5 Hz
                        dw      756                     ; 98 Hz
                        dw      801                     ; 103.83 Hz
                        dw      849                     ; 110 Hz
                        dw      899                     ; 116.54 Hz
                        dw      953                     ; 123.47 Hz
                        dw      1010                    ; 130.81 Hz
                        dw      1070                    ; 138.59 Hz
                        dw      1133                    ; 146.83 Hz
                        dw      1201                    ; 155.56 Hz
                        dw      1272                    ; 164.81 Hz
                        dw      1348                    ; 174.61 Hz
                        dw      1428                    ; 185 Hz
                        dw      1513                    ; 196 Hz
                        dw      1603                    ; 207.65 Hz
                        dw      1698                    ; 220 Hz
                        dw      1799                    ; 233.08 Hz
                        dw      1906                    ; 246.94 Hz
                        dw      2019                    ; 261.63 Hz
                        dw      2139                    ; 277.18 Hz
                        dw      2266                    ; 293.66 Hz
                        dw      2401                    ; 311.13 Hz
                        dw      2544                    ; 329.63 Hz
                        dw      2695                    ; 349.23 Hz
                        dw      2855                    ; 369.99 Hz
                        dw      3025                    ; 392 Hz
                        dw      3205                    ; 415.3 Hz
                        dw      3396                    ; 440 Hz
                        dw      3598                    ; 466.16 Hz
                        dw      3812                    ; 493.88 Hz
                        dw      4038                    ; 523.25 Hz
                        dw      4278                    ; 554.37 Hz
                        dw      4533                    ; 587.33 Hz
                        dw      4802                    ; 622.25 Hz
                        dw      5088                    ; 659.25 Hz
                        dw      5390                    ; 698.46 Hz
                        dw      5711                    ; 739.99 Hz
                        dw      6050                    ; 783.99 Hz
                        dw      6410                    ; 830.61 Hz
                        dw      6791                    ; 880 Hz
                        dw      7195                    ; 932.33 Hz
                        dw      7623                    ; 987.77 Hz
                        dw      8076                    ; 1046.5 Hz
                        dw      8557                    ; 1108.73 Hz
                        dw      9065                    ; 1174.66 Hz
                        dw      9605                    ; 1244.51 Hz
                        dw      10176                   ; 1318.51 Hz
                        dw      10781                   ; 1396.91 Hz
                        dw      11422                   ; 1479.98 Hz
                        dw      12101                   ; 1567.98 Hz
                        dw      12820                   ; 1661.22 Hz
                        dw      13583                   ; 1760 Hz
                        dw      14391                   ; 1864.66 Hz
                        dw      15246                   ; 1975.53 Hz
                        dw      16153                   ; 2093 Hz
                        dw      17113                   ; 2217.46 Hz
                        dw      18131                   ; 2349.32 Hz
                        dw      19209                   ; 2489.02 Hz
                        dw      20351                   ; 2637.02 Hz
                        dw      21561                   ; 2793.83 Hz
                        dw      22844                   ; 2959.96 Hz
                        dw      24202                   ; 3135.96 Hz
                        dw      25641                   ; 3322.44 Hz
                        dw      27166                   ; 3520 Hz
                        dw      28781                   ; 3729.31 Hz
                        dw      30492                   ; 3951.07 Hz
                        dw      32306                   ; 4186.01 Hz
                        dw      0                       ; 0 Hz

; definition of music data record elements
; musical sounds C1-C8
C1:     equ 1
CISZ1:  equ 2
D1:     equ 3
DISZ1:  equ 4
E1:     equ 5
F1:     equ 6
FISZ1:  equ 7
G1:     equ 8
GISZ1:  equ 9
A1:     equ 10
AISZ1:  equ 11
B1:     equ 12

C2:     equ 13
CISZ2:  equ 14
D2:     equ 15
DISZ2:  equ 16
E2:     equ 17
F2:     equ 18
FISZ2:  equ 19
G2:     equ 20
GISZ2:  equ 21
A2:     equ 22
AISZ2:  equ 23
B2:     equ 24

C3:     equ 25
CISZ3:  equ 26
D3:     equ 27
DISZ3:  equ 28
E3:     equ 29
F3:     equ 30
FISZ3:  equ 31
G3:     equ 32
GISZ3:  equ 33
A3:     equ 34
AISZ3:  equ 35
B3:     equ 36

C4:     equ 37
CISZ4:  equ 38
D4:     equ 39
DISZ4:  equ 40
E4:     equ 41
F4:     equ 42
FISZ4:  equ 43
G4:     equ 44
GISZ4:  equ 45
A4:     equ 46
AISZ4:  equ 47
B4:     equ 48

C5:     equ 49
CISZ5:  equ 50
D5:     equ 51
DISZ5:  equ 52
E5:     equ 53
F5:     equ 54
FISZ5:  equ 55
G5:     equ 56
GISZ5:  equ 57
A5:     equ 58
AISZ5:  equ 59
B5:     equ 60

C6:     equ 61
CISZ6:  equ 62
D6:     equ 63
DISZ6:  equ 64
E6:     equ 65
F6:     equ 66
FISZ6:  equ 67
G6:     equ 68
GISZ6:  equ 69
A6:     equ 70
AISZ6:  equ 71
B6:     equ 72

C7:     equ 73
CISZ7:  equ 74
D7:     equ 75
DISZ7:  equ 76
E7:     equ 77
F7:     equ 78
FISZ7:  equ 79
G7:     equ 80
GISZ7:  equ 81
A7:     equ 82
AISZ7:  equ 83
B7:     equ 84

C8:     equ 85

; definition of control codes
MUTE:     equ 86                ; 0 Hz  channel is muted
SKIP:     equ 0                 ; channel is skipped (previous sound continues)
FRQINC00: equ 87                ; increase freq const by 256
FRQINC01: equ 88                ; increase freq const by 16
FRQINC02: equ 89                ; increase freq const by 32
FRQINC03: equ 90                ; increase freq const by 48
FRQINC04: equ 91                ; increase freq const by 64
FRQINC05: equ 92                ; increase freq const by 80
FRQINC06: equ 93                ; increase freq const by 96
FRQINC07: equ 94                ; increase freq const by 112
FRQINC08: equ 95                ; increase freq const by 128
FRQINC09: equ 96                ; increase freq const by 144
FRQINC0A: equ 97                ; increase freq const by 160
FRQINC0B: equ 98                ; increase freq const by 176
FRQINC0C: equ 99                ; increase freq const by 192
FRQINC0D: equ 100               ; increase freq const by 208
FRQINC0E: equ 101               ; increase freq const by 224
FRQINC0F: equ 102               ; increase freq const by 240
FRQDEC00: equ 103               ; decrease freq const by 256
FRQDEC01: equ 104               ; decrease freq const by 16
FRQDEC02: equ 105               ; decrease freq const by 32
FRQDEC03: equ 106               ; decrease freq const by 48
FRQDEC04: equ 107               ; decrease freq const by 64
FRQDEC05: equ 108               ; decrease freq const by 80
FRQDEC06: equ 109               ; decrease freq const by 96
FRQDEC07: equ 110               ; decrease freq const by 112
FRQDEC08: equ 111               ; decrease freq const by 128
FRQDEC09: equ 112               ; decrease freq const by 144
FRQDEC0A: equ 113               ; decrease freq const by 160
FRQDEC0B: equ 114               ; decrease freq const by 176
FRQDEC0C: equ 115               ; decrease freq const by 192
FRQDEC0D: equ 116               ; decrease freq const by 208
FRQDEC0E: equ 117               ; decrease freq const by 224
FRQDEC0F: equ 118               ; decrease freq const by 240
ADSR00:   equ 119               ; volume ADSR 0
ADSR01:   equ 120               ; volume ADSR 1
ADSR02:   equ 121               ; volume ADSR 2
ADSR03:   equ 122               ; volume ADSR 3
ADSR04:   equ 123               ; volume ADSR 4
ADSR05:   equ 124               ; volume ADSR 5
ADSR06:   equ 125               ; volume ADSR 6
ADSR07:   equ 126               ; volume ADSR 7
ADSR08:   equ 127               ; volume ADSR 8
ADSR09:   equ 128               ; volume ADSR 9
ADSR0A:   equ 129               ; volume ADSR 10
ADSR0B:   equ 130               ; volume ADSR 11
ADSR0C:   equ 131               ; volume ADSR 12
ADSR0D:   equ 132               ; volume ADSR 13
ADSR0E:   equ 133               ; volume ADSR 14
ADSR0F:   equ 134               ; volume ADSR 15

LOOP:     equ $ff               ; loop entire music (row format only; rtvc-mus3 input)
MUS3_WAIT: equ 134              ; rtvc port: MUS3_WAIT+n holds the channel for n rows (n = 1-120)
MUS3_END:  equ $ff              ; rtvc port: end of a block or an order list
