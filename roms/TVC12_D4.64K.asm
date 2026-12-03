; -----------------------------------------------------------------------------
; TVC BASIC 1.2 SYS lower ROM - TVC12_D4.64K
; Source: roms/TVC12_D4.64K
; Comments: roms/TVC12_D4.64K.comments.json
; Symbols: roms/TVC12_D4.64K.symbols.json
; ORG: C000H
; Size: 8192 bytes
; Instructions use CPU-visible addresses at ORG; the ROM bank is recorded separately.
; Physical bank: SYS offset 0000H
; CPU-visible aliases: C000H, 0000H
; Auto labels: branch and call targets are emitted as Lxxxx.
; This is a standalone listing; all required technical explanations are embedded here.
; Technical descriptions are based on the Kaszanyiczki and Ludanyi TVC ROM references.
; -----------------------------------------------------------------------------

; =============================================================================
; CPU ADDRESS SPACE AND TVC PAGING
; =============================================================================
; The Z80 sees one 64 KiB address space at 3.125 MHz; every address in an ASM listing is a CPU
; address after the current page mapping has been applied.
; The four 16 KiB CPU pages are 0000H-3FFFH, 4000H-7FFFH, 8000H-BFFFH, and C000H-FFFFH. Port 02
; selects the physical segment visible in each page.
; Physical segments are SYS (system ROM), EXT (extension ROM), VID (video RAM), CART (cartridge
; ROM), and U0-U3 (four RAM pages). A physical segment is not a CPU address: the same CPU range
; can expose SYS or EXT.
; U0, U1, U2, and U3 may occupy only CPU pages 0, 1, 2, and 3 respectively. VID is page 2 only;
; EXT is page 3 only. SYS and CART can be mapped in page 0 or page 3.
; The normal 64K arrangement exposes SYS at C000H-FFFFH, U0 at 0000H-3FFFH, U1 at 4000H-7FFFH, U2
; at 8000H-BFFFH, and U3 at C000H-FFFFH when the corresponding page is selected.
; The lower half of the EXT page can instead expose expansion-card I/O memory. Port 03 bits 7-6
; select which card IOMEM is visible there; preserve the keyboard-row bits in the same register.
; A ROM routine that calls or returns through a RAM bridge must treat the page register as part of
; its calling convention. Do not infer a SYS/EXT identity from a CPU address alone.
; The U0 page is the fixed RAM workspace: RST bridges, I/O assignment table, system variables,
; editor buffers, and the Z80 stack live there before BASIC's high-memory allocations.
; Physical offsets in standalone annotations identify the ROM bank and offset. The CPU address is
; a view established by paging and is deliberately not the identity of a SYS or EXT annotation.

; =============================================================================
; TVC HARDWARE PORT CONTRACTS
; =============================================================================
; Port 00 is the border latch. Port 01 is the Centronics printer data register. Port 02 is the
; four-page memory mapper.
; Port 03 combines expansion-card selection in bits 7-6 with keyboard matrix row selection in bits
; 3-0. Port 04 is the low byte of the 12-bit sound/serial divider; port 05 contains its high
; nibble and enable bits.
; Port 05: bits 3-0 are PITCH high nibble, bit 4 enables sound, bit 5 enables sound IRQ, bit 6
; controls the left cassette motor, and bit 7 controls the right cassette motor.
; Port 06: bits 5-2 select sound volume, bit 6 is unused, bit 7 = 0 drives printer STROBE low, and bits 1-0
; select the colour mode (00=2 colour, 01=4 colour, 10 or 11=16 colour).
; Ports 10/11, 20/21, 30/31, and 40/41 are the four serial-card USART data and command/status
; pairs. The slot's card IOMEM must be selected before accessing its pair.
; Port 50 drives the cassette write signal by toggling its output. Port 58 reads the selected
; keyboard row. Port 59 reads keyboard/cassette/printer status: bit 5 is cassette input, bit 6 is
; the colour switch, and bit 7 is printer ACK.
; Ports 5A and 5B provide the joystick/light-pen or analogue input interface used by the system
; I/O routines; their exact interpretation depends on the selected input operation.
; Ports 60-63 are palette entries. Port 70 selects a 6845 CRT-controller register and port 71
; reads or writes that register.
; The ROM mirrors writable port state in U0 variables 0B11H-0B13H. Update a mirror and use
; read-modify-write when changing one field so keyboard selection, motors, sound, printer, and
; colour bits do not get lost.
; I/O reads and writes may be routed through the RST30 class dispatcher; a routine that reaches
; hardware directly still has to preserve the mapper and any port mirror required by its caller.

; =============================================================================
; RAM-RESIDENT CALL BRIDGES
; =============================================================================
; U0 0B00H-0B0FH is the device assignment table. Input selectors occupy 0B00H-0B07H and output
; selectors 0B08H-0B0FH; each byte names a device class and its selected slot.
; The default input classes are video, keyboard, editor, sound, printer, cassette, cards, and
; connector select at 0B00H-0B07H. The output table at 0B08H-0B0FH follows the same order.
; The RST30 function byte is encoded as direction in bit 7, device class in bits 6-4, and routine
; number in bits 3-0. Bit 7 set selects the input assignment (0B00H-0B07H); clear selects output.
; For each class, routine 0 is the interrupt service, routine 1 is character I/O, and routine 2 is
; block I/O unless the class documents a narrower set. The dispatcher supplies the selected device
; context.
; RST30 is bridged through RAM because a RST instruction cannot itself select the desired ROM
; page. The bridge reads the byte after the RST, saves the current page at 0003H, maps the
; selected SYS/U0/U1/U2 page, and enters the ROM dispatcher.
; The normal bridge entry is U0 0B23H. It consumes the post-RST function byte and enters the
; common SYS dispatch path (the SYS-side implementation is reached at the documented C363H entry).
; The bridge return at U0 0B37H restores the saved page and AF before returning to the interrupted
; caller. Code invoking RST30 must leave the inline function byte immediately after the
; instruction.
; The interrupt bridge at U0 0B41H performs the corresponding page restore, restores AF, enables
; interrupts, and returns. Interrupt handlers must not bypass this tail unless they restore the
; same state themselves.
; RST18 is BASIC's token/function dispatch bridge: BASIC maintains the next RST18 code pointer in
; its workspace and uses the tokenized stream to select the implementation routine.
; Because these bridges are RAM code, their bytes and labels belong to the U0 physical workspace
; in a listing even though callers often see them as fixed CPU addresses.

; =============================================================================
; SYSTEM VARIABLES AND INTERRUPT STATE
; =============================================================================
; 0B10H INT-DES is the active-low interrupt-source mask: bit 0 video/cursor, bit 1 keyboard, bit 2
; editor, bit 3 sound, and bits 4-7 expansion cards 3 through 0. A zero bit enables that source.
; 0B11H mirrors port 03. Bits 7-6 select the expansion card IOMEM and bits 3-0 select the keyboard
; matrix row; all unrelated bits must be preserved when either field changes.
; 0B12H mirrors port 05. Bits 7-6 are the cassette motor controls, bit 5 sound IRQ enable, bit 4
; sound enable, and bits 3-0 the divider high nibble.
; 0B13H mirrors port 06. Bit 7 is printer STROBE, bit 6 is hardware-dependent, bits 5-2 are sound
; volume, and bits 1-0 are the 2/4/16-colour mode selector.
; 0B14H SOUND-ACT is FF while a timed tone is active; 0B15H TONE-REPLACE is FF when a new tone
; should replace an existing one instead of waiting for it to finish.
; 0B16H STOP-FLAG becomes FF on CTRL+ESC and is polled by long-running BASIC, editor, graphics,
; and file operations to provide a cooperative break.
; 0B17H-0B18H hold the minimum stack address reserved by paint/fill algorithms (normally 0F10H).
; U0's CPU stack starts near 0EACH and leaves roughly 100 bytes for nested calls.
; 0B19H-0B1AH HI-MEM is the highest usable RAM address, normally BFFFH on a 64K machine; BASIC's
; downward-growing stack and allocations must not cross it.
; 0B1BH U3-STAT is zero when U3 RAM is good and FF when it failed the memory test. 0B1CH records
; the assigned serial-card base slot or FF for no assignment.
; 0B1DH-0B1EH TIME is a two-byte software clock incremented by the periodic interrupt. 0B1FH
; IRQ-STAT enables cursor/video (bit 0), sound (bit 1), and card 0-3 (bits 2-5).
; 0B20H INT-FLAG is FF while the interrupt routine owns the shared state. 0B21H WARM-FLAG is FF
; during a warm reset; 0B22H COLD-FLAG requests a cold reset and is consumed by initialization.

; =============================================================================
; VIDEO WORKSPACE AND DRAWING STATE
; =============================================================================
; 0B49H-0B4AH is a temporary saved SP used by graphics routines. 0B4BH L-MODE selects overwrite
; (0), OR (1), AND (2), or XOR (3) raster composition.
; 0B4CH L-STYLE selects the line style; 0B4DH INK and 0B4EH PAPER hold logical colours; 0B4FH
; BORDER packs intensity in bit 7, green in bit 5, red in bit 3, and blue in bit 1.
; 0B50H V-FLAG selects character-cell overwrite behaviour: 0 replaces fully, 1 preserves old
; pixels where the new character is background, 2 draws inverse, and 3 leaves the cell unchanged.
; 0B73H is the current colour mode (00=2 colour, 01=4 colour, 02=16 colour). 0B74H is the pen
; state (FF down, 00 up) and 0B75H is the fill byte used by area operations.
; 0B76H-0B77H hold the current video-RAM address. Logical X at 0B78H-0B79H and logical Y at
; 0B7AH-0B7BH are transformed to physical X at 0B7CH-0B7DH and physical Y at 0B7EH-0B7FH.
; The horizontal coordinate is mode scaled: physical pixels per logical unit are 2, 4, or 8 for
; 2-, 4-, and 16-colour modes. The physical raster is 1024 by 960 pixels; logical Y is
; quarter-height.
; 0B83H is the line-pattern byte. The drawing code interprets it as one of the available
; dashed/solid styles and advances the pattern as pixels are emitted.
; The 6845 registers at ports 70H/71H determine display timing and the visible text/graphics base.
; Palette writes use 60H-63H; changing mode also requires the port-06 mirror to agree with the
; hardware.
; Editor row descriptors and cursor state use the mode-derived row length and character width;
; graphics routines should not assume a fixed 40-column text stride.
; Video routines commonly save and restore the mapper around VID access. A pointer is meaningful
; only while page 2 exposes VID and the corresponding video address registers/work variables are
; current.

; =============================================================================
; KEYBOARD WORKSPACE AND MATRIX SCAN
; =============================================================================
; The keyboard is a 10-row by 8-column matrix. Select a row by writing the low nibble of port 03
; and read the active-low column bits from port 58.
; 0B51H-0B5AH PICTURE stores the current ten-row matrix image; 0B5BH-0B64H OLD-PIC stores the
; previous image. Difference scanning identifies newly pressed and released keys.
; 0B65H DELAY-KEY is the initial key-repeat delay in 20 ms units (default 1EH, approximately 0.6
; s). 0B67H RATE-KEY is the repeat period (default 03H, approximately 60 ms).
; 0B66H LOCK-KEY records the modifier lock state: CTRL bit 0, SHIFT bit 1, and ALT bit 3. 0B68H
; HOLD-KEY is FF when CTRL+P hold processing is disabled.
; 0BE5H is the pending-key marker (00 none, FF a translated key is waiting at 0BE9H). 0BE7H
; records lock activity, 0BE8H the current modifier (00/02/04/08 for shift/ctrl/alt), and 0BE9H
; the key code.
; 0BEAH and 0BEBH are repeat-delay and repeat-rate counters. 0BECH-0BEDH identify the differing
; matrix address and 0BEEH contains the single differing bit mask.
; A scan must preserve the selected expansion-card bits in port 03 while changing the keyboard
; row. The interrupt path acknowledges a key by copying the new matrix into OLD-PIC after deciding
; whether it is a press, release, or repeat.
; The translated key code is consumed by editor/BASIC input through the keyboard device class, not
; by reading port 58 directly. CTRL+ESC sets STOP-FLAG for cooperative break.
; Keyboard and cursor interrupts share the INT-DES and IRQ-STAT gating variables; code that polls
; the matrix while interrupts are active must account for a concurrently updated PICTURE image.

; =============================================================================
; CASSETTE AND FILE WORKSPACE
; =============================================================================
; 0BF0H saves the border while cassette I/O is active. 0BF1H VERIFY is nonzero for
; compare-with-memory mode. 0BF2H saves the first byte of the interrupt vector while tape timing
; temporarily installs its own handler.
; 0BF3H records an open-read file: 00 none, 01 buffered, 03 unbuffered. 0BF4H-0C04H is the
; requested filename (length byte followed by up to 16 characters); 0C05H-0C15H is the name read
; from tape.
; 0C16H-0D04H is the input buffer. 0D05H-0D06H counts bytes read, 0D07H-0D08H points to the next
; input byte, and 0D09H-0D0AH counts bytes remaining.
; 0D0BH is the input error; 0D0CH is protection; 0D0DH is the sector number; 0D0EH is the
; sector-end marker (00 intermediate, FF final); 0D0FH distinguishes header (FF) from data (00).
; 0D10H-0D11H retain the first destination address. 0D13H is the read phase (FF opening a file, 00
; continuing an existing file).
; 0D14H is the output file state (00 none), 0D15H-0D25H the output filename, and 0D26H-0E25H the
; output buffer. 0E26H-0E27H counts bytes to store and 0E28H-0E29H points at the next output
; address.
; 0E2AH is output error; 0E2CH-0E2DH is source start; 0E2EH is current output character; 0E2FH is
; output type (01 buffered, 03 unbuffered); 0E30H is protection; 0E32H is write phase (FF header,
; 00 data).
; A cassette sector carries a 256-byte data payload plus framing, type, sequence, protection, and
; CRC information. MUDDLE at 0B6FH-0B70H is the CRC seed and can act as a file protection
; password.
; 0B6BH BUFFER selects unbuffered (00) or buffered (FF) file handling. 0B6CH REMRED selects
; motor/head routing: 00 left read/right write, 40 right read/write, 80 left read/write, C0 left
; write/right read.
; 0B6DH PROTECT is nonzero when writes are inhibited; 0B6EH EOF becomes nonzero after the final
; byte; 0B71H SER-OK is zero when the divider is synchronized for serial and FF after sound/tape
; invalidates that timing.
; Tape input uses port 59 bit 5 and writes by toggling port 50. Motor controls are port 05 bits
; 6-7; tape timing shares the periodic interrupt and must restore the saved vector, border,
; divider, and mapper on exit.

; =============================================================================
; EDITOR WORKSPACE AND CPU STACK
; =============================================================================
; 0E48H is the cursor blink counter; 0E49H is cursor Y and 0E4AH cursor X. 0E4BH-0E4CH points into
; the ASCII line buffer, while 0E4DH records the cursor/line position state.
; 0E4EH-0E4FH saves the CU_FIX input position. 0E50H-0E67H holds a status byte per row: the
; number of characters in the row (bits 0-6) and bit 7 when the text continues on the next row.
; 0E68H-0E6AH is JP to the colour mode's character renderer. 0E6BH is the row length (40H, 20H or
; 10H: 64, 32 or 16 characters); 0E6CH is the character cell width (1, 2 or 4 bytes).
; 0E6DH-0E94H stores the saved cursor glyph/attributes (40 bytes). 0E95H and 0E96H are the ink and
; paper lines used when restoring the cursor cell.
; 0EACH-16ABH is the CPU stack area. The stack grows downward from its high end; paint/fill
; routines use 0B17H as a lower safety limit so a large recursive operation cannot overwrite
; workspace.
; 0C16H-0D04H and 0D26H-0E25H are also editor/file buffers. Routines must preserve the ownership
; convention: the editor may reuse a buffer only when no cassette operation has it open.
; Editor input is device-class routed. The keyboard interrupt writes a translated code to 0BE9H
; and the editor consumes it, updating cursor coordinates, row descriptors, and video RAM through
; the active mode.
; When switching video modes, recompute row length and character width and rebuild row
; descriptors; retaining a 40-column descriptor table in a 16-colour mode produces incorrect
; cursor and wrap addresses.

; =============================================================================
; BASIC WORKSPACE AND TOKENIZED PROGRAM FORMAT
; =============================================================================
; BASIC work variables occupy 1700H-19EFH. 1700H flags TRACE (bit 0), suppress-OK (bit 1), running
; (bit 2), and file-open (bit 3).
; 1701H pending-value type is 01 string or 03 number; 1702H is the conditional-execution flag;
; 1704H holds the byte after RST18; 1705H is function class; 1706H is the selected device number.
; 1707H AUTORUN is FF when an autorun request is pending. 1708H is symbol type; 1709H-170BH hold
; RND state. 170CH current-line, 170EH next-line, and 1710H next-statement pointers walk the
; tokenized program.
; 1712H-1714H are DATA line and byte pointers; 1716H is the INPUT data pointer; 1718H points to
; the next RST18 code; 171AH snapshots the BASIC stack pointer.
; 1720H VLOMEM is the low-memory/base boundary; 1722H is program/TEXT start; 1724H is the end of
; the chained symbol area; 1726H TOP is the next free symbol byte; 172AH holds the current sound
; PITCH.
; 1732H-1830H is the command buffer. 1831H-192FH is the INPUT buffer. 19C0H-19C6H and 19C7H-19D0H
; are floating-point X and Y registers.
; 19CEH-19DEH holds the current filename; 19DFH-19EEH is the cassette header workspace. 19EFH is
; reserved by the ROM, so user/free U0 allocation starts after it.
; A stored BASIC line begins with its byte length, then a two-byte binary line number, then
; tokenized text, and an FF line terminator. A 00 length marks the end of the program.
; The BASIC evaluation stack grows downward from HI-MEM. Each element starts with a type marker,
; allowing numeric and string values to share the stack while variable-length payloads are
; addressed relative to that marker.
; The tokenizer and statement handlers exchange pointers rather than source strings: current byte,
; next statement, DATA, INPUT, and RST18 pointers must remain consistent when a handler skips or
; consumes a clause.

; =============================================================================
; DEVICE CLASSES AND RST30 DISPATCH SEMANTICS
; =============================================================================
; The eight device classes are video, keyboard, editor, sound, printer, cassette, cards, and
; connector/slot selection. Their input selector bytes are U0 0B00H-0B07H and output selector
; bytes U0 0B08H-0B0FH.
; The documented default selector values are input FF, 01, 02, FF, FF, 05, 06, and a
; connector-select value; output FF, FF, 02, FF, 04, 05, 06, and FF or a serial slot.
; The function byte after RST30 encodes class and direction, so BASIC and editor code can use the
; same bridge for console, printer, tape, sound, and card operations without knowing the concrete
; device routine address.
; Routine number 0 is the class interrupt hook, 1 is character transfer, and 2 is block transfer.
; A block call commonly receives a pointer/count pair in registers or workspace and returns a
; count or error code according to the class.
; Character input returns the translated character or a no-data indication; character output
; consumes the character and may block until the selected device accepts it. Callers should test
; the documented carry/error convention before advancing a BASIC pointer.
; Card dispatch first selects the card through port 03 bits 7-6 and then accesses the card's USART
; or IOMEM. Connector selection is separate from the logical cards class because it controls which
; physical slot is presented in the EXT lower half.
; The dispatcher may change the current page and shared port mirrors. RST30 callers therefore
; return through the bridge and must not assume a page, AF, or device-selection register survives
; a failed operation.
; Interrupt entry and device calls share INT-DES, IRQ-STAT, INT-FLAG, and the 0B41H tail. A
; routine that masks a source should restore the prior active-low mask rather than blindly
; enabling all devices.

; =============================================================================
; SOUND AND SERIAL CLOCK CONTRACT
; =============================================================================
; The 12-bit PITCH divider is written as high nibble in port 05 bits 3-0 and low byte in port 04.
; The usable divisor is 4096 minus PITCH; zero divisor is not a valid operating point.
; The divider output is 3125/(4096-PITCH) kHz. For serial cards the clock is 1562500/(4096-PITCH)
; Hz, and the tone/IRQ output is 195312.5/(4096-PITCH) Hz.
; Port 05 bit 4 enables the sound output and bit 5 enables sound interrupts. Port 06 bits 6-2
; select volume. The ROM stores the same fields in 0B12H and 0B13H.
; 0B14H SOUND-ACT and 0BEFH duration counter let the periodic interrupt terminate a timed tone.
; 0B15H TONE-REPLACE controls whether a new tone takes over immediately.
; 0B69H BAUD encodes 110, 150, 300, 600, 1200, 2400, 4800, 9600, and 19200 baud as values 00H
; through 08H.
; 0B6AH FORMAT defaults to EEH: two stop bits, no parity, eight data bits, and a 16-times clock.
; Serial initialization translates BAUD and FORMAT into the selected USART command/mode registers.
; Sound or cassette activity changes the shared divider. 0B71H SER-OK is cleared only when the
; divider remains synchronized for serial; serial code must reprogram or reject a transfer after
; an invalidating device operation.
; A sound routine should preserve the port-05 high-nibble and motor bits while changing PITCH or
; sound enables. Direct port writes that omit the mirror can silently stop tape motors or leave
; the interrupt mask inconsistent.

; =============================================================================
; CASSETTE SIGNAL, FRAMING, AND CRC CONTRACT
; =============================================================================
; Cassette input is sampled at port 59 bit 5; output is generated by toggling port 50. The left
; and right motor controls are port 05 bits 6 and 7 and are routed by REMRED at 0B6CH.
; The tape front-end records a header block followed by one or more data blocks. A block
; identifies its type, sector number, end marker, protection value, payload length, and CRC; the
; final block has an FF end marker.
; MUDDLE at 0B6FH-0B70H seeds the checksum/CRC transformation. Matching the seed is part of the
; protection check, so VERIFY and protected loads must not overwrite it before the header is
; accepted.
; VERIFY at 0BF1H selects compare mode: the reader decodes tape data into its buffer and compares
; it with the destination instead of storing it. EOF at 0B6EH is set only after the final block
; has been consumed.
; Buffered mode accumulates a sector in 0C16H-0D04H or 0D26H-0E25H and updates the next-byte
; pointer/count fields. Unbuffered mode streams bytes while still maintaining the header,
; protection, and error state.
; The tape interrupt temporarily replaces the vector byte at 0038H and saves its original first
; byte at 0BF2H. Every exit path, including checksum or motor errors, must restore that byte and
; the previous interrupt/page state.
; Input and output error bytes at 0D0BH and 0E2AH are sticky for the current operation. A caller
; should inspect them before closing the file or advancing the BASIC program pointer.
; The border save at 0BF0H is part of the user-visible tape contract: cassette routines may change
; border colour while synchronizing and restore it after motors stop.

; =============================================================================
; CALLER-SAFE STATE AND ERROR HANDLING
; =============================================================================
; ROM entry points generally preserve the mapper only through the RAM bridge or their documented
; return path. A direct SYS/EXT call must establish the expected page and restore it before
; returning to BASIC or the editor.
; Shared state includes port mirrors, interrupt masks, tape buffers, cursor/video variables, and
; BASIC pointers. Treat these as live workspaces rather than constants: interrupts can update them
; between any two instructions unless the source is masked.
; STOP-FLAG is the common cooperative cancellation mechanism. Long loops should poll it at a safe
; point, restore hardware state, and return the class-specific error rather than jumping directly
; to warm reset.
; Cassette and serial errors are represented in workspace bytes and often leave the carry/error
; result set at the API boundary. Callers must not assume a failed block consumed the requested
; count.
; BASIC handlers must update current-line/current-statement and DATA/INPUT pointers only after
; successful parsing or transfer. On syntax, type, device, or tape error, preserve enough state
; for the error reporter to identify the current statement.
; The stack, U0 buffers, and HI-MEM boundary are shared by graphics and BASIC. Before reserving a
; temporary buffer, compare its end with HI-MEM and the paint stack floor at 0B17H-0B18H.
; Use the ROM image as byte authority when a prose map and a disassembly label disagree. The
; physical bank/offset is authoritative for annotations; CPU addresses and book names are
; explanatory views.

; =============================================================================
; SYMBOLS USED BY THIS LISTING
; =============================================================================
; U0 RAM cells and system variables referenced below. Names follow the workspace notes
; above; addresses whose meaning is not documented stay numeric in the code.
P_SAVE             EQU 0003H              ; saved port-02 page map (written by every page switch)
USRTAB             EQU 0021H              ; seven USR/EXT subroutine addresses
IO_ASSIGN_IN       EQU 0B00H              ; input device assignment bytes, one per class
IO_ASSIGN_OUT      EQU 0B08H              ; output device assignment bytes, one per class
INT_DES            EQU 0B10H              ; active-low interrupt source mask
PORT03_MIRROR      EQU 0B11H              ; copy of port 03: card select (7-6), keyboard row (3-0)
PORT05_MIRROR      EQU 0B12H              ; copy of port 05: motors, sound enables, pitch high nibble
PORT06_MIRROR      EQU 0B13H              ; copy of port 06: STROBE, volume, colour mode
SOUND_ACT          EQU 0B14H              ; FFH while a timed tone is playing
TONE_REPLACE       EQU 0B15H              ; FFH: a new tone replaces the current one
STOP_FLAG          EQU 0B16H              ; FFH after CTRL+ESC (cooperative break)
PAINT_STACK_MIN    EQU 0B17H              ; lowest stack address PAINT may use
HI_MEM             EQU 0B19H              ; highest usable RAM address
TIME               EQU 0B1DH              ; software clock incremented by the interrupt
IRQ_STAT           EQU 0B1FH              ; interrupt service enables (cursor, sound, cards)
INT_FLAG           EQU 0B20H              ; FFH while the interrupt routine owns shared state
WARM_FLAG          EQU 0B21H              ; FFH during a warm reset
COLD_FLAG          EQU 0B22H              ; cold-reset request, consumed by initialization
RST30_BRIDGE_RET   EQU 0B37H              ; U0 RST 30H bridge return (restores page and AF)
IRQ_BRIDGE_TAIL    EQU 0B41H              ; U0 interrupt return tail (page, AF, EI, RET)
L_MODE             EQU 0B4BH              ; pixel combine mode: 0 put, 1 OR, 2 AND, 3 XOR
L_STYLE            EQU 0B4CH              ; line style index
INK                EQU 0B4DH              ; logical ink colour
PAPER              EQU 0B4EH              ; logical paper colour
BORDER             EQU 0B4FH              ; border colour (I.G.R.B in bits 7,5,3,1)
V_FLAG             EQU 0B50H              ; bit 0: skip ink pixels, bit 1: skip paper pixels
KB_PICTURE         EQU 0B51H              ; current keyboard matrix image
KB_OLD_PIC         EQU 0B5BH              ; previous keyboard matrix image
DELAY_KEY          EQU 0B65H              ; key repeat delay, 20 ms units
LOCK_KEY           EQU 0B66H              ; modifier lock state
RATE_KEY           EQU 0B67H              ; key repeat period, 20 ms units
HOLD_KEY           EQU 0B68H              ; FFH: CTRL+P hold disabled
SER_OK             EQU 0B71H              ; 00H while the divider is set up for serial
COLOR_MODE         EQU 0B73H              ; current mode: 00H 2, 01H 4, 02H 16 colours
B_STAT             EQU 0B74H              ; pen state: FFH down, 00H up
PIXEL_MASK         EQU 0B75H              ; mask of the beam pixel in its video byte
VID_ADDR           EQU 0B76H              ; current video RAM address
X_LOGICAL          EQU 0B78H              ; logical beam X
Y_LOGICAL          EQU 0B7AH              ; logical beam Y
X_PHYSICAL         EQU 0B7CH              ; physical beam X
Y_PHYSICAL         EQU 0B7EH              ; physical beam Y
CHAR_PIXEL_W       EQU 0B82H              ; physical units per pixel: 2, 4 or 8
LINE_PATTERN       EQU 0B83H              ; rotating line-style bit pattern
LINE_STEP_1        EQU 0B84H              ; line stepper entry used when the error term is negative
LINE_STEP_2        EQU 0B86H              ; line stepper entry used when the error term is positive
PAINT_SP_SAVE      EQU 0B88H              ; SP saved on PAINT entry
PAINT_TARGET       EQU 0B8AH              ; PAINT: colour being replaced, as a byte pattern
PAINT_SPAN         EQU 0B8BH              ; PAINT: C = mask, B = bytes to the right edge
PAINT_ADDR         EQU 0B8DH              ; PAINT: video address being scanned
PAINT_WIDTH        EQU 0B8FH              ; PAINT: parent run pixels left to scan
PAINT_RECORD       EQU 0B91H              ; PAINT: width word of the run being scanned
PAPER_PATTERN      EQU 0B93H              ; PAPER as a byte pattern
INK_PATTERN        EQU 0B94H              ; INK as a byte pattern (PAINT: INK XOR target)
KEY_PENDING        EQU 0BE5H              ; FFH: a translated key waits in KEY_CODE
HOLD_STATE         EQU 0BE6H              ; FFH while CTRL+P hold is active
KEY_LOCK_ACT       EQU 0BE7H              ; FFH while LOCK is held after setting a lock mode
KEY_MODIFIER       EQU 0BE8H              ; current modifier 00/02/04/08H
KEY_CODE           EQU 0BE9H              ; translated key code
KEY_DELAY_CNT      EQU 0BEAH              ; repeat delay counter
KEY_RATE_CNT       EQU 0BEBH              ; repeat rate counter
KEY_DIFF_ADDR      EQU 0BECH              ; matrix address of the changed key
KEY_DIFF_MASK      EQU 0BEEH              ; single changed matrix bit
TONE_DURATION      EQU 0BEFH              ; remaining timed-tone duration
CAS_OUT_NAME       EQU 0D15H              ; output file name
CU_BLINK           EQU 0E48H              ; cursor blink counter
CU_Y               EQU 0E49H              ; cursor row (1-24)
CU_X               EQU 0E4AH              ; cursor column (1-ED_ROW_LEN)
ED_LINE_PTR        EQU 0E4BH              ; pointer into the ASCII line buffer
CU_STATE           EQU 0E4DH              ; 00H, 80H CU_FIX set, 01H reading a line
CU_SAVED_POS       EQU 0E4EH              ; CU_FIX position: row, column
ED_ROW_DESC        EQU 0E50H              ; row status bytes (row r at 0E4FH + r)
ED_MODE_VECTOR     EQU 0E68H              ; JP to the colour mode's renderer
ED_ROW_LEN         EQU 0E6BH              ; characters per row: 64, 32 or 16
ED_CHAR_WIDTH      EQU 0E6CH              ; bytes per character cell: 1, 2 or 4
CU_SAVE_AREA       EQU 0E6DH              ; saved glyph/attributes under the cursor
CU_INK_LINE        EQU 0E95H              ; ink XOR paper pattern for drawing text
CU_PAPER_LINE      EQU 0E96H              ; paper pattern for drawing and clearing
STACK_TOP          EQU 16ACH              ; initial Z80 stack pointer (stack grows down)
BASIC_FLAGS        EQU 1700H              ; TRACE, suppress-OK, running, file-open bits
NEW_PENDING        EQU 1703H              ; non-zero: clear the program at the prompt
FUNC_CLASS         EQU 1705H              ; function class
TRACE_CLASS        EQU 1706H              ; TRACE output class (TRACE #n)
RND_STATE          EQU 1709H              ; RND generator state
CUR_LINE           EQU 170CH              ; current program line pointer
NEXT_LINE          EQU 170EH              ; next program line pointer
NEXT_STMT          EQU 1710H              ; next statement pointer
DATA_LINE          EQU 1712H              ; DATA line pointer
DATA_PTR           EQU 1714H              ; DATA byte pointer
BASIC_SP           EQU 171AH              ; BASIC stack pointer snapshot
TEMP_PTR           EQU 171CH              ; tokenizer match start; line insert source
VLOMEM             EQU 1720H              ; low-memory/base boundary
TEXT_START         EQU 1722H              ; start of the BASIC program
SYMBOL_END         EQU 1724H              ; end of the chained symbol area
SYMBOL_TOP         EQU 1726H              ; next free symbol byte
CMD_BUFFER         EQU 1732H              ; command line buffer
INPUT_BUFFER       EQU 1831H              ; INPUT buffer

; SYS ROM routines and tables defined in TVC12_D3.64K.asm; both halves of the SYS bank are
; visible together whenever SYS is mapped.
BASIC_DEF                      EQU E002H
BASIC_DIM                      EQU E053H
BASIC_ELSE                     EQU E104H
BASIC_END                      EQU E10EH
BASIC_EXT                      EQU E117H
BASIC_FOR                      EQU E15CH
BASIC_INPUT                    EQU E1CBH
BASIC_IMPLICIT_LET             EQU E3BCH
BASIC_READ                     EQU E21BH
BASIC_IF                       EQU E2EEH
BASIC_ON                       EQU E332H
BASIC_GOSUB                    EQU E382H
BASIC_GOTO                     EQU E3B2H
BASIC_LET                      EQU E3C1H
BASIC_LOMEM                    EQU E452H
BASIC_NEXT                     EQU E4B6H
BASIC_OUT                      EQU E542H
BASIC_POKE                     EQU E553H
BASIC_LPRINT                   EQU E570H
BASIC_PRINT                    EQU E573H
BASIC_RANDOMIZE                EQU E6C7H
RND_STIR                       EQU E6D8H
BASIC_RESTORE                  EQU E6F4H
BASIC_RETURN                   EQU E70FH
BASIC_GRAPHICS                 EQU E733H
BASIC_PLOT                     EQU E754H
BASIC_SET                      EQU E790H
BASIC_SOUND                    EQU E833H
BASIC_CLOSE                    EQU E89BH
BASIC_OPEN                     EQU E8C9H
BASIC_GET                      EQU E910H
BASIC_LOAD                     EQU E951H
BASIC_SAVE                     EQU E982H
BASIC_VERIFY                   EQU E9D3H
EVAL_NUMERIC_ARGUMENT          EQU EA68H
RST18_CONST                    EQU EA82H
RST18_PUSH_Y                   EQU EA9AH
RST18_PUSH_X                   EQU EA9FH
RST18_POP_Y                    EQU EABEH
RST18_POP_X                    EQU EAC3H
RST18_SET_Y                    EQU EACDH
RST18_SET_X                    EQU EAD2H
BASIC_FREE                     EQU EC4CH
FN_REC_VERNUM                  EQU F094H
FP_SUB                         EQU F48EH
FP_ADD                         EQU F493H
FP_MUL                         EQU F512H
FP_DIV                         EQU F5FBH
FP_NEGATE                      EQU F726H
ASCII_TO_FP                    EQU F914H
DISCARD_NUMBER                 EQU FA1BH
DUP_NUMBER                     EQU FA92H
STACK_NUMBER_TO_INTEGER        EQU FAC3H
STORE_NUMBER_VAR               EQU FB28H
FOLD_CASE_DE                   EQU FBBFH
POP_LINE_NUMBER_FIND           EQU FBDEH
CHANNEL_ONLY                   EQU FBECH
CHANNEL_ONLY_C                 EQU FBEEH
MESSAGE_COLOURS                EQU FC18H
CLOSE_TAPE_FILES               EQU FC3EH
GET_TOKEN                      EQU FC43H
CHECK_MEMORY_256               EQU FC8EH
ERROR_NOT_UNDERSTOOD           EQU FD5AH
PRINT_INLINE_TEXT              EQU FE79H
PRINT_NEWLINE_CLR              EQU FE8EH
PRINT_CRLF                     EQU FE93H
PRINT_CHAR                     EQU FE9AH
PRINT_NUMBER_TEXT              EQU FEC1H
PRINT_SPACE                    EQU FEC7H
LIST_TEXT                      EQU FEDDH
PRINT_INTEGER_HL               EQU FF19H
PRINT_INTEGER_B                EQU FF1BH
BASIC_LINE_INPUT               EQU FF4FH
CHECK_STOP_FLAG                EQU FF9DH
LFFA3                          EQU FFA3H
STOP_FROM_ERROR                EQU FFA3H
CALL_EXTENSION_HL              EQU FFF0H

ORG C000H, SYS0, 0000H


; -----------------------------------------------------------------------------
; RESET VECTOR
; -----------------------------------------------------------------------------
;
; Transfers control from the Z80 reset address to the BASIC system initializer.
;
; At power-on the SYS ROM is mapped into page 0, so the processor fetches this instruction at CPU
; address 0000H. The same physical byte normally appears at C000H when SYS occupies page 3.
;
; The target is written as BASIC_COLD_START@SYS0 because execution is still using the
; page-0 SYS mapping. It is the page-0 alias of BASIC_COLD_START at C229H.
;
; Entry:
;   PC = 0000H after reset, with SYS mapped into page 0.
;
; Exit:
;   Control transfers to BASIC_COLD_START through its 0229H alias.
;
; Effects:
;   Begins machine initialization.
; -----------------------------------------------------------------------------
RESET_VECTOR:
    JP BASIC_COLD_START@SYS0

; -----------------------------------------------------------------------------
; BCD DIGIT MULTIPLICATION TABLE
; -----------------------------------------------------------------------------
;
; BCD products for decimal digits 0 through 9.
;
; This is a 10 by 10 multiplication table. Rows select one decimal digit and columns select the
; other. Each result is stored as packed BCD rather than ordinary binary, so the product of 7 and
; 8 appears as 56H.
; -----------------------------------------------------------------------------
BCD_MULTIPLICATION_TABLE:
    DB 00H, 00H, 00H, 00H, 00H, 00H, 00H, 00H, 00H, 00H, 00H, 01H, 02H, 03H, 04H, 05H ; |................|
    DB 06H, 07H, 08H, 09H, 00H, 02H, 04H, 06H, 08H, 10H, 12H, 14H, 16H, 18H, 00H, 03H ; |................|
    DB 06H, 09H, 12H, 15H, 18H, 21H, 24H, 27H, 00H, 04H, 08H, 12H, 16H, 20H, 24H, 28H ; |.....!$'..... $(|
    DB 32H, 36H, 00H, 05H, 10H, 15H, 20H, 25H, 30H, 35H, 40H, 45H, 00H, 06H, 12H, 18H ; |26.... %05@E....|
    DB 24H, 30H, 36H, 42H, 48H, 54H, 00H, 07H, 14H, 21H, 28H, 35H, 42H, 49H, 56H, 63H ; |$06BHT...!(5BIVc|
    DB 00H, 08H, 16H, 24H, 32H, 40H, 48H, 56H, 64H, 72H, 00H, 09H, 18H, 27H, 36H, 45H ; |...$2@HVdr...'6E|
    DB 54H, 63H, 72H, 81H                                                             ; |Tcr.|

; -----------------------------------------------------------------------------
; BASIC STATEMENT DISPATCH TABLE
; -----------------------------------------------------------------------------
;
; Jump table for primary BASIC statement tokens.
;
; The table contains little-endian handler addresses for BASIC statement tokens from FFH down to
; D0H. The entries cover line termination and REM, followed by DATA, CLOSE, CLS, CONTINUE, DEF,
; DELETE, DIM, ELSE, END, FOR, GET, GOSUB, GOTO, GRAPHICS, IF, INPUT, LET, LIST, LLIST, LOAD,
; LOMEM, NEW, NEXT, OK, ON, OPEN, OUTPUT, OUT, PLOT, POKE, PRINT, RANDOMIZE, READ, RESTORE,
; RETURN, RUN, SAVE, SET, SOUND, STOP, TRACE, VERIFY, EXT, and LPRINT.
; -----------------------------------------------------------------------------
BASIC_STATEMENT_JUMP_TABLE:
    DW BASIC_REM_ENTRY                    ; FFH (no keyword)
    DW BASIC_REM_ENTRY                    ; FEH !
    DW BASIC_NEXT_STATEMENT               ; FDH :
    DW BASIC_REM_ENTRY                    ; FCH REM
    DW BASIC_DATA_ENTRY                   ; FBH DATA
    DW BASIC_CLOSE                              ; FAH CLOSE
    DW BASIC_CLS                          ; F9H CLS
    DW BASIC_CONTINUE                     ; F8H CONTINUE
    DW BASIC_DEF                              ; F7H DEF
    DW BASIC_DELETE                     ; F6H DELETE
    DW BASIC_DIM                              ; F5H DIM
    DW BASIC_ELSE                              ; F4H ELSE
    DW BASIC_END                              ; F3H END
    DW BASIC_FOR                          ; F2H FOR
    DW BASIC_GET                              ; F1H GET
    DW BASIC_GOSUB                        ; F0H GOSUB
    DW BASIC_GOTO                         ; EFH GOTO
    DW BASIC_GRAPHICS                     ; EEH GRAPHICS
    DW BASIC_IF                           ; EDH IF
    DW BASIC_INPUT                        ; ECH INPUT
    DW BASIC_LET                          ; EBH LET
    DW BASIC_LIST                         ; EAH LIST
    DW BASIC_LLIST_ENTRY                  ; E9H LLIST
    DW BASIC_LOAD                         ; E8H LOAD
    DW BASIC_LOMEM                              ; E7H LOMEM
    DW BASIC_NEW                          ; E6H NEW
    DW BASIC_NEXT                         ; E5H NEXT
    DW BASIC_COMMAND_LOOP                 ; E4H OK
    DW BASIC_ON                              ; E3H ON
    DW BASIC_OPEN                         ; E2H OPEN
    DW BASIC_PRINT                        ; E1H OUTPUT
    DW BASIC_OUT                          ; E0H OUT
    DW BASIC_PLOT                         ; DFH PLOT
    DW BASIC_POKE                         ; DEH POKE
    DW BASIC_PRINT                        ; DDH PRINT
    DW BASIC_RANDOMIZE                              ; DCH RANDOMIZE
    DW BASIC_READ                              ; DBH READ
    DW BASIC_RESTORE                              ; DAH RESTORE
    DW BASIC_RETURN                       ; D9H RETURN
    DW BASIC_RUN                          ; D8H RUN
    DW BASIC_SAVE                         ; D7H SAVE
    DW BASIC_SET                          ; D6H SET
    DW BASIC_SOUND                        ; D5H SOUND
    DW LFFA3                              ; D4H STOP
    DW BASIC_TRACE                        ; D3H TRACE
    DW BASIC_VERIFY                              ; D2H VERIFY
    DW BASIC_EXT                              ; D1H EXT
    DW BASIC_LPRINT                              ; D0H LPRINT

; -----------------------------------------------------------------------------
; RST 18H ARITHMETIC DISPATCH TABLE
; -----------------------------------------------------------------------------
;
; Jump table for RST 18H arithmetic operations 0 through 14.
;
; Each little-endian address selects one operation in the BASIC arithmetic-stack interpreter. Most
; operations consume or produce a nine-byte stack value addressed by IY.
;
; Note:
;   Operations 0-3 perform add, divide, multiply, and subtract on the top two stack values and
;   advance IY by nine bytes. Operation 4 negates the top value. Operations 5-11 move numbered
;   constants or the X and Y arithmetic registers to and from the stack. Operation 12 copies the
;   top value down one slot, operation 13 stores the top value at HL, and operation 14 evaluates a
;   function argument onto the stack.
; -----------------------------------------------------------------------------
RST18_JUMP_TABLE:
    DW FP_ADD                           ; op 00H ADD: x + y
    DW FP_DIV                           ; op 01H DIV: x / y
    DW FP_MUL                           ; op 02H MUL: x * y
    DW FP_SUB                           ; op 03H SUB: x - y
    DW FP_NEGATE                        ; op 04H NEG: -y
    DW RST18_CONST                      ; op 05H CONST: push constant n (the next byte)
    DW RST18_PUSH_X                     ; op 06H PUSH_X: push FP_X
    DW RST18_PUSH_Y                     ; op 07H PUSH_Y: push FP_Y
    DW RST18_SET_X                      ; op 08H SET_X: FP_X = y, kept
    DW RST18_SET_Y                      ; op 09H SET_Y: FP_Y = y, kept
    DW RST18_POP_X                      ; op 0AH POP_X: FP_X = y, dropped
    DW RST18_POP_Y                      ; op 0BH POP_Y: FP_Y = y, dropped
    DW DUP_NUMBER                       ; op 0CH DUP: push a copy of y
    DW STORE_NUMBER_VAR                 ; op 0DH STORE: pop y into the variable at HL
    DW EVAL_NUMERIC_ARGUMENT            ; op 0EH ARG: push a "(" expression ")"

; -----------------------------------------------------------------------------
; INTELLIGENT SOFTWARE COPYRIGHT
; -----------------------------------------------------------------------------
;
; Copyright text embedded between the RST 18H table and the numeric constants.
;
; The bytes contain the ASCII text Copyright (c) 1984 Intelligent Software Ltd.
; -----------------------------------------------------------------------------
INTELLIGENT_SOFTWARE_COPYRIGHT:
    DB 43H, 6FH, 70H, 79H, 72H, 69H, 67H, 68H, 74H, 20H, 28H, 63H, 29H, 20H, 31H, 39H ; |Copyright (c) 19|
    DB 38H, 34H, 20H, 20H, 49H, 6EH, 74H, 65H, 6CH, 6CH, 69H, 67H, 65H, 6EH, 74H, 20H ; |84  Intelligent |
    DB 53H, 6FH, 66H, 74H, 77H, 61H, 72H, 65H, 20H, 4CH, 74H, 64H                     ; |Software Ltd|

; -----------------------------------------------------------------------------
; NUMBERED FLOATING-POINT CONSTANTS
; -----------------------------------------------------------------------------
; Forty constants for RST 18H CONST n (RST18_CONST in D3), 7 bytes each:
; the guard byte, five mantissa bytes (lowest first) and the sign/exponent
; byte, as a stack number without its type and overflow bytes. Entries 5-8,
; 12-16 and 18-23 are the coefficients of the ATN, EXP and LOG
; approximations (c5 .. c23 there); 25-29 are the SIN series coefficients,
; tuned versions of -1/3!, 1/5!, -1/7!, 1/9!, -1/11!.
; -----------------------------------------------------------------------------
NUMBERED_FP_CONSTANTS:
    DB 00H, 00H, 00H, 00H, 00H, 50H, 3FH ;  0: 5.00000000000E-1 (.5)
    DB 00H, 00H, 00H, 00H, 00H, 10H, 40H ;  1: 1.00000000000E+0 (1)
    DB 31H, 24H, 19H, 49H, 79H, 26H, 3FH ;  2: 2.67949192431E-1 (TAN 15deg)
    DB 57H, 07H, 08H, 05H, 32H, 17H, 40H ;  3: 1.73205080757E+0 (SQR 3)
    DB 69H, 75H, 80H, 50H, 20H, 73H, 3FH ;  4: 7.32050807569E-1 (SQR 3 - 1)
    DB 74H, 48H, 34H, 08H, 40H, 14H, C0H ;  5: -1.44008344874E+0 (ATN c5)
    DB 98H, 88H, 84H, 26H, 00H, 72H, BFH ;  6: -7.20026848898E-1 (ATN c6)
    DB 19H, 89H, 03H, 25H, 20H, 43H, 40H ;  7: 4.32025038919E+0 (ATN c7)
    DB 99H, 45H, 58H, 22H, 52H, 47H, 40H ;  8: 4.75222584599E+0 (ATN c8)
    DB 07H, 38H, 96H, 88H, 85H, 86H, 3FH ;  9: 8.68588963807E-1 (2/LN 10)
    DB 00H, 00H, 00H, 00H, 51H, 11H, 40H ; 10: 1.15100000000E+0 (LN10/2 = #10 + #11)
    DB 23H, 70H, 49H, 46H, 25H, 29H, 3CH ; 11: 2.92546497023E-4
    DB 06H, 95H, 88H, 64H, 44H, 50H, 42H ; 12: 5.04464889506E+2 (EXP c12)
    DB 63H, 75H, 99H, 82H, 00H, 14H, 41H ; 13: 1.40082997563E+1 (EXP c13)
    DB 16H, 65H, 64H, 73H, 28H, 33H, 3EH ; 14: 3.32873646516E-2 (EXP c14)
    DB 01H, 79H, 97H, 92H, 08H, 10H, 43H ; 15: 1.00892977901E+3 (EXP c15)
    DB 97H, 10H, 08H, 94H, 20H, 11H, 42H ; 16: 1.12094081097E+2 (EXP c16)
    DB 99H, 92H, 50H, 58H, 02H, 23H, 40H ; 17: 2.30258509299E+0 (LN 10)
    DB 90H, 37H, 14H, 68H, 15H, 29H, C0H ; 18: -2.91568143790E+0 (LOG c18)
    DB 57H, 15H, 49H, 03H, 63H, 31H, 40H ; 19: 3.16303491557E+0 (LOG c19)
    DB 78H, 14H, 60H, 81H, 35H, 67H, BFH ; 20: -6.73581601478E-1 (LOG c20)
    DB 42H, 95H, 06H, 04H, 07H, 10H, C1H ; 21: -1.00704069542E+1 (LOG c21)
    DB 21H, 40H, 81H, 69H, 96H, 16H, 41H ; 22: 1.69669814021E+1 (LOG c22)
    DB 67H, 54H, 04H, 80H, 90H, 81H, C0H ; 23: -8.19080045467E+0 (LOG c23)
    DB 07H, 38H, 96H, 88H, 85H, 86H, 3FH ; 24: 8.68588963807E-1 (2/LN 10)
    DB 88H, 60H, 66H, 66H, 66H, 16H, BFH ; 25: -1.66666666088E-1 (about -1/3!)
    DB 56H, 20H, 07H, 33H, 33H, 83H, 3DH ; 26: 8.33333072056E-3 (about 1/5!)
    DB 31H, 82H, 32H, 08H, 84H, 19H, BCH ; 27: -1.98408328231E-4 (about -1/7!)
    DB 78H, 06H, 71H, 39H, 52H, 27H, 3AH ; 28: 2.75239710678E-6 (about 1/9!)
    DB 60H, 40H, 46H, 83H, 86H, 23H, B8H ; 29: -2.38683464060E-8 (about -1/11!)
    DB 00H, 00H, 00H, 07H, 36H, 22H, 3FH ; 30: 2.23607000000E-1 (SQR start value: #30 + #31 * m)
    DB 00H, 00H, 00H, 27H, 44H, 89H, 3FH ; 31: 8.94427000000E-1
    DB 17H, 60H, 76H, 27H, 62H, 31H, 3FH ; 32: 3.16227766017E-1 (1/SQR 10)
    DB 31H, 51H, 79H, 57H, 29H, 57H, 41H ; 33: 5.72957795131E+1 (180/PI)
    DB 59H, 53H, 26H, 59H, 41H, 31H, 40H ; 34: 3.14159265359E+0 (PI)
FP_CONST_PI_2:
    DB 79H, 26H, 63H, 79H, 70H, 15H, 40H ; 35: 1.57079632679E+0 (PI/2)
FP_CONST_PI_3:
    DB 20H, 51H, 75H, 19H, 47H, 10H, 40H ; 36: 1.04719755120E+0 (PI/3)
FP_CONST_PI_6:
    DB 98H, 55H, 77H, 98H, 35H, 52H, 3FH ; 37: 5.23598775598E-1 (PI/6)
    DB 00H, 00H, 00H, 80H, 76H, 32H, 44H ; 38: 3.27680000000E+4 (32768)
    DB 00H, 99H, 99H, 99H, 99H, 99H, 7EH ; 39: 9.99999999900E+62 (the largest number)

; -----------------------------------------------------------------------------
; SYSTEM INITIALIZATION
; -----------------------------------------------------------------------------
;
; Initializes the TVC after power-on and selects the warm- or cold-reset path.
;
; Initialization disables maskable interrupts, selects Z80 interrupt mode 1, establishes temporary
; SYS and EXTH mappings, clears the palette, programs the 6845 CRT controller, and decides whether
; destructive RAM tests are required.
;
; The EXTH routine at F13DH checks the RAM-resident U0 system stubs and WARM-FLAG. Its result is
; returned in the alternate accumulator and combined with COLD-FLAG at 0B22H. A valid U0 image
; permits warm reset; damaged U0 state or an explicit cold-reset request forces memory testing.
;
; Cold initialization tests U0, video RAM, U1, U2, and optional U3 RAM. U0 failure is fatal and
; produces a flashing border. The highest usable address discovered in U1/U2 is stored in HI-MEM
; at 0B19H. Warm initialization skips these destructive tests and uses a delay loop that allows a
; second RESET press to force the cold path.
;
; Entry:
;   Entered from RESET_VECTOR with SYS available through its page-0 alias.
;
; Exit:
;   Continues through WARM_RESET and EXTH initialization with RAM availability recorded in system
;   variables and AF'.
;
; Effects:
;   Changes paging and hardware state. The cold path destructively tests and clears RAM.
;
; Destroys:
;   AF, BC, DE, HL, SP, alternate AF, and the current memory mapping.
;
; Note:
;   The bytes at C26AH-C26BH deliberately form overlapping instructions. The cold path executes LD
;   A,08H from C26AH, while the warm-candidate path enters at C26BH and decodes the same 08H byte
;   as EX AF,AF'.
; -----------------------------------------------------------------------------
BASIC_COLD_START:
    DI
    IM 1
    LD A,40H
    OUT (02H),A
    JP LC233@SYS0
; Page-0 SYS continuation: M=40H keeps SYS in page 0, so this lands via the 0233H alias.
LC233:
    LD A,C0H
    OUT (02H),A
    JP F13DH                              ; EXT ROM F13DH RESET_INTEGRITY_CHECK (page 3 now maps EXT)
    LD A,40H

; Memory paging: S U V S page layout.
    OUT (02H),A
    JP C241H

    LD A,50H

; Memory paging: U U V S page layout.
    OUT (02H),A
    XOR A
    LD BC,0460H

    OUT (C),A
    INC C
    DJNZ C249H
    LD HL,CRTC_RESET_VALUES
    LD B,10H

    LD A,B
    DEC A
    OUT (70H),A
    LD A,(HL)
    OUT (71H),A
    INC HL
    DJNZ C253H
    LD A,80H

; Port 06 = 80H: 2-colour mode, volume 0, printer STROBE at its idle high level.
    OUT (06H),A
    LD A,(COLD_FLAG)
    INC A
    JR NZ,C26BH
    LD (WARM_FLAG),A
    DB 3EH                                                                            ; |>|

    EX AF,AF'
    INC A
    JR Z,C2BBH
    LD SP,BFFFH
    LD HL,0000H
    CALL MEMORY_TEST
    JR Z,C27FH

    DEC A
    OUT (00H),A
    JR C27AH

    LD SP,STACK_TOP
    LD HL,8000H
    CALL MEMORY_TEST
    JR Z,C28EH
    LD A,88H
    OUT (C),A

    LD A,70H

; Memory paging: U U U S page layout.
    OUT (02H),A
    LD HL,4000H
    CALL MEMORY_TEST
    CALL Z,MEMORY_TEST
    DEC HL
    LD (HI_MEM),HL
    LD A,40H
    OUT (02H),A
    LD SP,BFFFH
    JP LC2A9@SYS0
; Page-0 SYS continuation: M=40H keeps SYS in page 0, so this lands via the 02A9H alias.
LC2A9:
    LD A,80H
    OUT (02H),A
    LD HL,C000H
    CALL MEMORY_TEST_PAGE0@SYS0
    LD A,00H
    JR Z,C2B8H
    DEC A

    EX AF,AF'
    JR WARM_RESET

    LD H,A
    LD L,A

    DEC HL
    LD A,H
    OR L
    JR NZ,C2BDH

; -----------------------------------------------------------------------------
; COMMON RESET CONTINUATION
; -----------------------------------------------------------------------------
;
; Converges the warm and cold reset paths and rebuilds the operating environment.
;
; SYS is restored in page 0, EXTH is selected in page 3, and control passes to EXT_INIT at F000H.
; The extension initializer rebuilds the U0 RAM stubs and initializes expansion-card descriptors
; before returning to SYS.
;
; After EXT_INIT, the routine acknowledges or disables interrupt sources, resets the border and
; printer/audio state, then calls the built-in video, keyboard, sound, and cassette initializers
; through the table at C555H.
;
; Entry:
;   AF' retains the U3 test result on the cold path; user RAM is preserved on the warm path.
;
; Exit:
;   Built-in devices and RAM-resident operating-system support are initialized.
;
; Effects:
;   Changes paging, stack position, I/O ports, and U0 system variables.
; -----------------------------------------------------------------------------
WARM_RESET:
    LD A,40H
    OUT (02H),A
    JP LC2C9@SYS0
; Page-0 SYS continuation: M=40H keeps SYS in page 0, so this lands via the 02C9H alias.
LC2C9:
    LD A,C0H
    OUT (02H),A
    LD SP,STACK_TOP
    JP F000H                              ; EXT ROM F000H EXT_INIT (page 3 now maps EXT)

LC2D3:
    XOR A
    LD (PORT03_MIRROR),A
    OUT (03H),A

; Clear cursor/sound interrupt.
    OUT (07H),A
    OUT (58H),A
    OUT (59H),A
    OUT (5AH),A
    OUT (5BH),A
    OUT (00H),A
    LD (BORDER),A
    LD A,80H
    OUT (06H),A
    LD (PORT06_MIRROR),A
    LD HL,STARTUP_DEVICE_INIT_TABLE
    LD BC,0470H

LC2F5:
    PUSH BC
    LD E,(HL)
    INC HL
    LD D,(HL)
    INC HL
    PUSH HL
    EX DE,HL
    CALL JUMP_HL
    POP HL
    POP BC
    LD A,C

; Memory paging: U U U S page layout.
    OUT (02H),A
    DJNZ LC2F5

; -----------------------------------------------------------------------------
; SIDE-CARTRIDGE AUTOSTART
; -----------------------------------------------------------------------------
;
; Checks for the MOPS cartridge signature and transfers control to the cartridge entry point.
;
; The side cartridge is mapped into page 3 and its first four bytes are compared with the ASCII
; signature MOPS stored at C334H. If all bytes match, HL has advanced to cartridge offset 0004H
; and JP (HL) starts the cartridge immediately after the signature.
;
; If the signature is absent, the normal SYS mapping is restored, the mapping byte is saved in
; P-SAVE at 0003H, interrupts are enabled, and startup continues at BASIC_INIT.
;
; Exit:
;   Transfers to cartridge offset 0004H on success; otherwise continues normal BASIC startup.
;
; Effects:
;   Temporarily maps the side cartridge and may transfer control outside the system ROM.
; -----------------------------------------------------------------------------
CARTRIDGE_AUTOSTART:
    LD A,60H
    OUT (02H),A
    JP LC30D@SYS0
; Page-0 SYS continuation: M=60H keeps SYS in page 0, so this lands via the 030DH alias.
LC30D:
    LD A,20H

; Memory paging: S U U C page layout.
    OUT (02H),A
    LD HL,C000H
    LD DE,0334H
    LD B,04H

LC319:
    LD A,(DE)
    CP (HL)
    JR NZ,LC322
    INC DE
    INC HL
    DJNZ LC319

; JUMP_HL - Transfers control to the address in HL.
; Entry: HL = target address
; Exit: Control continues at the address in HL.
; Effects: Does not return by itself.
JUMP_HL:
    JP (HL)

LC322:
    LD A,60H
    OUT (02H),A
    JP LC329

LC329:
    LD A,70H

; Memory paging: U U U S page layout.
    OUT (02H),A
    LD (P_SAVE),A
    EI
    JP BASIC_INIT

; -----------------------------------------------------------------------------
; MOPS CARTRIDGE SIGNATURE
; -----------------------------------------------------------------------------
;
; Four-byte ASCII signature recognized by the side-cartridge autostart check.
;
; A cartridge beginning with MOPS is entered at the byte immediately after this four-character
; signature. The spelling is MOPS, matching the stored bytes 4DH, 4FH, 50H, 53H.
; -----------------------------------------------------------------------------
MOPS_SIGNATURE:
    DB 4DH, 4FH, 50H, 53H                                                             ; |MOPS|
; Page-0 entry to the RAM page test below: called with HL preset while SYS is in page 0
; (M=80H), so the call reaches C338H through its 0338H alias.
MEMORY_TEST_PAGE0:
    PUSH HL
    CALL LC348@SYS0
    JR LC342

; -----------------------------------------------------------------------------
; 16 KIB RAM PAGE TEST
; -----------------------------------------------------------------------------
;
; Destructively fills, verifies, and clears one complete 16 KiB memory page.
;
; The first pass fills the page with 55H. Every byte is decremented, compared with 54H, and
; cleared after a successful comparison. The second pass repeats the operation with AAH and
; expects A9H. This detects stuck bits and many address- or data-line faults.
;
; Two entry paths reach the same physical test body because SYS may be visible in page 0 or page
; 3. The sequence around C347H-C348H deliberately overlaps: the page-3 fall-through path treats
; 01H as the start of LD BC,553EH, while a direct call to C348H decodes LD A,55H.
;
; Entry:
;   HL = first address of the 16 KiB page under test.
;
; Exit:
;   Z is set when the full page passes. On failure NZ is set and the test stops at the first
;   mismatching cell. On success HL advances to the address after the page.
;
; Effects:
;   Overwrites the entire tested page and leaves every successfully tested byte cleared to zero.
;
; Destroys:
;   AF, BC, DE, HL, and all original contents of the tested page.
; -----------------------------------------------------------------------------
MEMORY_TEST:
    PUSH HL
    CALL LC348

LC342:
    POP DE
    RET NZ
    EX DE,HL
    LD A,AAH
    DB 01H                                ; = LD BC,553EH when run from here, hiding the entry below

LC348:
    LD A,55H
    PUSH HL
    LD E,L
    LD D,H
    INC DE
    LD (HL),A
    LD BC,3FFFH
    LDIR
    POP HL
    LD B,40H
    DEC A

LC358:
    DEC (HL)
    CPI
    DEC HL
    LD (HL),00H
    RET NZ
    INC HL
    RET PO
    JR LC358

; -----------------------------------------------------------------------------
; RST 30H OPERATING-SYSTEM DISPATCHER
; -----------------------------------------------------------------------------
;
; An OS call is RST 30H followed by one function byte:
;
;   bit 7     1 = use the input assignment table, 0 = the output table
;   bits 6-4  class: 0 video, 1 keyboard, 2 editor, 3 sound, 4 printer,
;             5 cassette, 6 expansion cards, 7 kernel
;   bits 3-0  function number within the class
;
; Parameters travel in BC and DE (for example the character in C); A returns
; the status, 00H for success. RST 30H jumps through 0030H to the U0 bridge at
; 0B23H, which the extension ROM copies from its template at reset:
;
;   0B23H  EX (SP),HL       ; HL = return address = address of the function byte
;          LD A,(HL)        ; A = function byte (the caller's A is not an input)
;          INC HL           ; return past the function byte
;          EX (SP),HL
;          EX AF,AF'        ; AF' = function byte
;          PUSH AF          ; save the caller's AF'
;          LD A,(P_SAVE)    ; save the caller's page map
;          PUSH AF
;          LD A,70H         ; U0 U1 U2 SYS
;          LD (P_SAVE),A
;          OUT (02H),A
;          JP C363H         ; RST30_DISPATCH
;
; and returns through 0B37H (RST30_BRIDGE_RET):
;
;   0B37H  EX AF,AF'        ; keep the result AF in AF'
;          POP AF           ; restore the caller's page map
;          LD (P_SAVE),A
;          OUT (02H),A
;          POP AF           ; the caller's AF' ...
;          EX AF,AF'        ; ... back in AF', the result in AF
;          RET
;
; How a call is routed (RST30_DECODE):
;
; - Class 7 goes straight to KERNEL_JUMP_TABLE.
; - Otherwise the class indexes the input (0B00H) or output (0B08H) selector
;   table. For functions 0-2 (interrupt, character, block I/O) a selector of
;   00H-06H redirects the call to that class; functions 3 and up always stay
;   with their own class. A selector with bit 7 set names an expansion slot
;   (00H-03H in bits 6-0) for every function. A selector of FFH accepts only
;   functions 3 and up.
; - Class 6 is always handled by the extension ROM, which takes the slot from
;   selector byte 7.
;
; DEVICE_CALL then indexes DEVICE_JUMP_TABLE_POINTERS by class and the class's
; counted jump table by function. The device routine runs with A = function
; byte (flags from OR A: S = input) and the caller's BC and DE.
;
; Entry:   from the 0B23H bridge; AF' = function byte; BC, DE = parameters.
; Exit:    A = status (00H = success), BC and DE as left by the device;
;          HL, IX, IY and the alternate BC, DE, HL are preserved.
; -----------------------------------------------------------------------------
RST30_DISPATCH:
    PUSH HL                             ; save the registers that are not
    PUSH IX                             ; parameters: HL, IX, IY ...
    PUSH IY
    EXX                                 ; ... and the alternate BC, DE, HL
    PUSH BC
    PUSH DE
    PUSH HL
    EXX
    EX AF,AF'                           ; A = function byte
    CALL RST30_DECODE                   ; route and call the device routine

; -----------------------------------------------------------------------------
; RST 30H COMMON RETURN
; -----------------------------------------------------------------------------
RST30_RETURN:
    EXX                                 ; restore the alternate set
    POP HL
    POP DE
    POP BC
    EXX
    POP IY
    POP IX
    POP HL
    JP RST30_BRIDGE_RET                 ; restore the page map and return

; Decode the function byte. The three pushes below are the frame that
; DEVICE_CALL and DEVICE_RETURN expect; INTERNAL_IRQ_DISPATCH fakes the same
; frame.

RST30_DECODE:
    PUSH AF                             ; frame: function byte (popped into HL later)
    PUSH BC                             ; frame: caller's BC
    PUSH DE                             ; frame: caller's DE
    LD C,A                              ; C = function byte
    OR A                                ; S = bit 7 (input), Z = function byte 00H
    EX AF,AF'                           ; keep it in AF' for the device routine
    LD HL,IO_ASSIGN_IN+1                ; keyboard input selector
    LD A,(HL)
    CP 02H                              ; routed to the editor?
    JR NZ,RST30_PICK_TABLE
    DEC (HL)                            ; yes: force it back to 01H, the keyboard

RST30_PICK_TABLE:
    LD DE,IO_ASSIGN_IN                  ; bit 7 set: input selectors
    LD A,C
    RLCA                                ; Cy = bit 7
    JR C,RST30_CLASS
    LD DE,IO_ASSIGN_OUT                 ; bit 7 clear: output selectors

RST30_CLASS:
    AND E0H                             ; class, now in bits 7-5
    RLCA
    RLCA
    RLCA                                ; class in bits 2-0
    LD B,A                              ; B = class
    LD A,C
    AND 0FH
    LD C,A                              ; C = function number
    LD A,B
    CP 07H                              ; kernel calls are never redirected
    JR Z,DEVICE_CALL
    LD L,B                              ; HL = DE + class
    XOR A
    LD H,A
    ADD HL,DE                           ; HL -> this class's selector
    DEC A                               ; A = FFH
    CP (HL)                             ; selector FFH?
    JR NZ,RST30_CHECK_SELECTOR
    LD A,C                              ; FFH: functions 3 and up go to the
    CP 03H                              ; class's own routine,
    JR NC,RST30_CLASS_CHECK             ; functions 0-2 fail below (7FH >= 07H)

RST30_CHECK_SELECTOR:
    LD A,(HL)
    RES 7,A                             ; selector without the card bit
    CP 07H
    JR C,RST30_ASSIGNED                 ; 00H-06H: valid
    LD A,FEH                            ; error FEH: bad assignment

RST30_FAIL:
    POP DE                              ; drop the frame's DE and BC
    POP BC                              ; (restoring the caller's)
    JR DEVICE_RETURN

RST30_ASSIGNED:
    BIT 7,(HL)                          ; selector names an expansion slot?
    JR Z,RST30_REDIRECT
    LD HL,F166H                         ; EXT F166H: call the card in slot A
                                        ; through its jump table
                                        ; (EXPANSION_INPUT_DISPATCH)

RST30_TO_EXT:
    JP CALL_EXTENSION_HL                ; EXT returns through DEVICE_RETURN

RST30_REDIRECT:
    LD A,C                              ; functions 0-2 follow the selector,
    CP 03H                              ; functions 3 and up stay put
    JR NC,RST30_CLASS_CHECK
    LD B,(HL)                           ; B = the class the selector names

RST30_CLASS_CHECK:
    LD A,B
    CP 06H                              ; class 6, expansion cards?
    LD HL,F16CH                         ; EXT F16CH: call the card in the slot
    JR Z,RST30_TO_EXT                   ; held in selector byte 7
                                        ; (EXPANSION_OUTPUT_DISPATCH)

; Call function C of device class B.

DEVICE_CALL:
    LD DE,DEVICE_JUMP_TABLE_POINTERS
    LD L,B                              ; HL = 2 * class
    LD H,00H
    ADD HL,HL
    ADD HL,DE
    LD E,(HL)                           ; DE = this class's jump table
    INC HL
    LD D,(HL)
    EX DE,HL                            ; HL -> function count
    LD A,(HL)
    DEC A                               ; highest function number
    CP C                                ; Cy if C is beyond it
    LD A,FFH                            ; error FFH: no such function
    JR C,RST30_FAIL
    INC HL                              ; HL -> first entry
    EX DE,HL
    LD L,C                              ; HL = 2 * function
    LD H,00H
    ADD HL,HL
    ADD HL,DE
    LD E,(HL)                           ; HL = routine address
    INC HL
    LD D,(HL)
    EX DE,HL
    EX AF,AF'                           ; A = function byte, S = input
    POP DE                              ; the caller's DE and BC
    POP BC                              ; are the routine's parameters
    CALL JUMP_HL                        ; run the device routine

; A = status from the device routine (or a dispatcher error code). The stack
; holds the frame's function byte, then the return address.

DEVICE_RETURN:
    OR A                                ; Z = success
    POP HL                              ; H = function byte
    RET Z                               ; done
    PUSH AF                             ; keep the error code
    LD A,(INT_FLAG)
    INC A                               ; inside the interrupt routine?
    JR Z,DEVICE_EXIT                    ; yes: just return the error
    PUSH BC
    PUSH DE
    LD A,H                              ; A = function byte
    LD HL,F1E6H                         ; EXT F1E6H: reset the selector of this
    JR RST30_TO_EXT                     ; class and direction to its default
                                        ; unless it names a card slot

DEVICE_RECOVERY_RET:
    POP DE                              ; EXT returns here through FFF0H
    POP BC

DEVICE_EXIT:
    POP AF                              ; A = error code, NZ
    RET

; -----------------------------------------------------------------------------
; RST 38H INTERRUPT ENTRY
; -----------------------------------------------------------------------------
;
; The Z80 runs in interrupt mode 1, so every interrupt executes the U0 RAM stub at
; 0038H, which the extension ROM copies from its template at reset:
;
;   0038H  PUSH AF          ; save the interrupted AF
;          LD A,70H         ; U0 U1 U2 SYS
;          OUT (02H),A      ; map SYS into page 3 (P_SAVE is not touched)
;          JP C412H         ; continue here
;
; Because the stub leaves P_SAVE alone, P_SAVE still describes the interrupted
; program's page map when this routine reads it. The handler saves that value and
; every register, including IX, IY and the alternate set, so IRQ_CORE and the
; device routines it calls may use any register.
;
; The U0 tail at 0B41H (IRQ_BRIDGE_TAIL) finishes the job:
;
;   0B41H  LD (P_SAVE),A    ; A = saved P_SAVE
;          OUT (02H),A      ; restore the interrupted page map
;          POP AF           ; the AF pushed by the stub
;          EI
;          RET
;
; Entry:   from the 0038H stub, interrupts disabled, SYS in page 3.
; Exit:    to IRQ_BRIDGE_TAIL with every register restored.
; -----------------------------------------------------------------------------
IRQ_HANDLER:
    LD A,(P_SAVE)                       ; page map of the interrupted program
    PUSH AF                             ; it is popped into A for IRQ_BRIDGE_TAIL
    PUSH HL                             ; save the main register set ...
    PUSH DE
    PUSH BC
    PUSH IX                             ; ... the index registers ...
    PUSH IY
    EX AF,AF'                           ; ... and the alternate set
    PUSH AF
    EXX
    PUSH HL
    PUSH DE
    PUSH BC
    CALL IRQ_CORE                       ; service every pending source
    POP BC                              ; restore in exactly the reverse order
    POP DE
    POP HL
    EXX
    POP AF
    EX AF,AF'
    POP IY
    POP IX
    POP BC
    POP DE
    POP HL
    POP AF                              ; A = interrupted page map
    JP IRQ_BRIDGE_TAIL                  ; restore it, POP AF, EI, RET

; -----------------------------------------------------------------------------
; SYSTEM INTERRUPT SERVICE
; -----------------------------------------------------------------------------
;
; Port 59H reports the interrupt sources, active low: bits 3-0 are expansion
; slots 3-0, bit 4 is the shared request of the CRTC cursor pulse and the sound
; timer. The cursor pulse is programmed to fire at the end of the visible picture,
; so bit 4 is the 50 Hz system tick.
;
; Every interrupt increments TIME and rewrites the border. A bit-4 request is
; acknowledged through port 07H and runs INTERNAL_IRQ_DISPATCH. Expansion-slot
; requests are acknowledged through ports 58H-5BH and passed to the extension
; ROM card dispatcher, which calls each requesting card's vector at C00EH.
;
; INT_FLAG is FFH for the whole routine. The device-call path at DEVICE_RETURN checks it:
; while it is set, a device error is returned as is instead of entering the
; extension ROM's error recovery at F1E6H.
;
; Entry:   from IRQ_HANDLER; all registers are free.
; Exit:    INT_FLAG = 00H.
; -----------------------------------------------------------------------------
IRQ_CORE:
    LD A,FFH                            ; mark interrupt service in progress
    LD (INT_FLAG),A
    LD HL,(TIME)                        ; advance the 16-bit software clock
    INC HL
    LD (TIME),HL
    LD A,(BORDER)                       ; reapply the border colour on every
    OUT (00H),A                         ; interrupt
    IN A,(59H)                          ; read the active-low source bits
    LD C,A                              ; and keep a copy in C
    BIT 4,A                             ; Z = cursor/sound tick pending
    SET 4,C                             ; (C bit 4 is not tested again)
    OUT (07H),A                         ; any write to 07H clears the bit-4 request
    CALL Z,INTERNAL_IRQ_DISPATCH        ; tick: device and card function 0
    LD A,C                              ; keep only the four slot bits,
    OR F0H                              ; forcing bits 7-4 high
    INC A                               ; FFH + 1 = 0: no slot requested
    JR Z,IRQ_CORE_EXIT

; At least one expansion slot requested service. For each requesting slot,
; write 80H to its port (58H + slot) when IRQ_STAT enables that slot and 00H
; when it does not; bit 7 clear disables and clears the slot's request.

    LD A,(IRQ_STAT)                     ; bits 5-2 enable slots 3-0
    RRCA
    RRCA                                ; now bits 3-0
    LD H,C                              ; H = request bits, rotated in the loop
    LD L,C                              ; L = unrotated copy for the dispatcher
    LD BC,0458H                         ; B = 4 slots, C = port 58H (slot 0)
    LD D,A                              ; D = enable bits, rotated in the loop

IRQ_CARD_ACK_LOOP:
    XOR A                               ; A = 00H
    RRC D                               ; Cy = this slot's enable bit
    RRA                                 ; A = 80H if enabled, 00H if not
    RRC H                               ; Cy = this slot's request bit (1 = idle)
    JR C,IRQ_CARD_ACK_NEXT              ; idle slot: leave its port alone
    OUT (C),A                           ; requesting slot: write its enable bit

IRQ_CARD_ACK_NEXT:
    INC C                               ; next port, 58H-5BH
    DJNZ IRQ_CARD_ACK_LOOP
    LD C,L                              ; C = the port 59H value again
    LD HL,IRQ_CORE_EXIT                 ; the card dispatcher returns there
    JR EXPANSION_IRQ_DISPATCH           ; call every requesting card's vector

IRQ_CORE_EXIT:
    XOR A                               ; interrupt service finished
    LD (INT_FLAG),A
    RET

; -----------------------------------------------------------------------------
; INTERNAL DEVICE INTERRUPTS
; -----------------------------------------------------------------------------
;
; Runs on every 50 Hz tick. INT_DES selects, active low, which devices get their
; function 0 (the interrupt-time routine):
;
;   bit 0  video     function 0 is a RET
;   bit 1  keyboard  KB_INT scans the matrix and handles auto-repeat
;   bit 2  editor    ED_INT blinks the cursor
;   bit 3  sound     TONE_INT times and stops a tone
;   bit 4+n          expansion card n, through the card dispatcher
;
; Each internal device is called through DEVICE_CALL, the device-table half of the
; RST 30H dispatcher. DEVICE_CALL expects the frame that LC37E builds for an RST 30H
; call: saved DE, BC and AF above a return address. The four pushes of
; INTERNAL_IRQ_NEXT fill those three slots and the return address, so after the
; device returns, by either the normal or the error path, control comes back to
; INTERNAL_IRQ_NEXT with the loop state intact.
;
; Entry:   C = port 59H value (saved and restored for IRQ_CORE).
; Exit:    to the caller of IRQ_CORE's CALL, through INTERNAL_IRQ_EXIT.
; -----------------------------------------------------------------------------
INTERNAL_IRQ_DISPATCH:
    PUSH BC                             ; keep the port 59H value for IRQ_CORE
    LD A,(INT_DES)                      ; active-low function-0 request mask
    LD C,A
    LD B,04H                            ; four internal devices

INTERNAL_IRQ_LOOP:
    RR C                                ; Cy = this device's INT_DES bit
    PUSH BC                             ; save the loop state
    JR C,INTERNAL_IRQ_NEXT              ; bit set: device not requested
    LD A,04H                            ; B counts 4..1; turn it into
    SUB B                               ; the device number 0..3
    LD B,A                              ; B = device (video, keyboard, editor, sound)
    LD C,00H                            ; C = function 0
    LD HL,INTERNAL_IRQ_NEXT             ; fake the RST 30H frame: DE, BC and AF
    PUSH HL                             ; slots, then the return address
    PUSH HL
    PUSH HL
    PUSH HL
    JP DEVICE_CALL                            ; look up and call device B, function 0

INTERNAL_IRQ_NEXT:
    LD A,70H                            ; U0 U1 U2 SYS again: the device may have
    OUT (02H),A                         ; mapped video RAM in
    POP BC                              ; recover the loop state
    DJNZ INTERNAL_IRQ_LOOP

; C has now been rotated four times, so its low nibble holds INT_DES bits 7-4:
; bit n set to 0 means card n wants its function 0 on every tick.

    LD HL,INTERNAL_IRQ_EXIT             ; the card dispatcher returns there

; -----------------------------------------------------------------------------
; EXPANSION INTERRUPT HANDOFF
; -----------------------------------------------------------------------------
;
; Calls the extension ROM card dispatcher at EXT F227H. For every clear bit in
; C bits 3-0 it selects that slot through port 03H, calls the address stored at
; C00EH in the card's ROM, restores the page map and finally rewrites port 03H
; from PORT03_MIRROR. Control then returns, through the FFF0H gateway, to the
; address in HL.
;
; IRQ_CORE uses this with the port 59H request bits; INTERNAL_IRQ_DISPATCH uses
; it with the INT_DES card bits.
;
; Entry:   C bits 3-0 = active-low slot mask; HL = continuation address.
; -----------------------------------------------------------------------------
EXPANSION_IRQ_DISPATCH:
    PUSH HL                             ; the continuation becomes the return address
    LD HL,F227H                         ; EXT ROM card dispatcher
    JP CALL_EXTENSION_HL                ; map EXT into page 3 and JP (HL)

INTERNAL_IRQ_EXIT:
    POP BC                              ; C = port 59H value for IRQ_CORE
    RET

; -----------------------------------------------------------------------------
; KERNEL FUNCTION TABLE
; -----------------------------------------------------------------------------
; Class 7 functions (RST 30H 70H-74H, or F0H-F4H). The kernel class is never
; redirected through the selector tables. Function 0 is the RET that ends
; IO_ASN; it exists only to keep the table layout uniform.
; -----------------------------------------------------------------------------
KERNEL_JUMP_TABLE:
    DB 05H                              ; five functions
    DW KERNEL_FN0_RET                   ; 0  (no operation)
    DW HI_MEM_SET                       ; 1  reserve memory below HI_MEM
    DW SLOT_ASN                         ; 2  assign a card to class 6
    DW IO_ASN                           ; 3  redirect a device class
    DW SLOT_NUM                         ; 4  find the slot holding a card

; -----------------------------------------------------------------------------
; KERNEL 01 - HI-MEM-SET
; -----------------------------------------------------------------------------
; Lowers HI_MEM by DE bytes and returns the reserved block, which runs from
; the new HI_MEM + 1 up to the old HI_MEM. The new HI_MEM may not go below
; 1EACH. On failure HI_MEM is unchanged.
;
; Entry:   DE = number of bytes to reserve.
; Exit:    A = 00H, DE = first byte of the block; or A = FBH.
; -----------------------------------------------------------------------------
HI_MEM_SET:
    LD HL,(HI_MEM)
    LD A,FBH                            ; error FBH unless both checks pass
    OR A                                ; clear Cy
    SBC HL,DE                           ; HL = proposed HI_MEM
    RET C                               ; DE is larger than HI_MEM
    PUSH HL
    LD DE,1EACH                         ; lowest HI_MEM allowed
    SBC HL,DE                           ; (Cy is clear here)
    POP HL
    RET C                               ; would go below 1EACH
    LD D,H                              ; DE = new HI_MEM + 1,
    LD E,L                              ; the start of the block
    INC DE
    LD (HI_MEM),HL                      ; commit
    XOR A                               ; success
    RET

; -----------------------------------------------------------------------------
; KERNEL 02 - SLOT-ASN
; -----------------------------------------------------------------------------
; Finds the card named by DE and C (see SLOT_NUM) and stores its slot number
; in selector byte 7 of the input or output table. Class 6 calls then go to
; that card.
;
; Entry:   DE -> counted card name; C = unit number; B = FFH for the input
;          table, anything else for the output table.
; Exit:    A = 00H, C = slot; or A = FDH (no such card), selector unchanged.
; -----------------------------------------------------------------------------
SLOT_ASN:
    LD HL,IO_ASSIGN_IN+7                ; input class-6 slot byte
    INC B                               ; B = FFH?
    JR Z,SLOT_ASN_FIND
    LD HL,IO_ASSIGN_OUT+7               ; no: output class-6 slot byte

SLOT_ASN_FIND:
    PUSH HL
    CALL SLOT_NUM                       ; C = slot if found
    POP HL
    OR A
    RET NZ                              ; FDH: not found
    LD (HL),C                           ; record the slot
    RET

; -----------------------------------------------------------------------------
; KERNEL 03 - IO-ASN
; -----------------------------------------------------------------------------
; Points the selector of class B at class C, so functions 0-2 of class B are
; served by class C (see RST30_DECODE). Both classes must be 0-6 and neither
; selector may be FFH (FFH marks a class with no character or block I/O).
; Cards cannot be assigned here; use SLOT_ASN and class 6.
;
; Entry:   B = class to redirect; C = class to use; D = FFH for the input
;          table, anything else for the output table.
; Exit:    A = 00H; or A = FEH, table unchanged.
; -----------------------------------------------------------------------------
IO_ASN:
    LD HL,IO_ASSIGN_IN
    INC D                               ; D = FFH?
    JR Z,IO_ASN_CHECK
    LD HL,IO_ASSIGN_OUT

IO_ASN_CHECK:
    PUSH HL                             ; table base
    LD A,06H
    CP B
    JR C,IO_ASN_FAIL                    ; B > 6
    LD E,B
    LD D,00H
    ADD HL,DE                           ; HL -> selector of class B
    LD E,(HL)
    INC E
    JR Z,IO_ASN_FAIL                    ; class B has selector FFH
    POP DE                              ; DE = table base
    PUSH HL                             ; keep the selector address
    EX DE,HL
    CP C                                ; A is still 06H
    JR C,IO_ASN_FAIL                    ; C > 6
    LD E,C
    XOR A
    LD D,A
    ADD HL,DE                           ; HL -> selector of class C
    LD E,(HL)
    INC E
    JR Z,IO_ASN_FAIL                    ; class C has selector FFH
    POP HL                              ; HL -> selector of class B
    LD (HL),C                           ; redirect it; A = 00H

KERNEL_FN0_RET:
    RET

IO_ASN_FAIL:
    POP HL                              ; drop the saved pointer
    LD A,FEH
    RET

; -----------------------------------------------------------------------------
; KERNEL 04 - SLOT-NUM
; -----------------------------------------------------------------------------
; Searches the four card descriptors that the extension ROM builds in U0 at
; reset, one per slot at 0040H + 30H * slot:
;
;   +0  counted card name (length byte, then up to six characters)
;   +7  unit number (cards of the same type are numbered 0, 1, ...)
;   +8  work area, passed in IX to the card's routines
;
; Entry:   DE -> counted card name; C = unit number.
; Exit:    A = 00H, C = slot 0-3, IX -> its descriptor; or A = FDH.
;          DE is preserved.
; -----------------------------------------------------------------------------
SLOT_NUM:
    PUSH DE                             ; keep the name pointer
    LD IX,0040H                         ; slot 0 descriptor
    LD B,04H                            ; four slots

SLOT_NUM_NEXT_SLOT:
    PUSH IX
    POP HL                              ; HL -> descriptor name
    PUSH BC
    LD A,(DE)                           ; compare the length byte and
    INC A                               ; that many characters
    LD B,A

SLOT_NUM_COMPARE:
    LD A,(DE)
    CP (HL)
    JR NZ,SLOT_NUM_NO_NAME
    INC HL
    INC DE
    DJNZ SLOT_NUM_COMPARE
    POP BC                              ; name matches
    PUSH IX
    POP HL
    LD DE,0007H
    ADD HL,DE                           ; HL -> unit number
    LD A,(HL)
    CP C
    JR NZ,SLOT_NUM_SKIP                 ; same card type, other unit
    LD A,04H                            ; B counts 4..1:
    SUB B                               ; turn it into the slot number
    LD C,A                              ; C = slot
    XOR A                               ; found

SLOT_NUM_EXIT:
    POP DE                              ; restore the name pointer
    RET

SLOT_NUM_NO_NAME:
    POP BC

SLOT_NUM_SKIP:
    LD DE,0030H                         ; next descriptor
    ADD IX,DE
    POP DE                              ; DE -> name again
    PUSH DE
    DJNZ SLOT_NUM_NEXT_SLOT
    LD A,FDH                            ; error FDH: no such card
    JR SLOT_NUM_EXIT

; Initial values for the 6845 video controller registers after reset.
; Sixteen bytes initialize CRTC registers R0 through R15 via ports 70H/71H.

; -----------------------------------------------------------------------------
; 6845 CRT CONTROLLER RESET VALUES
; -----------------------------------------------------------------------------
;
; Sixteen initial values written to the Motorola 6845-compatible CRT controller registers.
;
; The reset code selects controller registers 0 through 15 through port 70H and writes these bytes
; through port 71H: FFH, 0EH, 00H, 00H, 03H, 03H, 03H, 00H, 42H, 3CH, 02H, 4DH, 32H, 4BH, 40H,
; 63H.
;
; The table is ordered by CRTC register number, not by a software structure. Its values establish
; the TV timing, displayed character width/height, sync positions, and display start state used
; before the video OS takes over.
;
; Entry:
;   Consumed by the reset loop at C24EH-C25BH.
;
; Exit:
;   No direct return value; hardware registers are initialized.
;
; Effects:
;   Indirectly programs the CRT controller when the reset loop writes the table.
; -----------------------------------------------------------------------------
CRTC_RESET_VALUES:
    DB FFH, 0EH, 00H, 00H, 03H, 03H, 03H, 00H, 42H, 3CH, 02H, 4DH, 32H, 4BH, 40H, 63H ; |........B<.M2K@c|

; Startup initialization routine table: sets four-color mode, initializes keyboard, RET,
; initializes cassette workspace.
; Startup calls the four pointers in order: video, keyboard, sound, and cassette initialization.

; -----------------------------------------------------------------------------
; STARTUP DEVICE INITIALIZATION TABLE
; -----------------------------------------------------------------------------
;
; Four routine pointers used to initialize the built-in video, keyboard, sound, and cassette
; devices.
;
; The table contains C9F2H, D5ECH, D960H, and D9E2H. Reset iterates over these pointers with C=the
; mapping byte 70H and invokes each routine through C321H, allowing the same startup loop to
; initialize the devices in a uniform way.
;
; The first entry enters SET_4_COLOR_MODE, the second initializes the keyboard, the third is the
; sound initialization entry, and the fourth establishes cassette state. The values are pointers
; rather than calls so the reset code can keep the common paging and stack protocol in one place.
;
; Entry:
;   Read by the reset initialization loop at C2EFH.
;
; Exit:
;   Device initializers are called in table order.
;
; Effects:
;   Indirectly initializes video, keyboard, sound, and cassette state.
; -----------------------------------------------------------------------------
STARTUP_DEVICE_INIT_TABLE:
    DW SET_4_COLOR_MODE                   ; initialize video
    DW KEYBOARD_INIT                      ; initialize keyboard
    DW TONE_NOP                           ; initialize sound
    DW CAS_INIT                           ; initialize cassette

; Class pointers: video, keyboard, editor, sound, printer, cassette, expansion placeholder,
; kernel.

; -----------------------------------------------------------------------------
; DEVICE FUNCTION TABLE POINTERS
; -----------------------------------------------------------------------------
;
; Main table that maps the eight RST 30H function classes to their counted device jump tables.
;
; The eight little-endian pointers are the tables for video (C974H), keyboard (D5E3H), editor
; (CF98H), sound (D92AH), printer (D8FFH), cassette (D9BBH), expansion (0000H), and kernel
; (C4ACH). The 0000H expansion entry is a deliberate placeholder because expansion cards supply
; their own table through the EXT path.
;
; RST30_DISPATCH uses the class bits of the function code to index this table. Keeping all device
; table addresses together lets the common dispatcher apply the same count-and-function-number
; protocol to built-in and extension-backed devices.
;
; Entry:
;   Class number selected by the RST 30H dispatcher.
;
; Exit:
;   Pointer to the selected counted jump table.
;
; Effects:
;   Read-only table.
; -----------------------------------------------------------------------------
DEVICE_JUMP_TABLE_POINTERS:
    DW VIDEO_JUMP_TABLE                   ; class 0: video
    DW KEYBOARD_JUMP_TABLE                ; class 1: keyboard
    DW EDITOR_JUMP_TABLE                  ; class 2: editor
    DW SOUND_JUMP_TABLE                   ; class 3: sound
    DW PRINTER_JUMP_TABLE                 ; class 4: printer
    DW CASSETTE_JUMP_TABLE                ; class 5: cassette
    DW 0000H                              ; class 6: cards (handled by the extension ROM)
    DW KERNEL_JUMP_TABLE                  ; class 7: kernel

; -----------------------------------------------------------------------------
; BOUNDED BLOCK OUTPUT HELPER
; -----------------------------------------------------------------------------
; Calls a character-output routine once per byte of a memory block. Before each
; byte the source address is checked against HI_MEM.
;
; ROM bug: when the check fails, the RET C below leaves three words on the
; stack, so the CPU "returns" to the address held in BC (the remaining count)
; instead of to the caller with A = FAH. Checked in the emulator: an RST 30H
; printer block output (42H) with DE = C000H and BC = 6100H ends at 6100H.
;
; Entry:   HL = character routine (called with C = byte, DE -> byte);
;          DE -> block; BC = length, 1 or more (0 means 65536).
; Exit:    A = 00H after the whole block, or the routine's error code.
; -----------------------------------------------------------------------------
OUT_CHARS_SAFE:
    EX DE,HL                            ; HL -> block, DE = routine

OUT_CHARS_NEXT:
    PUSH HL                             ; saved across the call: source,
    PUSH DE                             ; routine and count
    PUSH BC
    PUSH HL
    PUSH DE
    EX DE,HL                            ; DE -> this byte
    LD HL,(HI_MEM)
    OR A
    SBC HL,DE                           ; Cy if the byte is above HI_MEM
    LD A,FAH                            ; error FAH: beyond HI_MEM
    POP DE
    POP HL
    RET C                               ; BUG: three words still pushed
    LD C,(HL)                           ; C = the byte
    EX DE,HL                            ; HL = routine, DE -> byte
    CALL CALL_HL                        ; output it
    POP BC
    POP DE
    POP HL
    OR A
    RET NZ                              ; the routine failed
    CPI                                 ; HL++, BC-- (the compare is unused)
    RET PO                              ; BC = 0: done, A = 00H
    JR OUT_CHARS_NEXT

; -----------------------------------------------------------------------------
; INDIRECT CALL PRIMITIVE
; -----------------------------------------------------------------------------
; CALL CALL_HL calls the routine at HL.
; -----------------------------------------------------------------------------
CALL_HL:
    JP (HL)

; -----------------------------------------------------------------------------
; BOUNDED BLOCK INPUT HELPER
; -----------------------------------------------------------------------------
; Calls a character-input routine once per byte and stores the character it
; returns in C. The destination address is checked against HI_MEM before each
; byte. The failed check has the same RET C bug as OUT_CHARS_SAFE. AF' is
; used as scratch.
;
; Entry:   HL = character routine (returns C = character, A = status);
;          DE -> buffer; BC = length, 1 or more.
; Exit:    A = 00H after the whole block, or the routine's error code; the
;          bytes before the failing one are stored.
; -----------------------------------------------------------------------------
IN_CHARS_SAFE:
    PUSH HL                             ; saved across the call: routine,
    PUSH DE                             ; destination and count
    PUSH BC
    PUSH HL
    PUSH DE
    LD HL,(HI_MEM)
    OR A
    SBC HL,DE                           ; Cy if the destination is above HI_MEM
    LD A,FAH                            ; error FAH: beyond HI_MEM
    POP DE
    POP HL
    RET C                               ; BUG: three words still pushed
    CALL CALL_HL                        ; read one character into C
    EX AF,AF'                           ; keep the status
    LD A,C                              ; A = the character
    POP BC
    POP DE
    POP HL
    EX AF,AF'                           ; A = status, A' = character
    OR A
    RET NZ                              ; the routine failed
    EX AF,AF'
    LD (DE),A                           ; store the character
    XOR A
    EX DE,HL
    CPI                                 ; DE++, BC--
    EX DE,HL
    RET PO                              ; BC = 0: done, A = 00H
    JR IN_CHARS_SAFE

; Built-in character matrix table for character codes 32-127, ten bytes per character.
; Ninety-six fixed glyphs, character codes 20H-7FH, occupy ten bytes per character.

; -----------------------------------------------------------------------------
; FIXED 8-BY-10 CHARACTER MATRIX
; -----------------------------------------------------------------------------
;
; The built-in 96-character glyph set for character codes 20H through 7FH.
;
; Each character occupies ten bytes. The first eight bytes are the visible 8-bit raster rows; the
; remaining two bytes provide the blank vertical spacing used by the character renderer. The table
; therefore occupies 960 bytes and ends immediately before VIDEO_JUMP_TABLE at C974H.
;
; The set covers ASCII space through DEL, including punctuation, digits, upper- and lower-case
; letters, and the TVC cursor glyph at code 7FH. The video character-output routine indexes this
; table after selecting the high-bit character bank for the alternate TVC glyph range.
;
; Entry:
;   Character code used as an index, with ten bytes per entry.
;
; Exit:
;   A ten-byte raster consumed by the video character renderer.
;
; Effects:
;   Read-only ROM data.
; -----------------------------------------------------------------------------
FIXED_CHARACTER_GLYPHS:
    DB 00H, 00H, 00H, 00H, 00H, 00H, 00H, 00H, 00H, 00H, 00H, 18H, 18H, 18H, 18H, 18H ; |................|
    DB 00H, 18H, 00H, 00H, 00H, 36H, 36H, 36H, 00H, 00H, 00H, 00H, 00H, 00H, 00H, 36H ; |.....666.......6|
    DB 36H, 7FH, 36H, 7FH, 36H, 36H, 00H, 00H, 00H, 18H, 3EH, 58H, 3CH, 1AH, 7CH, 18H ; |6.6.66....>X<.|.|
    DB 00H, 00H, 00H, 60H, 66H, 0CH, 18H, 30H, 66H, 06H, 00H, 00H, 00H, 10H, 28H, 28H ; |...`f..0f.....((|
    DB 30H, 54H, 48H, 34H, 00H, 00H, 00H, 18H, 18H, 30H, 00H, 00H, 00H, 00H, 00H, 00H ; |0TH4.....0......|
    DB 00H, 0CH, 18H, 30H, 30H, 30H, 18H, 0CH, 00H, 00H, 00H, 30H, 18H, 0CH, 0CH, 0CH ; |...000.....0....|
    DB 18H, 30H, 00H, 00H, 00H, 00H, 10H, 54H, 38H, 38H, 54H, 10H, 00H, 00H, 00H, 00H ; |.0.....T88T.....|
    DB 18H, 18H, 7EH, 18H, 18H, 00H, 00H, 00H, 00H, 00H, 00H, 00H, 00H, 00H, 18H, 18H ; |..~.............|
    DB 30H, 00H, 00H, 00H, 00H, 00H, 7CH, 7CH, 00H, 00H, 00H, 00H, 00H, 00H, 00H, 00H ; |0.....||........|
    DB 00H, 00H, 18H, 18H, 00H, 00H, 00H, 00H, 06H, 0CH, 18H, 30H, 60H, 00H, 00H, 00H ; |...........0`...|
    DB 00H, 3CH, 66H, 6EH, 7EH, 76H, 66H, 3CH, 00H, 00H, 00H, 18H, 38H, 18H, 18H, 18H ; |.<fn~vf<....8...|
    DB 18H, 18H, 00H, 00H, 00H, 3CH, 66H, 06H, 1CH, 30H, 60H, 7EH, 00H, 00H, 00H, 7EH ; |.....<f..0`~...~|
    DB 06H, 0CH, 1CH, 06H, 46H, 3CH, 00H, 00H, 00H, 0CH, 1CH, 2CH, 4CH, 7EH, 0CH, 0CH ; |....F<.....,L~..|
    DB 00H, 00H, 00H, 7EH, 60H, 7CH, 06H, 06H, 46H, 3CH, 00H, 00H, 00H, 3CH, 60H, 60H ; |...~`|..F<...<``|
    DB 7CH, 66H, 66H, 3CH, 00H, 00H, 00H, 7EH, 06H, 0CH, 18H, 30H, 60H, 60H, 00H, 00H ; ||ff<...~...0``..|
    DB 00H, 3CH, 66H, 66H, 3CH, 66H, 66H, 3CH, 00H, 00H, 00H, 3CH, 66H, 66H, 3EH, 06H ; |.<ff<ff<...<ff>.|
    DB 0CH, 38H, 00H, 00H, 00H, 00H, 00H, 18H, 18H, 00H, 18H, 18H, 00H, 00H, 00H, 00H ; |.8..............|
    DB 00H, 18H, 18H, 00H, 18H, 18H, 30H, 00H, 00H, 06H, 0CH, 18H, 30H, 18H, 0CH, 06H ; |......0.....0...|
    DB 00H, 00H, 00H, 00H, 00H, 7CH, 00H, 7CH, 00H, 00H, 00H, 00H, 00H, 30H, 18H, 0CH ; |.....|.|.....0..|
    DB 06H, 0CH, 18H, 30H, 00H, 00H, 00H, 3CH, 66H, 06H, 0CH, 18H, 00H, 18H, 00H, 00H ; |...0...<f.......|
    DB 00H, 3EH, 63H, 67H, 6BH, 6FH, 60H, 3CH, 00H, 00H, 00H, 1CH, 3EH, 63H, 63H, 7FH ; |.>cgko`<....>cc.|
    DB 63H, 63H, 00H, 00H, 00H, 7EH, 63H, 63H, 7EH, 63H, 63H, 7EH, 00H, 00H, 00H, 3EH ; |cc...~cc~cc~...>|
    DB 63H, 60H, 60H, 60H, 63H, 3EH, 00H, 00H, 00H, 7EH, 33H, 33H, 33H, 33H, 33H, 7EH ; |c```c>...~33333~|
    DB 00H, 00H, 00H, 7EH, 60H, 60H, 7CH, 60H, 60H, 7EH, 00H, 00H, 00H, 7EH, 60H, 60H ; |...~``|``~...~``|
    DB 7CH, 60H, 60H, 60H, 00H, 00H, 00H, 3EH, 63H, 60H, 60H, 67H, 63H, 3EH, 00H, 00H ; ||```...>c``gc>..|
    DB 00H, 63H, 63H, 63H, 7FH, 63H, 63H, 63H, 00H, 00H, 00H, 3CH, 18H, 18H, 18H, 18H ; |.ccc.ccc...<....|
    DB 18H, 3CH, 00H, 00H, 00H, 06H, 06H, 06H, 06H, 66H, 66H, 3CH, 00H, 00H, 00H, 63H ; |.<.......ff<...c|
    DB 66H, 6CH, 78H, 6CH, 66H, 63H, 00H, 00H, 00H, 60H, 60H, 60H, 60H, 60H, 60H, 7EH ; |flxlfc...``````~|
    DB 00H, 00H, 00H, 63H, 77H, 6BH, 63H, 63H, 63H, 63H, 00H, 00H, 00H, 66H, 66H, 76H ; |...cwkcccc...ffv|
    DB 6EH, 66H, 66H, 66H, 00H, 00H, 00H, 3EH, 63H, 63H, 63H, 63H, 63H, 3EH, 00H, 00H ; |nfff...>ccccc>..|
    DB 00H, 7EH, 63H, 63H, 7EH, 60H, 60H, 60H, 00H, 00H, 00H, 3EH, 63H, 63H, 63H, 6BH ; |.~cc~```...>ccck|
    DB 67H, 3EH, 01H, 00H, 00H, 7EH, 63H, 63H, 7EH, 6CH, 66H, 63H, 00H, 00H, 00H, 3EH ; |g>...~cc~lfc...>|
    DB 63H, 60H, 3EH, 03H, 63H, 3EH, 00H, 00H, 00H, 7EH, 5AH, 18H, 18H, 18H, 18H, 18H ; |c`>.c>...~Z.....|
    DB 00H, 00H, 00H, 63H, 63H, 63H, 63H, 63H, 63H, 3EH, 00H, 00H, 00H, 63H, 63H, 63H ; |...cccccc>...ccc|
    DB 63H, 36H, 1CH, 08H, 00H, 00H, 00H, 63H, 63H, 63H, 6BH, 6BH, 3EH, 14H, 00H, 00H ; |c6.....ccckk>...|
    DB 00H, 66H, 66H, 3CH, 18H, 3CH, 66H, 66H, 00H, 00H, 00H, 66H, 66H, 3CH, 18H, 18H ; |.ff<.<ff...ff<..|
    DB 18H, 18H, 00H, 00H, 00H, 7EH, 06H, 0CH, 18H, 30H, 60H, 7EH, 00H, 00H, 00H, 3CH ; |.....~...0`~...<|
    DB 30H, 30H, 30H, 30H, 30H, 3CH, 00H, 00H, 00H, 00H, 60H, 30H, 18H, 0CH, 06H, 00H ; |00000<....`0....|
    DB 00H, 00H, 00H, 3CH, 0CH, 0CH, 0CH, 0CH, 0CH, 3CH, 00H, 00H, 00H, 18H, 3CH, 66H ; |...<.....<....<f|
    DB 42H, 00H, 00H, 00H, 00H, 00H, 00H, 00H, 00H, 00H, 00H, 00H, 00H, 7EH, 00H, 00H ; |B............~..|
    DB 00H, 30H, 30H, 18H, 00H, 00H, 00H, 00H, 00H, 00H, 00H, 00H, 00H, 3CH, 06H, 3EH ; |.00..........<.>|
    DB 66H, 3EH, 00H, 00H, 00H, 60H, 60H, 7CH, 66H, 66H, 66H, 7CH, 00H, 00H, 00H, 00H ; |f>...``|fff|....|
    DB 00H, 1EH, 30H, 30H, 30H, 1EH, 00H, 00H, 00H, 06H, 06H, 3EH, 66H, 66H, 66H, 3EH ; |..000......>fff>|
    DB 00H, 00H, 00H, 00H, 00H, 3CH, 66H, 7EH, 60H, 3CH, 00H, 00H, 00H, 0CH, 18H, 18H ; |.....<f~`<......|
    DB 3CH, 18H, 18H, 18H, 00H, 00H, 00H, 00H, 00H, 3EH, 66H, 66H, 66H, 3EH, 06H, 3CH ; |<........>fff>.<|
    DB 00H, 60H, 60H, 7CH, 66H, 66H, 66H, 66H, 00H, 00H, 00H, 18H, 00H, 38H, 18H, 18H ; |.``|ffff.....8..|
    DB 18H, 3CH, 00H, 00H, 00H, 18H, 00H, 38H, 18H, 18H, 18H, 18H, 18H, 70H, 00H, 60H ; |.<.....8.....p.`|
    DB 60H, 66H, 6CH, 78H, 6CH, 66H, 00H, 00H, 00H, 18H, 18H, 18H, 18H, 18H, 18H, 18H ; |`flxlf..........|
    DB 00H, 00H, 00H, 00H, 00H, 76H, 6BH, 6BH, 6BH, 6BH, 00H, 00H, 00H, 00H, 00H, 7CH ; |.....vkkkk.....||
    DB 66H, 66H, 66H, 66H, 00H, 00H, 00H, 00H, 00H, 3CH, 66H, 66H, 66H, 3CH, 00H, 00H ; |ffff.....<fff<..|
    DB 00H, 00H, 00H, 7CH, 66H, 66H, 66H, 7CH, 60H, 60H, 00H, 00H, 00H, 3EH, 66H, 66H ; |...|fff|``...>ff|
    DB 66H, 3EH, 06H, 06H, 00H, 00H, 00H, 36H, 38H, 30H, 30H, 30H, 00H, 00H, 00H, 00H ; |f>.....68000....|
    DB 00H, 1EH, 30H, 1CH, 06H, 3CH, 00H, 00H, 00H, 18H, 18H, 3CH, 18H, 18H, 18H, 0CH ; |..0..<.....<....|
    DB 00H, 00H, 00H, 00H, 00H, 66H, 66H, 66H, 66H, 3EH, 00H, 00H, 00H, 00H, 00H, 66H ; |.....ffff>.....f|
    DB 66H, 66H, 3CH, 18H, 00H, 00H, 00H, 00H, 00H, 63H, 63H, 6BH, 3EH, 14H, 00H, 00H ; |ff<......cck>...|
    DB 00H, 00H, 00H, 66H, 3CH, 18H, 3CH, 66H, 00H, 00H, 00H, 00H, 00H, 66H, 66H, 66H ; |...f<.<f.....fff|
    DB 66H, 3EH, 06H, 3CH, 00H, 00H, 00H, 7EH, 0CH, 18H, 30H, 7EH, 00H, 00H, 00H, 0EH ; |f>.<...~..0~....|
    DB 18H, 18H, 70H, 18H, 18H, 0EH, 00H, 00H, 00H, 18H, 18H, 18H, 00H, 18H, 18H, 18H ; |..p.............|
    DB 00H, 00H, 00H, 70H, 18H, 18H, 0EH, 18H, 18H, 70H, 00H, 00H, 00H, 00H, 00H, 33H ; |...p.....p.....3|
    DB 6BH, 66H, 00H, 00H, 00H, 00H, 00H, 7EH, 7EH, 7EH, 7EH, 7EH, 7EH, 7EH, 00H, 00H ; |kf.....~~~~~~~..|

; VIDEO routine jump table; first byte is the routine count, followed by routine addresses.
; The video table has 13 callable functions; function 0 is the interrupt placeholder RET.

; -----------------------------------------------------------------------------
; VIDEO FUNCTION TABLE
; -----------------------------------------------------------------------------
;
; Counted jump table for the thirteen built-in video operating-system functions.
;
; The count byte is 0DH. The entries are the interrupt placeholder C9A9H, character output CC94H,
; block output CC86H, character positioning CF4BH, video mode C9F4H, clear screen CA49H, absolute
; pen movement CADAH, relative pen movement CAD7H, pen down CBF3H, pen up CBFFH, paint CD48H,
; character definition CF2CH, and palette definition CA38H.
;
; The common RST 30H dispatcher obtains this table through DEVICE_JUMP_TABLE_POINTERS. The first
; entry is reserved for function 0, which is used by the interrupt dispatcher and is a RET because
; the video device has no periodic interrupt work of its own.
;
; Entry:
;   Video function number selected by the operating-system dispatcher.
;
; Exit:
;   Target address for the selected video operation.
;
; Effects:
;   Read-only table.
; -----------------------------------------------------------------------------
VIDEO_JUMP_TABLE:
    DB 0DH                                ; 13 functions
    DW VID_INT_NOP                        ; 0  interrupt (no work)
    DW VID_CHOUT                          ; 1  character output
    DW VID_BKOUT                          ; 2  block output
    DW CH_POS                             ; 3  character position
    DW VID_MODE                           ; 4  select mode
    DW VID_CLS                            ; 5  clear screen
    DW B_ABS                              ; 6  move beam to X,Y
    DW B_REL                              ; 7  move beam by X,Y
    DW B_ON                               ; 8  pen down
    DW B_OFF                              ; 9  pen up
    DW PAINT                              ; 10 flood fill
    DW CH_DEF                             ; 11 define character
    DW PAL_DEF                            ; 12 define palette

; =============================================================================
; VIDEO AND GRAPHICS
; =============================================================================
; Coordinates. Graphics calls use physical coordinates: X 0-1023 (03FFH) from
; the left, Y 0-959 (03BFH) from the bottom. One logical pixel is 2, 4 or 8
; units wide in 2-, 4- and 16-colour mode (2 ^ (COLOR_MODE + 1); 512, 256 or
; 128 pixels across) and 4 units high (240 rows). X_PHYSICAL / Y_PHYSICAL hold
; the beam position, X_LOGICAL / Y_LOGICAL the same point as pixel column and
; row, with row 0 at the top.
;
; Video RAM. With page 2 mapped to VID (port 02H = 50H, U0 U1 VID SYS) the
; picture is at 8000H-BBFFH: 240 rows of 64 bytes, address = 8000H +
; 40H * row + X / 16. A byte holds 8, 4 or 2 pixels. PIXEL_MASK selects the
; current pixel's bits: 80H, 88H or AAH for the leftmost pixel, rotated right
; for the next one. A 4-colour pixel keeps colour bit 0 in the high nibble and
; bit 1 in the low nibble; a 16-colour pixel keeps colour bits 3-0 in bits
; 7, 5, 3, 1 (left pixel) or 6, 4, 2, 0 (right pixel).
;
; Colours are written as whole-byte patterns (COLOR_BYTE): the colour repeated
; for every pixel of a byte, so writing "pattern AND mask" sets one pixel.
; PAPER_PATTERN and INK_PATTERN hold the patterns for the current drawing.
;
; Characters are 8 x 10 pixels: 64, 32 or 16 per line and 24 lines, 40 units
; apart. X_PHYSICAL / Y_PHYSICAL give the top left pixel of the next cell.
; =============================================================================

; -----------------------------------------------------------------------------
; VIDEO RAM PAGING GUARD
; -----------------------------------------------------------------------------
; A video routine starts with CALL CALL_WITH_SYS_PAGED. The guard maps page 2
; to video RAM (port 02H = 50H), then continues the routine with the old page
; map and VIDEO_PAGE_RETURN pushed in front of its return address. When the
; routine returns, VIDEO_PAGE_RETURN restores the page map and returns to the
; routine's caller with the routine's AF.
;
; Destroys HL on entry and AF' on exit.
; -----------------------------------------------------------------------------
CALL_WITH_SYS_PAGED:
CALL_WITH_VIDEO_PAGED:
VIDEO_PAGE_GUARD:
    POP HL                              ; HL = the rest of the video routine
    LD A,(P_SAVE)
    PUSH AF                             ; keep the caller's page map
    LD A,50H                            ; U0 U1 VID SYS
    LD (P_SAVE),A
    OUT (02H),A
    PUSH HL
    LD HL,VIDEO_PAGE_RETURN             ; the routine's RET comes back here
    EX (SP),HL
    JP (HL)                             ; continue the routine

VIDEO_PAGE_RETURN:
    EX AF,AF'                           ; keep the routine's result
    POP AF                              ; A = the caller's page map
    LD (P_SAVE),A
    OUT (02H),A
    EX AF,AF'

VID_INT_NOP:
    RET

; -----------------------------------------------------------------------------
; WORD TABLE LOOKUP
; -----------------------------------------------------------------------------
; Entry:   HL -> table of words; A = index.
; Exit:    DE = entry A; HL -> its high byte; A = 2 * index.
; -----------------------------------------------------------------------------
JUMP_TABLE_DISPATCH:
JUMP_TABLE_LOOKUP:
TABLE_LOOKUP_WORD:
    ADD A,A
    LD E,A
    LD D,00H
    ADD HL,DE
    LD E,(HL)
    INC HL
    LD D,(HL)
    RET

; Range checks. Cy if BC (X) or DE (Y) is off the screen; HL = the distance to
; the right or top edge otherwise.

CHECK_X_COORDINATE:
    LD HL,03FFH                         ; X 0-1023
    OR A
    SBC HL,BC
    RET

CHECK_Y_COORDINATE:
    LD HL,03BFH                         ; Y 0-959
    OR A
    SBC HL,DE
    RET

; HL = physical X / (2 ^ (COLOR_MODE + 1)): the pixel column. A = COLOR_MODE.

LOGICAL_TO_PHYSICAL_COORDINATE:
    LD A,(COLOR_MODE)
    LD B,A
    INC B

; HL = HL / (2 ^ B), unsigned.

SHIFT_HL_RIGHT:
    SRL H
    RR L
    DJNZ SHIFT_HL_RIGHT
    RET

; -----------------------------------------------------------------------------
; PREPARE DRAWING STATE
; -----------------------------------------------------------------------------
; Entries, each doing less than the one before:
;   PREPARE_DRAW_STATE    load the line style, then as PREPARE_COLOURS
;   PREPARE_COLOURS       PAPER_PATTERN; then as PREPARE_INK
;   PREPARE_INK           IY = the L_MODE pixel writer, INK_PATTERN = INK
;   SET_INK_PATTERN       INK_PATTERN = A (PAINT stores INK XOR the target)
; All end in GET_PIXEL_WORK_STATE and return DE = 0040H, the row stride
; (PREPARE_INK keeps the caller's DE).
;
; Exit:    A = C = PIXEL_MASK; HL = VID_ADDR.
; -----------------------------------------------------------------------------
PREPARE_GRAPHICS_POINT:
PREPARE_DRAW_STATE:
    CALL LOAD_LINE_STYLE

PREPARE_COLOURS:
    CALL PAPER_BYTE
    LD (PAPER_PATTERN),A
    LD DE,0040H                         ; one row down

PREPARE_INK:
    CALL SELECT_CROSSING_MODE           ; IY = pixel writer
    CALL INK_BYTE

SET_INK_PATTERN:
    LD (INK_PATTERN),A

GET_PIXEL_WORK_STATE:
    LD A,(PIXEL_MASK)
    LD C,A
    LD HL,(VID_ADDR)
    RET

; -----------------------------------------------------------------------------
; RESET PALETTE TABLE
; -----------------------------------------------------------------------------
; VID_MODE loads the first four bytes when port 59H bit 6 is 1, the second
; four when it is 0.
; -----------------------------------------------------------------------------
DEFAULT_PALETTE_TABLE:
    DB 00H, 50H, 44H, 41H                 ; port 59H bit 6 = 1
DEFAULT_PALETTE_ALT:
    DB 00H, 55H, 50H, 44H                 ; port 59H bit 6 = 0

; -----------------------------------------------------------------------------
; VIDEO 04 - SELECT DISPLAY MODE
; -----------------------------------------------------------------------------
; SET_4_COLOR_MODE is the reset entry (STARTUP_DEVICE_INIT_TABLE). VID_MODE
; resets L_MODE, PAPER and V_FLAG to 0 and L_STYLE to 1 (solid), sets INK to
; 1, or in 16-colour mode to 0FH (port 59H bit 6 = 0) or 0CH (bit 6 = 1),
; clears the screen (VID_CLS), sets the mode bits of port 06H and loads the
; default palette.
;
; Entry:   C = mode: 00H 2 colours, 01H 4 colours, 02H 16 colours.
; Exit:    A = 00H, or F7H for another value.
; -----------------------------------------------------------------------------
SET_4_COLOR_MODE:
    LD C,01H                            ; 4-colour mode

VID_MODE:
    LD A,C
    CP 03H
    LD A,F7H                            ; error F7H: no such mode
    RET NC
    XOR A
    LD (L_MODE),A                       ; put
    LD (PAPER),A                        ; paper colour 0
    LD (V_FLAG),A                       ; draw both ink and paper
    INC A
    LD (L_STYLE),A                      ; solid lines
    CP C
    JR NC,VID_MODE_SET_INK              ; 2 or 4 colours: INK = 1
    IN A,(59H)
    RLCA
    RLCA                                ; Cy = port 59H bit 6
    LD A,0FH
    JR NC,VID_MODE_SET_INK
    LD A,0CH

VID_MODE_SET_INK:
    LD (INK),A
    LD A,C
    LD (COLOR_MODE),A
    PUSH BC
    CALL VID_CLS                        ; clear the screen in the new mode
    POP BC
    LD A,C                              ; port 06H bits 1-0 = mode,
    LD HL,PORT06_MIRROR                 ; other bits unchanged
    XOR (HL)
    AND FCH
    XOR C
    LD (HL),A
    OUT (06H),A
    IN A,(59H)
    RLCA
    RLCA                                ; Cy = port 59H bit 6
    LD DE,DEFAULT_PALETTE_ALT
    JR NC,PAL_DEF
    LD DE,DEFAULT_PALETTE_TABLE

; -----------------------------------------------------------------------------
; VIDEO 12 - DEFINE PALETTE
; -----------------------------------------------------------------------------
; Entry:   DE -> four bytes for palette registers 0-3 (ports 60H-63H).
; Exit:    A = 00H.
; -----------------------------------------------------------------------------
PAL_DEF:
    LD A,(DE)
    OUT (60H),A                         ; palette 0
    INC DE
    LD A,(DE)
    OUT (61H),A                         ; palette 1
    INC DE
    LD A,(DE)
    OUT (62H),A                         ; palette 2
    INC DE
    LD A,(DE)
    OUT (63H),A                         ; palette 3
    XOR A
    RET

; -----------------------------------------------------------------------------
; VIDEO 05 - CLEAR SCREEN
; -----------------------------------------------------------------------------
; Resets the editor, fills the whole picture (8000H-BBFFH) with PAPER, raises
; the pen and moves the beam to X = 0, Y = 0 (bottom left), falling into
; PIXEL_ADDRESS.
; -----------------------------------------------------------------------------
VID_CLS:
    CALL CALL_WITH_SYS_PAGED
    CALL EDITOR_INIT
    CALL PAPER_BYTE                     ; A = PAPER as a byte pattern
    LD HL,8000H
    LD DE,8001H
    LD (HL),A
    LD BC,3BFFH                         ; 3C00H bytes: 240 rows x 64
    LDIR
    CALL B_OFF                          ; pen up, A = 00H
    LD B,A                              ; BC = X = 0, DE = Y = 0
    LD C,A
    LD D,A
    LD E,A

; -----------------------------------------------------------------------------
; PIXEL ADDRESS AND MASK
; -----------------------------------------------------------------------------
; Moves the beam to (BC, DE) without checking the range: stores the physical
; and logical coordinates, PIXEL_MASK and VID_ADDR. SET_BEAM_X changes only X.
;
; Entry:   BC = X; DE = Y (PIXEL_ADDRESS only).
; Exit:    A = 00H.
; -----------------------------------------------------------------------------
PIXEL_ADDRESS:
    LD (Y_PHYSICAL),DE

SET_BEAM_X:
    LD (X_PHYSICAL),BC
    LD HL,(X_PHYSICAL)
    PUSH HL
    LD B,04H
    CALL SHIFT_HL_RIGHT                 ; X / 16 = byte column 0-63
    EX (SP),HL                          ; keep it; HL = X
    CALL LOGICAL_TO_PHYSICAL_COORDINATE ; HL = pixel column, A = mode
    LD (X_LOGICAL),HL
    LD C,A                              ; BC = mode (B is 0)
    LD A,L
    LD HL,PIXEL_LEFT_MASKS
    ADD HL,BC                           ; HL -> the mode's leftmost mask
    AND 07H
    INC A
    LD B,A                              ; B = (column AND 7) + 1
    LD A,(HL)
    DB 1EH                                ; = LD E,0FH when run from here, hiding the entry below

PIXEL_MASK_ROTATE:
    RRCA                                ; rotate once per pixel: the LD E,0FH
    DJNZ PIXEL_MASK_ROTATE              ; above skips the first RRCA
    LD (PIXEL_MASK),A
    LD DE,(Y_PHYSICAL)
    LD HL,03BFH
    XOR A
    SBC HL,DE                           ; flip Y: 0 at the top
    LD B,02H
    CALL SHIFT_HL_RIGHT                 ; / 4 = row 0-239
    LD (Y_LOGICAL),HL
    LD H,L                              ; HL = row * 64
    SRL H
    RRA
    SRL H
    RRA
    LD L,A
    POP BC                              ; + byte column
    ADD HL,BC
    LD DE,8000H                         ; + start of video RAM
    ADD HL,DE
    LD (VID_ADDR),HL
    XOR A
    RET

PIXEL_LEFT_MASKS:
    DB 80H                                ; 2 colours: 8 pixels per byte
    DB 88H                                ; 4 colours: 4 pixels per byte
    DB AAH                                ; 16 colours: 2 pixels per byte

; -----------------------------------------------------------------------------
; PIXEL WRITERS
; -----------------------------------------------------------------------------
; PLOT_CHARACTER_PIXEL draws one character pixel: Cy = glyph bit (1 = ink);
; A = V_FLAG. V_FLAG bit 0 set: ink pixels are not drawn; bit 1 set: paper
; pixels are not drawn. PLOT_LINE_PIXEL draws a line pixel: Cy = line pattern
; bit, 1 = ink, 0 = paper. PLOT_INK / PLOT_PAPER draw the pixel in that
; colour. All write through IY, one of the four L_MODE writers below, which
; take A = colour pattern, C = PIXEL_MASK, HL = video address.
; -----------------------------------------------------------------------------
PLOT_CHARACTER_PIXEL:
    JR NC,PLOT_CHAR_PAPER
    AND 01H                             ; ink pixel: suppressed by V_FLAG bit 0?
    JR Z,PLOT_INK
    RET

PLOT_LINE_PIXEL:
    JR NC,PLOT_PAPER

PLOT_INK:
    LD A,(INK_PATTERN)
    JP (IY)

PLOT_CHAR_PAPER:
    AND 02H                             ; paper pixel: suppressed by bit 1?
    RET NZ

PLOT_PAPER:
    LD A,(PAPER_PATTERN)
    JP (IY)

; L_MODE writers (LINE_MODE_TABLE). Only the bits in C change.

PLOT_PIXEL_CROSSING:
    AND (HL)                            ; 2 AND: colour AND old, then as put

PLOT_PUT:
    XOR (HL)                            ; 0 put: old XOR ((colour XOR old) AND C)

PLOT_XOR:
    AND C                               ; 3 XOR: old XOR (colour AND C)
    XOR (HL)
    LD (HL),A
    RET

PLOT_OR:
    AND C                               ; 1 OR: old OR (colour AND C)
    OR (HL)
    LD (HL),A
    RET

; -----------------------------------------------------------------------------
; VIDEO 07 - MOVE BEAM RELATIVELY / VIDEO 06 - MOVE BEAM ABSOLUTELY
; -----------------------------------------------------------------------------
; Moves the beam to (BC, DE), or by (BC, DE) for B_REL. With the pen down
; (B_STAT not 00H) a line is drawn from the old position, both ends included.
;
; Entry:   BC = X, DE = Y (signed offsets for B_REL).
; Exit:    A = 00H, or F9H if the point is off the screen (beam unchanged).
; -----------------------------------------------------------------------------
B_REL:
    CALL ADD_BEAM_OFFSET                ; BC, DE += the beam position

B_ABS:
    CALL CALL_WITH_SYS_PAGED
    LD A,F9H                            ; error F9H: off the screen
    CALL CHECK_X_COORDINATE
    CALL NC,CHECK_Y_COORDINATE
    RET C
    LD A,(B_STAT)
    OR A
    JP Z,PIXEL_ADDRESS                  ; pen up: just move

; -----------------------------------------------------------------------------
; INTEGER LINE DRAWER
; -----------------------------------------------------------------------------
; Bresenham's algorithm in pixel coordinates. The major axis is the one with
; the larger difference. Each step takes the straight step along the major
; axis (LINE_STEP_1) while the error term in HL' is negative, otherwise the
; diagonal step (LINE_STEP_2). The direction picks the step routines:
;
;   LINE_DIAG_TABLE, index Y-up * 2 + X-left
;   LINE_AXIS_TABLE, index Y-up * 4 + X-left * 2 + Y-major
;
; Each pixel takes the next bit of LINE_PATTERN (from L_STYLE): 1 draws INK,
; 0 draws PAPER.
;
; Entry:   from B_ABS; BC, DE = new physical point, already checked.
; -----------------------------------------------------------------------------
DRAW_LINE:
    EXX
    LD BC,(X_LOGICAL)                   ; the old point, in pixels
    LD DE,(Y_LOGICAL)
    PUSH BC
    PUSH DE
    CALL PREPARE_GRAPHICS_POINT         ; this set: HL, C = old address, mask;
                                        ; DE = 0040H
    EXX
    CALL PIXEL_ADDRESS                  ; the beam moves to the new point
    LD BC,(X_LOGICAL)
    LD DE,(Y_LOGICAL)
    XOR A
    EX DE,HL                            ; HL = new row
    POP DE                              ; DE = old row
    CALL ABSOLUTE_DIFFERENCE            ; HL = |dy|, A bit 0 = up
    POP DE                              ; DE = old column
    PUSH HL
    LD H,B
    LD L,C                              ; HL = new column
    CALL ABSOLUTE_DIFFERENCE            ; HL = |dx|, A = up * 2 + left
    PUSH HL
    LD HL,LINE_DIAG_TABLE
    CALL JUMP_TABLE_DISPATCH            ; A doubles to up * 4 + left * 2
    LD (LINE_STEP_2),DE                 ; the diagonal step
    POP HL                              ; HL = |dx|
    POP DE                              ; DE = |dy|
    PUSH HL
    SBC HL,DE                           ; Cy = Y major
    POP HL
    JR C,LINE_AXES_SET                  ; HL = minor, DE = major
    EX DE,HL

LINE_AXES_SET:
    LD B,H
    LD C,L                              ; BC = minor
    PUSH DE                             ; keep major, the step count
    ADC A,00H                           ; + Y-major
    SBC HL,DE                           ; HL = minor - major
    PUSH HL
    SRL D
    RR E
    ADD HL,DE                           ; error = minor - major / 2
    PUSH HL
    LD HL,LINE_AXIS_TABLE
    CALL JUMP_TABLE_DISPATCH
    LD (LINE_STEP_1),DE                 ; the straight step
    POP HL                              ; HL' = error, DE' = minor - major,
    POP DE                              ; BC' = minor
    EXX
    EX (SP),HL                          ; HL = major, the old address on the stack
    LD A,H                              ; A:B = major + 1 points (two-level
    LD B,L                              ; count: B inner, A' outer)
    INC B
    INC A
    EX AF,AF'
    POP HL                              ; HL = old address
    JR LINE_PLOT                        ; plot the start point first

LINE_NEXT_OUTER:
    EX AF,AF'

LINE_NEXT:
    CALL STEP_LINE_PIXEL

LINE_PLOT:
    LD A,(LINE_PATTERN)
    RLCA                                ; Cy = next pattern bit
    LD (LINE_PATTERN),A
    CALL PLOT_LINE_PIXEL
    DJNZ LINE_NEXT
    EX AF,AF'
    DEC A
    JR NZ,LINE_NEXT_OUTER
    RET

; HL = |HL - DE|; A = A * 2 + (1 if HL < DE). Enter with Cy clear.

ABSOLUTE_DIFFERENCE:
    SBC HL,DE
    JR NC,ABS_DIFF_DONE
    EX DE,HL                            ; negative: HL = 1 - (HL - DE) - 1
    LD HL,0001H
    SBC HL,DE

ABS_DIFF_DONE:
    RLA
    RET

; LINE_PATTERN = LINE_STYLE_TABLE entry L_STYLE - 1 (1-16).

LOAD_LINE_STYLE:
    LD A,(L_STYLE)
    DEC A
    AND 0FH
    LD C,A
    LD HL,LINE_STYLE_TABLE
    LD B,00H
    ADD HL,BC
    LD A,(HL)
    LD (LINE_PATTERN),A
    RET

; Line patterns for L_STYLE 1-16, used from bit 7 down: 1 = ink, 0 = paper.

LINE_STYLE_TABLE:
    DB FFH, AAH, CCH, EEH, 88H, DAH, E4H, F6H, FAH, FEH, FCH, F8H, F0H, EAH, FFH, FFH ; |................|

; IY = the writer for L_MODE (bits 1-0). DE is preserved.

SELECT_CROSSING_MODE:
    PUSH DE
    LD A,(L_MODE)
    AND 03H
    LD HL,LINE_MODE_TABLE
    CALL JUMP_TABLE_DISPATCH
    PUSH DE
    POP IY
    POP DE
    RET

LINE_MODE_TABLE:
    DW PLOT_PUT                           ; L_MODE 0 put
    DW PLOT_OR                            ; L_MODE 1 OR
    DW PLOT_PIXEL_CROSSING                ; L_MODE 2 AND
    DW PLOT_XOR                           ; L_MODE 3 XOR

; -----------------------------------------------------------------------------
; LINE PIXEL STEPPER
; -----------------------------------------------------------------------------
; Advances the error term and calls the straight or diagonal step. The steps
; move HL (video address) and C (pixel mask) by one pixel; DE = 0040H. Up is
; towards the top of the screen (lower addresses). VID_CHOUT_AT also uses
; LINE_RIGHT, LINE_LEFT and LINE_DOWN.
; -----------------------------------------------------------------------------
STEP_LINE_PIXEL:
    EXX
    BIT 7,H                             ; error negative?
    JR Z,LINE_STEP_DIAGONAL
    ADD HL,BC                           ; error += minor
    EXX
    LD IX,(LINE_STEP_1)                 ; straight step
    JP (IX)

LINE_STEP_DIAGONAL:
    ADD HL,DE                           ; error += minor - major
    EXX
    LD IX,(LINE_STEP_2)                 ; diagonal step
    JP (IX)

LINE_UP_LEFT:
    OR A
    SBC HL,DE                           ; up a row, then left

LINE_LEFT:
    RLC C                               ; mask one pixel left
    RET NC
    DEC L                               ; into the previous byte
    RET

LINE_RIGHT_UP:
    RRC C                               ; right, then up
    JR NC,LINE_UP
    INC L

LINE_UP:
    OR A
    SBC HL,DE                           ; up a row
    RET

LINE_LEFT_DOWN:
    RLC C                               ; left, then down
    JR NC,LINE_DOWN
    DEC L

LINE_DOWN:
    ADD HL,DE                           ; down a row
    RET

LINE_DOWN_RIGHT:
    ADD HL,DE                           ; down, then right

LINE_RIGHT:
    RRC C                               ; mask one pixel right
    RET NC
    INC L                               ; into the next byte
    RET

LINE_DIAG_TABLE:
    DW LINE_DOWN_RIGHT                    ; down, right
    DW LINE_LEFT_DOWN                     ; down, left
    DW LINE_RIGHT_UP                      ; up, right
    DW LINE_UP_LEFT                       ; up, left

LINE_AXIS_TABLE:
    DW LINE_RIGHT                         ; down, right, X major
    DW LINE_DOWN                          ; down, right, Y major
    DW LINE_LEFT                          ; down, left, X major
    DW LINE_DOWN                          ; down, left, Y major
    DW LINE_RIGHT                         ; up, right, X major
    DW LINE_UP                            ; up, right, Y major
    DW LINE_LEFT                          ; up, left, X major
    DW LINE_UP                            ; up, left, Y major

; -----------------------------------------------------------------------------
; VIDEO 08 - LOWER BEAM / VIDEO 09 - RAISE BEAM
; -----------------------------------------------------------------------------
; B_ON plots the current point in INK and sets B_STAT = FFH, so beam moves
; draw. B_OFF sets B_STAT = 00H. Both return A = 00H.
; -----------------------------------------------------------------------------
B_ON:
    CALL CALL_WITH_SYS_PAGED
    CALL PREPARE_INK
    CALL PLOT_INK                       ; draw the current point
    LD A,FFH
    DB 26H                                ; = LD H,AFH when run from here, hiding the entry below

B_OFF:
    XOR A
    LD (B_STAT),A
    XOR A
    RET

; Colour patterns. PAPER_BYTE returns A = B = PAPER as a byte pattern,
; INK_BYTE A = INK, COLOR_BYTE A = colour A. Destroys HL.

PAPER_BYTE:
    LD A,(PAPER)
    CALL COLOR_BYTE
    LD B,A
    RET

INK_BYTE:
    LD A,(INK)

COLOR_BYTE:
    LD HL,(COLOR_MODE)                  ; L = mode
    SRL L
    JR C,COLOR_BYTE_4                   ; mode 1
    SRL L
    JR C,COLOR_BYTE_16                  ; mode 2
    AND 01H                             ; 2 colours: 00H or FFH
    RRA
    SBC A,A
    RET

COLOR_BYTE_4:
    AND 03H                             ; 4 colours: bit 0 in bits 7-4,
    RRA                                 ; bit 1 in bits 3-0
    RL L                                ; L bit 0 = colour bit 0
    RRA
    SBC A,A                             ; A = FFH if colour bit 1
    RR L
    RRA                                 ; bit 7 = colour bit 0
    SRA A                               ; copy it to bits 6-4
    SRA A
    SRA A
    RET

COLOR_BYTE_16:
    AND 0FH                             ; 16 colours: bit n in bits
    LD H,04H                            ; 2n+1 and 2n

COLOR_BYTE_16_BIT:
    RRA                                 ; next colour bit, from bit 0
    RR L
    SRA L                               ; doubled into the top two bits
    DEC H
    JR NZ,COLOR_BYTE_16_BIT
    LD A,L
    RET

; -----------------------------------------------------------------------------
; READ PIXEL COLOUR
; -----------------------------------------------------------------------------
; Exit:    A = colour number of the pixel at the beam.
; -----------------------------------------------------------------------------
READ_PIXEL_COLOR:
    CALL GET_PIXEL_WORK_STATE           ; C = mask, HL = address
    LD A,(COLOR_MODE)
    LD B,A
    LD A,C
    AND (HL)                            ; the pixel's bits
    SRL B
    JR C,READ_PIXEL_4
    SRL B
    JR C,READ_PIXEL_16
    ADD A,FFH                           ; 2 colours: Cy if the bit is set
    RLA
    AND 01H
    RET

READ_PIXEL_4:
    ADD A,F0H                           ; Cy = colour bit 0 (high nibble)
    RL C                                ; keep it in C
    AND 0FH
    ADD A,FFH                           ; Cy = colour bit 1 (low nibble)
    RLA
    RR C
    RLA
    AND 03H
    RET

READ_PIXEL_16:
    ADD A,C0H                           ; Cy = colour bit 3 (bits 7-6)
    RLA
    AND 7FH
    ADD A,E0H                           ; bit 2 (bits 5-4)
    RLA
    AND 3FH
    ADD A,F0H                           ; bit 1 (bits 3-2)
    RLA
    AND 1FH
    ADD A,F8H                           ; bit 0 (bits 1-0)
    RLA
    AND 0FH
    RET

; BC += X_PHYSICAL, DE += Y_PHYSICAL.

ADD_BEAM_OFFSET:
    LD HL,(X_PHYSICAL)
    ADD HL,BC
    LD B,H
    LD C,L
    LD HL,(Y_PHYSICAL)
    ADD HL,DE
    EX DE,HL
    RET

; -----------------------------------------------------------------------------
; VIDEO 02 - BLOCK OUTPUT
; -----------------------------------------------------------------------------
; Calls VID_CHOUT for each byte. There is no HI_MEM check and errors are not
; checked; A is the status of the last character.
;
; Entry:   DE -> text; BC = length.
; -----------------------------------------------------------------------------
VID_BKOUT:
    EX DE,HL

VID_BKOUT_NEXT:
    PUSH HL
    PUSH BC
    LD C,(HL)
    CALL VID_CHOUT
    POP BC
    POP HL
    CPI                                 ; HL++, BC--
    RET PO
    JR VID_BKOUT_NEXT

; -----------------------------------------------------------------------------
; VIDEO 01 - CHARACTER OUTPUT
; -----------------------------------------------------------------------------
; Draws character C at the beam and moves the beam one cell right. If the cell
; does not fit on the line, a CR and LF come first. 0DH (CR) moves to X = 0;
; 0AH (LF) moves down one line if another line fits below, otherwise does
; nothing. Codes 00H-1FH other than these, and E0H-FFH, are ignored. 20H-7FH
; come from FIXED_CHARACTER_GLYPHS, 80H-DFH from the RAM glyphs at 0740H
; (CH_DEF). The editor scrolls; this routine never does.
;
; Entry:   C = character.
; Exit:    A = 00H.
; -----------------------------------------------------------------------------
VID_CHOUT:
    CALL CALL_WITH_SYS_PAGED
    LD A,C
    CP 20H
    JR NC,VID_CHOUT_GLYPH
    CP 0AH
    JP Z,VID_LINE_FEED
    CP 0DH
    JP Z,VID_CARRIAGE_RETURN
    XOR A                               ; other control codes: ignored
    RET

VID_CHOUT_GLYPH:
    CP E0H
    LD A,00H
    RET NC                              ; E0H-FFH: ignored
    EXX                                 ; keep the character in C'
    LD DE,FFDCH                         ; DE = -36: the cell's bottom row
    LD A,(COLOR_MODE)
    LD B,A
    LD A,01H
    INC B

VID_PIXEL_WIDTH:
    ADD A,A                             ; A = 2 ^ (mode + 1), units per pixel
    DJNZ VID_PIXEL_WIDTH
    LD (CHAR_PIXEL_W),A
    LD L,A
    ADD A,A
    ADD A,L
    ADD A,A
    ADD A,L
    LD C,A                              ; BC = 7 * width: the cell's last column
    XOR A
    CALL ADD_BEAM_OFFSET
    CALL CHECK_Y_COORDINATE
    RET C                               ; below the bottom: draw nothing
    CALL CHECK_X_COORDINATE
    JR NC,VID_CHOUT_AT                  ; fits on this line
    CALL VID_CARRIAGE_RETURN            ; else start a new line first
    CALL VID_LINE_FEED

; -----------------------------------------------------------------------------
; RENDER GLYPH AT THE BEAM
; -----------------------------------------------------------------------------
; Draws the 8 x 10 glyph of C' at VID_ADDR, row by row, most significant bit
; leftmost, then advances the beam one cell.
; -----------------------------------------------------------------------------
VID_CHOUT_AT:
    CALL PREPARE_COLOURS                ; HL, C = cell address, mask; DE = 0040H
    EXX                                 ; this set: C = character
    LD DE,FIXED_CHARACTER_GLYPHS-140H   ; codes 20H-7FH ...
    BIT 7,C
    JR Z,VID_GLYPH_ADDRESS
    LD DE,0740H                         ; ... or 80H-DFH from RAM

VID_GLYPH_ADDRESS:
    RES 7,C
    LD B,00H
    LD H,B
    LD L,C
    ADD HL,HL
    ADD HL,HL
    ADD HL,BC
    ADD HL,HL                           ; HL = 10 * (code AND 7FH)
    ADD HL,DE                           ; -> the glyph
    LD B,0AH                            ; ten rows
    LD A,(V_FLAG)
    LD E,A                              ; E = V_FLAG
    DEC HL

VID_GLYPH_ROW:
    INC HL
    LD C,(HL)                           ; C = glyph row
    EXX
    LD B,08H                            ; eight pixels
    JR VID_GLYPH_PIXEL

VID_GLYPH_NEXT_PIXEL:
    CALL LINE_RIGHT

VID_GLYPH_PIXEL:
    EXX
    RL C                                ; Cy = next glyph bit
    LD A,E                              ; A = V_FLAG
    EXX
    CALL PLOT_CHARACTER_PIXEL
    DJNZ VID_GLYPH_NEXT_PIXEL
    CALL LINE_DOWN                      ; next row,
    LD B,07H                            ; back to the first column

VID_GLYPH_BACK:
    CALL LINE_LEFT
    DJNZ VID_GLYPH_BACK
    EXX
    DJNZ VID_GLYPH_ROW
    LD A,(CHAR_PIXEL_W)                 ; X += 8 * pixel width
    ADD A,A
    ADD A,A
    ADD A,A
    LD C,A
    CALL ADD_BEAM_OFFSET                ; (only the new X is used)
    CALL CHECK_X_COORDINATE
    JR NC,VID_SET_X                     ; still on the screen
    LD BC,VID_LINE_FEED                 ; past the right edge: CR, then LF
    PUSH BC

VID_CARRIAGE_RETURN:
    LD BC,0000H                         ; X = 0

VID_SET_X:
    JP SET_BEAM_X

VID_LINE_FEED:
    LD DE,FFB4H                         ; would the line after the next one
    CALL ADD_BEAM_OFFSET                ; still fit (Y - 76 >= 0)?
    XOR A
    CALL CHECK_Y_COORDINATE
    RET C                               ; no: stay
    LD DE,FFD8H                         ; Y -= 40
    LD BC,0000H
    CALL ADD_BEAM_OFFSET
    JP PIXEL_ADDRESS

; -----------------------------------------------------------------------------
; VIDEO 10 - FLOOD FILL
; -----------------------------------------------------------------------------
; Fills, with INK, the area of the beam pixel's colour (the target) that
; contains the beam: a scan-line fill. Each filled run is pushed on the Z80
; stack as a 6-byte record:
;
;   address  video address of the run's first byte (pushed first)
;   mask     C = PIXEL_MASK of the first pixel; B = bytes to the right edge
;   width    pixel count in bits 13-0, flags in bits 15-14 (popped first):
;              00  the run reaches beyond its parent run (left of the scan
;                  start or past the parent's end): scan both rows
;              01  inside the parent, found in the row below it
;              11  inside the parent, found in the row above it
;
; A zero word under the first record ends the work. Each popped run is
; scanned in the row below and the row above (PAINT_DIR' = 2, 1) for target
; pixels, which are filled and pushed in turn. For a run inside its parent,
; the row towards the parent is the parent itself, already filled, so
; PAINT_SCAN_PASS skips it and scans only the row away from the parent.
; (Checked in the emulator: filling a rectangle gives one 00 run, the seed;
; the others are 01 below and 11 above it.)
;
; Pixels are written with the XOR writer and INK_PATTERN = INK XOR target, so
; a target pixel becomes INK under any L_MODE. The stack may grow down to
; PAINT_STACK_MIN. When it gets within 22 bytes of that, PAINT_COMPACT drops
; the records whose rows above and below hold no target pixels any more; if
; none can be dropped, the run waiting to be pushed is abandoned (that part of
; the area may stay unfilled).
;
; Exit:    A = 00H (also when INK already equals the target colour).
; -----------------------------------------------------------------------------
PAINT:
    CALL CALL_WITH_SYS_PAGED
    LD (PAINT_SP_SAVE),SP               ; base of the record stack
    LD IY,PLOT_XOR                      ; target XOR (INK XOR target) = INK
    CALL READ_PIXEL_COLOR
    CALL COLOR_BYTE
    LD (PAINT_TARGET),A                 ; the target as a byte pattern
    LD E,A
    CALL INK_BYTE
    XOR E
    LD HL,0000H
    RET Z                               ; INK = target: nothing to do
    LD (PAINT_RECORD),HL                ; no parent run
    PUSH HL                             ; end-of-work marker
    LD HL,(X_PHYSICAL)
    LD B,04H
    CALL SHIFT_HL_RIGHT                 ; byte column
    PUSH HL
    CALL SET_INK_PATTERN                ; INK_PATTERN = INK XOR target;
                                        ; C = mask, HL = beam address
    LD A,40H
    POP DE
    SUB E
    LD B,A                              ; B = bytes to the right edge
    LD (PAINT_ADDR),HL
    LD (PAINT_SPAN),BC
    LD B,01H                            ; one pass: the beam row itself
    JR PAINT_SCAN_ROW

; Take the next run record: scan the row below it, then the row above.

PAINT_NEXT_RECORD:
    POP HL                              ; width word, or the 0000H marker
    LD A,H
    OR L
    RET Z                               ; done (A = 00H)
    POP BC
    LD (PAINT_RECORD),HL
    LD (PAINT_SPAN),BC
    POP HL                              ; address
    LD DE,0040H
    ADD HL,DE                           ; the row below
    LD (PAINT_ADDR),HL
    LD B,02H                            ; two passes: below, then above
    LD DE,BC00H
    SBC HL,DE                           ; below the picture?
    JP NC,PAINT_NEXT_DIR

PAINT_SCAN_ROW:
    EXX                                 ; B' = passes left (PAINT_DIR')

PAINT_SCAN_PASS:
    CALL PAINT_COMPACT                  ; room for another record?
    JR C,PAINT_NEXT_RECORD              ; no: drop this run
    LD HL,(PAINT_RECORD)
    LD A,H
    RES 7,H
    RES 6,H
    LD (PAINT_WIDTH),HL                 ; the parent run's width
    EX DE,HL
    BIT 6,A                             ; run inside its parent?
    JR Z,PAINT_SCAN_START               ; no (00): scan this row
    RLCA                                ; A bit 0 = found above (bit 15)
    EXX
    XOR B                               ; B' bit 0 = 1 in the "above" pass
    EXX
    AND 01H
    JP NZ,PAINT_NEXT_PASS               ; this is the parent's row: skip it

PAINT_SCAN_START:
    LD HL,(PAINT_ADDR)
    LD BC,(PAINT_SPAN)
    LD A,(PAINT_TARGET)
    XOR (HL)
    AND C                               ; is the start pixel the target?
    JR NZ,PAINT_FIND_RUN                ; no: look further right
    LD A,40H                            ; yes: fill leftwards first.
    SUB B                               ; B = bytes to the left edge
    INC A
    LD B,A
    LD DE,0000H                         ; DE = pixels filled to the left
    JR PAINT_LEFT_STEP

PAINT_LEFT:
    LD A,(PAINT_TARGET)
    XOR (HL)
    AND C
    JR NZ,PAINT_LEFT_END                ; not the target: run starts after it
    CALL PLOT_INK                       ; fill it
    INC DE

PAINT_LEFT_STEP:
    RLC C                               ; one pixel left
    JR NC,PAINT_LEFT
    DEC L
    DJNZ PAINT_LEFT                     ; until the left edge

PAINT_LEFT_END:
    LD A,40H                            ; B = bytes to the right edge again
    SUB B
    INC A
    LD B,A
    RRC C                               ; back to the run's first pixel
    JR NC,PAINT_RUN_LEFT_DONE
    INC L
    DEC B

PAINT_RUN_LEFT_DONE:
    PUSH HL                             ; record: address,
    PUSH BC                             ; mask and byte count,
    PUSH DE                             ; pixels so far
    LD HL,(PAINT_ADDR)
    LD BC,(PAINT_SPAN)
    CALL PAINT_FILL_RIGHT               ; fill rightwards from the start
    EX (SP),HL
    LD A,H
    OR L
    JR Z,PAINT_RUN_WIDTH
    SET 7,H                             ; flag: it grew left of the start

PAINT_RUN_WIDTH:
    ADD HL,DE                           ; width = left + right
    EX (SP),HL

; Subtract the run from the parent's remaining width and set the record's
; flags: 00 if the run grew left (bit 15 cleared again) or passed the
; parent's end; otherwise 01 (below pass) or 11 (above pass). Then continue
; with the rest of the parent.

PAINT_RUN_CHECK:
    PUSH HL
    LD HL,(PAINT_WIDTH)
    OR A
    SBC HL,DE                           ; parent width left - pixels filled
    POP DE                              ; DE = end address
    EX (SP),HL                          ; HL = the run's width word
    PUSH AF                             ; Cy: the run passed the parent's end
    LD A,80H
    BIT 7,H                             ; grew left?
    JR NZ,PAINT_FLAG_SET                ; yes: clear bit 15, flags 00
    JR C,PAINT_FLAG_DONE                ; passed the end: flags stay 00
    EXX
    RRC B                               ; Cy = B' bit 0: 1 in the above pass
    RLC B
    EXX
    RRA                                 ; A = C0H above, 40H below

PAINT_FLAG_SET:
    XOR H
    LD H,A

PAINT_FLAG_DONE:
    POP AF
    EX (SP),HL                          ; the width word back in the record
    JR C,PAINT_NEXT_PASS                ; parent width used up
    JR Z,PAINT_NEXT_PASS
    EX DE,HL

; Skip non-target pixels to the next run under the parent.

PAINT_FIND_RUN:
    CALL PAINT_COMPACT
    JP C,PAINT_NEXT_RECORD
    LD A,E
    OR A
    JR NZ,PAINT_FIND_LOOP
    DEC D

PAINT_FIND_LOOP:
    LD A,(PAINT_TARGET)
    XOR (HL)
    AND C
    JR Z,PAINT_FOUND_RUN                ; a target pixel: a new run
    DEC E
    JR Z,PAINT_FIND_COUNT

PAINT_FIND_STEP:
    RRC C                               ; one pixel right
    JR NC,PAINT_FIND_LOOP
    INC L
    DEC B
    JR PAINT_FIND_LOOP

PAINT_FOUND_RUN:
    LD A,E
    OR A
    JR NZ,PAINT_FOUND_COUNT
    INC D

PAINT_FOUND_COUNT:
    LD (PAINT_WIDTH),DE                 ; parent width left
    PUSH HL                             ; record: address,
    EX (SP),HL
    PUSH BC                             ; mask and byte count,
    CALL PAINT_FILL_RIGHT
    PUSH DE                             ; width
    JR PAINT_RUN_CHECK

PAINT_FIND_COUNT:
    DEC D
    JP P,PAINT_FIND_STEP                ; parent width left: keep looking

; This row is done: the next pass (the row above), or the next record.

PAINT_NEXT_PASS:
    EXX

PAINT_NEXT_DIR:
    DEC B
    JP Z,PAINT_NEXT_RECORD
    EXX
    LD HL,(PAINT_ADDR)
    LD DE,FF80H
    ADD HL,DE                           ; two rows up: the row above the run
    LD (PAINT_ADDR),HL
    BIT 7,H                             ; above the picture?
    JP Z,PAINT_NEXT_RECORD
    JP PAINT_SCAN_PASS

; Fill target pixels rightwards from HL / C until a different pixel or the
; right edge (B bytes). Exit: DE = pixels filled; HL, C, B at the stop.

PAINT_FILL_RIGHT:
    LD DE,0000H

PAINT_FILL_PIXEL:
    LD A,(PAINT_TARGET)
    XOR (HL)
    AND C
    RET NZ                              ; not the target: stop
    INC DE
    LD A,(INK_PATTERN)                  ; INK XOR target
    AND C
    XOR (HL)
    LD (HL),A                           ; the pixel becomes INK
    RRC C
    JR NC,PAINT_FILL_PIXEL
    INC L
    DJNZ PAINT_FILL_PIXEL
    RET

; -----------------------------------------------------------------------------
; PAINT STACK SPACE
; -----------------------------------------------------------------------------
; Exit:    NC if there is room for another record (SP - 22 >= PAINT_STACK_MIN),
;          after compacting the record stack if needed; Cy if nothing could be
;          freed. BC, DE, HL, BC' are preserved.
;
; Compaction walks the records from the oldest (just under PAINT_SP_SAVE) to
; the newest and copies down only those whose row below or above still holds
; a target pixel inside the run (PAINT_RUN_HAS_TARGET), then moves the saved
; registers and the return address down to the new top.
; -----------------------------------------------------------------------------
PAINT_COMPACT:
    PUSH HL
    PUSH DE
    LD HL,FFEAH                         ; HL = SP - 22
    ADD HL,SP
    LD DE,(PAINT_STACK_MIN)
    SBC HL,DE
    JP NC,PAINT_COMPACT_EXIT            ; room: nothing to do
    PUSH BC
    EXX
    PUSH BC
    LD HL,(PAINT_SP_SAVE)               ; HL = read pointer, DE = write
    DEC HL                              ; pointer, both at the oldest record
    DEC HL
    DEC HL
    LD D,H
    LD E,L

PAINT_COMPACT_LOOP:
    LD C,L
    LD B,H
    LD HL,0009H
    ADD HL,SP
    OR A
    SBC HL,BC                           ; reached the saved registers?
    LD H,B
    LD L,C
    JR NZ,PAINT_COMPACT_RECORD
    LD BC,000AH                         ; move the four saved words and the
    LDDR                                ; return address down
    EX DE,HL
    LD SP,HL
    INC SP                              ; the new stack top
    OR A
    EX DE,HL
    SBC HL,DE
    CCF                                 ; Cy if nothing was dropped
    POP BC
    EXX
    POP BC

PAINT_COMPACT_EXIT:
    POP DE
    POP HL
    RET

PAINT_COMPACT_RECORD:
    CALL PAINT_READ_RECORD_ALT          ; HL = address, DE = width, A = mask
    ADD HL,BC                           ; the row below
    LD BC,BC00H
    SBC HL,BC
    JR NC,PAINT_COMPACT_ABOVE           ; off the picture
    ADD HL,BC
    CALL PAINT_RUN_HAS_TARGET
    JR Z,PAINT_COMPACT_KEEP             ; still work below: keep

PAINT_COMPACT_ABOVE:
    CALL PAINT_READ_RECORD
    OR A
    SBC HL,BC                           ; the row above
    LD BC,8000H
    SBC HL,BC
    ADD HL,BC
    CALL NC,PAINT_RUN_HAS_TARGET

PAINT_COMPACT_KEEP:
    EXX
    LD BC,0006H
    JR NZ,PAINT_COMPACT_DROP
    LDDR                                ; keep: copy the record down
    JP PAINT_COMPACT_LOOP

PAINT_COMPACT_DROP:
    OR A
    SBC HL,BC                           ; drop: skip it
    JP PAINT_COMPACT_LOOP

; Read the record at HL' (top byte). Exit: HL = address, DE = width without
; flags, A = mask, BC = 0040H.

PAINT_READ_RECORD:
    EXX

PAINT_READ_RECORD_ALT:
    PUSH HL
    EXX
    POP HL
    LD D,(HL)                           ; address
    DEC HL
    LD E,(HL)
    DEC HL
    DEC HL                              ; (byte count)
    LD B,(HL)                           ; mask
    DEC HL
    LD A,(HL)                           ; width, flags removed
    AND 3FH
    DEC HL
    LD L,(HL)
    LD H,A
    LD A,B
    LD BC,0040H
    EX DE,HL
    RET

; Z if the DE pixels from HL / mask A include a target pixel.

PAINT_RUN_HAS_TARGET:
    LD C,A
    LD A,(PAINT_TARGET)
    LD B,A

PAINT_RUN_TEST:
    LD A,B
    XOR (HL)
    AND C
    RET Z                               ; found one
    DEC E
    JR Z,PAINT_RUN_COUNT

PAINT_RUN_NEXT:
    RRC C
    JR NC,PAINT_RUN_TEST
    INC HL
    JR PAINT_RUN_TEST

PAINT_RUN_COUNT:
    DEC D
    JP P,PAINT_RUN_NEXT
    RET                                 ; NZ: none

; -----------------------------------------------------------------------------
; VIDEO 11 - DEFINE CHARACTER
; -----------------------------------------------------------------------------
; Copies a 10-byte glyph (rows top to bottom, bit 7 leftmost) to the RAM glyph
; table at 0740H, which holds codes 80H-DFH (0740H-0AFFH).
;
; Entry:   C = code 80H-DFH; DE -> ten bytes.
; Exit:    A = 00H, or F8H for any other code.
; -----------------------------------------------------------------------------
CH_DEF:
    LD A,C
    CP E0H
    JR NC,CH_DEF_FAIL                   ; E0H-FFH (S clear here)
    OR A                                ; S = bit 7

CH_DEF_FAIL:
    LD A,F8H                            ; error F8H: not definable
    RET P                               ; 00H-7FH or E0H-FFH
    RES 7,C
    LD B,00H
    LD L,C
    LD H,B
    ADD HL,HL
    ADD HL,HL
    ADD HL,BC
    ADD HL,HL                           ; 10 * (code AND 7FH)
    LD BC,0740H
    ADD HL,BC
    EX DE,HL                            ; DE -> the glyph slot
    LD BC,000AH
    LDIR
    XOR A
    RET

; -----------------------------------------------------------------------------
; VIDEO 03 - CHARACTER POSITION
; -----------------------------------------------------------------------------
; Moves the beam to the top left of a character cell. Columns and rows count
; from 1; 0 keeps that coordinate. X = (column - 1) * 8 * pixel width,
; Y = 959 - 40 * (row - 1).
;
; Entry:   B = column; C = row.
; Exit:    A = 00H, or F9H if the cell is off the screen.
; -----------------------------------------------------------------------------
CH_POS:
    PUSH BC
    LD HL,0000H
    DEC B
    JP M,CH_POS_X                       ; column 0
    LD L,B                              ; column - 1

CH_POS_X:
    LD A,(COLOR_MODE)
    ADD A,04H
    LD B,A

CH_POS_X_SHIFT:
    ADD HL,HL                           ; * 2 ^ (mode + 4): one cell
    DJNZ CH_POS_X_SHIFT
    PUSH HL
    LD DE,FFD8H                         ; -40 per row
    LD HL,03BFH                         ; row 1 starts at the top, Y = 959
    LD B,C
    DEC B
    JP M,CH_POS_Y                       ; row 0
    JR Z,CH_POS_Y                       ; row 1

CH_POS_Y_STEP:
    ADD HL,DE
    DJNZ CH_POS_Y_STEP

CH_POS_Y:
    EX DE,HL                            ; DE = Y
    POP BC                              ; BC = X
    EXX
    LD BC,(X_PHYSICAL)                  ; the current position, for zeros
    LD DE,(Y_PHYSICAL)
    EXX
    POP HL                              ; H = column, L = row
    LD A,L
    OR A
    JR NZ,CH_POS_KEEP_X
    EXX                                 ; row 0: keep Y
    PUSH DE
    EXX
    POP DE

CH_POS_KEEP_X:
    LD A,H
    OR A
    JR NZ,CH_POS_SET
    EXX                                 ; column 0: keep X
    PUSH BC
    EXX
    POP BC

CH_POS_SET:
    LD A,F9H                            ; error F9H: off the screen
    CALL CHECK_X_COORDINATE
    RET C
    CALL CHECK_Y_COORDINATE
    RET C
    JP PIXEL_ADDRESS

; =============================================================================
; SCREEN EDITOR (device class 2)
; =============================================================================
; The editor keeps the text of the screen twice: as video pixels and as an
; ASCII screen at 0100H-06FFH, 24 rows of 64 bytes (row r, column c at
; 0100H + (r-1)*64 + c-1). Only the first ED_ROW_LEN bytes of a row are used:
; 40H, 20H or 10H characters in the 2, 4 and 16 colour modes (64, 32 and 16;
; 40 A's fit one row after GRAPHICS 2 in the emulator).
;
; CU_Y/CU_X hold the cursor's 1-based row and column, read together as
; LD BC,(CU_Y): C = row, B = column. A row status byte per row at ED_ROW_DESC
; (row r at 0E4FH + r) holds the number of characters typed in that row in
; bits 0-6; bit 7 means the text continues on the next row. Rows linked this
; way form a paragraph (one logical line); RETURN reads back a whole
; paragraph, and typing past the end of a row links a new row below.
;
; Character output (ED_CHOUT) and keyboard input share EDITOR_CHAR_DISPATCH:
; codes 20H-DFH are drawn, the others are looked up in EDITOR_COMMAND_TABLE.
; CR only returns to column 1 and LF moves below the paragraph keeping the
; column (PRINT "ABCD";CHR$(13);"X" shows XBCD; checked in the emulator).
;
; CU_STATE: 00H a fresh input; 80H CU_FIX saved the position to read from;
; 01H a paragraph is being returned one character per call.
; -----------------------------------------------------------------------------
; EDITOR DEVICE JUMP TABLE
; -----------------------------------------------------------------------------

EDITOR_JUMP_TABLE:
    DB 05H                                ; 5 functions
    DW ED_INT                             ; 0  interrupt: blink the cursor
    DW ED_CHIN_OUT                        ; 1  character in/out
    DW ED_BKIN_OUT                        ; 2  block in/out
    DW CU_POS                             ; 3  position the cursor
    DW CU_FIX                             ; 4  save the cursor position

; -----------------------------------------------------------------------------
; EDITOR 00 - CURSOR INTERRUPT
; -----------------------------------------------------------------------------
; Called on every interrupt while INT_DES bit 2 is clear (only while
; ED_CHIN waits for a key). CU_BLINK counts 00H-14H with the cell shown,
; then 80H-94H with the cursor glyph drawn over it: 20 ticks (0.4 s) each.
; The glyph shows the lock mode: 7FH none, 9EH CTRL, 9FH SHIFT, 8FH ALT.
; -----------------------------------------------------------------------------

ED_INT:
    LD A,50H                            ; U0 U1 VID SYS: video RAM at 8000H
    OUT (02H),A
    LD HL,CU_BLINK
    LD BC,(CU_Y)                        ; C = row, B = column
    INC (HL)
    LD A,94H
    SUB (HL)                            ; 94H - counter
    JR Z,ED_INT_RESTORE                 ; counter 94H: restore the cell (and set 00H)
    CP 80H                              ; counter 14H?
    RET NZ                              ; no: nothing to do
    LD (HL),A                           ; counter = 80H
    LD A,(LOCK_KEY)
    LD D,7FH                            ; no lock
    OR A
    JR Z,ED_INT_DRAW
    LD D,9EH                            ; CTRL (bit 0)
    RRCA
    JR C,ED_INT_DRAW
    LD D,9FH                            ; SHIFT (bit 1)
    RRCA
    JR C,ED_INT_DRAW
    LD D,8FH                            ; ALT

ED_INT_DRAW:
    LD A,D
    JP EDITOR_DRAW_CHAR                 ; draw the cursor glyph at the cursor

ED_INT_RESTORE:
    LD (HL),A
    JP CU_RESTORE_CELL

; -----------------------------------------------------------------------------
; EDITOR INITIALIZATION
; -----------------------------------------------------------------------------
; Clears 0E48H-0E67H (cursor state and the row status bytes), puts the
; cursor at row 1, column 1, fills the ASCII screen with spaces and copies
; the colour mode's EDITOR_MODE_TABLE entry to ED_MODE_VECTOR as
; JP renderer, ED_ROW_LEN and ED_CHAR_WIDTH. Video RAM is not cleared.
; -----------------------------------------------------------------------------

EDITOR_INIT:
    LD HL,CU_BLINK
    LD B,20H                            ; 32 bytes
    XOR A

EDITOR_INIT_CLEAR:
    LD (HL),A
    INC HL
    DJNZ EDITOR_INIT_CLEAR
    LD HL,0101H                         ; row 1, column 1
    LD (CU_Y),HL
    LD HL,0100H                         ; the ASCII screen
    LD DE,0101H
    LD BC,05FFH                         ; 1536 bytes
    LD (HL),20H                         ; of spaces
    LDIR
    LD A,(COLOR_MODE)                   ; 0, 1 or 2
    ADD A,A                             ; 4 bytes per entry
    ADD A,A
    LD HL,EDITOR_MODE_TABLE
    LD C,A
    ADD HL,BC                           ; (B = 0 after the LDIR)
    LD DE,ED_MODE_VECTOR
    LD A,C3H                            ; JP
    LD (DE),A
    INC DE
    LD C,04H                            ; renderer, row length, cell width
    LDIR
    RET

; Per colour mode: renderer, characters per row, bytes per character cell.

EDITOR_MODE_TABLE:
    DW EDITOR_RENDER_MODE2              ; 2 colours:
    DB 40H, 01H                         ; 64 characters, 1 byte each
    DW EDITOR_RENDER_MODE4              ; 4 colours:
    DB 20H, 02H                         ; 32 characters, 2 bytes each
    DW EDITOR_RENDER_MODE16             ; 16 colours:
    DB 10H, 04H                         ; 16 characters, 4 bytes each

; -----------------------------------------------------------------------------
; EDITOR 04 - CU_FIX: FIX THE INPUT START
; -----------------------------------------------------------------------------
; Saves the cursor position in CU_SAVED_POS and sets CU_STATE = 80H, so that
; the next RETURN returns the text from there instead of from the start of
; the paragraph (INPUT does this after printing its prompt).
; -----------------------------------------------------------------------------

CU_FIX:
    LD HL,(CU_Y)
    LD (CU_SAVED_POS),HL
    LD A,80H
    JR ED_SET_STATE

; -----------------------------------------------------------------------------
; EDITOR 03 - CU_POS: POSITION THE CURSOR
; -----------------------------------------------------------------------------
; Entry:  B = column (1-ED_ROW_LEN), C = row (1-24); 0 keeps that coordinate.
; Exit:   A = 00H, CU_STATE = 00H; A = F6H if a value is out of range (the
;         cursor is unchanged).
; -----------------------------------------------------------------------------

CU_POS:
    LD HL,(CU_Y)                        ; L = row, H = column
    LD A,B
    OR A
    JR Z,CU_POS_ROW                     ; keep the column
    LD A,(ED_ROW_LEN)
    CP B
    JR C,CU_POS_ERROR                   ; past the row length
    LD H,B

CU_POS_ROW:
    LD A,C
    OR A
    JR Z,CU_POS_SET                     ; keep the row
    LD A,18H                            ; 24 rows
    CP C
    JR C,CU_POS_ERROR
    LD L,C

CU_POS_SET:
    LD (CU_Y),HL

ED_CLEAR_STATE:
    XOR A                               ; CU_STATE = 00H

ED_SET_STATE:
    LD (CU_STATE),A                     ; CU_STATE = A
    XOR A                               ; no error
    RET

CU_POS_ERROR:
    LD A,F6H                            ; error F6H
    RET

; -----------------------------------------------------------------------------
; EDITOR 02 - BLOCK INPUT/OUTPUT
; -----------------------------------------------------------------------------
; Repeats ED_CHOUT or ED_CHIN for a counted buffer through the generic
; OUT_CHARS_SAFE / IN_CHARS_SAFE wrappers. The sign flag from the dispatcher
; selects the direction (M: input).
; -----------------------------------------------------------------------------

ED_BKIN_OUT:
    EXX
    CALL EDITOR_COLOR_BYTES             ; paper and ink patterns (flags kept)
    EXX
    LD HL,ED_CHOUT
    JP P,OUT_CHARS_SAFE                 ; output
    LD HL,ED_CHIN
    JP IN_CHARS_SAFE                    ; input

; -----------------------------------------------------------------------------
; EDITOR 01 - CHARACTER INPUT/OUTPUT
; -----------------------------------------------------------------------------
; Output (P): C = the character; see ED_CHOUT.
; Input (M): returns C = the next character and A = 00H. With CU_STATE bit 0
; set it returns the next character of the paragraph being read. Otherwise it
; shows the cursor and lets the user edit until RETURN or ESC: every other key
; goes through EDITOR_CHAR_DISPATCH. RETURN starts reading back the paragraph
; (from the CU_FIX position while CU_STATE is 80H, else from its first row);
; the characters come one per call, then 0DH. ESC returns 1BH and forgets the
; CU_FIX position. CTRL+ESC returns the keyboard's error (NZ).
; -----------------------------------------------------------------------------

ED_CHIN_OUT:
    CALL EDITOR_COLOR_BYTES             ; paper and ink patterns (flags kept)
    JP P,ED_CHOUT                       ; output

ED_CHIN:
    LD A,50H                            ; U0 U1 VID SYS
    LD (P_SAVE),A
    OUT (02H),A
    LD A,(CU_STATE)                     ; reading back a paragraph?
    RRCA
    JP C,ED_CHIN_NEXT_CHAR              ; yes: the next character

ED_CHIN_KEY:
    CALL ROW_STATUS_ADDRESS             ; HL -> the cursor row's status
    LD BC,(CU_Y)
    PUSH BC
    LD DE,(CU_SAVED_POS)                ; E = saved row, D = saved column

ED_CHIN_CHECK_FIX:
    LD A,C                              ; cursor row before the saved row?
    CP E
    JR C,ED_CHIN_DROP_FIX               ; yes: forget the CU_FIX position
    JR NZ,ED_CHIN_ROW_UP                ; below it: look at the rows above
    LD A,B                              ; same row: cursor before the saved column?
    CP D
    JR NC,ED_CHIN_WAIT                  ; no: keep it

ED_CHIN_DROP_FIX:
    CALL ED_CLEAR_STATE                 ; CU_STATE = 00H
    JR ED_CHIN_WAIT

ED_CHIN_ROW_UP:
    DEC C                               ; one row up
    JR Z,ED_CHIN_DROP_FIX
    DEC HL                              ; the row above
    BIT 7,(HL)                          ; does it continue into this one?
    LD D,01H                            ; then any column of the saved row will do
    JR NZ,ED_CHIN_CHECK_FIX             ; yes: compare again (otherwise the position is kept)

ED_CHIN_WAIT:
    POP BC                              ; BC = cursor
    CALL CU_SAVE_CELL                   ; save the cell under the cursor
    LD A,13H                            ; the cursor appears on the next tick
    LD (CU_BLINK),A
    LD HL,INT_DES
    RES 2,(HL)                          ; enable the cursor interrupt (ED_INT)
    RST 30H                             ; wait for a key
    DB 91H                                ; RST 30H fn 91H: keyboard 1, input -> KB_CHIN
    SET 2,(HL)                          ; disable it again
    PUSH AF
    PUSH BC
    LD BC,(CU_Y)
    CALL CU_RESTORE_CELL                ; put the cell back
    POP BC
    POP AF
    RET NZ                              ; CTRL+ESC: return the error
    LD A,C                              ; C = the key
    CP 1BH                              ; ESC: return 1BH, forget the CU_FIX position
    JR Z,ED_CLEAR_STATE
    CP 0DH                              ; RETURN
    JR Z,ED_CHIN_RETURN
    CALL EDITOR_CHAR_DISPATCH           ; edit with the key
    JR ED_CHIN_KEY                      ; and wait for the next one

; ED_CHOUT: write character C at the cursor. CR (0DH) moves to column 1 of
; the same row; LF (0AH) moves to the row after the cursor's paragraph,
; keeping the column (PRINT "AB";CHR$(10);"C" puts C under the space after
; B in the emulator). Other codes go to EDITOR_CHAR_DISPATCH. Always ends
; with CU_STATE = 00H and A = 00H.

ED_CHOUT:
    LD A,50H                            ; U0 U1 VID SYS
    LD (P_SAVE),A
    OUT (02H),A
    LD HL,ED_CLEAR_STATE                ; return through ED_CLEAR_STATE
    PUSH HL
    LD A,C
    CP 0DH                              ; CR?
    JR NZ,ED_CHOUT_LF
    LD A,01H                            ; column 1
    LD (CU_X),A
    RET

ED_CHOUT_LF:
    CP 0AH                              ; LF?
    JR NZ,ED_CHOUT_CHAR
    LD BC,(CU_Y)

ED_CHOUT_LF_LOOP:
    LD A,C
    CALL ROW_STATUS_OF                  ; does the row continue?
    INC C
    JR C,ED_CHOUT_LF_LOOP               ; yes: the next row
    DEC C                               ; C = the paragraph's last row
    PUSH BC                             ; keep the column
    CALL EDITOR_NEXT_ROW                ; column 1 of the next row (scrolls at row 24)
    POP AF                              ; A = the column
    LD (CU_X),A
    RET

ED_CHOUT_CHAR:
    CALL EDITOR_CHAR_DISPATCH
    XOR A
    RET

ED_CHIN_RETURN:
    LD A,(CU_STATE)
    RLCA                                ; Cy = a CU_FIX position is set
    LD BC,(CU_SAVED_POS)
    CALL NC,EDITOR_PARAGRAPH_START      ; none: the start of the paragraph
    LD (CU_Y),BC                        ; the cursor goes to the start of the text

ED_CHIN_NEXT_CHAR:
    LD BC,(CU_Y)
    LD A,C
    CALL ROW_STATUS_OF                  ; A = characters in the row
    CP B                                ; past the last one?
    JR C,ED_CHIN_END                    ; yes: the end of the text
    CALL ASCII_CURSOR_ADDRESS           ; HL -> the character
    INC B                               ; next column
    LD A,(ED_ROW_LEN)
    CP B
    JR NC,ED_CHIN_GIVE_CHAR
    LD B,01H                            ; past the row: column 1 of the next row
    INC C

ED_CHIN_GIVE_CHAR:
    LD (CU_Y),BC
    LD C,(HL)                           ; C = the character
    LD A,01H                            ; CU_STATE = 01H: more to come
    JP ED_SET_STATE

ED_CHIN_END:
    CALL EDITOR_NEXT_ROW                ; the cursor goes below the text
    LD C,0DH                            ; C = RETURN
    JP ED_CLEAR_STATE                   ; CU_STATE = 00H

; -----------------------------------------------------------------------------
; EDITOR CHARACTER DISPATCH
; -----------------------------------------------------------------------------
; A = 20H-DFH: store the character in the ASCII screen, draw it at the cursor
; and move right. At the end of a row the cursor goes to column 1 of the next
; row, which is linked to the paragraph (EDITOR_INSERT_ROW) unless it already
; belongs to it. Other codes run the matching EDITOR_COMMAND_TABLE routine
; with BC = cursor and A = ED_ROW_LEN; codes not in the table are ignored.
; -----------------------------------------------------------------------------

EDITOR_CHAR_DISPATCH:
    CP 20H
    JR C,EDITOR_COMMAND                 ; control code
    CP E0H
    JR NC,EDITOR_COMMAND                ; E0H-FFH
    EX AF,AF'
    CALL ASCII_CURSOR_ADDRESS           ; HL -> the character in the ASCII screen
    EX AF,AF'
    LD (HL),A                           ; store it
    LD BC,(CU_Y)
    PUSH BC
    CALL EDITOR_DRAW_CHAR               ; draw it
    POP BC
    LD A,C
    CALL ROW_STATUS_OF                  ; A = characters in the row
    CP B
    JR NC,ED_CHAR_ADVANCE
    LD (HL),B                           ; the row now reaches the cursor

ED_CHAR_ADVANCE:
    INC B                               ; next column
    LD A,(ED_ROW_LEN)
    CP B                                ; past the row?
    JR NC,ED_CHAR_SET_CURSOR
    LD B,01H                            ; column 1
    INC C                               ; of the next row
    BIT 7,(HL)                          ; did the row continue already?
    CALL Z,EDITOR_INSERT_ROW            ; no: link a row (B, C may become row 24)

ED_CHAR_SET_CURSOR:
    LD (CU_Y),BC
    RET

EDITOR_COMMAND:
    LD HL,EDITOR_COMMAND_TABLE
    LD B,0BH                            ; 11 commands

EDITOR_COMMAND_SEARCH:
    CP (HL)
    INC HL
    LD E,(HL)
    INC HL
    LD D,(HL)                           ; DE = routine
    INC HL
    JR Z,EDITOR_COMMAND_RUN
    DJNZ EDITOR_COMMAND_SEARCH
    RET                                 ; not a command: ignored

EDITOR_COMMAND_RUN:
    LD BC,(CU_Y)                        ; BC = cursor
    LD A,(ED_ROW_LEN)                   ; A = row length
    EX DE,HL
    JP (HL)

; Editor commands: code, routine.

EDITOR_COMMAND_TABLE:
    DB 13H                              ; CURSOR LEFT
    DW EDITOR_CURSOR_ARROWS
    DB 04H                              ; CURSOR RIGHT
    DW EDITOR_CURSOR_RIGHT
    DB 05H                              ; CURSOR UP
    DW EDITOR_CURSOR_UP
    DB 18H                              ; CURSOR DOWN
    DW EDITOR_CURSOR_DOWN
    DB 16H                              ; INS: insert a space
    DW EDITOR_INSERT_CHAR
    DB 07H                              ; SHIFT+DEL: delete at the cursor
    DW EDITOR_DELETE_AT
    DB 08H                              ; DEL: delete before the cursor
    DW EDITOR_DELETE_BEFORE
    DB 19H                              ; CTRL+Y: delete the line
    DW EDITOR_DELETE_LINE
    DB 0EH                              ; CTRL+N: insert a line
    DW EDITOR_INSERT_LINE
    DB 0BH                              ; CTRL+K: clear to the end of the line
    DW EDITOR_CLEAR_TO_END
    DB 09H                              ; TAB
    DW EDITOR_TAB

; -----------------------------------------------------------------------------
; CURSOR MOVES
; -----------------------------------------------------------------------------
; LEFT from column 1 and RIGHT past the row length move to the end or start of
; the row above or below. No move happens past row 1 or row 24; the screen
; does not scroll.
; -----------------------------------------------------------------------------

EDITOR_CURSOR_ARROWS:
    DEC B                               ; left
    JR NZ,EDITOR_CURSOR_SET
    LD B,A                              ; column 1: the last column of the row above

EDITOR_CURSOR_UP:
    DEC C                               ; up
    JR EDITOR_CURSOR_CHECK

EDITOR_CURSOR_RIGHT:
    INC B                               ; right
    CP B
    JR NC,EDITOR_CURSOR_SET
    LD B,01H                            ; past the row: column 1 of the row below

EDITOR_CURSOR_DOWN:
    INC C                               ; down
    LD A,C
    CP 19H                              ; row 25?

EDITOR_CURSOR_CHECK:
    RET Z                               ; row 0 or 25: no move

EDITOR_CURSOR_SET:
    LD (CU_Y),BC
    RET

; -----------------------------------------------------------------------------
; CTRL+K: CLEAR TO THE END OF THE LINE
; -----------------------------------------------------------------------------
; Clears from the cursor to the end of the row (screen and ASCII screen),
; ends the paragraph at the cursor and deletes its continuation rows
; (PRINT "HELLO";CHR$(19);CHR$(19);CHR$(11);"!" shows HEL! in the emulator).
; DELETE_ROWS_LOOP is shared with CTRL+Y.
; -----------------------------------------------------------------------------

EDITOR_CLEAR_TO_END:
    PUSH BC
    CALL CU_CLEAR_ROW_TAIL              ; clear the video row from the cursor
    POP BC
    CALL ASCII_CURSOR_ADDRESS           ; HL -> the cursor in the ASCII screen
    DEC B                               ; B = characters left in the row
    LD A,(ED_ROW_LEN)
    SUB B                               ; A = cells to the end of the row

CLEAR_TO_END_ASCII:
    LD (HL),20H                         ; spaces
    INC HL
    DEC A
    JR NZ,CLEAR_TO_END_ASCII
    CALL ROW_STATUS_ADDRESS             ; Cy = the row continued
    LD (HL),B                           ; the row now ends before the cursor
    INC C                               ; the next row
    INC HL

DELETE_ROWS_NEXT:
    RET NC                              ; the paragraph has ended

DELETE_ROWS_LOOP:
    LD B,(HL)                           ; B = this row's status
    LD A,C                              ; delete row C (the rows below move up)
    EXX
    CALL EDITOR_DELETE_ROW
    EXX
    RLC B                               ; Cy = it continued
    JR DELETE_ROWS_NEXT

; -----------------------------------------------------------------------------
; TAB: to the next column 9, 17, 25 ...
; -----------------------------------------------------------------------------
; Past the end of the row the cursor goes to column 1 of the next row, which
; is linked to the paragraph. The row length grows to the cursor, so the
; skipped cells (spaces) become part of the text (PRINT "AB";CHR$(9);"C"
; puts C in column 9 in the emulator).
; -----------------------------------------------------------------------------

EDITOR_TAB:
    CALL ROW_STATUS_ADDRESS             ; HL -> the cursor row's status
    EX AF,AF'                           ; keep Cy: the row continues
    LD A,B
    DEC A
    AND F8H
    ADD A,09H                           ; the next multiple of 8, plus 1
    LD B,A
    LD A,(ED_ROW_LEN)
    CP B
    JR NC,EDITOR_TAB_LENGTH             ; fits in the row
    OR 80H                              ; past it: the row is full and continues
    LD (HL),A
    LD B,01H                            ; column 1
    INC C                               ; of the next row
    EX AF,AF'
    CALL NC,EDITOR_INSERT_ROW           ; link a row unless it was linked already

EDITOR_TAB_LENGTH:
    LD A,C
    CALL ROW_STATUS_OF
    DEC B
    CP B                                ; row shorter than the cursor?
    JR NC,EDITOR_TAB_SET
    LD (HL),B                           ; then it reaches the cursor

EDITOR_TAB_SET:
    INC B
    LD (CU_Y),BC
    RET

; CTRL+N: insert an empty row above the cursor's paragraph and put the
; cursor there.

EDITOR_INSERT_LINE:
    CALL EDITOR_PARAGRAPH_START
    JP EDITOR_OPEN_ROW

; CTRL+Y: delete every row of the cursor's paragraph; the cursor stays at
; column 1 of its first row.

EDITOR_DELETE_LINE:
    CALL EDITOR_PARAGRAPH_START
    CALL ROW_STATUS_ADDRESS             ; Cy = the row continues
    JR DELETE_ROWS_LOOP

; -----------------------------------------------------------------------------
; INS: INSERT A SPACE AT THE CURSOR
; -----------------------------------------------------------------------------
; Moves the rest of the paragraph one cell right, row by row from its last
; row up, carrying the last character of each row to the start of the next
; (PRINT "HELLO";CHR$(19);CHR$(19);CHR$(22);"*" shows HEL*LO in the
; emulator). When the last row fills up a row is linked below it; only when
; the cursor is in row 1 of a paragraph filling all 24 rows (C + E = 49
; below) is its last character dropped instead. Nothing happens past the end
; of the text.
; -----------------------------------------------------------------------------

EDITOR_INSERT_CHAR:
    CALL ROW_STATUS_ADDRESS             ; A = characters in the cursor row
    CP B
    RET C                               ; past the text: nothing to do
    LD E,01H                            ; E counts the rows to shift
    JR INS_FIND_END

INS_FIND_END_NEXT:
    INC HL
    INC E

INS_FIND_END:
    LD A,(HL)
    RLCA                                ; Cy = the row continues
    INC C                               ; C = the row after it
    JR C,INS_FIND_END_NEXT
    INC (HL)                            ; the last row gets one character more
    LD A,(ED_ROW_LEN)
    CP (HL)                             ; is it full now?
    JR NZ,INS_ROOM                      ; no
    LD A,E
    ADD A,C
    CP 31H                              ; cursor in row 1, paragraph rows 1-24?
    JR NZ,INS_ADD_ROW
    DEC (HL)                            ; yes: no new row, the last character is lost
    SCF
    JR INS_SHIFT_ROW

INS_ADD_ROW:
    PUSH DE
    PUSH BC
    CALL EDITOR_INSERT_ROW              ; link a row below
    POP AF                              ; B = column, C = row
    POP DE
    LD B,A
    LD A,C
    DEC A
    CALL ROW_STATUS_OF                  ; HL -> the last row's status

INS_ROOM:
    OR A                                ; Cy' clear: keep the last character

INS_SHIFT_ROW:
    EX AF,AF'
    OR A
    DEC C                               ; the row to shift
    DEC E                               ; Z: it is the cursor row
    PUSH DE
    PUSH BC
    PUSH HL
    PUSH AF
    JR Z,INS_SHIFT_VIDEO
    LD B,01H                            ; other rows shift from column 1

INS_SHIFT_VIDEO:
    PUSH BC
    CALL EDITOR_SHIFT_RIGHT             ; move the cells right on the screen
    POP BC
    LD DE,ED_ROW_LEN
    LD A,(DE)
    LD H,A
    LD L,C
    CALL ASCII_ADDRESS_HL               ; HL -> the row's last cell in the ASCII screen
    PUSH HL

    EX AF,AF'
    JR NC,INS_SHIFT_ASCII
    DEC HL                              ; the dropped character's cell is not moved
    INC B

INS_SHIFT_ASCII:
    LD A,(DE)
    SUB B
    LD C,A                              ; BC = characters to move
    LD B,00H
    LD D,H
    LD E,L
    DEC HL
    JR Z,INS_CARRY
    LDDR                                ; move them right

INS_CARRY:
    POP HL
    LD BC,FFC0H
    ADD HL,BC                           ; HL -> the last cell of the row above
    LD B,(HL)                           ; its character moves here
    POP AF
    JR NZ,INS_STORE_CARRY
    LD B,20H                            ; the cursor row: a space

INS_STORE_CARRY:
    LD A,B
    LD (DE),A                           ; store it at the start of the shifted part
    POP HL                              ; HL -> the status of the row above
    POP BC
    POP DE
    DEC HL
    JR NZ,INS_SHIFT_ROW                 ; until the cursor row is done
    LD (CU_Y),BC
    RET

; DEL: move the cursor left (to the end of the row above when that row
; continues into this one), then delete there as SHIFT+DEL. Nothing happens
; at the start of a paragraph.

EDITOR_DELETE_BEFORE:
    DEC B
    JR NZ,DEL_SET_CURSOR
    DEC C                               ; the row above
    RET Z                               ; row 0: nothing
    LD A,C
    CALL ROW_STATUS_OF
    RET NC                              ; not the same paragraph: nothing
    LD B,A                              ; its last column

DEL_SET_CURSOR:
    LD (CU_Y),BC

; -----------------------------------------------------------------------------
; SHIFT+DEL: DELETE THE CHARACTER AT THE CURSOR
; -----------------------------------------------------------------------------
; Moves the rest of the paragraph one cell left, pulling the first character
; of each continuation row up to the end of the row above (PRINT "HELLO";
; CHR$(19);CHR$(19);CHR$(7) shows HELO in the emulator). A continuation row
; that becomes empty is deleted and the row above ends the paragraph.
; -----------------------------------------------------------------------------

EDITOR_DELETE_AT:
    CALL ROW_STATUS_ADDRESS             ; A = characters in the cursor row
    CP B
    RET C                               ; past the text: nothing to do

DC_SHIFT_ROW:
    EX AF,AF'                           ; keep Cy: pull a character up
    LD A,(HL)
    AND 7FH
    SUB B                               ; characters after the cursor
    JR C,DC_DROP_ROW                    ; an empty continuation row
    PUSH HL
    PUSH AF
    PUSH DE                             ; DE -> the last cell of the row above
    PUSH BC
    CALL EDITOR_SHIFT_LEFT              ; move the cells left on the screen
    POP BC
    POP DE
    LD H,B
    LD L,C
    CALL ASCII_ADDRESS_HL               ; HL -> the cursor in the ASCII screen
    EX AF,AF'
    LD A,(HL)                           ; the character here
    JR NC,DC_SHIFT_ASCII
    LD (DE),A                           ; goes to the end of the row above

DC_SHIFT_ASCII:
    LD D,H
    LD E,L
    INC HL
    POP AF
    PUSH BC
    JR Z,DC_BLANK_END
    LD C,A
    LD B,00H
    LDIR                                ; move the rest left

DC_BLANK_END:
    LD A,20H                            ; a space at the end of the row
    LD (DE),A
    POP BC
    INC C                               ; the next row
    LD B,01H                            ; from column 1
    POP HL
    BIT 7,(HL)                          ; does the row continue?
    INC HL
    SCF
    JR NZ,DC_SHIFT_ROW                  ; yes: shift it too
    DEC HL
    DEC (HL)                            ; the last row is one shorter
    RET

DC_DROP_ROW:
    DEC HL
    DEC (HL)                            ; the row above is one shorter
    RES 7,(HL)                          ; and ends the paragraph
    LD A,C                              ; delete the empty row
    JP EDITOR_DELETE_ROW

; -----------------------------------------------------------------------------
; LINK A NEW ROW TO THE PARAGRAPH
; -----------------------------------------------------------------------------
; HL -> the status of the row before C. Marks it as continued. Row C is used
; as it is when empty; otherwise an empty row is opened at C (EDITOR_OPEN_ROW,
; also CTRL+N): the screen, ASCII rows and status bytes from C down move one
; row lower (row 24 is lost) and a saved CU_FIX row moves with them. Past
; row 24 the screen scrolls up instead (EDITOR_ROLL_SCREEN, cursor to row 24,
; column 1).
; -----------------------------------------------------------------------------

EDITOR_INSERT_ROW:
    SET 7,(HL)                          ; continues on the next row
    LD A,C
    CP 19H                              ; past row 24?
    JR Z,EDITOR_ROLL_SCREEN             ; scroll
    INC HL
    LD A,(HL)                           ; row C's status
    OR A
    RET Z                               ; empty: use it

EDITOR_OPEN_ROW:
    PUSH BC
    CALL EDITOR_INSERT_ROW_VIDEO        ; open the row on the screen
    POP BC
    PUSH BC
    LD A,19H
    SUB C                               ; A = rows to move (25 - C)
    LD HL,ED_ROW_DESC+22
    LD DE,ED_ROW_DESC+23
    PUSH DE
    LD B,00H
    LD C,A
    LDDR                                ; move the status bytes down
    INC DE                              ; HL -> row C's status
    EX DE,HL
    LD (HL),C                           ; = 0 (C is 00H after LDDR)
    POP HL
    RES 7,(HL)                          ; row 24 ends the screen's last paragraph
    RRA
    RR C
    RRA
    RR C                                ; BC = (25-C)*64: rows C-1..23 move
    LD B,A
    LD HL,06BFH                         ; from the end of row 23 ...
    LD DE,06FFH                         ; ... and the end of the ASCII screen
    LDDR                                ; ... down one row (row C is blanked next)
    LD B,40H
    LD A,20H                            ; then fill row C with spaces

OPEN_ROW_BLANK:
    INC DE
    LD (DE),A
    DJNZ OPEN_ROW_BLANK
    POP BC
    LD HL,CU_SAVED_POS                  ; the saved CU_FIX row
    LD A,(HL)
    SUB C                               ; before row C?
    RET C                               ; yes: keep it
    INC (HL)                            ; no: it moved down
    RET

; Scroll the whole screen up one row; the cursor goes to row 24, column 1.

EDITOR_ROLL_SCREEN:
    LD A,01H                            ; delete row 1
    CALL EDITOR_DELETE_ROW
    LD BC,0118H                         ; row 24, column 1
    LD (CU_Y),BC
    RET

; -----------------------------------------------------------------------------
; DELETE ROW A
; -----------------------------------------------------------------------------
; The rows below move up on the screen, in the ASCII screen and in the
; status bytes; row 24 becomes empty. A CU_FIX position on the deleted row is
; dropped (CU_STATE = 00H); one below it moves up.
; -----------------------------------------------------------------------------

EDITOR_DELETE_ROW:
    PUSH AF
    LD C,A
    LD HL,CU_SAVED_POS
    SUB (HL)                            ; the saved row?
    CALL Z,ED_SET_STATE                 ; yes: CU_STATE = 00H (and NC)
    JR NC,DELETE_ROW_MOVE               ; above it: keep
    DEC (HL)                            ; below it: one row up

DELETE_ROW_MOVE:
    CALL EDITOR_DELETE_ROW_VIDEO        ; move the video rows up
    POP BC                              ; B = row
    LD A,B
    CALL ROW_STATUS_OF                  ; HL -> its status
    PUSH HL
    LD L,B
    LD H,01H
    CALL ASCII_ADDRESS_HL               ; HL -> the row in the ASCII screen
    EX DE,HL
    LD HL,0040H
    ADD HL,DE                           ; HL -> the row below
    LD A,18H
    SUB B                               ; rows below it
    PUSH AF
    JR Z,DELETE_ROW_BLANK_SETUP         ; row 24: nothing to move
    LD C,00H
    RRA
    RR C
    RRA
    RR C
    LD B,A                              ; BC = rows * 64
    LDIR                                ; move the ASCII rows up

DELETE_ROW_BLANK_SETUP:
    LD B,40H

DELETE_ROW_BLANK:
    DEC HL                              ; fill row 24 with spaces
    LD (HL),20H
    DJNZ DELETE_ROW_BLANK
    POP AF
    LD C,A                              ; C = rows below
    POP HL
    LD D,H
    LD E,L
    INC HL
    JR Z,DELETE_ROW_STATUS_END
    LDIR                                ; move the status bytes up

DELETE_ROW_STATUS_END:
    XOR A
    LD (DE),A                           ; row 24 is empty
    RET

; Column 1 of the next row; from row 24 the screen scrolls.

EDITOR_NEXT_ROW:
    LD A,C
    CP 18H
    JR Z,EDITOR_ROLL_SCREEN
    INC C
    LD B,01H
    LD (CU_Y),BC
    RET

; Move the cursor to column 1 of the first row of its paragraph.

EDITOR_PARAGRAPH_START:
    LD BC,(CU_Y)

PARAGRAPH_START_LOOP:
    OR A
    DEC C                               ; the row above
    LD A,C
    CALL NZ,ROW_STATUS_OF               ; does it continue into this one?
    JR C,PARAGRAPH_START_LOOP           ; yes: go on up
    INC C
    LD B,01H
    LD (CU_Y),BC
    RET

; HL = ED_LINE_PTR = the ASCII screen address of the cursor, or of column H,
; row L (ASCII_ADDRESS_HL): 0100H + (row-1)*64 + column-1.

ASCII_CURSOR_ADDRESS:
    LD HL,(CU_Y)

ASCII_ADDRESS_HL:
    DEC H
    DEC L
    LD A,H
    ADD A,A
    ADD A,A                             ; A = (column-1)*4
    LD H,L
    RR H
    RRA
    RR H
    RRA
    LD L,A                              ; L = (row-1)*64 + column-1, low byte
    LD A,H
    ADD A,01H
    LD H,A                              ; high byte + 01H
    LD (ED_LINE_PTR),HL
    RET

; Row status of the cursor row, or of row A (ROW_STATUS_OF): HL -> the status
; byte, A = characters in the row (bits 0-6), Cy = the row continues.

ROW_STATUS_ADDRESS:
    LD A,(CU_Y)

ROW_STATUS_OF:
    ADD A,4FH                           ; 0E4FH + row
    LD L,A
    LD A,0EH
    ADC A,00H
    LD H,A
    LD A,(HL)
    RLCA
    OR A                                ; Cy clear
    RR A                                ; A = bits 0-6, Cy = bit 7
    RET

; -----------------------------------------------------------------------------
; CHARACTER RENDERERS
; -----------------------------------------------------------------------------
; Entered through ED_MODE_VECTOR from EDITOR_DRAW_CHAR with HL' -> the glyph
; (10 rows of 8 pixels), HL -> the cell in video RAM, B = the paper pattern,
; C = ink XOR paper, B' = 10. Each video byte = (pixels AND C) XOR B: glyph
; pixels in ink, the rest in paper. Video rows are 64 bytes apart. The 2
; colour mode uses one byte per glyph row, the 4 colour mode two (four pixels
; each, as low/high nibble bit pairs) and the 16 colour mode four (two pixels
; each, masks 55H/AAH).
; -----------------------------------------------------------------------------

EDITOR_RENDER_MODE2:
    LD DE,0040H
    EXX

RENDER2_LOOP:
    LD A,(HL)                           ; a glyph row
    EXX
    AND C
    XOR B
    LD (HL),A
    ADD HL,DE                           ; next video row
    EXX
    INC HL
    DJNZ RENDER2_LOOP
    RET

; -----------------------------------------------------------------------------
; EDITOR GLYPH RENDERER - MODE 4
; -----------------------------------------------------------------------------
;
; Renders one glyph in four-color mode, packing two logical pixels per video byte.
;
; The renderer transforms each pair of glyph pixels into the two-bit color representation required
; by mode 4 and writes two adjacent bytes per raster row, for ten rows. It is selected through the
; descriptor copied by EDITOR_INIT.
;
; Entry:
;   Glyph source and editor color work state.
;
; Exit:
;   One mode-4 glyph is present in video RAM.
;
; Effects:
;   Writes twenty video bytes.
;
; Destroys:
;   AF, BC, DE, HL, alternate registers.
; -----------------------------------------------------------------------------
EDITOR_RENDER_MODE4:
    EXX

RENDER4_LOOP:
    LD A,(HL)                           ; a glyph row
    EXX
    LD D,A
    RRCA
    RRCA
    RRCA
    RRCA
    XOR D
    AND C
    LD E,A
    AND 0FH                             ; left four pixels
    XOR D
    AND C
    XOR B
    LD (HL),A
    INC L
    XOR E                               ; right four pixels
    LD (HL),A
    LD DE,003FH
    ADD HL,DE                           ; next video row
    EXX
    INC HL
    DJNZ RENDER4_LOOP
    RET

; -----------------------------------------------------------------------------
; EDITOR GLYPH RENDERER - MODE 16
; -----------------------------------------------------------------------------
;
; Renders one glyph in sixteen-color mode, packing one two-bit glyph pair into each of four bytes
; per raster row.
;
; The mode-16 renderer expands each glyph row into four video bytes using the INK/PAPER pair and
; the TVC two-bit pixel encoding. Ten raster rows are written with a four-byte character width,
; giving ten characters per display row.
;
; Entry:
;   Glyph source and editor color work state.
;
; Exit:
;   One mode-16 glyph is present in video RAM.
;
; Effects:
;   Writes forty video bytes.
;
; Destroys:
;   AF, BC, DE, HL, alternate registers.
; -----------------------------------------------------------------------------
EDITOR_RENDER_MODE16:
    EXX

RENDER16_LOOP:
    LD A,(HL)                           ; a glyph row
    EXX
    RLA                                 ; two pixels per byte: each bit to a pixel mask
    LD E,A
    SBC A,A
    LD D,A
    RL E
    SBC A,A
    XOR D
    AND 55H
    XOR D
    AND C
    XOR B
    LD (HL),A                           ; pixels 0-1
    INC L
    RL E
    SBC A,A
    LD D,A
    RL E
    SBC A,A
    XOR D
    AND 55H
    XOR D
    AND C
    XOR B
    LD (HL),A                           ; pixels 2-3
    INC L
    RL E
    SBC A,A
    LD D,A
    RL E
    SBC A,A
    XOR D
    AND 55H
    XOR D
    AND C
    XOR B
    LD (HL),A                           ; pixels 4-5
    INC L
    RL E
    SBC A,A
    LD D,A
    RL E
    SBC A,A
    XOR D
    AND 55H
    XOR D
    AND C
    XOR B
    LD (HL),A                           ; pixels 6-7
    LD DE,003DH
    ADD HL,DE                           ; next video row
    EXX
    INC HL
    DJNZ RENDER16_LOOP
    RET

; -----------------------------------------------------------------------------
; DRAW CHARACTER A AT ROW C, COLUMN B
; -----------------------------------------------------------------------------
; Glyphs are 10 bytes: codes below 80H from FIXED_CHARACTER_GLYPHS (20H at
; C5B4H), codes 80H-FFH from RAM at 0740H (80H) on. Also draws the cursor
; glyphs (ED_INT).
; -----------------------------------------------------------------------------

EDITOR_DRAW_CHAR:
    EX AF,AF'
    CALL EDITOR_VIDEO_ADDRESS
    PUSH HL
    EX AF,AF'
    LD C,A
    LD B,00H                            ; BC = code
    LD L,C
    LD H,B
    ADD HL,HL
    ADD HL,HL
    ADD HL,BC
    ADD HL,HL                           ; HL = code * 10
    BIT 7,C
    LD BC,FIXED_CHARACTER_GLYPHS-140H
    JR Z,DRAW_CHAR_GLYPH
    LD BC,0740H-0500H

DRAW_CHAR_GLYPH:
    ADD HL,BC                           ; HL -> the glyph
    LD B,0AH                            ; 10 rows
    EXX
    LD A,(CU_PAPER_LINE)
    LD B,A                              ; B = paper
    LD A,(CU_INK_LINE)
    LD C,A                              ; C = ink XOR paper
    POP HL                              ; HL -> video
    JP ED_MODE_VECTOR                   ; the mode's renderer

; Paper pattern to CU_PAPER_LINE, ink XOR paper to CU_INK_LINE; AF is kept.

EDITOR_COLOR_BYTES:
    EX AF,AF'
    CALL PAPER_BYTE                     ; A = B = paper pattern
    LD (CU_PAPER_LINE),A
    CALL INK_BYTE
    XOR B
    LD (CU_INK_LINE),A
    EX AF,AF'
    RET

; Video address of the cell at row C, column B (both 1-based): HL = 8000H +
; (row-1)*640 + (column-1)*cell width. Row 24 starts at B980H.

EDITOR_VIDEO_ADDRESS:
    DEC B
    LD A,(COLOR_MODE)
    OR A
    JR Z,VIDEO_ADDRESS_ROW              ; 2 colours: 1 byte per cell

VIDEO_ADDRESS_SHIFT:
    SLA B                               ; * 2 per mode step
    DEC A
    JR NZ,VIDEO_ADDRESS_SHIFT

VIDEO_ADDRESS_ROW:
    DEC C
    LD A,C
    ADD A,A
    ADD A,A
    ADD A,C
    ADD A,A                             ; A = (row-1)*10
    LD H,A
    XOR A
    SRL H
    RRA
    SCF
    RR H                                ; H = 80H + (row-1)*10/4
    RRA
    OR B
    LD L,A                              ; L = rest * 64 + column offset
    RET

; Save the cell under the cursor (row C, column B) in CU_SAVE_AREA;
; CU_RESTORE_CELL puts it back.

CU_SAVE_CELL:
    CALL EDITOR_VIDEO_ADDRESS
    LD DE,CU_SAVE_AREA
    LD A,(ED_CHAR_WIDTH)
    LD C,A                              ; C = bytes per glyph row
    LD B,0AH                            ; 10 rows

SAVE_CELL_LOOP:
    PUSH BC
    PUSH HL
    LD B,00H
    LDIR
    POP HL
    LD C,40H                            ; next video row
    ADD HL,BC
    POP BC
    DJNZ SAVE_CELL_LOOP
    RET

; -----------------------------------------------------------------------------
; RESTORE CELL UNDER CURSOR
; -----------------------------------------------------------------------------
;
; Restores the saved ten-row cursor cell to video RAM after the cursor overlay is removed.
;
; The inverse of CU_SAVE_CELL: it derives the current cell address and copies the saved width
; bytes from 0E6DH..0E94H back into ten raster rows. ED_INT uses it at the end of the visible
; cursor phase.
;
; Entry:
;   BC = cursor position; backup buffer populated by CU_SAVE_CELL.
;
; Exit:
;   Underlying video cell is restored exactly.
;
; Effects:
;   Writes video RAM.
;
; Destroys:
;   AF, BC, DE, HL.
; -----------------------------------------------------------------------------
CU_RESTORE_CELL:
    CALL EDITOR_VIDEO_ADDRESS
    LD DE,CU_SAVE_AREA
    LD A,(ED_CHAR_WIDTH)
    LD C,A
    LD B,0AH

RESTORE_CELL_LOOP:
    EX DE,HL
    PUSH BC
    PUSH DE
    LD B,00H
    LDIR
    EX DE,HL
    POP HL
    LD C,40H                            ; next video row
    ADD HL,BC
    POP BC
    DJNZ RESTORE_CELL_LOOP
    RET

; CTRL+K on the screen: fill the cursor row with paper from the cursor's cell
; to the right edge, all 10 raster lines.

CU_CLEAR_ROW_TAIL:
    CALL EDITOR_VIDEO_ADDRESS
    LD A,(CU_PAPER_LINE)
    EX AF,AF'
    LD A,3FH
    SUB L
    AND 3FH                             ; bytes after the cursor's first byte
    JR Z,CU_CLEAR_CELL                  ; only one: CU_CLEAR_CELL
    LD C,A
    LD A,L
    LD B,0AH                            ; 10 raster lines

CLEAR_TAIL_LOOP:
    AND 3FH                             ; back to the cursor's column
    OR L
    LD L,A
    EX AF,AF'
    LD (HL),A                           ; paper
    LD D,H
    LD E,L
    INC E
    PUSH BC
    LD B,00H
    LDIR                                ; to the right edge (HL ends in the next line)
    POP BC
    EX DE,HL
    EX AF,AF'
    DJNZ CLEAR_TAIL_LOOP
    RET

; Fill a one-byte-wide cell at HL with paper.

CU_CLEAR_CELL:
    LD DE,0040H
    LD B,0AH
    LD A,(CU_PAPER_LINE)

CLEAR_CELL_LOOP:
    LD (HL),A
    ADD HL,DE
    DJNZ CLEAR_CELL_LOOP
    RET

; Delete video row C: the rows below move up one character row (640 bytes)
; and row 24 is filled with paper.

EDITOR_DELETE_ROW_VIDEO:
    LD A,C
    CP 18H                              ; row 24?
    JR Z,CLEAR_LAST_ROW                 ; just clear it
    LD B,01H
    CALL EDITOR_VIDEO_ADDRESS           ; DE -> row C
    EX DE,HL
    LD HL,B980H
    OR A
    SBC HL,DE
    LD B,H
    LD C,L                              ; BC = bytes from row C to row 24
    LD HL,0280H
    ADD HL,DE                           ; HL -> row C + 1
    LDIR

CLEAR_LAST_ROW:
    LD HL,B980H                         ; row 24
    LD DE,B981H

CLEAR_VIDEO_ROW:
    LD BC,027FH                         ; 640 bytes
    LD A,(CU_PAPER_LINE)
    LD (HL),A
    LDIR
    RET

; Open video row C: rows C-23 move down one character row, row 24 is lost
; and row C is filled with paper.

EDITOR_INSERT_ROW_VIDEO:
    LD A,18H
    SUB C
    JR Z,CLEAR_LAST_ROW                 ; row 24: just clear it
    LD C,A
    ADD A,A
    ADD A,A
    ADD A,C
    ADD A,A
    LD B,A                              ; A = (24-C)*10
    XOR A
    SRL B
    RRA
    SRL B
    RRA
    LD C,A                              ; BC = (24-C)*640
    LD HL,B97FH                         ; the end of row 23 ...
    LD DE,BBFFH                         ; ... to the end of row 24
    LDDR
    INC HL                              ; HL -> row C
    LD D,H
    LD E,L
    INC DE
    JR CLEAR_VIDEO_ROW                  ; clear it

; Copy a character cell (ED_CHAR_WIDTH, or C at MOVE_CELLS_C, bytes by 10
; raster lines) from HL to DE.

EDITOR_MOVE_CELLS:
    LD A,(ED_CHAR_WIDTH)
    LD C,A

; Alternate entry into MOVE_CELLS: callers can supply their own byte count and bypass the default
; character-width setup.

MOVE_CELLS_C:
    LD B,0AH

MOVE_CELLS_LOOP:
    PUSH BC
    PUSH HL
    PUSH DE
    LD B,00H
    LDIR
    LD C,40H                            ; next raster line
    POP HL
    ADD HL,BC
    EX DE,HL
    POP HL
    ADD HL,BC
    POP BC
    DJNZ MOVE_CELLS_LOOP
    RET

; -----------------------------------------------------------------------------
; SHIFT+DEL ON THE SCREEN
; -----------------------------------------------------------------------------
; NZ, A = characters after the cursor: move them one cell left. Then the last
; cell of the row (column = its length) gets the first cell of the next row
; when the row continues (HL -> its status), else paper.
; -----------------------------------------------------------------------------

EDITOR_SHIFT_LEFT:
    JR Z,SHIFT_LEFT_LAST                ; nothing after the cursor
    PUSH HL
    PUSH BC
    LD E,A                              ; E = bytes to move
    LD A,(COLOR_MODE)
    OR A
    JR Z,SHIFT_LEFT_MOVE

SHIFT_LEFT_BYTES:
    SLA E
    DEC A
    JR NZ,SHIFT_LEFT_BYTES

SHIFT_LEFT_MOVE:
    CALL EDITOR_VIDEO_ADDRESS           ; the cursor cell
    LD C,E
    LD D,H
    LD A,(ED_CHAR_WIDTH)
    ADD A,L
    LD E,A                              ; DE -> the cell after it
    EX DE,HL
    CALL MOVE_CELLS_C                   ; move one cell left
    POP BC
    POP HL

SHIFT_LEFT_LAST:
    LD B,(HL)                           ; B = the row's length
    BIT 7,B                             ; does it continue?
    JR Z,EDITOR_CLEAR_CELL_AT           ; no: clear the last cell
    PUSH BC
    RES 7,B
    CALL EDITOR_VIDEO_ADDRESS           ; DE -> the last cell
    EX DE,HL
    POP BC
    INC C
    LD B,01H
    CALL EDITOR_VIDEO_ADDRESS           ; HL -> the first cell of the next row
    JP EDITOR_MOVE_CELLS

; Fill the cell at row C, column B with paper.

EDITOR_CLEAR_CELL_AT:
    CALL EDITOR_VIDEO_ADDRESS
    LD C,0AH                            ; 10 raster lines
    LD DE,0040H

CLEAR_CELL_AT_LOOP:
    LD A,(ED_CHAR_WIDTH)
    LD B,A
    LD A,(CU_PAPER_LINE)
    PUSH HL

CLEAR_CELL_AT_BYTES:
    LD (HL),A
    INC HL
    DJNZ CLEAR_CELL_AT_BYTES
    POP HL
    ADD HL,DE                           ; next raster line
    DEC C
    JR NZ,CLEAR_CELL_AT_LOOP
    RET

; -----------------------------------------------------------------------------
; INS ON THE SCREEN
; -----------------------------------------------------------------------------
; HL -> the row's status, B = first column to move, C = row; Z for the
; cursor row. Moves the cells from column B to the row's last character one
; cell right; then the cell at B gets paper (cursor row) or the last cell of
; the row above (other rows).
; -----------------------------------------------------------------------------

EDITOR_SHIFT_RIGHT:
    PUSH AF
    LD A,(HL)
    AND 7FH
    SUB B
    JR Z,SHIFT_RIGHT_FIRST              ; nothing to move
    LD E,A
    LD A,(COLOR_MODE)
    OR A
    JR Z,SHIFT_RIGHT_MOVE

SHIFT_RIGHT_BYTES:
    SLA E
    DEC A
    JR NZ,SHIFT_RIGHT_BYTES

SHIFT_RIGHT_MOVE:
    PUSH HL
    PUSH BC
    LD B,(HL)
    RES 7,B                             ; B = the last column
    CALL EDITOR_VIDEO_ADDRESS
    DEC HL                              ; HL -> the last byte of the last cell
    LD C,E                              ; BC = bytes to move
    LD B,00H
    EX DE,HL
    LD A,(ED_CHAR_WIDTH)
    LD L,A
    LD H,B
    ADD HL,DE                           ; DE -> one cell further
    EX DE,HL
    LD B,0AH                            ; 10 raster lines

SHIFT_RIGHT_LOOP:
    PUSH BC
    PUSH HL
    PUSH DE
    LD B,00H
    LDDR
    LD C,40H                            ; next raster line
    POP HL
    ADD HL,BC
    EX DE,HL
    POP HL
    ADD HL,BC
    POP BC
    DJNZ SHIFT_RIGHT_LOOP
    POP BC
    POP HL

SHIFT_RIGHT_FIRST:
    POP AF
    JR Z,EDITOR_CLEAR_CELL_AT           ; the cursor row: a blank cell
    EX DE,HL                            ; DE -> the cell at column B
    PUSH BC
    CALL EDITOR_VIDEO_ADDRESS
    POP BC
    EX DE,HL
    DEC C                               ; the row above
    DEC HL
    LD B,(HL)                           ; B = its last column
    RES 7,B
    CALL EDITOR_VIDEO_ADDRESS           ; HL -> its last cell
    JP EDITOR_MOVE_CELLS                ; copy it down

; -----------------------------------------------------------------------------
; KEYBOARD SERVICE TABLE
; -----------------------------------------------------------------------------
; Class 1. Function 2 has no block transfer; it is the RET that ends KB_CHIN.
; -----------------------------------------------------------------------------
KEYBOARD_JUMP_TABLE:
    DB 04H                              ; four functions
    DW KB_INT                           ; 0  interrupt-time scan
    DW KB_CHIN                          ; 1  wait for and read a key
    DW KB_BLOCK_NOP                     ; 2  (no operation)
    DW KB_STATUS                        ; 3  is a key waiting?

; -----------------------------------------------------------------------------
; KEYBOARD INITIALIZATION
; -----------------------------------------------------------------------------
; Sets the default repeat timing (DELAY_KEY 1EH = 30 ticks = 0.6 s before the
; first repeat, RATE_KEY 03H = 60 ms between repeats), clears the lock mode,
; both matrix images and the key work bytes 0BE5H-0BEEH.
; -----------------------------------------------------------------------------
KEYBOARD_INIT:
    LD A,1EH
    LD (DELAY_KEY),A                    ; first repeat after 30 ticks
    LD A,03H
    LD (RATE_KEY),A                     ; then every 3 ticks
    XOR A
    LD (LOCK_KEY),A                     ; no lock mode
    LD HL,KB_PICTURE                    ; clear KB_PICTURE and KB_OLD_PIC,
    LD DE,KB_PICTURE+1                  ; 20 bytes
    LD BC,0013H
    LD (HL),A
    LDIR
    LD HL,KEY_PENDING                   ; clear 0BE5H-0BEEH (B is 0 after LDIR)
    LD DE,KEY_PENDING+1
    LD C,09H
    LD (HL),A
    LDIR
    RET

; -----------------------------------------------------------------------------
; KEYBOARD 03 - STATUS
; -----------------------------------------------------------------------------
; Entry:   none.
; Exit:    A = 00H; C = FFH if KB_INT has queued a key, 00H if not.
; -----------------------------------------------------------------------------
KB_STATUS:
    LD A,(KEY_PENDING)
    LD C,A                              ; C = FFH: a key is waiting
    XOR A
    RET

; -----------------------------------------------------------------------------
; KEYBOARD 01 - CHARACTER INPUT
; -----------------------------------------------------------------------------
; Waits until KB_INT queues a key, then takes it. The wait relies on the
; interrupt running; there is no time-out.
;
; Entry:   none.
; Exit:    C = key code; A = 00H, or F5H if STOP_FLAG is set (CTRL+ESC).
; -----------------------------------------------------------------------------
KB_CHIN:
    LD HL,KEY_PENDING

KB_CHIN_WAIT:
    LD A,(HL)
    OR A
    JR Z,KB_CHIN_WAIT                   ; until the interrupt queues a key
    LD A,(KEY_CODE)
    LD C,A                              ; C = the key
    LD (HL),00H                         ; take it
    LD A,(STOP_FLAG)
    OR A
    RET Z                               ; A = 00H: normal key
    LD A,F5H                            ; error F5H: CTRL+ESC pressed

KB_BLOCK_NOP:
    RET                                 ; as function 2 this returns A = the
                                        ; function byte, which the dispatcher
                                        ; reports as an error

; -----------------------------------------------------------------------------
; KEYBOARD 00 - INTERRUPT SERVICE
; -----------------------------------------------------------------------------
; Runs on every 50 Hz tick. Reads the whole matrix into KB_PICTURE (1 bits =
; pressed) and queues at most one new key in KEY_CODE / KEY_PENDING.
;
; Lock modes. LOCK_KEY holds one of:
;   00H  none
;   01H  caps lock (CTRL+LOCK): letters only are shifted
;   02H  shift lock (SHIFT+LOCK): every key is shifted
;   08H  alt lock (ALT+LOCK)
; LOCK alone clears the mode. A held modifier works against the lock: SHIFT
; with shift lock or caps lock gives the unshifted key, ALT with alt lock gives
; the normal key (see KEY_CODE_TABLE_SELECT). While LOCK is held after setting
; a mode, KEY_LOCK_ACT is FFH and no keys are decoded.
;
; Auto-repeat. A newly accepted key reloads KEY_DELAY_CNT from DELAY_KEY. When
; that count reaches zero the last key (KEY_DIFF_ADDR / KEY_DIFF_MASK) is
; reported again if it is still held, and KEY_RATE_CNT (from RATE_KEY) then
; times the following repeats. On the joystick rows, holding two directions
; makes them alternate.
;
; HOLD. CTRL+P (code 10H) is not queued; it sets HOLD_STATE and KB_INT then
; keeps scanning inside the interrupt, freezing the machine, until another key
; is pressed. That key ends the hold, is queued, and clears STOP_FLAG unless
; CTRL+ESC is down. HOLD_KEY = FFH disables this.
; -----------------------------------------------------------------------------
KB_INT:
    LD A,(LOCK_KEY)
    AND 0BH                             ; valid lock bits are 0, 1 and 3;
    LD B,A
    NEG                                 ; keep only the lowest one that is set
    AND B
    LD (LOCK_KEY),A
    CALL KEY_MATRIX_READ                ; KB_PICTURE = keys down; IY -> it; B = 0
    LD HL,KEY_LOCK_ACT
    BIT 5,(IY+06H)                      ; LOCK (row 6, column 5) down?
    JR Z,KB_INT_KEYS
    LD A,(HL)
    OR A
    RET NZ                              ; LOCK still held after setting a mode
    DEC (HL)                            ; KEY_LOCK_ACT = FFH
    LD A,01H                            ; CTRL+LOCK gives 01H,
    CALL KEY_MODIFIER_STATE             ; SHIFT 02H, ALT 08H, LOCK alone 00H
    LD (LOCK_KEY),A                     ; new lock mode
    RET NZ                              ; a mode was set: decode nothing yet

KB_INT_KEYS:
    LD (HL),B                           ; KEY_LOCK_ACT = 00H
    LD A,04H                            ; CTRL gives 04H,
    CALL KEY_MODIFIER_STATE             ; SHIFT 02H, ALT 08H, none 00H
    LD (KEY_MODIFIER),A

KB_INT_DECODE:
    XOR A                               ; Z: KB_PICTURE is fresh, do not rescan

KB_INT_DECODE_SCAN:
    CALL KEY_MATRIX_DECODE              ; C = code, E = FFH if there is none
    INC E
    JR Z,KB_INT_NO_KEY
    LD A,C
    LD (KEY_CODE),A                     ; queue the key
    LD A,FFH
    LD (KEY_PENDING),A
    LD A,(DELAY_KEY)                    ; restart the repeat delay
    LD (KEY_DELAY_CNT),A
    RET

KB_INT_NO_KEY:
    LD A,(HL)                           ; HL = HOLD_STATE
    OR A                                ; NZ: holding; rescan (CALL NZ in the
    JR NZ,KB_INT_DECODE_SCAN            ; decoder) until a key arrives

; No new key: count down for auto-repeat.

    LD HL,KEY_DELAY_CNT
    CALL KEY_COUNTDOWN                  ; Cy when the delay just expired
    INC HL                              ; HL = KEY_RATE_CNT
    CALL NC,KEY_COUNTDOWN               ; otherwise count the rate
    RET NC                              ; neither expired
    LD A,(KEY_DIFF_MASK)                ; the key to repeat: bit ...
    LD C,A
    LD DE,(KEY_DIFF_ADDR)               ; ... in this KB_OLD_PIC row
    LD HL,KB_OLD_PIC+9                  ; Cy is set: HL - DE - 1 = 0
    SBC HL,DE                           ; for row 8
    EX DE,HL                            ; HL = row address
    JR Z,KEY_REPEAT_JOYSTICK
    OR A
    EX DE,HL
    LD HL,KB_OLD_PIC+9
    SBC HL,DE                           ; zero for row 9
    EX DE,HL                            ; HL = row address
    JR NZ,KEY_REPEAT_HELD

KEY_REPEAT_JOYSTICK:
    LD D,66H                            ; up, down, right, left bits
    AND D
    JR Z,KEY_REPEAT_HELD                ; fire, accel or INS: repeat normally
    XOR D                               ; the other directions ...
    AND (HL)                            ; ... that are still held
    JR NZ,KEY_REPEAT_AGAIN              ; report those instead

KEY_REPEAT_HELD:
    LD A,C
    AND (HL)                            ; is the key still held?
    JR NZ,KEY_REPEAT_AGAIN
    LD HL,KB_OLD_PIC                    ; released: forget every held key,
    LD B,0AH                            ; so keys still down are reported
                                        ; again as new presses

KEY_FORGET_ALL:
    LD (HL),A
    INC HL
    DJNZ KEY_FORGET_ALL
    LD (KEY_RATE_CNT),A                 ; no repeat pending
    RET

KEY_REPEAT_AGAIN:
    CPL                                 ; clear the bit(s) in KB_OLD_PIC so the
    AND (HL)                            ; decoder sees them as newly pressed
    LD (HL),A
    LD A,(RATE_KEY)
    LD (KEY_RATE_CNT),A                 ; time the next repeat
    JR KB_INT_DECODE

; Count (HL) down. Z, NC: already zero. NZ, NC: still running. Cy: reached
; zero now.

KEY_COUNTDOWN:
    LD A,(HL)
    OR A
    RET Z
    DEC (HL)
    RET NZ
    SCF
    RET

; -----------------------------------------------------------------------------
; KEYBOARD MATRIX DECODER
; -----------------------------------------------------------------------------
; Finds the first newly pressed key (rows 9 down to 0, lowest bit first),
; records it in KB_OLD_PIC, KEY_DIFF_ADDR and KEY_DIFF_MASK, and translates it
; with the code tables. The modifier and LOCK keys are removed from
; KB_PICTURE first, so they never produce a code. Keys released since the last
; scan are removed from KB_OLD_PIC.
;
; The table index is (7 - column) * 10 + row: each table holds the ten rows
; of column 7, then column 6, and so on.
;
; Entry:   NZ to rescan the matrix first, Z to use KB_PICTURE as it is.
; Exit:    E = FFH if no key; otherwise C = code.
;          HL = HOLD_STATE in both cases.
; -----------------------------------------------------------------------------
KEY_MATRIX_DECODE:
    CALL NZ,KEY_MATRIX_READ
    RES 3,(IY+06H)                      ; ignore SHIFT,
    RES 4,(IY+07H)                      ; CTRL,
    RES 0,(IY+07H)                      ; ALT
    RES 5,(IY+06H)                      ; and LOCK
    LD HL,HOLD_STATE                    ; alternate set: HL' = HOLD_STATE,
    LD DE,000AH                         ; E' = row counter, D' = 0
    EXX
    LD HL,KB_OLD_PIC+10                 ; HL -> just past KB_OLD_PIC
    LD DE,KB_OLD_PIC                    ; DE -> just past KB_PICTURE

KEY_DECODE_ROW:
    DEC DE                              ; DE -> KB_PICTURE row
    DEC HL                              ; HL -> KB_OLD_PIC row
    EXX
    DEC E                               ; E' = row 9..0
    RET M                               ; all rows done: E' = FFH, no key
    EXX
    LD A,(DE)                           ; A = keys down now
    LD B,A
    XOR (HL)
    CPL
    AND (HL)                            ; keys down before and now
    LD (HL),A                           ; drop released keys from KB_OLD_PIC
    XOR B                               ; keys down now but not before
    JR Z,KEY_DECODE_ROW
    LD B,A
    NEG
    AND B                               ; isolate the lowest new key
    LD B,A
    XOR (HL)
    LD (HL),A                           ; mark it as seen
    LD A,B
    LD (KEY_DIFF_ADDR),HL               ; remember it for auto-repeat
    LD (KEY_DIFF_MASK),A
    LD A,50H                            ; A = 80 - 10 * (column + 1)

KEY_DECODE_COLUMN:
    SUB 0AH
    SRL B
    JR NC,KEY_DECODE_COLUMN             ; = (7 - column) * 10
    EXX
    ADD A,E                             ; + row
    LD E,A                              ; DE = table index (D is 0)
    LD A,(KEY_MODIFIER)
    LD B,A
    LD A,(LOCK_KEY)
    XOR B                               ; B = held modifier XOR lock mode
    LD B,A
    PUSH HL                             ; HL = HOLD_STATE
    CALL KEY_CODE_TABLE_SELECT          ; C = code
    POP HL
    LD A,(HOLD_KEY)
    INC A
    RET Z                               ; HOLD disabled: return the key
    LD A,(HL)
    OR A
    LD A,C
    JR Z,KEY_HOLD_CHECK                 ; not holding: is this CTRL+P?
    LD A,(PORT03_MIRROR)                ; holding: this key ends the hold.
    AND F0H                             ; Read row 7 directly
    OR 07H
    OUT (03H),A
    IN A,(58H)
    AND 18H                             ; ESC (bit 3) and CTRL (bit 4), 0 = down
    JR Z,KEY_HOLD_END                   ; CTRL+ESC: keep STOP_FLAG
    XOR A
    LD (STOP_FLAG),A                    ; any other key cancels the stop
    JR KEY_HOLD_END

KEY_HOLD_CHECK:
    CP 10H                              ; CTRL+P?
    JR Z,KEY_HOLD_START

KEY_HOLD_END:
    LD (HL),00H                         ; not holding
    RET

KEY_HOLD_START:
    DEC (HL)                            ; HOLD_STATE = FFH
    LD E,FFH                            ; and report no key
    RET

; -----------------------------------------------------------------------------
; KEYBOARD CODE-TABLE SELECTOR
; -----------------------------------------------------------------------------
; B = held modifier XOR lock mode (bit 0 caps lock, bit 1 shift, bit 2 CTRL,
; bit 3 alt). Because of the XOR, a held SHIFT cancels shift lock and a held
; ALT cancels alt lock. Caps lock shifts only letters: a-z (61H-7AH) and the
; accented lower-case letters 90H-98H. With caps lock, SHIFT gives lower case.
;
;   CTRL held                       KEY_TABLE_CTRL
;   caps lock, letter               KEY_TABLE_SHIFT, or normal with SHIFT
;   otherwise shift                 KEY_TABLE_SHIFT
;   otherwise alt                   KEY_TABLE_ALT
;   otherwise                       KEYBOARD_CODE_TABLES (normal)
;
; A table byte of FFH (CTRL+ESC) sets STOP_FLAG and is returned as ESC (1BH).
;
; Entry:   DE = table index; B as above.
; Exit:    C = code.
; -----------------------------------------------------------------------------
KEY_CODE_TABLE_SELECT:
    LD HL,KEY_TABLE_READ                ; most paths RET into KEY_TABLE_READ
    PUSH HL                             ; with HL = the chosen table
    LD HL,KEY_TABLE_CTRL
    BIT 2,B                             ; CTRL held
    RET NZ
    BIT 0,B                             ; caps lock?
    JR Z,KEY_TABLE_NOT_CAPS
    LD HL,KEYBOARD_CODE_TABLES          ; look at the normal code:
    ADD HL,DE
    LD A,(HL)
    CP 61H                              ; is it a lower-case letter?
    JR C,KEY_TABLE_NOT_CAPS
    CP 7BH
    JR C,KEY_TABLE_CAPS                 ; a-z
    CP 90H
    JR C,KEY_TABLE_NOT_CAPS
    CP 99H
    JR NC,KEY_TABLE_NOT_CAPS            ; not 90H-98H

KEY_TABLE_CAPS:
    LD HL,KEY_TABLE_SHIFT               ; letter with caps lock: shifted ...
    BIT 1,B
    RET Z
    LD HL,KEYBOARD_CODE_TABLES          ; ... unless SHIFT is held
    RET

KEY_TABLE_NOT_CAPS:
    LD HL,KEY_TABLE_SHIFT
    BIT 1,B                             ; shift (held or locked)
    RET NZ
    LD HL,KEY_TABLE_ALT
    BIT 3,B                             ; alt (held or locked)
    RET NZ
    POP HL                              ; normal table: drop the return
    LD HL,KEYBOARD_CODE_TABLES          ; address and fall through

KEY_TABLE_READ:
    ADD HL,DE
    LD C,(HL)                           ; C = code
    LD A,C
    CP FFH                              ; CTRL+ESC?
    RET NZ
    LD (STOP_FLAG),A                    ; STOP_FLAG = FFH
    LD C,1BH                            ; and return ESC
    RET

; -----------------------------------------------------------------------------
; MODIFIER KEY STATE
; -----------------------------------------------------------------------------
; Entry:   A = value to return for CTRL; IY = KB_PICTURE.
; Exit:    A = that value if CTRL is down, else 02H for SHIFT, 08H for ALT,
;          00H for none; Z only for none.
; -----------------------------------------------------------------------------
KEY_MODIFIER_STATE:
    BIT 4,(IY+07H)                      ; CTRL (row 7, column 4)
    RET NZ
    LD A,02H
    BIT 3,(IY+06H)                      ; SHIFT (row 6, column 3)
    RET NZ
    BIT 0,(IY+07H)                      ; ALT (row 7, column 0)
    LD A,08H
    RET NZ
    XOR A
    RET

; -----------------------------------------------------------------------------
; PHYSICAL KEYBOARD SCAN
; -----------------------------------------------------------------------------
; Reads rows 0-9 into KB_PICTURE, inverted so that 1 = pressed. Port 03H keeps
; the card-select bits from PORT03_MIRROR; it is left selecting row 9 and the
; mirror is not updated.
;
; Exit:    HL -> KB_PICTURE+10; IY = KB_PICTURE; B = 0.
; -----------------------------------------------------------------------------
KEY_MATRIX_READ:
    LD A,(PORT03_MIRROR)
    AND F0H                             ; keep the card select, row 0
    LD C,A
    LD HL,KB_PICTURE
    PUSH HL
    POP IY                              ; IY = KB_PICTURE for the bit tests
    LD B,0AH                            ; ten rows

KEY_MATRIX_ROW:
    LD A,C
    OUT (03H),A                         ; select the row
    IN A,(58H)                          ; 0 = pressed
    CPL                                 ; 1 = pressed
    LD (HL),A
    INC C
    INC HL
    DJNZ KEY_MATRIX_ROW
    RET

; -----------------------------------------------------------------------------
; KEYBOARD CODE TABLES
; -----------------------------------------------------------------------------
; Four 80-byte tables: normal, shift, CTRL and alt. Each line below is one
; matrix column, rows 0-9; the comment names the keys in that column (row 8 is
; INS and the built-in joystick, row 9 the second joystick). Besides the '*'
; key, 2AH fills the modifier and LOCK positions and the positions with no
; key; the decoder never looks those up. Row 9 column 0 has no key; the four tables hold 'C', 'I',
; 'S', 'L' there. FFH in the CTRL table is CTRL+ESC (see KEY_TABLE_READ).
; -----------------------------------------------------------------------------
KEYBOARD_CODE_TABLES:
    DB 34H, 37H, 72H, 75H, 66H, 6AH, 76H, 6DH, 2AH, 2AH  ; C7: 4 7 r u f j v m - -
    DB 31H, 94H, 71H, 70H, 61H, 91H, 79H, 2DH, 13H, F3H  ; C6: 1 ö q p a é y - LT LT2
    DB 92H, 93H, 40H, 96H, 3CH, 98H, 2AH, 20H, 04H, E4H  ; C5: í ó @ ú < ű LOCK SPC RT RT2
    DB 36H, 2AH, 7AH, 5BH, 68H, 0DH, 6EH, 2AH, 01H, E1H  ; C4: 6 * z [ h RET n CTRL ACC ACC2
    DB 30H, 97H, 3BH, 95H, 5CH, 90H, 2AH, 1BH, 06H, E6H  ; C3: 0 ü ; ő \ á SHIFT ESC FIRE FIRE2
    DB 32H, 39H, 77H, 6FH, 73H, 6CH, 78H, 2EH, 18H, F8H  ; C2: 2 9 w o s l x . DN DN2
    DB 33H, 38H, 65H, 69H, 64H, 6BH, 63H, 2CH, 05H, E5H  ; C1: 3 8 e i d k c , UP UP2
    DB 35H, 5EH, 74H, 5DH, 67H, 08H, 62H, 2AH, 16H, 43H  ; C0: 5 ^ t ] g DEL b ALT INS -

KEY_TABLE_SHIFT:
    DB 21H, 3DH, 52H, 55H, 46H, 4AH, 56H, 4DH, 2AH, 2AH  ; C7: 4 7 r u f j v m - -
    DB 27H, 84H, 51H, 50H, 41H, 81H, 59H, 5FH, 13H, F3H  ; C6: 1 ö q p a é y - LT LT2
    DB 82H, 83H, 60H, 86H, 3EH, 88H, 2AH, 20H, 04H, E4H  ; C5: í ó @ ú < ű LOCK SPC RT RT2
    DB 2FH, 23H, 5AH, 7BH, 48H, 0DH, 4EH, 2AH, 01H, E1H  ; C4: 6 * z [ h RET n CTRL ACC ACC2
    DB 26H, 87H, 24H, 85H, 7CH, 80H, 2AH, 1BH, 06H, E6H  ; C3: 0 ü ; ő \ á SHIFT ESC FIRE FIRE2
    DB 22H, 29H, 57H, 4FH, 53H, 4CH, 58H, 3AH, 18H, F8H  ; C2: 2 9 w o s l x . DN DN2
    DB 2BH, 28H, 45H, 49H, 44H, 4BH, 43H, 3FH, 05H, E5H  ; C1: 3 8 e i d k c , UP UP2
    DB 25H, 7EH, 54H, 7DH, 47H, 07H, 42H, 2AH, 16H, 49H  ; C0: 5 ^ t ] g DEL b ALT INS -

KEY_TABLE_CTRL:
    DB 8BH, 9CH, 12H, 15H, 06H, 0AH, 16H, 0DH, 2AH, 2AH  ; C7: 4 7 r u f j v m - -
    DB 99H, DCH, 11H, 10H, 01H, D9H, 19H, 1FH, 13H, F3H  ; C6: 1 ö q p a é y - LT LT2
    DB DAH, DBH, 00H, DEH, 3CH, 98H, 2AH, 20H, 04H, E4H  ; C5: í ó @ ú < ű LOCK SPC RT RT2
    DB 8CH, 8EH, 1AH, 1BH, 08H, 0DH, 0EH, 2AH, 01H, E1H  ; C4: 6 * z [ h RET n CTRL ACC ACC2
    DB 89H, DFH, 3BH, DDH, 1CH, CFH, 2AH, FFH, 06H, E6H  ; C3: 0 ü ; ő \ á SHIFT ESC FIRE FIRE2
    DB 8AH, 9DH, 17H, 0FH, 13H, 0CH, 18H, 2EH, 18H, F8H  ; C2: 2 9 w o s l x . DN DN2
    DB 9AH, 8DH, 05H, 09H, 04H, 0BH, 03H, 2CH, 05H, E5H  ; C1: 3 8 e i d k c , UP UP2
    DB 9BH, 1EH, 14H, 1DH, 07H, 08H, 02H, 2AH, 16H, 53H  ; C0: 5 ^ t ] g DEL b ALT INS -

KEY_TABLE_ALT:
    DB A4H, A7H, C2H, C5H, B6H, BAH, C6H, BDH, 2AH, 2AH  ; C7: 4 7 r u f j v m - -
    DB A1H, D4H, C1H, C0H, B1H, D1H, C9H, ADH, 13H, F3H  ; C6: 1 ö q p a é y - LT LT2
    DB D2H, D3H, B0H, D6H, ACH, D8H, 2AH, 20H, 04H, E4H  ; C5: í ó @ ú < ű LOCK SPC RT RT2
    DB A6H, AAH, CAH, CBH, B8H, 0DH, BEH, 2AH, 01H, E1H  ; C4: 6 * z [ h RET n CTRL ACC ACC2
    DB A0H, D7H, ABH, D5H, CCH, D0H, 2AH, 1BH, 06H, E6H  ; C3: 0 ü ; ő \ á SHIFT ESC FIRE FIRE2
    DB A2H, A9H, C7H, BFH, C3H, BCH, C8H, AEH, 18H, F8H  ; C2: 2 9 w o s l x . DN DN2
    DB A3H, A8H, B5H, B9H, B4H, BBH, B3H, AFH, 05H, E5H  ; C1: 3 8 e i d k c , UP UP2
    DB A5H, CEH, C4H, CDH, B7H, 08H, B2H, 2AH, 16H, 4CH  ; C0: 5 ^ t ] g DEL b ALT INS -

; -----------------------------------------------------------------------------
; PRINTER SERVICE TABLE
; -----------------------------------------------------------------------------
; Class 4: the Centronics port. Function 0 is the RET that ends PAR_CHOUT.
; -----------------------------------------------------------------------------
PRINTER_JUMP_TABLE:
    DB 03H                                ; 3 functions
    DW PAR_INT_NOP                        ; 0  interrupt (no work)
    DW PAR_CHOUT                          ; 1  character output
    DW PAR_BKOUT                          ; 2  block output

; -----------------------------------------------------------------------------
; PRINTER 02 - BLOCK OUTPUT
; -----------------------------------------------------------------------------
; Entry:   DE -> text; BC = length.
; Exit:    A = 00H, F5H after CTRL+ESC, or FAH (see OUT_CHARS_SAFE).
; -----------------------------------------------------------------------------
PAR_BKOUT:
    LD HL,PAR_CHOUT                     ; one PAR_CHOUT call per byte
    JP OUT_CHARS_SAFE

; -----------------------------------------------------------------------------
; PRINTER 01 - CHARACTER OUTPUT
; -----------------------------------------------------------------------------
; Waits until the printer is ready (port 59H bit 7 = 1), puts the character
; on the data port 01H and pulses STROBE (port 06H bit 7) low. There is no
; time-out: without a printer this waits until CTRL+ESC. Interrupts are
; enabled on exit even if they were disabled on entry.
;
; Entry:   C = character.
; Exit:    A = 00H, or F5H if STOP_FLAG is set.
; -----------------------------------------------------------------------------
PAR_CHOUT:
    LD A,(STOP_FLAG)
    INC A                               ; Z if STOP_FLAG = FFH
    LD A,F5H
    RET Z                               ; CTRL+ESC: give up
    IN A,(59H)
    RLCA                                ; Cy = bit 7, printer ready
    JR NC,PAR_CHOUT                     ; busy: poll again
    DI                                  ; keep the strobe pulse short
    LD A,C
    OUT (01H),A                         ; data
    LD A,(PORT06_MIRROR)
    AND 7FH
    OUT (06H),A                         ; STROBE low ...
    OR 80H
    OUT (06H),A                         ; ... and high again
    EI
    XOR A                               ; success

PAR_INT_NOP:
    RET

; -----------------------------------------------------------------------------
; SOUND SERVICE TABLE
; -----------------------------------------------------------------------------
; Class 3. Functions 1 and 2 are RETs; they return the function byte, which the
; dispatcher reports as an error.
; -----------------------------------------------------------------------------
SOUND_JUMP_TABLE:
    DB 04H                                ; 4 functions
    DW TONE_INT                           ; 0  interrupt: time the tone
    DW TONE_NOP                           ; 1  (no operation)
    DW TONE_NOP                           ; 2  (no operation)
    DW TONE_SET                           ; 3  start a tone

; -----------------------------------------------------------------------------
; SOUND 00 - INTERRUPT SERVICE
; -----------------------------------------------------------------------------
; Called every tick while INT_DES bit 3 is clear, which TONE_SET arranges.
; Counts TONE_DURATION down and stops the tone at zero or on CTRL+ESC.
; The interrupt routine ignores the status this returns.
; -----------------------------------------------------------------------------
TONE_INT:
    LD A,(SOUND_ACT)
    INC A                               ; tone playing (FFH)?
    RET NZ
    LD A,(STOP_FLAG)
    INC A                               ; CTRL+ESC: stop now (A = 00H)
    JR Z,TONE_STOP
    LD A,(TONE_DURATION)                ; one tick less
    DEC A
    LD (TONE_DURATION),A
    RET NZ                              ; still playing

; Stop the tone. Enter with A = 00H. Returns A = F5H.

TONE_STOP:
    LD (SOUND_ACT),A                    ; no tone
    LD (TONE_DURATION),A
    LD A,(INT_DES)
    OR 08H                              ; no more sound ticks
    LD (INT_DES),A
    LD A,(PORT05_MIRROR)
    AND CFH                             ; clear sound enable (bit 4) and
    LD (PORT05_MIRROR),A                ; the sound interrupt (bit 5)
    OUT (05H),A
    LD A,F5H

TONE_NOP:
    RET

; -----------------------------------------------------------------------------
; SOUND 03 - START A TONE
; -----------------------------------------------------------------------------
; Unless TONE_REPLACE is FFH, first waits for the current tone to come down
; to its last tick. (This wait needs the interrupt running.) B = 0 just stops
; any tone. The divider is shared with the serial cards, so SER_OK is set to
; FFH: their clock is no longer valid.
;
; Entry:   B = duration in 20 ms ticks; C = volume 0-15 (bits 3-0);
;          DE = 12-bit PITCH divider (tone = 195312.5 / (4096 - PITCH) Hz).
; Exit:    A = 00H, or F5H if STOP_FLAG is set.
; -----------------------------------------------------------------------------
TONE_SET:
    LD A,(TONE_REPLACE)
    INC A                               ; FFH: replace the tone at once
    JR Z,TONE_SET_NOW
    LD A,(TONE_DURATION)
    SUB 02H                             ; wait while 2 or more ticks remain
    JR NC,TONE_SET

TONE_SET_NOW:
    XOR A
    LD (SOUND_ACT),A                    ; the interrupt stops counting
    LD A,(STOP_FLAG)
    INC A
    JR Z,TONE_STOP                      ; CTRL+ESC: silence, A = F5H
    LD A,B
    OR A
    JR NZ,TONE_SET_PLAY
    CALL TONE_STOP                      ; duration 0: silence,
    XOR A                               ; A = 00H
    RET

TONE_SET_PLAY:
    LD (TONE_DURATION),A
    LD A,C
    AND 0FH
    RLCA
    RLCA
    LD C,A                              ; volume in bits 5-2
    LD A,(PORT06_MIRROR)
    AND C3H                             ; keep STROBE, bit 6 and colour mode
    OR C
    LD (PORT06_MIRROR),A
    OUT (06H),A
    LD A,D
    AND 0FH                             ; PITCH bits 11-8
    OR 10H                              ; + sound enable
    LD D,A
    LD A,(PORT05_MIRROR)
    AND C0H                             ; keep the motor bits; sound IRQ off
    OR D
    LD (PORT05_MIRROR),A
    OUT (05H),A
    LD A,E
    OUT (04H),A                         ; PITCH bits 7-0
    LD A,FFH
    LD (SOUND_ACT),A                    ; tone playing
    LD (SER_OK),A                       ; serial clock no longer valid
    LD A,(INT_DES)
    AND F7H                             ; call TONE_INT every tick
    LD (INT_DES),A
    XOR A
    RET

; -----------------------------------------------------------------------------
; CASSETTE SERVICE TABLE
; -----------------------------------------------------------------------------
; Class 5. Everything except function 0 is implemented in the extension ROM.
; Each forwarder below loads an EXT address and jumps through the FFF0H
; gateway. The flags from the dispatcher (S = input, from the function byte's
; bit 7) survive the trip, and the EXT stubs pick the input or output routine
; with JP P / JP M. They return through EXT_DEVICE_RETURN to CAS_INT_NOP,
; whose RET goes back to the dispatcher.
; -----------------------------------------------------------------------------
CASSETTE_JUMP_TABLE:
    DB 06H                                ; 6 functions
    DW CAS_INT_NOP                        ; 0  interrupt (no work)
    DW CAS_CHIN_OUT                       ; 1  character in/out
    DW CAS_BKIN_OUT                       ; 2  block in/out
    DW CAS_OPEN_CREATE                    ; 3  open/create
    DW CAS_CLOSE                          ; 4  close
    DW CAS_VERIFY                         ; 5  verify

CAS_OPEN_CREATE:
    LD HL,F3E2H                           ; EXT: CAS_CREATE_WRITE (output) or
    JR CAS_TO_EXT                         ; CAS_OPEN_READ (input)

CAS_CLOSE:
    LD HL,F3E7H                           ; EXT: close the output file (flushing
    JR CAS_TO_EXT                         ; it) or the input file

CAS_CHIN_OUT:
    LD HL,F3D8H                           ; EXT: CAS_CHOUT or CAS_CHIN
    JR CAS_TO_EXT

CAS_BKIN_OUT:
    LD HL,F3DDH                           ; EXT: CAS_BKOUT or CAS_BKIN
    JR CAS_TO_EXT

CAS_VERIFY:
    LD HL,F3ECH                           ; EXT: CAS_VERIFY_DATA

CAS_TO_EXT:
    JP CALL_EXTENSION_HL

; Called once at reset (STARTUP_DEVICE_INIT_TABLE), not through RST 30H.

CAS_INIT:
    LD HL,F3F1H                           ; EXT: CAS_WORK_INIT
    JR CAS_TO_EXT

CAS_INT_NOP:
    RET                                   ; also the SYS return point of every
                                          ; EXT cassette call

    DB "(c) ISL"                          ; Intelligent Software Ltd. signature

; =============================================================================
; BASIC STARTUP, COMMAND LOOP AND PROGRAM LINES
; =============================================================================
; IX = BASIC_FLAGS (1700H) throughout BASIC. Bits of (IX+0): 0 TRACE on,
; 1 suppress the next "ok", 2 a program is running, 3 a file is open.
; (IX+2) bit 0 allows ELSE on the line; (IX+3) at 1703H is set to clear the
; program at the next prompt; (IX+5) is the output class (FUNC_CLASS) and
; (IX+6) the TRACE output class.
;
; A typed line is read into INPUT_BUFFER (length, text, FFH) and tokenized
; into CMD_BUFFER: the text from 1736H, its length at 1735H, then FFH and a
; 00H. Keywords become one-byte tokens from BASIC_KEYWORD_TABLE (statements
; FEH-D0H, other words C9H-AEH, operators A8H-95H). There is no word
; boundary check: 10 TOTAL=5 stores TO (B4H) then "TAL".
;
; A line starting with a number 1-9999 (fractions dropped: "12.7 PRINT 3"
; becomes line 12) is a program line. Its record is built in place in front
; of the text (length, line number low, high) and inserted; a number alone
; deletes that line. Anything else, also "0.5 ..." or "10000 ...", runs at
; once as line 0 at 1733H; the 00H after it ends the "program". A line that
; starts with "*" is ignored.
;
; Program lines: length byte (the whole record), line number (2 bytes,
; low first), tokens, FFH. A 00H length ends the program. Any edit resets
; the workspace (BASIC_WORKSPACE_INIT): variables are lost and CONTINUE then
; gives "Cannot CONTINUE" (checked in the emulator).
; -----------------------------------------------------------------------------
; BASIC_INIT: cold start clears 1700H-19EEH, sets VLOMEM and TEXT to 19EFH,
; copies the RST 08H-28H stubs and USRTAB defaults (FB5BH) to 0008H-002EH,
; clears the program and shows the sign-on screen. A warm start skips all
; this and only resets the workspace (BASIC_WARM_START).
; -----------------------------------------------------------------------------

BASIC_INIT:
    LD HL,BASIC_FLAGS
    PUSH HL
    POP IX
    LD A,(WARM_FLAG)                    ; cold or warm start?
    OR A
    JP NZ,BASIC_WARM_START              ; warm: keep the program
    LD BC,02EFH                         ; A = 0: clear 2EFH bytes from 1700H

INIT_CLEAR_LOOP:
    LD (HL),A
    CPI                                 ; HL++, BC--
    JP PE,INIT_CLEAR_LOOP               ; until BC = 0; HL = 19EFH

    LD (VLOMEM),HL                      ; variables start at 19EFH
    LD (TEXT_START),HL                  ; so does the (empty) program
    LD HL,FB5BH                         ; U0 RST stubs, USRTAB and SOUND defaults
    LD DE,0008H
    LD BC,0027H                         ; 39 bytes: 0008H-002EH
    LDIR
    CALL CLEAR_PROGRAM

; -----------------------------------------------------------------------------
; SIGN-ON SCREEN
; -----------------------------------------------------------------------------
; Seven rows of "VIDEOTON <spaces> VIDEOTON" closing in on each other, one
; more VIDEOTON below, then "TV  COMPUTER" printed over and over in random
; inks until a key is pressed. The key is read and dropped, 4-colour mode
; is set and the copyright and "bytes free" lines are printed.
; -----------------------------------------------------------------------------

STARTUP_SCREEN:
    LD DE,SIGNON_PALETTE                ; palette 01H, 44H, 54H, 51H
    RST 30H
    DB 0CH                                ; RST 30H fn 0CH: video 12 -> PAL_DEF
    LD A,02H
    LD (BORDER),A                       ; border
    LD (IX+05H),00H                     ; output to the screen (class 00H)
    LD BC,0303H                         ; B = column 3, C = row 3
    LD A,0CH                            ; A = 12 spaces between the two words

SIGNON_ROW_LOOP:
    PUSH BC
    PUSH AF
    RST 30H
    DB 03H                                ; RST 30H fn 03H: video 3 -> CH_POS
    CALL PRINT_VIDEOTON                 ; VIDEOTON
    POP AF
    PUSH AF

    CALL PRINT_A_SPACES                 ; A spaces
    CALL PRINT_VIDEOTON                 ; VIDEOTON
    CALL PRINT_CRLF
    POP AF
    POP BC
    INC B                               ; next row starts one column right
    INC C                               ; two rows lower
    INC C
    SUB 02H                             ; two spaces fewer
    JR NC,SIGNON_ROW_LOOP               ; seven rows (12, 10, ... 0 spaces)
    LD BC,0D15H                         ; column 13H, row 15H
    RST 30H
    DB 03H                                ; RST 30H fn 03H: video 3 -> CH_POS

    CALL PRINT_VIDEOTON                 ; the last VIDEOTON

SIGNON_TITLE_LOOP:
    LD BC,0B12H                         ; column 0BH, row 12H
    RST 30H
    DB 03H                                ; RST 30H fn 03H: video 3 -> CH_POS
    LD HL,SIGNON_TITLE                  ; "TV  COMPUTER", length first
    LD B,(HL)

SIGNON_TITLE_CHAR:
    INC HL
    LD A,(HL)
    CALL PRINT_CHAR                     ; print a character
    PUSH HL
    PUSH BC

SIGNON_RANDOM_INK:
    CALL RND_STIR                       ; random ink 1-3
    AND 03H
    JR Z,SIGNON_RANDOM_INK
    POP BC
    POP HL
    LD (INK),A                          ; for the next character

SIGNON_DELAY:
    DEC C                               ; delay
    JR NZ,SIGNON_DELAY
    DJNZ SIGNON_TITLE_CHAR              ; next character
    RST 30H
    DB 93H                                ; RST 30H fn 93H: keyboard 3, input -> KB_STATUS
    INC C                               ; C = FFH if a key is waiting
    JR NZ,SIGNON_TITLE_LOOP             ; no key: print the title again
    RST 30H
    DB 91H                                ; RST 30H fn 91H: keyboard 1, input -> KB_CHIN (key dropped)
    LD C,01H                            ; 4-colour mode
    RST 30H
    DB 04H                                ; RST 30H fn 04H: video 4 -> VID_MODE
    LD (BORDER),A                       ; returns the border colour
    CALL MESSAGE_COLOURS
    CALL PRINT_INLINE_TEXT

    DB "2TV COMPUTER BASIC 1.2", 0DH, 0AH, "Copyright 1985 VIDEOTON", 0DH, 0AH, 0DH, 0AH ; inline text, 50 bytes
    CALL BASIC_FREE                     ; push the free byte count
    CALL PRINT_NUMBER_TEXT              ; print it
    CALL DISCARD_NUMBER                 ; and drop it
    CALL PRINT_INLINE_TEXT

    DB 0FH, " bytes free", 0DH, 0AH, 0DH, 0AH ; inline text, 15 bytes

; -----------------------------------------------------------------------------
; BASIC_READY: back to the prompt after a command, END, STOP or an error.
; Resets the Z80 stack, clears the program if 1703H was set, switches output
; to the screen, clears "running" and prints "ok" unless bit 1 says not to.
; -----------------------------------------------------------------------------

BASIC_WARM_START:
    XOR A
    LD (WARM_FLAG),A                    ; warm start done
    CALL BASIC_WORKSPACE_INIT           ; reset stacks, DATA, symbols, RND

BASIC_READY:
    LD SP,STACK_TOP                     ; forget any pending returns
    LD HL,NEW_PENDING                   ; NEW pending?
    LD A,(HL)
    OR A
    LD (HL),00H                         ; clear the request
    CALL NZ,CLEAR_PROGRAM               ; yes: clear the program
    LD (IX+05H),20H                     ; output class 20H (editor)
    RES 2,(IX+00H)                      ; not running
    BIT 1,(IX+00H)                      ; "ok" suppressed?
    JR NZ,COMMAND_NEW_LINE

PRINT_OK:
    CALL MESSAGE_COLOURS                ; normal colours
    CALL PRINT_INLINE_TEXT              ; "ok", then 0BH clears the rest of the row

    DB 03H, "ok", 0BH                     ; inline text, 3 bytes

COMMAND_NEW_LINE:
    RES 1,(IX+00H)                      ; clear the suppression
    CALL PRINT_CRLF

; -----------------------------------------------------------------------------
; BASIC_COMMAND_LOOP: read a line, tokenize it, then store it as a program
; line or run it as a command (see the section summary for the rules).
; -----------------------------------------------------------------------------

BASIC_COMMAND_LOOP:
    CALL BASIC_LINE_INPUT               ; INPUT_BUFFER: length, text, FFH
    CP F5H                              ; CTRL+ESC
    JP Z,STOP_FROM_ERROR                ; "STOP" and back to the prompt
    CP ECH                              ; a pending tape error
    JR Z,PRINT_OK                       ; just "ok" again
    CALL TOKENIZE_BASIC_LINE            ; HL -> 1735H: length, then the tokens
    LD E,L                              ; DE -> the length byte
    LD D,H
    INC HL                              ; HL -> the text
    CALL ASCII_TO_FP                    ; a leading number?
    JR C,COMMAND_LINE_NUMBER            ; Cy: yes
    LD A,(HL)                           ; no: starts with "*" ...
    CP A8H
    JR Z,COMMAND_IGNORE
    INC A                               ; ... or is empty?
    JR NZ,COMMAND_IMMEDIATE             ; no: run it

COMMAND_IGNORE:
    CALL DISCARD_NUMBER                 ; drop the parse result
    JR BASIC_COMMAND_LOOP               ; and ignore the line

COMMAND_LINE_NUMBER:
    RLA                                 ; A bit 7: the number overflowed
    JR C,COMMAND_IMMEDIATE
    LD B,(HL)                           ; B = the byte after the number
    LD A,(IY+08H)                       ; exponent byte: 40H-43H = 1-9999 ...
    CP 40H
    JR C,COMMAND_IMMEDIATE
    CP 44H
    JR NC,COMMAND_IMMEDIATE             ; (also rejects negative numbers)
    LD A,(IY+06H)                       ; ... and not zero?
    OR A
    JR Z,COMMAND_IMMEDIATE              ; 0 runs at once

COMMAND_SKIP_SPACES:
    LD A,(HL)                           ; skip spaces after the number
    INC HL
    CP 20H
    JR Z,COMMAND_SKIP_SPACES
    DEC HL                              ; HL -> the line's text
    EX DE,HL                            ; HL -> 1735H, DE -> the text
    LD A,(HL)                           ; A = tokenized length
    INC HL
    ADD A,02H                           ; + 2 for the line number
    SBC HL,DE                           ; HL = - (number and spaces)
    ADD A,L                             ; C = record length
    LD C,A
    CALL STACK_NUMBER_TO_INTEGER        ; HL = line number
    EX DE,HL                            ; HL -> the text
    DEC HL
    LD (HL),D                           ; store the line number in front ...
    DEC HL
    LD (HL),E
    DEC HL
    LD (HL),C                           ; ... and the record length
    LD (CUR_LINE),HL
    CALL BASIC_INSERT_LINE              ; insert it (B = FFH: just delete)
    JR BASIC_COMMAND_LOOP

COMMAND_IMMEDIATE:
    EX DE,HL                            ; HL -> 1735H
    CALL DISCARD_NUMBER                 ; drop the (missing) line number
    LD C,(HL)                           ; C = tokenized length
    XOR A
    LD (HL),A                           ; line number 0 at 1734H-1735H
    DEC HL
    LD (HL),A
    DEC HL
    INC C                               ; + line number and length byte
    INC C
    LD (HL),C                           ; record length at 1733H

RUN_LINE:
    LD (CUR_LINE),HL                    ; the line now being run
    INC HL                              ; HL -> its line number
    BIT 0,(IX+00H)
    CALL NZ,BASIC_TRACE_LINE            ; TRACE: print <n>
    RES 0,(IX+02H)                      ; no ELSE yet on this line
    INC HL                              ; HL -> the first token
    INC HL
    EXX                                 ; the two EXX cancel out when falling through

; -----------------------------------------------------------------------------
; STATEMENT DISPATCH
; -----------------------------------------------------------------------------
; BASIC_NEXT_STATEMENT is entered with the token pointer in HL' (the
; handlers' convention), RUN_STATEMENT with it in HL. Spaces are skipped;
; FEH/FFH (!, line end) go to the next line; bytes below CAH are an implicit
; LET. A statement token T is looked up at C067H + 2 * (FFH - T) in
; BASIC_STATEMENT_JUMP_TABLE. For real statements (below FBH) the next token
; is fetched first (GET_TOKEN: B' = token, HL' after it).
;
; STATEMENT_END: the handler is done and B' holds the token that follows.
; ":" runs the next statement, FEH/FFH the next line, anything else is
; "Not understood".
; -----------------------------------------------------------------------------

BASIC_NEXT_STATEMENT:
    EXX

RUN_STATEMENT:
    CALL CHECK_STOP_FLAG                ; CTRL+ESC pressed?
    LD (BASIC_SP),IY                    ; BASIC stack depth at the statement start

RUN_SKIP_SPACES:
    LD A,(HL)
    CP FEH                              ; "!" or line end?
    JR NC,BASIC_REM_ENTRY               ; yes: the next line
    INC HL
    CP 20H
    JR Z,RUN_SKIP_SPACES                ; skip spaces
    CP CAH                              ; a statement keyword?
    JP C,BASIC_IMPLICIT_LET             ; no: assignment
    PUSH AF
    EXX                                 ; HL' keeps the text pointer
    CPL                                 ; A = FFH - token
    ADD A,A
    ADD A,67H                           ; L = 67H + 2 * (FFH - token)
    LD L,A
    LD H,C0H                            ; in BASIC_STATEMENT_JUMP_TABLE
    LD A,(HL)
    INC L
    LD H,(HL)
    LD L,A                              ; HL = handler
    POP AF
    CP FBH                              ; not DATA, REM, ":" or "!":
    CALL C,GET_TOKEN                    ; B' = the token after the keyword
    LD SP,STACK_TOP                     ; drop any return addresses

RUN_HANDLER:
    JP (HL)                             ; run the statement

STATEMENT_END_NEXT:
    CALL GET_TOKEN                      ; skip the current token first

STATEMENT_END:
    EXX
    LD A,B                              ; A = the token after the statement
    EXX

STATEMENT_END_A:
    CP FDH                              ; ":"
    JR Z,BASIC_NEXT_STATEMENT           ; run the next statement
    JP C,ERROR_NOT_UNDERSTOOD           ; below FDH: junk after the statement

; -----------------------------------------------------------------------------
; BASIC_REM_ENTRY: end of a line (also REM and "!"). Runs the next line if
; there is one. At the end of the text, FOR and GOSUB frames that point into
; the command buffer (a direct command) are dropped. Then a running program
; ends as by END; a direct command returns to the prompt.
; -----------------------------------------------------------------------------

BASIC_REM_ENTRY:
    LD HL,(CUR_LINE)                    ; HL -> the current line
    LD C,(HL)                           ; C = its length
    XOR A
    LD B,A
    ADD HL,BC                           ; HL -> the next line

RUN_IF_LINE:
    OR (HL)                             ; A = its length (A was 0)
    JR NZ,RUN_LINE                      ; non-zero: run it

END_OF_TEXT:
    LD A,(IY+00H)                       ; top BASIC stack entry
    CP 2BH                              ; a FOR frame?
    JR Z,END_DROP_FRAME
    CP 06H                              ; a GOSUB frame?
    JR Z,END_DROP_FRAME

END_OF_TEXT_DONE:
    BIT 2,(IX+00H)                      ; running a program?
    JP Z,BASIC_READY                    ; no: back to the prompt
    JP BASIC_END                        ; yes: END

END_DROP_FRAME:
    LD E,(IY+03H)                       ; DE = the line that made the frame
    LD D,(IY+04H)
    LD HL,INPUT_BUFFER                  ; in the command buffer (below 1831H)?
    SBC HL,DE
    JR C,END_OF_TEXT_DONE               ; no: keep it
    LD C,A                              ; frame size (2BH or 06H)
    LD B,00H
    ADD IY,BC                           ; drop the frame
    LD (BASIC_SP),IY
    JR END_OF_TEXT                      ; and check the next one

; Prints "VIDEOTON" for the sign-on screen.

PRINT_VIDEOTON:
    CALL PRINT_INLINE_TEXT

    DB 08H, "VIDEOTON"                  ; length, then the text
    RET

; "TV  COMPUTER" for the sign-on screen: length, then the text.

SIGNON_TITLE:
    DB 0CH, "TV  COMPUTER"

; Prints A spaces (none for A = 0).

PRINT_A_SPACES:
    DEC A
    RET M
    PUSH AF
    CALL PRINT_SPACE
    POP AF
    JR PRINT_A_SPACES

; Sign-on palette, passed to PAL_DEF in DE.

SIGNON_PALETTE:
    DB 01H, 44H, 54H, 51H                 ; palette entries 0-3

; -----------------------------------------------------------------------------
; BASIC LINE TOKENIZER
; -----------------------------------------------------------------------------
; Copies INPUT_BUFFER (HL -> length, text, FFH) to CMD_BUFFER from 1736H,
; replacing keywords with tokens; returns HL = 1735H with the tokenized
; length there and FFH, 00H after the text.
;
; At each position every BASIC_KEYWORD_TABLE entry is tried in order
; (A' counts the token down from FEH); the first match wins, so INPUT and
; ORD come before IN and OR. Outside quotes letters are upper-cased (FOLD).
; The alternatives =>, >< and =< are stored as >=, <> and <=.
;
; B is the literal state: 00H normal, 22H inside quotes (until the next
; quote), 3AH after DATA (until ":", which is stored as the FDH token) and
; FCH/FEH after REM or "!" (to the end of the line). In these states bytes
; are copied as typed. C keeps the state outside a quote.
;
; TEMP_PTR (171CH) remembers where the current match attempt started.
; -----------------------------------------------------------------------------

TOKENIZE_BASIC_LINE:
    PUSH IY
    EX DE,HL
    LD IY,CMD_BUFFER+3                  ; IY -> 1735H (incremented before use)
    LD BC,0000H                         ; B = C = 0: normal state

TOKEN_NEXT_CHAR:
    INC DE                              ; next source character

TOKEN_START:
    LD HL,BASIC_KEYWORD_TABLE+1         ; first keyword ("!")
    LD A,FEH                            ; its token
    EX AF,AF'

TOKEN_OUT_CHAR:
    INC IY                              ; next output byte
    LD (TEMP_PTR),DE                    ; a match starts here
    CALL FOLD_CASE_DE                   ; A = the character (folded if B = 0)
    LD (IY+00H),A                       ; store it in case no keyword matches
    INC A                               ; FFH: end of line
    JR Z,TOKEN_END
    LD A,B                              ; normal state or after DATA:
    OR A
    JR Z,TOKEN_QUOTE_TEST
    CP 3AH
    JR NZ,TOKEN_COMPARE

TOKEN_QUOTE_TEST:
    LD A,(DE)                           ; a quote starts?
    CP 22H
    JR NZ,TOKEN_COMPARE
    LD C,B                              ; C = state before the quote
    LD B,A                              ; B = 22H: inside quotes
    INC DE
    JR TOKEN_OUT_CHAR

TOKEN_COMPARE:
    CALL FOLD_CASE_DE                   ; next character to compare
    INC DE
    OR A                                ; 00H (a folded accented letter)
    JR Z,TOKEN_LITERAL_TEST             ; never ends a state (B may be 0)
    CP B                                ; the end of a quoted or DATA part?
    JR NZ,TOKEN_LITERAL_TEST
    LD B,C                              ; back to the state before it
    LD C,00H
    CP 22H                              ; closing quote: continue after it
    JR Z,TOKEN_START
    LD A,FDH                            ; the ":" that ends DATA
    JR TOKEN_STORE

TOKEN_LITERAL_TEST:
    INC B                               ; inside quotes, DATA or REM:
    DEC B
    JR NZ,TOKEN_OUT_CHAR                ; copy the byte unchanged
    XOR (HL)                            ; compare with the keyword letter
    ADD A,A                             ; Cy: it is the last letter (bit 7)
    JR NZ,TOKEN_NEXT_KEYWORD            ; differs: try the next keyword
    INC HL
    JR NC,TOKEN_COMPARE                 ; matched so far: next letter
    EX AF,AF'                           ; a keyword: A = its token
    LD C,B                              ; C = state for after it
    CP A6H                              ; =>
    JR Z,TOKEN_ALTERNATIVE
    CP A5H                              ; ><
    JR Z,TOKEN_ALTERNATIVE
    CP A3H                              ; =<
    JR NZ,TOKEN_STATE

TOKEN_ALTERNATIVE:
    SUB 08H                             ; become >=, <> and <=

TOKEN_STATE:
    CP FDH                              ; ":"
    JR Z,TOKEN_STORE
    CP FBH                              ; not DATA, REM or "!": done
    JR C,TOKEN_STORE
    LD B,A                              ; REM or "!": B = token (never matches)
    JR NZ,TOKEN_STORE                   ; that is DATA:
    LD B,3AH                            ; copy until ":"

TOKEN_STORE:
    LD (IY+00H),A                       ; store the token over the first letter
    JR TOKEN_START                      ; and start at the next character

TOKEN_NEXT_KEYWORD:
    LD DE,(TEMP_PTR)                    ; no match: back to the start

TOKEN_SKIP_KEYWORD:
    BIT 7,(HL)                          ; skip to the next keyword
    INC HL
    JR Z,TOKEN_SKIP_KEYWORD
    EX AF,AF'                           ; one token lower
    DEC A
    EX AF,AF'
    LD A,(HL)                           ; the end of the table (FFH)?
    INC A
    JR Z,TOKEN_NEXT_CHAR                ; yes: keep the character, go on
    JR TOKEN_COMPARE                    ; compare with this keyword

TOKEN_END:
    PUSH IY                             ; the FFH was stored at (IY)
    POP HL
    INC HL                              ; 00H after it
    LD (HL),A
    LD DE,CMD_BUFFER+3                  ; length = 1 + text + FFH, as a record
    OR A
    SBC HL,DE
    EX DE,HL                            ; HL -> 1735H
    LD (HL),E                           ; store the length
    POP IY
    RET

; -----------------------------------------------------------------------------
; INSERT A PROGRAM LINE
; -----------------------------------------------------------------------------
; HL -> a record (length, line number, tokens, FFH), DE = its line number,
; C = its length, B = its first token. Deletes a line with the same number,
; then (unless the record has no text, B = FFH) opens a gap at the right
; place and copies the record in. Ends by resetting the workspace.
; -----------------------------------------------------------------------------

BASIC_INSERT_LINE:
    LD (TEMP_PTR),HL                    ; source record
    PUSH BC
    CALL FIND_BASIC_LINE                ; HL -> the line or where it goes
    CALL NC,BASIC_DELETE_LINE           ; the number exists: delete it
    POP BC
    INC B                               ; B = FFH: the line only had a number
    RET Z
    LD B,00H                            ; BC = record length
    CALL BASIC_FREE_SPACE               ; open a gap at HL
    EX DE,HL                            ; DE -> the gap
    LD HL,(TEMP_PTR)
    LDIR                                ; copy the record
    JR BASIC_WORKSPACE_INIT

; -----------------------------------------------------------------------------
; BASIC_FREE_SPACE: opens a gap of BC bytes at HL by moving the rest of the
; program up; "No memory" if 256 bytes would not remain. Returns HL -> gap,
; BC = its length.
; -----------------------------------------------------------------------------

BASIC_FREE_SPACE:
    CALL BASIC_WORKSPACE_INIT           ; workspace and TOP first
    CALL CHECK_MEMORY_256               ; error if not enough room
    PUSH BC
    PUSH HL
    CALL FIND_PROGRAM_END               ; HL -> the 00H at the program end
    POP DE                              ; DE = gap start
    PUSH HL
    OR A
    SBC HL,DE                           ; HL = bytes to move - 1
    LD C,L
    LD B,H
    POP DE
    POP HL
    PUSH HL
    ADD HL,DE                           ; DE = end + gap
    EX DE,HL
    INC BC                              ; including the 00H
    LDDR                                ; move them up, last byte first
    INC HL                              ; HL -> gap
    POP BC
    RET

; -----------------------------------------------------------------------------
; BASIC_DELETE_LINE: removes the line at HL by moving the rest of the
; program down. DELETE_BYTES removes BC bytes at HL. Then the workspace is
; reset; HL is kept.
; -----------------------------------------------------------------------------

BASIC_DELETE_LINE:
    LD C,(HL)                           ; BC = line length
    LD B,00H

DELETE_BYTES:
    PUSH HL
    ADD HL,BC                           ; HL -> what follows
    PUSH HL
    CALL FIND_PROGRAM_END               ; HL -> the 00H at the program end
    POP DE
    OR A
    SBC HL,DE                           ; BC = bytes to move - 1
    LD C,L
    LD B,H
    EX DE,HL                            ; HL = source
    POP DE                              ; DE = destination
    PUSH DE
    INC BC                              ; including the 00H
    LDIR                                ; move them down
    POP HL

; -----------------------------------------------------------------------------
; BASIC_WORKSPACE_INIT: empty BASIC stack (a 00H at HI-MEM), no CONTINUE
; point, DATA from the first line, no user symbols (the chain ends at the
; built-in functions), RND state reset, TOP just after the program.
; Preserves HL, DE and BC.
; -----------------------------------------------------------------------------

BASIC_WORKSPACE_INIT:
    PUSH HL
    PUSH DE
    PUSH BC
    LD IY,(HI_MEM)                      ; BASIC stack top
    LD HL,0000H
    LD (IY+00H),L                       ; empty: a 00H entry
    LD (NEXT_LINE),HL                   ; CONTINUE not possible
    LD (DATA_PTR),HL                    ; RESTORE
    LD HL,FN_REC_VERNUM                 ; only the built-in names ...
    LD (SYMBOL_END),HL                  ; ... in the symbol chain
    LD HL,RND_STATE                     ; RND state: 09H, 09H, 17H
    LD (HL),L
    LD (RND_STATE+1),HL
    LD HL,(TEXT_START)                  ; READ starts at the first line
    LD (DATA_LINE),HL
    CALL FIND_PROGRAM_END               ; HL -> the 00H at the program end
    INC HL
    LD (SYMBOL_TOP),HL                  ; TOP: variables start after it
    POP BC
    POP DE
    POP HL
    RET

; -----------------------------------------------------------------------------
; BASIC_PRINT_LINE: lists the line at HL (number, then the tokens expanded)
; to the current class. Cy on entry: end it with a new line that clears the
; rest of the row.
; -----------------------------------------------------------------------------

BASIC_PRINT_LINE:
    PUSH AF
    INC HL
    LD E,(HL)
    INC HL
    LD D,(HL)                           ; DE = line number
    INC HL                              ; HL -> the tokens
    PUSH HL
    EX DE,HL
    CALL PRINT_INTEGER_HL               ; print the number
    POP HL
    CALL LIST_TEXT                      ; print the text
    POP AF
    RET NC                              ; no Cy: no new line
    JP PRINT_NEWLINE_CLR

; -----------------------------------------------------------------------------
; FIND_PROGRAM_END: HL -> the 00H that ends the program (line FFFFH is
; searched for).
;
; FIND_BASIC_LINE: DE = line number. Walks the lines from TEXT.
;   Z, NC: HL -> that line
;   NZ, Cy: HL -> the first higher line (insert before it)
;   Cy, Z: HL -> the end of the program
; -----------------------------------------------------------------------------

FIND_PROGRAM_END:
    LD HL,FFFFH

FIND_BASIC_LINE_DE:
    EX DE,HL

FIND_BASIC_LINE:
    LD HL,(TEXT_START)                  ; HL -> the first line
    LD BC,0000H

FIND_LINE_LOOP:
    ADD HL,BC                           ; HL -> the next line
    LD C,(HL)                           ; C = its length
    INC C
    DEC C
    SCF
    RET Z                               ; 0: the end
    PUSH DE
    INC HL
    LD E,(HL)
    INC HL
    LD D,(HL)                           ; DE = its line number
    DEC HL
    DEC HL
    EX (SP),HL                          ; HL = wanted number
    OR A
    SBC HL,DE                           ; compare
    ADD HL,DE
    EX DE,HL                            ; DE = wanted
    POP HL
    RET Z                               ; Z: found
    JR NC,FIND_LINE_LOOP                ; still lower: next line
    RET                                 ; Cy: higher, insert here

; Cannot CONTINUE (raised below).

ERROR_CANNOT_CONTINUE:
    RST 08H
    DB 0AH                                ; error code 0AH: Cannot CONTINUE

; -----------------------------------------------------------------------------
; CONTINUE: resumes at the point STOP or CTRL+ESC saved (NEXT_LINE and
; NEXT_STMT). END and any program edit clear it: then "Cannot CONTINUE". In
; a running program it does nothing.
; -----------------------------------------------------------------------------

BASIC_CONTINUE:
    BIT 2,(IX+00H)                      ; running a program?
    JP NZ,STATEMENT_END                 ; yes: ignore
    SET 2,(IX+00H)                      ; now it is
    LD HL,(NEXT_LINE)                   ; line saved by STOP
    LD A,H
    OR L
    JR Z,ERROR_CANNOT_CONTINUE          ; none: Cannot CONTINUE
    LD (CUR_LINE),HL
    LD HL,(NEXT_STMT)                   ; token pointer saved by STOP
    JP RUN_STATEMENT

; -----------------------------------------------------------------------------
; LIST, LLIST AND DELETE
; -----------------------------------------------------------------------------
; LLIST [#n] [range[,range...]], LIST [#n] [...], DELETE [...]. A range is
; n, n-, -m or n-m; none means the whole program. A' carries the mode: Cy
; lists, NC deletes. LLIST and LIST share the code (output class 40H
; printer or 20H editor, unless #n is given); DELETE enters at BASIC_DELETE
; through an OR 37H that hides the SCF. After DELETE BASIC returns to the
; prompt (the program changed); a LIST in a program goes on with the next
; statement. CTRL+ESC stops a listing.
;
; Checked in the emulator: LIST 20-, LIST -20,40 and DELETE 20-30 list or
; delete the expected lines.
; -----------------------------------------------------------------------------

BASIC_LLIST_ENTRY:
    LD C,40H                            ; printer class
    OR C                                ; NZ: skip the default-class test
    JR LIST_SELECT_CLASS

BASIC_LIST:
    LD C,20H                            ; editor class
    XOR A                               ; Z

LIST_SELECT_CLASS:
    PUSH AF
    CALL CHANNEL_ONLY_C                 ; C = class, #n overrides it
    POP AF
    JR NZ,LIST_SET_MODE                 ; LLIST
    LD A,C
    CP 20H
    DB 16H                                ; = LD D,F6H when run from here, hiding the entry below

BASIC_DELETE:
    DB F6H                                ; = OR 37H from DELETE: clears Cy, hides the SCF

LIST_SET_MODE:
    SCF                                 ; LIST: Cy
    EX AF,AF'                           ; A' = mode
    EXX
    LD A,B                              ; A = next token
    EXX
    LD HL,0000H                         ; default range: 0 ...
    LD DE,FFFFH                         ; ... to FFFFH
    CP FDH                              ; end of statement: everything
    JR NC,LIST_FIND_START
    JR LIST_RANGE

LIST_RANGE_DONE:
    EXX                                 ; after a range:
    LD A,B
    EXX
    CP A4H                              ; a comma?
    JR Z,LIST_NEXT_RANGE                ; yes: another range
    EX AF,AF'                           ; A' Cy: LIST
    JP C,STATEMENT_END                  ; carry on with the statement
    JP BASIC_READY                      ; DELETE: back to the prompt

LIST_NEXT_RANGE:
    CALL GET_TOKEN                      ; skip the comma

LIST_RANGE:
    CALL BASIC_LIST_RANGE_PARAM         ; DE = first line, FFFFH if none
    INC D                               ; none given ...
    JR NZ,LIST_RANGE_START
    CP A2H                              ; ... then "-" must follow
    JP NZ,ERROR_NOT_UNDERSTOOD
    LD DE,0100H                         ; D = 01H for the DEC below: from 0

LIST_RANGE_START:
    DEC D                               ; first number (or 0)
    PUSH DE
    CP A2H                              ; "-": a second number
    JR NZ,LIST_RANGE_SET
    CALL GET_TOKEN
    CALL BASIC_LIST_RANGE_PARAM         ; DE = last line, FFFFH if none

LIST_RANGE_SET:
    POP HL                              ; HL = first line

LIST_FIND_START:
    PUSH DE
    CALL FIND_BASIC_LINE_DE             ; HL -> the first line to do
    POP DE

LIST_LINE_LOOP:
    LD A,(HL)                           ; the end of the program?
    OR A
    JR Z,LIST_RANGE_DONE
    INC HL
    LD C,(HL)                           ; BC = this line's number
    INC HL
    LD B,(HL)
    DEC HL
    DEC HL
    EX DE,HL
    SBC HL,BC                           ; past the last line of the range?
    ADD HL,BC
    EX DE,HL
    JR C,LIST_RANGE_DONE                ; yes: this range is done
    PUSH DE
    EX AF,AF'                           ; mode
    JR NC,LIST_DELETE_LINE              ; NC: DELETE
    CALL BASIC_PRINT_LINE               ; LIST it (Cy: new line after it)
    JR LIST_LINE_DONE

LIST_DELETE_LINE:
    CALL BASIC_DELETE_LINE              ; delete it; HL -> the next line
    OR A                                ; keep NC

LIST_LINE_DONE:
    EX AF,AF'
    CALL CHECK_STOP_FLAG                ; CTRL+ESC stops it
    POP DE
    JR LIST_LINE_LOOP                   ; next line

; BASIC_LIST_RANGE_PARAM: A = current token. If it is a number (02H), DE =
; its value and the next token is fetched; otherwise DE = FFFFH.

BASIC_LIST_RANGE_PARAM:
    LD DE,FFFFH
    CP 02H
    RET NZ
    CALL STACK_NUMBER_TO_INTEGER
    EX DE,HL
    JP GET_TOKEN

; -----------------------------------------------------------------------------
; NEW: TRACE off, program cleared, back to the prompt. CLEAR_PROGRAM: an
; empty program at VLOMEM (one 00H) and a reset workspace.
; -----------------------------------------------------------------------------

BASIC_NEW:
    LD HL,BASIC_READY                   ; return to the prompt
    PUSH HL
    RES 0,(IX+00H)                      ; TRACE OFF

CLEAR_PROGRAM:
    LD HL,(VLOMEM)
    LD (TEXT_START),HL                  ; program starts at VLOMEM
    LD (HL),00H                         ; and is empty
    JP BASIC_WORKSPACE_INIT

; -----------------------------------------------------------------------------
; RUN [n]: from the first line or line n ("Line missing" if there is no
; line n), with a reset workspace and closed tape files. RUN_FROM_LINE: run
; the line at HL.
; -----------------------------------------------------------------------------

BASIC_RUN:
    LD HL,(TEXT_START)                  ; HL -> the first line
    CP 02H                              ; a line number?
    CALL Z,POP_LINE_NUMBER_FIND         ; HL -> that line

RUN_PROGRAM:
    CALL BASIC_WORKSPACE_INIT
    CALL CLOSE_TAPE_FILES

RUN_FROM_LINE:
    SET 2,(IX+00H)                      ; running
    XOR A                               ; A = 0 for the end-of-program test
    JP RUN_IF_LINE                      ; run the line at HL

; -----------------------------------------------------------------------------
; TRACE [#n] ON|OFF: TRACE ON prints "<n>" before each line of a running
; program (checked: RUN 20 shows <20> 2 <30> 3 <40>). The output class is
; kept at 1706H.
; -----------------------------------------------------------------------------

BASIC_TRACE:
    CALL CHANNEL_ONLY                   ; C = output class
    LD (IX+06H),C                       ; kept for BASIC_TRACE_LINE
    CP E3H                              ; ON
    JR Z,TRACE_SET_ON
    CP C1H                              ; OFF
    JP NZ,ERROR_NOT_UNDERSTOOD

    RES 0,(IX+00H)                      ; TRACE OFF
    JR TRACE_DONE


TRACE_SET_ON:
    SET 0,(IX+00H)                      ; TRACE ON

TRACE_DONE:
    JP STATEMENT_END_NEXT

; BASIC_TRACE_LINE: HL -> the line number. Prints "<n>" when a program runs.

BASIC_TRACE_LINE:
    BIT 2,(IX+00H)
    RET Z                               ; only in a program
    LD A,(TRACE_CLASS)                  ; the TRACE class ...
    LD (FUNC_CLASS),A                   ; ... for this output
    PUSH HL
    LD E,(HL)
    INC HL
    LD D,(HL)                           ; DE = line number
    EX DE,HL
    LD A,3CH                            ; "<"
    CALL PRINT_CHAR
    LD B,00H                            ; no trailing space
    CALL PRINT_INTEGER_B
    POP HL
    LD A,3EH                            ; ">"
    JP PRINT_CHAR

; -----------------------------------------------------------------------------
; BASIC KEYWORD TABLE
; -----------------------------------------------------------------------------
; One entry per token, from FFH down; bit 7 marks the last letter. The
; tokenizer starts at FEH and takes the first entry that matches, so longer
; words (INPUT, ORD, INKEY$) come before words they begin with. LIST_TEXT
; finds token T by skipping FFH - T entries.
; -----------------------------------------------------------------------------

BASIC_KEYWORD_TABLE:
    DB FFH                              ; FFH: line end, no keyword
    DB A1H                              ; FEH !
    DB BAH                              ; FDH :
    DB "RE", CDH                        ; FCH REM
    DB "DAT", C1H                       ; FBH DATA
    DB "CLOS", C5H                      ; FAH CLOSE
    DB "CL", D3H                        ; F9H CLS
    DB "CONTINU", C5H                   ; F8H CONTINUE
    DB "DE", C6H                        ; F7H DEF
    DB "DELET", C5H                     ; F6H DELETE
    DB "DI", CDH                        ; F5H DIM
    DB "ELS", C5H                       ; F4H ELSE
    DB "EN", C4H                        ; F3H END
    DB "FO", D2H                        ; F2H FOR
    DB "GE", D4H                        ; F1H GET
    DB "GOSU", C2H                      ; F0H GOSUB
    DB "GOT", CFH                       ; EFH GOTO
    DB "GRAPHIC", D3H                   ; EEH GRAPHICS
    DB "I", C6H                         ; EDH IF
    DB "INPU", D4H                      ; ECH INPUT
    DB "LE", D4H                        ; EBH LET
    DB "LIS", D4H                       ; EAH LIST
    DB "LLIS", D4H                      ; E9H LLIST
    DB "LOA", C4H                       ; E8H LOAD
    DB "LOME", CDH                      ; E7H LOMEM
    DB "NE", D7H                        ; E6H NEW
    DB "NEX", D4H                       ; E5H NEXT
    DB "O", CBH                         ; E4H OK
    DB "O", CEH                         ; E3H ON
    DB "OPE", CEH                       ; E2H OPEN
    DB "OUTPU", D4H                     ; E1H OUTPUT
    DB "OU", D4H                        ; E0H OUT
    DB "PLO", D4H                       ; DFH PLOT
    DB "POK", C5H                       ; DEH POKE
    DB "PRIN", D4H                      ; DDH PRINT
    DB "RANDOMIZ", C5H                  ; DCH RANDOMIZE
    DB "REA", C4H                       ; DBH READ
    DB "RESTOR", C5H                    ; DAH RESTORE
    DB "RETUR", CEH                     ; D9H RETURN
    DB "RU", CEH                        ; D8H RUN
    DB "SAV", C5H                       ; D7H SAVE
    DB "SE", D4H                        ; D6H SET
    DB "SOUN", C4H                      ; D5H SOUND
    DB "STO", D0H                       ; D4H STOP
    DB "TRAC", C5H                      ; D3H TRACE
    DB "VERIF", D9H                     ; D2H VERIFY
    DB "EX", D4H                        ; D1H EXT
    DB "LPRIN", D4H                     ; D0H LPRINT
    DB A1H, A1H, A1H, A1H, A1H, A1H     ; CFH-CAH unused ("!", never reached)
    DB "AN", C4H                        ; C9H AND
    DB "CHARACTE", D2H                  ; C8H CHARACTER
    DB "DELA", D9H                      ; C7H DELAY
    DB "DURATIO", CEH                   ; C6H DURATION
    DB "INKEY", A4H                     ; C5H INKEY$
    DB "IN", CBH                        ; C4H INK
    DB "MOD", C5H                       ; C3H MODE
    DB "NO", D4H                        ; C2H NOT
    DB "OF", C6H                        ; C1H OFF
    DB "OR", C4H                        ; C0H ORD
    DB "O", D2H                         ; BFH OR
    DB "PAIN", D4H                      ; BEH PAINT
    DB "PALETT", C5H                    ; BDH PALETTE
    DB "PAPE", D2H                      ; BCH PAPER
    DB "PITC", C8H                      ; BBH PITCH
    DB "PROMP", D4H                     ; BAH PROMPT
    DB "RAT", C5H                       ; B9H RATE
    DB "STE", D0H                       ; B8H STEP
    DB "STYL", C5H                      ; B7H STYLE
    DB "TA", C2H                        ; B6H TAB
    DB "THE", CEH                       ; B5H THEN
    DB "T", CFH                         ; B4H TO
    DB "VOLUM", C5H                     ; B3H VOLUME
    DB "XO", D2H                        ; B2H XOR
    DB "AT", CEH                        ; B1H ATN
    DB "A", D4H                         ; B0H AT
    DB "USIN", C7H                      ; AFH USING
    DB "BORDE", D2H                     ; AEH BORDER
    DB A1H, A1H, A1H, A1H, A1H          ; ADH-A9H unused ("!", never reached)
    DB AAH                              ; A8H *
    DB A3H                              ; A7H #
    DB "=", BEH                         ; A6H => (stored as 9EH >=)
    DB ">", BCH                         ; A5H >< (stored as 9DH <>)
    DB ACH                              ; A4H ,
    DB "=", BCH                         ; A3H =< (stored as 9BH <=)
    DB ADH                              ; A2H -
    DB AFH                              ; A1H /
    DB BBH                              ; A0H ;
    DB DEH                              ; 9FH ^
    DB ">", BDH                         ; 9EH >=
    DB "<", BEH                         ; 9DH <>
    DB BEH                              ; 9CH >
    DB "<", BDH                         ; 9BH <=
    DB BDH                              ; 9AH =
    DB BCH                              ; 99H <
    DB ABH                              ; 98H +
    DB A6H                              ; 97H &
    DB A8H                              ; 96H (
    DB A9H                              ; 95H )

; The tokenizer stops at this FFH. LIST_TEXT also expands 8FH-93H, the
; words the error messages are built from (BASIC_ERROR_MESSAGES in D3).
    DB FFH                              ; 94H: end of the keywords
    DB " missin", E7H                   ; 93H " missing"
    DB "rgumen", F4H                    ; 92H "rgument" (A + 92H: Argument)
    DB "Bad", A0H                       ; 91H "Bad "
    DB "No", A0H                        ; 90H "No "
    DB "Cannot", A0H                    ; 8FH "Cannot " 

; -----------------------------------------------------------------------------
; DATA: skipped when run; READ finds it through DATA_LINE/DATA_PTR.
; -----------------------------------------------------------------------------

BASIC_DATA_ENTRY:
    EXX

DATA_SKIP:
    LD A,(HL)                           ; next byte
    CP FDH                              ; ":" or line end?
    JP NC,RUN_STATEMENT                 ; yes: go on there
    INC HL
    JR DATA_SKIP

; CLS: clears the screen through the video class.

BASIC_CLS:
    RST 30H
    DB 05H                                ; RST 30H fn 05H: video 5 -> VID_CLS
    RST 10H
    DB C3H                                ; JP STATEMENT_END - continues in the next ROM chip
