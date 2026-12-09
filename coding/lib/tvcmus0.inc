; tvcmus0.inc: Tier 0 music and sound effect player for the TVC.
;
; One hardware tone channel, updated from the firmware's 50 Hz interrupt, so
; BASIC, the keyboard, TIME and ROM calls keep working while it plays. It
; costs about 1230 T per tick (2% of the CPU) with music and drums. Songs
; and effects are .mus files: INCMUS "song.mus" emits their data, or
; rtvc-mus writes it (cargo run --bin rtvc-mus -- song.mus -o song.inc).
;
; Two voices share the channel: the music voice, and an overlay voice for
; drums (from the song) and game effects. While the overlay plays it is what
; is heard; the music keeps its place underneath and is heard again when the
; overlay ends. An overlay replaces the one playing only if its priority is
; the same or higher.
;
; Usage (INCLUDE "tvcmus0.inc": built into rtvc-asm and the IDE):
;
;       LD HL,SONG              ; song header (the song's name)
;       CALL MUS0_START         ; hooks the interrupt, starts the music
;       ...
;       LD HL,SONG_I_BANG       ; any instrument of the file
;       CALL MUS0_SFX           ; play it once on the overlay voice
;       ...
;       CALL MUS0_MUSIC_OFF     ; music off; effects still play
;       CALL MUS0_STOP          ; silence and unhook
;
; The entry points keep all registers and leave interrupts enabled. MUS0_SFX hooks the interrupt too, so effects work
; without music.
;
; Rules while it is hooked:
; - Keep the firmware interrupt running: U0 in page 0 whenever interrupts
;   are enabled (as for any firmware interrupt). The player runs after the
;   firmware stub has mapped U0 U1 U2 SYS, so the player, songs and effects
;   can be anywhere in 0000H-BFFFH.
; - Do not use BASIC's SOUND or the ROM's TONE_SET, and call MUS0_STOP
;   before tape operations (they take over the interrupt).
; - The player writes ports 04H-06H every tick. It keeps the video mode and
;   printer bits of port 06H and the motor bits of port 05H from the
;   firmware's mirrors, and leaves the timer interrupt (port 05H bit 5) off.
;
; Data formats (what INCMUS and rtvc-mus write):
;
; Song header:  DB speed, speed2          ; ticks per row, alternating (groove)
;               DW instruments, order, loop, blocks
;   instruments: table of instrument addresses (index 0-31)
;   order:       block indices, then 0FFH; at the end, play goes on at loop
;                (an address inside the order list)
;   blocks:      table of block addresses
; Block codes, one row each unless noted:
;   00H         hold (the playing note goes on)
;   01H-7FH     a note (MIDI number, C4 = 60) with the current instrument
;   80H         rest (music voice silent)
;   81H-BFH     hold for n = code-7FH rows (2-64)
;   C0H-DFH     select instrument code-C0H (takes no row)
;   E0H-FEH     start instrument code-E0H on the overlay voice, as a drum
;               (takes no row)
;   FFH         end of block
; Instrument:   DB priority, note, slide
;               DW volume table, pitch table
;   note:   the note an overlay plays (drums, effects); music uses the row's
;   slide:  signed fine steps added each tick to the pitch (a slide)
; Volume table, one entry per tick:
;   00H-0FH     volume
;   41H-7FH     n = code-40H ticks of the previous volume (this tick too)
;   80H-FEH     go on at byte offset code-80H
;   FFH         end: music holds the last volume, an overlay ends
; Pitch table, two bytes per tick (semitones, fine):
;   semitones   signed offset from the note; 7FH = a random 0-31 (noise)
;   fine        signed, about 13.5 cents a step (1/128 of the period)
;   80H, n      go on at byte offset n
;   81H         end: hold the last entry
; Fine steps and the slide add up; the result is scaled to the note's
; period, so a step is about the same interval at every pitch.

MUS0_HOOK_ADDR:         EQU     003EH                   ; JP target in the 0038H stub (JP at 003DH)
MUS0_STATUS_PORT:       EQU     59H
MUS0_PORT05_MIRROR:     EQU     0B12H
MUS0_PORT06_MIRROR:     EQU     0B13H
MUS0_NOTE_LOW:          EQU     24                      ; first note in the table (C1)
MUS0_NOTE_COUNT:        EQU     85                      ; C1-C8

; voice fields (offsets from M0_MUSIC / M0_FX), in the order
; M0_VOICE_START fills them
V_ON:                   EQU     0                       ; 0 = silent
V_NOTE:                 EQU     1
V_PRIO:                 EQU     2
V_SLIDE:                EQU     3
V_VTAB:                 EQU     4                       ; word: volume table
V_VCUR:                 EQU     6                       ; word: next volume entry
V_VREP:                 EQU     8
V_VOL:                  EQU     9
V_PTAB:                 EQU     10                      ; word: pitch table
V_PCUR:                 EQU     12                      ; word: next pitch entry
V_SEMI:                 EQU     14
V_FINE:                 EQU     15
V_ACC:                  EQU     16
V_DIRTY:                EQU     17                      ; divisor needs computing
V_ONESHOT:              EQU     18                      ; ends at the volume table's end
V_DIV:                  EQU     19                      ; word: divisor
V_SIZE:                 EQU     21

;------------------------------------------------------------------
; Advance one voice by a tick and update its divisor when its pitch
; changed. Expanded once per voice, so every field is a fixed address.
; While the byte at HIDDEN is not 0 the voice is not heard, and the divisor
; waits. Changes AF, BC, DE, HL.
;------------------------------------------------------------------
                        MACRO   M0_VOICE_TICK VOICE, HIDDEN
                        ld      a,(VOICE+V_ON)
                        or      a
                        jp      z,.done
                        ld      hl,VOICE+V_VREP         ; volume
                        ld      a,(hl)
                        or      a
                        jr      z,.vread
                        dec     (hl)
                        jr      .pitch
.vread:                 ld      hl,(VOICE+V_VCUR)
.vnext:                 ld      a,(hl)
                        inc     hl
                        cp      40H
                        jr      nc,.vcode
                        ld      (VOICE+V_VOL),a
.vsave:                 ld      (VOICE+V_VCUR),hl
                        jr      .pitch
.vcode:                 cp      80H
                        jr      nc,.vjump
                        and     3FH                     ; n ticks, this one included
                        dec     a
                        ld      (VOICE+V_VREP),a
                        jr      .vsave
.vjump:                 inc     a
                        jr      z,.vend                 ; 0FFH
                        sub     81H                     ; loop offset
                        ld      e,a
                        ld      d,0
                        ld      hl,(VOICE+V_VTAB)
                        add     hl,de
                        jr      .vnext
.vend:                  ld      a,(VOICE+V_ONESHOT)     ; VCUR stays on the end
                        or      a
                        jr      z,.pitch                ; music holds the last volume
                        xor     a
                        ld      (VOICE+V_ON),a          ; an overlay ends
                        jp      .done

.pitch:                 ld      hl,(VOICE+V_PCUR)
.pnext:                 ld      a,(hl)
                        cp      81H
                        jr      z,.slide                ; end: hold the last entry
                        cp      80H
                        jr      nz,.pstep
                        inc     hl
                        ld      e,(hl)
                        ld      d,0
                        ld      hl,(VOICE+V_PTAB)
                        add     hl,de
                        jr      .pnext
.pstep:                 inc     hl
                        ld      e,(hl)                  ; fine
                        inc     hl
                        ld      (VOICE+V_PCUR),hl
                        ld      hl,VOICE+V_SEMI
                        cp      (hl)
                        ld      (hl),a
                        inc     hl
                        jr      nz,.pnew
                        ld      a,e
                        cp      (hl)
                        jr      z,.slide                ; the same entry again
.pnew:                  ld      (hl),e
                        ld      a,1
                        ld      (VOICE+V_DIRTY),a
.slide:                 ld      a,(VOICE+V_SLIDE)
                        or      a
                        jr      z,.check
                        ld      hl,VOICE+V_ACC
                        add     a,(hl)
                        ld      (hl),a
                        jr      .compute
.check:                 ld      a,(VOICE+V_DIRTY)
                        or      a
                        jr      nz,.compute
                        ld      a,(VOICE+V_SEMI)
                        cp      7FH
                        jr      nz,.done                ; unchanged: keep the divisor
.compute:               ld      a,(HIDDEN)
                        or      a
                        jr      z,.heard
                        inc     a                       ; not heard: compute it later
                        ld      (VOICE+V_DIRTY),a
                        jr      .done
.heard:                 xor     a
                        ld      (VOICE+V_DIRTY),a
                        ld      a,(VOICE+V_ACC)
                        ld      hl,VOICE+V_FINE
                        add     a,(hl)
                        ld      c,a
                        ld      a,(VOICE+V_NOTE)
                        ld      b,a
                        ld      a,(VOICE+V_SEMI)
                        call    M0_DIVISOR
                        ld      (VOICE+V_DIV),de
.done:
                        ENDM

;------------------------------------------------------------------
; Interrupt entry. The firmware stub at 0038H has pushed AF and mapped
; U0 U1 U2 SYS; MUS0_CHAIN jumps on to the firmware handler.
;------------------------------------------------------------------
; One 50 Hz tick: song row, both voices, output.
;------------------------------------------------------------------
MUS0_IRQ:               in      a,(MUS0_STATUS_PORT)
                        and     10H                     ; bit 4 low: the 50 Hz tick
                        jp      nz,MUS0_CHAIN
                        push    bc
                        push    de
                        push    hl
MUS0_TICK:              ld      a,(M0_PLAYING)
                        or      a
                        jr      z,M0_VOICES
                        ld      hl,M0_ROWCNT
                        dec     (hl)
                        jr      nz,M0_VOICES
                        ld      a,(M0_SPEED)            ; this row's length
                        ld      (hl),a
                        ld      b,a                     ; swap the groove speeds
                        ld      a,(M0_SPEED2)
                        ld      (M0_SPEED),a
                        ld      a,b
                        ld      (M0_SPEED2),a
                        call    M0_ROW
M0_VOICES:              M0_VOICE_TICK M0_FX, M0_ZERO   ; the overlay first: it may end
                        M0_VOICE_TICK M0_MUSIC, M0_FX   ; hidden while the overlay plays (V_ON)
                        ld      hl,M0_FX                ; the overlay wins while it plays
                        ld      a,(hl)
                        or      a
                        jr      nz,M0_OUTPUT
                        ld      hl,M0_MUSIC
                        ld      a,(hl)
                        or      a
                        jr      z,M0_WRITE              ; A = 0: silent

M0_OUTPUT:              ld      de,V_VOL
                        add     hl,de
                        ld      a,(hl)                  ; volume
                        ld      de,V_DIV-V_VOL
                        add     hl,de
                        ld      e,(hl)
                        inc     hl
                        ld      d,(hl)
                        add     a,a
                        add     a,a
M0_WRITE:               ld      b,a                     ; amplitude in bits 2-5
                        ld      a,(MUS0_PORT06_MIRROR)
                        and     0C3H                    ; keep video mode and printer bits
                        or      b
                        out     (06H),a
                        ld      a,b
                        or      a
                        jr      z,M0_TICK_END           ; silent: leave the oscillator
                        ld      a,e
                        out     (04H),a
                        ld      a,(MUS0_PORT05_MIRROR)
                        and     0C0H                    ; keep the motor bits
                        or      d
                        or      10H                     ; oscillator gates the amplitude
                        out     (05H),a
M0_TICK_END:            pop     hl
                        pop     de
                        pop     bc
MUS0_CHAIN:             jp      0                       ; firmware handler, set by MUS0_HOOK

;------------------------------------------------------------------
; Divisor of a pitch. A = semitones (7FH: noise), B = note, C = signed
; fine steps. Returns DE. Changes AF, BC, HL.
;------------------------------------------------------------------
M0_DIVISOR:             cp      7FH
                        jr      nz,M0_DV_NOTE
                        ld      a,r                     ; noise: a random 0-31
                        and     1FH
M0_DV_NOTE:             add     a,b
                        sub     MUS0_NOTE_LOW
                        jr      nc,M0_DV_HIGH
                        xor     a                       ; below the table: its lowest
M0_DV_HIGH:             cp      MUS0_NOTE_COUNT
                        jr      c,M0_DV_LOOKUP
                        ld      a,MUS0_NOTE_COUNT-1
M0_DV_LOOKUP:           ld      l,a
                        ld      h,0
                        add     hl,hl
                        ld      de,MUS0_NOTES
                        add     hl,de
                        ld      e,(hl)
                        inc     hl
                        ld      d,(hl)                  ; DE = divisor
                        ld      a,c
                        or      a
                        ret     z
                        ld      b,a                     ; sign
                        jp      p,M0_DV_ABS
                        neg
M0_DV_ABS:              push    de
                        ld      hl,4096                 ; period = 4096 - divisor
                        or      a
                        sbc     hl,de
                        add     hl,hl                   ; H = period / 128
                        ld      e,h
                        ld      d,0
                        ld      hl,0                    ; HL = |steps| * period / 128,
M0_DV_MUL:              srl     a                       ; low bits first, stopping when
                        jr      nc,M0_DV_MUL2           ; no bits are left
                        add     hl,de
M0_DV_MUL2:             jr      z,M0_DV_APPLY
                        ex      de,hl
                        add     hl,hl
                        ex      de,hl
                        jr      M0_DV_MUL
M0_DV_APPLY:            ex      de,hl
                        pop     hl                      ; HL = divisor
                        bit     7,b
                        jr      nz,M0_DV_DOWN
                        add     hl,de                   ; up: a larger divisor
                        ld      de,4094
                        push    hl
                        or      a
                        sbc     hl,de
                        pop     hl
                        ret     nc                      ; at most 4094 (DE)
                        ex      de,hl
                        ret
M0_DV_DOWN:             or      a
                        sbc     hl,de
                        jr      nc,M0_DV_DONE
                        ld      hl,0                    ; at least 0
M0_DV_DONE:             ex      de,hl
                        ret

;------------------------------------------------------------------
; Song: one row.
;------------------------------------------------------------------
M0_ROW:                 ld      a,(M0_WAIT)
                        or      a
                        jr      z,M0_ROW_READ
                        dec     a
                        ld      (M0_WAIT),a
                        ret
M0_ROW_READ:            ld      hl,(M0_PTR)
M0_ROW_NEXT:            ld      a,(hl)
                        inc     hl
                        cp      0FFH
                        jr      z,M0_ROW_BLOCK
                        cp      0C0H
                        jr      nc,M0_ROW_PREFIX
                        ld      (M0_PTR),hl
                        or      a
                        ret     z                       ; hold
                        cp      80H
                        jr      z,M0_ROW_REST
                        jr      nc,M0_ROW_WAIT
                        ld      de,M0_MUSIC             ; a note
                        ld      hl,(M0_INSTR)
                        jp      M0_VOICE_START
M0_ROW_REST:            xor     a
                        ld      (M0_MUSIC+V_ON),a
                        ret
M0_ROW_WAIT:            sub     80H                     ; rows still to hold
                        ld      (M0_WAIT),a
                        ret
M0_ROW_PREFIX:          ld      b,a
                        push    hl
                        and     1FH                     ; instrument index
                        ld      l,a
                        ld      h,0
                        add     hl,hl
                        ld      de,(M0_ITAB)
                        add     hl,de
                        ld      e,(hl)
                        inc     hl
                        ld      d,(hl)
                        ld      a,b
                        cp      0E0H
                        jr      nc,M0_ROW_DRUM
                        ld      (M0_INSTR),de
                        pop     hl
                        jr      M0_ROW_NEXT
M0_ROW_DRUM:            ex      de,hl
                        xor     a                       ; the instrument's own note
                        call    M0_FX_TRY
                        pop     hl
                        jr      M0_ROW_NEXT
M0_ROW_BLOCK:           ld      hl,(M0_ORD)             ; next block in the order list
                        ld      a,(hl)
                        inc     hl
                        cp      0FFH
                        jr      nz,M0_ROW_BLOCK2
                        ld      hl,(M0_LOOP)
                        ld      a,(hl)
                        inc     hl
M0_ROW_BLOCK2:          ld      (M0_ORD),hl
                        ld      l,a
                        ld      h,0
                        add     hl,hl
                        ld      de,(M0_BTAB)
                        add     hl,de
                        ld      a,(hl)
                        inc     hl
                        ld      h,(hl)
                        ld      l,a
                        jr      M0_ROW_NEXT

;------------------------------------------------------------------
; Start the overlay voice if its priority allows. HL = instrument,
; A = note (0: the instrument's own). Changes AF, BC, DE, HL.
;------------------------------------------------------------------
M0_FX_TRY:              ld      de,M0_FX
                        ld      b,a
                        ld      a,(M0_FX+V_ON)
                        or      a
                        jr      z,M0_FX_GO
                        ld      a,(M0_FX+V_PRIO)
                        ld      c,a
                        ld      a,(hl)
                        cp      c
                        ret     c                       ; lower priority than the one playing
M0_FX_GO:               ld      a,b
                        ; fall through

;------------------------------------------------------------------
; Start voice DE: HL = instrument, A = note (0: the instrument's own).
; Fills the fields in order. Changes AF, BC, DE, HL.
;------------------------------------------------------------------
M0_VOICE_START:         ld      b,a
                        ld      a,1
                        ld      (de),a                  ; V_ON
                        inc     de
                        ld      a,b
                        or      a
                        jr      nz,M0_VS_NOTE
                        inc     hl
                        ld      a,(hl)                  ; the instrument's note
                        dec     hl
M0_VS_NOTE:             ld      (de),a                  ; V_NOTE
                        inc     de
                        ld      a,(hl)
                        ld      (de),a                  ; V_PRIO
                        inc     de
                        inc     hl
                        inc     hl
                        ld      a,(hl)
                        ld      (de),a                  ; V_SLIDE
                        inc     de
                        inc     hl
                        call    M0_VS_TABLE             ; V_VTAB, V_VCUR
                        xor     a
                        ld      (de),a                  ; V_VREP
                        inc     de
                        ld      (de),a                  ; V_VOL
                        inc     de
                        inc     hl
                        call    M0_VS_TABLE             ; V_PTAB, V_PCUR
                        xor     a
                        ld      (de),a                  ; V_SEMI
                        inc     de
                        ld      (de),a                  ; V_FINE
                        inc     de
                        ld      (de),a                  ; V_ACC
                        inc     de
                        inc     a
                        ld      (de),a                  ; V_DIRTY
                        ret
; (HL) = table address: store it twice at DE (table, current); HL on its
; high byte.
M0_VS_TABLE:            ld      c,(hl)
                        inc     hl
                        ld      b,(hl)
                        ex      de,hl
                        ld      (hl),c
                        inc     hl
                        ld      (hl),b
                        inc     hl
                        ld      (hl),c
                        inc     hl
                        ld      (hl),b
                        inc     hl
                        ex      de,hl
                        ret

;------------------------------------------------------------------
; Public entry points.
;------------------------------------------------------------------

; HL = song. Starts it from the beginning; the overlay voice is untouched.
MUS0_START:             push    af
                        push    bc
                        push    de
                        push    hl
                        di
                        call    M0_HOOK
                        ld      a,(hl)
                        ld      (M0_SPEED),a
                        inc     hl
                        ld      a,(hl)
                        ld      (M0_SPEED2),a
                        inc     hl
                        ld      e,(hl)
                        inc     hl
                        ld      d,(hl)
                        inc     hl
                        ld      (M0_ITAB),de
                        ex      de,hl                   ; instrument 0 until a row selects one
                        ld      c,(hl)
                        inc     hl
                        ld      b,(hl)
                        ld      (M0_INSTR),bc
                        ex      de,hl
                        ld      e,(hl)
                        inc     hl
                        ld      d,(hl)
                        inc     hl
                        ld      (M0_ORD),de
                        ld      e,(hl)
                        inc     hl
                        ld      d,(hl)
                        inc     hl
                        ld      (M0_LOOP),de
                        ld      e,(hl)
                        inc     hl
                        ld      d,(hl)
                        ld      (M0_BTAB),de
                        ld      hl,M0_END_BYTE          ; the first row starts the order list
                        ld      (M0_PTR),hl
                        xor     a
                        ld      (M0_WAIT),a
                        ld      (M0_MUSIC+V_ON),a
                        inc     a
                        ld      (M0_ROWCNT),a           ; first row on the next tick
                        ld      (M0_PLAYING),a
                        ei
                        pop     hl
                        pop     de
                        pop     bc
                        pop     af
                        ret

; HL = instrument: play it once on the overlay voice at its own note.
MUS0_SFX:               push    af
                        push    bc
                        push    de
                        push    hl
                        di
                        call    M0_HOOK
                        xor     a
                        call    M0_FX_TRY
                        ei
                        pop     hl
                        pop     de
                        pop     bc
                        pop     af
                        ret

; Music off; effects still play.
MUS0_MUSIC_OFF:         push    af
                        di
                        xor     a
                        ld      (M0_PLAYING),a
                        ld      (M0_MUSIC+V_ON),a
                        ei
                        pop     af
                        ret

; Silence, unhook the interrupt, give the sound ports back.
MUS0_STOP:              push    af
                        push    hl
                        di
                        xor     a
                        ld      (M0_PLAYING),a
                        ld      (M0_MUSIC+V_ON),a
                        ld      (M0_FX+V_ON),a
                        ld      a,(M0_HOOKED)
                        or      a
                        jr      z,MUS0_STOP2
                        xor     a
                        ld      (M0_HOOKED),a
                        ld      hl,(MUS0_CHAIN+1)
                        ld      (MUS0_HOOK_ADDR),hl
MUS0_STOP2:             ld      a,(MUS0_PORT05_MIRROR)
                        and     0C0H                    ; oscillator off, motors kept
                        out     (05H),a
                        ld      a,(MUS0_PORT06_MIRROR)
                        out     (06H),a
                        ei
                        pop     hl
                        pop     af
                        ret

; Hook the firmware interrupt once (interrupts disabled).
M0_HOOK:                ld      a,(M0_HOOKED)
                        or      a
                        ret     nz
                        inc     a
                        ld      (M0_HOOKED),a
                        ld      (M0_FX+V_ONESHOT),a
                        xor     a
                        ld      (M0_FX+V_ON),a
                        ld      (M0_MUSIC+V_ON),a
                        ld      (M0_MUSIC+V_ONESHOT),a
                        push    hl
                        ld      hl,(MUS0_HOOK_ADDR)
                        ld      (MUS0_CHAIN+1),hl
                        ld      hl,MUS0_IRQ
                        ld      (MUS0_HOOK_ADDR),hl
                        pop     hl
                        ret

;------------------------------------------------------------------
; State and tables.
;------------------------------------------------------------------
M0_HOOKED:              db      0
M0_PLAYING:             db      0
M0_SPEED:               db      6
M0_SPEED2:              db      6
M0_ROWCNT:              db      1
M0_WAIT:                db      0
M0_PTR:                 dw      M0_END_BYTE
M0_ORD:                 dw      0
M0_LOOP:                dw      0
M0_BTAB:                dw      0
M0_ITAB:                dw      0
M0_INSTR:               dw      0
M0_END_BYTE:            db      0FFH
M0_ZERO:                db      0
M0_MUSIC:               ds      V_SIZE
M0_FX:                  ds      V_SIZE

; BASIC PITCH (divisor) of the notes C1-C8 (MIDI 24-108); 0 where the
; oscillator cannot go that low (C1-F#1).
MUS0_NOTES:             dw      0,0,0,0,0,0,0,110,334,545,744,932
                        dw      1110,1277,1436,1585,1726,1859,1984,2103,2215,2320,2420,2514
                        dw      2603,2687,2766,2840,2911,2977,3040,3099,3155,3208,3258,3305
                        dw      3349,3391,3431,3468,3503,3537,3568,3598,3626,3652,3677,3701
                        dw      3723,3744,3763,3782,3800,3816,3832,3847,3861,3874,3887,3898
                        dw      3909,3920,3930,3939,3948,3956,3964,3971,3978,3985,3991,3997
                        dw      4003,4008,4013,4018,4022,4026,4030,4034,4037,4041,4044,4047
                        dw      4049
