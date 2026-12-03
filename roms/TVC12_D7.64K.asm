; -----------------------------------------------------------------------------
; TVC BASIC 1.2 EXTH ROM - TVC12_D7.64K
; Source: roms/TVC12_D7.64K
; Comments: roms/TVC12_D7.64K.comments.json
; Symbols: roms/TVC12_D7.64K.symbols.json
; ORG: E000H
; Size: 8192 bytes
; Instructions use CPU-visible addresses at ORG; the ROM bank is recorded separately.
; Physical bank: EXTH offset 0000H
; CPU-visible aliases: E000H
; Auto labels: branch and call targets are emitted as Lxxxx.
; This is a standalone listing; all required technical explanations are embedded here.
; Technical descriptions are based on the Kaszanyiczki and Ludanyi TVC ROM references.
; -----------------------------------------------------------------------------

; =============================================================================
; EXTENSION PAGE AND CARD IOMEM CONTRACT
; =============================================================================
; The EXT physical segment is visible only in CPU page 3 (E000H-FFFFH). The lower half of that
; page can be replaced by the selected expansion-card IOMEM; the upper 8 KiB remains the extension
; ROM.
; Port 03 bits 7-6 select card IOMEM slot 0-3. Card selection is shared with the keyboard row low
; nibble, so extension routines use the 0B11H mirror and preserve the other field.
; A card supplies the mandatory initialization, character/block function, and interrupt entry
; points expected by the cards device class. The ROM records the assigned base slot in 0B1CH or FF
; when no card is installed.
; The serial USART pairs are at slot-relative data/status addresses 10H/11H, 20H/21H, 30H/31H, and
; 40H/41H. Select the card IOMEM before using the pair and restore the caller's page on return.
; Extension initialization probes card signatures, installs or rejects card handlers, initializes
; serial format/divider state, and returns through the SYS/U0 bridge. A failed probe must leave
; the device selector disabled rather than dispatching through uninitialized IOMEM.
; Card IRQs are represented by IRQ-STAT bits 2-5 and INT-DES bits 4-7. The shared interrupt tail
; restores the prior mapping and AF; card handlers must clear their hardware source before taking
; that tail.
; The final extension gateway is a page-sensitive call target. Standalone annotations should
; identify its EXTH physical offset and describe the CPU-visible E000H-FFFFH view separately from
; SYS routines in the same range.

; =============================================================================
; EXTENSION MEMORY VIEW AND RESET OWNERSHIP
; =============================================================================
; The EXTH physical image is an 8 KiB extension ROM at physical offsets 1000H-1FFFH, visible as
; CPU F000H-FFFFH when page 3 is mapped to EXT. Physical offsets 0000H-0FFFH are FFH filler in
; BASIC 1.2.
; The lower 8 KiB of the CPU EXT view (E000H-EFFFH) is not extension code in this ROM: the mapper
; can expose the selected card's IOMEM there. Never use a CPU E000H address as an EXTH identity
; without checking the page and physical offset.
; EXT_INIT is entered after SYS has decided warm versus cold reset. It establishes the
; U0-U1-VID-EXT working map, copies templates into U0, discovers connectors, initializes cards,
; then returns to the SYS continuation through the FFF0H gateway.
; The extension owns the reset-time transition between the U0-U1-VID-EXT working map and the
; normal U0-U1-U2-SYS map. Any asynchronous exit from an extension routine must restore the saved
; page register before returning to SYS.
; The page register is written through port 02H. Card IOMEM selection is independent state in port
; 03H bits 7-6; the low nibble simultaneously selects the keyboard row, so extension code must
; preserve both fields that it does not own.

; =============================================================================
; RESET COPIES AND U0 TEMPLATE LAYOUT
; =============================================================================
; On every reset, warm or cold, EXT_INIT copies 32 ten-byte accented or semigraphic character
; matrices from the extension ROM into U0 character RAM at 0740H, then clears the remaining 64
; user-character slots. User-defined characters therefore do not survive a warm reset.
; The initialization template supplies the default input assignment bytes at U0 0B00H-0B07H and
; output assignment bytes at 0B08H-0B0FH. It also supplies the RST30 and interrupt entry bytes at
; U0 0030H-003FH.
; A second template fragment is copied to U0 0B23H-0B48H. It contains the page-saving
; function-call bridge, the RST30 post-byte reader, the SYS dispatch transfer, and the interrupt
; restore/RETI tail.
; The copied bridge saves the caller's current page at U0 0003H, maps the selected U0/U1/U2/SYS
; arrangement, and reaches the SYS dispatcher. Its return restores page and AF; callers must
; return through that RAM code.
; Cold initialization starts INT-DES with the built-in video/keyboard sources active, initializes
; the port mirrors, and writes 0F10H as the graphics stack floor at 0B17H-0B18H. A warm reset
; skips the SYS memory test, so the BASIC program and U3-STAT survive; the U0 templates and
; character matrices are still rewritten.
; Card descriptors are built in four U0 records beginning at 0040H, 0070H, 00A0H, and 00D0H. Each
; record has a fixed stride of 30H bytes; name/type data and an assigned unit number are kept in
; the record for later dispatch.

; =============================================================================
; CARD DISCOVERY AND IDENTIFICATION
; =============================================================================
; EXT_INIT reads four two-bit connector identifiers from port 5AH, selects each connector's IOMEM
; with port 03H, and copies an identifying descriptor into that connector's U0 record.
; Recognized built-in identifiers include RS232 for serial, VGB for a game/program module, and
; DISK for a disk interface. An unrecognized connector is accepted only when its card memory
; begins with the ASCII signature MOPS.
; A connector that is empty, lacks MOPS, or fails name matching receives FFH in its descriptor.
; Dispatch must treat that value as unavailable and must not enter the card's 0C00BH or 0C00DH
; locations.
; The descriptor name is length-prefixed and copied from ROM or card memory. The startup scan
; compares names, then increments the unit field for identical names so multiple cards of one type
; receive units 0 through 3.
; The first RS232 connector found becomes the default serial assignment in the final input/output
; selector entries and is also recorded at 0B1CH. If no serial card is present, 0B1CH is FFH.
; The card scan is deliberately tolerant of unsupported hardware: recognized cards are initialized
; by contract, while unidentified cards remain inert. This fallback prevents a random IOMEM image
; from becoming an executable device.

; =============================================================================
; CARD INITIALIZATION CONTRACT
; =============================================================================
; Every identified non-serial card is paged into CPU page 3 and must provide a two-byte
; initialization target at card address 0C00BH. EXT_INIT calls that target through the indirect
; FFF9H gateway.
; The card's counted function table begins at card address 0C00DH. Its first byte is the highest
; supported function count; following entries are two-byte routine addresses indexed by the
; logical function number.
; The card interrupt target is read from card address 0C00EH by the expansion IRQ dispatcher. A
; card handler must clear or acknowledge its own hardware source before returning to the shared
; interrupt tail.
; A missing descriptor, out-of-range function number, or missing table returns the
; unavailable-device status and repairs the affected logical assignment from the reset defaults.
; It must not leave a selector pointing at a card that was just rejected.
; The extension selects a card by writing its connector number into port 03 bits 7-6 and then
; calls the card routine with the card IOMEM visible. Card code must not assume that SYS or U0
; remains visible in the other pages.
; The built-in serial device is the exception to the external function-table rule: its service
; table is in EXTH and is selected after the serial card has been identified.

; =============================================================================
; EXPANSION DISPATCH AND IRQ CONVENTIONS
; =============================================================================
; Expansion input dispatch receives the connector and function class, indexes the selected input
; table, pages the connector, then enters the class routine. Output dispatch obtains the connector
; from the output selector's final assignment entry.
; The connector number is validated before it is shifted into port 03 bits 7-6. Invalid values and
; FFH descriptors take the common error path and leave the prior page/selector state intact.
; The expansion IRQ path receives active-low request bits in C bits 3-0. It rotates through
; requesting connectors, selects each one, reads its 0C00EH vector, calls the handler, and
; continues until all pending requests are serviced.
; After card service the dispatcher restores the original port-03 selection and rejoins the SYS
; interrupt handler. Card code therefore owns only its private IOMEM and hardware acknowledge, not
; the global mapping.
; Card block helpers accept DE as source or destination and BC as a byte count. They compare the
; transfer address with HI-MEM at 0B19H before each byte, stop on overflow, and propagate the
; character routine's first error.

; =============================================================================
; LOGICAL DEVICE ASSIGNMENT AND FALLBACK
; =============================================================================
; The eight logical classes are video, keyboard, editor, sound, printer, cassette, cards, and
; kernel/connector selection. The selectors copied to U0 are the policy layer; EXTH dispatch is
; the mechanism layer.
; Default input selectors are video=FFH, keyboard=01H, editor=02H, sound=FFH, printer=FFH,
; cassette=05H, cards=06H, and kernel=FFH. Default outputs are video=00H, keyboard=FFH,
; editor=02H, sound=FFH, printer=04H, cassette=05H, cards=06H, and kernel=FFH.
; During card discovery the serial class is assigned to the lowest-numbered RS232 connector.
; Duplicate cards keep the same logical class but receive distinct unit bytes in their descriptor
; records.
; An unavailable device is represented by FFH in the relevant selector. Device calls must return
; the common unavailable status rather than silently falling through to the built-in serial or
; cassette routines.
; Initialization and recovery paths may rewrite the selectors after a failed probe. A caller
; should read the selector at dispatch time, not cache a card number across a reset, device close,
; or interrupt.
; The function byte after RST30H carries direction in bit 7, class in bits 6-4, and routine number
; in bits 3-0. This lets BASIC/editor callers stay independent of the physical card layout.

; =============================================================================
; SERIAL SERVICE TABLE AND BAUD DIVISORS
; =============================================================================
; SERIAL_JUMP_TABLE is a counted table with five services: reserved entry, character I/O, block
; I/O, SER-SET, and a CLOSE-compatible no-op. Its addresses point into the F2xx-F3xx serial
; implementation.
; SERIAL_INIT writes BAUD=04H and FORMAT=EEH, selecting 1200 bit/s, two stop bits, no parity,
; eight data bits, and a 16-times clock before entering SER-SET.
; BAUD values 00H-08H select 110, 150, 300, 600, 1200, 2400, 4800, 9600, and 19200 bit/s. Values
; above 08H are clamped to 08H instead of indexing past the divisor table.
; The EXTH divisor table stores low/high words for BAUD 0..8: 0C88H, 0D75H, 0EBAH, 0F5DH, 0FAFH,
; 0FD7H, 0FECH, 0FF6H, and 0FFBH. The high nibble is combined with the port-05 mirror.
; SER-SET clears sound volume while the serial clock is active, preserves cassette motor bits,
; writes the divider through ports 04H/05H, and programs the selected USART command port. It
; clears SER-OK while changing timing and sets it clear-to-valid on completion.
; The four USART pairs are selected as command/status and data ports 11H/10H, 21H/20H, 31H/30H, or
; 41H/40H. The pair is derived from port 03's connector selection; do not use a hard-coded pair
; for a movable card.

; =============================================================================
; SERIAL CHARACTER AND BLOCK TRANSFERS
; =============================================================================
; SER-CHOUT enters with C=character. It waits for an active tone to finish, checks STOP-FLAG,
; derives the selected USART port, reinitializes timing if SER-OK is invalid, enables
; transmission, waits for status bits 7 and 0, then writes the character.
; SER-CHIN derives the USART pair and first checks receive-ready status bit 1. If no byte is
; pending it temporarily disables interrupts, enables receiver/transmitter operation, and polls
; both USART status and the CTRL+ESC keyboard row.
; On input the USART error mask is tested for parity, overrun, and framing faults. The routine
; issues the USART error-clear command, returns the received byte in C, and maps the error to a
; distinct status instead of handing corrupted data to BASIC.
; A serial STOP returns F5H. The polling loops test STOP-FLAG, so a blocked character transfer can
; be cancelled without requiring a reset or a second device interrupt.
; SER-BKOUT accepts DE=source and BC=count; SER-BKIN accepts DE=destination and BC=count. Both
; delegate to the shared HI-MEM-bounded byte loop and propagate serial, memory-limit, and STOP
; status.
; SER-CHIN and SER-CHOUT may change the page register, divider, USART command state, and interrupt
; mask. Callers must return through the device bridge and must not assume the card IOMEM remains
; selected.

; =============================================================================
; SERIAL WORKSPACE AND TIMING OWNERSHIP
; =============================================================================
; BAUD is at U0 0B69H and FORMAT at 0B6AH. SER-SET also changes the port-04 low divider byte,
; port-05 divider/enables, port-06 volume, and the selected card's USART mode registers.
; SER-OK at 0B71H is zero when the shared divider is synchronized for serial. Sound and cassette
; timing deliberately invalidate it; the next character operation must run SER-SET before using
; the USART.
; The serial device owns the divider frequency but not the cassette motors. SER-SET preserves
; port-05 bits 7-6 so serial traffic cannot accidentally stop a tape drive selected by another
; logical operation.
; The serial polling path watches the CTRL+ESC matrix row while interrupts are masked. The row
; selection is written through the port-03 mirror and must be restored before returning to normal
; keyboard scanning.
; The external card's IOMEM is a transient window. Any local serial buffer or card state that must
; survive a page switch belongs in U0 or the card's own memory, not in the currently mapped EXT
; lower half.
; A CLOSE dispatch to the serial table is intentionally harmless. It exists so generic
; device-closing code can call every selected class without inventing a serial-specific close
; protocol.

; =============================================================================
; CASSETTE FILES
; =============================================================================
; The cassette device (class 5) is a SYS forwarder (D4 CASSETTE_JUMP_TABLE)
; that jumps to the EXT entries at F3D8H-F3F1H; the file layer there is
; described at EXT_CAS_CHIN_OUT below, the block format and timing at
; CAS_READ_PHYSICAL_BLOCK.

; =============================================================================
; CASSETTE BLOCK RECORD FORMAT
; =============================================================================
; A physical write begins with a pilot waveform, synchronization periods, an empty synchronization
; byte, and marker 6AH. The marker is followed by block metadata and then one or more sector
; records.
; The block type byte is FFH for a header block and 00H for a data block. File type distinguishes
; buffered and unbuffered files; the protection byte records write protection; the sector count
; and byte count describe the transfer.
; Each data sector carries a sector number, a byte-count byte, payload bytes, a sector-end marker,
; and a two-byte CRC. A byte-count of 00H denotes a full 256-byte sector; a nonzero count is the
; final partial sector length.
; The sector-end marker is 00H for an intermediate sector and FFH for the final sector of the
; file. The reader stores it in 0D0EH and only promotes FFH to the EOF variable after the final
; payload has been consumed.
; The header carries the normalized filename and the initial transfer metadata. OPEN compares the
; name before accepting the file, while the data path checks sector sequence, lengths, protection,
; and CRC.
; The physical writer increments the sector number and source address after each sector. The last
; sector's partial count is emitted instead of padding the data area, so the reader must honor the
; count rather than always consuming 256 bytes.
; A physical read failure preserves the current error and sector state long enough for OPEN or the
; block caller to retry. CTRL+ESC takes a separate abort path that clears open/CRC state before
; returning.

; =============================================================================
; CASSETTE READ TIMING AND DECODING
; =============================================================================
; CAS-READ-PHYSICAL-BLOCK starts the selected read motor, enables the cassette timing interrupt,
; measures the pilot waveform, locks to synchronization, and expects marker 6AH before accepting
; block metadata.
; The input signal is port 59 bit 5. A half-bit primitive waits for an input transition and
; returns its elapsed divider count; a full-bit measurement waits for both levels and uses the
; period to distinguish one and zero timings.
; CAS-READ-BYTE assembles eight measured bits in H, updates CRC for each bit, and returns the byte
; in the order used by the tape serializer. D carries the calibrated full-wave period supplied by
; the synchronization phase.
; The reader checks block type, file type, protection, sector number, byte count, sector-end
; marker, and CRC. A wrong sequence or short block is rejected even if the waveform itself remains
; synchronized.
; Buffered reads store payload bytes in 0C16H or the active sector buffer; VERIFY compares each
; decoded byte with the caller's memory instead. Unbuffered reads can deliver the physical block
; directly to the caller's DE/BC range.
; The reader may retry a failed waveform/header read, but CTRL+ESC ends the retry loop. Every
; failure path returns through interrupt restoration so the normal cursor, card, sound, and
; keyboard services are not stranded disabled.
; Read timing resets and acknowledges the divider interrupt after each transition. Border changes
; are diagnostic activity feedback only; they do not encode the data format.

; =============================================================================
; CASSETTE WRITE WAVEFORM AND TIMING CONSTANTS
; =============================================================================
; The writer starts the selected motor, waits for speed to settle, enables the cassette timing
; service, emits a pilot, emits synchronization, writes marker 6AH and metadata, then serializes
; sectors and CRC.
; The timing constants at FAF3H-FAF6H are D6H for pilot, DEH for a one bit, CEH for a zero bit,
; and BCH for synchronization. They are low divider bytes used by the timed transition primitive.
; CAS-WRITE-BYTE serializes the byte least significant bit first. Each bit emits a transition at
; the selected one/zero period, updates CRC, emits the complementary transition, and repeats for
; eight bits.
; CAS-WRITE-PERIODS emits B times C half-period transitions and is used for pilot,
; synchronization, and the five-period trailer. It does not write payload bytes or update CRC.
; A full 256-byte sector is represented on tape by count 00H; the final partial sector writes its
; remaining count. After payload, the writer emits the sector-end byte and the sector CRC, then
; advances source, remaining count, and sector number.
; The timing primitive waits for the interrupt, toggles port 50H, writes the current divider value
; to port 04H, acknowledges the timing source, and checks CTRL+ESC between transitions.
; The writer cannot verify whether the recorder accepted the waveform. Its correctness boundary is
; the generated timing and CRC; physical media faults are detected only on a later read or VERIFY.

; =============================================================================
; CASSETTE CRC AND MUDDLE SEED
; =============================================================================
; CAS-CRC-UPDATE keeps the running two-byte checksum in HL'. The input Z state supplies the
; current bit; the routine combines it with the CRC high bit, conditionally toggles H bit 3 and L
; bit 4, then shifts the pair.
; The same bit update runs while writing and reading. The writer emits the resulting CRC low/high
; bytes after each sector; the reader compares the received pair with its computed value before
; accepting the sector.
; MUDDLE at U0 0B6FH-0B70H supplies the initial CRC seed. Normal initialization and CLOSE clear it
; to zero, but a nonzero seed can be used as a simple file password when both sides know the
; value.
; CRC is per sector rather than one checksum for the whole file. A successful intermediate sector
; leaves the running file state ready for the next sector; a failed CRC returns a cassette read
; error and does not advance the logical payload pointer.
; VERIFY does not bypass CRC: it validates the physical sector first, then compares decoded
; payload bytes to memory. A mismatch returns E8H with DE at the mismatch and BC as the remaining
; length.
; Changing MUDDLE while a file is open invalidates the remaining sectors. Callers should set the
; seed before OPEN/CRTE and leave it unchanged until CLOSE.

; =============================================================================
; TAPE INTERRUPT TAKEOVER AND RESTORATION
; =============================================================================
; CAS-ENABLE-TAPE-INTERRUPT enters with interrupts disabled. It disables card, cursor, sound, and
; normal keyboard work, clears the divider state, invalidates SER-OK, and leaves only the CTRL+ESC
; keyboard row observable.
; The routine preserves cassette motor bits while disabling sound, programs the divider for
; timing, acknowledges the previous interrupt source, and disables the CRTC cursor. It replaces
; the first byte at 0038H with C9H and saves the original byte in 0BF2H.
; During tape transfer the timing interrupt drives port-50 transitions or measures port-59
; transitions. Normal card handlers must not run inside this critical window because they can
; change the divider or mapper.
; CAS-RESTORE-INTERRUPTS stops both motors, restores port-03 and port-05 from their U0 mirrors,
; reinstates the cursor interrupt when it was previously enabled, and restores the saved 0038H
; byte.
; The restore path re-enables each previously active card source in the original order and finally
; enables interrupts. It returns carry to the physical transfer caller so a successful restore is
; distinguishable from an aborted transfer.
; Any error, EOF, protection failure, CRC mismatch, or STOP path must converge on the same
; restoration sequence. Returning directly to BASIC with 0038H still C9H would disable the system
; interrupt chain.

; =============================================================================
; GATEWAYS, RETURN MAPS, AND EXTENSION CAVEATS
; =============================================================================
; FFF0H is the page-and-call gateway in the EXTH image at the CPU FFF0H view. It saves AF, selects
; the U0-U1-VID-EXT arrangement in port 02H, restores AF, and falls through to FFF9H, which
; performs JP (HL).
; FFF9H is an indirect call gateway, not a normal subroutine return. The target routine must
; eventually return through a RAM bridge that restores the caller's saved page and register state.
; The cassette stubs use F3F4H to load HL=D9E7H, the SYS D4 cassette return stub, and then enter
; FFF0H. This is why the physical cassette implementation can live in EXTH while its device-class
; entry remains in SYS.
; Card initialization and IRQ dispatch use the same indirect gateway but with card IOMEM selected.
; A card routine must return normally; jumping into SYS or another card without the bridge leaves
; page 3 selected and corrupts subsequent dispatch.
; SYS and EXTH both occupy CPU C000H-FFFFH under different page selections. Standalone labels in
; this appendix are EXTH physical identities; a caller's CPU address is only meaningful together
; with the current port-02 mapping.
; The extension code shares U0 system variables, buffers, and port mirrors with D4. Treat the U0
; address as shared state and use read-modify-write for port mirrors so card selection, keyboard
; scanning, motors, sound, and printer control do not interfere.

; =============================================================================
; PRACTICAL ERROR AND OWNERSHIP RULES
; =============================================================================
; Unavailable-card, invalid-function, and missing-file conditions are ordinary device statuses,
; not invitations to retry through another physical device. The assignment table is the only
; supported fallback policy.
; HI-MEM bounds are checked by card and serial block helpers before each transfer byte. Cassette
; physical routines additionally check requested sector length, destination/source progression,
; and the STOP flag.
; A tape file owns its input or output buffer from OPEN/CRTE through CLOSE. BASIC may update
; program pointers around a transfer, but it must not reuse the cassette buffer or MUDDLE while
; the file remains open.
; The shared divider has three clients: sound, serial, and cassette timing. SER-OK, SOUND-ACT, and
; the tape interrupt takeover state are the coordination flags; changing PITCH directly without
; updating them creates a stale-clock failure.
; Port-03 writes affect both keyboard scanning and card IOMEM visibility. Port-05 writes affect
; both cassette motors and the sound/serial divider. Extension routines therefore update mirrors
; first or atomically mask interrupts around a hardware write.
; If a routine is interrupted or cancelled, restore the mapper, USART/tape divider, motor bits,
; cursor state, 0038H opcode, and interrupt masks before returning. These restoration obligations
; are part of the EXTH calling contract.

; =============================================================================
; SYMBOLS USED BY THIS LISTING
; =============================================================================
; U0 RAM cells and system variables referenced below. Names follow the workspace notes
; above; addresses whose meaning is not documented stay numeric in the code.
P_SAVE             EQU 0003H              ; saved port-02 page map (written by every page switch)
USRTAB             EQU 0021H              ; seven USR/EXT subroutine addresses
IRQ_VECTOR         EQU 0038H              ; Z80 IM 1 interrupt entry (JP in U0)
IO_ASSIGN_IN       EQU 0B00H              ; input device assignment bytes, one per class
IO_ASSIGN_OUT      EQU 0B08H              ; output device assignment bytes, one per class
INT_DES            EQU 0B10H              ; active-low interrupt source mask
PORT03_MIRROR      EQU 0B11H              ; copy of port 03: card select (7-6), keyboard row (3-0)
PORT05_MIRROR      EQU 0B12H              ; copy of port 05: motors, sound enables, pitch high nibble
PORT06_MIRROR      EQU 0B13H              ; copy of port 06: STROBE, volume, colour mode
SOUND_ACT          EQU 0B14H              ; FFH while a timed tone is playing
STOP_FLAG          EQU 0B16H              ; FFH after CTRL+ESC (cooperative break)
PAINT_STACK_MIN    EQU 0B17H              ; lowest stack address PAINT may use
HI_MEM             EQU 0B19H              ; highest usable RAM address
U3_STAT            EQU 0B1BH              ; 00H when U3 RAM passed the test, FFH otherwise
SERIAL_SLOT        EQU 0B1CH              ; assigned serial card slot, FFH = none
IRQ_STAT           EQU 0B1FH              ; interrupt service enables (cursor, sound, cards)
WARM_FLAG          EQU 0B21H              ; FFH during a warm reset
RST30_BRIDGE       EQU 0B23H              ; U0 RST 30H bridge entry
KB_OLD_PIC         EQU 0B5BH              ; previous keyboard matrix image
BAUD               EQU 0B69H              ; serial baud index 00H-08H
SER_FORMAT         EQU 0B6AH              ; serial frame format
CAS_BUFFER         EQU 0B6BH              ; cassette mode: 00H unbuffered, FFH buffered
REMRED             EQU 0B6CH              ; cassette motor/head routing
PROTECT            EQU 0B6DH              ; nonzero: cassette writes inhibited
CAS_EOF            EQU 0B6EH              ; nonzero after the final cassette byte
MUDDLE             EQU 0B6FH              ; cassette CRC seed / protection word
SER_OK             EQU 0B71H              ; 00H while the divider is set up for serial
CAS_BORDER_SAVE    EQU 0BF0H              ; tape border flash: 00H off, else the current colour
VERIFY             EQU 0BF1H              ; nonzero: compare tape data with memory
CAS_IRQ_SAVE       EQU 0BF2H              ; saved first byte of IRQ_VECTOR
CAS_IN_STATE       EQU 0BF3H              ; input file type: 00H none, 01H buffered, 11H unbuffered
CAS_IN_NAME        EQU 0BF4H              ; requested file name (length + 16 chars)
CAS_TAPE_NAME      EQU 0C05H              ; file name read from tape
CAS_IN_COUNT       EQU 0D05H              ; bytes left in the input buffer
CAS_IN_PTR         EQU 0D07H              ; next input byte
CAS_IN_REMAIN      EQU 0D09H              ; most bytes the next block may bring
CAS_IN_ERROR       EQU 0D0BH              ; input error code
CAS_IN_PROTECT     EQU 0D0CH              ; input protection byte
CAS_IN_SECTOR      EQU 0D0DH              ; sector number
CAS_IN_LAST        EQU 0D0EH              ; sector end marker: FFH final
CAS_IN_HEADER      EQU 0D0FH              ; FFH header block, 00H data
CAS_IN_DEST        EQU 0D10H              ; first destination address
CAS_IN_PHASE       EQU 0D13H              ; FFH opening, 00H continuing
CAS_OUT_STATE      EQU 0D14H              ; output file type: 00H none, 01H/11H
CAS_OUT_NAME       EQU 0D15H              ; output file name
CAS_OUT_BUFFER     EQU 0D26H              ; cassette output buffer
CAS_OUT_COUNT      EQU 0E26H              ; bytes in the output buffer (block length)
CAS_OUT_PTR        EQU 0E28H              ; next output address
CAS_OUT_ERROR      EQU 0E2AH              ; output error code
CAS_OUT_LAST       EQU 0E2BH              ; end byte of a block's last sector (FFH: file end)
CAS_OUT_SOURCE     EQU 0E2CH              ; source start
CAS_OUT_CHAR       EQU 0E2EH              ; current output character
CAS_OUT_TYPE       EQU 0E2FH              ; non-zero until the header is written
CAS_OUT_PROTECT    EQU 0E30H              ; output protection byte
CAS_OUT_SECTOR     EQU 0E31H              ; number of the next sector to write
CAS_OUT_PHASE      EQU 0E32H              ; FFH header, 00H data
CAS_SP_SAVE        EQU 0E33H              ; SP saved by the block read/write routines

ORG E000H, EXTH0, E000H


; Physical EXTH offsets 0000H-0FFFH (CPU E000H-EFFFH) are FFH filler in BASIC 1.2; active
; extension code begins at F000H.

; -----------------------------------------------------------------------------
; UNUSED LOWER EXTH HALF
; -----------------------------------------------------------------------------
;
; Reserved EXTH space filled with FFH.
;
; The lower physical half of this 8-KiB extension image appears at CPU addresses E000H-EFFFH when
; EXTH is selected. In BASIC 1.2 it is unused filler; executable extension code begins at physical
; offset 1000H, CPU address F000H.
; -----------------------------------------------------------------------------
EXTH_UNUSED_E000_EFFF:
    DS 4096, FFH                          ; 4096 bytes of FFH fill

; Extension ROM initialization; copies tables to RAM, initializes expansion devices, then returns
; to the main ROM.
; Select U0-U1-VID-EXT mapping before copying extension templates and probing expansion
; connectors.
; EXT_INIT starts in the reset-selected working map; the active EXTH code is CPU F000H onward,
; while the physical lower half is filler/card-window space.

; -----------------------------------------------------------------------------
; EXTENSION-ROM INITIALIZATION
; -----------------------------------------------------------------------------
;
; Completes reset initialization, builds U0 tables, discovers expansion cards, and initializes
; their devices.
;
; EXT_INIT enters with the reset path's warm/cold decision already made. It selects the
; U0-U1-VID-EXT mapping, copies character matrices and system templates into U0 RAM, establishes
; the I/O assignment tables and interrupt descriptors, and prepares the card buffers at 0040H,
; 0070H, 00A0H, and 00D0H.
;
; It then scans the four expansion connectors, identifies serial, cartridge, disk, and
; MOPS-compatible devices, records the first serial card, assigns unit numbers to duplicate card
; types, initializes the serial line, and invokes each non-serial card's initialization vector at
; its private 0C00BH entry. Main-ROM startup resumes through the FFF0H gateway at C2D3H.
;
; Entry:
;   Reset state from SYS ROM; connector identifiers are read from port 5AH.
;
; Exit:
;   U0 tables, card descriptors, I/O assignments, and device initialization are complete.
;
; Effects:
;   Pages memory, writes U0 RAM and I/O variables, and calls expansion-card code.
;
; Destroys:
;   AF, BC, DE, HL, IX, IY and alternate registers.
; -----------------------------------------------------------------------------
EXT_INIT:
    LD A,D0H
    OUT (02H),A
    LD A,(WARM_FLAG)
    OR A

; On cold reset, save the U3 RAM-good/bad status in U3-STAT; warm reset preserves the existing
; value. Both paths continue with the character matrix copy below.
    JR NZ,EXT_COPY_CHAR_MATRICES
    EX AF,AF'

; Copy 32 ten-byte accented/semigraphic character matrices from FB6BH into U0 character RAM at
; 0740H.
    LD (U3_STAT),A

; Every reset copies 32 ten-byte character matrices to U0 0740H, then clears the remaining 64
; user-character slots: the warm path jumps here and the cold path falls through.

; -----------------------------------------------------------------------------
; COPY BUILT-IN CHARACTER MATRICES
; -----------------------------------------------------------------------------
;
; Copies the accented/semigraphic matrices into U0 and clears the remaining user slots.
;
; Both reset paths enter this stage after selecting the U0-U1-VID-EXT map. The first LDIR
; copies 32 ten-byte matrices from the extension data area at FB6BH to U0 0740H.
;
; The second loop copies the same ten zero bytes from FCABH 64 times, clearing U0 0880H-0AFFH.
; This gives the character generator deterministic contents before the video initializer selects
; its mode.
;
; Entry:
;   Warm or cold reset; U0 character RAM is writable.
;
; Exit:
;   U0 0740H onward contains the built-in matrices and cleared free slots.
;
; Effects:
;   Writes U0 character RAM; consumes AF, BC, DE, HL.
;
; Destroys:
;   AF, BC, DE, HL.
;
; Note:
;   Warm reset does not skip this copy, so user-defined matrices (codes 80H-DFH) are lost on
;   every RESET.
; -----------------------------------------------------------------------------
EXT_COPY_CHAR_MATRICES:
    LD HL,FB6BH
    LD DE,0740H

; Clear the remaining 64 ten-byte user-character slots to zero.
    LD BC,0140H
    LDIR
    LD A,40H

; The template copy is three separate ranges: 10H bytes to U0 0B00H, 10H bytes to U0 0030H, and
; 26H bytes to U0 0B23H. Keep these ranges separate when auditing a damaged bridge.

; -----------------------------------------------------------------------------
; COPY U0 DEVICE AND BRIDGE TEMPLATES
; -----------------------------------------------------------------------------
;
; Installs assignment bytes, RST vectors, and page-safe call/interrupt bridges in U0.
;
; The extension copies the 10H-byte input/output assignment template to U0 0B00H, the 10H-byte
; RST/interrupt entry template to U0 0030H, and 26H bytes of bridge code to U0 0B23H.
;
; It then initializes INT-DES, PORT06, IRQ-STAT, and the graphics stack floor. These copies are
; executable RAM infrastructure, not merely a configuration table.
;
; Entry:
;   U0 writable under the reset working map.
;
; Exit:
;   RST30 and interrupt bridges are callable from the SYS ROM.
;
; Effects:
;   Writes U0 0030H-003FH and 0B00H-0B48H; initializes 0B10H, 0B13H, 0B1FH, and 0B17H.
;
; Destroys:
;   AF, BC, DE, HL.
; -----------------------------------------------------------------------------
EXT_COPY_U0_TEMPLATES:
    PUSH HL
    LD C,0AH
    LDIR

; Copy the U0 I/O assignment and dispatch templates from FB0EH into 0B00H-0B48H.
    POP HL
    DEC A
    JR NZ,EXT_COPY_U0_TEMPLATES
    LD HL,U0_INIT_TEMPLATE
    LD DE,IO_ASSIGN_IN
    LD C,10H
    LDIR

; The copied RST/interrupt bytes at U0 0030H-003FH are RAM entry stubs; the dispatcher integrity
; check later compares the U0 copy with its EXTH reference.
    LD DE,0030H
    LD C,10H
    LDIR
    LD DE,RST30_BRIDGE
    LD C,26H
    LDIR
    LD A,FCH

; Initialize INT-DES, PORT03/PORT05/PORT06 mirrors, the U0 function-call bridge, and the stack
; lower limit.
    LD (INT_DES),A
    LD A,80H
    LD (PORT06_MIRROR),A
    RLCA
    LD (IRQ_STAT),A
    LD HL,0F10H
    LD (PAINT_STACK_MIN),HL
    IN A,(5AH)
    LD BC,0403H
    LD HL,0040H

; Read four two-bit expansion identifiers from port 5AH and select each connector's memory with
; port 03H.
; Connector selection writes the connector number into port 03 bits 7-6. The same write must
; retain the low keyboard-row nibble.

; -----------------------------------------------------------------------------
; SCAN ONE EXPANSION CONNECTOR
; -----------------------------------------------------------------------------
;
; Selects one card IOMEM window and classifies the connector identifier.
;
; B counts down the four connectors while A carries the port-5A identifier word. The connector
; number is shifted into port 03 bits 7-6 and the corresponding U0 descriptor record is selected
; with a 30H stride.
;
; Known two-bit identifiers branch to built-in VGB, RS232, or DISK strings. Other identifiers
; enter the MOPS probe; empty or rejected connectors receive FFH in their descriptor.
;
; Entry:
;   A=packed connector identifiers; B=connector loop count; HL=descriptor base.
;
; Exit:
;   One descriptor is filled or marked unavailable; the next descriptor is selected.
;
; Effects:
;   Writes port 03 and the U0 descriptor records at 0040H/0070H/00A0H/00D0H.
; -----------------------------------------------------------------------------
CARD_SCAN_CONNECTOR:
    LD D,A
    LD A,04H
    SUB B
    RRCA
    RRCA
    OUT (03H),A
    LD A,D
    AND C
    CP 03H
    PUSH HL
    EXX
    JR Z,CARD_MOPS_PROBE
    LD HL,FB5CH
    OR A
    JR Z,CARD_COPY_DESCRIPTOR
    LD HL,FB58H
    DEC A
    JR Z,CARD_COPY_DESCRIPTOR
    LD HL,FB62H
    JR CARD_COPY_DESCRIPTOR

; Known serial, game-cartridge, and disk identifiers are recognized directly; other cards must
; begin with MOPS.
; Known connector identifiers bypass MOPS probing. Unknown hardware is accepted only when C000H
; begins with the four-byte MOPS signature.

; -----------------------------------------------------------------------------
; PROBE MOPS-COMPATIBLE CARD
; -----------------------------------------------------------------------------
;
; Checks the card's leading signature before accepting an unclassified connector.
;
; The probe compares four bytes at the card's C000H-visible start against the ROM MOPS signature.
; A mismatch abandons the connector without calling any card code.
;
; On a match the descriptor name is copied from the card's signature area. The post-signature
; bytes are therefore an executable card identity contract, not arbitrary display text.
;
; Entry:
;   Card IOMEM selected; HL points at MOPS or a built-in identifier.
;
; Exit:
;   Z set for a matching MOPS signature; descriptor source remains selected.
;
; Effects:
;   Reads card IOMEM and controls whether the initialization vector will later be trusted.
;
; Note:
;   A MOPS card must place its takeover entry immediately after the signature as required by the
;   ROM's handoff convention.
; -----------------------------------------------------------------------------
CARD_MOPS_PROBE:
    LD HL,C000H
    LD DE,EXPANSION_DEVICE_STRINGS
    LD B,04H

LF081:
    LD A,(DE)
    CP (HL)
    JR NZ,LF092
    INC DE
    INC HL
    DJNZ LF081

; Copy each recognized card name into its U0 descriptor buffer; write FFH for an empty or
; unidentified connector.
; Descriptor copy uses a length byte plus name bytes; a rejected or empty connector starts with
; FFH so every later dispatch can fail closed.

; -----------------------------------------------------------------------------
; COPY CARD NAME DESCRIPTOR
; -----------------------------------------------------------------------------
;
; Copies a length-prefixed card name into its U0 record or records FFH for unavailable hardware.
;
; The selected ROM/card name has a length byte followed by characters. C is loaded from the first
; byte, incremented to include the length, and LDIR copies the record into the descriptor buffer.
;
; The mismatch path stores FFH at the record start. Later dispatch tests that sentinel before
; touching card function or IRQ addresses.
;
; Entry:
;   HL=source name; DE=U0 descriptor destination.
;
; Exit:
;   Descriptor is copied with its length prefix or marked FFH.
;
; Effects:
;   Writes one connector descriptor.
; -----------------------------------------------------------------------------
CARD_COPY_DESCRIPTOR:
    LD C,(HL)
    INC C
    LD B,00H
    POP DE
    LDIR
    JR LF095

LF092:
    POP HL
    LD (HL),FFH

LF095:
    EXX
    LD A,D
    RRCA
    RRCA
    LD DE,0030H
    ADD HL,DE
    DJNZ CARD_SCAN_CONNECTOR
    LD B,04H

; After card discovery, scan for the first RS232 card and store its connector number in the final
; I/O assignment slots.
; The first RS232 connector in scan order is written to the final selector entries and 0B1CH. No
; RS232 card leaves those values at FFH.

; -----------------------------------------------------------------------------
; ASSIGN LOWEST SERIAL CONNECTOR
; -----------------------------------------------------------------------------
;
; Finds the first RS232 connector and installs it in the serial selector slots.
;
; The scan rotates the port-5A identifier word in connector order. The first serial identifier
; writes its connector number to the kernel input/output selectors and to 0B1CH.
;
; If no serial identifier is found, 0B1CH and the connector selectors remain FFH. The later serial
; dispatcher consequently cannot accidentally use an arbitrary card.
;
; Entry:
;   A=packed identifiers; B=4 connector iterations; C=RS232 mask.
;
; Exit:
;   0B1CH and the final selector slots contain the lowest serial connector or FFH.
;
; Effects:
;   Writes U0 assignment bytes and the serial-card base variable.
; -----------------------------------------------------------------------------
CARD_ASSIGN_FIRST_SERIAL:
    LD D,A
    AND C
    JR NZ,LF0B0
    LD A,04H
    SUB B
    LD (IO_ASSIGN_IN+7),A
    LD (IO_ASSIGN_OUT+7),A
    JR LF0B7

LF0B0:
    LD A,D
    RRCA
    RRCA
    DJNZ CARD_ASSIGN_FIRST_SERIAL
    LD A,FFH

LF0B7:
    LD (SERIAL_SLOT),A
    LD HL,0047H
    LD DE,0030H
    LD B,04H
    XOR A

; Compare descriptor names to assign unit numbers to identical card types.
; Duplicate names are compared across all four 30H-spaced descriptors; the per-record unit byte
; becomes 00H for the first unit and increments for equal names.

; -----------------------------------------------------------------------------
; NUMBER DUPLICATE CARD TYPES
; -----------------------------------------------------------------------------
;
; Assigns unit numbers by comparing each descriptor name with later records.
;
; The routine clears each descriptor's unit byte, then compares a descriptor against the four
; records using 30H strides. Each equal name increments the current record's unit number.
;
; The unit field distinguishes multiple cards of one class while preserving a single logical
; device class. It is copied into the card call context before dispatch.
;
; Entry:
;   Four populated U0 descriptors beginning at 0040H.
;
; Exit:
;   Each descriptor has a stable unit number from 0 through 3.
;
; Effects:
;   Reads and writes descriptor records; uses IX/IY and alternate registers.
;
; Destroys:
;   AF, BC, DE, HL, IX, IY, alternate register set.
; -----------------------------------------------------------------------------
CARD_ASSIGN_UNIT_NUMBERS:
    LD (HL),A
    ADD HL,DE
    DJNZ CARD_ASSIGN_UNIT_NUMBERS
    LD E,40H
    LD HL,0070H
    PUSH DE
    POP IX

LF0CF:
    PUSH HL
    POP IY
    LD B,(HL)
    INC B

LF0D4:
    LD A,(DE)
    CP (HL)
    JR NZ,LF0DF
    INC HL
    INC DE
    DJNZ LF0D4
    INC (IY+07H)

LF0DF:
    PUSH IY
    POP HL
    LD DE,0030H
    ADD HL,DE
    BIT 0,H
    JR Z,LF0F6
    PUSH IX
    POP HL
    ADD HL,DE
    BIT 0,H
    JR NZ,CARD_INIT_LOOP
    PUSH HL
    POP IX
    ADD HL,DE

LF0F6:
    PUSH IX
    POP DE
    JR LF0CF

; Page each non-serial card and call its mandatory initialization vector at card address 0C00BH.
; Non-serial initialization reads the card's little-endian target at C00BH after selecting its
; IOMEM. The call is indirect so the card may place its initializer anywhere in its mapped memory.

; -----------------------------------------------------------------------------
; INITIALIZE NON-SERIAL CARDS
; -----------------------------------------------------------------------------
;
; Pages each identified card and calls its mandatory C00BH initializer.
;
; The loop establishes the U-U-U-EXT page arrangement, selects each connector, tests its
; descriptor sentinel and connector presence, then reads the two-byte initializer address at card
; C00BH.
;
; The target is called indirectly through FFF9H. After return the extension restores the U-U-U-EXT
; page and advances to the next descriptor.
;
; Entry:
;   Four U0 descriptors; port-5A connector identifiers.
;
; Exit:
;   Every recognized non-serial card has had its initialization routine called.
;
; Effects:
;   Changes port 02 and port 03; enters arbitrary card code.
;
; Destroys:
;   Registers are card-defined across the indirect call.
; -----------------------------------------------------------------------------
CARD_INIT_LOOP:
    LD A,F0H

; Memory paging: U U U E page layout.
    OUT (02H),A
    CALL LFFE8
    LD IX,0040H
    LD B,04H
    IN A,(5AH)

; An FFH descriptor or absent connector is skipped; only an identified card is allowed to supply a
; C00BH initializer.

; -----------------------------------------------------------------------------
; SELECT NEXT CARD INITIALIZER
; -----------------------------------------------------------------------------
;
; Maps the next connector, rejects empty descriptors, and invokes its C00BH vector.
;
; The connector index is encoded into port 03 bits 7-6 while the corresponding descriptor is
; selected by IX. A descriptor whose first byte is FFH or whose identifier is empty is skipped.
;
; A valid card supplies the initializer pointer at C00BH. The mapping is restored after the call
; so the next connector starts from a known page state.
;
; Entry:
;   B=remaining connector count; IX=current descriptor; C=packed identifiers.
;
; Exit:
;   Next card initialized or skipped; loop state advances.
;
; Effects:
;   Reads card IOMEM at C00BH and executes external code.
; -----------------------------------------------------------------------------
CARD_INIT_NEXT_CONNECTOR:
    LD C,A
    LD A,04H
    SUB B
    RRCA
    RRCA
    OUT (03H),A
    LD A,(IX+00H)
    INC A
    JR Z,LF12D
    LD A,C
    AND 03H
    JR Z,LF12D
    LD HL,(C00BH)
    PUSH BC
    PUSH IX
    CALL LFFF9
    POP IX
    POP BC
    LD A,F0H

; Memory paging: U U U E page layout.
    OUT (02H),A

; Resume main-ROM startup at C2D3H through the SYS return gateway.

LF12D:
    LD DE,0030H
    ADD IX,DE
    LD A,C
    RRCA
    RRCA
    DJNZ CARD_INIT_NEXT_CONNECTOR
    LD HL,C2D3H                           ; SYS ROM routine LC2D3, entered through the FFF0H gateway
    JP EXT_GATEWAY

; Reset integrity check; decides between warm reset and cold reset.
; Compare U0 RAM function-call and interrupt templates against the reference bytes at FB2EH.
; Reset integrity compares 1EH bytes of the U0 bridge against its EXTH reference. A bad copy
; forces the cold path; a second reset while WARM-FLAG is active also forces cold reset.

; -----------------------------------------------------------------------------
; RESET INTEGRITY CHECK
; -----------------------------------------------------------------------------
;
; Verifies RAM-resident system templates and chooses warm or cold reset.
;
; The routine compares the U0 RAM function-call/interrupt template against the reference bytes at
; FB2EH. If the copy is damaged, warm reset is not trusted. If it is intact, WARM-FLAG at 0B21H is
; set for the first warm reset, but a second reset while that flag is already active forces the
; cold path.
;
; Entry:
;   AF' carries the original SYS page selection and the U0 RAM area contains the copied template.
;
; Exit:
;   WARM-FLAG is updated and control returns to SYS reset continuation at 023AH.
;
; Effects:
;   Temporarily pages U0/U1/VID/EXT and restores the caller's mapping.
; -----------------------------------------------------------------------------
RESET_INTEGRITY_CHECK:
    EX AF,AF'
    LD A,D0H

; Memory paging: U U V E page layout.
    OUT (02H),A
    LD DE,FB2EH
    LD HL,RST30_BRIDGE
    LD BC,001EH

LF14B:
    LD A,(DE)
    INC DE
    CPI
    JR NZ,LF15C
    JP PE,LF14B
    LD A,(WARM_FLAG)
    OR A
    LD A,FFH
    JR Z,LF15D

; A valid U0 copy permits WARM-FLAG=FF on the first reset; an already-set flag forces a cold reset
; on the next RESET press.

LF15C:
    XOR A

LF15D:
    LD (WARM_FLAG),A
    EX AF,AF'
    OUT (02H),A
    JP 023AH

; Expansion input dispatch.
; Direct-card input dispatch computes the requested function entry from A=connector, B=function
; class, and DE=input table.

; -----------------------------------------------------------------------------
; EXPANSION INPUT DISPATCH
; -----------------------------------------------------------------------------
;
; Selects a card's input entry from the RST 30H device state and enters the card code.
;
; For a direct card assignment, A contains the connector number, B the selected function class,
; and DE the relevant input table. The routine computes the class entry and shares the
; card-selection and function-table logic with expansion output.
;
; Entry:
;   RST 30H expansion state; A=card number, B=function class, DE=input table base.
;
; Exit:
;   Control transfers to the selected card's input routine or the common error return.
;
; Effects:
;   Pages the selected expansion-card memory and restores the system mapping on return.
; -----------------------------------------------------------------------------
EXPANSION_INPUT_DISPATCH:
    LD L,B
    LD H,00H
    ADD HL,DE
    JR CARD_FUNCTION_CLASS_INDEX

; Expansion output dispatch.
; Card output dispatch obtains the connector from the kernel table's final assignment entry.

; -----------------------------------------------------------------------------
; EXPANSION OUTPUT DISPATCH
; -----------------------------------------------------------------------------
;
; Selects and invokes an expansion-card output function.
;
; The output path reads the device selector from the final kernel table entry, validates the
; connector number, pages the card into the third memory page, and locates the card's mandatory
; function table at 0C00DH. It indexes the requested function number, dispatches the card routine,
; then returns through the common SYS gateway.
;
; Entry:
;   RST 30H output state and the output assignment table.
;
; Exit:
;   Card routine status is returned to the function-call dispatcher; FFH denotes an unavailable
;   function.
;
; Effects:
;   Changes page-3 mapping and may restore default device assignment after an error.
; -----------------------------------------------------------------------------
EXPANSION_OUTPUT_DISPATCH:
    LD HL,0007H
    ADD HL,DE
    LD A,(HL)

; Card function dispatch rejects connector values >=04H before shifting them into port 03. Four
; descriptors are exactly the supported connector set.

; -----------------------------------------------------------------------------
; INDEX CARD FUNCTION CLASS
; -----------------------------------------------------------------------------
;
; Validates the class number and locates the selected descriptor record.
;
; The routine rejects a connector number of four or greater. Valid connector numbers are shifted
; into port 03 and converted to a 30H descriptor stride from the 0040H base.
;
; The selected descriptor's first byte is checked before its card function table is read. The same
; index path is used by both input and output dispatch.
;
; Entry:
;   A=connector number; B=function class; DE=class table base for input or output.
;
; Exit:
;   HL/DE context points at the selected descriptor or enters unavailable recovery.
;
; Effects:
;   Writes port 03 and 0B11H; preserves alternate dispatch context.
; -----------------------------------------------------------------------------
CARD_FUNCTION_CLASS_INDEX:
    CP 04H
    JR NC,LF1D9
    EXX
    LD HL,0040H
    LD DE,0030H
    LD B,A
    RRCA
    RRCA
    LD (PORT03_MIRROR),A
    OUT (03H),A
    LD A,B
    OR A
    JR Z,LF18B

; Descriptor records are selected from 0040H with a 30H stride. The first byte is tested as
; FFH-unavailable before C00DH or C00EH is read.

; -----------------------------------------------------------------------------
; SELECT CARD DESCRIPTOR RECORD
; -----------------------------------------------------------------------------
;
; Adds the 30H connector stride and tests its availability sentinel.
;
; Starting from the first descriptor at U0 0040H, the loop adds 30H once per connector. The
; descriptor's first byte is incremented and tested, making FFH the unavailable sentinel without a
; separate compare.
;
; The descriptor pointer is retained while the card IOMEM is visible, so following name and unit
; bytes can be used to construct the call context.
;
; Entry:
;   HL=0040H; B=connector index.
;
; Exit:
;   HL points to the connector descriptor; Z indicates unavailable.
;
; Effects:
;   Reads U0 descriptor state.
; -----------------------------------------------------------------------------
CARD_DESCRIPTOR_SELECT:
    ADD HL,DE
    DJNZ CARD_DESCRIPTOR_SELECT

; Select the card's page-3 memory and its U0 descriptor buffer at 0040H/0070H/00A0H/00D0H.

LF18B:
    LD A,(HL)
    INC A
    JR Z,LF1D8
    LD C,(HL)
    INC HL
    LD DE,FB5DH

; A descriptor beginning FFH denotes an empty connector and returns an unavailable-device status.
; RS232 is dispatched through the built-in F291H counted table; every other accepted card must
; expose its own counted table at C00DH.

; -----------------------------------------------------------------------------
; MATCH CARD DESCRIPTOR NAME
; -----------------------------------------------------------------------------
;
; Distinguishes the built-in serial table from an external card function table.
;
; The selected descriptor name is compared against the ROM's RS232 identity. A match selects the
; built-in SERIAL_JUMP_TABLE; any other accepted card selects the table at card C00DH.
;
; The comparison runs for the length-prefixed descriptor and branches to unavailable recovery on
; the first mismatch or a FFH descriptor.
;
; Entry:
;   DE=ROM identity; current card descriptor visible in U0/card context.
;
; Exit:
;   HL points to serial or card function table.
;
; Effects:
;   Reads descriptor and ROM/card identifier bytes.
; -----------------------------------------------------------------------------
CARD_DESCRIPTOR_NAME_MATCH:
    LD A,(DE)
    INC DE
    CPI
    JR NZ,LF1A3
    JP PE,CARD_DESCRIPTOR_NAME_MATCH
    EXX
    LD HL,SERIAL_JUMP_TABLE
    JR CARD_FUNCTION_ROUTINE_LOOKUP

LF1A3:
    EXX
    LD HL,C00DH

; Serial cards use the built-in SERIAL_JUMP_TABLE; other devices must expose a counted table at
; card address 0C00DH.
; The table count is decremented before comparing the requested function number. The subsequent
; index is doubled because entries are little-endian two-byte addresses.
; Card calls compare DE with HI-MEM before entering the target; FAH reports an address-limit
; failure rather than a card-level error.

; -----------------------------------------------------------------------------
; LOOK UP COUNTED CARD FUNCTION
; -----------------------------------------------------------------------------
;
; Bounds-checks a function number, fetches its two-byte target, and invokes it.
;
; The first byte of the selected table is decremented and compared with the requested function
; index. An out-of-range index returns FFH through the common unavailable path.
;
; For a valid index the routine doubles the index, adds it to the table base, reads the
; little-endian target, checks the caller's transfer address against HI-MEM, and calls through
; FFF9H.
;
; Entry:
;   C=function number; HL=counted table base; DE=transfer pointer/context.
;
; Exit:
;   Card status is returned; FFH denotes an unavailable function.
;
; Effects:
;   May enter arbitrary card code and change page-3 mapping.
;
; Destroys:
;   AF and dispatch scratch registers; card-defined state is not preserved.
; -----------------------------------------------------------------------------
CARD_FUNCTION_ROUTINE_LOOKUP:
    LD A,(HL)
    DEC A
    CP C
    JR C,LF1E0
    INC HL
    EX DE,HL
    LD L,C
    LD H,00H
    ADD HL,HL
    ADD HL,DE
    LD E,(HL)
    INC HL
    LD D,(HL)
    EX DE,HL
    LD A,(PORT03_MIRROR)
    RLCA
    RLCA
    AND 03H
    LD IX,0048H
    LD DE,0030H
    JR Z,LF1CC
    LD B,A

; -----------------------------------------------------------------------------
; RESTORE PAGE AFTER CARD CALL
; -----------------------------------------------------------------------------
;
; Selects the descriptor unit record before returning from an external function.
;
; The connector bits in 0B11H are converted back to a descriptor offset from IX=0048H. This lets
; the return path restore the card's unit context while the target status remains in the alternate
; accumulator.
;
; The bridge then invokes FFF9H with the saved page/return context; card code never returns
; directly to an unmapped SYS address.
;
; Entry:
;   Saved connector selection and alternate AF from card dispatch.
;
; Exit:
;   Original mapping and dispatch status are restored.
;
; Effects:
;   Reads/writes port 03 mirror and calls the indirect gateway.
; -----------------------------------------------------------------------------
CARD_RESTORE_DESCRIPTOR_PAGE:
    ADD IX,DE
    DJNZ CARD_RESTORE_DESCRIPTOR_PAGE

; Restore the SYS mapping before returning from a card call.
; The return path restores the saved page and connector/unit context before the external status is
; handed back through FFF9H.

LF1CC:
    EX AF,AF'
    POP DE
    POP BC
    CALL LFFF9

; Error recovery repairs the affected input/output assignment from the default templates and
; returns through C40EH (DEVICE_RECOVERY_RET).

; -----------------------------------------------------------------------------
; EXPANSION ASSIGNMENT ERROR RECOVERY
; -----------------------------------------------------------------------------
;
; Restores default device assignments after an invalid card call.
;
; When an empty connector, unsupported function, or missing card table is detected, this path
; repairs the affected input or output assignment from the initialization templates. It returns a
; system error status through C40EH (DEVICE_RECOVERY_RET) rather than leaving the I/O tables
; pointed into an unmapped card.
; -----------------------------------------------------------------------------
EXPANSION_ASSIGNMENT_RECOVERY:
    LD HL,C3FCH                           ; SYS ROM routine DEVICE_RETURN, entered through the FFF0H gateway
    JP EXT_GATEWAY

LF1D8:
    EXX

LF1D9:
    LD A,(SERIAL_SLOT)
    LD (HL),A
    LD A,FEH
    DB 11H                                ; = LD DE,FF3EH when run from here, hiding the entry below

LF1E0:
    LD A,FFH
    POP DE
    POP BC
    JR EXPANSION_ASSIGNMENT_RECOVERY

; Expansion-call error recovery; restores default device assignments.

LF1E6:
    RLCA
    LD HL,IO_ASSIGN_IN
    LD DE,U0_INIT_TEMPLATE
    LD IX,IO_ASSIGN_IN+7
    JR C,CARD_REPAIR_ASSIGNMENT
    LD HL,IO_ASSIGN_OUT
    LD DE,FB16H
    LD IX,IO_ASSIGN_OUT+7

; Assignment recovery selects FB0EH for input or FB16H for output, copies the default class
; selector, and returns via C40EH (DEVICE_RECOVERY_RET) and FFF0H.

; -----------------------------------------------------------------------------
; REPAIR FAILED CARD ASSIGNMENT
; -----------------------------------------------------------------------------
;
; Restores an input/output selector from its ROM default after card failure.
;
; The recovery code chooses the input template at FB0EH or output template at FB16H, indexes the
; failed class, and copies the default selector back into U0.
;
; If the failed class is cards, the serial assignment at 0B1CH is reinserted only when a serial
; connector exists. The final path returns through C40EH (DEVICE_RECOVERY_RET) via FFF0H.
;
; Entry:
;   Alternate AF identifies direction and logical class; U0 selector table is addressable.
;
; Exit:
;   The selector no longer points at the rejected card; C40EH reports the error.
;
; Effects:
;   Writes U0 selector bytes and may restore serial fallback.
; -----------------------------------------------------------------------------
CARD_REPAIR_ASSIGNMENT:
    RLCA
    RLCA
    RLCA
    AND 07H
    CP 07H
    JR Z,LF218
    LD C,A
    LD B,00H
    ADD HL,BC
    EX DE,HL
    ADD HL,BC
    EX DE,HL
    LD A,(HL)
    CP 06H
    CALL Z,LF21E
    RLCA
    JR C,LF218
    LD A,(DE)
    LD (HL),A

LF218:
    LD HL,C40EH                           ; SYS ROM routine DEVICE_RECOVERY_RET, entered through the FFF0H gateway
    JP EXT_GATEWAY

LF21E:
    EX AF,AF'
    LD A,(SERIAL_SLOT)
    LD (IX+00H),A
    EX AF,AF'
    RET

; Expansion-card interrupt dispatch.
; C bit 0 of each rotated position is active-low: service every requesting expansion card in
; connector order.

; -----------------------------------------------------------------------------
; EXPANSION INTERRUPT DISPATCH
; -----------------------------------------------------------------------------
;
; Services pending interrupt requests from up to four expansion cards.
;
; C carries active-low request bits for the four connectors. The routine rotates through them,
; selects each requesting card on port 03H, reads the card's mandatory interrupt-vector address at
; 0C00EH, and calls it through the FFF9H bank gateway. After all requests are serviced, it
; restores the original port-03 selection and returns to the SYS interrupt handler.
;
; Entry:
;   C=b3..b0 pending expansion interrupt requests.
;
; Exit:
;   All requested card handlers have been called; the original mapping is restored.
;
; Effects:
;   Pages each requesting card and invokes arbitrary card interrupt code.
;
; Destroys:
;   AF, BC, DE, HL.
; -----------------------------------------------------------------------------
EXPANSION_IRQ_DISPATCH:
    LD B,04H

; Card IRQ request bits are active-low and consumed one connector at a time with RR C. A clear
; carry means the current card requested service.

; -----------------------------------------------------------------------------
; SCAN NEXT ACTIVE CARD IRQ
; -----------------------------------------------------------------------------
;
; Rotates active-low request bits and dispatches each requesting card.
;
; C carries four active-low request bits. RR C examines one connector per iteration; a carry means
; no request, while a clear carry selects the connector and reads its vector at C00EH.
;
; The handler is called through FFF9H, then the U-U-U-EXT mapping is restored before the next
; request is examined.
;
; Entry:
;   C bits 3-0 active-low card interrupt requests; B=04H.
;
; Exit:
;   All active card handlers are called; the original port-03 selection is restored.
;
; Effects:
;   Changes card selection and page 3; executes card IRQ code.
;
; Destroys:
;   AF, BC, DE, HL.
; -----------------------------------------------------------------------------
CARD_IRQ_SCAN_NEXT:
    RR C
    JR C,CARD_IRQ_RESTORE_SELECTION
    PUSH BC
    LD A,04H

; The card IRQ vector is read at C00EH and called indirectly. The card must acknowledge its own
; source before the dispatcher advances.
    SUB B
    RRCA
    RRCA
    OUT (03H),A

; Card interrupt handlers are entered through their mandatory vector at 0C00EH, then UUU-E mapping
; is restored.
    LD HL,(C00EH)
    CALL LFFF9
    LD A,F0H
    OUT (02H),A
    POP BC

; After four slots, writing the saved 0B11H value restores both card selection and keyboard row
; before SYS interrupt continuation.

; -----------------------------------------------------------------------------
; RESTORE CARD IRQ SELECTION
; -----------------------------------------------------------------------------
;
; Restores the saved keyboard/card selection before rejoining SYS interrupt code.
;
; After four request slots, the original 0B11H value is written to port 03H. HL is then restored
; and FFF0H returns control to the SYS-side interrupt continuation.
;
; This final write matters because the low nibble is also the keyboard row; restoring only the
; card bits would leave normal scanning on the wrong row.
;
; Entry:
;   Saved port-03 value and SYS interrupt return context.
;
; Exit:
;   Port 03 and page mapping are ready for the SYS interrupt tail.
;
; Effects:
;   Writes port 03 and crosses the EXTH/SYS gateway.
; -----------------------------------------------------------------------------
CARD_IRQ_RESTORE_SELECTION:
    DJNZ CARD_IRQ_SCAN_NEXT
    LD A,(PORT03_MIRROR)
    OUT (03H),A
    POP HL
    JP EXT_GATEWAY

; Bounded card block output: reject a source address crossing HI-MEM before invoking the character
; worker.

; -----------------------------------------------------------------------------
; BOUNDED CARD BLOCK OUTPUT
; -----------------------------------------------------------------------------
;
; Checks HI-MEM and repeatedly invokes a card character-output routine.
;
; The helper accepts DE as the source address, BC as the byte count, and HL as the
; character-output entry. Before every byte it compares the transfer address with HI-MEM at 0B19H,
; returning FAH on overflow; it also propagates the character routine's status and stops at the
; first error.
; -----------------------------------------------------------------------------
EXPANSION_BLOCK_OUTPUT:
    EX DE,HL

; Card block output checks HI-MEM before every byte and calls the card's character routine only
; after the boundary test succeeds.

; -----------------------------------------------------------------------------
; BOUND CARD OUTPUT BEFORE EACH BYTE
; -----------------------------------------------------------------------------
;
; Checks HI-MEM before invoking a card character-output target.
;
; The source address is compared against HI-MEM at 0B19H before each character call. Carry returns
; FAH for an address beyond the allowed memory boundary.
;
; Only a successful character call advances the source pointer and decrements BC. A card error
; stops without claiming the remaining bytes were transferred.
;
; Entry:
;   DE=source; BC=count; HL=card character-output target.
;
; Exit:
;   A=00 when count completes, FAH on memory overflow, or card status on failure.
;
; Effects:
;   Reads HI-MEM and calls card code through FFF9H.
; -----------------------------------------------------------------------------
CARD_BLOCK_OUTPUT_BOUNDARY:
    PUSH HL
    PUSH DE
    PUSH BC
    PUSH HL
    PUSH DE
    EX DE,HL
    LD HL,(HI_MEM)
    OR A
    SBC HL,DE
    LD A,FAH
    POP DE
    POP HL
    RET C
    LD C,(HL)
    EX DE,HL
    CALL LFFF9
    POP BC
    POP DE
    POP HL
    OR A
    RET NZ
    CPI
    RET PO
    JR CARD_BLOCK_OUTPUT_BOUNDARY

; Bounded card block input: reject a destination crossing HI-MEM before receiving each byte.
; Card block input stores a received byte only after a zero status. A failed character call leaves
; the destination pointer/count at the first uncompleted byte.

; -----------------------------------------------------------------------------
; BOUNDED CARD BLOCK INPUT
; -----------------------------------------------------------------------------
;
; Checks HI-MEM and repeatedly invokes a card character-input routine.
;
; This is the input counterpart to EXPANSION_BLOCK_OUTPUT. It bounds the destination against
; HI-MEM, calls the character input routine for each byte, and advances DE and BC only after
; successful transfers.
; -----------------------------------------------------------------------------
EXPANSION_BLOCK_INPUT:
; -----------------------------------------------------------------------------
; BOUND CARD INPUT BEFORE EACH BYTE
; -----------------------------------------------------------------------------
;
; Checks HI-MEM before receiving each card character.
;
; The destination is compared against HI-MEM before the card input target is called. The received
; byte is stored only after the target reports success.
;
; The helper preserves the card return status in the alternate accumulator while restoring the
; caller's DE/BC loop state.
;
; Entry:
;   DE=destination; BC=count; HL=card character-input target.
;
; Exit:
;   A=00 on completion or the first card/memory error.
;
; Effects:
;   Writes destination memory and calls card code through FFF9H.
; -----------------------------------------------------------------------------
CARD_BLOCK_INPUT_BOUNDARY:
    PUSH HL
    PUSH DE
    PUSH BC
    PUSH HL
    PUSH DE
    LD HL,(HI_MEM)
    OR A
    SBC HL,DE
    LD A,FAH
    POP DE
    POP HL
    RET C
    CALL LFFF9
    EX AF,AF'
    LD A,C
    POP BC
    POP DE
    POP HL
    EX AF,AF'
    OR A
    RET NZ
    EX AF,AF'
    LD (DE),A
    XOR A
    EX DE,HL
    CPI
    EX DE,HL
    RET PO
    JR EXPANSION_BLOCK_INPUT

; Serial-line routine jump table; first byte is the routine count, followed by routine addresses.
; Serial function table: reserved, SER-CHIN/OUT, SER-BKIN/OUT, SER-SET, and CLOSE-compatible NOP.
; The serial service count is five; the generic device function number therefore remains aligned
; with reserved, character, block, setup, and close-compatible entries.

; -----------------------------------------------------------------------------
; SERIAL SERVICE TABLE
; -----------------------------------------------------------------------------
;
; Counted OS dispatch table for RS232 serial services.
;
; The table has five functions: a reserved function, serial character input/output, serial block
; input/output, SER-SET, and a CLOSE-compatible NOP. Its entries point into the serial
; implementation at F29CH and later.
; -----------------------------------------------------------------------------
SERIAL_JUMP_TABLE:
    DB 05H                                                                            ; |.|

; -----------------------------------------------------------------------------
; SERIAL COUNTED SERVICE ENTRIES
; -----------------------------------------------------------------------------
;
; Five counted entries select reserved, character, block, setup, and close-compatible services.
;
; The byte at F291H is the service count. It is followed by little-endian routine pointers; the
; reserved first service keeps generic OS class numbering aligned with the other device classes.
;
; The final entry is a harmless CLOSE-compatible service, allowing generic device teardown to call
; serial without a separate close implementation.
;
; Effects:
;   Read by card/function dispatch; entries target EXTH serial routines.
; -----------------------------------------------------------------------------
SERIAL_SERVICE_ENTRIES:
    DB 05H, F3H, 39H, F3H, B7H, F3H, A4H, F2H, 57H, F3H                               ; |..9.....W.|

; SERIAL_INIT enters SER-SET with BAUD=04H (1200 bit/s) and FORMAT=EEH.

; -----------------------------------------------------------------------------
; SERIAL INITIALIZATION
; -----------------------------------------------------------------------------
;
; Stores default serial parameters and falls into SER-SET.
;
; Initialization records BAUD=04H (the 1200-bit/s default) and FORMAT=EEH, then executes the same
; USART and sound-divider setup used by SER-SET. The serial device shares the tone divider, so its
; setup also establishes the serial-clock validity flag.
;
; Entry:
;   A=default BAUD value during startup.
;
; Exit:
;   Serial hardware is configured and SER-OK is asserted.
;
; Effects:
;   Updates BAUD, FORMAT, port-04/05/06 mirrors, and USART registers.
; -----------------------------------------------------------------------------
SERIAL_INIT:
    LD (BAUD),A
    LD A,EEH
    LD (SER_FORMAT),A

; Clear sound-volume bits while serial is active; the shared frequency divider becomes the USART
; clock source.
; SER_SET clears sound volume while using the shared divider, clamps BAUD at 08H, preserves
; cassette motor bits, and programs only the selected USART pair.

; -----------------------------------------------------------------------------
; SERIAL PARAMETER SETUP
; -----------------------------------------------------------------------------
;
; Programs the sound divider and USART mode for the selected baud and format.
;
; SER-SET silences sound-volume bits, clamps BAUD to the supported table range, and loads the
; corresponding PITCH divisor from the table at F3C6H. It preserves motor-control bits in PORT05
; while enabling the divider, writes the low divisor byte to port 04H, and masks FORMAT to the
; USART-supported mode bits before issuing reset and mode commands on the selected card's port.
;
; Entry:
;   BAUD at 0B69H and FORMAT at 0B6AH; C/B carry OS serial parameters.
;
; Exit:
;   USART and divider are configured; A=00 indicates success.
;
; Effects:
;   Changes sound/serial hardware state and clears SER-OK until setup completes.
; -----------------------------------------------------------------------------
SER_SET:
    PUSH BC
    PUSH HL
    LD A,(PORT06_MIRROR)
    AND C3H
    LD (PORT06_MIRROR),A
    OUT (06H),A
    LD A,(BAUD)
    CP 09H
    JR C,SERIAL_DIVISOR_SELECT
    LD A,08H

; BAUD indexes the PITCH divisor table at F3C6H; unsupported values are clamped to the highest
; supported entry.
; Divisor words are indexed by BAUD*2. The high byte is masked to its low nibble before it is ORed
; with the 10H divider-enable field and preserved motor bits.

; -----------------------------------------------------------------------------
; SELECT SERIAL DIVIDER
; -----------------------------------------------------------------------------
;
; Clamps BAUD and fetches the matching divider word.
;
; BAUD is clamped to 08H, doubled, and added to the divisor table at F3C6H. The high byte's low
; nibble is combined with the port-05 mirror while preserving cassette motor bits.
;
; The low byte is written to port 04H and the high byte to port 05H, making the tone divider the
; USART clock source.
;
; Entry:
;   BAUD at 0B69H; port mirrors hold motor state.
;
; Exit:
;   Divider bytes selected and ready for USART initialization.
;
; Effects:
;   Updates 0B12H/0B13H and ports 04H-06H.
; -----------------------------------------------------------------------------
SERIAL_DIVISOR_SELECT:
    LD L,A
    LD H,00H
    ADD HL,HL
    LD DE,SERIAL_DIVISOR_TABLE
    ADD HL,DE
    LD E,(HL)
    INC HL
    LD D,(HL)
    LD A,D
    AND 0FH
    OR 10H
    LD D,A
    LD A,(PORT05_MIRROR)
    AND C0H
    OR D
    LD (PORT05_MIRROR),A
    OUT (05H),A
    LD A,E
    OUT (04H),A
    LD A,(SER_FORMAT)
    AND B4H
    OR 4AH
    LD H,A
    LD BC,0411H
    LD DE,4003H
    IN A,(5AH)

; Issue the USART reset/mode sequence on the selected card's 11H/21H/31H/41H command port.
; The USART reset/mode sequence is sent to 11H, 21H, 31H, or 41H only when the matching port-5A
; connector identifier is present.

; -----------------------------------------------------------------------------
; PROGRAM SELECTED USART PORTS
; -----------------------------------------------------------------------------
;
; Runs the reset/mode command sequence on each possible USART base.
;
; The connector identifier word from port 5AH is rotated alongside command ports 11H, 21H, 31H,
; and 41H. Only the selected connector receives the USART reset, mode, and clock commands.
;
; This avoids assuming that the serial card is in slot zero while still allowing the common setup
; routine to initialize the selected slot.
;
; Entry:
;   Port-5A connector identifiers; C=first USART command port; D/H=commands.
;
; Exit:
;   The selected USART accepts the chosen BAUD/FORMAT configuration.
;
; Effects:
;   Writes command/status ports for the selected card.
; -----------------------------------------------------------------------------
SERIAL_PROGRAM_ALL_USARTS:
    LD L,A
    AND E
    JR NZ,LF2F6
    OUT (C),A
    OUT (C),A
    OUT (C),A
    OUT (C),D
    OUT (C),H

LF2F6:
    LD A,10H
    ADD A,C
    LD C,A
    LD A,L
    RRCA
    RRCA
    DJNZ SERIAL_PROGRAM_ALL_USARTS
    XOR A
    LD (SER_OK),A
    POP HL
    POP BC
    RET

; Wait for any active tone to end, check STOP-FLAG, and derive the USART port address from PORT03.

; -----------------------------------------------------------------------------
; SERIAL PORT PREPARATION
; -----------------------------------------------------------------------------
;
; Checks STOP and active sound, then derives the selected card's USART port address.
;
; The helper waits until an active tone ends, checks STOP-FLAG, moves the character into H, and
; converts the port-03 connector selection into one of 11H, 21H, 31H, or 41H. Carry indicates that
; the caller may proceed.
;
; Entry:
;   C=character to transmit and port-03 mirror selects the connector.
;
; Exit:
;   Carry=1 with H=character, C=USART command/status port, A=00; carry=0 on abort.
; -----------------------------------------------------------------------------
SER_PREPARE_PORT:
    CALL SER_CHECK_STOP
    RET NZ

LF30A:
    LD A,(SOUND_ACT)
    OR A
    JR NZ,SER_PREPARE_PORT
    LD H,C
    LD A,(PORT03_MIRROR)
    RRCA
    RRCA
    AND 30H
    ADD A,11H
    LD C,A
    XOR A
    CCF
    RET
    NOP

; Poll USART status b7/b0 until transmitter-ready; CTRL+ESC remains an abort path.

; -----------------------------------------------------------------------------
; WAIT FOR USART READY
; -----------------------------------------------------------------------------
;
; Waits for the selected USART to become ready while remaining abortable.
;
; The routine polls USART status bits b7 and b0 after STOP checks. It returns carry set with the
; character in H and the command/status port in C when the transmitter is ready; CTRL+ESC returns
; F5H instead of waiting forever.
; -----------------------------------------------------------------------------
SER_WAIT_READY:
    CALL LF30A
    RET NZ

; Transmit-ready requires status mask 81H. The loop calls the common STOP checker between polls,
; so a blocked serial output is cancellable.

; -----------------------------------------------------------------------------
; POLL USART TRANSMIT READY
; -----------------------------------------------------------------------------
;
; Waits for USART status bits 7 and 0 without losing CTRL+ESC cancellation.
;
; The status port is read and masked with 81H; only the 81H ready combination permits output.
; Otherwise SER_CHECK_STOP is called and the loop continues or returns F5H.
;
; The helper preserves the character in H and the command/status port in C for SER_CHOUT.
;
; Entry:
;   H=character; C=USART command/status port.
;
; Exit:
;   Carry set when ready; A=F5H on STOP.
;
; Effects:
;   Reads the selected USART status port.
; -----------------------------------------------------------------------------
SERIAL_TX_READY_LOOP:
    IN A,(C)
    AND 81H
    CP 81H
    CCF
    RET C
    CALL SER_CHECK_STOP
    JR Z,SERIAL_TX_READY_LOOP
    RET

; Common STOP check: A=00 when clear, F5H when CTRL+ESC has set STOP-FLAG.
; SER_CHECK_STOP maps a nonzero STOP-FLAG to F5H; zero means polling may continue.

; -----------------------------------------------------------------------------
; SERIAL STOP CHECK
; -----------------------------------------------------------------------------
;
; Converts STOP-FLAG into the serial abort status.
;
; A=00 is returned when 0B16H is clear. If CTRL+ESC has set STOP-FLAG, the helper returns A=F5H so
; both character and block serial operations can terminate consistently.
; -----------------------------------------------------------------------------
SER_CHECK_STOP:
    LD A,(STOP_FLAG)
    OR A
    RET Z
    LD A,F5H
    RET
    JP M,SER_CHIN

; SER-CHOUT enables transmission, waits for ready, and writes the character to the selected USART
; data port.

; -----------------------------------------------------------------------------
; SERIAL CHARACTER OUTPUT
; -----------------------------------------------------------------------------
;
; Sends one character through the selected USART.
;
; SER-CHOUT prepares the card port, reinitializes the divider if SER-OK is clear, issues the USART
; transmit-enable command, waits for transmitter-ready, and writes H to the data port. It returns
; A=00 on success or propagates F5H for CTRL+ESC.
;
; Entry:
;   C=character code.
;
; Exit:
;   A=00 on success or a serial/STOP error code.
;
; Effects:
;   Writes USART command and data ports; may reconfigure serial timing.
; -----------------------------------------------------------------------------
SER_CHOUT:
    CALL SER_WAIT_READY
    RET NC
    LD A,(SER_OK)
    OR A
    CALL NZ,SER_SET
    LD A,05H
    OUT (C),A

LF34B:
    CALL SER_CHECK_STOP
    RET NZ
    IN A,(C)
    RRCA
    JR NC,LF34B
    DEC C
    OUT (C),H
    XOR A
    RET

; SER-CHIN consumes an already received character when status b1 is set; otherwise it waits while
; watching CTRL+ESC.

; -----------------------------------------------------------------------------
; SERIAL CHARACTER INPUT
; -----------------------------------------------------------------------------
;
; Reads one character from the selected USART, waiting if necessary.
;
; The input path first consumes an already received character when USART status b1 is set.
; Otherwise it disables interrupts, enables receive/transmit operation, and polls both the USART
; and the CTRL+ESC keyboard row until a character arrives or the user aborts. It then examines
; parity, overrun, and framing bits, clears the USART error state, and returns the received byte
; with an appropriate status.
;
; Entry:
;   No data register input; C is repurposed for the selected USART port.
;
; Exit:
;   C=received byte, A=00 or a receive/STOP error.
;
; Effects:
;   May temporarily disable interrupts and writes USART reset/error-clear commands.
; -----------------------------------------------------------------------------
SER_CHIN:
    CALL LF30A
    RET NC
    LD A,(SER_OK)
    OR A
    CALL NZ,SER_SET
    IN A,(C)
    RRCA
    RRCA
    JR NC,SERIAL_RX_WAIT_KEYBOARD_ABORT
    DEC C
    IN A,(C)
    LD C,A
    XOR A
    RET

; Receive wait temporarily selects keyboard row 7 and watches port 58 bits 3-4 for CTRL+ESC while
; the USART is idle.

; -----------------------------------------------------------------------------
; WAIT SERIAL RECEIVE WITH CTRL+ESC
; -----------------------------------------------------------------------------
;
; Restricts the keyboard scan to the abort row while waiting for USART input.
;
; With interrupts disabled the routine selects keyboard row 7 through port 03 and sends the USART
; receive/transmit enable command. It polls port 58 bits 3-4 for CTRL+ESC while also polling USART
; receive-ready.
;
; A stop sets the keyboard hold flag and returns F5H; a received byte re-enters the normal
; status/error path.
;
; Entry:
;   Selected USART command/status port in C.
;
; Exit:
;   Receive wait completes with a byte or an abort status.
;
; Effects:
;   Temporarily changes keyboard row selection and interrupt state.
; -----------------------------------------------------------------------------
SERIAL_RX_WAIT_KEYBOARD_ABORT:
    DI
    LD A,(PORT03_MIRROR)
    AND F0H
    OR 07H
    OUT (03H),A
    LD A,25H
    OUT (C),A

LF37E:
    IN A,(58H)
    AND 18H
    JR NZ,SERIAL_RX_ERROR_MAP
    LD HL,KB_OLD_PIC+7
    SET 3,(HL)
    LD A,F5H
    EI
    RET

; On receive errors, issue the USART error-clear/transmit-enable command and return parity,
; overrun, or framing status.
; USART status mask 38H distinguishes receive faults. The routine clears the USART state before
; returning the byte and mapped error code.

; -----------------------------------------------------------------------------
; MAP USART RECEIVE ERRORS
; -----------------------------------------------------------------------------
;
; Clears USART error state and maps parity, overrun, or framing faults.
;
; After reading the data byte the status mask 38H is examined. The routine issues the
; error-clear/transmit-enable command, returns the byte in C, and selects distinct F4H, F2H, or
; F3H-style statuses.
;
; The mapping prevents a caller from confusing a valid zero byte with an error; A carries status
; independently of C.
;
; Entry:
;   USART status and data already read; C=selected command/status port.
;
; Exit:
;   C=received byte; A=00 or mapped receive error.
;
; Effects:
;   Writes USART command port and re-enables interrupts.
; -----------------------------------------------------------------------------
SERIAL_RX_ERROR_MAP:
    IN A,(C)
    RRCA
    RRCA
    JR NC,LF37E
    LD A,05H
    OUT (C),A
    IN A,(C)
    DEC C
    IN H,(C)
    EI
    AND 38H
    JR Z,LF3B5
    LD B,A
    INC C
    LD A,11H
    OUT (C),A
    LD A,F4H
    BIT 3,B
    JR NZ,LF3B5
    LD A,F2H
    BIT 4,B
    JR NZ,LF3B5
    LD A,F3H

LF3B5:
    LD C,H
    RET
    JP M,SER_BKIN

; SER-BKOUT delegates to the shared HI-MEM-checked block output helper.

; -----------------------------------------------------------------------------
; SERIAL BLOCK OUTPUT
; -----------------------------------------------------------------------------
;
; Sends a bounded memory block through SER-CHOUT.
;
; BC supplies the byte count and DE the source. The routine passes SER-CHOUT to the shared
; HI-MEM-checked block helper, so memory-limit and STOP statuses are handled identically to other
; OS block devices.
;
; Entry:
;   DE=source; BC=count.
;
; Exit:
;   A=00 or propagated error.
; -----------------------------------------------------------------------------
SER_BKOUT:
    LD HL,SER_CHOUT
    JP EXPANSION_BLOCK_OUTPUT

; SER-BKIN delegates to the shared HI-MEM-checked block input helper.

; -----------------------------------------------------------------------------
; SERIAL BLOCK INPUT
; -----------------------------------------------------------------------------
;
; Receives a bounded memory block through SER-CHIN.
;
; BC supplies the byte count and DE the destination. The routine uses the shared HI-MEM-checked
; block-input helper with SER-CHIN as its worker.
;
; Entry:
;   DE=destination; BC=count.
;
; Exit:
;   A=00 or propagated receive/memory/STOP error.
; -----------------------------------------------------------------------------
SER_BKIN:
    LD HL,SER_CHIN
    JP EXPANSION_BLOCK_INPUT

; Serial-line baud-rate divisor table.
; BAUD/PITCH table: low/high divisor bytes for the supported serial rates.
; Divisor words in physical EXTH are little-endian. BAUD=04H selects 0FAFH, the startup 1200-bit/s
; default under the 16-times USART clock.

; -----------------------------------------------------------------------------
; SERIAL BAUD DIVISOR TABLE
; -----------------------------------------------------------------------------
;
; Low/high divider words for BAUD values 00H through 08H.
;
; The nine little-endian words are 0C88H, 0D75H, 0EBAH, 0F5DH, 0FAFH, 0FD7H, 0FECH, 0FF6H, and
; 0FFBH.
;
; SER_SET indexes this table after clamping BAUD; the high byte is masked to the divider's low
; nibble before it is merged with the port-05 motor bits.
;
; Effects:
;   Read-only EXTH data used by SER_SET.
; -----------------------------------------------------------------------------
SERIAL_DIVISOR_TABLE:
    DB 88H, 0CH, 75H, 0DH, BAH, 0EH, 5DH, 0FH, AFH, 0FH, D7H, 0FH, ECH, 0FH, F6H, 0FH ; |..u...].........|
    DB FBH, 0FH                                                                       ; |..|

; =============================================================================
; CASSETTE FILE LAYER
; =============================================================================
; Entries from the D4 forwarders (CASSETTE_JUMP_TABLE). The sign flag gives
; the direction: M input (OPEN, CHIN, BKIN, close input), P output (CREATE,
; CHOUT, BKOUT, close output). Each entry returns through EXT_DEVICE_RETURN
; to D4 CAS_INT_NOP with A = 00H or an error code:
;   E6H protected file      E7H wrong file type or length   E8H VERIFY
;   E9H no file open        EAH sector or CRC               EBH already open
;   ECH end of file (or a pending error already reported)   F5H CTRL+ESC
;
; Files. The file type is 01H buffered (CAS_BUFFER non-zero) or 11H
; unbuffered. Both start with a header block that holds the length-prefixed
; name (at most 16 characters, upper-cased). A buffered file then has one
; data block per 256 bytes written, each with its own pilot; the last one
; ends with FFH. An unbuffered file has a single data block written and read
; in one call (BKOUT/BKIN, e.g. a machine-code program).
;
; Reading: OPEN reads headers (into CAS_TAPE_NAME, which is also the input
; buffer), printing "Searching", then "Found: name" for each other file and
; "Reading: name" for the one wanted. An empty name takes the first file.
; CAS_IN_COUNT counts the bytes left in the buffer; when it is used up the
; next block is read, unless the last one had the FFH end byte.
;
; Writing: CREATE puts the name in CAS_OUT_BUFFER as the header's data.
; CAS_OUT_TYPE is non-zero until the header has been written. CLOSE writes
; what is left in the buffer as the last block (end byte FFH).
;
; Checked in the emulator with a CAS tape mounted and channel 5 given back
; to the cassette (POKE 2821,5:POKE 2829,5; rtvc's host file card takes it
; otherwise): LOAD "xyz" prints Searching, "Found:   PONG.CAS" and keeps
; searching; LOAD "pong.cas" prints "Reading: PONG.CAS".
; -----------------------------------------------------------------------------
; EXT entries, one per D4 forwarder (CAS_OPEN_CREATE ... CAS_INIT there).
; -----------------------------------------------------------------------------

EXT_CAS_CHIN_OUT:
    CALL CAS_CHAR_DIRECTION             ; CHOUT (P) or CHIN (M)
    JR EXT_DEVICE_RETURN

EXT_CAS_BKIN_OUT:
    CALL CAS_BLOCK_DIRECTION            ; BKOUT (P) or BKIN (M)
    JR EXT_DEVICE_RETURN

EXT_CAS_OPEN_CREATE:
    CALL CAS_OPEN_DIRECTION             ; CREATE (P) or OPEN (M)
    JR EXT_DEVICE_RETURN

EXT_CAS_CLOSE:
    CALL CAS_OUTPUT_PARTIAL_FLUSH       ; close output (P) or input (M)
    JR EXT_DEVICE_RETURN

EXT_CAS_VERIFY:
    CALL CAS_VERIFY_DATA                ; VERIFY
    JR EXT_DEVICE_RETURN

EXT_CAS_INIT:
    CALL CAS_WORK_INIT                  ; reset the workspace

; Back to SYS: the gateway restores the page map and enters D4 CAS_INT_NOP,
; whose RET returns to the device dispatcher.

EXT_DEVICE_RETURN:
    LD HL,D9E7H                           ; SYS ROM routine CAS_INT_NOP, entered through the FFF0H gateway
    JP EXT_GATEWAY

; -----------------------------------------------------------------------------
; OPEN (M) / CREATE (P)
; -----------------------------------------------------------------------------
; CAS_OPEN_READ: DE -> name. Clears the input state, prints "Searching" and
; reads headers until the name matches (any name if it is empty). The
; header's name (as read) is copied to CAS_IN_NAME; exit DE -> it, A = 00H.
; A non-CTRL+ESC read error just goes on searching. A protected file cannot
; be opened while an output file is open (E6H).
; -----------------------------------------------------------------------------

CAS_OPEN_DIRECTION:
    JP P,CAS_CREATE_WRITE

CAS_OPEN_READ:
    CALL CAS_CHECK_IN_OPEN              ; an input file open?
    LD A,EBH                            ; already open
    RET NZ
    LD HL,CAS_IN_STATE                  ; clear 0BF3H-0D13H
    LD BC,0121H
    CALL ZERO_MEMORY
    LD HL,CAS_IN_NAME                   ; requested name, upper-cased
    CALL CAS_NORMALIZE_FILENAME
    CALL CAS_PRINT_CRLF
    LD HL,CAS_TEXT_SEARCHING            ; "Searching"
    CALL CAS_PRINT_TEXT
    CALL CAS_PRINT_CRLF

CAS_OPEN_RETRY_STATE:
    LD A,FFH                            ; want a header block
    LD (CAS_IN_PHASE),A
    LD HL,CAS_TAPE_NAME                 ; read it into the input buffer
    LD (CAS_IN_DEST),HL
    LD HL,0100H                         ; up to 256 bytes
    LD (CAS_IN_REMAIN),HL
    XOR A                               ; no error, protection, sector 0
    LD (CAS_IN_ERROR),A
    LD (CAS_IN_PROTECT),A
    LD (CAS_IN_SECTOR),A
    CALL CAS_READ_PHYSICAL_BLOCK        ; read a block
    JR C,CAS_OPEN_HEADER_READ           ; Cy: read
    LD A,(CAS_IN_ERROR)                 ; error: CTRL+ESC?
    CP F5H
    JR NZ,CAS_OPEN_RETRY_STATE          ; no: keep searching

CAS_OPEN_GIVE_UP:
    LD HL,0000H                         ; give up: CRC seed 0 ...
    LD (MUDDLE),HL
    LD HL,CAS_IN_STATE                  ; ... and no input file
    LD (HL),00H
    RET

CAS_OPEN_HEADER_READ:
    LD HL,CAS_TEXT_FOUND                ; HL' = "Found:"
    EXX
    LD HL,CAS_TAPE_NAME                 ; HL -> name read
    PUSH HL
    LD DE,CAS_IN_NAME                   ; DE -> name wanted
    LD A,(DE)                           ; empty: any file
    OR A
    JR Z,CAS_OPEN_NAME_MATCH
    LD B,A                              ; B = length + 1: compare length too
    INC B

CAS_OPEN_NAME_COMPARE:
    LD A,(DE)                           ; compare
    SUB (HL)
    JR NZ,CAS_OPEN_SHOW_NAME
    INC DE
    INC HL
    DJNZ CAS_OPEN_NAME_COMPARE

CAS_OPEN_NAME_MATCH:
    LD HL,CAS_TEXT_READING              ; match: HL' = "Reading:"
    EXX

CAS_OPEN_SHOW_NAME:
    EXX
    EX AF,AF'                           ; save Z (match)
    CALL CAS_PRINT_TEXT                 ; print "Found:" or "Reading:"
    POP HL
    PUSH HL
    LD A,(HL)                           ; the name read ...
    OR A
    CALL NZ,CAS_PRINT_TEXT              ; ... if any
    CALL CAS_PRINT_CRLF
    EX AF,AF'
    POP HL
    JR NZ,CAS_OPEN_RETRY_STATE          ; no match: next header
    LD A,(CAS_OUT_STATE)                ; writing a file too?
    OR A
    JR Z,CAS_OPEN_MATCH_FINALIZE
    LD HL,CAS_IN_PROTECT
    LD A,(HL)                           ; protected?
    OR A
    JR Z,CAS_OPEN_MATCH_FINALIZE
    XOR A                               ; no copying a protected file
    LD (HL),A
    LD A,E6H                            ; E6H: close the input again
    JP CAS_OPEN_GIVE_UP

; Matched: remember the type, copy the name, and point CAS_IN_PTR at the
; header bytes after the name (usually none).

CAS_OPEN_MATCH_FINALIZE:
    LD A,(CAS_IN_STATE)                 ; 01H buffered, 11H unbuffered
    SUB 11H                             ; CAS_BUFFER: F0H buffered, 00H not
    LD (CAS_BUFFER),A
    LD A,00H                            ; data blocks next
    LD (CAS_IN_PHASE),A
    LD HL,CAS_TAPE_NAME
    LD DE,CAS_IN_NAME                   ; copy the name read (at most 16) ...
    LD A,(HL)
    CP 11H
    JR C,CAS_OPEN_COPY_NAME
    LD A,10H

CAS_OPEN_COPY_NAME:
    INC A                               ; with its length byte
    LD C,A
    LD B,00H
    LDIR
    LD HL,CAS_TAPE_NAME                 ; skip the name in the buffer
    LD E,(HL)
    INC E
    LD D,00H
    ADD HL,DE
    LD (CAS_IN_PTR),HL                  ; next input byte
    LD HL,(CAS_IN_COUNT)                ; bytes after the name
    XOR A
    SBC HL,DE
    LD (CAS_IN_COUNT),HL
    LD DE,CAS_IN_NAME                   ; exit DE -> name
    JP CAS_SET_EOF_IF_EMPTY             ; set EOF if nothing is left

; -----------------------------------------------------------------------------
; CAS_CREATE_WRITE: DE -> name. Fails if an output file is open (EBH) or a
; protected file is being read (E6H). The type comes from CAS_BUFFER, the
; protection byte from PROTECT (which is then cleared). Exit DE -> the
; upper-cased name, A = 00H.
; -----------------------------------------------------------------------------

CAS_CREATE_WRITE:
    CALL CAS_CHECK_OUT_OPEN             ; an output file open?
    LD A,EBH                            ; already open
    RET NZ
    LD A,(CAS_IN_PROTECT)               ; reading a protected file?
    OR A
    LD A,E6H
    RET NZ
    LD HL,CAS_OUT_STATE                 ; clear 0D14H-0E33H
    LD BC,0120H
    CALL ZERO_MEMORY
    LD HL,CAS_OUT_NAME                  ; name, upper-cased
    CALL CAS_NORMALIZE_FILENAME
    LD A,(CAS_BUFFER)                   ; buffered?
    OR A
    LD A,01H                            ; 01H buffered
    JR NZ,CAS_CREATE_WRITE_STATE
    LD A,11H                            ; 11H unbuffered

CAS_CREATE_WRITE_STATE:
    LD (CAS_OUT_STATE),A                ; file type
    LD (CAS_OUT_TYPE),A                 ; non-zero: header not yet written
    LD HL,PROTECT                       ; PROTECT applies to this file only
    LD A,(HL)
    LD (HL),00H
    LD (CAS_OUT_PROTECT),A
    LD A,FFH                            ; header block first
    LD (CAS_OUT_PHASE),A
    LD HL,CAS_OUT_NAME                  ; the header's data: the name
    LD DE,CAS_OUT_BUFFER
    LD (CAS_OUT_SOURCE),DE
    LD C,(HL)                           ; C = length + 1
    INC C
    LD B,00H
    LD (CAS_OUT_COUNT),BC               ; bytes in the buffer
    LDIR
    LD (CAS_OUT_PTR),DE                 ; next free byte
    LD DE,CAS_OUT_NAME                  ; exit DE -> name
    XOR A
    RET

; CAS_NORMALIZE_FILENAME: copies the name at DE to HL, at most 16
; characters, a-z and the accented 90H-98H upper-cased (to A-Z and 80H-88H).

CAS_NORMALIZE_FILENAME:
    EX DE,HL
    LD A,(HL)                           ; length
    CP 11H                              ; more than 16?
    JR C,CAS_NAME_LENGTH
    LD A,10H                            ; keep 16

CAS_NAME_LENGTH:
    LD (DE),A
    OR A
    RET Z                               ; empty
    LD B,A

CAS_NAME_CHAR:
    INC HL
    INC DE
    LD A,(HL)
    CP 61H                              ; below "a"
    JR C,CAS_NAME_STORE
    CP 7BH                              ; a-z
    JR NC,CAS_NAME_ACCENTED
    AND DFH                             ; upper case
    JR CAS_NAME_STORE

CAS_NAME_ACCENTED:
    CP 90H                              ; accented lower case 90H-98H?
    JR C,CAS_NAME_STORE
    CP 99H
    JR NC,CAS_NAME_STORE
    SUB 10H                             ; 80H-88H

CAS_NAME_STORE:
    LD (DE),A
    DJNZ CAS_NAME_CHAR
    RET

; ZERO_MEMORY: BC bytes from HL.

ZERO_MEMORY:
    LD (HL),00H
    INC HL
    DEC BC
    LD A,B
    OR C
    JR NZ,ZERO_MEMORY
    RET

; -----------------------------------------------------------------------------
; CLOSE: output (P) writes the buffer as the last data block (end byte FFH;
; for a file that was never written to, the header), unless an error is
; pending; input (M) just forgets the file. Both reset the CRC seed MUDDLE.
; -----------------------------------------------------------------------------

CAS_OUTPUT_PARTIAL_FLUSH:
    JP M,CAS_CLOSE_INPUT                ; close input
    CALL CAS_CHECK_OUT_OPEN             ; an output file open?
    JR Z,CAS_CLOSE_OUTPUT_STATE         ; no: just clear
    LD HL,CAS_OUT_BUFFER                ; write the buffer
    LD (CAS_OUT_SOURCE),HL

CAS_WRITE_LAST_BLOCK:
    LD A,FFH                            ; last block of the file
    LD (CAS_OUT_LAST),A
    LD A,(CAS_OUT_ERROR)                ; an output error pending?
    OR A
    JR NZ,CAS_CLOSE_OUTPUT_STATE        ; yes: do not write
    CALL CAS_WRITE_PHYSICAL_BLOCK       ; the last block
    JR C,CAS_CLOSE_OUTPUT_STATE         ; Cy: written
    EX AF,AF'                           ; failed: keep the error
    CALL CAS_CLOSE_OUTPUT_STATE
    EX AF,AF'
    RET

CAS_CLOSE_OUTPUT_STATE:
    XOR A                               ; no output file
    LD (CAS_OUT_STATE),A
    LD (CAS_OUT_ERROR),A
    JR CAS_CLEAR_MUDDLE

CAS_CLOSE_INPUT:
    XOR A                               ; no input file
    LD (CAS_IN_STATE),A
    LD (CAS_IN_PROTECT),A               ; and no protection

CAS_CLEAR_MUDDLE:
    LD HL,0000H                         ; CRC seed 0
    LD (MUDDLE),HL
    RET

; -----------------------------------------------------------------------------
; CHOUT (P) / CHIN (M)
; -----------------------------------------------------------------------------
; CAS_CHIN: C = the next byte, A = 00H. Only a buffered file can be read by
; characters (else E7H at the end of the header). When the last byte of the
; final block is taken, CAS_EOF becomes FFH. A call after that returns the
; pending error (normally 00H) and leaves ECH for the next one.
; -----------------------------------------------------------------------------

CAS_CHAR_DIRECTION:
    JP P,CAS_CHOUT

CAS_CHIN:
    CALL CAS_CHECK_IN_OPEN              ; an input file?
    RET Z                               ; no: E9H
    CALL CAS_TAKE_IN_ERROR              ; an error waiting?
    RET NZ                              ; yes: return it

; CAS_BUFFERED_INPUT_NEXT: the same without the checks (BKIN and VERIFY use
; it per byte).

CAS_BUFFERED_INPUT_NEXT:
    LD BC,(CAS_IN_COUNT)                ; bytes left in the buffer
    LD A,B
    OR C
    JR Z,CAS_INPUT_REFILL               ; none: read the next block

CAS_TAKE_BYTE:
    LD HL,(CAS_IN_PTR)                  ; C = the byte
    LD C,(HL)
    INC HL
    LD (CAS_IN_PTR),HL
    LD HL,(CAS_IN_COUNT)                ; one fewer
    DEC HL
    LD (CAS_IN_COUNT),HL

CAS_SET_EOF_IF_EMPTY:
    LD A,H                              ; was it the last?
    OR L
    JR NZ,CAS_BYTE_DONE
    LD A,(CAS_IN_LAST)                  ; FFH if this was the final block
    LD (CAS_EOF),A                      ; EOF

CAS_BYTE_DONE:
    XOR A                               ; A = 00H
    RET

CAS_INPUT_REFILL:
    LD A,(CAS_IN_STATE)                 ; empty buffer:
    DEC A
    LD A,E7H                            ; unbuffered: E7H
    RET NZ
    LD HL,0100H                         ; a block is up to 256 bytes
    LD (CAS_IN_REMAIN),HL
    LD HL,CAS_TAPE_NAME                 ; into the input buffer
    LD (CAS_IN_DEST),HL
    LD (CAS_IN_PTR),HL

; CAS_INPUT_LOAD_NEXT_SECTOR: reads the next data block unless the last one
; ended the file. A buffered file continues with its first byte; an
; unbuffered one (BKIN) returns Cy. Errors are kept in CAS_IN_ERROR; ECH is
; left there and the input marked finished.

CAS_INPUT_LOAD_NEXT_SECTOR:
    LD A,(CAS_IN_LAST)                  ; the previous block ended the file?
    OR A
    LD A,ECH                            ; A = ECH
    CALL Z,CAS_READ_PHYSICAL_BLOCK      ; no: read the next block
    JR NC,CAS_INPUT_FAILED              ; failed or the end
    LD A,(CAS_IN_STATE)                 ; buffered?
    DEC A
    JR Z,CAS_TAKE_BYTE                  ; yes: take its first byte
    XOR A                               ; unbuffered: done
    SCF
    RET

CAS_INPUT_SET_ERROR:
    LD (CAS_IN_ERROR),A                 ; store an error (E8H from VERIFY)

CAS_INPUT_FAILED:
    LD HL,CAS_IN_ERROR                  ; return the stored error ...
    LD A,(HL)
    LD (HL),ECH                         ; ... and report ECH from now on

CAS_INPUT_FINISHED:
    LD HL,CAS_IN_LAST                   ; the input is finished:
    LD (HL),FFH
    LD HL,0000H                         ; nothing in the buffer
    LD (CAS_IN_COUNT),HL
    LD HL,CAS_EOF                       ; EOF
    LD (HL),FFH
    RET

; -----------------------------------------------------------------------------
; VERIFY: compares BC bytes at DE with the file. A buffered file is read
; byte by byte; an unbuffered one through the block reader with VERIFY set.
; A difference gives E8H (DE -> that byte, BC = bytes left) and ends the
; input.
; -----------------------------------------------------------------------------

CAS_VERIFY_DATA:
    CALL CAS_CHECK_IN_OPEN
    RET Z
    CALL CAS_TAKE_IN_ERROR
    RET NZ
    LD A,FFH                            ; compare, do not store
    LD (VERIFY),A
    LD A,(CAS_IN_STATE)                 ; buffered?
    DEC A
    JR NZ,CAS_BLOCK_INPUT_MODE          ; no: the block reader compares

CAS_VERIFY_COMPARE_LOOP:
    PUSH BC
    PUSH DE
    CALL CAS_BUFFERED_INPUT_NEXT        ; C = next byte from the file
    LD L,C
    POP DE
    POP BC
    OR A                                ; an error?
    RET NZ
    LD A,(DE)                           ; the same as memory?
    CP L
    LD A,E8H                            ; E8H
    JP NZ,CAS_INPUT_SET_ERROR           ; no: store it and end the input
    INC DE
    DEC BC
    LD A,B
    OR C
    JR NZ,CAS_VERIFY_COMPARE_LOOP       ; next byte
    RET

; -----------------------------------------------------------------------------
; BKOUT (P) / BKIN (M): BC bytes at DE.
; -----------------------------------------------------------------------------
; CAS_BKIN: a buffered file goes byte by byte (EXPANSION_BLOCK_INPUT with
; CAS_BUFFERED_INPUT_NEXT); an unbuffered one reads its data block straight
; to DE (E7H if it does not hold exactly BC bytes) and ends the input.
; -----------------------------------------------------------------------------

CAS_BLOCK_DIRECTION:
    JP P,CAS_BKOUT

CAS_BKIN:
    CALL CAS_CHECK_IN_OPEN
    RET Z
    CALL CAS_TAKE_IN_ERROR
    RET NZ
    LD A,(CAS_IN_STATE)
    DEC A

CAS_BLOCK_INPUT_MODE:
    LD HL,CAS_BUFFERED_INPUT_NEXT       ; per-byte routine for buffered files
    JP Z,EXPANSION_BLOCK_INPUT          ; buffered: byte by byte
    LD (CAS_IN_DEST),DE                 ; unbuffered: read to DE ...
    LD (CAS_IN_REMAIN),BC               ; ... BC bytes
    CALL CAS_INPUT_LOAD_NEXT_SECTOR     ; the data block
    JP CAS_INPUT_FINISHED               ; input finished

; CAS_CHOUT: C = the byte. The first byte of a buffered file writes the
; header block first. Every 256 bytes the buffer is written as a data block
; and the new byte starts the next one.

CAS_CHOUT:
    CALL CAS_CHECK_OUT_OPEN             ; an output file?
    RET Z                               ; no: E9H

CAS_CHOUT_BODY:
    LD A,(CAS_OUT_ERROR)                ; an error earlier?
    OR A
    LD A,ECH
    RET NZ                              ; yes: ECH
    LD A,C
    LD (CAS_OUT_CHAR),A                 ; kept over a block write
    LD HL,CAS_OUT_TYPE
    LD A,(HL)                           ; header written?
    OR A
    JR Z,CAS_BUFFERED_OUTPUT_APPEND     ; yes
    DEC (HL)                            ; 01H -> 00H: write the header now
    JP Z,CAS_OUTPUT_FULL_SECTOR

CAS_BUFFERED_OUTPUT_APPEND:
    LD DE,(CAS_OUT_COUNT)               ; bytes in the buffer
    LD HL,0100H
    OR A
    SBC HL,DE                           ; full?
    JP Z,CAS_OUTPUT_FULL_SECTOR         ; yes: write it first
    INC DE
    LD (CAS_OUT_COUNT),DE
    LD HL,(CAS_OUT_PTR)                 ; store the byte
    LD (HL),C
    INC HL
    LD (CAS_OUT_PTR),HL
    XOR A
    RET

; CAS_OUTPUT_FULL_SECTOR: writes the buffer as one block (the header while
; CAS_OUT_PHASE is FFH). On success the pending byte CAS_OUT_CHAR becomes
; the first byte of the empty buffer and Cy is returned. On CTRL+ESC the
; error byte (F5H) is decremented: any non-zero value blocks more output.

CAS_OUTPUT_FULL_SECTOR:
    LD HL,CAS_OUT_BUFFER
    LD (CAS_OUT_SOURCE),HL
    CALL CAS_WRITE_PHYSICAL_BLOCK       ; write the block
    JR C,CAS_OUT_NEW_BUFFER             ; Cy: written

CAS_OUT_WRITE_FAILED:
    LD HL,CAS_OUT_ERROR                 ; failed
    DEC (HL)
    RET

CAS_OUT_NEW_BUFFER:
    LD HL,0001H                         ; one byte in the buffer:
    LD (CAS_OUT_COUNT),HL
    LD A,(CAS_OUT_CHAR)                 ; the pending one
    LD HL,CAS_OUT_BUFFER
    LD (HL),A
    INC HL
    LD (CAS_OUT_PTR),HL
    XOR A                               ; A = 00H, Cy
    SCF
    RET

; CAS_BKOUT: a buffered file goes byte by byte (EXPANSION_BLOCK_OUTPUT with
; the CHOUT body); an unbuffered one writes the header if needed, then BC
; bytes from DE as its single data block, the last of the file.

CAS_BKOUT:
    CALL CAS_CHECK_OUT_OPEN
    RET Z
    LD A,(CAS_OUT_STATE)                ; buffered?
    DEC A
    LD HL,CAS_CHOUT_BODY                ; per-byte routine (CHOUT without the check)
    JP Z,EXPANSION_BLOCK_OUTPUT         ; buffered: byte by byte
    LD A,(CAS_OUT_ERROR)                ; an error earlier?
    OR A
    LD A,ECH
    RET NZ
    PUSH BC
    PUSH DE
    LD HL,CAS_OUT_TYPE                  ; header still to write?
    LD A,(HL)
    LD (HL),00H                         ; not after this
    OR A
    SCF                                 ; Cy if not needed
    CALL NZ,CAS_OUTPUT_FULL_SECTOR      ; write the header
    POP DE
    POP BC
    JR NC,CAS_OUT_WRITE_FAILED          ; failed
    LD (CAS_OUT_COUNT),BC               ; the data block: BC bytes ...
    LD (CAS_OUT_SOURCE),DE              ; ... from DE
    JP CAS_WRITE_LAST_BLOCK             ; write it as the last block

; -----------------------------------------------------------------------------
; CASSETTE MOTOR CONTROL
; -----------------------------------------------------------------------------
; Port 05H bit 6 drives the left recorder's motor, bit 7 the right one. REMRED
; picks which recorder reads and which writes:
;
;   REMRED   read    write
;   00H      left    right
;   40H      right   right
;   80H      left    left       (the default set by CAS_WORK_INIT)
;   C0H      right   left
;
; Entry:   A = 00H for the reading recorder, anything else for the writing
;          one; D = 00H to start the motor, anything else to stop it.
; Exit:    PORT05_MIRROR and port 05H updated; interrupts enabled.
; -----------------------------------------------------------------------------
CAS_MOTOR_CONTROL:
    LD L,40H                            ; read: bit 6
    OR A
    JR Z,CAS_MOTOR_SELECT_BITS
    ADD HL,HL                           ; write: L = 80H, bit 7

CAS_MOTOR_SELECT_BITS:
    LD A,(REMRED)
    AND L                               ; REMRED bit set: use the other motor
    JR Z,CAS_MOTOR_SET
    LD A,C0H
    XOR L
    LD L,A

CAS_MOTOR_SET:
    DI
    LD A,(PORT05_MIRROR)
    OR L                                ; motor on ...
    INC D
    DEC D
    JR Z,CAS_MOTOR_WRITE
    XOR L                               ; ... or off

CAS_MOTOR_WRITE:
    OUT (05H),A
    LD (PORT05_MIRROR),A
    EI
    RET

; -----------------------------------------------------------------------------
; STOP BOTH CASSETTE MOTORS
; -----------------------------------------------------------------------------
; Exit:    bits 7-6 of PORT05_MIRROR and port 05H clear; interrupts enabled.
; -----------------------------------------------------------------------------
CAS_STOP_MOTORS:
    DI
    LD A,(PORT05_MIRROR)
    AND 3FH                             ; both motors off
    JR CAS_MOTOR_WRITE

; -----------------------------------------------------------------------------
; CASSETTE WORKSPACE INITIALIZATION
; -----------------------------------------------------------------------------
; Clears the cassette work area 0BF0H-0E34H (both file states, names, buffers
; and counters), PROTECT, CAS_EOF and MUDDLE, sets REMRED to 80H (one recorder
; on the left motor for both directions) and stops both motors. CAS_INIT calls
; it at reset.
; -----------------------------------------------------------------------------
CAS_WORK_INIT:
    XOR A
    LD HL,CAS_BORDER_SAVE               ; 0BF0H ...
    LD DE,VERIFY
    LD BC,0244H                         ; ... through 0E34H
    LD (HL),A
    LDIR
    LD (PROTECT),A
    LD (CAS_EOF),A
    LD HL,0000H
    LD (MUDDLE),HL                      ; CRC seed 0000H
    LD A,80H
    LD (REMRED),A                       ; left recorder reads and writes
    LD A,(PORT05_MIRROR)
    AND 3FH                             ; motors off
    LD (PORT05_MIRROR),A
    OUT (05H),A
    RET

; -----------------------------------------------------------------------------
; CASSETTE STATUS TEXT
; -----------------------------------------------------------------------------
; CAS_PRINT_TEXT prints the counted string at HL through the editor (RST 30H
; 21H). CAS_PRINT_CRLF prints a new line. OPEN prints "Searching", "Found:"
; and "Reading:" (the strings follow the code).
;
; Entry:   HL -> length byte, then text.
; -----------------------------------------------------------------------------
CAS_PRINT_TEXT:
    LD B,(HL)                           ; B = length

CAS_PRINT_NEXT:
    INC HL
    PUSH BC
    PUSH HL
    LD C,(HL)
    RST 30H
    DB 21H                                ; RST 30H fn 21H: editor 1 -> ED_CHIN_OUT
    POP HL
    POP BC
    DJNZ CAS_PRINT_NEXT
    RET

CAS_PRINT_CRLF:
    LD HL,CAS_TEXT_CRLF
    JR CAS_PRINT_TEXT

CAS_TEXT_CRLF:
    DB 02H, 0DH, 0AH
CAS_TEXT_READING:
    DB 09H, "Reading: "
CAS_TEXT_SEARCHING:
    DB 09H, "Searching"
CAS_TEXT_FOUND:
    DB 09H, "Found:   "

; Is an input (CAS_CHECK_IN_OPEN) or output (CAS_CHECK_OUT_OPEN) file open?
; Z: no, with A = E9H, the "file not open" error. The input check also clears
; VERIFY.

CAS_CHECK_IN_OPEN:
    XOR A
    LD (VERIFY),A
    LD A,(CAS_IN_STATE)
    JR CAS_CHECK_OPEN

CAS_CHECK_OUT_OPEN:
    LD A,(CAS_OUT_STATE)

CAS_CHECK_OPEN:
    OR A
    LD A,E9H
    RET

; Report a pending input error once: A = 00H and Z if there is none;
; otherwise A = the error, NZ, and ECH is left in CAS_IN_ERROR.

CAS_TAKE_IN_ERROR:
    LD HL,CAS_IN_ERROR
    LD A,(HL)
    OR A
    RET Z
    LD (HL),ECH
    RET

; =============================================================================
; CASSETTE RECORDING FORMAT
; =============================================================================
; A recording is a header block and a data block. Each block is:
;
;   pilot     10240 periods (header) or 5120 periods (data block)
;   sync      one long period
;   00H       not checked by the reader
;   6AH       block marker
;   type      FFH header block, 00H data block (CAS_IN_PHASE / CAS_OUT_PHASE)
;   file type 01H buffered, 11H unbuffered (CAS_IN_STATE / CAS_OUT_STATE)
;   protect   copy-protection byte
;   count     number of sectors
;   then per sector:
;     number  0, 1, 2, ...
;     length  bytes in this sector, 00H = 256
;     data
;     end     00H, except in a block's last sector: CAS_OUT_LAST there,
;             which is FFH when the file is closed
;     CRC     two bytes, low first
;   trailer   5 periods
;
; Bytes go least significant bit first, one full period per bit. The CRC is
; CRC-16 with polynomial 1021H (x^16 + x^12 + x^5 + 1), restarted at MUDDLE
; for every sector. It covers everything from 6AH, or from the sector number
; in later sectors, through the end byte.
;
; Timing. When writing, every half period ends with a sound-timer interrupt.
; With the divider's high nibble at FH, the low byte written to port 04H sets
; the half-period length (CAS_TIMING_CONSTANTS): pilot D6H, 1 bit DEH (shorter), 0 bit CEH
; (longer), sync BCH (longest). The reader does not use fixed thresholds: it
; measures the pilot and calls a bit 1 when its period is shorter than the
; pilot average, 0 when it is longer. For reference, rtvc-cas2wav generates
; half periods of 638 (pilot), 567 (1), 779 (0) and 1205 (sync) CPU clocks.
;
; During a transfer the border flashes between 88H and A0H on every period
; (CAS_BORDER_SAVE holds the current colour, 00H = no flashing), the frame
; interrupt is off, and IRQ_VECTOR is a RET so EI; HALT simply waits for the
; next timer tick. CTRL+ESC is polled through keyboard row 7 and aborts with
; error F5H.
;
; Error codes: E7H data does not fit the expected length, E8H VERIFY found a
; difference, EAH sector number or CRC wrong, F5H CTRL+ESC.
; =============================================================================

; -----------------------------------------------------------------------------
; READ PHYSICAL CASSETTE BLOCK
; -----------------------------------------------------------------------------
; Waits for a block whose type matches CAS_IN_PHASE and reads it. While the
; header is wanted (CAS_IN_PHASE = FFH) data blocks are skipped; while a data
; block is wanted, a header is an error.
;
; Each data byte is stored at CAS_IN_DEST; for an unbuffered file (file type
; other than 01H) with VERIFY set it is compared instead. CAS_IN_REMAIN counts
; the bytes still expected.
;
; Entry:   CAS_IN_PHASE, CAS_IN_DEST, CAS_IN_REMAIN, CAS_IN_SECTOR, MUDDLE, VERIFY.
; Exit:    Z, A = 00H: block read; CAS_IN_HEADER, CAS_IN_STATE,
;          CAS_IN_PROTECT, CAS_IN_LAST, CAS_IN_COUNT, CAS_IN_DEST,
;          CAS_IN_SECTOR and CAS_IN_REMAIN updated.
;          NZ, A = error code, also stored in CAS_IN_ERROR.
; -----------------------------------------------------------------------------
CAS_READ_PHYSICAL_BLOCK:
    LD (CAS_SP_SAVE),SP                 ; error exits restore SP from here
    XOR A                               ; A = 00H: the reading recorder
    LD D,A                              ; D = 00H: motor on
    CALL CAS_MOTOR_CONTROL
    CALL CAS_ENABLE_TAPE_INTERRUPT

; Find a steady pilot: average 32 periods, then demand 1024 periods within
; 2 counts of that average.

CAS_READ_PILOT_CALIBRATION:
    XOR A
    LD (CAS_BORDER_SAVE),A              ; no border flashing yet
    EXX
    LD HL,0000H                         ; HL':B' = 24-bit sum of 1024 periods
    LD B,00H
    EXX
    LD A,DCH
    OUT (04H),A                         ; timer for full-period measurement
    LD C,00H                            ; time from falling edges
    CALL CAS_READ_BIT_TRANSITIONS       ; align to an edge
    LD HL,0000H
    LD B,20H                            ; 32 periods
    LD D,H

CAS_PILOT_SUM32:
    CALL CAS_READ_BIT                   ; E = period count
    ADD HL,DE
    DJNZ CAS_PILOT_SUM32
    ADD HL,HL                           ; H = sum / 32, rounded
    ADD HL,HL
    ADD HL,HL
    LD A,H
    RL L
    ADC A,B
    LD D,A                              ; D = average period
    LD HL,0400H                         ; 1024 more periods

CAS_PILOT_STEADY:
    CALL CAS_READ_BIT
    EXX
    ADD A,B                             ; add to the 24-bit sum
    LD B,A
    JR NC,CAS_PILOT_NO_CARRY
    INC HL

CAS_PILOT_NO_CARRY:
    EXX
    LD A,E
    SUB D
    JR NC,CAS_PILOT_ABS
    NEG

CAS_PILOT_ABS:
    CP 03H                              ; 3 or more away from the average:
    JR NC,CAS_READ_PILOT_CALIBRATION    ; not a pilot, start again
    DEC HL
    LD A,H
    OR L
    JR NZ,CAS_PILOT_STEADY
    EXX
    ADD HL,HL                           ; average of the 1024: sum / 1024,
    ADD HL,HL                           ; rounded

CAS_PILOT_AVERAGE:
    ADD HL,HL
    ADD HL,HL
    ADD HL,HL
    ADD HL,HL
    LD A,H
    RL L
    ADC A,00H
    EXX
    PUSH AF                             ; the bit threshold, popped into D below
    LD A,88H
    LD (CAS_BORDER_SAVE),A              ; pilot found: start flashing

; Measure the two half periods of the pilot separately (128 of each).

    LD A,E8H
    OUT (04H),A                         ; timer for half-period measurement
    CALL CAS_READ_BIT_TRANSITIONS
    LD HL,0000H
    PUSH HL                             ; second accumulator on the stack
    LD B,H                              ; 256 half periods
    LD D,H

CAS_PILOT_HALVES:
    EX (SP),HL                          ; alternate between the accumulators
    CALL CAS_READ_HALF_BIT
    ADD HL,DE                           ; add 2 * count
    ADD HL,DE
    DJNZ CAS_PILOT_HALVES
    LD A,H                              ; averages, rounded
    RL L
    ADC A,B
    LD D,A
    POP HL
    LD A,H
    RL L
    ADC A,B
    LD H,A                              ; H, L = the two half-period averages
    LD L,D
    POP DE                              ; D = bit threshold
    CALL CAS_READ_HALF_BIT

; Look for the sync: a half period at least 4 counts longer than the pilot's.
; A half period more than 2 counts shorter means noise: start again.

CAS_SYNC_SEARCH:
    LD A,L                              ; the other half's average
    LD L,H
    LD H,A
    CALL CAS_READ_HALF_BIT
    SUB H
    JR NC,CAS_READ_SYNC_MARKER          ; as long as the pilot or longer
    ADD A,02H
    JR C,CAS_SYNC_SEARCH                ; up to 2 shorter: still pilot
    JP CAS_READ_PILOT_CALIBRATION

CAS_READ_SYNC_MARKER:
    CP 04H
    JR C,CAS_SYNC_SEARCH                ; less than 4 longer: still pilot
    LD A,DCH
    OUT (04H),A                         ; full-period timing for the data
    CALL CAS_READ_HALF_BIT              ; second half of the sync period
    LD IY,0000H                         ; IY = bytes stored
    LD IX,(CAS_IN_DEST)                 ; IX -> destination
    CALL CAS_READ_BYTE                  ; the 00H byte (not checked)
    EXX
    LD HL,(MUDDLE)                      ; HL' = CRC
    LD DE,(CAS_IN_REMAIN)               ; DE' = bytes still expected
    EXX
    CALL CAS_READ_BYTE
    CP 6AH                              ; block marker?
    JP NZ,CAS_READ_PILOT_CALIBRATION
    CALL CAS_READ_BYTE                  ; block type
    LD HL,CAS_IN_PHASE
    CP (HL)
    JR Z,CAS_READ_BLOCK_HEAD            ; the type we want
    LD A,(HL)
    CP FFH                              ; want a header, found data:
    JP Z,CAS_READ_PILOT_CALIBRATION     ; skip it
    JP CAS_READ_FAILURE_MAP             ; want data, found a header: EAH

CAS_READ_BLOCK_HEAD:
    LD (CAS_IN_HEADER),A
    CALL CAS_READ_BYTE
    LD (CAS_IN_STATE),A                 ; file type
    CALL CAS_READ_BYTE
    LD (CAS_IN_PROTECT),A
    CALL CAS_READ_BYTE
    LD B,A                              ; B = sectors in the block
    PUSH BC
    JR CAS_READ_SECTOR_HEAD

CAS_READ_NEXT_SECTOR:
    PUSH BC
    EXX
    LD HL,(MUDDLE)                      ; restart the CRC
    EXX

CAS_READ_SECTOR_HEAD:
    CALL CAS_READ_BYTE
    LD HL,CAS_IN_SECTOR
    CP (HL)                             ; the sector number we expect?
    JP NZ,CAS_READ_FAILURE_MAP          ; no: EAH
    CALL CAS_READ_BYTE
    LD B,A                              ; B = bytes in this sector (0 = 256)

CAS_READ_SECTOR_LOOP:
    CALL CAS_READ_BYTE
    EX AF,AF'
    EXX
    LD A,D
    OR E                                ; more bytes than expected?
    DEC DE
    EXX
    JP Z,CAS_READ_LENGTH_ERROR
    LD A,(CAS_IN_STATE)
    DEC A                               ; buffered file: always store
    JR Z,CAS_READ_STORE
    LD A,(VERIFY)
    OR A
    JR Z,CAS_READ_STORE
    EX AF,AF'                           ; VERIFY: compare
    CP (IX+00H)
    JR Z,CAS_READ_STORED
    JP CAS_READ_VERIFY_ERROR

CAS_READ_STORE:
    EX AF,AF'
    LD (IX+00H),A

CAS_READ_STORED:
    INC IX
    INC IY
    DJNZ CAS_READ_SECTOR_LOOP
    CALL CAS_READ_BYTE
    LD (CAS_IN_LAST),A                  ; end byte: FFH on the last sector
    EXX
    PUSH HL                             ; the CRC computed so far
    EXX
    CALL CAS_READ_BYTE                  ; received CRC, low byte
    CP A                                ; clear Cy for the SBC
    EX AF,AF'
    POP HL
    LD B,H
    CALL CAS_READ_BYTE                  ; high byte
    LD C,L                              ; BC = computed CRC
    LD H,A
    EX AF,AF'
    LD L,A                              ; HL = received CRC
    SBC HL,BC
    POP BC                              ; B = sectors left
    JR NZ,CAS_READ_FAILURE_MAP          ; CRC wrong: EAH
    LD (CAS_IN_COUNT),IY
    LD (CAS_IN_DEST),IX
    LD HL,CAS_IN_SECTOR
    INC (HL)                            ; next sector number
    EXX
    LD (CAS_IN_REMAIN),DE
    EXX
    DJNZ CAS_READ_NEXT_SECTOR

; Block complete. For the data block of an unbuffered file, exactly the
; expected number of bytes must have arrived.

    LD A,(CAS_IN_STATE)
    DEC A
    JR Z,CAS_READ_DONE                  ; buffered file
    LD A,(CAS_IN_PHASE)
    CP FFH
    JR Z,CAS_READ_DONE                  ; header block
    EXX
    LD A,D
    OR E
    JR NZ,CAS_READ_LENGTH_ERROR         ; bytes missing: E7H/E8H

CAS_READ_DONE:
    JP CAS_RESTORE_INTERRUPTS           ; returns Z, A = 00H

; CTRL+ESC while writing (CAS_ABORT_WRITE) or reading (CAS_ABORT_READ).

CAS_ABORT_WRITE:
    LD A,F5H
    LD (CAS_OUT_ERROR),A
    JR CAS_ABORT

CAS_ABORT_READ:
    LD A,F5H
    LD (CAS_IN_ERROR),A

CAS_ABORT:
    LD HL,KB_OLD_PIC+7                  ; mark ESC (row 7, column 3) as already
    SET 3,(HL)                          ; seen so the keyboard does not report it
    LD B,00H

CAS_ABORT_DELAY:
    DJNZ CAS_ABORT_DELAY
    JR CAS_READ_EXIT

CAS_READ_FAILURE_MAP:
    LD A,EAH                            ; EAH: sector number or CRC wrong
    JR CAS_READ_SET_ERROR

CAS_READ_LENGTH_ERROR:
    LD A,(VERIFY)
    OR A
    LD A,E7H                            ; E7H: wrong length (E8H when verifying)
    JR Z,CAS_READ_SET_ERROR

CAS_READ_VERIFY_ERROR:
    LD A,E8H                            ; E8H: VERIFY found a difference

CAS_READ_SET_ERROR:
    LD (CAS_IN_ERROR),A

CAS_READ_EXIT:
    PUSH AF
    CALL CAS_RESTORE_INTERRUPTS
    POP AF
    OR A                                ; NZ
    LD SP,(CAS_SP_SAVE)                 ; unwind to the caller of the block
    RET                                 ; read or write routine

; Read one byte, least significant bit first. A period shorter than the pilot
; average D is a 1. Each bit also goes through the CRC.

CAS_READ_BYTE:
    LD H,80H                            ; the marker bit shifts out after 8 bits

CAS_READ_BYTE_BITS:
    CALL CAS_READ_BIT
    CP D                                ; Cy = shorter than the pilot = 1
    PUSH AF
    SBC A,A                             ; NZ for 1
    CALL CAS_CRC_UPDATE
    POP AF
    RR H                                ; shift the bit in from the top
    JR NC,CAS_READ_BYTE_BITS
    LD A,H
    RET

; Time one half period: from now until the input level changes.
; Exit: A = E = count; C = the level after the edge.

CAS_READ_HALF_BIT:
    IN A,(59H)
    AND 20H
    XOR 20H
    LD C,A                              ; C = the level we are waiting for
    LD E,00H
    EI
    HALT                                ; wait for the timer tick
    JR CAS_WAIT_LEVEL_CHANGE

; Time one full period, aligned to the edge type in C.
; Exit: A = E = count.

CAS_READ_BIT:
    LD E,00H
    EI
    HALT                                ; wait for the timer tick

; The count E only covers the time after the timer tick, so small counts
; distinguish the periods. Every 256 counts CTRL+ESC is checked.

CAS_READ_BIT_TRANSITIONS:
    INC E
    CALL Z,CAS_CHECK_STOP
    IN A,(59H)
    XOR C
    AND 20H
    JR Z,CAS_READ_BIT_TRANSITIONS       ; wait for the level to leave C ...

CAS_WAIT_LEVEL_CHANGE:
    INC E
    CALL Z,CAS_CHECK_STOP
    IN A,(59H)
    XOR C
    AND 20H
    JR NZ,CAS_WAIT_LEVEL_CHANGE         ; ... and to come back to C
    IN A,(5BH)                          ; restart the timer at the edge
    OUT (07H),A                         ; clear the timer interrupt

; Flash the border between 88H and A0H while CAS_BORDER_SAVE is not 00H.

CAS_BORDER_FLASH:
    LD A,(CAS_BORDER_SAVE)
    OR A
    JR Z,CAS_CHECK_STOP
    CP 88H
    LD A,A0H
    JR Z,CAS_BORDER_SET
    LD A,88H

CAS_BORDER_SET:
    LD (CAS_BORDER_SAVE),A
    OUT (00H),A

; Abort on CTRL+ESC. Keyboard row 7 is selected by CAS_ENABLE_TAPE_INTERRUPT.
; The writer reaches this through CAS_BORDER_FLASH too; a CTRL+ESC caught here
; while writing is recorded as an input error.
; Exit: A = E.

CAS_CHECK_STOP:
    IN A,(58H)
    AND 18H                             ; ESC (bit 3) and CTRL (bit 4), 0 = down
    JP Z,CAS_ABORT_READ
    LD A,E
    RET

; -----------------------------------------------------------------------------
; WRITE PHYSICAL CASSETTE BLOCK
; -----------------------------------------------------------------------------
; Starts the writing recorder, waits about one second for the tape to reach
; speed, and writes one block in the format described above: a header block
; while CAS_OUT_PHASE is FFH, otherwise a data block. CAS_OUT_COUNT bytes
; are written from CAS_OUT_SOURCE, 256 per sector. The end byte of the last
; sector is CAS_OUT_LAST (FFH when the file is being closed).
;
; Entry:   CAS_OUT_PHASE, CAS_OUT_STATE, CAS_OUT_PROTECT, CAS_OUT_COUNT,
;          CAS_OUT_SOURCE, CAS_OUT_SECTOR, CAS_OUT_LAST, MUDDLE.
; Exit:    Z: written; CAS_OUT_COUNT = 0, CAS_OUT_SOURCE advanced,
;          CAS_OUT_SECTOR = next number, CAS_OUT_PHASE = 00H (data next).
;          NZ, A = F5H after CTRL+ESC.
; -----------------------------------------------------------------------------
CAS_WRITE_PHYSICAL_BLOCK:
    LD (CAS_SP_SAVE),SP
    XOR A
    LD D,A                              ; D = 00H: motor on
    DEC A                               ; A = FFH: the writing recorder
    CALL CAS_MOTOR_CONTROL
    LD BC,0000H                         ; 65536 x 45 clocks: about 0.94 s

CAS_WRITE_HEADER_PREAMBLE:
    EX (SP),HL                          ; (padding; done an even number of times)
    DEC BC
    LD A,B
    OR C
    JR NZ,CAS_WRITE_HEADER_PREAMBLE
    CALL CAS_ENABLE_TAPE_INTERRUPT
    LD A,88H
    LD (CAS_BORDER_SAVE),A              ; flash the border
    LD BC,0014H                         ; data block: 20 x 256 pilot periods
    LD A,(CAS_OUT_PHASE)
    OR A
    JR Z,CAS_WRITE_PILOT
    LD BC,0028H                         ; header: 40 x 256

CAS_WRITE_PILOT:
    CALL CAS_WRITE_PERIODS
    CALL CAS_WRITE_SYNC_HALF            ; one sync period
    CALL CAS_WRITE_SYNC_HALF
    CALL CAS_WRITE_BYTE                 ; C = 00H here: the unchecked 00H byte
    LD HL,(MUDDLE)
    EXX                                 ; HL' = CRC from here on
    LD C,6AH
    CALL CAS_WRITE_BYTE                 ; block marker
    LD IY,(CAS_OUT_SOURCE)              ; IY -> data
    LD A,(CAS_OUT_PHASE)
    LD C,A
    CALL CAS_WRITE_BYTE                 ; block type
    LD A,(CAS_OUT_STATE)
    LD C,A
    CALL CAS_WRITE_BYTE                 ; file type
    LD A,(CAS_OUT_PROTECT)
    LD C,A
    CALL CAS_WRITE_BYTE                 ; protection
    LD HL,(CAS_OUT_COUNT)               ; HL = bytes to write
    LD C,H                              ; sectors = bytes / 256, rounded up
    LD A,L
    OR A
    JR Z,CAS_WRITE_SECTOR_LOOP
    INC C

CAS_WRITE_SECTOR_LOOP:
    CALL CAS_WRITE_BYTE                 ; sector count
    JR CAS_WRITE_SECTOR

CAS_WRITE_NEXT_SECTOR:
    EXX
    LD HL,(MUDDLE)                      ; restart the CRC
    EXX

CAS_WRITE_SECTOR:
    LD A,(CAS_OUT_SECTOR)
    LD C,A
    CALL CAS_WRITE_BYTE                 ; sector number
    LD A,H                              ; D = bytes in this sector:
    OR A                                ; the rest if under 256,
    LD D,L
    JR Z,CAS_WRITE_SECTOR_LEN
    XOR A                               ; else 00H = 256
    LD D,A

CAS_WRITE_SECTOR_LEN:
    LD C,D
    CALL CAS_WRITE_BYTE                 ; sector length

CAS_WRITE_DATA:
    LD C,(IY+00H)
    INC IY
    DEC HL
    CALL CAS_WRITE_BYTE
    DEC D
    JR NZ,CAS_WRITE_DATA
    LD A,H
    OR L
    LD A,(CAS_OUT_LAST)                 ; last sector: CAS_OUT_LAST
    JR Z,CAS_WRITE_TRAILER
    XOR A                               ; otherwise 00H

CAS_WRITE_TRAILER:
    LD C,A
    CALL CAS_WRITE_BYTE                 ; end byte
    EX DE,HL
    EXX
    LD C,L
    CALL CAS_WRITE_BYTE                 ; CRC, low byte first
    LD C,H
    CALL CAS_WRITE_BYTE
    EXX
    EX DE,HL
    LD (CAS_OUT_COUNT),HL
    LD (CAS_OUT_SOURCE),IY
    LD A,(CAS_OUT_SECTOR)
    INC A
    LD (CAS_OUT_SECTOR),A
    LD A,H
    OR L
    JR NZ,CAS_WRITE_NEXT_SECTOR
    LD BC,0501H                         ; trailer: 5 periods
    CALL CAS_WRITE_PERIODS
    EI
    HALT                                ; let the last half period finish
    XOR A
    LD (CAS_OUT_PHASE),A                ; the next block is a data block
    JP CAS_RESTORE_INTERRUPTS           ; returns Z

; Write C x 256 pilot periods when B = 0, or B periods when C = 1.

CAS_WRITE_PERIODS:
    CALL CAS_SET_TIMING
    CALL CAS_SET_TIMING
    DJNZ CAS_WRITE_PERIODS
    DEC C
    JR NZ,CAS_WRITE_PERIODS
    RET

; Write byte C, least significant bit first, one full period per bit.

CAS_WRITE_BYTE:
    LD B,08H

CAS_WRITE_BYTE_BITS:
    RRC C                               ; bit 7 = the next bit
    CALL CAS_SET_BIT_TIMING             ; first half
    BIT 7,C                             ; NZ for 1
    CALL CAS_CRC_UPDATE
    CALL CAS_SET_BIT_TIMING             ; second half
    DJNZ CAS_WRITE_BYTE_BITS
    RET

; One half period for bit 7 of C.

CAS_SET_BIT_TIMING:
CAS_WRITE_BIT_TIMING:
    BIT 7,C
    JR Z,CAS_HALF_ZERO
    LD A,(CAS_TIMING_CONSTANTS+1)       ; 1 bit
    JR CAS_WRITE_HALF

CAS_HALF_ZERO:
    LD A,(CAS_TIMING_CONSTANTS+2)       ; 0 bit
    JR CAS_WRITE_HALF

CAS_SET_TIMING:
    LD A,(CAS_TIMING_CONSTANTS)         ; pilot
    JR CAS_WRITE_HALF

CAS_WRITE_SYNC_HALF:
    LD A,(CAS_TIMING_CONSTANTS+3)       ; sync

; Wait for the timer tick that ends the current half period, toggle the
; output, then start the next half period with timer value A.

CAS_WRITE_HALF:
    EX AF,AF'
    IN A,(58H)
    AND 18H                             ; CTRL+ESC?
    JP Z,CAS_ABORT_WRITE
    EI
    HALT                                ; wait for the timer tick
    OUT (50H),A                         ; toggle the cassette output
    EX AF,AF'
    OUT (04H),A                         ; next half-period length
    IN A,(5BH)                          ; restart the timer
    OUT (07H),A                         ; clear the timer interrupt
    CALL CAS_BORDER_FLASH
    RET

; -----------------------------------------------------------------------------
; ENABLE TAPE TIMING INTERRUPT
; -----------------------------------------------------------------------------
; Turns the machine into a tape timer: card interrupts off, the sound timer
; interrupting with the divider's high nibble at FH and the sound output off,
; the CRTC cursor (the frame interrupt) off, and the interrupt entry at 0038H
; turned into a RET. Keyboard row 7 is selected for the CTRL+ESC check.
; Interrupts stay disabled; the transfer loops use EI; HALT.
; -----------------------------------------------------------------------------
CAS_ENABLE_TAPE_INTERRUPT:
    DI
    XOR A
    OUT (58H),A                         ; disable all four slot interrupts
    OUT (59H),A
    OUT (5AH),A
    OUT (5BH),A
    OUT (04H),A
    DEC A
    LD (SER_OK),A                       ; the serial clock is no longer valid
    LD A,(PORT03_MIRROR)
    AND F0H
    OR 07H                              ; keyboard row 7 (CTRL, ESC)
    OUT (03H),A
    LD A,(PORT05_MIRROR)
    AND EFH                             ; sound output off
    LD (PORT05_MIRROR),A
    AND C0H                             ; motors as they are,
    OR 2FH                              ; timer interrupt on, high nibble FH
    OUT (05H),A
    XOR A
    LD (SOUND_ACT),A                    ; no tone is playing
    LD A,0AH                            ; CRTC R10 = 23H: cursor off, so
    OUT (70H),A                         ; there is no frame interrupt
    LD A,23H
    OUT (71H),A
    IN A,(5BH)                          ; restart the timer
    OUT (07H),A                         ; clear any pending interrupt
    LD HL,IRQ_VECTOR
    LD A,(HL)
    LD (HL),C9H                         ; 0038H: RET
    LD (CAS_IRQ_SAVE),A                 ; keep its first byte
    RET

; -----------------------------------------------------------------------------
; RESTORE SYSTEM INTERRUPTS AFTER TAPE I/O
; -----------------------------------------------------------------------------
; Undoes CAS_ENABLE_TAPE_INTERRUPT: stops both motors, restores ports 03H and
; 05H from their mirrors, turns the CRTC cursor back on if IRQ_STAT bit 0
; enables it, re-enables the slot interrupts that IRQ_STAT bits 2-5 enable,
; and restores 0038H.
;
; Exit:    A = 00H, Z, Cy; interrupts enabled.
; -----------------------------------------------------------------------------
CAS_RESTORE_INTERRUPTS:
    DI
    CALL CAS_STOP_MOTORS
    LD A,(PORT03_MIRROR)
    OUT (03H),A
    LD A,(PORT05_MIRROR)
    OUT (05H),A
    LD A,(IRQ_STAT)
    LD B,A
    BIT 0,B                             ; cursor interrupt wanted?
    JR Z,CAS_RESTORE_IRQ_SOURCES
    LD A,0AH                            ; CRTC R10 = 03H: cursor on
    OUT (70H),A
    LD A,03H
    OUT (71H),A

CAS_RESTORE_IRQ_SOURCES:
    LD A,B
    RLCA
    RLCA                                ; bit 7 = IRQ_STAT bit 5, slot 3
    OUT (5BH),A
    RLCA                                ; slot 2
    OUT (5AH),A
    RLCA                                ; slot 1
    OUT (59H),A
    RLCA                                ; slot 0
    OUT (58H),A
    LD A,(CAS_IRQ_SAVE)
    LD (IRQ_VECTOR),A                   ; restore 0038H
    XOR A
    SCF
    EI
    RET

CAS_TIMING_CONSTANTS:
    DB D6H                                ; pilot half period
    DB DEH                                ; 1 bit half period (shorter)
    DB CEH                                ; 0 bit half period (longer)
    DB BCH                                ; sync half period (longest)

; -----------------------------------------------------------------------------
; CASSETTE CRC UPDATE
; -----------------------------------------------------------------------------
; One bit of CRC-16, polynomial 1021H, in HL'. XORing 0810H before the shift
; that brings in the 1 is the same as XORing 1021H after the shift.
;
; Entry:   NZ for a 1 bit, Z for a 0 bit.
; -----------------------------------------------------------------------------
CAS_CRC_UPDATE:
    EXX
    LD A,80H
    JR NZ,CAS_CRC_FEEDBACK_STEP
    XOR A

CAS_CRC_FEEDBACK_STEP:
    XOR H                               ; Cy = data bit XOR CRC bit 15
    RLA
    JR NC,CAS_CRC_SHIFT
    LD A,H
    XOR 08H
    LD H,A
    LD A,L
    XOR 10H
    LD L,A
    SCF

CAS_CRC_SHIFT:
    ADC HL,HL                           ; shift left, bringing in the feedback
    EXX
    RET

; Initialization bytes copied to RAM addresses 0B00H-0B48H; includes the I/O assignment table.
; U0 template copied by EXT_INIT: I/O assignments, interrupt descriptors, card bridges, and reset
; vectors.
; The U0 default assignment bytes are copied at reset and later reused by card error recovery;
; runtime selector edits must not mutate the EXTH source template.

; -----------------------------------------------------------------------------
; U0 INITIALIZATION TEMPLATE
; -----------------------------------------------------------------------------
;
; Bytes copied into U0 RAM at 0B00H-0B48H during EXT_INIT.
;
; This template supplies the default input/output assignment tables, interrupt descriptors,
; expansion-call stubs, and system vectors copied into U0. It includes the RAM-resident jump
; bridges that save and restore the active page around SYS/extension calls.
; -----------------------------------------------------------------------------
U0_INIT_TEMPLATE:
; -----------------------------------------------------------------------------
; U0 ASSIGNMENT TEMPLATE BYTES
; -----------------------------------------------------------------------------
;
; ROM bytes copied into the U0 input/output selector tables during reset.
;
; The first 10H bytes at FB0EH are the input and output class defaults. The input half maps video,
; keyboard, editor, sound, printer, cassette, cards, and kernel; the output half carries the
; corresponding built-in output selectors.
;
; EXT_INIT copies the bytes rather than referencing them in ROM, because the SYS dispatcher must
; be able to update assignments at runtime.
;
; Effects:
;   Read-only source for U0 0B00H-0B0FH.
; -----------------------------------------------------------------------------
U0_DEFAULT_ASSIGNMENT_BYTES:
    DB FFH, 01H, 02H, FFH, FFH, 05H, 06H, FFH, 00H, FFH, 02H, FFH, 04H, 05H, 06H, FFH ; |................|
    DB C3H, 23H, 0BH, 00H, 00H, 00H, 00H, 00H, F5H, 3EH, 70H, D3H, 02H, C3H, 12H, C4H ; |.#.......>p.....|
    DB E3H, 7EH                                                                       ; |.~|

; The bridge template contains executable RST/interrupt bytes. Its RAM copy is checked at reset,
; so a user overwrite changes warm-reset eligibility.

; -----------------------------------------------------------------------------
; U0 RST30 AND INTERRUPT TEMPLATE
; -----------------------------------------------------------------------------
;
; Source bytes for the fixed RAM RST entry points and interrupt entry.
;
; The template is copied to U0 0030H-003FH and contains the RST30 inline-byte bridge and the
; interrupt entry transfer. It is integrity-checked at reset against the copy at U0 0B23H onward.
;
; The bytes are executable only after the U0 page is visible; they are not ordinary SYS ROM
; routines and must not be called while another page occupies page 0.
;
; Effects:
;   Read-only EXTH source copied into U0 RAM.
; -----------------------------------------------------------------------------
U0_RST_AND_IRQ_TEMPLATE:
    DB 23H, E3H, 08H, F5H, 3AH, 03H, 00H, F5H, 3EH, 70H, 32H, 03H, 00H, D3H, 02H, C3H ; |#...:...>p2.....|
    DB 63H, C3H, 08H, F1H, 32H, 03H, 00H, D3H, 02H, F1H, 08H, C9H, 32H, 03H, 00H, D3H ; |c...2.......2...|
    DB 02H, F1H, FBH, C9H                                                             ; |....|

; "MOPS" cartridge signature text.
; Card identification strings: MOPS signature, VGB, RS232, DISK, and CISL.
; MOPS/VGB/RS232/DISK/CISL strings are discovery data. The MOPS signature is the gate before an
; unknown card can provide executable vectors.

; -----------------------------------------------------------------------------
; EXPANSION DEVICE IDENTIFIERS
; -----------------------------------------------------------------------------
;
; MOPS signature and device-name strings used while identifying expansion cards.
;
; A compatible card begins with the ASCII signature MOPS followed by its device name. The table
; also contains the built-in VGB/game-cartridge identifier, RS232 serial identifier, DISK
; identifier, and CISL text used by startup and card dispatch.
; -----------------------------------------------------------------------------
EXPANSION_DEVICE_STRINGS:
; -----------------------------------------------------------------------------
; EXPANSION IDENTIFIER STRINGS
; -----------------------------------------------------------------------------
;
; MOPS signature and built-in VGB, RS232, DISK, and CISL identifiers.
;
; Startup compares fixed four-byte MOPS and built-in names before accepting a connector. The
; strings are length-prefixed where they are copied to U0 descriptors.
;
; The adjacent text/format data is also used by card status and identification paths; treat the
; full table as data rather than attempting to execute through it.
;
; Effects:
;   Read-only EXTH data used during card discovery and display.
; -----------------------------------------------------------------------------
EXPANSION_ID_STRING_TABLE:

; "VGB" device identifier.

; "RS232" device identifier.

; "DISK" device identifier.

; "CISL" text.

































    DB 4DH, 4FH, 50H, 53H, 03H, 56H, 47H, 42H, 05H, 52H, 53H, 32H, 33H, 32H, 04H, 44H ; |MOPS.VGB.RS232.D|
    DB 49H, 53H, 4BH, 43H, 49H, 53H, 4CH, 08H, 08H, 3EH, 6BH, 63H, 7FH, 63H, 63H, 00H ; |ISKCISL..>kc.cc.|
    DB 00H, 08H, 08H, 7EH, 68H, 60H, 7CH, 60H, 7EH, 00H, 00H, 08H, 08H, 3CH, 18H, 18H ; |...~h`|`~....<..|
    DB 18H, 18H, 3CH, 00H, 00H, 08H, 08H, 3EH, 6BH, 63H, 63H, 63H, 3EH, 00H, 00H, 14H ; |..<....>kccc>...|
    DB 00H, 3EH, 63H, 63H, 63H, 63H, 3EH, 00H, 00H, 14H, 14H, 3EH, 63H, 63H, 63H, 63H ; |.>cccc>....>cccc|
    DB 3EH, 00H, 00H, 08H, 08H, 6BH, 63H, 63H, 63H, 63H, 3EH, 00H, 00H, 14H, 00H, 63H ; |>....kcccc>....c|
    DB 63H, 63H, 63H, 63H, 3EH, 00H, 00H, 14H, 14H, 77H, 63H, 63H, 63H, 63H, 3EH, 00H ; |cccc>....wcccc>.|
    DB 00H, 00H, 00H, 00H, 00H, 1FH, 1FH, 18H, 18H, 18H, 18H, 18H, 18H, 18H, 18H, 1FH ; |................|
    DB 1FH, 00H, 00H, 00H, 00H, 18H, 18H, 18H, 18H, 18H, 18H, 18H, 18H, 18H, 18H, 18H ; |................|
    DB 18H, 18H, 18H, 1FH, 1FH, 18H, 18H, 18H, 18H, 00H, 00H, 00H, 00H, FFH, FFH, 18H ; |................|
    DB 18H, 18H, 18H, 18H, 18H, 18H, 18H, FFH, FFH, 18H, 18H, 18H, 18H, FFH, E7H, C3H ; |................|
    DB 99H, 99H, 81H, 99H, 99H, FFH, FFH, 08H, 08H, 08H, 3CH, 06H, 3EH, 66H, 3EH, 00H ; |..........<.>f>.|
    DB 00H, 08H, 08H, 08H, 3CH, 66H, 7EH, 60H, 3CH, 00H, 00H, 08H, 08H, 00H, 38H, 18H ; |....<f~`<.....8.|
    DB 18H, 18H, 3CH, 00H, 00H, 08H, 08H, 08H, 3CH, 66H, 66H, 66H, 3CH, 00H, 00H, 00H ; |..<.....<fff<...|
    DB 24H, 00H, 3CH, 66H, 66H, 66H, 3CH, 00H, 00H, 24H, 24H, 00H, 3CH, 66H, 66H, 66H ; |$.<fff<..$$.<fff|
    DB 3CH, 00H, 00H, 08H, 08H, 08H, 66H, 66H, 66H, 66H, 3EH, 00H, 00H, 00H, 24H, 00H ; |<.....ffff>...$.|
    DB 66H, 66H, 66H, 66H, 3EH, 00H, 00H, 24H, 24H, 00H, 66H, 66H, 66H, 66H, 3EH, 00H ; |ffff>..$$.ffff>.|
    DB 00H, 00H, 00H, 00H, 00H, F8H, F8H, 18H, 18H, 18H, 18H, 18H, 18H, 18H, 18H, F8H ; |................|
    DB F8H, 00H, 00H, 00H, 00H, 00H, 00H, 00H, 00H, FFH, FFH, 00H, 00H, 00H, 00H, 18H ; |................|
    DB 18H, 18H, 18H, F8H, F8H, 18H, 18H, 18H, 18H, 18H, 18H, 18H, 18H, FFH, FFH, 00H ; |................|
    DB 00H, 00H, 00H, FFH, C3H, 99H, 9FH, 9FH, 9FH, 99H, C3H, FFH, FFH, FFH, C3H, 99H ; |................|
    DB 9FH, C3H, F9H, 99H, C3H, FFH, FFH, 00H, 00H, 00H, 00H, 00H, 00H, 00H, 00H, 00H ; |................|
    DB 00H                                                                            ; |.|

LFCB5:
    EXX
    PUSH BC
    PUSH DE
    PUSH HL
    LD HL,(172EH)
    PUSH HL
    EX (SP),IY
    XOR A
    LD B,A
    LD C,A
    EXX
    LD H,A
    LD L,A
    LD D,A
    LD E,A
    LD B,A
    LD C,A

LFCC9:
    LD A,(IY+00H)
    INC IY
    PUSH HL
    PUSH BC
    LD HL,FF3FH
    LD BC,000BH
    CPIR
    JR NZ,LFD45
    SLA C
    LD HL,FF4AH
    ADD HL,BC
    LD A,(HL)
    INC HL
    LD H,(HL)
    LD L,A
    POP BC
    EX (SP),HL
    LD A,L
    OR A
    RET

    LD A,40H
    JP C,803EH
    JR NZ,LFD47
    PUSH AF
    OR C
    LD C,A
    POP AF
    XOR 03H
    AND C
    LD C,A
    JR LFCC9
    JR NZ,LFD47
    SET 1,C
    JR LFCC9
    JR NZ,LFD47
    INC L
    JR LFCC9
    INC L
    INC H
    EXX
    LD A,B
    OR C
    EXX
    JR NZ,LFCC9
    DEC H
    LD A,(IY-01H)
    CP 2AH
    LD E,A
    JR Z,LFCC9
    LD E,30H
    JR LFCC9

LFD1A:
    LD A,04H
    LD HL,FD5CH                           ; SYS ROM routine BASIC_ERROR, entered through the FFF0H gateway
    JP EXT_GATEWAY

    INC L
    EXX
    LD A,B
    OR C
    EXX
    JR Z,LFCC9
    INC H
    JR LFCC9
    EXX
    LD A,B
    OR C
    JR NZ,FD35H
    PUSH IY
    POP BC
    DEC BC

    EXX
    INC D
    JR LFCC9
    EXX
    LD A,B
    OR C
    JR NZ,LFD1A
    PUSH IY
    POP BC
    DEC BC
    EXX
    JR LFCC9

LFD45:
    POP BC
    POP HL

LFD47:
    EXX
    LD A,B
    OR C
    JR NZ,LFD50
    PUSH IY
    POP BC
    DEC BC

LFD50:
    POP IY
    EXX
    LD (171CH),HL
    LD A,D
    CP 04H
    JR NC,LFD68
    OR A

LFD5C:
    JP NZ,LFD1A
    LD A,(IY+08H)
    AND 7FH
    SUB 3FH
    ADD A,H
    LD L,A

LFD68:
    PUSH BC
    LD A,(IY+06H)
    OR A
    JR Z,LFD80
    LD A,(IY+08H)
    AND 80H
    JR Z,LFD80
    XOR (IY+08H)
    LD (IY+08H),A
    POP BC
    SET 0,C
    DB 3EH                                ; = LD A,C1H when run from here, hiding the entry below

LFD80:
    POP BC
    LD A,(IY+08H)
    SUB 3FH
    LD B,A
    EXX
    LD E,C
    LD D,B
    EXX
    XOR A
    LD H,A
    LD L,A
    OR D
    JR NZ,LFD96
    OR B
    JP M,LFD96
    LD L,B

LFD96:
    EXX
    DEC DE
    OR A
    SBC HL,DE
    ADD HL,DE
    LD A,(DE)
    EXX
    JR Z,LFDA2
    JR NC,LFDBB

LFDA2:
    CP 2CH
    JR Z,LFDA7
    SCF

LFDA7:
    INC D
    DEC D
    JR NZ,LFDB6
    INC L
    DEC L
    JP M,LFDB8
    JR Z,LFDB8
    JR NC,LFD96
    DEC L
    OR A

LFDB6:
    JR NC,LFD96

LFDB8:
    INC H
    JR LFD96

LFDBB:
    BIT 1,C
    JR Z,LFDC0
    DEC H

LFDC0:
    BIT 0,C
    JR NZ,LFDC9
    LD A,C
    AND FCH
    JR Z,LFDCA

LFDC9:
    DEC H

LFDCA:
    BIT 7,H
    JP NZ,LFD1A
    LD A,L
    DEC A
    JP P,LFD1A
    INC D
    DEC D
    JR NZ,LFDEC
    XOR A
    BIT 7,B
    JR NZ,LFDDE
    LD A,B

LFDDE:
    LD L,A
    OR A
    JR NZ,LFDF0
    INC H
    DEC H
    JR Z,LFDF0
    SET 2,C
    LD L,01H
    JR LFDF0

LFDEC:
    LD L,H
    LD A,B
    SUB H
    LD B,A

LFDF0:
    INC D
    DEC D
    JR NZ,LFDFA
    INC E
    DEC E
    JR NZ,LFDFA
    LD E,20H

LFDFA:
    CALL NZ,LFF62
    INC H

LFDFE:
    DEC H
    JR Z,LFE14
    INC D
    DEC D
    JR NZ,LFE14
    BIT 2,C
    JR Z,LFE0E
    LD A,H
    DEC A
    CALL Z,LFF60

LFE0E:
    LD A,E
    CALL LFF8D
    JR LFDFE

LFE14:
    LD A,E
    CP 20H
    CALL Z,LFF62
    EXX
    LD E,C
    LD D,B
    EXX
    INC B
    DEC B
    JR Z,LFE25
    JP P,LFE29

LFE25:
    LD A,L
    DEC A
    JR Z,LFE3F

LFE29:
    INC L

LFE2A:
    DEC L
    JR Z,LFE3F
    EXX

LFE2E:
    DEC DE
    LD A,(DE)
    CP 2CH
    JR Z,LFE2E
    EXX
    JR LFE2A

LFE37:
    CALL LFF96
    LD B,04H
    LD C,B
    JR LFE72

LFE3F:
    PUSH DE
    LD C,B
    PUSH BC
    LD E,B
    DEC E
    LD A,(IY+08H)
    SUB 3BH
    LD C,A
    SUB 04H
    LD HL,(171CH)
    DEC H
    ADD A,H
    JP M,LFE37
    CP H
    JR NC,LFE5A
    LD A,H
    LD C,04H

LFE5A:
    ADD A,04H
    LD B,A
    LD L,B

LFE5E:
    DEC B
    LD A,B
    CP 10H
    LD A,00H
    CALL C,LFF87
    OR A
    JR NZ,LFE72
    LD A,B
    DEC A
    CP C
    JR NC,LFE5E
    LD L,00H
    DB D2H                                ; = JP NC,0C48H when run from here, hiding the entry below

LFE72:
    LD C,B
    INC C
    LD B,04H

LFE76:
    EXX
    EX DE,HL
    OR A
    SBC HL,BC
    ADD HL,BC
    EX DE,HL
    JR Z,LFE96
    LD A,(DE)
    INC DE
    EXX
    CP 2CH
    JR Z,LFE91
    LD A,B
    CP 10H
    LD A,00H
    CALL C,LFF87
    ADD A,30H
    INC B

LFE91:
    CALL LFF8D
    JR LFE76

LFE96:
    LD A,(BC)
    CP 2EH
    JR NZ,LFEE0

LFE9B:
    CALL LFF8D
    INC BC
    LD A,(BC)
    CP 2CH
    JR Z,LFE9B
    EXX
    LD A,D
    OR A
    JR NZ,LFEB5
    LD A,(171DH)
    CPL
    CP E
    JR NC,LFEB5
    XOR A
    INC E
    JP M,LFEDB

LFEB5:
    EXX
    LD A,(BC)
    CP 2AH
    JR Z,LFEC6
    CP 25H
    JR Z,LFEC6
    CP 23H
    JR NZ,LFEE0
    EXX
    JR LFED2

LFEC6:
    EXX
    LD A,B
    SUB C
    JR C,LFED2
    OR L
    JR Z,LFEDA
    LD A,F0H
    JR LFEDA

LFED2:
    LD A,B
    CP 10H
    LD A,00H
    CALL C,LFF87

LFEDA:
    INC B

LFEDB:
    EXX
    ADD A,30H
    JR LFE9B

LFEE0:
    LD A,(BC)
    CP 5EH
    EXX
    POP BC
    POP DE
    LD B,C
    JR NZ,LFF30
    LD A,(IY+06H)
    OR A
    JR NZ,LFEF0
    LD B,A

LFEF0:
    LD A,45H
    CALL LFF8D
    BIT 7,B
    LD A,2BH
    JR Z,LFF01
    LD A,B
    NEG
    LD B,A
    LD A,2DH

LFF01:
    CALL LFF8D

LFF04:
    DEC D
    LD A,D
    CP 04H
    JR C,LFF14
    LD A,30H
    CALL LFF8D
    EXX
    INC BC
    EXX
    JR LFF04

LFF14:
    LD A,B
    LD BC,0AFFH

LFF18:
    SUB B
    INC C
    JR NC,LFF18
    ADD A,B
    LD B,A
    LD A,C
    ADD A,30H
    CALL LFF8D
    LD A,B
    ADD A,30H
    CALL LFF8D
    EXX
    INC BC
    INC BC
    INC BC
    INC BC
    EXX

LFF30:
    EXX
    LD (172EH),BC
    POP HL
    POP DE
    POP BC
    EXX
    LD HL,E67AH                           ; SYS ROM routine PRINT_DISCARD_NUMBER, entered through the FFF0H gateway
    JP EXT_GATEWAY
    DEC HL
    DEC L
    INC H
    INC A
    LD A,2AH
    DEC H
    INC HL
    INC L
    LD E,(HL)
    LD L,39H
    DB FDH, 2CH, FDH, C9H                                                             ; |.,..|
    CALL M,FD22H
    DEC B
    DB FDH, 05H, FDH, 00H, FDH, 00H, FDH, FAH, FCH, ECH                               ; |..........|
    CALL M,FCE9H

LFF60:
    LD E,30H

LFF62:
    BIT 1,C
    LD A,24H
    CALL NZ,LFF8D
    BIT 0,C
    LD A,2DH
    JR NZ,LFF8D
    LD A,C
    AND F8H
    ADD A,A
    LD A,20H
    JR C,LFF8D
    RET P
    LD A,2BH
    JR LFF8D

LFF7C:
    DEC A
    RET M
    PUSH AF
    LD A,20H
    CALL LFF8D
    POP AF
    JR LFF7C

LFF87:
    PUSH HL
    LD HL,F7CEH                           ; SYS ROM routine CAS_PILOT_AVERAGE, entered through the FFF0H gateway
    JR LFF91

LFF8D:
    PUSH HL
    LD HL,FEB3H                           ; SYS ROM routine PRINT_CHAR_RETURN_EXT, entered through the FFF0H gateway

LFF91:
    CALL EXT_GATEWAY
    POP HL
    RET

LFF96:
    LD HL,FA14H                           ; SYS ROM routine FP_CLEAR_RETURN_EXT, entered through the FFF0H gateway
    JP EXT_GATEWAY

LFF9C:
    LD HL,(172EH)
    LD A,(HL)
    LD DE,0000H
    CP 3CH
    JR Z,LFFAD
    INC E
    CP 3EH
    JR NZ,LFFB2
    INC E

LFFAD:
    INC D
    INC HL
    LD (172EH),HL

LFFB2:
    LD A,(HL)
    CP 23H
    JR Z,LFFAD
    CP 25H
    JR Z,LFFAD
    CP 2AH
    JR Z,LFFAD
    LD A,(IY+01H)
    SUB D
    NEG
    JP M,LFD1A
    DEC E
    JP M,LFFD2
    LD C,A
    JR NZ,LFFD1
    SRL C

LFFD1:
    SUB C

LFFD2:
    PUSH AF
    LD A,C
    CALL P,LFF7C
    POP AF
    LD HL,E64FH                           ; SYS ROM routine PRINT_STRING_PADDED, entered through the FFF0H gateway
    JP EXT_GATEWAY

; "(c)1985ISL" text.
    JR Z,USRTAB+2
    ADD HL,HL
    LD SP,3839H
    DEC (HL)
    LD C,C
    LD D,E
    LD C,H

LFFE8:
    LD A,04H
    JP SERIAL_INIT
    NOP
    NOP
    NOP

; FFF0H selects U0-U1-VID-EXT page 3 while preserving AF; FFF9H performs JP (HL).
; FFF0H is not a normal leaf routine: it changes page 02H and falls into FFF9H JP (HL). Return
; through the RAM bridge or the caller's page will remain EXTH.

; -----------------------------------------------------------------------------
; PAGE-AND-CALL GATEWAY
; -----------------------------------------------------------------------------
;
; Selects SYS/EXTH page 3 and enters the target routine in HL.
;
; FFF0H saves the caller's accumulator, selects the U0-U1-VID-EXT mapping in the page register,
; restores AF, and falls through to FFF9H. FFF9H performs the indirect JP (HL). This tiny gateway
; lets RAM-resident stubs call extension or card code while preserving the original page selection
; for the return bridge.
;
; Entry:
;   HL=target routine; AF and the current page state belong to the caller.
;
; Exit:
;   Control enters the selected target and eventually returns through the RAM stub.
;
; Effects:
;   Changes the page register and uses the CPU stack for the saved accumulator.
; -----------------------------------------------------------------------------
EXT_GATEWAY:
; -----------------------------------------------------------------------------
; EXTH PAGE-AND-CALL GATEWAY
; -----------------------------------------------------------------------------
;
; Maps U0-U1-VID-EXT page 3 and jumps through HL while preserving AF.
;
; FFF0H pushes AF, writes 70H to the mapper and U0 0003H, pops AF, and falls through to FFF9H's JP
; (HL). It is the common entry for card initialization, card IRQs, and cassette return stubs.
;
; The target must return through a RAM bridge that restores the caller's page. A direct RET from
; arbitrary card code is safe only when the card obeys that bridge contract.
;
; Entry:
;   HL=target; AF and current page belong to caller.
;
; Exit:
;   Control transfers to target under U0-U1-VID-EXT mapping.
;
; Effects:
;   Changes page register and uses the stack for AF.
;
; Destroys:
;   Page state until the paired RAM return bridge executes.
; -----------------------------------------------------------------------------
EXT_PAGE_CALL_GATEWAY:
    PUSH AF
    LD A,70H
    LD (P_SAVE),A
    OUT (02H),A
    POP AF

; Indirect gateway target. Card and extension callers return through RAM bridges that restore the
; saved page.

LFFF9:
    JP (HL)
    LD A,E
    AND 1FH
    DEC DE
    DB FEH                                                                            ; |.|

    INC B
