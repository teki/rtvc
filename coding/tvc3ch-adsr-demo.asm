; tvc3ch-adsr-demo.asm: plays a song with Bela Szalontai's three-channel
; ADSR player (coding/lib/tvc3ch_adsr.inc) until ESC is pressed.
;
; The song is the file song.inc found through -I, with the label SONG and
; SONG_BPM (500 is one row per 20 ms): compiled by rtvc-mus from a .mus song,
; or packed by rtvc-mus3 from rows in the player's format (for example a
; SIDDumpTVC conversion).
;
;   cargo run --bin rtvc-mus -- coding/music/adsr-demo.mus -o path/to/songdir/song.inc
;   cargo run --bin rtvc-mus3 -- song.txt -o path/to/songdir/song.inc
;   cargo run --bin rtvc-asm -- --format cas -I coding/lib -I path/to/songdir \
;       coding/tvc3ch-adsr-demo.asm -o target/coding/song.cas

; The border shows where the CPU time goes: each interrupt turns it red, and
; the main loop keeps turning it black, so red is the player (sound and song
; work) and black is the time a game would have. Port 00H takes IxGxRxB. The
; red write costs 18 T per interrupt (about 5% of the CPU); the player has
; little room to spare, so nothing more is coloured.
BORDER_PLAYER:  EQU 88H                         ; bright red
BORDER_FREE:    EQU 00H                         ; black

                MACRO MUS3_IRQ_ENTER
                LD A,BORDER_PLAYER
                OUT (00H),A
                ENDM

                MACRO MUS3_IRQ_LEAVE
                ENDM

                MACRO MUS3_TICK_ENTER
                ENDM

                MACRO MUS3_TICK_LEAVE
                ENDM

                BASIC_START

MAIN:           DI
                EXX                             ; keep BASIC's registers
                PUSH HL
                PUSH BC
                PUSH DE
                EXX
                PUSH IX
                PUSH IY

                LD HL,SONG
                LD BC,SONG_BPM*MUS3_STEP_KBPM/1000
                CALL MUS3_START

RUNLOOP:        LD A,BORDER_FREE                ; free time shows black
                OUT (00H),A
                LD A,7                          ; keyboard row 7
                OUT (3),A
                IN A,(58H)
                BIT 3,A                         ; ESC pressed?
                JR NZ,RUNLOOP

                CALL MUS3_STOP

                POP IY
                POP IX
                EXX
                POP DE
                POP BC
                POP HL
                EXX
                RET

                INCLUDE "tvc3ch_adsr.inc"

                INCLUDE "song.inc"
