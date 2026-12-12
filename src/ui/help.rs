//! Help > Help Contents: short references shown in one window, one section
//! at a time. The full references are `info/basic.md`, `info/assembler.md`
//! and `info/tvc.md`; keep these summaries in step with them.

use eframe::egui;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Section {
    #[default]
    Keyboard,
    Basic,
    Assembly,
    VtDos,
}

impl Section {
    pub const ALL: [Section; 4] = [
        Section::Keyboard,
        Section::Basic,
        Section::Assembly,
        Section::VtDos,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Section::Keyboard => "Keyboard",
            Section::Basic => "BASIC",
            Section::Assembly => "Assembly",
            Section::VtDos => "VT-DOS",
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            Section::Keyboard => KEYBOARD,
            Section::Basic => BASIC,
            Section::Assembly => ASSEMBLY,
            Section::VtDos => VT_DOS,
        }
    }
}

/// Draws the section tabs and the chosen section's text.
pub fn show(ui: &mut egui::Ui, section: &mut Section) {
    ui.horizontal(|ui| {
        for s in Section::ALL {
            ui.selectable_value(section, s, s.title());
        }
    });
    ui.separator();
    egui::ScrollArea::both()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add(egui::Label::new(egui::RichText::new(section.text()).monospace()).extend());
        });
}

const KEYBOARD: &str = "\
Host keys are mapped to the TVC keyboard by character, so shifted
and AltGr symbols follow your host layout. Special keys:

  Backspace / Delete   TVC DEL
  Enter                RETURN
  Caps Lock            LOCK
  Left Alt             ALT
  Ctrl                 CTRL
  F9 / Insert          INS
  Arrow keys           cursor keys / keyboard joystick
  Tab                  joystick fire

Arrow keys and Tab act as the keyboard joystick (matrix row 8).
The TVC has no Tab key of its own.

Views (Ctrl on every system; in a browser add Shift):

  Ctrl+1   Play view, the TVC screen only
  Ctrl+2   debugger
  Ctrl+3   IDE
  Ctrl+4   file manager, open or close

In the developer view, click the Screen to give it the keyboard
and press Escape to take it back.
";

const BASIC: &str = "\
TVC BASIC. Full reference: info/basic.md.

Commands (typed without a line number)
  NEW                       delete the program
  RUN [line]                run, clearing variables
  LIST [segments]           list: 50  100-200  50,100-200,600-
  LLIST [segments]          list to the printer
  DELETE segments           delete lines
  TRACE ON | OFF            print each line number as it runs
  CONTINUE                  go on after STOP or CTRL+ESC

Statements
  [LET] var = expr          assign; LET A$(m:n)=\"..\" sets a substring
  PRINT [AT row,col:] items     ; joins, , next tab, TAB(n) column
  PRINT USING \"###.##\": n   formatted;  PRINT #n: items  to device n
  LPRINT items              print to the printer
  INPUT [PROMPT \"text\":] var[,var]
  INPUT #n: var             read from an open file
  GET [#n:] var$            one character, waits
  CLS                       clear the screen
  REM text   or   ! text    comment
  IF cond THEN stmts|line [ELSE stmts|line]
  FOR v = a TO b [STEP s] ... NEXT [v[,w]]
  GOTO line
  GOSUB line ... RETURN
  ON expr GOTO|GOSUB l1,l2,... [ELSE stmt|line]
  DATA c[,c]    READ v[,v]    RESTORE [line]
  DIM A(10), B(3,4), N$(5)*30   arrays start at 0; strings 18
                                characters unless DIM'd longer
  STOP    END
  RANDOMIZE                 new random sequence

Graphics and sound
  GRAPHICS 2 | 4 | 16       colours; clears the screen
                            2: 64 columns, 512x240 pixels
                            4: 32 columns, 256x240 (default)
                            16: 16 columns, 128x240
  PLOT x,y [;x,y ...] [,PAINT]   960 x 1024 logical units,
                            (0,0) bottom left; ; draws, , moves,
                            PAINT fills with INK
  SET PALETTE c0,c1[,c2,c3] palette codes (2- and 4-colour modes)
  SET INK n   SET PAPER n   colour numbers
  SET BORDER code           palette code
  SET STYLE n               PLOT line style
  SET MODE n                0 overwrite, 1 OR, 2 AND, 3 XOR
  SET CHARACTER code,r0,...,r9   define a character, 10 rows
  SET DELAY t   SET RATE t  key repeat delay and rate, t/50 s
  SOUND [;] [PITCH p] [VOLUME v] [DURATION d] ...
                            p 0-4095 (4095 silent; 3349 middle C)
                            v 0-15, d in 1/50 s; ; waits for the
                            previous sound

Files and devices
  LOAD [\"name\"]   SAVE \"name\"   VERIFY [\"name\"]
  LOAD #n: \"name\"           from device n
  OPEN [INPUT|OUTPUT] \"name\"    CLOSE [INPUT|OUTPUT]

Machine code
  POKE addr,v    PEEK(addr)     ROM addresses reach video RAM
  OUT port,v     IN(port)
  USR(addr[,hl])            call, HL in and out
  EXT n[,hl,de,bc]          call entry n (0-6) of USRTAB (21H)
  LOMEM addr                move the program start up
  VARPTR(var)               address of a variable

Functions
  ABS ATN COS EXP INT LOG SGN SIN SQR TAN
  RND  RND(n)               [0,1)  or an integer 0 to n-1
  PI   FREE   VERNUM
  VAL(s$)  ORD(s$)  LEN(s$)  CHR$(n)  STR$(n)
  STRING$(n,c)  STRING$(n,s$)   INKEY$ (no wait, \"\" if none)

Operators, highest first
  ( )   ^   * /   + -   = <> < <= > >=   NOT   AND   OR XOR

Colours: number, name, palette code
   0 black         0     8 black    64
   1 dark blue     1     9 blue     65
   2 dark red      4    10 red      68
   3 dark purple   5    11 purple   69
   4 dark green   16    12 green    80
   5 dark cyan    17    13 cyan     81
   6 dark yellow  20    14 yellow   84
   7 grey         21    15 white    85
Palette code bits: 6 intensity, 4 green, 2 red, 0 blue.

Useful addresses (decimal)
  2845   TIME, +1 every 20 ms (2 bytes)
  2841   HIMEM (2 bytes)
  2895   BORDER
  5920   VLOMEM, program area start (2 bytes)
";

const ASSEMBLY: &str = "\
Z80 assembly for rtvc-asm. Full reference: info/assembler.md;
the machine: info/tvc.md.

Source
  LABEL:  LD A,(HL)   ; comment     labels end with ':'
  .loop:                            local to the label above
  NAME EQU 42                       constant
  numbers   42  2AH  0x2A  $2A  101010B  0b101010
  $         the current address
  operators -x ~x !x  * / %  + -  << >>  &  ^  |
  functions LOW(x) HIGH(x) ABS(x) MIN(..) MAX(..)
            SIN(angle,period,amp) COS(angle,period,amp)
  LD A,(X+1) loads from X+1;  LD A,+(X+1) loads the value X+1

Directives
  ORG addr              where the code runs; a program from 1A3EH
                        to BFFFH builds to a .cas that runs itself
  BASIC_START           the program is a BASIC line (tiny programs)
  DB 1,2,\"text\",0       bytes
  DW 1234H              words
  DS 10[,fill]          reserve bytes
  INCLUDE \"file.inc\"    assemble another file here
  INCBIN \"file\"[,offset[,length]]
                        a file's bytes
  IMPORT \"prog.toml\"[,PREFIX]
                        another program's labels
  INCGFX \"ship.gfx\"     sprites as video bytes, NAME_W NAME_H NAME_BW
  INCSFX \"fx.sfx\"       effects as tone tables for RST 30H / 33H
  INCMUS \"song.mus\"     a song for INCLUDE \"tvcmus0.inc\" or
                        INCLUDE \"tvc3ch_adsr.inc\" (built in)
  REPT n[,i] ... ENDR   repeat, i counts 0..n-1
  MACRO name a,b=1 ... ENDM
                        a macro with parameters a and b
  STRUCT name ... ENDS  a record: fields BYTE, WORD, BLOCK n
  PHASE addr ... DEPHASE
                        code that will be copied to addr to run
  ASSERT cond[,\"msg\"]   stop with an error when cond is false
  BREAK                 the debugger stops at the next instruction

Z80 instructions, T-states (r = A B C D E H L; rr = BC DE HL SP)
  LD r,r'  4    LD r,n  7    LD r,(HL)  7    LD (HL),r  7
  LD (HL),n 10  LD r,(IX+d) 19   LD (IX+d),r 19   LD (IX+d),n 19
  LD A,(BC/DE) 7   LD A,(nn) 13   LD (nn),A 13
  LD rr,nn 10   LD IX,nn 14   LD HL,(nn) 16   LD (nn),HL 16
  LD rr,(nn) 20   LD (nn),rr 20   LD SP,HL 6
  PUSH rr 11    POP rr 10    (IX, IY: +4)
  EX DE,HL 4    EX AF,AF' 4   EXX 4   EX (SP),HL 19
  LDI LDD 16    LDIR LDDR 21 a byte, 16 the last
  CPI CPD 16    CPIR CPDR 21 / 16
  ADD ADC SUB SBC AND OR XOR CP:  r 4   n 7   (HL) 7   (IX+d) 19
  INC/DEC r 4   (HL) 11   (IX+d) 23   rr 6   IX 10
  ADD HL,rr 11   ADC/SBC HL,rr 15   ADD IX,rr 15
  DAA CPL CCF SCF 4   NEG 8
  RLCA RRCA RLA RRA 4
  RLC RRC RL RR SLA SRA SRL:  r 8   (HL) 15   (IX+d) 23
  RLD RRD 18
  BIT b: r 8  (HL) 12  (IX+d) 20     SET/RES b: r 8  (HL) 15  (IX+d) 23
  JP nn 10   JP cc,nn 10   JP (HL) 4   JP (IX) 8
  JR e 12    JR cc,e 12 taken / 7     DJNZ e 13 / 8
  CALL nn 17   CALL cc,nn 17 / 10   RET 10   RET cc 11 / 5
  RST n 11   RETI RETN 14
  IN A,(n) 11   OUT (n),A 11   IN r,(C) 12   OUT (C),r 12
  INI OUTI 16   INIR OTIR 21 / 16
  NOP HALT DI EI 4   IM n 8
The TVC runs at 3.125 MHz: 62,800 T a frame, 200 T a scan line.
Each access to video RAM costs 1/2 to 2 T more.

Memory while BASIC runs (port 02H = 70H)
  0000-3FFF  U0 RAM: system variables, stack (top 16ACH),
             BASIC program from 19EFH
  4000-7FFF  U1 RAM
  8000-BFFF  U2 RAM
  C000-FFFF  system ROM
Port 02H pages (it cannot be read; the firmware keeps it in
P_SAVE, 0003H, and the interrupt restores it from there):
  70H  U0 U1 U2 SYS      normal BASIC map
  50H  U0 U1 VID SYS     video RAM at 8000H
Change the map with
  LD A,50H / LD (0003H),A / OUT (02H),A
and put back 70H the same way before returning to BASIC.

Video RAM (at 8000H with map 50H)
  64 bytes a line, 240 lines: line y starts at 8000H + y*64
  2 colours: 8 pixels a byte, bit 7 leftmost, 0/1 = palette 0/1
  4 colours: 4 pixels a byte; pixel 0 = bit 7 + 2*bit 3,
             pixel 1 = bit 6 + 2*bit 2, and so on
  16 colours: 2 pixels a byte; left = bits 7 5 3 1, right =
             bits 6 4 2 0 (intensity, green, red, blue)

Ports (write unless noted; 02H 03H 05H 06H cannot be read)
  00H        border, IxGxRxB (the 50 Hz tick rewrites it from
             BORDER, 0B4FH; store your colour there)
  02H        memory paging (above)
  03H        bits 0-3 keyboard row; keep bits 6-7 (mirror 0B11H)
  04H, 05H   sound divisor low 8 bits, high 4 bits and controls
  06H        bits 0-1 video mode (0, 1, 2), bits 2-5 volume;
             keep the rest (mirror 0B13H)
  07H        clear the cursor/sound interrupt
  0CH        64K+: video bank in page 1 (bits 0-1), page 2
             (bits 2-3), shown (bits 4-5)
  58H read   keyboard row's keys, 0 = pressed
  59H read   interrupt and status
  60H-63H    palette 0-3: bit 6 intensity, 4 green, 2 red, 0 blue
  70H, 71H   CRTC register select, data

Keyboard rows (OUT (03H),row then IN A,(58H)), bits 0..7
  0  5 3 2 0 6 í 1 4          5  Del k l á Ret ű é j
  1  ^ 8 9 ü * ó ö 7          6  b c x Shift n Lock y v
  2  t e w ; z @ q r          7  Alt , . Esc Ctrl Space - m
  3  ] i o ő [ ú p u          8  Ins Up Down Fire Acc Right Left
  4  g d s \\ h < a f          9  joystick 2, as row 8

System calls: RST 30H, then a function byte; BC and DE in,
A = 0 on success
  RST 30H / DB 21H      print character C (editor)
  RST 30H / DB 22H      print BC bytes from DE (editor)
  RST 30H / DB 91H      wait for a key, code in C
  RST 30H / DB 93H      key waiting? C = FFH if yes
  RST 30H / DB 04H      video mode C = 0, 1, 2 (2, 4, 16 colours)
  RST 30H / DB 05H      clear the screen
  RST 30H / DB 0CH      palette from the 4 bytes at DE
  RST 30H / DB 06H      move the pen to X = BC, Y = DE
  RST 30H / DB 08H      pen down (09H pen up): moves now draw
  RST 30H / DB 33H      tone: DE pitch, C volume, B duration
                        in 1/50 s
Function byte: bit 7 input, bits 6-4 device (0 video,
1 keyboard, 2 editor, 3 sound, 4 printer, 5 cassette), bits 3-0
function.

System variables (U0)
  0003H  P_SAVE      current port 02H value
  0021H  USRTAB      EXT 0-6 addresses, 2 bytes each
  0B1DH  TIME        +1 every 20 ms (2 bytes)
  0B4FH  BORDER      border colour the tick writes to port 00H
  0B73H  COLOR_MODE  0, 1, 2 for 2, 4, 16 colours

Interrupts: IM 1. The firmware's 50 Hz tick runs from 0038H in
U0; keep U0 in page 0 and P_SAVE correct while interrupts are on.
";

const VT_DOS: &str = "\
The VT-DOS compatible floppy controller provides disk storage
from BASIC without requiring a separate DOS cartridge.

Use standard BASIC commands with drive prefixes for loading
and saving:

  LOAD \"*\"               load the first file from the current drive
  LOAD \"B:CYRUS\"         load CYRUS from drive B
  SAVE \"PROG\"            save to PROG.CAS on the current drive
  LOAD \"B:\\BOOT\\GAME\"    load from the \\BOOT directory on B

Type EXT2 at the BASIC prompt to enter the BASIC CLI (Command
Line Interpreter). Your BASIC program and variables are
preserved. Press ESC to return to BASIC.

CLI commands (after EXT2):
  DIR [d:] [path] [name] [/W] [/H] [/T] [/S]  list directory
  COPY src [/H] [dest]                         copy files
  DEL filespec [/H]                            delete files
  REN filespec [/H] name                       rename files
  FORMAT [d:] [volname] [/1] [/H] [/8]         format a disk
  CD [d:] [path]               change/display current directory
  MD [d:] path                 create subdirectory
  RD [d:] path [/H]            remove empty subdirectory
  MOVE filespec [/H] [path]    move files
  RNDIR filespec [/H] name     rename subdirectory
  TYPE filespec [/H]           display file contents on screen
  DATE [date]                  display/set system date
  TIME [time]                  display/set system time
  VOL [d:] [label]             display/set volume label
  VAR n [value]                display/set system variable
  CLS                          clear screen
  HELP                         list all CLI commands
  DOS                          switch to VT-DOS cartridge
";

#[cfg(test)]
mod tests {
    use super::*;

    /// The BASIC section names only words TVC BASIC knows: keywords from the
    /// ROM's token table, its built-in functions (SYS `F000H` onwards), or a
    /// few words of plain text.
    #[test]
    fn basic_section_names_only_real_keywords() {
        const FUNCTIONS: &[&str] = &[
            "ABS", "CHR$", "COS", "EXP", "FREE", "IN", "INT", "LEN", "LOG", "PEEK", "PI", "RND",
            "SGN", "SIN", "SQR", "STR$", "STRING$", "TAN", "USR", "VAL", "VARPTR", "VERNUM",
        ];
        const PROSE: &[&str] = &[
            "BASIC", "CTRL", "ESC", "HIMEM", "HL", "RAM", "ROM", "TIME", "TVC", "USRTAB", "VLOMEM",
        ];
        let keywords: Vec<&str> = (0..=255u8)
            .filter_map(crate::basic::keyword_for_token)
            .collect();
        let mut word = String::new();
        let mut unknown = Vec::new();
        for ch in BASIC.chars().chain([' ']) {
            if ch.is_ascii_uppercase() || (ch == '$' && !word.is_empty()) {
                word.push(ch);
                continue;
            }
            // One letter, with or without `$`, is a variable name.
            if word.trim_end_matches('$').len() > 1
                && !keywords.contains(&word.as_str())
                && !FUNCTIONS.contains(&word.as_str())
                && !PROSE.contains(&word.as_str())
            {
                unknown.push(word.clone());
            }
            word.clear();
        }
        assert!(unknown.is_empty(), "not TVC BASIC: {unknown:?}");
    }
}
