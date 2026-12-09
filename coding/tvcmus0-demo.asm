; tvcmus0-demo.asm: plays a Tier 0 song (coding/lib/tvcmus0.inc) with
; effects on keys while the firmware keeps running.
;
; Keys: 1 bang, 2 coin, 3 zap, M music off/on, ESC back to BASIC with the
; music still playing (type RUN to come back), Q stop and back to BASIC.
;
;   cargo run --bin rtvc-mus0 -- coding/music/tier0-demo.mus -o target/coding/tier0/song.inc
;   cargo run --bin rtvc-asm -- --format cas -I coding/lib -I target/coding/tier0 \
;       coding/tvcmus0-demo.asm -o target/coding/tier0-demo.cas

                BASIC_START

MAIN:           EXX                             ; keep BASIC's registers
                PUSH HL
                PUSH BC
                PUSH DE
                EXX
                PUSH IX
                PUSH IY

                LD HL,SONG
                CALL MUS0_START
                LD A,1
                LD (MUSIC_ON),A

KEYLOOP:        RST 30H                         ; KBD_CHIN: wait for a key, C = code
                DB 91H
                LD A,C
                CP 31H                          ; 1
                JR NZ,KEY2
                LD HL,SONG_I_BANG
                CALL MUS0_SFX
                JR KEYLOOP
KEY2:           CP 32H                          ; 2
                JR NZ,KEY3
                LD HL,SONG_I_COIN
                CALL MUS0_SFX
                JR KEYLOOP
KEY3:           CP 33H                          ; 3
                JR NZ,KEYM
                LD HL,SONG_I_ZAP
                CALL MUS0_SFX
                JR KEYLOOP
KEYM:           OR 20H                          ; lower case
                CP 6DH                          ; m
                JR NZ,KEYQ
                LD A,(MUSIC_ON)
                XOR 1
                LD (MUSIC_ON),A
                JR Z,MOFF
                LD HL,SONG
                CALL MUS0_START
                JR KEYLOOP
MOFF:           CALL MUS0_MUSIC_OFF
                JR KEYLOOP
KEYQ:           CP 71H                          ; q
                JR NZ,KEYESC
                CALL MUS0_STOP
                JR DONE
KEYESC:         LD A,C
                CP 1BH                          ; ESC
                JR NZ,KEYLOOP

DONE:           POP IY
                POP IX
                EXX
                POP DE
                POP BC
                POP HL
                EXX
                RET

MUSIC_ON:       DB 0

                INCLUDE "tvcmus0.inc"
                INCLUDE "song.inc"
