; tvcmus0.inc: Tier 0 music and sound effect player for the TVC.
;
; One hardware tone channel, updated from the firmware's 50 Hz interrupt, so
; BASIC, the keyboard, TIME and ROM calls keep working while it plays. It
; costs about 1900 T per tick (3% of the CPU) with music and drums. Songs
; and effects come from rtvc-mus0
; (cargo run --bin rtvc-mus0 -- song.mus -o song.inc).
;
; Two voices share the channel: the music voice, and an overlay voice for
; drums (from the song) and game effects. While the overlay plays it is what
; is heard; the music keeps its place underneath and is heard again when the
; overlay ends. An overlay replaces the one playing only if its priority is
; the same or higher.
;
; Usage (INCLUDE "tvcmus0.inc" with `rtvc-asm -I coding/lib`):
;
;       LD HL,SONG              ; rtvc-mus0 song header
;       CALL MUS0_START         ; hooks the interrupt, starts the music
;       ...
;       LD HL,SONG_I_BANG       ; any rtvc-mus0 instrument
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
; Data formats (what rtvc-mus0 writes):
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

; voice fields (IX offsets)
V_ON:                   EQU     0                       ; 0 = silent
V_NOTE:                 EQU     1
V_PRIO:                 EQU     2
V_SLIDE:                EQU     3
V_VTAB:                 EQU     4                       ; word
V_VPOS:                 EQU     6
V_VREP:                 EQU     7
V_VOL:                  EQU     8
V_PTAB:                 EQU     9                       ; word
V_PPOS:                 EQU     11
V_SEMI:                 EQU     12
V_FINE:                 EQU     13
V_ACC:                  EQU     14
V_ONESHOT:              EQU     15                      ; ends at the volume table's end
V_DIV:                  EQU     16                      ; word: divisor this tick
V_SIZE:                 EQU     18

;------------------------------------------------------------------
; Interrupt entry. The firmware stub at 0038H has pushed AF and mapped
; U0 U1 U2 SYS; MUS0_CHAIN jumps on to the firmware handler.
;------------------------------------------------------------------
MUS0_IRQ:               in      a,(MUS0_STATUS_PORT)
                        and     10H                     ; bit 4 low: the 50 Hz tick
                        jr      nz,MUS0_CHAIN
                        push    bc
                        push    de
                        push    hl
                        push    ix
                        call    MUS0_TICK
                        pop     ix
                        pop     hl
                        pop     de
                        pop     bc
MUS0_CHAIN:             jp      0                       ; firmware handler, set by MUS0_HOOK

;------------------------------------------------------------------
; One 50 Hz tick: song row, both voices, output.
;------------------------------------------------------------------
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
M0_VOICES:              ld      ix,M0_MUSIC
                        call    M0_VOICE_TICK
                        ld      ix,M0_FX
                        call    M0_VOICE_TICK
                        ld      a,(M0_FX+V_ON)          ; the overlay wins while it plays
                        or      a
                        jr      nz,M0_OUTPUT
                        ld      ix,M0_MUSIC
                        ld      a,(ix+V_ON)
                        or      a
M0_OUTPUT:              ld      e,(ix+V_DIV)
                        ld      d,(ix+V_DIV+1)
                        jr      z,M0_SILENT
                        ld      a,(ix+V_VOL)
                        add     a,a
                        add     a,a
                        jr      M0_WRITE
M0_SILENT:              xor     a
M0_WRITE:               ld      b,a                     ; amplitude in bits 2-5
                        ld      a,(MUS0_PORT06_MIRROR)
                        and     0C3H                    ; keep video mode and printer bits
                        or      b
                        out     (06H),a
                        ld      a,e
                        out     (04H),a
                        ld      a,(MUS0_PORT05_MIRROR)
                        and     0C0H                    ; keep the motor bits
                        or      d
                        or      10H                     ; oscillator gates the amplitude
                        out     (05H),a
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
                        ld      ix,M0_MUSIC             ; a note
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
; A = note (0: the instrument's own).
;------------------------------------------------------------------
M0_FX_TRY:              ld      ix,M0_FX
                        ld      b,a
                        ld      a,(ix+V_ON)
                        or      a
                        jr      z,M0_FX_GO
                        ld      a,(hl)
                        cp      (ix+V_PRIO)
                        ret     c                       ; lower priority than the one playing
M0_FX_GO:               ld      a,b
                        ; fall through

;------------------------------------------------------------------
; Start voice IX: HL = instrument, A = note (0: the instrument's own).
;------------------------------------------------------------------
M0_VOICE_START:         ld      b,a
                        ld      a,(hl)
                        ld      (ix+V_PRIO),a
                        inc     hl
                        ld      a,b
                        or      a
                        jr      nz,M0_VS_NOTE
                        ld      a,(hl)
M0_VS_NOTE:             ld      (ix+V_NOTE),a
                        inc     hl
                        ld      a,(hl)
                        ld      (ix+V_SLIDE),a
                        inc     hl
                        ld      a,(hl)
                        ld      (ix+V_VTAB),a
                        inc     hl
                        ld      a,(hl)
                        ld      (ix+V_VTAB+1),a
                        inc     hl
                        ld      a,(hl)
                        ld      (ix+V_PTAB),a
                        inc     hl
                        ld      a,(hl)
                        ld      (ix+V_PTAB+1),a
                        xor     a
                        ld      (ix+V_VPOS),a
                        ld      (ix+V_VREP),a
                        ld      (ix+V_VOL),a
                        ld      (ix+V_PPOS),a
                        ld      (ix+V_SEMI),a
                        ld      (ix+V_FINE),a
                        ld      (ix+V_ACC),a
                        inc     a
                        ld      (ix+V_ON),a
                        ret

;------------------------------------------------------------------
; Advance voice IX by one tick and compute its divisor.
;------------------------------------------------------------------
M0_VOICE_TICK:          ld      a,(ix+V_ON)
                        or      a
                        ret     z
                        ld      d,0
                        ld      a,(ix+V_VREP)           ; volume
                        or      a
                        jr      z,M0_VT_VREAD
                        dec     (ix+V_VREP)
                        jr      M0_VT_PITCH
M0_VT_VREAD:            ld      e,(ix+V_VPOS)
M0_VT_VSEEK:            ld      l,(ix+V_VTAB)
                        ld      h,(ix+V_VTAB+1)
                        add     hl,de
                        ld      a,(hl)
                        inc     e
                        cp      0FFH
                        jr      z,M0_VT_VEND
                        cp      80H
                        jr      nc,M0_VT_VJUMP
                        cp      40H
                        jr      nc,M0_VT_VREPEAT
                        ld      (ix+V_VOL),a
                        jr      M0_VT_VDONE
M0_VT_VREPEAT:          and     3FH                     ; n ticks, this one included
                        dec     a
                        ld      (ix+V_VREP),a
M0_VT_VDONE:            ld      (ix+V_VPOS),e
                        jr      M0_VT_PITCH
M0_VT_VJUMP:            and     7FH
                        ld      e,a
                        jr      M0_VT_VSEEK
M0_VT_VEND:             ld      a,(ix+V_ONESHOT)
                        or      a
                        jr      z,M0_VT_PITCH           ; music holds the last volume
                        xor     a
                        ld      (ix+V_ON),a             ; an overlay ends
                        ret

M0_VT_PITCH:            ld      e,(ix+V_PPOS)
M0_VT_PSEEK:            ld      l,(ix+V_PTAB)
                        ld      h,(ix+V_PTAB+1)
                        add     hl,de
                        ld      a,(hl)
                        cp      81H
                        jr      z,M0_VT_SLIDE           ; end: hold the last entry
                        cp      80H
                        jr      nz,M0_VT_PSTEP
                        inc     hl
                        ld      e,(hl)
                        jr      M0_VT_PSEEK
M0_VT_PSTEP:            ld      (ix+V_SEMI),a
                        inc     hl
                        ld      a,(hl)
                        ld      (ix+V_FINE),a
                        inc     e
                        inc     e
                        ld      (ix+V_PPOS),e
M0_VT_SLIDE:            ld      a,(ix+V_ACC)
                        add     a,(ix+V_SLIDE)
                        ld      (ix+V_ACC),a

                        ld      a,(ix+V_SEMI)           ; note + semitones
                        cp      7FH
                        jr      nz,M0_VT_NOTE
                        ld      a,r                     ; noise: a random 0-31
                        and     1FH
M0_VT_NOTE:             add     a,(ix+V_NOTE)
                        sub     MUS0_NOTE_LOW
                        jr      nc,M0_VT_HIGH
                        xor     a                       ; below the table: its lowest
M0_VT_HIGH:             cp      MUS0_NOTE_COUNT
                        jr      c,M0_VT_LOOKUP
                        ld      a,MUS0_NOTE_COUNT-1
M0_VT_LOOKUP:           ld      l,a
                        ld      h,0
                        add     hl,hl
                        ld      de,MUS0_NOTES
                        add     hl,de
                        ld      e,(hl)
                        inc     hl
                        ld      d,(hl)                  ; DE = divisor

                        ld      a,(ix+V_ACC)            ; fine steps: slide + table
                        add     a,(ix+V_FINE)
                        jr      z,M0_VT_STORE
                        ld      b,a                     ; sign
                        jp      p,M0_VT_ABS
                        neg
M0_VT_ABS:              push    de
                        ld      hl,4096                 ; period = 4096 - divisor
                        or      a
                        sbc     hl,de
                        add     hl,hl                   ; H = period / 128
                        ld      e,h
                        ld      d,0
                        ld      hl,0
                        ld      c,8                     ; HL = |steps| * period / 128
M0_VT_MUL:              add     hl,hl
                        rla
                        jr      nc,M0_VT_MUL2
                        add     hl,de
M0_VT_MUL2:             dec     c
                        jr      nz,M0_VT_MUL
                        ex      de,hl
                        pop     hl                      ; HL = divisor
                        bit     7,b
                        jr      nz,M0_VT_DOWN
                        add     hl,de                   ; up: a larger divisor
                        ld      de,4094
                        push    hl
                        or      a
                        sbc     hl,de
                        pop     hl
                        jr      c,M0_VT_DONE
                        jr      M0_VT_STORE             ; at most 4094 (DE)
M0_VT_DOWN:             or      a
                        sbc     hl,de
                        jr      nc,M0_VT_DONE
                        ld      hl,0                    ; at least 0
M0_VT_DONE:             ex      de,hl
M0_VT_STORE:            ld      (ix+V_DIV),e
                        ld      (ix+V_DIV+1),d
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
                        push    ix
                        di
                        call    M0_HOOK
                        xor     a
                        call    M0_FX_TRY
                        ei
                        pop     ix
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
