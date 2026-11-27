; -----------------------------------------------------------------------------
; TVC BASIC 1.2 SYS upper ROM overlay - TVC12_D3.64K
; Source: roms/TVC12_D3.64K
; Comments: roms/TVC12_D3.64K.comments.json
; Symbols: roms/TVC12_D3.64K.symbols.json
; ORG: E000H
; Size: 8192 bytes
; Instructions use CPU-visible addresses at ORG; the ROM bank is recorded separately.
; Physical bank: SYS offset 2000H
; CPU-visible aliases: E000H, 2000H
; Auto labels: branch and call targets are emitted as Lxxxx.
; This is a standalone listing; all required technical explanations are embedded here.
; Technical descriptions are based on the Kaszanyiczki and Ludanyi TVC ROM references.
; -----------------------------------------------------------------------------

; =============================================================================
; TVC BASIC RUNTIME REFERENCE
; =============================================================================
; This is a standalone implementation reference for TVC BASIC 1.2. It consolidates the runtime
; model described by the Kaszanyiczki ROM listing and the TVC ROM program book; ROM bytes and the
; current disassembly remain authoritative for exact instruction boundaries.
; The BASIC is a tokenizing interpreter, not a text-to-machine-code compiler. Input is first
; converted to a compact intermediate form, then a statement or function dispatcher executes that
; form while maintaining a separate BASIC stack and symbol store.
; The reference is attached to the SYS upper-ROM listing anchor so it can be shown as contextual
; assembler documentation even when the described state lives in U0 RAM or another ROM overlay. No
; behavior depends on this anchor address.

; =============================================================================
; PROGRAM LINE STORAGE
; =============================================================================
; A stored BASIC line is a length-prefixed record: the first byte is the record length, the next
; two bytes are the binary line number, and the remaining bytes contain tokenized statements and
; literal characters.
; The payload ends with FFH, the line terminator. A zero length byte at the next record marks the
; end of the program; it is not a zero-length ordinary line.
; Statements within a line are separated by the colon token. The REM and exclamation-comment forms
; cause the interpreter to skip payload until a statement terminator or the line terminator, so
; comment text need not be parsed as expressions.
; Line numbers are stored as ordinary little-endian binary data rather than printable digits. The
; records are kept in ascending line-number order, which lets insertion, replacement, LIST,
; DELETE, GOTO, and GOSUB locate lines by scanning the length chain.
; The current program base is VLOMEM; TEXT identifies the program start. The line record itself is
; compact, but the length byte includes the stored tokenized payload and terminator and therefore
; must be treated as the movement unit when compacting memory.

; =============================================================================
; TOKENIZATION AND COMPACT SOURCE
; =============================================================================
; The editor delivers an ASCII paragraph into BUFFER. The tokenizer walks it left to right,
; recognizes keywords using the ROM keyword table, and emits one-byte tokens for keywords,
; punctuation, and selected operators while retaining ordinary characters and digits.
; Keyword-table entries are stored as character strings with the final character marked in bit 7;
; the associated token is emitted after a match. This permits abbreviations and the compact
; representation used by the interpreter without making the stored program depend on display text.
; Quoted strings are copied as data and are not keyword-expanded. Numeric text is converted into
; the BASIC numeric representation during expression evaluation; a numeric literal in a tokenized
; line is therefore not necessarily a sequence of printable decimal digits at execution time.
; The tokenizer returns the beginning of the compact COMMAND record. It reports malformed input
; through the common error path; the caller can then list the offending line, discard the
; uncommitted tail, and request another editor paragraph.
; A useful disassembler invariant is that token bytes and ASCII bytes can coexist in one payload.
; Do not decode every byte above 7FH as text: primary statement tokens, secondary keywords,
; operators, and encoded messages occupy that same byte space.

; =============================================================================
; STATEMENT AND FUNCTION DISPATCH
; =============================================================================
; The first token of a statement is its primary token. A primary-token jump table selects the
; routine that implements the statement; secondary tokens such as TO, STEP, AT, USING, commas, and
; parentheses are meaningful only while that primary routine is active.
; A statement routine consumes tokens through the shared next-token machinery, validates the
; required punctuation and operand types, then either performs the operation or leaves the
; interpreter at the next statement boundary.
; The same tokenized representation serves immediate commands and stored program lines. The
; difference is execution context: an immediate COMMAND record is run once, while a stored record
; updates current-line and next-line state and returns to the line scheduler.
; Function calls use the expression evaluator rather than the statement dispatcher. A function
; routine receives its argument on the BASIC stack, performs any type/range checks, and leaves one
; result in the stack representation expected by the surrounding expression.
; The primary-token table and the RST18 table are compact indirection layers. Their entries are
; data-driven dispatch, so a raw listing should label the table and its selectors separately from
; the routines they reach.

; =============================================================================
; BASIC WORKSPACE AND EXECUTION POINTERS
; =============================================================================
; The U0 BASIC work area records interpreter state independently of the CPU stack. FLAG at 1700H
; includes running-program, open-file, trace, and OK-message state; TYPE at 1708H records the
; current symbol type; and 1701H records the expected operand type (string or number).
; START (170CH) is the current line address, the following-line pointer is at 170EH, and the next
; statement address is at 1710H. DATA line and item pointers occupy 1712H-1715H; the current INPUT
; data pointer is at 1716H.
; The RST18 continuation pointer at 1718H identifies the next function byte in a sequence. The
; saved BASIC-stack pointer at 171AH is used at statement boundaries and while unwinding immediate
; commands.
; VLOMEM (1720H) is the program base, TEXT (1722H) is the first program byte, CHAIN (1724H) links
; the symbol store, and TOP (1726H) is the next free symbol-table byte. COMMAND begins at 1732H
; and BUFFER at 1831H.
; X at 19C0H and Y at 19C7H are the two floating-point work registers used by RST18 arithmetic.
; The file-name and header buffers follow them; changing the BASIC base changes which RAM is
; available to the program, stack, and symbols.

; =============================================================================
; BASIC STACK AND NUMERIC REPRESENTATION
; =============================================================================
; The BASIC stack is a typed, variable-size data stack in high RAM. It grows downward from HIMEM
; and is addressed by IY, not by the Z80 SP. It holds expression operands, strings, FOR and GOSUB
; frames, return information, and temporary values.
; Every element begins with a type byte. Numeric values use the 09H element type and occupy nine
; bytes in the arithmetic stack format; string elements carry a string type and a length/data
; body. Control frames have their own type and layout and must not be mistaken for numbers.
; A numeric element contains packed-decimal mantissa data and a final exponent/sign byte. The
; exponent is biased around 40H and the high sign bit is used for negative values; zero is
; represented by a zero mantissa and is normalized by the arithmetic helpers.
; The stack format is decimal-oriented and supports a broad exponent range. Arithmetic routines
; align exponents, operate on packed decimal digits with DAA correction, normalize the result, and
; report overflow or division-by-zero through the BASIC error path.
; Most binary arithmetic consumes the upper operand and replaces the lower operand with the
; result, advancing IY by one element size. Any caller that borrows stack storage must preserve
; the element type and restore IY exactly at the boundary it promises.

; =============================================================================
; RST18 BASIC-STACK LANGUAGE
; =============================================================================
; RST 18H is followed by a sequence of BASIC function bytes. The dispatcher saves the continuation
; address in 1718H, executes each selected operation, and continues until the high bit of the
; final function byte is set.
; The sequence behaves like a small postfix language: operands are pushed, then operations consume
; the top values. Two-operand arithmetic leaves one result; unary operations modify or replace the
; top number; stack movement operations copy values to X, Y, or a symbol entry.
; The documented primitive vocabulary includes addition, subtraction, multiplication, division,
; NEG, loading a ROM numeric constant, loading X or Y, copying to X/Y, destructive copies, DUP,
; VAR, and NUM for evaluating a parenthesized expression.
; The X and Y work registers are six/seven-byte numeric work areas used by transcendental and
; conversion routines; they are not independent BASIC variables. RST18 callers must assume that
; arithmetic helpers use them and the BASIC workspace unless a routine explicitly documents
; preservation.
; A function-byte sequence is compact but context-sensitive: it expects IY to identify a valid
; BASIC stack element and may call the expression evaluator or error handler. It is useful for
; hand-written ROM clients, but it is not a general Z80 ABI.

; =============================================================================
; SYMBOL TABLE AND VARIABLE LIFETIME
; =============================================================================
; Symbols are kept in a linked chain between CHAIN and TOP. Each entry begins with a little-endian
; link to the next entry, followed by a name length and name bytes, then a type byte and
; type-specific data.
; The type byte distinguishes scalar versus array, string versus numeric, ordinary variable versus
; DEFined function, and user-created versus built-in symbol. The interpreter uses these bits both
; for lookup and for rejecting incompatible assignments or redeclarations.
; A lookup can find an existing built-in symbol and create a user symbol with the same spelling
; only where the statement rules permit it. DEF and DIM explicitly check for duplicate
; declarations and raise the Variable declared twice error when the type/name rules disallow
; reuse.
; Scalar numeric data is stored in the numeric format; scalar strings carry a length and character
; data. VARPTR and machine-code interfaces expose addresses of data, but such pointers become
; invalid if symbol storage is compacted or the BASIC workspace is reinitialized.
; NEW and any operation that changes the stored program reinitialize the symbol administration,
; DATA pointers, and arithmetic stack. The old bytes may remain in RAM, but the live chain and TOP
; no longer describe them.

; =============================================================================
; ARRAYS AND STRINGS
; =============================================================================
; DIM creates a symbol-table entry marked as an array and appends its dimension metadata and
; element storage at TOP. Dimension bounds are inclusive from zero, so DIM A(10) allocates eleven
; numeric elements.
; A numeric array may have multiple dimensions. The evaluator consumes each index expression,
; checks its range, and folds the indices into the array's linear element address; a bad or
; missing subscript reaches the standard error handler.
; String arrays carry an element maximum length after the dimension information. Undimensioned
; strings use the default short-string capacity; DIM permits larger fixed-capacity elements, so
; the assignment and concatenation paths must enforce the stored capacity rather than merely the
; current length.
; String values are length-prefixed or otherwise length-tracked in their stack and symbol
; representations. Operations copy only the declared/current character count, and string
; comparisons stop at the shorter operand before applying length ordering.
; The string and numeric paths share token and stack infrastructure but are not interchangeable. A
; type mismatch is raised when an expression, assignment, INPUT field, or function argument
; selects the wrong representation.

; =============================================================================
; EXPRESSION EVALUATION AND PRECEDENCE
; =============================================================================
; The numeric evaluator reads tokenized source through HL' and pushes each completed value onto
; the BASIC stack. Parenthesized arguments are evaluated recursively; the caller supplies the
; closing-token expectation and receives IY at the resulting value.
; The evaluator has distinct paths for numeric literals, quoted strings, symbol references, array
; elements, built-in functions, and user DEF functions. It records the expected type before
; dispatch so a string result cannot silently enter numeric arithmetic.
; Parentheses bind first, followed by exponentiation, multiplication/division,
; addition/subtraction, relational comparisons, NOT, AND, and OR/XOR. Operators at a common level
; are normally consumed left to right by the token-walking code.
; Relational operators produce a numeric truth value suitable for IF and ON. Numeric comparisons
; use sign, biased exponent, and packed digits; string comparisons use character order and then
; length when the common prefix is equal.
; Expression errors include malformed delimiters, missing arguments, undefined or incorrectly
; typed symbols, bad subscripts, divide by zero, and numeric overflow. The evaluator leaves the
; error path rather than returning an ambiguous partial stack value.

; =============================================================================
; PROGRAM EDITING AND STORAGE MAINTENANCE
; =============================================================================
; After tokenization, the line insertion routine scans the ordered program records for the target
; number. An existing record with the same number is removed before the replacement is inserted; a
; line whose payload is immediately terminated is treated as a deletion.
; Insertion creates room by moving the remainder of the program toward higher addresses. Deletion
; compacts the remainder toward lower addresses. The movement length is derived from the old
; program end and record length, so stale pointers into the program must not be retained across
; the operation.
; The BASIC workspace initializer is called after a program mutation. It clears the arithmetic
; stack, resets END/running state, reinitializes DATA traversal, clears user symbols, reseeds the
; random state, and moves TOP to the new end of the symbol area.
; LIST and LLIST locate records by line range and send the tokenized payload through the output
; path; DELETE uses the same line-range scanner and compaction helper. A missing line is a search
; result, not a memory fault.
; NEW marks the active program empty by writing a zero at its base and reinitializes the
; associated state; it need not erase every old program byte. This is an implementation caveat for
; memory inspectors, not a supported recovery interface.

; =============================================================================
; EXECUTION STATE AND CONTROL FLOW
; =============================================================================
; The line scheduler follows START, the next-line pointer, and the next-statement pointer. At each
; boundary it can service TRACE, test STOP-FLAG, discard transient expression values, and select
; the next primary token.
; RUN initializes execution state, closes or resets file context as required, sets the
; running-program flag, and starts at TEXT or at the requested line. Immediate commands use the
; COMMAND buffer and return after restoring the saved BASIC-stack depth.
; FOR frames and GOSUB frames live on the BASIC stack, not the CPU stack. END/STOP and error
; unwinding inspect those typed frames so the interpreter can restore or discard nested control
; state without confusing it with numeric operands.
; GOTO and GOSUB resolve a binary line number through the ordered record scanner. RETURN requires
; a matching GOSUB frame; NEXT requires a matching FOR frame and updates the control variable
; before deciding whether to loop or discard the frame.
; CONTINUE reuses saved current-line and next-statement state after a stoppable interruption when
; the required execution context still exists. If the program is not resumable, it raises Cannot
; Continue rather than guessing a location.

; =============================================================================
; LOGICAL I/O AND FUNCTION CLASSES
; =============================================================================
; TVC I/O is addressed to logical function classes rather than hard-wired devices. The input and
; output assignment tables at 0B00H-0B0FH map video, keyboard, editor, sound, printer,
; cassette/storage, expansion cards, and kernel services to implementations.
; A logical class can be redirected by changing its assignment byte. This is why PRINT, INPUT,
; LIST, editor reads, and file operations share common front ends while still reaching different
; low-level routines.
; The first three device function ordinals have a uniform meaning across classes: interrupt
; service, single-character transfer, and block transfer. Device-specific functions follow those
; common entries and may be unsupported for a given assignment.
; The class selected by a BASIC peripheral qualifier is kept in the BASIC workspace. A separate
; selected-device byte and the assignment table determine the eventual implementation, so a
; peripheral number in source is not itself a ROM routine address.
; Kernel class calls are not redirected. Expansion-card assignments are validated specially and
; may transfer into the extension ROM; invalid class/device combinations return a function-call
; error before the device routine is entered.

; =============================================================================
; RST30 FUNCTION-CALL CONVENTION
; =============================================================================
; An OS function call is encoded as RST 30H followed by one function byte. The dispatcher extracts
; direction from bit 7, function class from bits 6-4, and the routine ordinal from bits 3-0.
; At the common call boundary, DE and BC carry operation parameters or lengths and may receive
; auxiliary results. The selected low-level routine returns A=00 for success; any nonzero A is a
; device- or dispatcher-defined error code.
; The dispatcher saves the function byte and the relevant CPU state, resolves the class through
; the input or output assignment table, validates the target device, and then invokes the selected
; ordinal. Callers must not assume that a successful device call preserves all general registers.
; Character I/O normally uses C for the byte; block I/O uses BC for the count and HL for the
; implementation entry in the device interface. Exact register preservation belongs to the
; individual device routine, while A's error contract belongs to the common dispatcher.
; RST30 is a compact TVC OS ABI, not an ordinary CALL to a stable address. It depends on the
; page-0 RAM gateway and current assignment tables, so a standalone machine-code client should
; preserve the documented page state and handle nonzero A.

; =============================================================================
; PRINT, LPRINT, AND USING
; =============================================================================
; PRINT selects the current output class, optionally processes AT and a peripheral qualifier, then
; walks a list of expressions separated by comma, semicolon, or TAB controls. LPRINT follows the
; same engine with printer class selected by default.
; A comma advances to the next output tabulation position; a semicolon suppresses the separator;
; TAB evaluates its argument and positions the selected video/editor-compatible output. A bare
; PRINT emits a line ending, while a trailing separator suppresses the normal final line ending.
; Numeric values are converted from the nine-byte BASIC stack format into ASCII in the
; numeric-format workspace before output. Zero, sign, decimal placement, and optional exponent
; notation are decided by this conversion rather than by the tokenized literal spelling.
; USING copies its format string into a dedicated BASIC buffer, scans literal characters
; separately from format controls, and remembers the first unused format byte between values. It
; then applies the next numeric or string value to that format and emits padding or literal text
; through the normal character output path.
; The format language includes digit/decimal placeholders, exponent selection, forced or trailing
; signs, fill characters, and left/right string alignment. A malformed format, wrong value type,
; or insufficient/invalid format structure returns through the BASIC error path.

; =============================================================================
; INPUT AND EDITOR LINE ACQUISITION
; =============================================================================
; BASIC line input obtains an edited paragraph through the editor/logical input path, stores it in
; BUFFER, and then tokenizes it into COMMAND. The same route serves immediate commands and
; numbered program lines.
; The editor's character input is stateful: an initial call starts a paragraph, subsequent calls
; can return more characters, and a terminating RETURN completes the paragraph. The caller must
; honor the editor's continuation and error status rather than treating every return as a complete
; line.
; CTRL+ESC sets STOP-FLAG and aborts the current input/execution path. End-of-file and device
; errors are returned as status values and are converted to BASIC errors or a controlled retry by
; the higher-level INPUT routine.
; INPUT parses comma-separated fields according to the destination symbol type. Numeric fields
; accept signed decimal/exponent syntax and are converted through ASCII_TO_FP; string fields
; retain character data subject to the destination capacity and quoting rules.
; The input parser assigns each field before requesting the next one. Missing fields, excess
; variables, malformed numbers, type mismatches, and a device-level failure are distinct cases
; even when the user-visible recovery is another input prompt.

; =============================================================================
; ERROR MODEL, MESSAGES, AND STOP
; =============================================================================
; RST 08H is the BASIC error gateway. A code may follow the RST instruction in ROM, or a caller
; may enter the alternate gateway with the code already in A. Code zero is a no-error return for
; the latter path.
; The general handler unwinds the active interpreter context, selects the appropriate output
; class, prints the error prefix and message, and appends line context when a stored program was
; running. It then restores a safe immediate-command state or leaves the program stopped.
; Messages are stored compactly as code/length/text records. Shared fragments such as Cannot, No,
; Bad, Argument, and missing are combined with token-specific text, so the byte table is not a
; simple array of null-terminated C strings.
; The BASIC table includes errors for unrecognized input, missing lines or arguments, bad
; arguments/subscripts, no memory, divide by zero, overflow, type mismatch, duplicate
; declarations, file failures, and BASIC corruption. Device and extension codes may use a separate
; system-error presentation.
; CHECK_STOP_FLAG polls 0B16H. When set, STOP clears the flag, records the current execution
; context, prints STOP and the current line, and returns through the same resumable machinery used
; by CONTINUE. A STOP is therefore a controlled interpreter transition, not a CPU reset.

; =============================================================================
; DIRECT CALLS, EXTENSIONS, AND CAVEATS
; =============================================================================
; The page-0 RAM gateway contains the copied BASIC error entries, the RST18 dispatcher entry, and
; the extension/function-call forwarding code. These addresses are initialized at startup and
; should be treated as gateways rather than immutable ROM routines.
; EXT selects one of seven user subroutine slots in USRTAB at 0021H-002EH. The table holds
; little-endian addresses; BASIC can pass values in HL, DE, and BC, and a user routine must return
; with RET. The slot contents are cleared or reinitialized by BASIC setup operations.
; USR(address [, parameter]) enters machine code at the requested address with the parameter in HL
; and interprets the returned HL as the numeric result. The call crosses the BASIC numeric
; conversion boundary, so a routine should preserve the required interpreter state and return a
; valid signed integer result.
; RST18 is suitable for compact numeric helpers when the caller owns a valid BASIC stack frame.
; RST30 is suitable for OS/device services when the caller follows the function-byte and A-status
; contract. Neither interface guarantees that arbitrary RAM pointers survive program edits, NEW,
; LOMEM, or symbol-table compaction.
; ROM overlays and extension mappings matter at every direct-call boundary. A routine reached
; through a page switch may return with a different mapping expectation than it had on entry; use
; the current ROM listing and the gateway code as the authority for exact paging, register
; preservation, and re-entry behavior.
; When extending this reference, prefer semantic invariants and data-layout diagrams over copying
; listing prose. Keep byte-level labels in the address-local annotation fragments and use this
; sectioned file for the cross-routine contracts that remain useful outside one disassembly page.

; =============================================================================
; SYMBOLS USED BY THIS LISTING
; =============================================================================
; U0 RAM cells and system variables referenced below. Names follow the workspace notes
; above; addresses whose meaning is not documented stay numeric in the code.
P_SAVE             EQU 0003H              ; saved port-02 page map (written by every page switch)
RST18_OP_JP        EQU 0015H              ; JP opcode patched by the RST 18H dispatcher
RST30_A_ENTRY      EQU 001BH              ; RAM stub: RST 30H with the function code taken from A
RST30_CALL         EQU 001EH              ; CALL here: RST 30H with the function in RST30_A_FN
RST30_A_FN         EQU 001FH              ; function byte patched into the RST30_A_ENTRY stub
USRTAB             EQU 0021H              ; seven USR/EXT subroutine addresses
SOUND_VOLUME       EQU 002CH              ; SOUND volume (in USRTAB entry 5)
SOUND_DURATION     EQU 002DH              ; SOUND duration, 20 ms units (USRTAB entry 6)
PORT06_MIRROR      EQU 0B13H              ; copy of port 06: STROBE, volume, colour mode
TONE_REPLACE       EQU 0B15H              ; FFH: a new tone replaces the current one
STOP_FLAG          EQU 0B16H              ; FFH after CTRL+ESC (cooperative break)
PAINT_STACK_MIN    EQU 0B17H              ; lowest stack address PAINT may use
TIME               EQU 0B1DH              ; software clock incremented by the interrupt
L_MODE             EQU 0B4BH              ; first of the video variables SET writes
INK                EQU 0B4DH              ; logical ink colour
PAPER              EQU 0B4EH              ; logical paper colour
BORDER             EQU 0B4FH              ; border colour (I.G.R.B in bits 7,5,3,1)
CAS_BUFFER         EQU 0B6BH              ; cassette mode: 00H unbuffered, FFH buffered
VALUE_TYPE         EQU 1701H              ; pending value type: 01H string, 03H number
COND_FLAG          EQU 1702H              ; conditional-execution flag
RST18_ARG          EQU 1704H              ; A as passed to the current RST 18H operation
FUNC_CLASS         EQU 1705H              ; function class
AUTORUN            EQU 1707H              ; FFH: autorun pending
SYMBOL_TYPE        EQU 1708H              ; symbol type
RND_STATE          EQU 1709H              ; RND generator state
CUR_LINE           EQU 170CH              ; current program line pointer
NEXT_LINE          EQU 170EH              ; next program line pointer
NEXT_STMT          EQU 1710H              ; next statement pointer
DATA_LINE          EQU 1712H              ; DATA line pointer
DATA_PTR           EQU 1714H              ; DATA byte pointer
INPUT_PTR          EQU 1716H              ; INPUT data pointer
RST18_NEXT         EQU 1718H              ; next RST 18H bytecode byte
BASIC_SP           EQU 171AH              ; BASIC stack pointer snapshot
INT_BCD_PTR        EQU 171CH              ; INTEGER_TO_STACK: start of its BCD accumulator
FP_DIV_DIVISOR     EQU 171CH              ; FP_DIV: address of the divisor (same cell)
RST18_HL           EQU 171EH              ; HL passed between RST 18H operations
VLOMEM             EQU 1720H              ; low-memory/base boundary
TEXT_START         EQU 1722H              ; start of the BASIC program
SYMBOL_END         EQU 1724H              ; end of the chained symbol area
SYMBOL_TOP         EQU 1726H              ; next free symbol byte
SYMBOL_NAME_PTR    EQU 1728H              ; name being looked up (SYMBOL_LOOKUP, SYMBOL_CREATE)
SOUND_PITCH        EQU 172AH              ; current sound PITCH
USING_FORMAT       EQU 172EH              ; PRINT USING: next format byte
USING_END          EQU 1730H              ; PRINT USING: end of the format string
INPUT_BUFFER       EQU 1831H              ; INPUT buffer
NUMBER_TEXT        EQU 1930H              ; FP_TO_ASCII output: length, then text
SET_PARAMS         EQU 1941H              ; SET: RST 30H parameter block (string form at -2)
FP_X               EQU 19C0H              ; floating-point work register X
FP_Y               EQU 19C7H              ; floating-point work register Y
FILE_NAME          EQU 19CEH              ; default counted file name for OPEN, LOAD, SAVE
CAS_HEADER         EQU 19DFH              ; cassette header workspace
BASIC_RAM_START    EQU 19EFH              ; first byte after the ROM workspace

; SYS ROM routines and tables defined in TVC12_D4.64K.asm; both halves of the SYS bank are
; visible together whenever SYS is mapped.
NUMBERED_FP_CONSTANTS          EQU C111H
FP_CONST_PI_2                  EQU C206H
FP_CONST_PI_3                  EQU C20DH
FP_CONST_PI_6                  EQU C214H
BASIC_READY                    EQU DADAH
RUN_STATEMENT                  EQU DB81H
STATEMENT_END                  EQU DBB1H
STATEMENT_END_A                EQU DBB4H
BASIC_REM_ENTRY                EQU DBBBH
BASIC_FREE_SPACE               EQU DCC9H
DELETE_BYTES                   EQU DCE9H
BASIC_WORKSPACE_INIT           EQU DCFCH
BASIC_PRINT_LINE               EQU DD2DH
FIND_PROGRAM_END               EQU DD41H
CLEAR_PROGRAM                  EQU DE10H
RUN_PROGRAM                    EQU DE23H
RUN_FROM_LINE                  EQU DE29H
BASIC_KEYWORD_TABLE            EQU DE6DH

ORG E000H, SYS0, 2000H

    DB B1H, DBH                           ; operand bytes of the instruction at DFFFH, which starts in the previous ROM chip

; =============================================================================
; BASIC STATEMENTS
; =============================================================================
; Statement handlers from DEF to VERIFY. RUN_STATEMENT (D4) reads the keyword
; token, takes the handler from BASIC_STATEMENT_JUMP_TABLE (D4) and jumps to
; it with the Z80 stack reset. For keywords below FBH it first calls
; GET_TOKEN, so a handler starts with:
;
;   A, B'   the first item after the keyword, as GET_TOKEN codes it: 01H/03H
;           a string/numeric variable (C' = its type), 02H a number or 00H a
;           quoted string (already pushed), 80H-FDH a token, FEH/FFH the end
;   flags   Z if that item is ":"; NC if it is ":" or the end of the line
;   HL'     the program text just after that item
;
; A statement that starts with anything below CAH is an assignment without
; LET (BASIC_IMPLICIT_LET). Handlers finish through:
;
;   STATEMENT_END    take the current token from B', then
;   STATEMENT_END_A  A must be ":" (run the next statement) or "!"/the end of
;                    the line (next line); anything else is error 01H
;   RUN_STATEMENT    with the alternate set active and HL -> the statement
;                    to run next (used by IF, NEXT, RETURN and DEF)
;
; BASIC stack frames, found by FIND_STACK_ELEMENT (type byte n, n bytes long;
; offsets from the type byte):
;
;   FOR    2BH (43 bytes): +1 the statement after FOR, +3 the FOR line,
;          +5 the loop variable's address, +7 STEP, +16 18 bytes in which
;          NEXT adds STEP, +34 TO (numbers are 9-byte stack elements)
;   GOSUB  06H: +1 the statement after GOSUB, +3 the GOSUB line, +5 COND_FLAG
;
; COND_FLAG bit 0, set by IF and ON and cleared at the start of each line,
; allows ELSE. ELSE is looked for only as a statement of its own, after ":"
; (checked in the emulator: IF 0 THEN PRINT 1 ELSE PRINT 2 prints nothing,
; IF 0 THEN PRINT 1:ELSE PRINT 2 prints 2).

; -----------------------------------------------------------------------------
; DEF name(parameters)=expression
; -----------------------------------------------------------------------------
; Run in a program, DEF turns the new name into a function symbol (type bit
; 2) whose value is the address of the DEF line and the text pointer just
; after the name; CALL_DEF_FUNCTION evaluates the definition from there. As a
; command DEF defines nothing. Either way the rest of the statement is
; skipped. The name must be new: running the same DEF line twice (GOTO back
; to it) gives error 0FH, Variable declared twice (checked in the emulator).
; -----------------------------------------------------------------------------

BASIC_DEF:
    AND 81H                             ; keep the variable bit, clear the token bit
    CP 01H                              ; 01H/03H: a name
    JP NZ,ERROR_NOT_UNDERSTOOD
    BIT 2,(IX+00H)                      ; running a program?
    JR Z,DEF_SKIP_BODY                  ; no (a command): only skip the definition
    EXX
    PUSH HL                             ; HL' -> after the name
    PUSH DE                             ; DE' -> the symbol's value (GET_TOKEN)
    EXX
    POP HL                              ; HL -> value
    DEC HL                              ; HL -> type byte
    BIT 7,(HL)                          ; a newly created symbol?
    JR Z,ERROR_DECLARED_TWICE           ; no: Variable declared twice
    RES 7,(HL)                          ; no longer new
    SET 2,(HL)                          ; a DEF function
    INC HL
    LD DE,(CUR_LINE)                    ; address of this line
    LD (HL),E                           ; value +0: the DEF line
    INC HL
    LD (HL),D
    INC HL
    POP DE
    LD (HL),E                           ; value +2: the text after the name
    INC HL
    LD (HL),D
    INC HL
    LD (SYMBOL_TOP),HL                  ; the symbol ends here

DEF_SKIP_BODY:
    EXX
    LD C,01H                            ; C = open "(" count (DEC C below makes it 0)

DEF_CLOSE_PAREN:
    DEC C
    DB 3EH                              ; = LD A,0CH when run from here, hiding the INC C below

DEF_OPEN_PAREN:
    INC C

DEF_SCAN:
    LD A,(HL)
    CP FEH                              ; "!" or the end of the line
    JP NC,DEF_DONE
    INC HL
    CP 96H                              ; "("
    JR Z,DEF_OPEN_PAREN
    CP 95H                              ; ")"
    JR Z,DEF_CLOSE_PAREN
    CP FDH                              ; ":"
    JR NZ,DEF_SCAN
    INC C                               ; outside all brackets?
    DEC C
    JR NZ,DEF_SCAN                      ; no: the ":" belongs to the expression

DEF_DONE:
    JP RUN_STATEMENT                    ; run the next statement

ERROR_DECLARED_TWICE:
    RST 08H
    DB 0FH                                ; error code 0FH: Variable declared twice

; -----------------------------------------------------------------------------
; DIM name(n1[,n2...])[*length] [,...]   DIM name$*length
; -----------------------------------------------------------------------------
; Each name must be new or a built-in name (then a variable shadows it). An
; array's value is a dimension count byte, one 2-byte size (n + 1) per
; dimension, then the elements: zero numbers, or empty strings of capacity
; *length (default 18, at most 254). Arrays of 32768 or more elements give
; error 06H. DIM S$*n without subscripts only sets the capacity of the plain
; string S$; assigning a longer string to it then gives Overflow (DIM B$*3:
; B$="HELLO" in the emulator).
; -----------------------------------------------------------------------------

DIM_NEXT_ARRAY:
    CALL GET_TOKEN                      ; the name after ","

BASIC_DIM:
    OR A                                ; a token, not a name
    JP M,ERROR_NOT_UNDERSTOOD
    BIT 0,A                             ; bit 0 clear: a number or string
    JP Z,ERROR_NOT_UNDERSTOOD
    EXX
    LD A,C                              ; new (bit 7) or built-in (bit 3)?
    AND 88H
    JR Z,ERROR_DECLARED_TWICE           ; neither: Variable declared twice
    AND 08H                             ; built-in: create a variable of that name
    CALL NZ,SYMBOL_CREATE_VALUE
    DEC DE                              ; DE -> type byte
    LD A,(DE)
    XOR 81H                             ; not new, and an array (bit 0)
    LD (VALUE_TYPE),A                   ; VALUE_TYPE = the array's type
    LD (DE),A
    INC DE
    LD A,FFH                            ; the dimension count, FFH + 1 per subscript
    LD (DE),A
    PUSH DE                             ; keep its address
    INC DE
    LD (SYMBOL_TOP),DE                  ; the sizes follow
    EXX
    CALL GET_TOKEN                      ; the token after the name
    BIT 1,(IX+01H)                      ; numeric (VALUE_TYPE bit 1): subscripts
    JR NZ,DIM_SUBSCRIPTS
    CP A8H                              ; "*": a plain string's capacity
    JR NZ,DIM_SUBSCRIPTS
    CALL STACK_NUMBER_TO_BYTE           ; the capacity, 0-255
    INC A                               ; 255 is not allowed
    JR Z,DIM_CHECK_LENGTH
    DEC A
    LD C,A                              ; C = capacity
    POP HL
    LD (SYMBOL_TOP),HL                  ; drop the dimension count
    DEC HL
    RES 0,(HL)                          ; not an array after all
    CALL INIT_STRING_SYMBOL             ; an empty string of capacity C

DIM_AFTER_ARRAY:
    EXX
    LD A,B
    EXX
    CP A4H                              ; ","
    JR Z,DIM_NEXT_ARRAY                 ; another name
    JP STATEMENT_END_A

DIM_SUBSCRIPTS:
    LD A,96H                            ; "("
    CALL EXPECT_TOKEN
    SCF

DIM_NEXT_SUBSCRIPT:
    CALL NC,GET_TOKEN                   ; the next subscript after ","
    CALL EVAL_INTEGER                   ; HL = highest index
    JP M,ERROR_BAD_ARGUMENT             ; negative: Bad argument
    INC HL                              ; size = index + 1
    EX DE,HL
    LD HL,(SYMBOL_TOP)                  ; store the size at SYMBOL_TOP
    LD (HL),E
    INC HL
    LD (HL),D
    INC HL
    LD (SYMBOL_TOP),HL
    EX DE,HL
    CALL INTEGER_TO_STACK               ; push it
    POP HL
    INC (HL)                            ; one more dimension
    PUSH HL
    CALL NZ,FP_MUL                      ; count *= size (not for the first one)
    EXX
    LD A,B
    EXX
    CP A4H                              ; ","
    JR Z,DIM_NEXT_SUBSCRIPT
    LD A,95H                            ; ")"
    CALL EXPECT_TOKEN
    POP HL
    INC (HL)                            ; the dimension count
    BIT 1,(IX+01H)                      ; numeric array: elements are numbers
    JR NZ,DIM_ALLOCATE
    CP A8H                              ; "*": the element capacity
    LD A,12H                            ; default capacity 18
    CALL Z,STACK_NUMBER_TO_BYTE
    INC A                               ; 255 is not allowed

DIM_CHECK_LENGTH:
    JP Z,ERROR_BAD_ARGUMENT
    DEC A
    LD C,A                              ; C = capacity

DIM_ALLOCATE:
    PUSH BC
    RST 18H
    DB 0CH                              ; DUP
    DB 85H, 26H                         ; CONST 38: 32768 (last)
    CALL FP_COMPARE                     ; element count >= 32768?
    JP P,ERROR_NO_MEMORY                ; yes: No memory
    CALL STACK_NUMBER_TO_INTEGER        ; HL = element count
    POP BC

DIM_INIT_ELEMENT:
    PUSH HL
    CALL INIT_VALUE_BY_TYPE             ; a zero number or an empty string, at SYMBOL_TOP
    POP HL
    DEC HL                              ; next element
    LD A,L
    OR H
    JR NZ,DIM_INIT_ELEMENT
    JR DIM_AFTER_ARRAY                  ; then "," or the end

; ELSE: reached only after a THEN branch that ran (or an ON target), so the
; rest of the line is skipped. Without IF or ON on the line: error 01H.

BASIC_ELSE:
    BIT 0,(IX+02H)                      ; ELSE allowed on this line?
    JP Z,ERROR_NOT_UNDERSTOOD
    JP BASIC_REM_ENTRY                  ; skip the rest of the line

; END: clear the next-line pointer and return to the command prompt.

BASIC_END:
    LD HL,0000H
    LD (NEXT_LINE),HL
    JP BASIC_READY                      ; "ok" and the command loop

; -----------------------------------------------------------------------------
; EXT n [,hl [,de [,bc]]]
; -----------------------------------------------------------------------------
; Calls USR/EXT routine n (0-6) from USRTAB with HL, DE and BC set to the
; optional arguments (16-bit, unsigned); registers without an argument hold
; leftovers. The routine returns to STATEMENT_END. An entry of 0000H does
; nothing (EXT 3 in the emulator). USRTAB entries 5 and 6 overlap
; SOUND_VOLUME (002CH) and SOUND_DURATION (002DH), which SOUND writes.
; -----------------------------------------------------------------------------

BASIC_EXT:
    CALL EVAL_BYTE                      ; n
    CP 07H                              ; 0-6, else Bad argument
    JP NC,ERROR_BAD_ARGUMENT
    ADD A,A                             ; offset 2n
    PUSH AF
    EXX
    LD A,B
    EXX
    CP A4H                              ; ","
    JR NZ,EXT_CALL
    CALL EVAL_INTEGER_NEXT              ; the first argument
    EX DE,HL                            ; DE = first
    CP A4H
    JR NZ,EXT_CALL
    CALL EVAL_INTEGER_NEXT              ; HL = second
    CP A4H
    JR NZ,EXT_CALL
    PUSH HL
    CALL EVAL_INTEGER_NEXT              ; the third
    LD C,L
    LD B,H                              ; BC = third
    POP HL                              ; HL = second

EXT_CALL:
    EX (SP),HL                          ; keep the second; H = 2n
    PUSH DE                             ; keep the first
    LD E,H
    LD D,00H                            ; DE = 2n
    LD HL,USRTAB                        ; HL -> USRTAB entry n
    ADD HL,DE
    LD E,(HL)
    INC HL
    LD D,(HL)
    LD A,D
    OR E
    JP Z,STATEMENT_END                  ; no routine: do nothing
    LD (RST18_OP_JP+1),DE               ; patch the JP at 0015H
    POP DE                              ; DE = first
    LD HL,STATEMENT_END                 ; the routine returns to STATEMENT_END
    EX (SP),HL                          ; HL = second
    EX DE,HL                            ; HL = first, DE = second
    JP RST18_OP_JP                      ; JP routine

; -----------------------------------------------------------------------------
; FOR v=start TO end [STEP step]
; -----------------------------------------------------------------------------
; Stores the start value in the numeric variable v and pushes a 43-byte FOR
; frame (see BASIC STATEMENTS). The body always runs at least once: NEXT does
; the test (FOR I=1 TO 0 runs once in the emulator). The FOR must be the last
; statement of its own line's part: after STEP only ":" or the end may follow.
; -----------------------------------------------------------------------------

BASIC_FOR:
    CP 03H                              ; a numeric variable?
    JR Z,FOR_VARIABLE
    AND 82H                             ; a string variable is Type mismatch
    JP NZ,ERROR_NOT_UNDERSTOOD          ; anything else is error 01H
    RST 08H
    DB 0EH                                ; error code 0EH: Type mismatch

FOR_VARIABLE:
    CALL VARIABLE_ADDRESS               ; HL = the variable's address
    LD A,9AH                            ; "="
    CALL EXPECT_TOKEN
    CALL CHECK_MEMORY_256               ; room for the frame
    PUSH HL
    CALL EVAL_NUMERIC_EXPRESSION        ; the start value
    POP HL
    PUSH HL
    CALL STORE_NUMBER_VAR               ; store it in the variable
    LD A,B4H                            ; TO
    CALL EXPECT_TOKEN
    CALL EVAL_NUMERIC_EXPRESSION        ; the end value
    LD DE,FFEEH                         ; leave 18 bytes above STEP
    ADD IY,DE
    CP B8H                              ; STEP?
    JR Z,FOR_STEP
    EX AF,AF'
    LD HL,0001H                         ; no: STEP 1
    CALL INTEGER_TO_STACK
    EX AF,AF'
    SCF

FOR_STEP:
    CALL NC,EVAL_NUMERIC_EXPRESSION_NEXT; the STEP value
    CP FDH                              ; ":" or the end of the line
    JP C,ERROR_NOT_UNDERSTOOD
    PUSH IY                             ; HL = IY, the STEP value
    POP HL
    POP DE                              ; DE = the variable's address
    DEC HL
    LD (HL),D
    DEC HL
    LD (HL),E                           ; +5: the variable
    LD DE,(CUR_LINE)                    ; the FOR line
    DEC HL
    LD (HL),D
    DEC HL
    LD (HL),E                           ; +3: the line
    EXX
    PUSH HL                             ; HL' -> the next statement
    EXX
    POP DE
    DEC HL
    LD (HL),D
    DEC HL
    LD (HL),E                           ; +1: where the loop body starts
    DEC HL
    LD (HL),2BH                         ; type 2BH, 43 bytes
    PUSH HL
    POP IY                              ; IY -> the frame
    JP STATEMENT_END                    ; check the end of the statement

; INPUT interrupted by CTRL+ESC (A = F5H): back up to the INPUT keyword so
; that CONTINUE repeats it, then stop. Other line-input errors (A = ECH, a
; pending tape error) are raised by RST 10H.

INPUT_BREAK:
    CP F5H                              ; CTRL+ESC?
    RST 10H                             ; no: raise error A
    EXX

INPUT_FIND_KEYWORD:
    DEC HL
    LD A,(HL)
    CP ECH                              ; the INPUT token
    JR NZ,INPUT_FIND_KEYWORD
    JP STOP_STATEMENT                   ; stop; CONTINUE runs INPUT again

; -----------------------------------------------------------------------------
; INPUT [#n:|PROMPT string:] variable [,variable...]
; -----------------------------------------------------------------------------
; Prints the prompt ("? " by default) when the channel is the editor, reads
; one line and assigns its comma-separated items to the variables in turn.
; A prompt or channel must be followed by ":" (INPUT PROMPT "Q",A is error
; 01H in the emulator). Numbers are read like VAL: an answer of ABC gives 0,
; and variables left without an item get 0 or "" (INPUT A,B answered with 5
; gives 5 and 0) - both checked in the emulator.
;
; INPUT shares the assignment loop with READ; Cy in AF' selects READ.
; -----------------------------------------------------------------------------

BASIC_INPUT:
    EX AF,AF'                           ; Cy' set: no prompt or channel seen yet
    SCF
    EX AF,AF'
    LD HL,INPUT_DEFAULT_PROMPT          ; the default prompt
    LD (IX+05H),20H                     ; channel: the editor
    SCF                                 ; the first item is already read

INPUT_ITEM:
    CALL NC,GET_TOKEN
    CP BAH                              ; PROMPT?
    JR NZ,INPUT_CHANNEL                 ; no: "#n" or a variable
    CALL GET_TOKEN
    CALL EVAL_STRING_EXPRESSION         ; the prompt string
    PUSH IY
    CALL DISCARD_STRING                 ; drop it (its bytes stay in place)
    POP HL
    INC HL                              ; HL -> the prompt's length byte
    EXX
    LD A,B                              ; the token after it
    EXX

INPUT_AFTER_PROMPT:
    EX AF,AF'
    OR A                                ; Cy' clear: a prompt or channel was seen
    EX AF,AF'
    CP A4H                              ; ","
    JR Z,INPUT_ITEM                     ; another prompt or channel
    CP FDH                              ; ":"
    JR Z,INPUT_SKIP_COLON               ; the variables follow
    JR NC,INPUT_READ_LINE               ; end of the statement: read a line, assign nothing

INPUT_SYNTAX_ERROR:
    RST 08H
    DB 01H                                ; error code 01H: Not understood

INPUT_CHANNEL:
    CALL CHANNEL_DEFAULT_ED             ; "#n"?
    JR Z,INPUT_AFTER_PROMPT             ; yes
    EX AF,AF'
    JR NC,INPUT_SYNTAX_ERROR            ; a variable directly after a prompt

INPUT_SKIP_COLON:
    CALL NC,GET_TOKEN                   ; skip the ":"

INPUT_READ_LINE:
    LD A,(FUNC_CLASS)                   ; the editor?
    CP 20H
    CALL Z,PRINT_LENGTH_TEXT            ; print the prompt
    RST 30H                             ; input starts after the prompt
    DB 24H                                ; RST 30H fn 24H: editor 4 -> CU_FIX
    CALL BASIC_LINE_INPUT               ; read a line into INPUT_BUFFER
    JR NZ,INPUT_BREAK                   ; not ended by RETURN
    INC HL                              ; HL -> the first character
    LD (INPUT_PTR),HL
    DB F6H                              ; = OR 37H here: Cy clear (INPUT), hiding the SCF below

; -----------------------------------------------------------------------------
; READ variable [,variable...]
; -----------------------------------------------------------------------------
; Takes the next item from the DATA statements: DATA_PTR points into the
; current one (0000H after RESTORE), DATA_LINE at its line. DATA text is
; stored as typed; "!" ends a line's data. A string item may be quoted. A
; number item that is not a number, or text left after an item, is error
; 0CH, Cannot READ; running out of DATA is error 07H.
;
; INPUT joins at READ_NEXT_VARIABLE with Cy' clear and HL' at the first
; variable; its items come from INPUT_PTR instead.
; -----------------------------------------------------------------------------

BASIC_READ:
    SCF                                 ; Cy': READ
    EX AF,AF'
    EXX
    LD A,B                              ; A = the first item after READ
    EXX
    SCF                                 ; already read

READ_NEXT_VARIABLE:
    CALL NC,GET_TOKEN                   ; the item after ","
    CP FDH                              ; ":" or the end: done
    JP NC,STATEMENT_END_A
    AND 81H
    CP 01H                              ; a variable?
    JP NZ,ERROR_NOT_UNDERSTOOD
    EX AF,AF'
    JR NC,READ_ASSIGN                   ; INPUT
    LD HL,(DATA_PTR)                    ; the READ position
    LD A,L
    OR H
    JR Z,READ_LINE_START                ; none yet: start at DATA_LINE

READ_SKIP_SPACES:
    LD A,(HL)
    INC HL
    CP 20H
    JR Z,READ_SKIP_SPACES
    DEC HL
    CP 21H                              ; "!": the rest of the line is a comment
    JR Z,READ_NEXT_LINE
    CP FDH                              ; a data character: read the item
    JR C,READ_ASSIGN

READ_NEXT_STATEMENT:
    EXX
    PUSH HL
    PUSH DE
    PUSH BC
    CALL FIND_STATEMENT_KEYWORD         ; the next statement with a keyword
    EXX
    POP BC
    POP DE
    POP HL
    EXX
    INC HL                              ; past the keyword

READ_CHECK_DATA:
    CP FBH                              ; DATA?
    JR Z,READ_SKIP_SPACES
    CP FEH                              ; end of the line?
    JR C,READ_NEXT_STATEMENT            ; no: keep looking

READ_NEXT_LINE:
    LD HL,(DATA_LINE)
    LD E,(HL)
    LD D,00H                            ; DE = length
    ADD HL,DE                           ; the next line
    LD (DATA_LINE),HL

READ_LINE_START:
    LD HL,(DATA_LINE)
    LD A,(HL)
    OR A                                ; length 0: the end of the program
    JR Z,ERROR_NO_DATA                  ; No DATA
    INC HL
    INC HL
    INC HL                              ; HL -> the line's text

READ_LINE_SPACES:
    LD A,(HL)
    INC HL
    CP 20H
    JR Z,READ_LINE_SPACES
    JR READ_CHECK_DATA                  ; is its first statement DATA?

ERROR_NO_DATA:
    RST 08H
    DB 07H                                ; error code 07H: No DATA

READ_ASSIGN:
    EX AF,AF'
    PUSH HL                             ; the item's address
    EXX
    PUSH BC
    CALL VARIABLE_ADDRESS_ALT           ; HL = the variable's address
    POP BC
    BIT 1,C                             ; numeric?
    EX (SP),HL                          ; HL = item, (SP) = variable
    JR NZ,READ_NUMBER
    CALL STRING_TO_STACK                ; push the string item
    EX (SP),HL
    CALL STORE_STRING_VAR               ; store it
    JR READ_ADVANCE

ERROR_CANNOT_READ:
    RST 08H
    DB 0CH                                ; error code 0CH: Cannot READ

READ_NUMBER:
    CALL CHECK_MEMORY_256
    CALL ASCII_TO_FP                    ; convert the item
    EX AF,AF'
    JR NC,INPUT_NUMBER                  ; INPUT: VAL rules
    EX AF,AF'
    JR NC,ERROR_CANNOT_READ             ; READ: not a number
    RLA
    JP C,ERROR_OVERFLOW                 ; the number overflowed
    JR READ_STORE_NUMBER

INPUT_NUMBER:
    EX AF,AF'
    PUSH HL
    CALL VAL_CHECK_OVERFLOW             ; not a number: 0; overflow: the largest number
    POP HL

READ_STORE_NUMBER:
    EX (SP),HL
    CALL STORE_NUMBER_VAR               ; store it in the variable

READ_ADVANCE:
    POP HL                              ; HL -> after the item
    EX AF,AF'
    JR NC,INPUT_ADVANCE                 ; INPUT
    EX AF,AF'

READ_AFTER_ITEM:
    LD A,(HL)
    INC HL
    CP 20H
    JR Z,READ_AFTER_ITEM
    CP 2CH                              ; ","
    JR Z,READ_SAVE_POINTER              ; the next item
    DEC HL
    CP 21H                              ; "!"
    JR Z,READ_SAVE_POINTER
    BIT 7,(HL)                          ; a token (":" or the end of the line)?
    JP Z,ERROR_CANNOT_READ              ; no: text after the item

READ_SAVE_POINTER:
    LD (DATA_PTR),HL                    ; for the next READ

    JR READ_NEXT_ITEM

INPUT_ADVANCE:
    EX AF,AF'

INPUT_SKIP_ITEM:
    LD A,(HL)
    INC HL
    CP 2CH                              ; past the next ","
    JR Z,INPUT_SAVE_POINTER
    INC A                               ; or up to the FFH line end
    JR NZ,INPUT_SKIP_ITEM
    DEC HL                              ; stay on the FFH

INPUT_SAVE_POINTER:
    LD (INPUT_PTR),HL

READ_NEXT_ITEM:
    EXX
    LD A,B                              ; the token after the variable
    EXX
    CP FDH                              ; ":" or the end: done
    JP NC,STATEMENT_END_A
    CP A4H                              ; ","
    JP Z,READ_NEXT_VARIABLE
    RST 08H
    DB 01H                                ; error code 01H: Not understood

INPUT_DEFAULT_PROMPT:
    DB 02H, 3FH, 20H                    ; the default INPUT prompt "? " (counted)

; -----------------------------------------------------------------------------
; IF condition THEN statements|line [:ELSE statements|line]
; -----------------------------------------------------------------------------
; The condition is true when its value is not zero. True: run what follows
; THEN; a line number there is a GOTO. A later ELSE then skips the rest of
; the line (BASIC_ELSE). False: look through the following statements of the
; line for ELSE and run what follows it, else go on with the next line.
; -----------------------------------------------------------------------------

BASIC_IF:
    SET 0,(IX+02H)                      ; allow ELSE on this line
    CALL EVAL_NUMERIC_EXPRESSION        ; the condition
    LD A,(IY+06H)                       ; first mantissa byte: zero only for 0
    OR A
    EX AF,AF'                           ; keep Z (false)
    CALL DISCARD_NUMBER                 ; drop it
    EXX
    PUSH HL                             ; HL -> after THEN
    EXX
    POP HL
    LD A,B5H                            ; THEN
    CALL EXPECT_TOKEN                   ; and read the item after it
    EX AF,AF'
    JR Z,IF_FALSE                       ; false
    EX AF,AF'
    JR IF_THEN_BRANCH

IF_ELSE_BRANCH:
    INC HL                              ; HL -> after ELSE
    PUSH HL
    EXX
    POP HL
    EXX
    CALL GET_TOKEN                      ; the item after ELSE

IF_THEN_BRANCH:
    CP 02H                              ; a number?
    JP Z,BASIC_GOTO                     ; yes: GOTO it
    JP RUN_STATEMENT                    ; no: run the statement at HL

IF_FALSE:
    LD IY,(BASIC_SP)                    ; drop a line number THEN pushed

IF_FIND_ELSE:
    CALL FIND_STATEMENT_KEYWORD         ; the next statement with a keyword
    CP F4H                              ; ELSE?
    JR Z,IF_ELSE_BRANCH
    CP FEH                              ; the end of the line?
    JP NC,BASIC_REM_ENTRY               ; yes: next line
    PUSH HL                             ; HL' -> that statement
    EXX
    POP HL
    EXX
    JR IF_FIND_ELSE

; -----------------------------------------------------------------------------
; ON n GOTO|GOSUB line1 [,line2...] [:ELSE statements|line]
; -----------------------------------------------------------------------------
; Jumps to the nth line of the list. When n is 0 or past the end of the list
; the ELSE branch runs; without one, error 04H, Bad argument (ON 5 GOTO 10 in
; the emulator). ON GOSUB returns to the statement after the ON.
; -----------------------------------------------------------------------------

BASIC_ON:
    SET 0,(IX+02H)                      ; allow ELSE on this line
    CALL EVAL_BYTE                      ; n, 0-255
    LD B,A                              ; B = n
    EXX
    LD A,B                              ; the token after n
    EXX
    CP EFH                              ; GOTO
    JR Z,ON_GOTO
    CP F0H                              ; GOSUB?
    JR NZ,ON_SYNTAX_ERROR
    CALL ON_SELECT_LINE                 ; select the line
    CALL POP_LINE_NUMBER_FIND           ; HL -> that line
    LD IY,(BASIC_SP)                    ; drop the line numbers
    PUSH HL
    CALL NEXT_STATEMENT_HL              ; HL -> the statement after ON
    EX DE,HL                            ; DE = return point
    POP HL                              ; HL = the line
    JR GOSUB_PUSH_FRAME                 ; push a GOSUB frame

ON_SELECT_LINE:
    CALL GET_TOKEN                      ; push the next line number
    DEC B                               ; the nth one?
    RET Z                               ; yes
    EXX
    PUSH HL
    EXX
    POP HL                              ; HL -> after it
    CALL GET_TOKEN                      ; the token after it
    JR NC,ON_OUT_OF_RANGE               ; the end of the list: n out of range
    CP A4H                              ; ","
    JR Z,ON_SELECT_LINE

ON_SYNTAX_ERROR:
    RST 08H
    DB 01H                                ; error code 01H: Not understood

ON_OUT_OF_RANGE:
    POP DE                              ; drop the return address
    LD IY,(BASIC_SP)                    ; drop the line numbers

ON_FIND_ELSE:
    EXX
    CALL FIND_STATEMENT_KEYWORD         ; the next statement with a keyword
    CP F4H                              ; ELSE?
    JR Z,IF_ELSE_BRANCH
    CP FEH                              ; the end of the line?
    JP NC,ERROR_BAD_ARGUMENT            ; yes: Bad argument
    PUSH HL                             ; HL' -> that statement
    EXX
    POP HL
    JR ON_FIND_ELSE

; -----------------------------------------------------------------------------
; GOSUB line / GOTO line
; -----------------------------------------------------------------------------
; GOSUB pushes a GOSUB frame (see BASIC STATEMENTS) and jumps like GOTO; the
; GOSUB must be the last statement before ":" or the end of the line. Both
; finish in RUN_FROM_LINE, which also marks the program as running, so they
; work as commands too.
; -----------------------------------------------------------------------------

BASIC_GOSUB:
    CALL POP_LINE_NUMBER_FIND           ; HL -> the target line
    CALL GET_TOKEN                      ; the token after the line number
    JR C,ON_SYNTAX_ERROR                ; more text: error 01H
    EXX
    PUSH HL
    EXX
    POP DE                              ; DE -> the return point

GOSUB_PUSH_FRAME:
    PUSH HL
    CALL CHECK_MEMORY_256               ; room for the frame
    PUSH IY
    POP HL                              ; HL = IY
    DEC HL
    LD A,(COND_FLAG)
    LD (HL),A                           ; +5: COND_FLAG
    LD BC,(CUR_LINE)                    ; the GOSUB line
    DEC HL
    LD (HL),B
    DEC HL
    LD (HL),C                           ; +3
    DEC HL
    LD (HL),D
    DEC HL
    LD (HL),E                           ; +1: the return point
    DEC HL
    LD (HL),06H                         ; type 06H, 6 bytes
    PUSH HL
    POP IY                              ; IY -> the frame
    POP HL                              ; HL -> the target line
    JR GOTO_LINE

ON_GOTO:
    CALL ON_SELECT_LINE                 ; select the line, then GOTO it

; GOTO line: run from that line.

BASIC_GOTO:
    CALL POP_LINE_NUMBER_FIND           ; HL -> the target line
    LD IY,(BASIC_SP)                    ; drop the line number

GOTO_LINE:
    JP RUN_FROM_LINE                    ; run from line HL

; An assignment without LET: back up to the name and read it again.

BASIC_IMPLICIT_LET:
    DEC HL                              ; back to the name
    EXX
    CALL GET_TOKEN

; -----------------------------------------------------------------------------
; [LET] variable[(subscripts)]=expression   [LET] s$(a:b)=string
; -----------------------------------------------------------------------------
; A DEF function name cannot be assigned; a built-in name gets a variable of
; its own. A string slice is replaced by the new string, which may change the
; length: A$="HELLO":A$(2:3)="XYZ" gives HXYZLO (checked in the emulator).
; The result must fit the string's capacity (else Overflow).
; -----------------------------------------------------------------------------

BASIC_LET:
    AND FDH
    CP 01H                              ; a variable?
    JP NZ,ERROR_NOT_UNDERSTOOD
    EXX
    BIT 2,C                             ; a DEF function
    JP NZ,ERROR_NOT_UNDERSTOOD
    BIT 3,C                             ; built-in: create a variable
    CALL NZ,SYMBOL_CREATE_VALUE
    LD (IX+01H),C                       ; VALUE_TYPE = its type
    EXX
    CALL VARIABLE_ADDRESS               ; HL = its address (subscripts read)
    EXX
    LD A,B                              ; A = the token after it
    EXX
    PUSH HL
    CALL LET_VALUE                      ; the new value on the BASIC stack
    POP HL
    CALL STORE_VALUE_VAR                ; store it
    JP STATEMENT_END

LET_VALUE:
    SUB 96H                             ; "(": a string slice
    JR NZ,LET_EQUALS_VALUE
    BIT 1,C                             ; numeric
    JP NZ,ERROR_NOT_UNDERSTOOD
    INC HL                              ; HL -> the current length
    PUSH HL
    LD C,(HL)                           ; C = length, B = 0
    LD B,A
    CALL PARSE_SUBSTRING_RANGE          ; E = from, D = to
    LD A,D
    CP E                                ; an empty range (to < from)?
    JR NC,LET_SLICE_RANGE
    LD A,E
    DEC A                               ; yes: to = from - 1

LET_SLICE_RANGE:
    LD D,A
    LD A,C
    SUB D                               ; A = characters after the slice
    POP HL
    PUSH IY
    PUSH HL
    PUSH DE
    PUSH BC
    JR C,LET_SLICE_VALUE                ; none: nothing to keep
    JR Z,LET_SLICE_VALUE
    ADD HL,BC                           ; HL -> the last character
    LD C,A                              ; BC = how many
    PUSH IY
    POP DE
    DEC DE
    LDDR                                ; push the tail onto the BASIC stack
    INC DE
    PUSH DE
    POP IY                              ; IY -> the tail

LET_SLICE_VALUE:
    CALL LET_EQUALS_VALUE               ; "=" and the new string
    POP BC                              ; C = old length
    POP DE                              ; E = from
    POP HL                              ; HL -> the length byte
    LD A,E
    PUSH IY
    POP DE
    INC DE                              ; DE -> the new string's length byte
    CP 02H                              ; from >= 2: keep the head
    JR C,LET_SLICE_LENGTH
    DEC A                               ; the head is from - 1 characters
    CP C
    JR NC,LET_SLICE_HEAD                ; but at most the old length
    LD C,A

LET_SLICE_HEAD:
    ADD HL,BC                           ; HL -> the last head character
    INC C
    DEC C
    JR Z,LET_SLICE_LENGTH
    LDDR                                ; copy it over the type and length bytes

LET_SLICE_LENGTH:
    POP HL                              ; HL -> past the tail
    DEC HL
    OR A
    SBC HL,DE                           ; length of head + new + tail
    INC H
    DEC H
    JP NZ,ERROR_OVERFLOW                ; 256 or more: Overflow
    INC L
    JP Z,ERROR_OVERFLOW                 ; 255: Overflow
    DEC L
    EX DE,HL
    LD (HL),E                           ; the length
    DEC HL
    LD (HL),01H                         ; a string element
    PUSH HL
    POP IY                              ; IY -> the joined string
    RET

LET_EQUALS_VALUE:
    LD A,9AH                            ; "="
    CALL EXPECT_TOKEN
    JP EVAL_BY_VALUE_TYPE               ; evaluate a string or a number by VALUE_TYPE

; -----------------------------------------------------------------------------
; LOMEM address
; -----------------------------------------------------------------------------
; Moves the program so that it starts at the address (not below VLOMEM) and
; re-initializes the workspace, so all variables are lost (A=5:LOMEM 8000:
; PRINT A prints 0 in the emulator). In a running program the line and text
; pointers move with it.
; -----------------------------------------------------------------------------

BASIC_LOMEM:
    CALL EVAL_INTEGER                   ; HL = the new start
    LD DE,(VLOMEM)
    OR A
    SBC HL,DE
    ADD HL,DE
    JP C,ERROR_BAD_ARGUMENT             ; below VLOMEM: Bad argument
    LD DE,(TEXT_START)
    SBC HL,DE                           ; HL = new - old start
    JP Z,STATEMENT_END_A                ; no change
    PUSH HL                             ; keep the signed distance
    CALL C,NEG_HL                       ; HL = |distance|
    LD C,L                              ; BC = |distance|
    LD B,H
    EX DE,HL                            ; HL = old start
    JR C,LOMEM_MOVE_DOWN                ; moving down
    POP DE                              ; DE = distance
    PUSH DE
    PUSH HL
    INC D
    JP Z,ERROR_BAD_ARGUMENT             ; 65280 or more: Bad argument
    CALL CHECK_MEMORY_DE                ; room above?
    POP HL
    PUSH HL
    CALL BASIC_FREE_SPACE               ; open a gap of BC bytes at the old start
    POP HL
    ADD HL,BC                           ; HL = the new start
    JR LOMEM_SET_TEXT

LOMEM_MOVE_DOWN:
    OR A
    SBC HL,BC                           ; HL = the new start
    PUSH HL
    CALL DELETE_BYTES                   ; delete BC bytes there: the program moves down
    POP HL

LOMEM_SET_TEXT:
    LD (TEXT_START),HL
    POP BC                              ; BC = the signed distance
    BIT 2,(IX+00H)                      ; running?
    JR Z,LOMEM_DONE
    LD HL,(CUR_LINE)                    ; move the line pointer
    ADD HL,BC
    LD (CUR_LINE),HL
    PUSH BC
    EXX
    POP DE
    ADD HL,DE                           ; and the text pointer
    EXX

LOMEM_DONE:
    CALL BASIC_WORKSPACE_INIT           ; clear the variables and the BASIC stack
    JP STATEMENT_END

ERROR_NO_FOR:
    RST 08H
    DB 08H                                ; error code 08H: No FOR

; The loop has ended (its frame is dropped): "," continues with the next
; loop variable, as NEXT J,I.

NEXT_LIST:
    EXX
    LD A,B                              ; the token after the variable
    EXX
    CP A4H                              ; ","
    JP NZ,STATEMENT_END_A
    CALL GET_TOKEN

; -----------------------------------------------------------------------------
; NEXT [variable [,variable...]]
; -----------------------------------------------------------------------------
; Finds the innermost FOR frame, or the one for the named variable (frames of
; inner loops above it are dropped: FOR I=1 TO 2:FOR J=1 TO 3:PRINT I;J;:
; NEXT I prints 1 1 2 1 in the emulator). Adds STEP to the variable and
; compares it with TO. While it has not passed TO the loop body runs again
; from the statement after the FOR; otherwise the frame is dropped.
; -----------------------------------------------------------------------------

BASIC_NEXT:
    SET 2,(IX+00H)                      ; running (also for loops typed as a command)
    JR NC,NEXT_FIND_FRAME               ; no variable: the innermost loop
    CP 03H                              ; a numeric variable?
    JR Z,NEXT_VARIABLE
    AND 82H                             ; not a variable: error 01H
    JP NZ,ERROR_NOT_UNDERSTOOD
    RST 08H
    DB 0EH                                ; error code 0EH: Type mismatch

NEXT_VARIABLE:
    CALL VARIABLE_ADDRESS               ; HL = its address
    EX DE,HL                            ; DE = the address to look for
    DB 21H                              ; = LD HL,09FDH here, hiding the ADD IY,BC below

NEXT_DROP_FRAME:
    ADD IY,BC                           ; drop the frame that did not match
    LD A,2BH
    CALL FIND_STACK_ELEMENT             ; the next FOR frame
    JR C,ERROR_NO_FOR                   ; none: No FOR
    LD C,05H
    ADD HL,BC                           ; HL -> its variable's address
    LD C,2BH                            ; frame size for NEXT_DROP_FRAME
    LD A,(HL)
    CP E
    JR NZ,NEXT_DROP_FRAME               ; not this loop
    INC HL
    LD A,(HL)
    CP D
    JR NZ,NEXT_DROP_FRAME

NEXT_FIND_FRAME:
    LD A,2BH
    CALL FIND_STACK_ELEMENT             ; IY, HL -> the FOR frame
    JR C,ERROR_NO_FOR                   ; none: No FOR
    INC HL
    LD E,(HL)
    INC HL
    LD D,(HL)
    PUSH DE                             ; +1: the loop body
    INC HL
    LD E,(HL)
    INC HL
    LD D,(HL)
    PUSH DE                             ; +3: the FOR line
    INC HL
    LD E,(HL)
    INC HL
    LD D,(HL)
    PUSH DE                             ; +5: the variable
    INC HL
    EX DE,HL                            ; HL -> the variable
    LD DE,0022H
    ADD IY,DE                           ; IY -> TO
    CALL PUSH_NUMBER_VAR                ; push the variable's value
    DEC DE
    LD HL,FFF7H
    ADD HL,DE                           ; HL -> the end of STEP
    LD BC,0009H
    LDDR                                ; copy STEP below it
    INC DE
    PUSH DE
    POP IY                              ; IY -> STEP copy, then the value
    BIT 7,(IY+08H)                      ; STEP negative? (S flag)
    PUSH AF
    CALL FP_ADD                         ; value + STEP
    POP AF
    POP HL                              ; HL -> the variable
    PUSH AF
    PUSH IY
    CALL STORE_NUMBER_VAR               ; store the new value
    POP IY
    CALL FP_COMPARE                     ; compare TO with it; both dropped
    POP BC                              ; C = flags of the STEP test
    POP DE                              ; DE = the FOR line
    POP HL                              ; HL -> the loop body
    LD A,C
    RLA                                 ; Cy = STEP negative
    JR NC,NEXT_TEST_UP
    JR Z,NEXT_LOOP_AGAIN                ; equal: loop again
    JP P,NEXT_LIST                      ; STEP < 0 and value < TO: done
    XOR A                               ; S clear: loop again

NEXT_TEST_UP:
    JP M,NEXT_LIST                      ; STEP >= 0 and value > TO: done

NEXT_LOOP_AGAIN:
    LD (CUR_LINE),DE                    ; back to the FOR line
    LD DE,FFD5H
    ADD IY,DE                           ; keep the frame
    JP RUN_STATEMENT                    ; run the loop body

; OUT port,byte: write an I/O port.

BASIC_OUT:
    CALL EVAL_BYTE                      ; port 0-255
    LD C,A
    LD A,A4H                            ; ","
    CALL EXPECT_TOKEN
    CALL EVAL_BYTE                      ; the byte
    OUT (C),A
    JP STATEMENT_END

; -----------------------------------------------------------------------------
; POKE address,byte
; -----------------------------------------------------------------------------
; Addresses C000H-FFFFH write video RAM (mapped into page 2). Every POKE ends
; by setting the BASIC page map U0 U1 U2 SYS (70H) and enabling interrupts.
; -----------------------------------------------------------------------------

BASIC_POKE:
    CALL EVAL_WORD                      ; HL = address, 0-65535
    LD A,A4H                            ; ","
    CALL EXPECT_TOKEN
    CALL EVAL_BYTE
    LD C,A                              ; C = byte
    CALL VIDEO_ADDRESS_MAP              ; C000H or above: HL -= 4000H, A = map
    JR C,POKE_WRITE                     ; normal memory
    DI
    OUT (02H),A                         ; video RAM in page 2

POKE_WRITE:
    LD (HL),C
    LD A,70H                            ; U0 U1 U2 SYS
    OUT (02H),A
    EI
    JP STATEMENT_END

; -----------------------------------------------------------------------------
; PRINT, OUTPUT and LPRINT
; -----------------------------------------------------------------------------
; [#n] [AT row,col] [USING format$] ... then the items, each followed by
; "," (tab, 09H), ";" (nothing) or TAB(col). A newline follows unless the
; last item ends with "," or ";". LPRINT prints on the printer (class 40H);
; OUTPUT is the same handler as PRINT.
;
; AF' holds the state: bit 0 = USING active, Cy = a newline is due. With
; USING, format literals are printed between items; the numbers and strings
; are formatted by the extension ROM (D7), which returns to
; PRINT_STRING_PADDED or PRINT_DISCARD_NUMBER. The format pointers are
; USING_FORMAT (next format byte) and USING_END; the format string is kept
; in INPUT_BUFFER.
; -----------------------------------------------------------------------------

BASIC_LPRINT:
    LD C,40H                            ; the printer
    DB 11H                              ; = LD DE,200EH here, hiding the LD C,20H below

BASIC_PRINT:
    LD C,20H                            ; the editor
    LD (IX+05H),C
    EX AF,AF'
    XOR A                               ; AF': no USING, no newline due
    EX AF,AF'
    SCF                                 ; the first item is already read

PRINT_ITEM:
    CALL NC,GET_TOKEN
    CP AFH                              ; USING?
    JR NZ,PRINT_AT
    CALL GET_TOKEN
    CALL EVAL_STRING_EXPRESSION         ; the format string
    LD HL,INPUT_BUFFER                  ; kept in INPUT_BUFFER, capacity 127
    LD (HL),7FH
    PUSH HL
    CALL STORE_STRING_VAR
    POP HL
    INC HL
    LD E,(HL)
    LD D,00H
    INC HL                              ; HL -> its first character
    LD (USING_FORMAT),HL
    ADD HL,DE
    LD (HL),D                           ; 00H after it
    LD (USING_END),HL
    EX AF,AF'
    SET 0,A                             ; USING is active
    EX AF,AF'
    JR PRINT_AFTER_ITEM

PRINT_AT:
    CP B0H                              ; AT?
    JR NZ,PRINT_CHANNEL
    CALL STACK_NUMBER_TO_BYTE           ; C = row
    LD C,A
    LD A,A4H                            ; ","
    CALL EXPECT_TOKEN
    CALL EVAL_BYTE
    LD B,A                              ; B = column
    CALL PRINT_MOVE_CURSOR              ; move the cursor

PRINT_AFTER_ITEM:
    EXX
    LD A,B
    EXX

PRINT_SEPARATOR:
    EX AF,AF'
    OR A                                ; Cy' clear
    EX AF,AF'
    CP A4H                              ; ","
    JR Z,PRINT_ITEM                     ; more of AT, USING or #n
    CP FDH                              ; ":"
    JR Z,PRINT_SKIP_COLON               ; then the items
    JR NC,PRINT_START_LIST              ; the end: only a newline

PRINT_SYNTAX_ERROR:
    RST 08H
    DB 01H                                ; error code 01H: Not understood

PRINT_CHANNEL:
    CALL PARSE_CHANNEL                  ; "#n"?
    JR Z,PRINT_SEPARATOR                ; yes
    EX AF,AF'
    JR C,PRINT_SYNTAX_ERROR             ; never taken: Cy' is always clear here
    EX AF,AF'
    SCF                                 ; the item is already read

PRINT_SKIP_COLON:
    CALL NC,GET_TOKEN                   ; skip the ":"

PRINT_START_LIST:
    EX AF,AF'
    SCF                                 ; a newline is due
    EX AF,AF'

PRINT_LIST_ITEM:
    EX AF,AF'
    BIT 0,A                             ; USING active?
    PUSH AF
    CALL NZ,USING_PRINT_LITERALS        ; print the format literals up to the next field
    POP AF
    EX AF,AF'
    EXX
    LD A,B
    EXX
    CP A4H                              ; ","
    JR NZ,PRINT_SEMICOLON
    LD A,09H                            ; a tab
    CALL PRINT_CHAR
    DB C2H                              ; = JP NZ,A0FEH here, never taken: "," goes on as ";"

PRINT_SEMICOLON:
    CP A0H                              ; ";"
    JR NZ,PRINT_TAB
    CALL GET_TOKEN                      ; the next item
    EX AF,AF'
    OR A                                ; no newline due
    JP PRINT_NEXT_ITEM

PRINT_TAB:
    CP B6H                              ; TAB?
    JR NZ,PRINT_EXPRESSION
    LD A,96H                            ; "("
    CALL EXPECT_TOKEN_NEXT
    CALL EVAL_BYTE
    LD B,A                              ; B = column
    LD A,95H                            ; ")"
    CALL EXPECT_TOKEN
    LD C,00H                            ; C = 0: this row
    CALL PRINT_MOVE_CURSOR
    JR PRINT_NEWLINE_DUE

PRINT_EXPRESSION:
    CP FDH                              ; ":" or the end
    JR NC,PRINT_END
    EX AF,AF'
    BIT 0,A                             ; USING active?
    PUSH AF
    JR Z,PRINT_NO_FORMAT                ; no
    EX AF,AF'
    LD HL,(USING_FORMAT)                ; the format used up?
    LD DE,(USING_END)
    OR A
    SBC HL,DE
    JR C,PRINT_VALUE                    ; no
    LD HL,INPUT_BUFFER+2                ; restart it
    LD (USING_FORMAT),HL
    CALL USING_PRINT_LITERALS           ; print its leading literals
    EX AF,AF'

PRINT_NO_FORMAT:
    EX AF,AF'

PRINT_VALUE:
    EXX
    LD A,B                              ; the item
    EXX
    CP 02H                              ; a string (00H) or string variable (01H)?
    JR NC,PRINT_NUMBER                  ; no: a number
    CALL EVAL_STRING_EXPRESSION
    RLA                                 ; the expression must end at a token
    JR NC,PRINT_CHECK_TOKEN
    POP AF                              ; USING active?
    LD HL,FF9CH                         ; D7 LFF9C: a string with USING (via the FFF0H gateway)
    JP NZ,CALL_EXTENSION_HL             ; yes: the extension ROM formats it
    OR FFH                              ; A = FFH: no padding

PRINT_STRING_PADDED:
    PUSH IY                             ; print the string, then A + 1 spaces (A from D7)
    POP HL
    INC HL
    PUSH AF
    CALL PRINT_LENGTH_TEXT
    CALL DISCARD_STRING

PRINT_PAD_LOOP:
    POP AF
    DEC A
    JP M,PRINT_NEWLINE_DUE
    PUSH AF
    CALL PRINT_SPACE
    JR PRINT_PAD_LOOP

PRINT_NUMBER:
    CALL EVAL_NUMERIC_EXPRESSION
    RLA                                 ; the expression must end at a token

PRINT_CHECK_TOKEN:
    JP NC,ERROR_NOT_UNDERSTOOD
    POP AF                              ; USING active?
    LD HL,FCB5H                         ; D7 LFCB5: a number with USING (via the FFF0H gateway)
    JP NZ,CALL_EXTENSION_HL             ; yes: the extension ROM formats it
    PUSH IY
    POP HL
    INC HL                              ; HL -> the number
    CALL PRINT_STACK_NUMBER

PRINT_DISCARD_NUMBER:
    CALL DISCARD_NUMBER

PRINT_NEWLINE_DUE:
    EX AF,AF'
    SCF                                 ; a newline is due

PRINT_NEXT_ITEM:
    EX AF,AF'
    JP PRINT_LIST_ITEM

PRINT_END:
    EX AF,AF'
    CALL C,PRINT_CRLF                   ; newline if due
    EX AF,AF'
    JP STATEMENT_END_A

; Move the cursor to row C, column B (C = 0: keep the row) with device
; function 3 of the editor (20H) or video (00H) class; other devices ignore
; AT and TAB.

PRINT_MOVE_CURSOR:
    LD A,(FUNC_CLASS)
    CP 20H                              ; the editor
    JR Z,PRINT_CURSOR_CALL
    CP 00H                              ; the video
    RET NZ

PRINT_CURSOR_CALL:
    OR 03H                              ; function 3: cursor position
    CALL RST30_A_ENTRY
    RST 10H
    RET

; USING: print format characters from USING_FORMAT up to the next field
; character (one of the ten below) or the end; leave USING_FORMAT on it.

USING_PRINT_LITERALS:
    LD DE,(USING_END)
    LD HL,(USING_FORMAT)

USING_LITERAL_LOOP:
    LD A,(HL)
    OR A
    SBC HL,DE
    RET NC                              ; the end of the format
    ADD HL,DE
    PUSH HL
    LD HL,USING_FIELD_CHARS
    LD BC,000AH
    CPIR                                ; a field character?
    POP HL
    RET Z                               ; yes
    CALL PRINT_CHAR                     ; no: print it
    INC HL
    LD (USING_FORMAT),HL
    JR USING_LITERAL_LOOP

; The ten USING field characters.

USING_FIELD_CHARS:
    DB 3CH, 3EH, 23H, 2AH, 25H, 2BH, 2DH, 24H, 5EH, 2EH                               ; |<>#*%+-$^.|

; RANDOMIZE: seed RND_STATE from the R register and TIME, then stir it.

BASIC_RANDOMIZE:
    LD A,R
    LD (RND_STATE),A
    LD HL,(TIME)
    LD (RND_STATE+1),HL
    CALL RND_STIR
    JP STATEMENT_END

; Stir the 24-bit RND_STATE (A = byte 0, HL = bytes 1-2) 16 times: shift it
; left, feeding in bit 0 XOR bit 3 of byte 0 (the bit leaving at the top
; returns as bit 0 of byte 0). Used by RANDOMIZE and RND.

RND_STIR:
    LD B,10H
    LD A,(RND_STATE)
    LD HL,(RND_STATE+1)

RND_STIR_LOOP:
    LD C,A
    RRCA
    RRCA
    RRCA
    XOR C                               ; bit 0 XOR bit 3 ...
    RLA
    RLA                                 ; ... into Cy
    ADC HL,HL                           ; HL = HL * 2 + bit
    LD A,C
    ADC A,A                             ; A = A * 2 + bit 15 of HL
    DJNZ RND_STIR_LOOP
    LD (RND_STATE+1),HL
    LD (RND_STATE),A
    RET

; RESTORE [line]: the next READ takes data from the start of the program or
; from the given line.

BASIC_RESTORE:
    LD HL,(TEXT_START)
    CP 02H                              ; a line number?
    JR NZ,RESTORE_SET
    CALL POP_LINE_NUMBER_FIND
    CALL GET_TOKEN

RESTORE_SET:
    LD (DATA_LINE),HL
    LD HL,0000H
    LD (DATA_PTR),HL                    ; DATA_PTR = 0: search from DATA_LINE
    JP STATEMENT_END_A

ERROR_NO_GOSUB:
    RST 08H
    DB 09H                                ; error code 09H: No GOSUB

; RETURN: drop everything above the last GOSUB frame (loops opened in the
; subroutine) and continue after the GOSUB, with its line's ELSE state.

BASIC_RETURN:
    LD A,06H
    CALL FIND_STACK_ELEMENT             ; the GOSUB frame
    JR C,ERROR_NO_GOSUB                 ; none: No GOSUB
    SET 2,(IX+00H)                      ; running
    INC HL
    LD E,(HL)
    INC HL
    LD D,(HL)                           ; DE -> the return point
    INC HL
    LD C,(HL)
    INC HL
    LD B,(HL)
    LD (CUR_LINE),BC                    ; CUR_LINE = the GOSUB line
    INC HL
    LD A,(HL)
    LD (COND_FLAG),A
    INC HL
    PUSH HL
    POP IY                              ; IY -> above the frame
    EX DE,HL                            ; HL -> the return point
    JP RUN_STATEMENT

; GRAPHICS 2|4|16: the colour mode (VID_MODE 0, 1 or 2; clears the screen).

BASIC_GRAPHICS:
    CALL EVAL_BYTE
    LD C,00H                            ; 2 colours: mode 0
    CP 02H
    JR Z,GRAPHICS_SET_MODE
    INC C
    CP 04H                              ; 4 colours: mode 1
    JR Z,GRAPHICS_SET_MODE
    INC C
    CP 10H                              ; 16 colours: mode 2
    JP NZ,ERROR_BAD_ARGUMENT            ; anything else

GRAPHICS_SET_MODE:
    RST 30H
    DB 04H                                ; RST 30H fn 04H: video 4 -> VID_MODE
    RST 10H
    JP STATEMENT_END

PLOT_PEN_DOWN:
    RST 30H                             ; ";": draw to the next point
    DB 08H                                ; RST 30H fn 08H: video 8 -> B_ON

PLOT_NEXT_ITEM:
    CALL GET_TOKEN
    JR NC,PLOT_DONE                     ; the end

; -----------------------------------------------------------------------------
; PLOT x,y [;|, x,y ...] [;|, PAINT]
; -----------------------------------------------------------------------------
; Each x,y moves the pen. After ";" the pen is down, so the move draws a
; line. A point followed by "," lifts the pen without drawing; only the last
; point of the statement is plotted as a dot (PLOT 200,200,600,600 draws one
; dot in the emulator). PAINT fills the area around the pen position.
; -----------------------------------------------------------------------------

BASIC_PLOT:
    JR NC,PLOT_DOT                      ; PLOT alone: a dot at the pen position
    CP BEH                              ; PAINT?
    JR NZ,PLOT_ITEM
    RST 30H
    DB 0AH                                ; RST 30H fn 0AH: video 10 -> PAINT
    RST 10H
    JR PLOT_AFTER_POINT

PLOT_ITEM:
    CP A0H                              ; ";"
    JR Z,PLOT_PEN_DOWN
    CP A4H                              ; ","
    JR Z,PLOT_PEN_UP                    ; pen up
    CALL EVAL_INTEGER                   ; x
    LD C,L
    LD B,H                              ; BC = x
    LD A,A4H                            ; ","
    CALL EXPECT_TOKEN
    CALL EVAL_INTEGER                   ; y
    EX DE,HL                            ; DE = y
    PUSH AF
    RST 30H                             ; move (drawing if the pen is down)
    DB 06H                                ; RST 30H fn 06H: video 6 -> B_ABS
    RST 10H
    POP AF

PLOT_AFTER_POINT:
    CP A0H                              ; ";"
    JR Z,PLOT_PEN_DOWN
    CP A4H                              ; ","
    JR Z,PLOT_PEN_UP                    ; pen up, no dot

PLOT_DOT:
    RST 30H                             ; the last point: pen down plots it
    DB 08H                                ; RST 30H fn 08H: video 8 -> B_ON

PLOT_PEN_UP:
    RST 30H
    DB 09H                                ; RST 30H fn 09H: video 9 -> B_OFF
    EXX
    LD A,B                              ; the current token
    EXX
    CP FDH
    JR C,PLOT_NEXT_ITEM                 ; not the end: the next item

PLOT_DONE:
    JP STATEMENT_END_A

; -----------------------------------------------------------------------------
; SET item [; item ...]
; -----------------------------------------------------------------------------
; MODE, STYLE, INK, PAPER, DELAY and RATE store a byte in the video and
; keyboard variables (L_MODE + 0, 1, 2, 3, 1AH, 1CH: no checks). BORDER n
; stores n * 2 in BORDER. CHARACTER c,b1...b10 calls DEFC (fn 0BH) and
; PALETTE p0,p1[,p2,p3] calls PAL (fn 0CH). Any other SET n,... calls RST 30H
; function n with DE -> a parameter block at SET_PARAMS: up to 127 bytes,
; or one string (SET 5 is a CLS in the emulator). Unused parameters are 0.
; -----------------------------------------------------------------------------

BASIC_SET:
    LD HL,SET_TABLE
    CALL TOKEN_TABLE_JUMP               ; a named item: run it
    JR C,SET_NEXT                       ; done: ";" next
    CALL EVAL_BYTE                      ; n: the RST 30H function

SET_OS_CALL:
    LD E,00H                            ; every parameter follows a ","

SET_OS_CALL_E:
    LD (RST30_A_FN),A
    LD HL,SET_PARAMS
    PUSH HL
    LD B,7FH                            ; at most 127 bytes

SET_PARAM_LOOP:
    DEC E                               ; E = parameters that need no ","
    JP P,SET_PARAM
    EXX
    LD A,B
    EXX
    CP A4H                              ; ","
    JR NZ,SET_PARAM_CLEAR               ; no: fill the rest with 0
    CALL GET_TOKEN

SET_PARAM:
    CP 02H                              ; a string?
    JR NC,SET_PARAM_BYTE
    CALL EVAL_STRING_EXPRESSION
    LD HL,SET_PARAMS-2                  ; at SET_PARAMS - 2: capacity, length, text
    LD (HL),7FH
    CALL STORE_STRING_VAR
    JR SET_CALL_OS

SET_PARAM_BYTE:
    CALL EVAL_BYTE
    LD (HL),A
    INC HL
    DJNZ SET_PARAM_LOOP
    INC B                               ; one zero after 127 bytes

SET_PARAM_CLEAR:
    LD (HL),00H
    INC HL
    DJNZ SET_PARAM_CLEAR

SET_CALL_OS:
    POP DE                              ; DE -> parameters
    CALL RST30_CALL                     ; RST 30H function (RST30_A_FN)
    RST 10H
    EXX
    LD A,B                              ; the current token
    EXX

SET_NEXT:
    CP A0H                              ; ";"
    JP NZ,STATEMENT_END_A
    CALL GET_TOKEN
    JR BASIC_SET

; SET items: token, then the distance from the byte after the pair to the
; routine (TOKEN_TABLE_JUMP). Each routine returns with A = the current
; token.

SET_TABLE:
    DB C3H, 11H                         ; MODE -> SET_MODE
    DB B7H, 12H                         ; STYLE -> SET_STYLE
    DB C4H, 13H                         ; INK -> SET_INK
    DB BCH, 14H                         ; PAPER -> SET_PAPER
    DB C7H, 15H                         ; DELAY -> SET_DELAY
    DB B9H, 16H                         ; RATE -> SET_RATE
    DB C8H, 24H                         ; CHARACTER -> SET_CHARACTER
    DB BDH, 2DH                         ; PALETTE -> SET_PALETTE
    DB AEH, 34H                         ; BORDER -> SET_BORDER
    DB 00H                              ; end of the table

SET_MODE:
    LD E,00H                            ; L_MODE
    DB 21H                              ; = LD HL,011EH, hiding the entry below

SET_STYLE:
    LD E,01H                            ; L_STYLE
    DB 21H                              ; = LD HL,021EH, hiding the entry below

SET_INK:
    LD E,02H                            ; INK
    DB 21H                              ; = LD HL,031EH, hiding the entry below

SET_PAPER:
    LD E,03H                            ; PAPER
    DB 21H                              ; = LD HL,1A1EH, hiding the entry below

SET_DELAY:
    LD E,1AH                            ; DELAY_KEY
    DB 21H                              ; = LD HL,1C1EH, hiding the entry below

SET_RATE:
    LD E,1CH                            ; RATE_KEY
    LD D,00H
    LD HL,L_MODE
    ADD HL,DE                           ; HL -> the variable
    CALL EVAL_BYTE
    LD (HL),A                           ; no range check

SET_RETURN_TOKEN:
    EXX
    LD A,B                              ; the current token
    EXX
    RET

SET_CHARACTER:
    POP HL                              ; drop the returns to TOKEN_TABLE_JUMP
    POP HL                              ; and BASIC_SET
    CALL EVAL_BYTE
    LD C,A                              ; C = character code
    LD A,0BH                            ; DEFC; ten row bytes after ","
    JP SET_OS_CALL

SET_PALETTE:
    POP HL                              ; drop the returns to TOKEN_TABLE_JUMP
    POP HL                              ; and BASIC_SET
    LD A,0CH                            ; PAL
    LD E,01H                            ; the first colour needs no ","
    JP SET_OS_CALL_E

SET_BORDER:
    CALL EVAL_BYTE
    ADD A,A                             ; I.G.R.B in bits 7,5,3,1
    LD (BORDER),A
    JR SET_RETURN_TOKEN

; -----------------------------------------------------------------------------
; SOUND [;] [PITCH p] [,DURATION d] [,VOLUME v] [; ...]
; -----------------------------------------------------------------------------
; Each SOUND starts from PITCH 0D15H, VOLUME 7 and DURATION 50 (in
; SOUND_VOLUME and SOUND_DURATION, which overlap USRTAB entries 5 and 6;
; checked in the emulator with PEEK(44);PEEK(45)). The first tone replaces a
; playing one; after ";" a tone waits for the previous one to finish.
; -----------------------------------------------------------------------------

BASIC_SOUND:
    LD HL,0D15H                         ; default PITCH
    LD (SOUND_PITCH),HL
    LD HL,3207H                         ; VOLUME 7, DURATION 50
    LD (SOUND_VOLUME),HL
    LD HL,TONE_REPLACE
    LD (HL),FFH                         ; the first tone replaces the current one
    SCF                                 ; the first item is already read

SOUND_ITEM:
    CALL NC,GET_TOKEN
    CP A0H                              ; ";"
    JR Z,SOUND_WAIT
    LD HL,SOUND_TABLE
    CALL TOKEN_TABLE_JUMP               ; PITCH, DURATION or VOLUME
    CP A4H                              ; ","
    JR Z,SOUND_ITEM                     ; the next parameter
    PUSH AF
    LD DE,(SOUND_PITCH)                 ; DE = pitch
    LD BC,(SOUND_VOLUME)                ; C = volume, B = duration
    RST 30H
    DB 33H                                ; RST 30H fn 33H: sound 3 -> TONE_SET
    XOR A
    LD (TONE_REPLACE),A                 ; later tones wait
    POP AF
    CP FDH
    JR NC,SOUND_DONE                    ; the end
    CP A0H                              ; ";"
    JP NZ,ERROR_NOT_UNDERSTOOD

SOUND_WAIT:
    XOR A
    LD (TONE_REPLACE),A                 ; the next tone waits
    CALL GET_TOKEN
    JR C,SOUND_ITEM                     ; another tone

SOUND_DONE:
    JP STATEMENT_END_A

; SOUND items, in the same format as SET_TABLE.

SOUND_TABLE:
    DB BBH, 05H                         ; PITCH -> SOUND_PITCH_ITEM
    DB C6H, 0CH                         ; DURATION -> SOUND_DURATION_ITEM
    DB B3H, 0BH                         ; VOLUME -> SOUND_VOLUME_ITEM
    DB 00H                              ; end of the table

SOUND_PITCH_ITEM:
    CALL EVAL_INTEGER
    LD (SOUND_PITCH),HL
    RET P                               ; 0-32767
    RST 08H
    DB 04H                                ; error code 04H: Bad argument

SOUND_DURATION_ITEM:
    DB F6H                              ; = OR 37H: Cy clear, hiding the SCF below

SOUND_VOLUME_ITEM:
    SCF
    LD DE,SOUND_VOLUME
    JR C,SOUND_STORE_ITEM               ; VOLUME
    INC DE                              ; DURATION

SOUND_STORE_ITEM:
    CALL EVAL_BYTE
    LD (DE),A
    EXX
    LD A,B                              ; the current token
    EXX
    RET

; -----------------------------------------------------------------------------
; CLOSE [#n:] [INPUT|OUTPUT]   OPEN [#n:] [INPUT|OUTPUT] [name$]
; -----------------------------------------------------------------------------
; The channel defaults to the cassette (#5, class 50H); only #5 and #6 (60H)
; are allowed, others give error FFH (CLOSE #1 shows "System error 255" in
; the emulator). Bit 7 of the class selects input; INPUT is the default.
; OPEN calls device function 3 with DE -> the counted name (FILE_NAME when
; there is none) and sets CAS_BUFFER (buffered character I/O). CLOSE calls
; function 4.
; -----------------------------------------------------------------------------

BASIC_CLOSE:
    LD C,50H                            ; the cassette
    CALL CHANNEL_ONLY_C                 ; [#n:]
    CP E1H                              ; OUTPUT?
    JR Z,CLOSE_DIRECTION
    SET 7,C                             ; input
    CP FDH                              ; the end
    JR NC,CLOSE_CHECK_DEVICE
    CP ECH                              ; INPUT?
    JP NZ,ERROR_NOT_UNDERSTOOD

CLOSE_DIRECTION:
    CALL GET_TOKEN

CLOSE_CHECK_DEVICE:
    LD A,C
    AND 7FH
    CP 50H                              ; the cassette
    JR Z,CLOSE_CALL
    CP 60H                              ; #6
    JR NZ,ERROR_BAD_DEVICE

CLOSE_CALL:
    LD A,C
    OR 04H                              ; function 4: close
    CALL RST30_A_ENTRY
    RST 10H
    JP STATEMENT_END

ERROR_BAD_DEVICE:
    RST 08H
    DB FFH                                ; error code FFH

BASIC_OPEN:
    LD C,50H                            ; the cassette
    CALL CHANNEL_ONLY_C                 ; [#n:]
    EX AF,AF'
    LD A,C
    CP 50H                              ; the cassette
    JR Z,OPEN_DEVICE
    CP 60H                              ; #6
    JR NZ,ERROR_BAD_DEVICE

OPEN_DEVICE:
    OR 03H                              ; function 3: open
    LD C,A
    EX AF,AF'
    LD DE,FILE_NAME                     ; no name given
    CP E1H                              ; OUTPUT?
    JR Z,OPEN_DIRECTION
    SET 7,C                             ; input
    CP 02H                              ; a string: the name
    JR C,OPEN_NAME
    CP FDH                              ; the end
    JR NC,OPEN_CALL
    CP ECH                              ; INPUT?
    JP NZ,ERROR_NOT_UNDERSTOOD

OPEN_DIRECTION:
    CALL GET_TOKEN
    CP 02H                              ; a name?
    JR NC,OPEN_CALL

OPEN_NAME:
    PUSH BC
    CALL EVAL_STRING_EXPRESSION
    PUSH IY
    CALL DISCARD_STRING                 ; drop it (its bytes stay in place)
    POP DE
    INC DE                              ; DE -> its length byte
    POP BC

OPEN_CALL:
    LD A,C
    LD (CAS_BUFFER),A                   ; nonzero: buffered
    CALL RST30_A_ENTRY
    RST 10H
    JP STATEMENT_END

; -----------------------------------------------------------------------------
; GET [#n:] [string variable]
; -----------------------------------------------------------------------------
; Reads one character (default channel: the keyboard, class 10H) into the
; string variable; at the end of a file (A = ECH) the variable gets "".
; -----------------------------------------------------------------------------

BASIC_GET:
    LD C,10H                            ; the keyboard
    CALL CHANNEL_ONLY_C                 ; [#n:]
    EX AF,AF'
    LD A,C
    OR 81H                              ; function 1: read a character (input)
    CALL RST30_A_ENTRY
    PUSH IY
    POP HL                              ; HL = IY
    CP ECH                              ; the end of the file?
    JR Z,GET_END_OF_FILE
    OR A
    RST 10H                             ; other errors are raised
    DEC HL
    LD (HL),C                           ; the character
    INC A                               ; A = 1, the length
    DB 0EH                              ; = LD C,AFH when run from here, hiding the XOR A below

GET_END_OF_FILE:
    XOR A                               ; length 0
    DEC HL
    LD (HL),A
    DEC HL
    LD (HL),01H                         ; a string element
    EX AF,AF'                           ; the token after the channel
    CP FDH                              ; no variable: done
    JP NC,STATEMENT_END_A
    PUSH HL
    POP IY                              ; IY -> the string
    CP 01H                              ; a string variable?
    JR NZ,GET_CHECK_VARIABLE
    EXX
    BIT 2,C                             ; not a DEF function

GET_CHECK_VARIABLE:
    JP NZ,ERROR_NOT_UNDERSTOOD
    BIT 3,C                             ; built-in name: create a variable
    CALL NZ,SYMBOL_CREATE_VALUE
    EXX
    CALL VARIABLE_ADDRESS               ; HL = its address
    CALL STORE_STRING_VAR               ; store the string
    JP STATEMENT_END

; -----------------------------------------------------------------------------
; LOAD [#n:] [name$]   SAVE [#n:] [name$]   VERIFY [#n:] [name$]
; -----------------------------------------------------------------------------
; A program file is a 16-byte header (CAS_HEADER: 00H, 01H for a BASIC
; program, the program size, the AUTORUN byte, zeros) followed by the
; program bytes from TEXT_START up to and including the 00H end marker, read
; and written as one block (device functions 2, block I/O, and 5, verify).
; LOAD runs the program when the autorun byte is set. A header other than
; 00H 01H, or a VERIFY size mismatch, is error 10H, Bad file.
; -----------------------------------------------------------------------------

BASIC_LOAD:
    CALL OPEN_READ_HEADER               ; open for input, read the header
    CALL CLEAR_PROGRAM                  ; delete the program
    PUSH HL
    LD DE,(CAS_HEADER+2)                ; DE = program size
    PUSH DE
    CALL CHECK_MEMORY_DE                ; room?
    POP BC                              ; BC = size
    POP DE                              ; DE = TEXT_START
    PUSH DE
    LD A,(FUNC_CLASS)
    OR 82H                              ; function 2: block read (input)
    CALL RST30_A_ENTRY
    PUSH AF
    CALL NZ,CLEAR_PROGRAM               ; an error: delete the partly loaded program
    POP AF
    RST 10H
    CALL BASIC_WORKSPACE_INIT
    CALL CLOSE_FILE                     ; close the file
    POP HL
    LD A,(CAS_HEADER+4)                 ; the autorun byte
    OR A
    JP Z,BASIC_READY
    JP RUN_PROGRAM                      ; RUN

BASIC_SAVE:
    XOR A                               ; output
    CALL OPEN_FILE                      ; open for output
    LD DE,BASIC_RAM_START
    LD B,10H                            ; clear the 16-byte header
    XOR A

SAVE_CLEAR_HEADER:
    DEC DE
    LD (DE),A
    DJNZ SAVE_CLEAR_HEADER
    PUSH DE
    INC A
    LD (CAS_HEADER+1),A                 ; type 01H: a BASIC program
    LD A,(AUTORUN)
    LD (CAS_HEADER+4),A
    CALL FIND_PROGRAM_END               ; HL -> the end marker
    INC HL
    LD DE,(TEXT_START)
    XOR A
    LD (AUTORUN),A                      ; the autorun request is used up
    SBC HL,DE                           ; size including the end marker
    LD (CAS_HEADER+2),HL
    EX (SP),HL                          ; HL -> header
    PUSH DE                             ; keep TEXT_START
    LD B,10H
    LD A,(FUNC_CLASS)
    OR 01H                              ; function 1: write a character
    LD (RST30_A_FN),A

SAVE_WRITE_HEADER:
    LD C,(HL)
    INC HL
    PUSH BC
    CALL RST30_CALL
    RST 10H
    POP BC
    DJNZ SAVE_WRITE_HEADER
    POP DE                              ; DE = TEXT_START
    POP BC                              ; BC = size
    LD A,(FUNC_CLASS)
    OR 02H                              ; function 2: block write
    CALL RST30_A_ENTRY
    RST 10H
    CALL CLOSE_FILE                     ; close the file
    JP STATEMENT_END

BASIC_VERIFY:
    CALL OPEN_READ_HEADER               ; open for input, read the header
    CALL FIND_PROGRAM_END               ; HL -> the end marker
    INC HL
    LD DE,(TEXT_START)
    OR A
    SBC HL,DE
    LD BC,(CAS_HEADER+2)                ; the file's size
    SBC HL,BC
    JP NZ,ERROR_BAD_FILE                ; sizes differ: Bad file
    LD A,(FUNC_CLASS)
    OR 85H                              ; function 5: verify (input)
    CALL RST30_A_ENTRY
    RST 10H
    CALL CLOSE_FILE                     ; close the file
    JP STATEMENT_END

; -----------------------------------------------------------------------------
; OPEN A FILE FOR LOAD, SAVE OR VERIFY
; -----------------------------------------------------------------------------
; OPEN_FILE_INPUT, or OPEN_FILE with A = 00H (output) or 80H (input): read
; [#n:] (cassette or #6, else error FFH) and an optional name, set
; FUNC_CLASS, mark a file open (BASIC_FLAGS bit 3) and open it unbuffered.
; OPEN_READ_HEADER also reads the 16-byte header into CAS_HEADER and checks
; it. CLOSE_FILE closes the file and clears the open flag.
; -----------------------------------------------------------------------------

OPEN_FILE_INPUT:
    LD A,80H

OPEN_FILE:
    SET 3,(IX+00H)                      ; a file is open
    PUSH AF
    LD C,50H                            ; the cassette
    CALL CHANNEL_ONLY_C                 ; [#n:]
    EX AF,AF'
    LD A,C
    CP 50H                              ; the cassette
    JR Z,OPEN_FILE_CLASS
    CP 60H                              ; #6
    JP NZ,ERROR_BAD_DEVICE

OPEN_FILE_CLASS:
    POP BC
    OR B                                ; plus the direction
    LD (FUNC_CLASS),A
    OR 03H                              ; function 3: open
    LD (RST30_A_FN),A
    EX AF,AF'
    LD DE,FILE_NAME                     ; no name given
    CP 02H                              ; a name?
    JR NC,OPEN_FILE_CALL
    CALL EVAL_STRING_EXPRESSION
    PUSH IY
    CALL DISCARD_STRING                 ; drop it (its bytes stay in place)
    POP DE
    INC DE                              ; DE -> its length byte

OPEN_FILE_CALL:
    XOR A
    LD (CAS_BUFFER),A                   ; unbuffered (block I/O)
    CALL RST30_CALL                     ; open
    RST 10H
    RET

OPEN_READ_HEADER:
    CALL OPEN_FILE_INPUT
    LD A,(FUNC_CLASS)
    OR 81H                              ; function 1: read a character (input)
    LD (RST30_A_FN),A
    LD HL,CAS_HEADER
    PUSH HL
    LD B,10H                            ; 16 bytes

READ_HEADER_LOOP:
    PUSH BC
    CALL RST30_CALL
    RST 10H
    LD (HL),C
    INC HL
    POP BC
    DJNZ READ_HEADER_LOOP
    POP HL
    OR (HL)                             ; the first byte must be 00H
    JR NZ,ERROR_BAD_FILE
    INC HL
    INC A
    SUB (HL)                            ; and the second 01H
    RET Z

ERROR_BAD_FILE:
    RST 08H
    DB 10H                                ; error code 10H: Bad file

CLOSE_FILE:
    LD A,(FUNC_CLASS)
    OR 04H                              ; function 4: close
    CALL RST30_A_ENTRY
    RST 10H
    RES 3,(IX+00H)                      ; no file open
    RET

; =============================================================================
; BUILT-IN FUNCTIONS AND RST 18H OPERATIONS
; =============================================================================
; Each built-in function is a record in the symbol chain (see SYMBOL TABLE):
; link, counted name, type (0AH numeric, 08H string; bit 3 = built-in), and
; then its code, which VARIABLE_ADDRESS reaches with the token after the
; name already read (normally "("). The functions return with their value
; pushed and the token after the call current.
;
; RST 18H operations (RST18_JUMP_TABLE in D4). The stack top is y, the
; element under it x; X and Y are the 7-byte work registers FP_X (19C0H)
; and FP_Y (19C7H): guard byte, five mantissa bytes, exponent.
;
;   00H ADD    x + y            07H PUSH_Y  push Y
;   01H DIV    x / y            08H SET_X   X = y, kept on the stack
;   02H MUL    x * y            09H SET_Y   Y = y, kept on the stack
;   03H SUB    x - y            0AH POP_X   X = y, dropped
;   04H NEG    -y               0BH POP_Y   Y = y, dropped
;   05H CONST  push constant n  0CH DUP     push a copy of y
;              (the next byte)  0DH STORE   pop y into the variable at HL
;   06H PUSH_X push X           0EH ARG     push a "(" expression ")"
;
; The constants are 7-byte entries at NUMBERED_FP_CONSTANTS (C111H in D4)
; and are listed there. Many of them are coefficients of the series and
; rational approximations below.
;
; Accuracy checked in the emulator: ATN(1)*4 = 3.141592654, SIN(PI/6) = .5,
; COS(0) = 1, TAN(PI/4) = 1, SQR(2) = 1.414213562, LOG(10) = 2.302585093,
; EXP(1) = 2.718281829, 2^.5 = 1.414213562.
; =============================================================================

; Evaluate "(" numeric expression ")" and push the value.
EVAL_NUMERIC_ARGUMENT:
    LD A,96H
    CALL EXPECT_TOKEN                   ; "("
    CALL EVAL_NUMERIC_EXPRESSION

EXPECT_CLOSE:
    LD A,95H
    JP EXPECT_TOKEN                     ; ")"

; Evaluate "(" string expression ")" and push the string.
EVAL_STRING_ARGUMENT:
    LD A,96H
    CALL EXPECT_TOKEN                   ; "("
    CALL EVAL_STRING_EXPRESSION
    LD A,95H
    JP EXPECT_TOKEN                     ; ")"

; RST 18H CONST: push constant n, n being the next bytecode byte.
RST18_CONST:
    LD HL,(RST18_NEXT)
    LD A,(HL)                           ; A = n
    INC HL
    LD (RST18_NEXT),HL                  ; consume it
    LD L,A
    XOR A
    LD H,A
    PUSH HL
    ADD HL,HL
    ADD HL,HL
    ADD HL,HL                           ; 8 * n
    POP DE
    SBC HL,DE                           ; 7 * n (Cy is clear)
    LD DE,NUMBERED_FP_CONSTANTS
    ADD HL,DE                           ; HL -> entry n
    JR PUSH_CONSTANT_AT

RST18_PUSH_Y:
    LD HL,FP_Y
    JR PUSH_CONSTANT_AT

RST18_PUSH_X:
    LD HL,FP_X

; Push the 7-byte number at HL (guard, mantissa, exponent) as a stack
; element: type 09H, then the bytes, overflow byte 00H.
PUSH_CONSTANT_AT:
    CALL CHECK_MEMORY_256
    LD DE,0006H
    ADD HL,DE                           ; HL -> exponent
    PUSH IY
    POP DE
    DEC DE                              ; DE -> new element + 8
    LDD                                 ; exponent
    XOR A
    LD (DE),A                           ; overflow byte 00H
    DEC DE
    LD BC,0006H
    LDDR                                ; mantissa and guard
    LD A,09H
    LD (DE),A                           ; type
    PUSH DE
    POP IY                              ; IY -> the new element
    RET

RST18_POP_Y:
    LD DE,FP_Y
    JR POP_TO_REGISTER

RST18_POP_X:
    LD DE,FP_X

POP_TO_REGISTER:
    CALL COPY_TO_REGISTER
    PUSH HL
    POP IY                              ; drop the top element
    RET

RST18_SET_Y:
    LD DE,FP_Y
    JR COPY_TO_REGISTER

RST18_SET_X:
    LD DE,FP_X

; Copy the top number to the 7-byte register at DE (without the overflow
; byte). Exit: HL -> the element below it.
COPY_TO_REGISTER:
    PUSH IY
    POP HL
    INC HL
    LD BC,0006H
    LDIR                                ; guard and mantissa
    INC HL                              ; skip the overflow byte
    LDI                                 ; exponent
    RET

FN_REC_ABS:
    DW 0000H                            ; the end of the symbol chain
    DB 3, "ABS", 0AH                    ; name, then type (numeric result)

; ABS(x): clear the sign.
BASIC_ABS:
    CALL EVAL_NUMERIC_ARGUMENT
    RES 7,(IY+08H)
    RET

; -----------------------------------------------------------------------------
; ATN(x)
; -----------------------------------------------------------------------------
; Reached from EVAL_PRIMARY (ATN has its own token). The sign is kept in C
; and the work done on t = |x|. B records the reductions:
;
;   t > 1          t = 1/t, B = 2           (ATN t = PI/2 - ATN 1/t)
;   t > TAN 15deg  t = (SQR3*t - 1)/(SQR3 + t), B + 1
;                                           (ATN t = PI/6 + ATN of that)
;
; SQR3*t - 1 is computed as (SQR3-1)*t - .5 - .5 + t to keep digits. On the
; reduced t (at most TAN 15deg), with z = t^2:
;
;   ATN t = t + t * (c6*z^2 + c5*z) / (z^2 + c8*z + c7)
;
; Then B selects the result: 0 r, 1 PI/6 + r, 2 PI/2 - r, 3 PI/3 - r, and
; the sign of x is put back.
; -----------------------------------------------------------------------------
BASIC_ATN:
    CALL GET_TOKEN                      ; "("
    CALL EVAL_NUMERIC_ARGUMENT
    LD BC,0000H
    LD A,(IY+08H)
    AND 80H
    LD C,A                              ; C = sign of x
    PUSH BC                             ; B = 0
    CALL NZ,FP_NEGATE                   ; t = |x|
    RST 18H
    DB 08H                              ; SET_X
    DB 85H, 01H                         ; CONST 1: 1 (last)
    CALL FP_COMPARE                     ; t versus 1 (drops t; X keeps it)
    JP M,ATN_CHECK_15
    JR Z,ATN_CHECK_15
    POP BC
    LD B,02H                            ; t > 1
    PUSH BC
    RST 18H
    DB 05H, 01H                         ; CONST 1: 1
    DB 06H                              ; PUSH_X
    DB 01H                              ; DIV
    DB 8AH                              ; POP_X (last)

ATN_CHECK_15:
    RST 18H
    DB 06H                              ; PUSH_X
    DB 85H, 02H                         ; CONST 2: TAN 15deg (last)
    CALL FP_COMPARE
    JP M,ATN_SERIES
    JR Z,ATN_SERIES
    POP BC
    INC B                               ; t > TAN 15deg
    PUSH BC
    RST 18H
    DB 05H, 04H                         ; CONST 4: SQR 3 - 1
    DB 06H                              ; PUSH_X
    DB 02H                              ; MUL
    DB 05H, 00H                         ; CONST 0: .5
    DB 03H                              ; SUB
    DB 05H, 00H                         ; CONST 0: .5
    DB 03H                              ; SUB
    DB 06H                              ; PUSH_X
    DB 00H                              ; ADD
    DB 05H, 03H                         ; CONST 3: SQR 3
    DB 06H                              ; PUSH_X
    DB 00H                              ; ADD
    DB 01H                              ; DIV
    DB 8AH                              ; POP_X (last)

ATN_SERIES:
    RST 18H
    DB 06H                              ; PUSH_X
    DB 0CH                              ; DUP
    DB 0CH                              ; DUP
    DB 0CH                              ; DUP
    DB 02H                              ; MUL
    DB 08H                              ; SET_X
    DB 05H, 06H                         ; CONST 6: ATN c6
    DB 02H                              ; MUL
    DB 05H, 05H                         ; CONST 5: ATN c5
    DB 00H                              ; ADD
    DB 06H                              ; PUSH_X
    DB 02H                              ; MUL
    DB 06H                              ; PUSH_X
    DB 05H, 08H                         ; CONST 8: ATN c8
    DB 00H                              ; ADD
    DB 06H                              ; PUSH_X
    DB 02H                              ; MUL
    DB 05H, 07H                         ; CONST 7: ATN c7
    DB 00H                              ; ADD
    DB 01H                              ; DIV
    DB 02H                              ; MUL
    DB 80H                              ; ADD (last)
    POP BC
    LD A,B
    CP 02H
    CALL NC,FP_NEGATE                   ; B = 2, 3: -r
    PUSH BC
    LD HL,FP_CONST_PI_6
    DEC B
    JR Z,ATN_ADD_ANGLE                  ; B = 1: + PI/6
    LD HL,FP_CONST_PI_2
    DEC B
    JR Z,ATN_ADD_ANGLE                  ; B = 2: + PI/2
    LD HL,FP_CONST_PI_3
    DEC B
    JR NZ,ATN_SIGN                      ; B = 0: nothing; B = 3: + PI/3

ATN_ADD_ANGLE:
    CALL PUSH_CONSTANT_AT
    CALL FP_ADD

ATN_SIGN:
    POP BC
    LD A,C
    XOR (IY+08H)
    LD (IY+08H),A                       ; the sign of x
    RET

FN_REC_CHR_STR:
    DW FN_REC_ABS                       ; link to previous function record
    DB 4, "CHR$", 08H                   ; name, then type (string result)

; CHR$(n): a one-character string with code n (0-255).
BASIC_CHR_STR:
    CALL EVAL_NUMERIC_ARGUMENT
    CALL STACK_TO_BYTE                  ; A = n; the number is dropped
    PUSH IY
    POP HL
    DEC HL
    LD (HL),A                           ; the character
    DEC HL
    LD (HL),01H                         ; length 1
    DEC HL
    LD (HL),01H                         ; string type byte
    PUSH HL
    POP IY
    RET

FN_REC_COS:
    DW FN_REC_CHR_STR                   ; link to previous function record
    DB 3, "COS", 0AH                    ; name, then type (numeric result)

; COS(x) = SIN(x + PI/2).
BASIC_COS:
    CALL EVAL_NUMERIC_ARGUMENT
    RST 18H
    DB 05H, 23H                         ; CONST 35: PI/2
    DB 80H                              ; ADD (last)
    JP SIN_CORE

FN_REC_EXP:
    DW FN_REC_COS                       ; link to previous function record
    DB 3, "EXP", 0AH                    ; name, then type (numeric result)

; -----------------------------------------------------------------------------
; EXP(x)
; -----------------------------------------------------------------------------
; n = INT(x * 2/LN 10) counts half decades; r = x - n * LN10/2 is in
; 0..1.15, with LN10/2 split as 1.151 + 2.92546497E-4 to keep digits. With
; z = r^2:
;
;   A = z^2 + c16*z + c15,  B = r * (c14*z^2 + c13*z + c12)
;   e^r = (A + B) / (A - B)
;
; and e^x = e^r * 10^(n/2): for an odd n the result is divided by SQR 10
; and n made even, then n/2 is added to the exponent. |n| of 1000 or more,
; or n of 126 or more, is Overflow; n below -126 gives 0.
;
; EXP_CORE is also the end of x^y.
; -----------------------------------------------------------------------------
BASIC_EXP:
    CALL EVAL_NUMERIC_ARGUMENT

EXP_CORE:
    RST 18H
    DB 0CH                              ; DUP
    DB 05H, 09H                         ; CONST 9: 2/LN 10
    DB 82H                              ; MUL (last)
    CALL INT_CORE                       ; n
    LD A,(IY+08H)
    LD C,A
    AND 7FH
    CP 43H
    JR C,EXP_REDUCE                     ; |n| < 1000
    OR C
    JP P,ERROR_OVERFLOW                 ; n positive: too large

EXP_UNDERFLOW:
    CALL DISCARD_NUMBER                 ; drop n: IY -> x
    JP FP_CLEAR_NUMERIC                 ; e^x = 0

EXP_REDUCE:
    CALL DUP_NUMBER
    CALL STACK_NUMBER_TO_INTEGER        ; HL = n
    LD E,L
    LD D,H                              ; DE = n
    LD BC,007EH
    OR A
    ADC HL,BC
    JP M,EXP_UNDERFLOW                  ; n < -126
    SLA C
    SBC HL,BC
    JP NC,ERROR_OVERFLOW                ; n >= 126
    PUSH DE
    RST 18H
    DB 09H                              ; SET_Y
    DB 05H, 0AH                         ; CONST 10: 1.151
    DB 02H                              ; MUL
    DB 03H                              ; SUB
    DB 07H                              ; PUSH_Y
    DB 05H, 0BH                         ; CONST 11: 2.92546497E-4
    DB 02H                              ; MUL
    DB 03H                              ; SUB
    DB 0CH                              ; DUP
    DB 0CH                              ; DUP
    DB 02H                              ; MUL
    DB 08H                              ; SET_X
    DB 05H, 10H                         ; CONST 16: EXP c16
    DB 00H                              ; ADD
    DB 06H                              ; PUSH_X
    DB 02H                              ; MUL
    DB 05H, 0FH                         ; CONST 15: EXP c15
    DB 00H                              ; ADD
    DB 0BH                              ; POP_Y
    DB 05H, 0EH                         ; CONST 14: EXP c14
    DB 06H                              ; PUSH_X
    DB 02H                              ; MUL
    DB 05H, 0DH                         ; CONST 13: EXP c13
    DB 00H                              ; ADD
    DB 06H                              ; PUSH_X
    DB 02H                              ; MUL
    DB 05H, 0CH                         ; CONST 12: EXP c12
    DB 00H                              ; ADD
    DB 02H                              ; MUL
    DB 08H                              ; SET_X
    DB 07H                              ; PUSH_Y
    DB 06H                              ; PUSH_X
    DB 03H                              ; SUB
    DB 01H                              ; DIV
    DB 05H, 00H                         ; CONST 0: .5
    DB 00H                              ; ADD
    DB 0CH                              ; DUP
    DB 00H                              ; ADD
    DB 8AH                              ; POP_X (last)
    POP DE                              ; DE = n
    BIT 0,E
    JR Z,EXP_SCALE                      ; even
    PUSH DE
    RST 18H
    DB 06H                              ; PUSH_X
    DB 05H, 20H                         ; CONST 32: 1/SQR 10
    DB 02H                              ; MUL
    DB 8AH                              ; POP_X (last)
    POP DE
    INC D
    DEC D
    INC DE                              ; n + 1 (even)
    JR Z,EXP_SCALE                      ; n >= 0
    JP M,EXP_SCALE                      ; n < 0 (so the code below is never run)
    LD HL,FP_X+6
    INC (HL)
    DEC DE

EXP_SCALE:
    LD HL,FP_X+6                        ; X exponent
    XOR A
    OR E
    RRA                                 ; A = n/2 (seven bits)
    ADD A,(HL)
    AND 7FH
    LD (HL),A                           ; exponent + n/2
    JP RST18_PUSH_X                     ; push the result

FN_REC_FREE:
    DW FN_REC_EXP                       ; link to previous function record
    DB 4, "FREE", 0AH                   ; name, then type (numeric result)

; FREE: bytes between SYMBOL_TOP and the BASIC stack, less 256. The
; unsigned count is pushed as (count - 7FFFH) + 7FFFH, since
; INTEGER_TO_STACK takes signed values.
BASIC_FREE:
    PUSH IY
    POP HL
    LD DE,(SYMBOL_TOP)
    OR A
    SBC HL,DE
    LD DE,0100H
    SBC HL,DE                           ; HL = free bytes
    LD DE,7FFFH
    SBC HL,DE
    PUSH DE
    CALL INTEGER_TO_STACK               ; count - 7FFFH
    POP HL
    CALL INTEGER_TO_STACK               ; 7FFFH
    JP FP_ADD

FN_REC_IN:
    DW FN_REC_FREE                      ; link to previous function record
    DB 2, "IN", 0AH                     ; name, then type (numeric result)

; IN(port): the byte read from I/O port 0-255.
BASIC_IN:
    CALL EVAL_NUMERIC_ARGUMENT
    CALL STACK_TO_BYTE
    LD C,A
    IN L,(C)
    LD H,00H
    JP INTEGER_TO_STACK

; VAL helper, after ASCII_TO_FP: a number that overflowed becomes the
; largest number (VAL("1E99") = 9.999999999E+62, checked in the emulator).
VAL_CHECK_OVERFLOW:
    RET NC                              ; no number read
    RLA
    RET NC                              ; no overflow
    CALL DISCARD_NUMBER
    RST 18H
    DB 85H, 27H                         ; CONST 39: 9.999999999E+62 (last)
    RET

; -----------------------------------------------------------------------------
; INKEY$
; -----------------------------------------------------------------------------
; The key waiting in the keyboard buffer as a one-character string, or ""
; when there is none; does not wait. Reached from STRING_SYMBOL_DISPATCH.
; -----------------------------------------------------------------------------
BASIC_INKEY_STR:
    CALL GET_TOKEN
    RST 30H
    DB 93H                              ; RST 30H fn 93H: keyboard 3, input -> KB_STATUS
    RST 10H
    PUSH IY
    POP HL
    DEC HL
    LD A,C                              ; C = 00H: no key
    OR A
    JR Z,INKEY_PUSH                     ; A = 0: ""
    RST 30H
    DB 91H                              ; RST 30H fn 91H: keyboard 1, input -> KB_CHIN
    RST 10H                             ; A = 0
    LD (HL),C                           ; the character
    DEC HL
    INC A                               ; length 1

INKEY_PUSH:
    LD (HL),A                           ; length
    DEC HL
    LD (HL),01H                         ; string type byte
    PUSH HL
    POP IY
    RET

FN_REC_INT:
    DW FN_REC_IN                        ; link to previous function record
    DB 3, "INT", 0AH                    ; name, then type (numeric result)

; -----------------------------------------------------------------------------
; INT(x)
; -----------------------------------------------------------------------------
; The largest integer not above x: INT(-2.5) = -3 (checked in the
; emulator). A negative mantissa is turned into its ten's complement,
; the fraction digits are cleared, and it is complemented back; dropping
; digits of the complement rounds down.
;
; INT_CORE works on the number at IY. Destroys: AF, BC, DE, HL.
; -----------------------------------------------------------------------------
BASIC_INT:
    CALL EVAL_NUMERIC_ARGUMENT

INT_CORE:
    LD A,(IY+08H)
    AND 7FH
    SUB 40H                             ; A = decimal exponent
    JR C,INT_BELOW_ONE                  ; |x| < 1
    INC A                               ; A = integer digits
    PUSH AF
    CALL FP_COMPLEMENT_IF_NEGATIVE
    CALL FP_TEST_ZERO
    POP AF
    ADD A,03H
    LD B,A                              ; B = nibble of the last integer digit (NC)

INT_CLEAR_FRACTION:
    LD A,00H
    CALL C,FP_SET_BCD_NIBBLE            ; clear nibble B (not the first time)
    INC B
    LD A,B
    CP 10H
    JR C,INT_CLEAR_FRACTION             ; up to nibble 15
    CALL FP_COMPLEMENT_IF_NEGATIVE      ; back to a magnitude
    CALL FP_TEST_ZERO
    JP FP_NORMALIZE

INT_BELOW_ONE:
    LD A,(IY+08H)
    OR A
    JP P,FP_CLEAR_NUMERIC               ; 0 <= x < 1: 0
    CALL FP_SET_ONE                     ; -1 < x < 0: -1
    JP FP_NEGATE

FN_REC_IO:
    DW FN_REC_INT                       ; link to previous function record
    DB 2, "IO", 0AH                     ; name, then type (numeric result)

; IO(n): the word n (0-255) of the block at 1941H, the parameter block
; that BASIC_SET builds for device calls.
BASIC_IO:
    CALL EVAL_NUMERIC_ARGUMENT
    CALL STACK_TO_BYTE
    LD L,A
    LD H,00H
    LD DE,1941H
    ADD HL,HL
    ADD HL,DE                           ; HL -> word n
    LD E,(HL)
    INC HL
    LD D,(HL)
    EX DE,HL
    JP INTEGER_TO_STACK

FN_REC_LEN:
    DW FN_REC_IO                        ; link to previous function record
    DB 3, "LEN", 0AH                    ; name, then type (numeric result)

; LEN(s$): the length of the string.
BASIC_LEN:
    CALL EVAL_STRING_ARGUMENT
    PUSH IY
    CALL DISCARD_STRING
    POP HL                              ; HL -> the dropped string

PUSH_BYTE_AFTER_HL:
    INC HL
    LD L,(HL)

PUSH_BYTE_L:
    LD H,00H
    JP INTEGER_TO_STACK

FN_REC_LOG:
    DW FN_REC_LEN                       ; link to previous function record
    DB 3, "LOG", 0AH                    ; name, then type (numeric result)

; -----------------------------------------------------------------------------
; LOG(x) (natural logarithm)
; -----------------------------------------------------------------------------
; x is split into m * 10^k with m in .316..3.16 (1/SQR 10 .. SQR 10), by
; setting the exponent to 3FH and raising it once more when m is at most
; 1/SQR 10. With s = (m-1)/(m+1) and z = s^2:
;
;   LOG10 m = s * (2/LN10 + z*(c20*z^2 + c19*z + c18) /
;                           (z^3 + c23*z^2 + c22*z + c21))
;
; and LOG x = (LOG10 m + k) * LN 10. x <= 0 is Bad argument. LOG_CORE is
; also used by x^y.
; -----------------------------------------------------------------------------
BASIC_LOG:
    CALL EVAL_NUMERIC_ARGUMENT

LOG_CORE:
    CALL RST18_POP_X                    ; X = x
    LD HL,FP_X+5
    XOR A
    LD D,A
    OR (HL)                             ; d1 d2
    JP Z,ERROR_BAD_ARGUMENT             ; x = 0
    INC HL
    LD E,(HL)                           ; DE = sign/exponent
    INC E
    DEC E
    JP M,ERROR_BAD_ARGUMENT             ; x < 0
    LD (HL),3FH                         ; m = .d1d2...
    PUSH DE
    PUSH HL
    RST 18H
    DB 06H                              ; PUSH_X
    DB 85H, 20H                         ; CONST 32: 1/SQR 10 (last)
    CALL FP_COMPARE                     ; m versus 1/SQR 10
    POP HL
    JR Z,LOG_SCALE_UP
    JP P,LOG_SERIES

LOG_SCALE_UP:
    POP DE
    DEC DE                              ; one less for k
    INC (HL)                            ; m = d1.d2...
    PUSH DE

LOG_SERIES:
    RST 18H
    DB 06H                              ; PUSH_X
    DB 05H, 00H                         ; CONST 0: .5
    DB 03H                              ; SUB
    DB 05H, 00H                         ; CONST 0: .5
    DB 03H                              ; SUB
    DB 06H                              ; PUSH_X
    DB 05H, 01H                         ; CONST 1: 1
    DB 00H                              ; ADD
    DB 01H                              ; DIV
    DB 08H                              ; SET_X
    DB 0CH                              ; DUP
    DB 0CH                              ; DUP
    DB 02H                              ; MUL
    DB 08H                              ; SET_X
    DB 05H, 14H                         ; CONST 20: LOG c20
    DB 02H                              ; MUL
    DB 05H, 13H                         ; CONST 19: LOG c19
    DB 00H                              ; ADD
    DB 06H                              ; PUSH_X
    DB 02H                              ; MUL
    DB 05H, 12H                         ; CONST 18: LOG c18
    DB 00H                              ; ADD
    DB 06H                              ; PUSH_X
    DB 02H                              ; MUL
    DB 06H                              ; PUSH_X
    DB 05H, 17H                         ; CONST 23: LOG c23
    DB 00H                              ; ADD
    DB 06H                              ; PUSH_X
    DB 02H                              ; MUL
    DB 05H, 16H                         ; CONST 22: LOG c22
    DB 00H                              ; ADD
    DB 06H                              ; PUSH_X
    DB 02H                              ; MUL
    DB 05H, 15H                         ; CONST 21: LOG c21
    DB 00H                              ; ADD
    DB 01H                              ; DIV
    DB 05H, 18H                         ; CONST 24: 2/LN 10
    DB 00H                              ; ADD
    DB 82H                              ; MUL (last)
    POP HL
    LD DE,003FH
    OR A
    SBC HL,DE                           ; HL = k
    CALL INTEGER_TO_STACK
    RST 18H
    DB 00H                              ; ADD
    DB 05H, 11H                         ; CONST 17: LN 10
    DB 82H                              ; MUL (last)
    RET

; -----------------------------------------------------------------------------
; FP_MOD: x - y * INT(x/y)
; -----------------------------------------------------------------------------
; For SIN: the remainder of x (under y) divided by y, in 0..y for y > 0.
; A remainder of y or more (from rounding) gives 0.
;
; Entry:  x and y on the stack. Exit: the remainder replaces them; X = y.
; -----------------------------------------------------------------------------
FP_MOD:
    CALL DUP_TWO_NUMBERS                ; x, y, x, y
    CALL RST18_SET_X                    ; X = y
    CALL FP_DIV                         ; x, y, x/y
    CALL INT_CORE                       ; x, y, INT(x/y)
    RST 18H
    DB 02H                              ; MUL
    DB 03H                              ; SUB
    DB 8CH                              ; DUP (last)
    RES 7,(IY+08H)                      ; r, |r|
    CALL RST18_PUSH_X                   ; r, |r|, y
    CALL FP_COMPARE                     ; r
    RET M                               ; |r| < y
    JP FP_CLEAR_NUMERIC

; ORD(s$): the code of the first character; Bad argument for "". Reached
; from EVAL_PRIMARY (ORD has its own token).
BASIC_ORD:
    CALL GET_TOKEN                      ; "("
    CALL EVAL_STRING_ARGUMENT
    PUSH IY
    CALL DISCARD_STRING
    POP HL
    INC HL                              ; HL -> length
    LD A,(HL)
    OR A
    JP Z,ERROR_BAD_ARGUMENT
    JP PUSH_BYTE_AFTER_HL               ; the first character

FN_REC_PEEK:
    DW FN_REC_LOG                       ; link to previous function record
    DB 4, "PEEK", 0AH                   ; name, then type (numeric result)

; PEEK(a): the byte at a (0-65535). C000H-FFFFH read video RAM, paged in
; at 8000H-BFFFH for the read; the BASIC page map 70H is set again.
BASIC_PEEK:
    CALL EVAL_NUMERIC_ARGUMENT
    CALL STACK_NUMBER_TO_WORD           ; HL = a
    CALL VIDEO_ADDRESS_MAP              ; Cy: normal memory
    JR C,PEEK_READ
    DI
    OUT (02H),A                         ; page map with video RAM in page 2

PEEK_READ:
    LD L,(HL)
    LD A,70H
    OUT (02H),A                         ; BASIC page map
    EI
    JP PUSH_BYTE_L

FN_REC_PI:
    DW FN_REC_PEEK                      ; link to previous function record
    DB 2, "PI", 0AH                     ; name, then type (numeric result)

BASIC_PI:
    RST 18H
    DB 85H, 22H                         ; CONST 34: PI (last)
    RET

FN_REC_RND:
    DW FN_REC_PI                        ; link to previous function record
    DB 3, "RND", 0AH                    ; name, then type (numeric result)

; -----------------------------------------------------------------------------
; RND and RND(n)
; -----------------------------------------------------------------------------
; RND: (r + 32768) / 65536 for a random 16-bit r from RND_STIR, in 0..1.
; RND(n): an integer 0..n-1 (n 1-32767, else Bad argument). Random numbers
; are shifted down to the bit length of n and drawn again until one is
; below n (RND(6) gives 0-5, checked in the emulator).
; -----------------------------------------------------------------------------
BASIC_RND:
    CP 96H                              ; "("?
    JR Z,RND_RANGE
    CALL RND_STIR                          ; HL = random
    CALL INTEGER_TO_STACK
    RST 18H
    DB 05H, 26H                         ; CONST 38: 32768
    DB 00H                              ; ADD
    DB 05H, 26H                         ; CONST 38: 32768
    DB 0CH                              ; DUP
    DB 00H                              ; ADD
    DB 81H                              ; DIV (last)
    RET

RND_RANGE:
    CALL EVAL_NUMERIC_ARGUMENT
    CALL STACK_NUMBER_TO_INTEGER        ; HL = n
    BIT 7,H
    JP NZ,ERROR_BAD_ARGUMENT            ; n < 0
    LD A,H
    OR L
    JP Z,ERROR_BAD_ARGUMENT             ; n = 0
    PUSH HL
    XOR A

RND_COUNT_BITS:
    INC A
    ADD HL,HL
    JR NC,RND_COUNT_BITS                ; A = 16 - bit number of n's top bit
    DEC A                               ; A = right shift that leaves that many bits
    POP HL
    DEC HL                              ; HL = n - 1

RND_TRY:
    PUSH HL
    PUSH AF
    CALL RND_STIR                          ; HL = random
    POP AF
    LD B,A

RND_SHIFT:
    SRL H
    RR L
    DJNZ RND_SHIFT
    EX DE,HL                            ; DE = candidate
    POP HL
    OR A
    SBC HL,DE
    ADD HL,DE
    JR C,RND_TRY                        ; above n - 1: again
    EX DE,HL
    JP INTEGER_TO_STACK

FN_REC_SGN:
    DW FN_REC_RND                       ; link to previous function record
    DB 3, "SGN", 0AH                    ; name, then type (numeric result)

; SGN(x): -1, 0 or 1.
BASIC_SGN:
    CALL EVAL_NUMERIC_ARGUMENT
    LD A,(IY+06H)
    OR A
    RET Z                               ; 0
    LD A,(IY+08H)
    PUSH AF
    CALL FP_SET_ONE
    POP AF
    AND 80H
    OR (IY+08H)
    LD (IY+08H),A                       ; with x's sign
    RET

FN_REC_SIN:
    DW FN_REC_SGN                       ; link to previous function record
    DB 3, "SIN", 0AH                    ; name, then type (numeric result)

; -----------------------------------------------------------------------------
; SIN(x)
; -----------------------------------------------------------------------------
; v = x mod 2*PI (FP_MOD) is kept in X and folded into -PI/2..PI/2 by
; subtracting or adding PI; each step flips the sign of the result. The
; state is in the A and flags pushed on the stack: bit 7 (and S) chooses
; whether v is compared with PI/2 or -PI/2, bit 6 says the result is to be
; negated. With z = v^2:
;
;   SIN v = v + v*z*(c25 + c26*z + c27*z^2 + c28*z^3 + c29*z^4)
;
; (c25-c29 are close to -1/3!, 1/5!, -1/7!, 1/9!, -1/11!). SIN_CORE is used
; by COS and TAN.
; -----------------------------------------------------------------------------
BASIC_SIN:
    CALL EVAL_NUMERIC_ARGUMENT

SIN_CORE:
    RST 18H
    DB 05H, 22H                         ; CONST 34: PI
    DB 05H, 22H                         ; CONST 34: PI
    DB 80H                              ; ADD (last)
    CALL FP_MOD                         ; v = x mod 2*PI
    LD A,(IY+08H)
    OR A                                ; S = 0 (v >= 0)
    RRA                                 ; bit 7 = 0, bit 6 = 0
    PUSH AF                             ; state
    RST 18H
    DB 8AH                              ; POP_X (last)

SIN_FOLD:
    RST 18H
    DB 06H                              ; PUSH_X
    DB 85H, 23H                         ; CONST 35: PI/2 (last)
    POP AF
    PUSH AF
    CALL M,FP_NEGATE                    ; -PI/2 when state bit 7 is set
    CALL FP_COMPARE                     ; v versus +-PI/2
    POP BC
    PUSH BC                             ; B = state
    JR Z,SIN_SERIES                     ; v = +-PI/2: in range
    XOR B
    JP M,SIN_FLIP_SIDE                  ; on the inner side
    RST 18H
    DB 06H                              ; PUSH_X
    DB 85H, 22H                         ; CONST 34: PI (last)
    POP AF
    XOR 40H                             ; negate the result
    PUSH AF
    CALL P,FP_NEGATE                    ; v > PI/2: subtract PI; v < -PI/2: add PI
    RST 18H
    DB 00H                              ; ADD
    DB 8AH                              ; POP_X (last)
    JR SIN_FOLD

SIN_FLIP_SIDE:
    POP AF
    XOR 80H                             ; compare with the other bound next
    PUSH AF
    JP M,SIN_FOLD                       ; inside PI/2: check -PI/2 too

SIN_SERIES:
    RST 18H
    DB 06H                              ; PUSH_X
    DB 0CH                              ; DUP
    DB 0CH                              ; DUP
    DB 0CH                              ; DUP
    DB 02H                              ; MUL
    DB 08H                              ; SET_X
    DB 05H, 1DH                         ; CONST 29: about -1/11!
    DB 02H                              ; MUL
    DB 05H, 1CH                         ; CONST 28: about 1/9!
    DB 00H                              ; ADD
    DB 06H                              ; PUSH_X
    DB 02H                              ; MUL
    DB 05H, 1BH                         ; CONST 27: about -1/7!
    DB 00H                              ; ADD
    DB 06H                              ; PUSH_X
    DB 02H                              ; MUL
    DB 05H, 1AH                         ; CONST 26: about 1/5!
    DB 00H                              ; ADD
    DB 06H                              ; PUSH_X
    DB 02H                              ; MUL
    DB 05H, 19H                         ; CONST 25: about -1/3!
    DB 00H                              ; ADD
    DB 06H                              ; PUSH_X
    DB 02H                              ; MUL
    DB 02H                              ; MUL
    DB 80H                              ; ADD (last)
    POP AF
    ADD A,A                             ; S = state bit 6
    RET P
    JP FP_NEGATE

FN_REC_SQR:
    DW FN_REC_SIN                       ; link to previous function record
    DB 3, "SQR", 0AH                    ; name, then type (numeric result)

; -----------------------------------------------------------------------------
; SQR(x)
; -----------------------------------------------------------------------------
; x = m * 10^k with the exponent set to 3FH (m in .1..1). The start value
; .2236 + .8944*m (exact at m = .1 and 1, close to SQR m between) gets four
; Newton steps y = y + (m/y - y)/2 in Y. For an odd k, y is divided by
; SQR 10 and k raised by one; then k/2 is added to the exponent.
; x < 0 is Bad argument.
; -----------------------------------------------------------------------------
BASIC_SQR:
    CALL EVAL_NUMERIC_ARGUMENT
    BIT 7,(IY+08H)
    JP NZ,ERROR_BAD_ARGUMENT            ; x < 0
    LD A,(IY+06H)
    OR A
    RET Z                               ; SQR 0 = 0
    CALL RST18_POP_X                    ; X = x
    LD HL,FP_X+6
    LD A,(HL)
    SUB 3FH                             ; A = k
    PUSH AF
    LD (HL),3FH                         ; X = m
    RST 18H
    DB 06H                              ; PUSH_X
    DB 05H, 1FH                         ; CONST 31: .894427
    DB 02H                              ; MUL
    DB 05H, 1EH                         ; CONST 30: .223607
    DB 00H                              ; ADD
    DB 8BH                              ; POP_Y (last)
    LD B,04H                            ; four Newton steps

SQR_NEWTON:
    PUSH BC
    RST 18H
    DB 07H                              ; PUSH_Y
    DB 06H                              ; PUSH_X
    DB 07H                              ; PUSH_Y
    DB 01H                              ; DIV
    DB 07H                              ; PUSH_Y
    DB 03H                              ; SUB
    DB 05H, 00H                         ; CONST 0: .5
    DB 02H                              ; MUL
    DB 00H                              ; ADD
    DB 8BH                              ; POP_Y (last)
    POP BC
    DJNZ SQR_NEWTON
    POP AF
    BIT 0,A
    JR Z,SQR_SCALE                      ; k even
    PUSH AF
    RST 18H
    DB 07H                              ; PUSH_Y
    DB 05H, 20H                         ; CONST 32: 1/SQR 10
    DB 02H                              ; MUL
    DB 8BH                              ; POP_Y (last)
    POP AF
    INC A

SQR_SCALE:
    SRL A                               ; A = k/2 (seven bits)
    LD HL,FP_Y+6
    ADD A,(HL)
    AND 7FH
    LD (HL),A                           ; Y exponent + k/2
    JP RST18_PUSH_Y                     ; push the result

; -----------------------------------------------------------------------------
; POWER x^y (the "^" operator)
; -----------------------------------------------------------------------------
; y = 0 gives 1 (also 0^0); x = 0 gives 0. An integer y below 1000 in
; magnitude is done by repeated squaring and multiplying, with 1/x^|y|
; for a negative y, so (-2)^3 = -8. Any other y gives EXP(y * LOG x),
; which is Bad argument for x < 0 ((-8)^(1/3), checked in the emulator).
;
; Entry:  x and y on the stack. Exit: x^y replaces them.
; -----------------------------------------------------------------------------
FP_POWER:
    LD A,(IY+06H)
    OR A
    JR NZ,POWER_NONZERO_EXPONENT
    CALL DISCARD_NUMBER                 ; y = 0
    JP FP_SET_ONE                       ; 1

POWER_NONZERO_EXPONENT:
    LD A,(IY+0FH)
    OR A
    JP Z,DISCARD_NUMBER                 ; x = 0: 0
    LD A,(IY+08H)
    AND 7FH
    CP 43H
    JR NC,POWER_BY_LOG                  ; |y| >= 1000
    CALL DUP_NUMBER
    CALL STACK_NUMBER_TO_INTEGER        ; HL = y truncated
    PUSH HL
    CALL DUP_NUMBER
    CALL FP_ROUND_BCD                   ; y rounded to ten digits
    POP HL
    PUSH HL
    CALL INTEGER_TO_STACK
    CALL FP_COMPARE                     ; is y an integer?
    POP HL
    JR NZ,POWER_BY_LOG                  ; no
    BIT 7,H
    PUSH AF                             ; Z: y positive
    CALL NZ,NEG_HL                      ; HL = |y|
    PUSH HL
    RST 18H
    DB 0AH                              ; POP_X
    DB 0AH                              ; POP_X
    DB 85H, 01H                         ; CONST 1: 1 (last)

POWER_LOOP:
    POP HL
    PUSH HL
    BIT 0,L
    JR Z,POWER_SQUARE
    CALL RST18_PUSH_X
    CALL FP_MUL                         ; result *= X

POWER_SQUARE:
    POP HL
    SRL H
    RR L                                ; next bit of |y|
    LD A,H
    OR L
    JR Z,POWER_DONE
    PUSH HL
    RST 18H
    DB 06H                              ; PUSH_X
    DB 06H                              ; PUSH_X
    DB 02H                              ; MUL
    DB 8AH                              ; POP_X (last)
    JR POWER_LOOP

POWER_DONE:
    POP AF
    RET Z                               ; y positive
    RST 18H
    DB 0BH                              ; POP_Y
    DB 05H, 01H                         ; CONST 1: 1
    DB 07H                              ; PUSH_Y
    DB 81H                              ; DIV (last)
    RET

POWER_BY_LOG:
    CALL RST18_POP_Y                    ; Y = y
    CALL LOG_CORE                       ; LOG x
    CALL RST18_PUSH_Y
    CALL FP_MUL                         ; y * LOG x
    JP EXP_CORE

FN_REC_STR_STR:
    DW FN_REC_SQR                       ; link to previous function record
    DB 4, "STR$", 08H                   ; name, then type (string result)

; STR$(x): the number as PRINT shows it, without the leading space.
BASIC_STR_STR:
    CALL EVAL_NUMERIC_ARGUMENT
    CALL FP_TO_ASCII                    ; HL -> NUMBER_TEXT
    CALL DISCARD_NUMBER
    JP PUSH_STRING_AT

FN_REC_STRING_STR:
    DW FN_REC_STR_STR                   ; link to previous function record
    DB 7, "STRING$", 08H                ; name, then type (string result)

; -----------------------------------------------------------------------------
; STRING$(n, c$) / STRING$(n, code)
; -----------------------------------------------------------------------------
; n (0-254, 255 is Overflow) copies of the first character of c$ or of
; the character with that code. STRING$(n, "") is "": n is replaced by 0,
; and the empty argument string is not dropped (it stays under the
; result).
; -----------------------------------------------------------------------------
BASIC_STRING_STR:
    LD A,96H
    CALL EXPECT_TOKEN                   ; "("
    CALL EVAL_BYTE                      ; A = n
    PUSH AF
    LD A,A4H
    CALL EXPECT_TOKEN                   ; ","
    CP 02H
    JR NC,STRING_FILL_CODE              ; a number
    CALL EVAL_STRING_EXPRESSION
    LD A,(IY+01H)
    OR A
    JR Z,STRING_EMPTY_FILL              ; ""
    LD A,(IY+02H)                       ; A = first character
    CALL DISCARD_STRING
    DB 01H                              ; = LD BC,F5C1H when run from here, hiding the entry below

STRING_EMPTY_FILL:
    POP BC                              ; drop n
    PUSH AF                             ; count 0
    SCF

STRING_FILL_CODE:
    CALL NC,EVAL_BYTE                   ; A = code
    PUSH AF
    CALL EXPECT_CLOSE
    POP DE                              ; D = character
    PUSH IY
    POP HL
    DEC HL
    POP AF                              ; A = count
    INC A
    JP Z,ERROR_OVERFLOW                 ; 255
    DEC A
    JR Z,STRING_FILL_HEADER
    LD B,A                              ; B = count

STRING_FILL_LOOP:
    LD (HL),D
    DEC HL
    DJNZ STRING_FILL_LOOP

STRING_FILL_HEADER:
    LD (HL),A                           ; length
    DEC HL
    LD (HL),01H                         ; string type byte
    PUSH HL
    POP IY
    RET

FN_REC_TAN:
    DW FN_REC_STRING_STR                ; link to previous function record
    DB 3, "TAN", 0AH                    ; name, then type (numeric result)

; TAN(x) = SIN(x) / SIN(x + PI/2); x is kept in Y, which SIN_CORE does not
; use.
BASIC_TAN:
    CALL EVAL_NUMERIC_ARGUMENT
    CALL RST18_SET_Y                    ; Y = x
    CALL SIN_CORE
    RST 18H
    DB 07H                              ; PUSH_Y
    DB 05H, 23H                         ; CONST 35: PI/2
    DB 80H                              ; ADD (last)
    CALL SIN_CORE
    JP FP_DIV

FN_REC_USR:
    DW FN_REC_TAN                       ; link to previous function record
    DB 3, "USR", 0AH                    ; name, then type (numeric result)

; -----------------------------------------------------------------------------
; USR(address [, n])
; -----------------------------------------------------------------------------
; Calls machine code at address (0-65535) with HL = n (an integer); the
; code returns with RET and HL is the function value, as a signed integer.
; Without n, HL holds whatever the evaluator left in it.
; -----------------------------------------------------------------------------
BASIC_USR:
    LD A,96H
    CALL EXPECT_TOKEN                   ; "("
    CALL EVAL_NUMERIC_EXPRESSION        ; address
    CP 95H
    JR Z,USR_CLOSE                      ; no n
    LD A,A4H
    CALL EXPECT_TOKEN                   ; ","
    CALL EVAL_INTEGER                   ; HL = n
    LD A,95H

USR_CLOSE:
    CALL EXPECT_TOKEN                   ; ")"
    LD DE,INTEGER_TO_STACK
    PUSH DE                             ; the user code returns there
    PUSH HL
    CALL STACK_NUMBER_TO_WORD           ; HL = address
    EX (SP),HL                          ; HL = n
    RET                                 ; jump to the address

FN_REC_VAL:
    DW FN_REC_USR                       ; link to previous function record
    DB 3, "VAL", 0AH                    ; name, then type (numeric result)

; -----------------------------------------------------------------------------
; VAL(s$)
; -----------------------------------------------------------------------------
; Parses the start of the string as a number (ASCII_TO_FP, after a 00H
; written behind the text) and moves the number up over the string.
; VAL("12X") = 12, VAL("ABC") = 0, VAL("1E99") = 9.999999999E+62 (checked
; in the emulator).
; -----------------------------------------------------------------------------
BASIC_VAL:
    CALL EVAL_STRING_ARGUMENT
    PUSH IY
    POP HL
    INC HL                              ; HL -> length
    PUSH HL
    LD C,(HL)
    LD B,00H
    ADD HL,BC
    INC HL                              ; HL -> byte after the text
    LD A,(HL)
    LD (HL),B                           ; terminate with 00H
    EX (SP),HL
    PUSH AF
    INC HL                              ; HL -> text
    CALL ASCII_TO_FP                    ; push the number
    CALL VAL_CHECK_OVERFLOW
    POP AF
    POP HL
    LD (HL),A                           ; restore the byte
    DEC HL                              ; HL -> last byte of the string element
    EX DE,HL
    PUSH IY
    POP HL
    LD BC,0009H
    ADD HL,BC
    DEC HL                              ; HL -> last byte of the number
    LDDR                                ; move the number up over the string
    INC DE
    PUSH DE
    POP IY
    RET

FN_REC_VARPTR:
    DW FN_REC_VAL                       ; link to previous function record
    DB 6, "VARPTR", 0AH                 ; name, then type (numeric result)

; VARPTR(v): the address of variable or array element v (a signed integer,
; so addresses from 8000H are negative). SYMBOL_TYPE gets its type.
; Functions are Bad argument.
BASIC_VARPTR:
    LD A,96H
    CALL EXPECT_TOKEN                   ; "("
    AND FDH
    CP 01H
VARPTR_BAD:
    JP NZ,ERROR_BAD_ARGUMENT            ; not a variable
    EXX
    LD A,C                              ; C' = type
    AND 7FH
    LD (SYMBOL_TYPE),A
    AND 0CH
    JR NZ,VARPTR_BAD                    ; a function
    EXX
    CALL VARIABLE_ADDRESS               ; HL -> the value
    CALL INTEGER_TO_STACK
    JP EXPECT_CLOSE

FN_REC_VERNUM:
    DW FN_REC_VARPTR                    ; link to previous function record
    DB 6, "VERNUM", 0AH                 ; name, then type (numeric result)

; VERNUM: 12, for BASIC 1.2.
BASIC_VERNUM:
    LD HL,000CH
    JP INTEGER_TO_STACK

; =============================================================================
; EXPRESSION EVALUATOR
; =============================================================================
; Expressions are evaluated by recursive descent over the tokenized text,
; one routine per precedence level, lowest first:
;
;   EVAL_NUMERIC_EXPRESSION  OR, XOR          on integers
;   EXPR_AND_LAYER           AND              on integers
;   EXPR_NOT_LAYER           NOT              on integers; NOT 1=2 is -1
;   EXPR_RELATION_LAYER      < = <= > <> >=   one per term; true is -1
;   EVAL_ADD_SUB             + -, leading sign: -2^2 is -4
;   EVAL_MUL_DIV             * /
;   EXPR_POWER_LAYER         ^, left to right: 2^3^2 is 64
;   EVAL_PRIMARY             number, variable, function, ( expression )
;
; Operands are pushed on the BASIC stack and each operator replaces its
; operands with the result. The current token is kept in B' (see
; GET_TOKEN) and each level is entered with it in A too: a level reads the
; token after its operand and returns when it is not one of its operators,
; leaving that token current for the level below. The operator tokens are:
; ( 96H, ) 95H, & 97H, + 98H, < 99H, = 9AH, <= 9BH, > 9CH, <> 9DH, >= 9EH,
; ^ 9FH, / A1H, - A2H, , A4H, * A8H, XOR B2H, OR BFH, NOT C2H, AND C9H.
;
; The logical operators work on 16-bit integers (-32768..32767). XOR has a
; bug: its high byte is H OR D, so 256 XOR 256 is 256 (checked in the
; emulator); results below 256 in magnitude are right.
;
; String expressions (EVAL_STRING_EXPRESSION) have & and slicing; a string
; may appear in a numeric expression only on the left of a relation.
; =============================================================================

; Read the next token, then evaluate a numeric expression.
EVAL_NUMERIC_EXPRESSION_NEXT:
    CALL GET_TOKEN

; -----------------------------------------------------------------------------
; NUMERIC EXPRESSION: OR / XOR
; -----------------------------------------------------------------------------
; Evaluates a numeric expression starting at the current token and pushes
; its value.
;
; Entry:  B' = the current token (its first item), HL' -> the text after it.
; Exit:   the value on the BASIC stack; A = B' = the token after it.
; Destroys: BC, DE, HL, the alternate registers but HL' and BC'.
; Errors: Not understood, Type mismatch, Argument missing, and those of
;         the operations.
; -----------------------------------------------------------------------------
EVAL_NUMERIC_EXPRESSION:
    EXX
    LD A,B                              ; A = current token
    EXX
    CALL EXPR_AND_LAYER                 ; left operand

EXPR_OR_XOR_LOOP:
    EXX
    LD A,B                              ; A = token after the operand
    EXX
    CP BFH                              ; OR?
    JR Z,EXPR_OR_XOR_APPLY              ; (NC)
    CP B2H                              ; XOR?
    RET NZ                              ; neither: done
    SCF                                 ; Cy: XOR

EXPR_OR_XOR_APPLY:
    PUSH AF                             ; remember which
    CALL GET_TOKEN
    CALL EXPR_AND_LAYER                 ; right operand
    CALL POP_TWO_INTEGERS               ; HL = left, DE = right
    POP AF
    JR C,EXPR_XOR
    LD A,L
    OR E
    LD L,A                              ; L = L OR E
    LD A,H
    OR D                                ; A = H OR D
    JR EXPR_OR_XOR_PUSH

EXPR_XOR:
    LD A,L
    XOR E
    LD L,A                              ; L = L XOR E
    LD A,H
    OR D                                ; ROM bug: H OR D instead of H XOR D

EXPR_OR_XOR_PUSH:
    LD H,A
    CALL INTEGER_TO_STACK               ; push the result
    JR EXPR_OR_XOR_LOOP

; AND level: evaluates a NOT-level operand, then any "AND operand".
EXPR_AND_LAYER:
    CALL EXPR_NOT_LAYER                 ; left operand

EXPR_AND_LOOP:
    EXX
    LD A,B                              ; A = token after it
    EXX
    CP C9H                              ; AND?
    RET NZ
    CALL GET_TOKEN
    CALL EXPR_NOT_LAYER                 ; right operand
    CALL POP_TWO_INTEGERS               ; HL = left, DE = right
    LD A,L
    AND E
    LD L,A
    LD A,H
    AND D
    LD H,A                              ; HL = HL AND DE
    CALL INTEGER_TO_STACK
    JR EXPR_AND_LOOP

; NOT level: "NOT operand" (the operand is itself a NOT-level item, so
; NOT 1=2 is NOT (1=2)), or a relation.
EXPR_NOT_LAYER:
    CP C2H                              ; NOT?
    JR NZ,EXPR_RELATION_LAYER
    CALL GET_TOKEN
    CALL EXPR_NOT_LAYER                 ; its operand
    CALL STACK_NUMBER_TO_INTEGER        ; HL = operand
    LD A,L
    CPL
    LD L,A
    LD A,H
    CPL
    LD H,A                              ; HL = NOT HL
    JP INTEGER_TO_STACK

; Relation level: a sum, optionally followed by one relation and another
; sum. A string operand must be followed by a relation and a string.
EXPR_RELATION_LAYER:
    CP 02H
    JR C,EXPR_STRING_RELATION           ; 00H/01H: a string comes first
    CALL EVAL_ADD_SUB                   ; left operand
    CP 99H
    RET C
    CP 9FH
    RET NC                              ; not a relation (99H-9EH)
    PUSH AF                             ; keep the relation token
    CALL GET_TOKEN
    CALL EVAL_ADD_SUB                   ; right operand
    CALL FP_COMPARE                     ; drop both; flags = sign of left - right
    JR RELATION_PUSH_RESULT

EXPR_STRING_RELATION:
    CALL EVAL_STRING_EXPRESSION         ; left string
    CP 99H
    JP C,ERROR_TYPE_MISMATCH            ; a string with no relation
    CP 9FH
    JP NC,ERROR_TYPE_MISMATCH
    PUSH AF                             ; keep the relation token
    CALL GET_TOKEN
    CALL EVAL_STRING_EXPRESSION         ; right string
    CALL STRING_COMPARE                 ; drop both; flags = left versus right

RELATION_PUSH_RESULT:
    POP HL                              ; H = relation token (POP keeps the flags)
    LD A,H
    CALL RELATION_RESULT_DECODE         ; HL = -1 or 0
    JP INTEGER_TO_STACK

; -----------------------------------------------------------------------------
; RELATION RESULT
; -----------------------------------------------------------------------------
; Bits 2-0 of the relation token say which outcomes are true: bit 0 less,
; bit 1 equal, bit 2 greater (< 001, = 010, <= 011, > 100, <> 101,
; >= 110).
;
; Entry:  A = relation token; flags from the comparison (Z equal, M less).
; Exit:   HL = FFFFH (-1, true) or 0000H (false).
; -----------------------------------------------------------------------------
RELATION_RESULT_DECODE:
    LD HL,FFFFH                         ; true
    RRCA                                ; Cy = "less" allowed (RRCA keeps S and Z)
    JR NC,RELATION_TEST_EQUAL
    RET M                               ; less: true

RELATION_TEST_EQUAL:
    RRCA                                ; Cy = "equal" allowed
    JR NC,RELATION_TEST_GREATER
    RET Z                               ; equal: true

RELATION_TEST_GREATER:
    RRCA                                ; Cy = "greater" allowed
    JR NC,RELATION_FALSE
    JR Z,RELATION_FALSE                 ; equal is not greater
    RET P                               ; greater: true

RELATION_FALSE:
    INC HL                              ; HL = 0
    RET

; -----------------------------------------------------------------------------
; ADDITION AND SUBTRACTION LEVEL
; -----------------------------------------------------------------------------
; [+|-] term {(+|-) term}. A leading minus negates the first term (a whole
; product or power), so -2^2 is -4. E carries the sign: FFH for + (or
; none), 00H for -; INC E then gives Z for + and NZ for -. FP_ADD keeps the
; flags, so CALL Z,FP_ADD / CALL NZ,FP_SUB runs only one of them.
;
; Entry:  A = current token.
; Exit:   the sum on the BASIC stack; A = B' = the token after it, NZ.
; Destroys: BC, DE, HL.
; -----------------------------------------------------------------------------
EVAL_ADD_SUB:
    CALL EXPR_ADD_SUB_OPERATOR          ; a leading sign and the first term?
    CALL NZ,EVAL_MUL_DIV                ; no sign: the first term (E = FFH)
    INC E
    CALL NZ,FP_NEGATE                   ; leading minus

EVAL_ADD_SUB_LOOP:
    CALL EXPR_ADD_SUB_OPERATOR          ; "+ term" or "- term"?
    RET NZ                              ; no more
    INC E                               ; Z for +
    CALL Z,FP_ADD
    CALL NZ,FP_SUB
    JR EVAL_ADD_SUB_LOOP

; If the current token is + or -, read it and the term after it: Z, and
; E = FFH for +, 00H for -. Otherwise NZ, A = the token, E = FFH.
EXPR_ADD_SUB_OPERATOR:
    EXX
    LD A,B                              ; A = current token
    EXX
    LD E,FFH                            ; +
    CP 98H                              ; "+"?
    JR Z,EXPR_SIGNED_TERM
    CP A2H                              ; "-"?
    RET NZ
    INC E                               ; E = 00H: -

EXPR_SIGNED_TERM:
    CALL GET_TOKEN
    CALL EVAL_MUL_DIV                   ; the term
    XOR A                               ; Z
    RET

; Multiplication level: power {(*|/) power}. D keeps the operator; FP_MUL
; keeps the flags for the CALL Z / CALL NZ pair.
EVAL_MUL_DIV:
    CALL EXPR_POWER_LAYER               ; left operand

EVAL_MUL_DIV_LOOP:
    EXX
    LD A,B                              ; A = token after it
    EXX
    CP A8H                              ; "*"?
    JR Z,EVAL_MUL_DIV_APPLY
    CP A1H                              ; "/"?
    RET NZ

EVAL_MUL_DIV_APPLY:
    LD D,A                              ; D = operator
    CALL GET_TOKEN
    CALL EXPR_POWER_LAYER               ; right operand
    PUSH DE
    LD A,D
    CP A8H
    CALL Z,FP_MUL
    CALL NZ,FP_DIV
    POP DE
    JR EVAL_MUL_DIV_LOOP

; Power level: primary {^ primary}, applied left to right. DE (the sign
; and operator of the levels below) is kept on the stack.
EXPR_POWER_LAYER:
    PUSH DE
    CALL EVAL_PRIMARY                   ; left operand

EXPR_POWER_LOOP:
    POP DE
    EXX
    LD A,B                              ; A = token after it
    EXX
    CP 9FH                              ; "^"?
    RET NZ
    PUSH DE
    CALL GET_TOKEN
    CALL EVAL_PRIMARY                   ; the exponent (no sign allowed: 2^-1 is an error)
    CALL FP_POWER                          ; power
    JR EXPR_POWER_LOOP

ERROR_ARGUMENT_MISSING:
    RST 08H                             ; report an error
    DB 03H                              ; error code 03H: Argument missing

; -----------------------------------------------------------------------------
; PRIMARY
; -----------------------------------------------------------------------------
; A numeric operand: a number (already pushed by GET_TOKEN), a numeric
; variable or array element, a built-in or DEF function, ORD, ATN, or a
; parenthesized expression. ORD and ATN have tokens of their own because
; their names start with the keywords OR and AT.
;
; Entry:  A = current token.
; Exit:   the value on the BASIC stack; A = B' = the token after it.
; Errors: Type mismatch for a string, Argument missing at the end of the
;         statement, Not understood for another token or a missing ")".
; -----------------------------------------------------------------------------
EVAL_PRIMARY:
    PUSH AF
    CALL CHECK_MEMORY_256               ; room for the stack element
    POP AF
    CP C0H                              ; ORD
    JP Z,BASIC_ORD                          ; ORD
    CP B1H                              ; ATN
    JP Z,BASIC_ATN                          ; ATN
    CP 02H
    JP C,ERROR_TYPE_MISMATCH            ; 00H/01H: a string
    JP Z,GET_TOKEN                      ; 02H: a number, already pushed
    CP FDH
    JR NC,ERROR_ARGUMENT_MISSING        ; ":", "!" or end of line
    CP 96H                              ; "("?
    JR NZ,PRIMARY_SYMBOL_DISPATCH
    CALL EVAL_NUMERIC_EXPRESSION_NEXT   ; the expression inside
    CP 95H                              ; ")"?
    JP Z,GET_TOKEN

PRIMARY_SYMBOL_DISPATCH:
    CP 03H                              ; a numeric name? (also catches a missing ")")
    JP NZ,ERROR_NOT_UNDERSTOOD
    CALL VARIABLE_ADDRESS               ; HL -> its value, C = type; next token read
    BIT 3,C                             ; built-in function?
    JP NZ,DBADH                         ; jump to its code (JP (HL) in D4)
    BIT 2,C                             ; DEF function?
    JP Z,PUSH_NUMBER_VAR                ; no: push the variable's value

; -----------------------------------------------------------------------------
; CALL A DEF FUNCTION
; -----------------------------------------------------------------------------
; Evaluates a function defined with DEF name[(parameter)]=expression. The
; symbol's value holds the address of the DEF line and a pointer to the
; text after the name there. The call saves the text pointer, CUR_LINE,
; SYMBOL_END, SYMBOL_TOP and VALUE_TYPE, evaluates the argument, switches
; the text pointer to the DEF line, and stores the argument in a fresh
; symbol entry for the parameter, which hides a variable of the same name.
; The expression after "=" is evaluated, then everything is restored;
; restoring SYMBOL_END and SYMBOL_TOP discards the parameter entry and any
; variable created by the expression.
;
; The argument must start with a number, string or variable: F(-1) and
; F((-1)) are Not understood (F((-1)) checked in the emulator). The call and the
; definition must agree on having a parameter.
;
; Entry:  A = token after the name; HL -> the symbol's value; C = type.
; Exit:   the function value on the BASIC stack; A = B' = token after it.
; Errors: Not understood, Type mismatch.
; -----------------------------------------------------------------------------
CALL_DEF_FUNCTION:
    LD D,(IX+01H)                       ; D = VALUE_TYPE
    PUSH DE
    PUSH HL
    SUB 96H
    SUB 01H
    SBC A,A                             ; A = FFH if the token is "(" (an argument), else 00H
    PUSH AF
    LD A,C                              ; A = function type
    JR Z,DEF_CALL_FRAME                 ; no argument
    EX AF,AF'                           ; A' = function type
    CALL GET_TOKEN                      ; first item of the argument
    OR A
    JP M,ERROR_NOT_UNDERSTOOD           ; a token: not allowed here
    LD (IX+01H),A                       ; VALUE_TYPE = its type (bit 1: numeric)
    CALL EVAL_BY_VALUE_TYPE             ; push the argument
    LD A,95H
    CALL EXPECT_TOKEN                   ; ")"
    EX AF,AF'                           ; A = function type

DEF_CALL_FRAME:
    EX AF,AF'                           ; A' = function type
    POP AF                              ; A = argument flag
    LD HL,(SYMBOL_TOP)
    EX (SP),HL                          ; save SYMBOL_TOP; HL -> the symbol's value
    PUSH HL
    LD HL,(SYMBOL_END)
    EX (SP),HL                          ; save SYMBOL_END
    EXX
    PUSH HL                             ; save the text pointer
    LD HL,(CUR_LINE)
    PUSH HL                             ; save CUR_LINE
    PUSH BC                             ; save the current token
    EXX
    LD E,(HL)
    INC HL
    LD D,(HL)
    INC HL
    LD (CUR_LINE),DE                    ; CUR_LINE = the DEF line
    LD E,(HL)
    INC HL
    LD D,(HL)                           ; DE -> text after the name in the DEF
    EX DE,HL
    EXX                                 ; HL' = that pointer
    LD C,A                              ; C = argument flag
    CALL GET_TOKEN                      ; token after the name in the DEF
    SUB 96H
    SUB 01H
    SBC A,A                             ; FFH if "("
    XOR C
    JP NZ,ERROR_NOT_UNDERSTOOD          ; call and DEF disagree
    XOR C
    JR Z,DEF_EVALUATE_BODY              ; no parameter
    CALL GET_TOKEN                      ; the parameter name
    AND 81H
    CP 01H
    JP NZ,ERROR_NOT_UNDERSTOOD          ; not a plain variable
    EXX                                 ; C' = its type, DE' -> its value
    BIT 7,C                             ; just created?
    CALL Z,SYMBOL_CREATE_VALUE          ; no: make a fresh entry that hides it
    LD A,C
    XOR (IX+01H)
    AND 02H
    JP NZ,ERROR_TYPE_MISMATCH           ; parameter and argument types differ
    PUSH DE
    EXX
    POP HL                              ; HL -> the parameter's value
    CALL STORE_VALUE_VAR                ; pop the argument into it
    CALL GET_TOKEN
    LD A,95H
    CALL EXPECT_TOKEN                   ; ")"

DEF_EVALUATE_BODY:
    LD A,9AH
    CALL EXPECT_TOKEN                   ; "="
    EX AF,AF'                           ; A = function type
    LD (IX+01H),A                       ; VALUE_TYPE = it
    CALL EVAL_BY_VALUE_TYPE             ; push the function value
    POP BC
    POP HL
    LD (CUR_LINE),HL
    POP HL
    EXX                                 ; restore the token and text pointer
    POP HL
    LD (SYMBOL_END),HL
    POP HL
    LD (SYMBOL_TOP),HL                  ; drop the parameter and new variables
    POP AF
    LD (VALUE_TYPE),A
    RET

; Evaluate a numeric expression if VALUE_TYPE bit 1 is set, else a string
; expression, from the current token.
EVAL_BY_VALUE_TYPE:
    BIT 1,(IX+01H)
    JP NZ,EVAL_NUMERIC_EXPRESSION

; -----------------------------------------------------------------------------
; STRING EXPRESSION
; -----------------------------------------------------------------------------
; term {& term}. A term is a string operand followed by any number of
; slices. Concatenation joins the top two strings in place on the BASIC
; stack; the result may be at most 254 characters (Overflow otherwise).
;
; A string element is 01H, the length, then the text, with IY at the 01H.
;
; Entry:  B' = current token.
; Exit:   the string on the BASIC stack; A = B' = the token after it.
; Destroys: BC, DE, HL.
; -----------------------------------------------------------------------------
EVAL_STRING_EXPRESSION:
    EXX
    LD A,B                              ; A = current token
    EXX
    CALL STRING_TERM_LAYER              ; first string

STRING_CONCAT_LOOP:
    EXX
    LD A,B                              ; A = token after it
    EXX
    CP 97H                              ; "&"?
    RET NZ
    CALL GET_TOKEN
    CALL STRING_TERM_LAYER              ; second string, on top
    PUSH IY
    POP HL
    INC HL                              ; HL -> second length
    LD E,L
    LD D,H                              ; DE -> second length
    LD C,(HL)
    LD B,00H
    ADD HL,BC
    INC HL                              ; HL -> first string's 01H
    PUSH HL
    POP IY                              ; IY -> first string
    INC HL                              ; HL -> first length
    LD C,(HL)                           ; BC = first length
    CALL CHECK_MEMORY_256
    PUSH HL
    ADD HL,BC                           ; HL -> last character of the first
    LD A,C
    OR A
    LD A,(DE)                           ; A = second length
    JR Z,STRING_CONCAT_LENGTH           ; the first is empty
    LDDR                                ; move the first text down to end just below the second text

STRING_CONCAT_LENGTH:
    POP HL                              ; HL -> first length
    ADD A,(HL)                          ; A = total length
    LD (DE),A                           ; store it below the joined text
    JP C,ERROR_OVERFLOW                 ; more than 255
    CP FFH
    JP Z,ERROR_OVERFLOW                 ; 255 is not allowed either
    LD C,(HL)                           ; BC = first length
    LD E,L
    LD D,H
    DEC DE
    DEC DE                              ; DE -> last character of the second
    ADD HL,BC                           ; HL -> last byte of the first element
    EX DE,HL
    LD C,A
    INC BC                              ; length byte + text
    LDDR                                ; move the joined string up to end there
    EX DE,HL                            ; HL -> the byte below it
    LD (HL),01H                         ; string type byte
    PUSH HL
    POP IY                              ; IY -> the result
    JR STRING_CONCAT_LOOP

; -----------------------------------------------------------------------------
; STRING TERM AND SLICES
; -----------------------------------------------------------------------------
; A string operand followed by slices such as A$(2:3), applied left to right
; (A$(2:3)(2) is the second character of A$(2:3)). PARSE_SUBSTRING_RANGE
; gives the first (E) and last (D) character; the last is cut to the
; length and a first of 0 counts as 1. An empty or reversed range gives the
; empty string (A$(4:2) is ""). The slice is moved up to end where the
; string ended.
; -----------------------------------------------------------------------------
STRING_TERM_LAYER:
    CALL STRING_PRIMARY_DISPATCH        ; the operand

STRING_SLICE_LOOP:
    EXX
    LD A,B                              ; A = token after it
    EXX
    CP 96H                              ; "("?
    RET NZ
    CALL PARSE_SUBSTRING_RANGE          ; E = first, D = last
    PUSH IY
    POP HL
    INC HL                              ; HL -> length
    LD A,(HL)
    LD C,A
    LD B,00H                            ; BC = length
    CP D
    JR C,STRING_SLICE_CHECK
    LD A,D

STRING_SLICE_CHECK:
    LD D,A                              ; D = last, at most the length
    OR A
    JR Z,STRING_SLICE_EMPTY
    LD A,C
    CP E
    JR C,STRING_SLICE_EMPTY             ; first beyond the end
    INC E
    DEC E
    JR NZ,STRING_SLICE_COUNT
    INC E                               ; first 0 counts as 1

STRING_SLICE_COUNT:
    LD A,D
    SUB E                               ; A = last - first
    JR NC,STRING_SLICE_COPY

STRING_SLICE_EMPTY:
    ADD HL,BC                           ; HL -> last character
    XOR A                               ; length 0
    JR STRING_SLICE_HEADER

STRING_SLICE_COPY:
    INC A                               ; A = characters in the slice
    PUSH HL
    ADD HL,BC
    EX DE,HL                            ; DE -> last character; H = last of the slice
    LD C,H
    POP HL
    ADD HL,BC                           ; HL -> last character of the slice
    LD C,A
    LDDR                                ; move the slice up
    EX DE,HL                            ; HL -> byte below it

STRING_SLICE_HEADER:
    LD (HL),A                           ; length
    DEC HL
    LD (HL),01H                         ; string type byte
    PUSH HL
    POP IY                              ; IY -> the result
    JR STRING_SLICE_LOOP                ; another slice?

; Not called: the same code as CLAMP_BYTE_ARG.
CLAMP_BYTE_ARG_UNUSED:
    CALL EVAL_INTEGER
    LD D,00H
    INC H
    RET Z                               ; negative: 00H
    DEC D
    DEC H
    RET NZ                              ; above 255: FFH
    LD D,L
    RET

; -----------------------------------------------------------------------------
; STRING OPERAND
; -----------------------------------------------------------------------------
; A quoted string (already pushed by GET_TOKEN), INKEY$, a string variable
; or array element, a built-in string function or a DEF string function.
;
; Entry:  B' = current token, C' = its type.
; Exit:   the string on the BASIC stack; A = B' = the token after it.
; Errors: Type mismatch for a number, Argument missing at the end of the
;         statement, Not understood for another token.
; -----------------------------------------------------------------------------
STRING_PRIMARY_DISPATCH:
    CALL CHECK_MEMORY_256
    EXX
    PUSH BC
    EXX
    POP BC                              ; B = token, C = type
    LD A,B
    CP 01H
    JP C,GET_TOKEN                      ; 00H: a quoted string, already pushed
    JR Z,STRING_SYMBOL_DISPATCH         ; 01H: a string name
    CP 04H
    JR C,ERROR_TYPE_MISMATCH            ; 02H/03H: a number
    CP FDH
    JP C,ERROR_NOT_UNDERSTOOD           ; a token
    RST 08H                             ; ":", "!" or end of line
    DB 03H                              ; error code 03H: Argument missing

STRING_SYMBOL_DISPATCH:
    LD A,C
    CP C5H                              ; INKEY$ (GET_TOKEN sets C = C5H)
    JP Z,BASIC_INKEY_STR                          ; INKEY$
    CALL VARIABLE_ADDRESS               ; HL -> its value, C = type; next token read
    BIT 3,C                             ; built-in function?
    JP NZ,DBADH                         ; jump to its code (JP (HL) in D4)
    BIT 2,C                             ; DEF function?
    JP NZ,CALL_DEF_FUNCTION
    JP PUSH_STRING_VAR                  ; push the variable's string

ERROR_TYPE_MISMATCH:
    RST 08H                             ; report an error
    DB 0EH                              ; error code 0EH: Type mismatch

; =============================================================================
; SYMBOL TABLE
; =============================================================================
; Variables and functions are entries chained from SYMBOL_END (the newest)
; back to the oldest; the chain then continues into the built-in function
; records in ROM (FN_REC_...), which have the same layout and end with a
; link of 0000H. New entries go at SYMBOL_TOP.
;
;   +0  link to the previous entry
;   +2  name length
;   +3  name: letters, digits, ".", the accented letters (00H-08H in the
;       text), and keyword tokens A9H-FCH; a string name ends with "$"
;   +n  type: bit 1 numeric (else string), bit 0 array, bit 2 DEF function,
;       bit 3 built-in function, bit 7 just created by this lookup
;   +n+1 value: a number (6 bytes), a string (capacity, length, capacity
;       bytes; 18 for a new variable), a DEF function (DEF line, text
;       pointer), built-in code, or an array (dimension count, a size word
;       per dimension, then the elements)
;
; SYMBOL_NAME_PTR (1728H) holds the text address of the name being
; looked up, for SYMBOL_CREATE.
; =============================================================================

; -----------------------------------------------------------------------------
; CREATE A SYMBOL ENTRY
; -----------------------------------------------------------------------------
; Links a new entry at SYMBOL_TOP and copies the name from SYMBOL_NAME_PTR.
; The name ends before a byte that cannot be in a name, or after "$".
;
; Exit:   HL -> the type byte (not written); SYMBOL_TOP -> it too;
;         DE -> text after the name; A = the last name character.
; Destroys: C.
; -----------------------------------------------------------------------------
SYMBOL_CREATE:
    CALL CHECK_MEMORY_256
    LD DE,(SYMBOL_END)                  ; DE = previous newest entry
    LD HL,(SYMBOL_TOP)
    LD (SYMBOL_END),HL                  ; the new entry becomes the newest
    LD (HL),E
    INC HL
    LD (HL),D                           ; link
    INC HL
    LD C,00H                            ; C = name length
    PUSH HL                             ; HL -> length byte
    LD DE,(SYMBOL_NAME_PTR)             ; DE -> name in the text

SYMBOL_NAME_COPY:
    LD A,(DE)
    CP FDH
    JR NC,SYMBOL_NAME_END               ; ":", "!" or end of line
    CP 20H
    JR C,SYMBOL_NAME_CHAR               ; accented letter
    CP 24H
    JR Z,SYMBOL_NAME_STORE              ; "$": store it, then stop (NC)
    CP 2EH
    JR Z,SYMBOL_NAME_CHAR               ; "."
    CP 30H
    JR C,SYMBOL_NAME_END                ; other punctuation
    CP 3AH
    JR C,SYMBOL_NAME_CHAR               ; digit
    CP 3FH
    JR C,SYMBOL_NAME_END                ; : ; < = >
    CP 60H
    JR C,SYMBOL_NAME_CHAR               ; ? @ A-Z [ \ ] ^ _
    CP A9H
    JR C,SYMBOL_NAME_END                ; 60H-A8H: operator tokens
; A9H-FCH: keyword tokens inside a name are part of it

SYMBOL_NAME_CHAR:
    SCF                                 ; Cy: continue after this character

SYMBOL_NAME_STORE:
    INC DE
    INC C
    INC HL
    LD (HL),A
    JR C,SYMBOL_NAME_COPY

SYMBOL_NAME_END:
    LD A,(HL)                           ; A = last name character
    INC HL                              ; HL -> type byte
    LD (SYMBOL_TOP),HL
    EX (SP),HL
    LD (HL),C                           ; name length
    POP HL
    RET

; Initialize a numeric value (six zero bytes) at SYMBOL_TOP and advance it.
INIT_NUMERIC_SYMBOL:
    CALL CHECK_MEMORY_256
    LD HL,(SYMBOL_TOP)
    LD B,06H
    XOR A

INIT_NUMERIC_NEXT:
    LD (HL),A
    INC HL
    DJNZ INIT_NUMERIC_NEXT
    JR SET_SYMBOL_TOP

; Initialize a value at SYMBOL_TOP by VALUE_TYPE: a zero number, or an
; empty string of capacity C.
INIT_VALUE_BY_TYPE:
    BIT 1,(IX+01H)                      ; numeric?
    JR NZ,INIT_NUMERIC_SYMBOL

; Initialize an empty string of capacity C at SYMBOL_TOP: capacity,
; length 0, C bytes.
INIT_STRING_SYMBOL:
    CALL CHECK_MEMORY_256
    LD HL,(SYMBOL_TOP)
    LD (HL),C                           ; capacity
    INC HL
    LD B,00H
    LD (HL),B                           ; length 0
    ADD HL,BC
    INC HL                              ; past the text

SET_SYMBOL_TOP:
    LD (SYMBOL_TOP),HL
    RET

; -----------------------------------------------------------------------------
; LOOK UP A NAME
; -----------------------------------------------------------------------------
; Searches the chain from SYMBOL_END for the name at HL. An entry matches
; when its name equals the text and the text then ends the name: the name
; ends in "$", or the next byte is a space, ":", "!", end of line or an
; operator token (80H-A8H). A letter, digit or keyword token after it
; means a longer name.
;
; Entry:  HL -> name in the text (called from GET_TOKEN with the alternate
;         registers active).
; Exit:   Cy: found; C = type (bit 7 cleared), DE -> the value, HL -> text
;         after the name.
;         NC: not found; HL -> the name (SYMBOL_NAME_PTR keeps it too).
; Destroys: A, B.
; -----------------------------------------------------------------------------
SYMBOL_LOOKUP:
    LD (SYMBOL_NAME_PTR),HL
    LD HL,SYMBOL_END+1                  ; the chain head is a link too
    DB 3EH                              ; = LD A,E1H when run from here, hiding the entry below

SYMBOL_CHAIN_NEXT:
    POP HL                              ; HL -> high byte of the entry's link
    LD D,(HL)
    DEC HL
    LD E,(HL)                           ; DE = next (older) entry
    LD A,E
    OR D
    LD HL,(SYMBOL_NAME_PTR)
    RET Z                               ; end of chain: not found (NC)
    EX DE,HL                            ; HL -> entry, DE -> name in the text
    INC HL
    PUSH HL                             ; keep the entry's link address
    INC HL
    LD B,(HL)                           ; B = name length

SYMBOL_NAME_COMPARE:
    LD A,(DE)
    INC DE
    INC HL
    CP (HL)
    JR NZ,SYMBOL_CHAIN_NEXT             ; differs: try the next entry
    DJNZ SYMBOL_NAME_COMPARE
    CP 24H
    JR Z,SYMBOL_FOUND                   ; name ends in "$"
    LD A,(DE)                           ; byte after the name in the text
    CP 20H
    JR Z,SYMBOL_FOUND                   ; space
    CP FDH
    JR NC,SYMBOL_FOUND                  ; ":", "!", end of line
    CP A9H
    JR NC,SYMBOL_CHAIN_NEXT             ; keyword token: a longer name
    RLA
    JR NC,SYMBOL_CHAIN_NEXT             ; below 80H: a longer name

SYMBOL_FOUND:
    POP AF                              ; drop the link address
    INC HL                              ; HL -> type byte
    RES 7,(HL)                          ; not new
    SCF                                 ; found
    JR SYMBOL_RETURN

; -----------------------------------------------------------------------------
; CREATE A VARIABLE
; -----------------------------------------------------------------------------
; Creates an entry for the name at SYMBOL_NAME_PTR: a string variable (name
; ending in "$", type 00H, capacity 18) or a numeric one (type 02H, value
; 0), with bit 7 of the type set to mark it new.
;
; Exit:   as SYMBOL_LOOKUP when found: C = type, DE -> the value, HL -> text
;         after the name.
; -----------------------------------------------------------------------------
SYMBOL_CREATE_VALUE:
    CALL SYMBOL_CREATE
    SUB 24H
    JR Z,SYMBOL_SET_TYPE                ; "$": type 00H
    LD A,02H                            ; numeric

SYMBOL_SET_TYPE:
    LD (HL),A                           ; type
    PUSH HL
    INC HL
    LD (SYMBOL_TOP),HL
    JR NZ,SYMBOL_INIT_NUMBER
    LD C,12H
    CALL INIT_STRING_SYMBOL             ; empty string, capacity 18
    XOR A                               ; Z

SYMBOL_INIT_NUMBER:
    CALL NZ,INIT_NUMERIC_SYMBOL         ; value 0
    POP HL
    SET 7,(HL)                          ; new

SYMBOL_RETURN:
    LD C,(HL)                           ; C = type
    INC HL
    EX DE,HL                            ; DE -> value, HL -> text after the name
    RET

ERROR_BAD_SUBSCRIPT:
    RST 08H                             ; report an error
    DB 05H                              ; error code 05H: Bad subscript

; -----------------------------------------------------------------------------
; VARIABLE ADDRESS
; -----------------------------------------------------------------------------
; Address of the variable just read by GET_TOKEN. For an array, reads the
; subscripts in "(" ")", one per dimension, separated by ",", and returns
; the element's address. Subscripts run from 0 to the dimension's size - 1
; and the elements are stored with the last subscript varying fastest. A
; number element takes 6 bytes; a string element takes its capacity + 2,
; the capacity being read from the first element.
;
; Entry:  DE' -> the value, C' = type (from GET_TOKEN). VARIABLE_ADDRESS_ALT
;         is entered with the alternate registers active.
; Exit:   HL -> the value or element, C = type; the next token is read.
; Destroys: AF, BC, DE.
; Errors: Bad subscript, Not understood.
; -----------------------------------------------------------------------------
VARIABLE_ADDRESS:
    EXX

VARIABLE_ADDRESS_ALT:
    PUSH DE
    BIT 0,C                             ; array?
    LD A,C
    EXX
    POP HL                              ; HL -> the value
    LD C,A                              ; C = type
    JP Z,GET_TOKEN                      ; not an array: done
    LD A,96H
    CALL EXPECT_TOKEN_NEXT              ; "("
    XOR A                               ; Z: no "," before the first subscript
    LD E,A
    LD D,A
    LD A,(HL)                           ; A = number of dimensions
    INC HL
    EX DE,HL                            ; DE -> first size, HL = 0: element number
    PUSH BC                             ; keep the type

ARRAY_SUBSCRIPT:
    PUSH HL                             ; element number so far
    PUSH AF                             ; dimensions left
    LD A,A4H
    CALL NZ,EXPECT_TOKEN                ; "," after the first subscript
    CALL EVAL_INTEGER                   ; HL = subscript
    EX DE,HL
    LD C,(HL)
    INC HL
    LD B,(HL)                           ; BC = size of this dimension
    INC HL
    EX DE,HL                            ; DE -> next size
    OR A
    SBC HL,BC
    JR NC,ERROR_BAD_SUBSCRIPT           ; subscript >= size (or negative)
    ADD HL,BC                           ; HL = subscript
    POP AF
    PUSH AF
    PUSH DE

ARRAY_SCALE_INDEX:
    DEC A
    JR Z,ARRAY_ADD_INDEX                ; no later dimensions
    EX DE,HL
    LD C,(HL)
    INC HL
    LD B,(HL)                           ; BC = size of a later dimension
    INC HL
    PUSH HL
    PUSH AF
    CALL MUL16                          ; HL = subscript * that size
    POP AF
    POP DE
    JR ARRAY_SCALE_INDEX

ARRAY_ADD_INDEX:
    POP DE                              ; DE -> next size
    POP AF
    POP BC
    ADD HL,BC                           ; element number += scaled subscript
    DEC A
    JR NZ,ARRAY_SUBSCRIPT               ; next dimension (NZ: "," expected)
    LD A,95H
    CALL EXPECT_TOKEN                   ; ")"
    EX DE,HL                            ; HL -> first element, DE = element number
    POP BC                              ; C = type
    BIT 1,C
    LD BC,0006H                         ; number: 6 bytes
    JR NZ,ARRAY_ELEMENT_OFFSET
    LD C,(HL)                           ; string: capacity
    INC BC
    INC BC                              ; + capacity and length bytes

ARRAY_ELEMENT_OFFSET:
    PUSH HL
    CALL MUL16                          ; HL = element number * element size
    POP DE
    ADD HL,DE                           ; HL -> the element
    RET

; =============================================================================
; FLOATING-POINT ARITHMETIC
; =============================================================================
; The four operations work on the two numbers at the top of the BASIC stack
; (see NUMBERS ON THE BASIC STACK below): y at IY is the top element, x at
; IY+9 is the one under it. The result replaces x and y is dropped, so IY
; ends 9 higher. Byte offsets from the top-of-stack IY are therefore:
;
;   y:  IY+1 guard, IY+2-6 mantissa, IY+7 overflow, IY+8 sign/exponent
;   x:  IY+0AH guard, IY+0BH-0FH mantissa, IY+10H overflow, IY+11H sign/exp
;
; Mantissas are packed BCD and all carries are decimal (ADC/SBC + DAA). The
; guard byte holds two digits below the tenth, so a result carries twelve
; significant digits until FP_ROUND_BCD rounds it to ten. The results are
; normalized with FP_NORMALIZE but not rounded.
;
; Negative operands of an addition are turned into ten's complement
; (100000000000000 - mantissa over the seven bytes) and added; a result
; whose overflow byte is not zero is negative and is complemented back.
;
; The largest exponent a result may get is 7EH: 9.999999999E+62 is the
; largest number, and 1E62*10 or 1E63 typed in report Overflow (checked in
; the emulator). FP_DIV does not check for overflow: a quotient whose
; exponent would pass 7FH becomes 0 (PRINT 1E60/1E-10 prints 0, checked in
; the emulator).
;
; FP_ADD, FP_SUB and FP_MUL return with AF unchanged. The four operations
; are RST 18H operations 0-3 (+, /, *, -) and FP_NEGATE is operation 4.
; =============================================================================

; -----------------------------------------------------------------------------
; FLOATING-POINT SUBTRACTION (RST 18H operation 3)
; -----------------------------------------------------------------------------
; x - y: negates y and continues with the addition.
;
; Entry:  x at IY+9, y at IY.
; Exit:   x - y at the new IY (old IY+9); AF preserved.
; Destroys: BC, DE, HL.
; -----------------------------------------------------------------------------
FP_SUB:
    PUSH AF                             ; keep the caller's AF
    CALL FP_NEGATE                      ; y = -y (zero stays positive)
    POP AF                              ; and add

; -----------------------------------------------------------------------------
; FLOATING-POINT ADDITION (RST 18H operation 0)
; -----------------------------------------------------------------------------
; x + y. The operand with the smaller exponent is shifted down by the
; exponent difference, so both have the larger exponent, which x takes.
; With equal signs the mantissas are added. With different signs the
; negative one is complemented, both are added as positive numbers, and a
; negative sum is complemented back and given a minus sign.
;
; Entry:  x at IY+9, y at IY.
; Exit:   x + y at the new IY (old IY+9), normalized; AF preserved.
; Destroys: BC, DE, HL.
; Errors: Overflow (from FP_NORMALIZE).
; -----------------------------------------------------------------------------
FP_ADD:
    PUSH AF                             ; keep the caller's AF
    PUSH IY
    LD DE,0009H
    ADD IY,DE                           ; IY -> x
    EX (SP),IY                          ; IY -> y, (SP) = x; the two swap below
    LD A,(IY+08H)
    AND 7FH
    LD C,A                              ; C = y exponent
    LD A,(IY+11H)
    AND 7FH                             ; A = x exponent
    SUB C                               ; A = x exponent - y exponent
    JP P,FP_ADD_SHIFT_Y                 ; x has the larger exponent (or equal): shift y
    EX (SP),IY                          ; IY -> x, (SP) = y
    PUSH AF
    NEG                                 ; A = y exponent - x exponent
    CALL FP_DECIMAL_SHIFT               ; shift x down by that many digits
    POP BC                              ; B = x exponent - y exponent (negative)
    EX (SP),IY                          ; IY -> y, (SP) = x
    LD A,(IY+11H)
    SUB B
    LD (IY+11H),A                       ; x takes y's exponent, keeping its sign
    XOR A                               ; Z: y needs no shift

FP_ADD_SHIFT_Y:
    CALL NZ,FP_DECIMAL_SHIFT            ; shift y down by A digits
    LD A,(IY+08H)
    XOR (IY+11H)                        ; bit 7 set when the signs differ
    RLCA                                ; Cy = signs differ
    CALL NC,FP_BCD_ADD_MANTISSA         ; same sign: x mantissa += y mantissa
    EX (SP),IY                          ; IY -> x, (SP) = y
    JR NC,FP_ADD_DONE                   ; same sign: done
    CALL FP_TO_COMPLEMENT               ; x negative: complement it, make it positive
    EX (SP),IY                          ; IY -> y
    CALL FP_TO_COMPLEMENT               ; y negative: complement it, make it positive
    CALL FP_BCD_ADD_MANTISSA            ; x += y (Cy is clear here)
    EX (SP),IY                          ; IY -> x, the result
    LD A,(IY+07H)                       ; overflow byte: 00H for a positive sum,
    OR A                                ; 99H for a negative one
    JR Z,FP_ADD_DONE                    ; positive: done
    CALL FP_COMPLEMENT_MANTISSA         ; negative: back to a magnitude
    LD A,80H
    XOR (IY+08H)
    LD (IY+08H),A                       ; and give it a minus sign

FP_ADD_DONE:
    POP AF                              ; drop the y pointer: IY stays at x

FP_FINISH_RESULT:
    CALL FP_NORMALIZE                   ; normalize x (FP_MUL and FP_DIV end here too)
    POP AF                              ; restore the caller's AF
    RET

; -----------------------------------------------------------------------------
; ADD PACKED BCD MANTISSAS
; -----------------------------------------------------------------------------
; Adds the seven mantissa bytes of y (IY+1-7) to x (IY+0AH-10H), lowest
; byte first, with decimal carry. The overflow bytes are 00H, so a carry
; out of the top mantissa digit lands in x's overflow byte.
;
; Entry:  IY -> y; Cy is added into the lowest byte (callers clear it).
; Exit:   x mantissa updated; AF preserved.
; Destroys: B, DE, HL.
; -----------------------------------------------------------------------------
FP_BCD_ADD_MANTISSA:
    PUSH AF
    PUSH IY
    POP DE                              ; DE -> y
    LD HL,0009H
    ADD HL,DE                           ; HL -> x
    LD B,07H                            ; seven bytes: guard, mantissa, overflow

FP_BCD_ADD_NEXT:
    INC HL                              ; next byte up
    INC DE
    LD A,(DE)                           ; y byte
    ADC A,(HL)                          ; + x byte + carry
    DAA                                 ; decimal adjust: two BCD digits and a carry
    LD (HL),A                           ; into x
    DJNZ FP_BCD_ADD_NEXT
    POP AF
    RET

; One of the factors is zero: the product is zero.
FP_MUL_ZERO:
    LD DE,0009H
    ADD IY,DE                           ; drop y: IY -> x
    CALL FP_CLEAR_NUMERIC               ; x = 0
    POP AF                              ; restore the caller's AF
    RET

; -----------------------------------------------------------------------------
; FLOATING-POINT MULTIPLICATION (RST 18H operation 2)
; -----------------------------------------------------------------------------
; x * y by decimal long multiplication. The sign is the XOR of the signs
; and the exponent the sum of the exponents less 40H. The twelve digits of
; each mantissa (ten plus the two guard digits) are unpacked one digit per
; byte below IY; the overflow digits are unpacked too and are zero. The
; work area is:
;
;   IY-13 .. IY      x digits, lowest first (x d1 at IY-2)
;   IY-27 .. IY-14   y digits, lowest first (y d1 at IY-16)
;   IY+1 .. IY+16    product digits, one per byte, lowest first
;
; The bytes of x and y above IY are cleared while unpacking, so the
; product area starts empty. For each digit of x (C counts twelve rows)
; the routine walks sixteen product positions; position k of row r takes
; x digit r * y digit j with j = k + 9 - r, so products of the low digits
; that fall below position 0 are not formed. A digit pair product comes
; from the 100-byte BCD table at C003H (in D4, BCD_MULTIPLICATION_TABLE),
; entry 10*x + y. The product digit plus the carry from the position
; below plus the digit already there is stored as its low digit, and its
; tens digit is carried to the next position; a row ends when the y digits
; run out and no carry is left. The row counter in A' counts down the y
; digits left in the row: 0BH-00H select a digit, 0CH and up are below
; the lowest y digit, negative means past y d1.
;
; Position 13 holds the units digit of d1*d1, so positions 15-2 are packed
; back into x's overflow byte down to the guard byte. A product of 10 or
; more leaves a digit in the overflow byte, which FP_NORMALIZE shifts out.
;
; Entry:  x at IY+9, y at IY.
; Exit:   x * y at the new IY (old IY+9), normalized; AF preserved.
; Destroys: BC, DE, HL, AF'. The alternate BC, DE, HL are preserved.
; Errors: Overflow when the exponent passes 7EH; an exponent below 00H
;         gives 0.
; -----------------------------------------------------------------------------
FP_MUL:
    PUSH AF                             ; keep the caller's AF
    LD A,(IY+0FH)                       ; x d1 d2
    OR A
    JR Z,FP_MUL_ZERO                    ; x = 0
    LD A,(IY+06H)                       ; y d1 d2
    OR A
    JR Z,FP_MUL_ZERO                    ; y = 0
    LD A,(IY+11H)                       ; x sign/exponent
    LD L,(IY+08H)                       ; y sign/exponent
    XOR L
    LD H,A                              ; H bit 7 = sign of the product
    XOR L                               ; A = x sign/exponent again
    AND 7FH
    LD L,A                              ; L = x exponent
    LD A,(IY+08H)
    AND 7FH                             ; y exponent
    ADD A,L
    SUB 40H                             ; A = product exponent
    JR C,FP_MUL_ZERO                    ; below 00H: too small, the product is 0
    JP M,ERROR_OVERFLOW                 ; 80H or more
    INC A
    JP M,ERROR_OVERFLOW                 ; 7FH: the normalizer could not raise it
    DEC A
    LD L,A                              ; H = sign, L = exponent
    PUSH HL
    EXX                                 ; the work uses both register sets
    EX (SP),HL                          ; save HL'; HL' = sign/exponent
    PUSH DE                             ; save DE' and BC'
    PUSH BC
    PUSH HL                             ; (SP) = sign/exponent
    PUSH IY
    POP HL
    LD E,L
    LD D,H                              ; DE' -> y type byte: x digits go here and below
    LD BC,0010H
    ADD HL,BC                           ; HL' -> x overflow byte
    CALL FP_UNPACK_DIGITS               ; x digits to IY .. IY-13; A = 0
    PUSH DE                             ; IY-14
    LD (HL),A                           ; clear x's type byte
    DEC HL
    LD (HL),A                           ; and y's exponent byte (product area)
    DEC HL                              ; HL' -> y overflow byte
    CALL FP_UNPACK_DIGITS               ; y digits to IY-14 .. IY-27
    LD HL,000AH
    ADD HL,DE
    LD C,L
    LD B,H                              ; BC' -> IY-18: y digit for row 0, position 0
    LD DE,0013H
    ADD HL,DE                           ; HL' -> IY+1: product position 0
    POP DE
    INC DE                              ; DE' -> IY-13: x lowest digit (row 0)
    PUSH HL                             ; (SP) = product position 0
    OR 02H                              ; A = 2: row 0 starts at y digit j = 9
    EX AF,AF'                           ; A' = row counter
    EXX
    LD C,0CH                            ; C = twelve rows, one per x digit
    EXX

FP_MUL_ROW:
    POP HL
    PUSH HL                             ; HL' -> product position 0
    PUSH BC                             ; save the row's first y digit pointer
    LD A,(DE)                           ; A = x digit of this row
    EXX
    EX AF,AF'                           ; A = row counter
    PUSH AF                             ; save it for the next row
    EX AF,AF'                           ; A = x digit, A' = counter
    ADD A,A                             ; 2 * x digit
    JR Z,FP_MUL_NEXT_ROW                ; zero digit: nothing to add
    LD D,A
    ADD A,A
    ADD A,A                             ; 8 * x digit
    ADD A,D
    LD D,A                              ; D = 10 * x digit: table row
    LD H,C0H                            ; table page (C003H + 10x + y)
    LD E,00H                            ; E = carry digit
    LD B,10H                            ; sixteen product positions
    EX AF,AF'                           ; A = counter, flags from its last change

FP_MUL_POSITION:
    JP P,FP_MUL_TABLE_LOOKUP            ; counter >= 0: a y digit may be here
    INC E
    DEC E
    JR Z,FP_MUL_NEXT_ROW                ; past y d1 and no carry: row done

FP_MUL_NO_DIGIT:
    EX AF,AF'                           ; keep the counter in A'
    XOR A                               ; digit product 0: only the carry is added
    JR FP_MUL_ADD_PRODUCT

FP_MUL_TABLE_LOOKUP:
    CP 0CH
    JR NC,FP_MUL_NO_DIGIT               ; below the lowest y digit
    EX AF,AF'                           ; keep the counter in A'
    EXX
    LD A,(BC)                           ; A = y digit
    EXX
    ADD A,D                             ; + 10 * x digit
    ADD A,03H                           ; + table offset
    LD L,A                              ; HL -> table entry
    LD A,(HL)                           ; A = x digit * y digit in BCD

FP_MUL_ADD_PRODUCT:
    ADD A,E                             ; + carry from the position below
    DAA
    EXX
    ADD A,(HL)                          ; + digit already at this position
    DAA
    LD (HL),00H
    RLD                                 ; store the low digit; A = tens digit in bits 7-4
    INC HL                              ; next product position
    INC BC                              ; next higher y digit
    EXX
    RLCA
    RLCA
    RLCA
    RLCA                                ; A = tens digit
    LD E,A                              ; E = carry into the next position
    EX AF,AF'                           ; A = counter
    DEC A                               ; one y digit further up (sets the flags)
    DJNZ FP_MUL_POSITION

FP_MUL_NEXT_ROW:
    POP AF                              ; this row's counter
    INC A                               ; the next row starts one y digit lower
    EX AF,AF'
    DEC C                               ; count the row
    EXX
    POP BC
    DEC BC                              ; BC' -> first y digit of the next row
    INC DE                              ; DE' -> next higher x digit
    JR NZ,FP_MUL_ROW                    ; twelve rows
    POP HL                              ; HL' -> product position 0 (IY+1)
    LD BC,000FH
    ADD HL,BC
    LD E,L
    LD D,H                              ; DE' = HL' -> position 15 (IY+16)
    CALL FP_PACK_DIGITS                 ; pack positions 15-2 into IY+16 .. IY+10
    PUSH HL
    POP IY                              ; IY -> old IY+9: the product replaces x
    POP HL                              ; H = sign, L = exponent
    LD A,H
    AND 80H
    OR L
    LD (IY+08H),A                       ; sign/exponent
    LD (IY+00H),09H                     ; number type byte (it was cleared)

FP_MUL_DIV_EXIT:
    POP BC                              ; restore the alternate BC, DE, HL
    POP DE
    POP HL
    EXX
    JP FP_FINISH_RESULT                 ; normalize, restore AF

; -----------------------------------------------------------------------------
; PACK DIGITS
; -----------------------------------------------------------------------------
; Packs fourteen digits, one per byte, into seven BCD bytes, highest
; first. The source and destination may overlap as in FP_MUL: DE moves
; down two bytes per HL byte.
;
; Entry:  DE -> highest digit, HL -> highest destination byte.
; Exit:   DE and HL below the last byte used.
; Destroys: A, B.
; -----------------------------------------------------------------------------
FP_PACK_DIGITS:
    LD B,07H                            ; seven bytes

FP_PACK_NEXT:
    LD A,(DE)                           ; high digit
    DEC DE
    RLD                                 ; into the low half of (HL)
    LD A,(DE)                           ; low digit
    DEC DE
    RLD                                 ; high digit moves up, low digit below it
    DEC HL
    DJNZ FP_PACK_NEXT
    RET

; -----------------------------------------------------------------------------
; UNPACK DIGITS
; -----------------------------------------------------------------------------
; Spreads seven BCD bytes, highest first, into fourteen bytes of one digit
; each, highest first, and clears the source bytes.
;
; Entry:  HL -> highest source byte, DE -> where the highest digit goes.
; Exit:   HL and DE below the last byte used; A = 0, Z set.
; Destroys: B.
; -----------------------------------------------------------------------------
FP_UNPACK_DIGITS:
    LD B,07H                            ; seven bytes

FP_UNPACK_NEXT:
    XOR A
    RLD                                 ; A = high digit; (HL) shifts up
    LD (DE),A
    DEC DE
    XOR A
    RLD                                 ; A = low digit; (HL) is now 00H
    LD (DE),A
    DEC DE
    DEC HL
    DJNZ FP_UNPACK_NEXT
    XOR A
    RET

FP_DIV_BY_ZERO:
    RST 08H                             ; report an error
    DB 0BH                              ; error code 0BH: Cannot divide by 0

; -----------------------------------------------------------------------------
; FLOATING-POINT DIVISION (RST 18H operation 1)
; -----------------------------------------------------------------------------
; x / y by repeated subtraction. A zero quotient q is pushed below y. For
; each of the twelve quotient digits (nibble 4 = d1 down to nibble 15, the
; low guard digit) y's mantissa is subtracted from x's until the difference
; goes negative, counting in q's digit; then x's mantissa is multiplied by
; 10. The differences are built in a scratch number below q and copied
; back to x only when non-negative. As both mantissas are normalized, each
; digit is 0-9.
;
; Memory, with IY at y on entry: q at IY-9, scratch at IY-18. y's address
; is kept in FP_DIV_DIVISOR (171CH).
;
; Exponent: x - y + 40H. There is no overflow check: a quotient exponent
; of 80H or more is taken as too small and gives 0 (a ROM bug).
;
; Entry:  x at IY+9, y at IY.
; Exit:   x / y at the new IY (old IY+9), normalized; AF preserved.
; Destroys: BC, DE, HL. The alternate BC, DE, HL are preserved.
; Errors: 0BH Cannot divide by 0.
; -----------------------------------------------------------------------------
FP_DIV:
    PUSH AF                             ; keep the caller's AF
    LD A,(IY+06H)                       ; y d1 d2
    OR A
    JR Z,FP_DIV_BY_ZERO                 ; y = 0: error
    LD A,(IY+0FH)                       ; x d1 d2
    OR A
    JP Z,POP_AF_DISCARD_NUMBER          ; x = 0: drop y, the result is x
    EXX
    PUSH HL                             ; save the alternate BC, DE, HL
    PUSH DE
    PUSH BC
    PUSH IY
    LD DE,0009H
    ADD IY,DE                           ; IY -> x
    LD L,(IY-01H)                       ; L = y sign/exponent
    LD H,(IY+08H)                       ; H = x sign/exponent
    EX (SP),HL                          ; (SP) = exponents, HL -> y
    LD (FP_DIV_DIVISOR),HL
    PUSH HL
    EX (SP),IY                          ; IY -> y, (SP) = x
    CALL FP_PUSH_ZERO                   ; IY -> q = 0, just below y
    LD B,04H                            ; B' = nibble index of d1

FP_DIV_NEXT_DIGIT:
    LD HL,(FP_DIV_DIVISOR)              ; HL' -> y
    EXX
    LD BC,FFF7H                         ; BC = -9
    LD HL,(FP_DIV_DIVISOR)
    LD E,L
    LD D,H
    OR A
    SBC HL,BC                           ; HL -> x (y + 9)
    EX DE,HL                            ; DE -> x, HL -> y
    ADD HL,BC
    ADD HL,BC                           ; HL -> scratch (y - 18)

FP_DIV_SUBTRACT:
    LD B,07H                            ; seven bytes, lowest first
    OR A                                ; no borrow

FP_DIV_SUBTRACT_NEXT:
    INC DE
    LD A,(DE)                           ; x byte
    EXX
    INC HL
    SBC A,(HL)                          ; - y byte - borrow
    EXX
    DAA                                 ; decimal adjust
    INC HL
    LD (HL),A                           ; into the scratch number
    DJNZ FP_DIV_SUBTRACT_NEXT
    AND F0H                             ; top byte 00H-09H, or 9xH after a borrow
    JR NZ,FP_DIV_SHIFT                  ; negative: this digit is complete
    EXX
    CALL FP_GET_BCD_NIBBLE              ; q digit B'
    INC A                               ; + 1
    CALL FP_SET_BCD_NIBBLE
    LD HL,(FP_DIV_DIVISOR)              ; HL' -> y again
    EXX
    LD BC,0007H
    LDDR                                ; x = the difference (HL and DE return to the bases)
    JR FP_DIV_SUBTRACT                  ; subtract again

FP_DIV_SHIFT:
    EX (SP),IY                          ; IY -> x, (SP) = q
    CALL FP_MANTISSA_X10                ; x mantissa * 10
    EX (SP),IY                          ; IY -> q
    EXX
    INC B                               ; next quotient digit
    LD A,B
    CP 10H
    JR C,FP_DIV_NEXT_DIGIT              ; nibbles 4-15
    EXX
    LD HL,(FP_DIV_DIVISOR)
    DEC HL
    DEC HL                              ; HL -> q overflow byte (y - 2)
    LD BC,0008H
    LDDR                                ; copy q, type byte included, over x
    POP IY                              ; IY -> x, now the quotient
    POP HL                              ; H = x sign/exponent, L = y sign/exponent
    LD A,H
    XOR L
    AND 80H
    LD C,A                              ; C = quotient sign
    RES 7,H
    RES 7,L
    LD A,H
    SUB L
    ADD A,40H                           ; A = x exponent - y exponent + 40H
    XOR C
    LD (IY+08H),A                       ; sign/exponent
    XOR C                               ; S = exponent below 0 (or above 7FH)

FP_DIV_CHECK_EXPONENT:
    JP P,FP_MUL_DIV_EXIT
    CALL FP_CLEAR_NUMERIC               ; out of range: the quotient is 0
    JR FP_DIV_CHECK_EXPONENT            ; (FP_CLEAR_NUMERIC leaves P)

; -----------------------------------------------------------------------------
; COMPARE NUMBERS
; -----------------------------------------------------------------------------
; Compares x (at IY+9) with y (at IY) and drops both. The sign of x - y is
; returned in the flags: signs first, then exponents, then the fourteen
; digits from the overflow byte down to the guard byte. Two negative
; numbers are compared with x and y swapped. Each step subtracts values
; of at most 7FH, so the S flag is the result.
;
; Entry:  x at IY+9, y at IY.
; Exit:   IY += 18. Z: x = y; else S (M): x < y; P: x > y.
; Destroys: A, BC, DE, HL.
; -----------------------------------------------------------------------------
FP_COMPARE:
    PUSH IY
    POP HL
    LD BC,0009H
    ADD HL,BC                           ; HL -> x
    LD E,L
    LD D,H
    DEC DE                              ; DE -> y sign/exponent
    ADD HL,BC
    PUSH HL
    POP IY                              ; IY -> the element under x: both dropped
    DEC HL                              ; HL -> x sign/exponent
    LD A,(HL)
    AND 80H
    RRCA
    LD C,A                              ; C = 40H if x < 0
    LD A,(DE)
    AND 80H
    RRCA                                ; 40H if y < 0
    SUB C
    RET NZ                              ; signs differ: 40H (P, x > y) or C0H (M, x < y)
    ADD A,C                             ; A = 40H if both negative
    JR Z,FP_COMPARE_MAGNITUDE
    EX DE,HL                            ; both negative: the smaller magnitude is greater

FP_COMPARE_MAGNITUDE:
    LD A,(DE)
    DEC DE
    AND 7FH
    LD C,A                              ; C = y exponent
    LD A,(HL)
    DEC HL
    AND 7FH
    SUB C                               ; x exponent - y exponent
    RET NZ
    LD B,07H                            ; seven bytes, overflow byte first

FP_COMPARE_BCD_DIGITS:
    LD A,(DE)
    AND F0H
    RRCA
    LD C,A                              ; C = y high digit * 8
    LD A,(HL)
    AND F0H
    RRCA
    SUB C                               ; x high digit - y high digit
    RET NZ
    LD A,(DE)
    AND 0FH
    LD C,A                              ; C = y low digit
    LD A,(HL)
    AND 0FH
    SUB C                               ; x low digit - y low digit
    RET NZ
    DEC DE
    DEC HL
    DJNZ FP_COMPARE_BCD_DIGITS
    RET                                 ; equal: Z

; -----------------------------------------------------------------------------
; COMPARE STRINGS
; -----------------------------------------------------------------------------
; Compares string x (under the top) with string y (at IY) and drops both.
; The comparison starts with the length bytes, so a shorter string is
; always less than a longer one: "B" < "AA" and "AB" > "B" (checked in the
; emulator). Strings of the same length compare by character codes.
;
; Entry:  y at IY (01H, length, text), x right above it.
; Exit:   IY above x. A = 00H, Z: x = y; A = FFH, M: x < y; A = 01H,
;         P and NZ: x > y.
; Destroys: BC, DE, HL.
; -----------------------------------------------------------------------------
STRING_COMPARE:
    PUSH IY
    POP HL
    INC HL                              ; HL -> y length
    PUSH HL
    LD C,(HL)
    LD B,00H                            ; BC = y length
    ADD HL,BC
    INC HL
    INC HL                              ; HL -> x length
    PUSH HL
    LD A,(HL)
    CP C
    JR C,STRING_COMPARE_LENGTH          ; A = the shorter length
    LD A,C

STRING_COMPARE_LENGTH:
    LD C,(HL)                           ; BC = x length
    ADD HL,BC
    INC HL
    PUSH HL
    POP IY                              ; IY above x: both dropped
    LD C,A
    INC BC                              ; BC = bytes to compare: length byte + shorter text
    POP DE                              ; DE -> x length
    POP HL                              ; HL -> y length

STRING_COMPARE_BYTES:
    LD A,(DE)                           ; x byte
    INC DE
    CPI                                 ; compare with the y byte; HL+1, BC-1
    JP PO,STRING_COMPARE_RESULT         ; all compared
    JR Z,STRING_COMPARE_BYTES           ; equal so far

STRING_COMPARE_RESULT:
    DEC HL
    LD C,(HL)                           ; BC = last y byte compared
    LD L,A
    LD H,B                              ; HL = last x byte compared
    SBC HL,BC                           ; x byte - y byte (Cy is clear)
    LD A,H                              ; 00H or FFH; LD keeps the flags
    RET Z                               ; equal
    RET M                               ; x < y
    LD A,01H                            ; x > y
    RET

; Ten's complement of the number at IY if it is negative. The sign bit is
; not changed.
FP_COMPLEMENT_IF_NEGATIVE:
    BIT 7,(IY+08H)
    RET Z                               ; positive: unchanged

; Ten's complement of the seven mantissa bytes at IY+1-7 (0 - mantissa).
FP_COMPLEMENT_MANTISSA:
    PUSH IY
    POP HL
    LD DE,0007H                         ; D = 0, E = seven bytes
    OR A                                ; no borrow

FP_COMPLEMENT_NEXT:
    INC HL                              ; lowest byte first
    LD A,D
    SBC A,(HL)                          ; 0 - byte - borrow
    DAA
    LD (HL),A
    DEC E
    JR NZ,FP_COMPLEMENT_NEXT
    RET

; FP_ADD helper: a negative number at IY becomes its ten's complement with
; a plus sign. Positive numbers are unchanged.
FP_TO_COMPLEMENT:
    BIT 7,(IY+08H)
    RET Z                               ; positive
    CALL FP_COMPLEMENT_MANTISSA
    JR FP_FLIP_SIGN

; -----------------------------------------------------------------------------
; NEGATE (RST 18H operation 4)
; -----------------------------------------------------------------------------
; Flips the sign of the number at IY unless it is zero.
;
; Entry:  IY -> number.
; Exit:   (IY+8) bit 7 flipped; Cy clear.
; Destroys: A.
; -----------------------------------------------------------------------------
FP_NEGATE:
    LD A,(IY+06H)                       ; d1 d2
    OR A
    RET Z                               ; zero stays positive

FP_FLIP_SIGN:
    LD A,80H
    XOR (IY+08H)
    LD (IY+08H),A
    RET

; -----------------------------------------------------------------------------
; NORMALIZE
; -----------------------------------------------------------------------------
; Brings the number at IY to d1 <> 0 with an empty overflow byte. A digit
; in the overflow byte (a sum or product of 10 or more) is shifted down by
; one digit and the exponent raised; otherwise the mantissa is multiplied
; by 10 and the exponent lowered while d1 is 0. An all-zero mantissa is
; left as zero (FP_TEST_ZERO clears its exponent). The guard digits are
; kept, not rounded.
;
; Entry:  IY -> number.
; Exit:   number normalized.
; Destroys: AF, BC, DE, HL.
; Errors: Overflow when the exponent would pass 7EH. A number that would
;         go below exponent 00H becomes 0.
; -----------------------------------------------------------------------------
FP_NORMALIZE:
    CALL FP_TEST_ZERO
    RET Z                               ; zero
    LD A,(IY+07H)                       ; overflow byte
    OR A
    JR Z,FP_NORMALIZE_UP                ; empty: check d1
    LD A,01H
    CALL FP_DECIMAL_SHIFT               ; shift down one digit
    LD A,(IY+08H)
    AND 7FH
    CP 7EH
    JP Z,ERROR_OVERFLOW                 ; exponent already 7EH
    INC (IY+08H)                        ; exponent + 1
    RET

FP_NORMALIZE_UP:
    LD A,(IY+06H)
    AND F0H                             ; d1
    RET NZ                              ; normalized
    CALL FP_MANTISSA_X10                ; mantissa * 10
    LD A,(IY+08H)                       ; A = exponent before
    DEC (IY+08H)                        ; exponent - 1
    AND 7FH
    JR NZ,FP_NORMALIZE_UP
    JP FP_CLEAR_NUMERIC                 ; it was 00H: too small, the number is 0

; -----------------------------------------------------------------------------
; ROUND TO TEN DIGITS
; -----------------------------------------------------------------------------
; Rounds the number at IY half up on its guard byte and clears it: a guard
; byte of 50H or more adds 1 to d10, carrying upward, and the result is
; normalized again (9.9999999995 becomes 10).
;
; Entry:  IY -> number.
; Exit:   guard byte 00H; HL preserved.
; Destroys: AF, BC, DE.
; -----------------------------------------------------------------------------
FP_ROUND_BCD:
    PUSH HL
    PUSH IY
    POP HL
    INC HL                              ; HL -> guard byte
    LD A,(HL)
    CP 50H
    LD (HL),00H                         ; clear it (LD keeps the flags)
    JR C,FP_ROUND_DONE                  ; below .5 of d10: truncate
    LD B,06H                            ; six bytes: mantissa and overflow

FP_ROUND_CARRY:
    INC HL
    LD A,(HL)
    ADD A,01H                           ; + 1 in BCD
    DAA
    LD (HL),A
    JR NC,FP_ROUND_NORMALIZE            ; no carry: done
    DJNZ FP_ROUND_CARRY                 ; carry into the next byte

FP_ROUND_NORMALIZE:
    CALL FP_NORMALIZE                   ; a carry may have reached the overflow byte

FP_ROUND_DONE:
    POP HL
    RET

; -----------------------------------------------------------------------------
; MANTISSA TIMES 10
; -----------------------------------------------------------------------------
; Moves every digit of the seven bytes at IY+1-7 one place up: a zero
; enters the low guard digit and the top digit of the overflow byte is
; lost.
;
; Entry:  IY -> number.
; Exit:   A = the digit shifted out (normally 0).
; Destroys: B, HL.
; -----------------------------------------------------------------------------
FP_MANTISSA_X10:
    PUSH IY
    POP HL
    LD B,07H
    XOR A                               ; a zero enters at the bottom

FP_MANTISSA_X10_NEXT:
    INC HL                              ; lowest byte first
    RLD                                 ; the byte's digits up, A's digit in, top digit to A
    DJNZ FP_MANTISSA_X10_NEXT
    RET

; -----------------------------------------------------------------------------
; SHIFT MANTISSA DOWN
; -----------------------------------------------------------------------------
; Divides the mantissa at IY+1-7 by 10^A, used to give two numbers the same
; exponent. Whole bytes are moved down with LDIR and the top filled with
; zero bytes; an odd count then shifts one more digit with RRD. Digits that
; fall below the guard byte are lost. A shift of 14 or more digits clears
; the mantissa but keeps the sign/exponent byte.
;
; Entry:  IY -> number; A = digits to shift (not 0).
; Exit:   mantissa shifted, exponent byte unchanged.
; Destroys: AF, BC, DE, HL.
; -----------------------------------------------------------------------------
FP_DECIMAL_SHIFT:
    CP 0EH
    JR NC,FP_SHIFT_ALL_OUT              ; 14 or more: nothing is left
    LD BC,00FFH                         ; B = 0 fill, C = -1
    PUSH IY
    POP HL
    PUSH HL
    LD E,L
    LD D,H

FP_SHIFT_COUNT_BYTES:
    INC HL
    SUB 02H
    INC C
    JR NC,FP_SHIFT_COUNT_BYTES          ; C = A / 2 whole bytes, HL -> IY+1+C
    JR Z,FP_SHIFT_DIGIT                 ; no whole byte (Z from INC C)
    INC DE                              ; DE -> IY+1
    PUSH AF                             ; A = FEH if the count is even, FFH if odd
    LD A,07H
    SUB C
    LD C,A                              ; BC = 7 - bytes: bytes that stay
    LDIR                                ; move them down
    EX DE,HL                            ; HL -> first byte to clear
    SUB 08H
    CPL                                 ; A = whole bytes

FP_SHIFT_FILL:
    LD (HL),B                           ; zero
    INC HL
    DEC A
    JR NZ,FP_SHIFT_FILL
    POP AF

FP_SHIFT_DIGIT:
    POP HL                              ; HL -> IY
    INC A
    RET NZ                              ; even count: done
    LD C,07H                            ; odd: one more digit, A = 0 enters at the top
    ADD HL,BC                           ; HL -> overflow byte (IY+7)
    LD B,C

FP_SHIFT_DIGIT_NEXT:
    RRD                                 ; the byte's digits down, A's digit in, low digit to A
    DEC HL
    DJNZ FP_SHIFT_DIGIT_NEXT
    RET

FP_SHIFT_ALL_OUT:
    LD C,(IY+08H)                       ; keep the sign/exponent
    CALL FP_CLEAR_NUMERIC
    LD (IY+08H),C
    RET

LF7CE:
    LD HL,RETURN_TO_EXT
    PUSH HL

; -----------------------------------------------------------------------------
; READ BCD NIBBLE
; -----------------------------------------------------------------------------
;
; Returns a selected high or low mantissa nibble for formatting or arithmetic.
;
; The nibble index is converted to a byte address relative to IY, then the requested half-byte is
; selected. Out-of-range positions read as zero, simplifying leading-zero suppression.
; -----------------------------------------------------------------------------
FP_GET_BCD_NIBBLE:
    PUSH HL
    PUSH BC
    CALL LF7FD
    JR C,LF7DE
    LD A,(HL)
    RLCA
    RLCA
    RLCA
    RLCA

LF7DE:
    AND 0FH
    POP BC
    POP HL
    RET

; -----------------------------------------------------------------------------
; WRITE BCD NIBBLE
; -----------------------------------------------------------------------------
;
; Updates one packed mantissa nibble without disturbing its neighbor.
;
; The helper masks or rotates the target nibble into place and writes it back to the numeric
; element. It is used by decimal parsing, multiplication packing, and integer conversion.
; -----------------------------------------------------------------------------
FP_SET_BCD_NIBBLE:
    PUSH HL
    PUSH BC
    CALL LF7FD
    LD B,F0H
    JR C,LF7F7
    SLA C
    SLA C
    SLA C
    SLA C
    LD A,(HL)
    LD B,0FH

LF7F7:
    AND B
    OR C
    LD (HL),A
    POP BC
    POP HL
    RET

LF7FD:
    PUSH IY
    POP HL
    SRL B
    PUSH AF
    LD A,08H
    SUB B
    LD C,A
    LD B,00H
    ADD HL,BC
    POP AF
    LD C,A
    LD A,(HL)
    RET

; =============================================================================
; NUMBERS ON THE BASIC STACK
; =============================================================================
; A number is a 9-byte stack element (IY -> its type byte):
;
;   IY+0  09H  type
;   IY+1       guard digits below the mantissa (00H when stored)
;   IY+2-6     mantissa: ten packed BCD digits, the first two at IY+6
;   IY+7       overflow byte above the mantissa (00H when stored)
;   IY+8       bit 7 sign; bits 6-0 exponent, 40H = 10^0
;
; The value is d1.d2d3...d10 * 10^(exponent - 40H), so 123.45 is
; 09 00 00 00 50 34 12 00 42. Zero is all zeros, the exponent included.
; Exponents run from 01H (1E-63) to 7EH: arithmetic and input report
; Overflow at 1E+63 (checked in the emulator). Variables keep 6 bytes:
; IY+2-6 and IY+8. A string element is 01H, the length, then the characters.
; (These layouts were checked in the emulator through ASCII_TO_FP.)
; =============================================================================

; -----------------------------------------------------------------------------
; FORMAT NUMBER AS ASCII
; -----------------------------------------------------------------------------
; Writes the number at IY as counted text to NUMBER_TEXT (1930H), rounded to
; ten digits, without leading zeros or trailing fraction zeros:
;
;   1, 123.45, -.25, .0000000015     fixed point
;   1E+15, 1.5E-10, 9.999999999E+10  E notation, two-digit exponent
;
; Fixed point is used from 1E-10 up to 9999999999, as long as all significant
; digits fit within ten places after the point. The number itself is rounded
; and made positive in place.
;
; Exit:    HL -> NUMBER_TEXT (length byte, then the text).
; -----------------------------------------------------------------------------
FP_TO_ASCII:
    LD A,(IY+06H)                       ; first two digits
    OR A
    LD HL,NUMBER_TEXT+1
    LD (HL),30H                         ; zero prints as "0"
    JR Z,FMT_END_INC
    BIT 7,(IY+08H)
    JR Z,FORMAT_FIXED_OR_EXPONENT
    LD (HL),2DH                         ; "-"
    INC HL
    CALL FP_NEGATE                      ; continue with the magnitude

FORMAT_FIXED_OR_EXPONENT:
    CALL FP_ROUND_BCD                   ; round to ten digits
    LD B,0EH                            ; digit numbers 4-13 are d1-d10

FMT_FIND_LAST:
    DEC B                               ; C = the last non-zero digit
    LD A,B
    CP 04H
    CALL NC,FP_GET_BCD_NIBBLE
    JR Z,FMT_FIND_LAST
    LD C,B
    LD B,04H                            ; B = the digit to print, from d1
    LD E,(IY+08H)                       ; E = exponent
    LD A,E
    SUB 3BH
    LD D,A                              ; D = where the point goes
    LD A,E
    CP 4AH
    JR NC,FMT_EXPONENT                  ; 1E+10 and up
    CP 40H
    JR NC,FMT_FIXED_BIG                 ; 1 to 9999999999
    SUB C                               ; below 1: do the digits fit
    JR C,FMT_EXPONENT_POINT             ; after the point?
    CP 32H
    JR C,FMT_EXPONENT_POINT
    LD B,D                              ; yes: start at the point, with zeros
    JR FMT_COUNT

FMT_FIXED_BIG:
    LD A,C
    CP D
    JR NC,FMT_COUNT                     ; digits after the point
    LD C,D                              ; an integer: digits up to the point
    OR A                                ; NC: no exponent
    JR FMT_START

FMT_EXPONENT:
    SCF                                 ; Cy: print an exponent

FMT_EXPONENT_POINT:
    LD D,05H                            ; the point after d1

FMT_COUNT:
    INC C                               ; C = one past the last digit

FMT_START:
    PUSH AF                             ; keep the exponent flag
    LD A,B

FMT_POINT_CHECK:
    CP D
    JR NZ,FORMAT_DIGIT_LOOP
    LD (HL),2EH                         ; "."
    INC HL

FORMAT_DIGIT_LOOP:
    LD A,B
    SUB 04H
    LD A,00H                            ; before d1: a leading zero
    CALL P,FP_GET_BCD_NIBBLE
    ADD A,30H
    LD (HL),A
    INC HL
    INC B
    LD A,B
    CP C
    JR NZ,FMT_POINT_CHECK
    POP AF
    JR NC,FMT_END                       ; no exponent
    LD (HL),45H                         ; "E"
    INC HL
    LD (HL),2BH                         ; "+"
    LD A,E
    SUB 40H
    JR NC,FORMAT_EXPONENT_DIGITS
    LD (HL),2DH                         ; "-"
    NEG

FORMAT_EXPONENT_DIGITS:
    INC HL
    LD B,FFH

FMT_EXPONENT_TENS:
    INC B                               ; B = tens
    LD C,A
    SUB 0AH
    JR NC,FMT_EXPONENT_TENS
    LD A,B
    ADD A,30H
    LD (HL),A
    INC HL
    SUB B
    ADD A,C                             ; units
    LD (HL),A

FMT_END_INC:
    INC HL

FMT_END:
    LD DE,NUMBER_TEXT
    SCF
    SBC HL,DE                           ; length
    EX DE,HL
    LD (HL),E
    RET

; -----------------------------------------------------------------------------
; PUSH A STRING LITERAL
; -----------------------------------------------------------------------------
; Reads a string at HL and pushes it on the BASIC stack. A quoted string ends
; at its closing quote, the end of the line or FFH; "" inside it is one quote.
; An unquoted string (DATA, INPUT) ends at ",", "!", ":" or the end of the
; line. Leading spaces are skipped. Bytes 00H-1FH are stored as 80H-9FH
; (undoing BASIC_LINE_INPUT).
;
; Exit:    IY -> the new string element; HL -> the byte after the string.
; -----------------------------------------------------------------------------
STRING_TO_STACK:
    PUSH DE
    PUSH BC
    LD E,FFH                            ; E = length
    LD C,00H                            ; C = 1 when quoted

STRING_SKIP_SPACES:
    LD A,(HL)
    INC HL
    CP 20H
    JR Z,STRING_SKIP_SPACES
    CP 22H
    JR NZ,STRING_COUNT_CHAR
    INC C                               ; quoted

STRING_COUNT_NEXT:
    LD A,(HL)
    INC HL

STRING_COUNT_CHAR:
    INC E
    INC C
    DEC C
    JR Z,STRING_UNQUOTED
    CP FFH
    JR Z,STRING_COUNT_END               ; the end of the line
    CP 22H
    JR NZ,STRING_COUNT_NEXT
    CP (HL)                             ; "" is one quote
    INC HL
    JR Z,STRING_COUNT_NEXT
    JR STRING_COUNT_END

STRING_UNQUOTED:
    CP 2CH                              ; ","
    JR Z,STRING_COUNT_END
    CP 21H                              ; "!"
    JR Z,STRING_COUNT_END
    CP FDH                              ; ":", "!" token, end of line
    JR C,STRING_COUNT_NEXT

STRING_COUNT_END:
    DEC HL
    PUSH HL                             ; the byte after the string
    PUSH DE                             ; E = length
    LD B,E
    PUSH IY
    POP DE
    CALL CHECK_MEMORY_256
    INC B

STRING_COPY_BACK:
    DEC B                               ; copy the characters backwards,
    DEC DE                              ; below IY
    JR Z,STRING_COPY_DONE
    DEC HL
    LD A,(HL)
    CP 22H
    JR NZ,STRING_COPY_STORE
    INC C
    DEC C
    JR Z,STRING_COPY_STORE
    DEC HL                              ; "": skip one of the pair
    LD A,(HL)

STRING_COPY_STORE:
    LD (DE),A
    CP 20H
    JR NC,STRING_COPY_BACK
    OR 80H                              ; 00H-1FH back to 80H-9FH
    LD (DE),A
    JR STRING_COPY_BACK

STRING_COPY_DONE:
    EX DE,HL
    POP DE
    LD (HL),E                           ; length
    DEC HL
    LD (HL),01H                         ; type: string
    PUSH HL
    POP IY
    POP HL
    POP BC
    POP DE
    RET

; Push the string or number literal at HL. Error 01H if it is not a number,
; 0DH if it overflows.

PUSH_LITERAL:
    LD A,(HL)
    CP 22H
    JR Z,STRING_TO_STACK
    CALL ASCII_TO_FP
    JP NC,ERROR_NOT_UNDERSTOOD          ; no digits
    RLA                                 ; Cy = overflow
    RET NC

ERROR_OVERFLOW:
    RST 08H
    DB 0DH                                ; error code 0DH: Overflow

; -----------------------------------------------------------------------------
; PARSE ASCII NUMBER
; -----------------------------------------------------------------------------
; Reads [+|-] digits [. digits] [E [+|-] digits] at HL (spaces before the
; number skipped; "+"/"-" after E may be the tokens 98H/A2H) and pushes the
; value. Only the first 11 digits are kept. An exponent above 1E+63 sets
; overflow; one below 1E-63 gives zero.
;
; D collects state: bit 0 point seen, 1 negative, 2 a non-zero digit seen,
; 5 negative exponent, 6 overflow, 7 a digit seen.
;
; Exit:    Cy if a number was read (IY -> it); A bit 7 = overflow.
;          HL -> the byte after the number.
; -----------------------------------------------------------------------------
ASCII_TO_FP:
    PUSH BC
    PUSH DE
    CALL FP_ALLOCATE_NUMERIC            ; IY -> a zero number
    PUSH HL
    PUSH IY
    POP HL
    LD DE,0007H
    ADD HL,DE
    EX (SP),HL                          ; on the stack: digit pointer IY+7
    LD E,3FH                            ; E = exponent, 3FH before any digit
    LD B,0BH                            ; B = digits that still fit + 1

ASCII_SCAN_SIGN_DIGITS:
    LD A,(HL)
    INC HL
    CP 20H
    JR Z,ASCII_SCAN_SIGN_DIGITS
    CP 2BH                              ; "+"
    JR Z,ASCII_NEXT_CHAR
    CP 2DH                              ; "-"
    JR NZ,ASCII_CHAR
    SET 1,D                             ; negative

ASCII_NEXT_CHAR:
    LD A,(HL)
    INC HL

ASCII_CHAR:
    CP 2EH                              ; "."
    JR Z,ASCII_POINT
    SUB 3AH
    JR NC,ASCII_DIGITS_END              ; not a digit
    ADD A,0AH
    JR NC,ASCII_DIGITS_END
    LD C,A                              ; C = digit
    SET 7,D                             ; a digit was seen
    LD A,D
    RRCA                                ; Cy = after the point
    JR NZ,ASCII_DECIMAL_STATE           ; (Z from the ADD: digit 0)
    BIT 2,D                             ; a zero: significant already?
    JR NZ,ASCII_STORE_DIGIT
    JR NC,ASCII_NEXT_CHAR               ; leading zero before the point
    DEC E                               ; leading zero after it: 10x smaller
    JR ASCII_NEXT_CHAR

ASCII_DECIMAL_STATE:
    SET 2,D                             ; significant digits start

ASCII_STORE_DIGIT:
    JR C,ASCII_STORE_FRACTION
    INC E                               ; an integer digit: 10x larger

ASCII_STORE_FRACTION:
    LD A,B
    DEC A
    JR Z,ASCII_NEXT_CHAR                ; no room: drop the digit
    LD B,A
    EX (SP),HL                          ; HL = digit pointer
    RRCA
    JR C,ASCII_RLD
    DEC HL                              ; every other digit: next byte down

ASCII_RLD:
    LD A,C
    RLD                                 ; shift the digit in
    EX (SP),HL
    JR ASCII_NEXT_CHAR

ASCII_POINT:
    SET 7,D
    BIT 0,D
    SET 0,D
    JR Z,ASCII_NEXT_CHAR                ; the first point; a second one ends

ASCII_DIGITS_END:
    EX (SP),HL
    DEC B
    BIT 0,B
    JR Z,ASCII_SCAN_EXPONENT
    XOR A
    RLD                                 ; odd count: move the last digit up

ASCII_SCAN_EXPONENT:
    POP HL
    DEC HL
    LD A,(HL)
    CALL FOLD_CASE
    CP 45H                              ; "E"?
    LD A,E
    JR NZ,ASCII_FP_FINALIZE
    SET 7,D
    INC HL
    LD A,(HL)
    CP 98H                              ; "+" token
    JR Z,ASCII_EXP_SIGN_DONE
    CP 2BH
    JR Z,ASCII_EXP_SIGN_DONE
    CP A2H                              ; "-" token
    JR Z,ASCII_EXP_NEGATIVE
    CP 2DH
    JR NZ,ASCII_EXP_DIGITS

ASCII_EXP_NEGATIVE:
    SET 5,D

ASCII_EXP_SIGN_DONE:
    INC HL

ASCII_EXP_DIGITS:
    LD B,00H                            ; B = exponent value
    DEC HL

ASCII_EXP_NEXT:
    INC HL
    LD A,(HL)
    SUB 3AH
    JR NC,ASCII_EXP_END
    ADD A,0AH
    JR NC,ASCII_EXP_END
    LD C,A
    LD A,B
    ADD A,A
    LD B,A
    ADD A,A
    ADD A,A
    ADD A,B
    ADD A,C                             ; B = 10 * B + digit
    LD B,A
    JP P,ASCII_EXP_NEXT
    SET 6,D                             ; 128 or more: overflow

ASCII_EXP_END:
    LD A,B
    BIT 5,D
    JR Z,ASCII_EXP_ADD
    NEG

ASCII_EXP_ADD:
    ADD A,E
    CP 7FH
    JR C,ASCII_FP_FINALIZE
    SET 6,D                             ; out of range

ASCII_FP_FINALIZE:
    PUSH DE
    LD (IY+08H),A                       ; exponent
    BIT 1,D
    CALL NZ,FP_NEGATE
    CALL FP_TEST_ZERO
    POP DE
    LD A,D
    RRA
    AND D
    AND 20H                             ; overflow with a negative exponent:
    LD A,D                              ; too small, make it zero
    RLA                                 ; Cy = digit seen, A bit 7 = overflow
    CALL NZ,FP_CLEAR_NUMERIC
    POP DE
    POP BC
    RET

; Z (A = 00H) if the mantissa at IY is zero; then the exponent is cleared too.

FP_TEST_ZERO:
    PUSH HL
    PUSH IY
    POP HL
    LD B,07H
    XOR A

FP_TEST_ZERO_NEXT:
    INC HL
    OR (HL)
    JR NZ,FP_TEST_ZERO_DONE
    DJNZ FP_TEST_ZERO_NEXT
    LD (IY+08H),A

FP_TEST_ZERO_DONE:
    POP HL
    RET

; Push a zero number: FP_PUSH_ZERO checks memory first, FP_ALLOCATE_NUMERIC
; does not. FP_CLEAR_NUMERIC zeroes the number at IY. All return Cy.

FP_PUSH_ZERO:
    CALL CHECK_MEMORY_256

FP_ALLOCATE_NUMERIC:
    LD DE,FFF7H
    ADD IY,DE                           ; IY -= 9

FP_CLEAR_NUMERIC:
    PUSH IY
    EX (SP),HL
    LD (HL),09H                         ; type
    LD B,08H
    XOR A

FP_CLEAR_NEXT:
    INC HL
    LD (HL),A
    DJNZ FP_CLEAR_NEXT
    POP HL
    SCF
    RET

; The number at IY becomes 1.

FP_SET_ONE:
    CALL FP_CLEAR_NUMERIC
    LD (IY+08H),40H
    LD (IY+06H),10H
    RET

; Clear the number at IY for the extension ROM, then return to it.

FP_CLEAR_RETURN_EXT:
    LD HL,RETURN_TO_EXT
    PUSH HL
    JR FP_CLEAR_NUMERIC

; Drop the top element: a number (DISCARD_NUMBER, POP_AF_DISCARD_NUMBER also
; pops AF) or a string (DISCARD_STRING).

POP_AF_DISCARD_NUMBER:
    POP AF

DISCARD_NUMBER:
    LD DE,0009H
    ADD IY,DE
    RET

DISCARD_STRING:
    LD E,(IY+01H)                       ; length
    LD D,00H
    INC DE
    INC DE                              ; + type and length bytes
    ADD IY,DE
    RET

; -----------------------------------------------------------------------------
; PUSH AN INTEGER
; -----------------------------------------------------------------------------
; Pushes HL (signed, -32768 to 32767) as a number. The bits of |HL| are
; shifted into a BCD accumulator from IY+2 upwards, doubling it with DAA for
; each bit; the result has exponent 49H (an integer in d1-d10) and is then
; normalized.
; -----------------------------------------------------------------------------
INTEGER_TO_STACK:
    CALL FP_PUSH_ZERO
    INC IY
    LD (INT_BCD_PTR),IY                 ; the accumulator starts above IY+1
    DEC IY
    PUSH HL                             ; keep the sign
    CALL ABS_HL
    SCF                                 ; a marker bit after the value

INT_FIND_TOP_BIT:
    ADC HL,HL                           ; shift until the top 1 bit is in Cy
    JR NC,INT_FIND_TOP_BIT
    LD C,01H                            ; C = accumulator bytes in use
    JR INT_NEXT_BIT

INT_GROW:
    INC B                               ; a carry out of the top byte:
    INC C                               ; use one more byte
    DB 3EH                                ; = LD A,41H when run from here, hiding the entry below

INT_DOUBLE:
    LD B,C

INT_DOUBLE_BYTE:
    INC DE
    LD A,(DE)
    ADC A,A                             ; accumulator * 2 + bit
    DAA
    LD (DE),A
    DJNZ INT_DOUBLE_BYTE
    JR C,INT_GROW
    ADC HL,HL                           ; next bit into Cy

INT_NEXT_BIT:
    LD DE,(INT_BCD_PTR)
    JR NZ,INT_DOUBLE                    ; until only the marker was left
    POP AF
    AND 80H
    OR 49H                              ; sign, exponent 49H
    LD (IY+08H),A
    JP FP_NORMALIZE

; -----------------------------------------------------------------------------
; PUSH A VARIABLE / DUPLICATE
; -----------------------------------------------------------------------------
; PUSH_NUMBER_VAR: HL -> a numeric variable (5 mantissa bytes, exponent).
; PUSH_STRING_VAR: HL -> a string variable (capacity, length, characters);
; PUSH_STRING_AT skips the capacity (HL -> length). DUP_NUMBER pushes a copy
; of the top number, DUP_TWO_NUMBERS of the top two. All check memory.
; -----------------------------------------------------------------------------
PUSH_NUMBER_VAR:
    CALL CHECK_MEMORY_256
    LD BC,0005H
    ADD HL,BC                           ; HL -> exponent
    PUSH IY
    POP DE
    DEC DE
    LDD                                 ; exponent to IY+8
    XOR A
    LD (DE),A                           ; IY+7 = 0
    DEC DE
    INC BC
    LDDR                                ; mantissa to IY+6-2
    LD (DE),A                           ; IY+1 = 0
    LD A,09H
    DEC DE
    JR SET_ELEMENT_TYPE

PUSH_STRING_VAR:
    INC HL                              ; skip the capacity

PUSH_STRING_AT:
    LD C,(HL)                           ; length
    LD B,00H
    CALL CHECK_MEMORY_256
    ADD HL,BC
    INC BC
    PUSH IY
    POP DE
    DEC DE
    LDDR                                ; length and characters
    LD A,01H

SET_ELEMENT_TYPE:
    LD (DE),A
    PUSH DE
    POP IY
    RET

DUP_NUMBER:
    CALL CHECK_MEMORY_256
    PUSH IY
    POP DE
    DEC DE
    LD HL,0009H
    LD C,L
    LD B,H
    ADD HL,DE
    LDDR                                ; 9 bytes
    INC DE
    PUSH DE
    POP IY
    RET

DUP_TWO_NUMBERS:
    CALL CHECK_MEMORY_256
    PUSH IY
    POP HL
    DEC HL
    LD E,L
    LD D,H
    LD BC,0012H
    ADD HL,BC
    LDDR                                ; 18 bytes
    INC DE
    PUSH DE
    POP IY
    RET

; -----------------------------------------------------------------------------
; NUMBER TO INTEGER / BYTE
; -----------------------------------------------------------------------------
; Converts (and drops) the top number, truncating towards zero. The integer
; must fit -32768..32767, the byte 0..255, else error 04H (Bad argument).
;
;   EVAL_INTEGER_NEXT        GET_TOKEN, evaluate, convert
;   EVAL_INTEGER             evaluate a numeric expression, convert
;   STACK_NUMBER_TO_INTEGER  convert the top number
;   POP_TWO_INTEGERS         DE = top number, HL = the one below
;   STACK_NUMBER_TO_BYTE     GET_TOKEN, evaluate, A = byte
;   EVAL_BYTE                evaluate, A = byte
;   STACK_TO_BYTE            A = the top number as a byte
;
; Integer exit: HL = value; Z if H = 0; A = the current token.
; The byte versions preserve HL.
; -----------------------------------------------------------------------------
EVAL_INTEGER_NEXT:
    CALL GET_TOKEN
    JR EVAL_INTEGER

POP_TWO_INTEGERS:
    CALL STACK_NUMBER_TO_INTEGER
    EX DE,HL

STACK_NUMBER_TO_INTEGER:
    DB F6H                                ; = OR 37H when run from here, hiding the entry below

EVAL_INTEGER:
    SCF                                 ; Cy: evaluate first

NUMBER_TO_INTEGER:
    PUSH BC
    PUSH DE
    CALL C,EVAL_NUMERIC_EXPRESSION
    LD A,(IY+08H)
    PUSH AF                             ; sign
    AND 7FH
    SBC HL,HL                           ; HL = 0
    CP 45H
    JR NC,ERROR_BAD_ARGUMENT            ; 100000 or more
    SUB 40H
    JR C,INTEGER_DONE                   ; below 1: 0
    ADD A,05H
    LD C,A                              ; C = one past the last integer digit
    LD B,04H                            ; from d1

INTEGER_DIGIT:
    LD A,H
    AND E0H
    JR NZ,ERROR_BAD_ARGUMENT            ; * 10 would overflow
    ADD HL,HL
    LD E,L
    LD D,H
    ADD HL,HL
    ADD HL,HL
    ADD HL,DE                           ; HL * 10
    JR C,ERROR_BAD_ARGUMENT
    CALL FP_GET_BCD_NIBBLE
    LD E,A
    LD D,00H
    ADD HL,DE                           ; + digit
    JR C,ERROR_BAD_ARGUMENT
    INC B
    LD A,C
    CP B
    JR NZ,INTEGER_DIGIT
    POP AF
    PUSH AF
    OR A
    CALL M,NEG_HL                       ; apply the sign
    POP AF
    XOR H
    JP M,ERROR_BAD_ARGUMENT             ; the sign changed: out of range
    DB 3EH                                ; = LD A,F1H when run from here, hiding the entry below

INTEGER_DONE:
    POP AF
    LD DE,0009H
    ADD IY,DE                           ; drop the number
    LD A,H
    OR A                                ; Z if 0-255
    EXX
    LD A,B                              ; A = current token
    EXX
    POP DE
    POP BC
    RET

ERROR_BAD_ARGUMENT:
    RST 08H
    DB 04H                                ; error code 04H: Bad argument

STACK_NUMBER_TO_BYTE:
    CALL GET_TOKEN
    DB 3EH                                ; = LD A,F6H when run from here, hiding the entry below

STACK_TO_BYTE:
    DB F6H                                ; = OR 37H when run from here, hiding the entry below

EVAL_BYTE:
    SCF
    PUSH HL
    CALL NUMBER_TO_INTEGER
    INC H
    DEC H
    JP NZ,ERROR_BAD_ARGUMENT            ; not 0-255
    LD A,L
    POP HL
    RET

; -----------------------------------------------------------------------------
; STORE THE TOP VALUE IN A VARIABLE
; -----------------------------------------------------------------------------
; STORE_VALUE_VAR stores a number or string by VALUE_TYPE bit 1. Both pop the
; value. A string longer than the variable's capacity gives error 0DH.
;
; Entry:   HL -> the variable's data.
; -----------------------------------------------------------------------------
STORE_NUMBER_VAR:
    CALL FP_ROUND_BCD                   ; ten digits
    EX DE,HL
    PUSH IY
    POP HL
    INC HL
    INC HL
    LD BC,0005H
    LDIR                                ; mantissa
    INC HL
    LDI                                 ; exponent
    JR SET_IY_HL                        ; drop the number

STORE_VALUE_VAR:
    BIT 1,(IX+01H)                      ; VALUE_TYPE 03H: a number
    JR NZ,STORE_NUMBER_VAR

STORE_STRING_VAR:
    LD C,(HL)                           ; capacity
    INC HL
    PUSH IY
    POP DE
    INC DE
    LD A,(DE)                           ; length
    INC C
    JR NZ,STORE_STRING_FITS
    DEC C                               ; capacity 255

STORE_STRING_FITS:
    CP C
    JP NC,ERROR_OVERFLOW                ; too long
    LD C,A
    LD B,00H
    INC BC
    EX DE,HL
    LDIR                                ; length and characters

SET_IY_HL:
    PUSH HL
    POP IY
    RET

; -----------------------------------------------------------------------------
; U0 RST GATEWAY TEMPLATE
; -----------------------------------------------------------------------------
; BASIC_INIT copies these 39 bytes to U0 0008H-002EH. The code only uses
; absolute addresses, so it is shown decoded here; the comments give the RAM
; address each instruction runs at.
;
;   RST 08H + code byte  raise BASIC error "code" (code 00H: no error, carry on
;                        after the code byte, which runs as a NOP)
;   RST 10H              raise BASIC error A if NZ, return if Z
;   RST 18H              BASIC-stack bytecode (RST18_DISPATCH)
;   CALL 001BH           RST 30H with the function code in A
; -----------------------------------------------------------------------------
U0_RST_TEMPLATE:
    POP HL                              ; 0008H RST 08H: HL -> the code byte
    LD A,(HL)                           ; 0009H A = error code
    OR A                                ; 000AH
    PUSH HL                             ; 000BH return to the code byte
    NOP                                 ; 000CH
    NOP                                 ; 000DH
    NOP                                 ; 000EH
    NOP                                 ; 000FH
    RET Z                               ; 0010H RST 10H: no error, return
    POP HL                              ; 0011H drop the return address
    JP BASIC_ERROR                      ; 0012H report error A
    JP 0000H                            ; 0015H RST18_OP_JP: patched per operation
    JP RST18_DISPATCH                   ; 0018H RST 18H
    LD (RST30_A_FN),A                   ; 001BH RST30_A_ENTRY: patch the
    RST 30H                             ; 001EH function byte below
    DB 00H                              ; 001FH RST30_A_FN
    RET                                 ; 0020H
    DS 14, 00H                          ; 0021H-002EH USRTAB, all zero

; -----------------------------------------------------------------------------
; RST 18H BASIC STACK DISPATCH
; -----------------------------------------------------------------------------
; Runs the bytecode after the RST 18H. Each byte selects an operation from
; RST18_JUMP_TABLE by its bits 6-0 (operation 5, CONST, reads one more byte
; through RST18_NEXT); bit 7 marks the last byte. Every operation is called
; with the caller's HL and A and passes its HL and A on to the next one; the
; final values are returned. RST18_NEXT is saved on the Z80 stack, so
; operations may themselves use RST 18H.
; -----------------------------------------------------------------------------
RST18_DISPATCH:
    LD (RST18_HL),HL                    ; keep the caller's HL and A
    LD (RST18_ARG),A
    LD HL,(RST18_NEXT)                  ; save the outer bytecode pointer;
    EX (SP),HL                          ; HL -> our bytecode

RST18_NEXT_OP:
    LD A,(HL)                           ; operation byte
    INC HL
    LD (RST18_NEXT),HL
    ADD A,A                             ; Cy = last operation
    PUSH AF
    ADD A,C7H                           ; HL -> RST18_JUMP_TABLE + 2 * op
    LD L,A
    LD H,C0H
    LD A,(HL)
    INC HL
    LD H,(HL)
    LD L,A
    LD (RST18_OP_JP+1),HL               ; patch JP 0015H
    LD HL,(RST18_HL)
    LD A,(RST18_ARG)
    CALL RST18_OP_JP                    ; run the operation
    LD (RST18_ARG),A
    LD (RST18_HL),HL
    LD HL,(RST18_NEXT)                  ; (CONST may have advanced it)
    POP AF
    JR NC,RST18_NEXT_OP
    EX (SP),HL                          ; return past the bytecode,
    LD (RST18_NEXT),HL                  ; restore the outer pointer
    LD HL,(RST18_HL)
    LD A,(RST18_ARG)
    RET

; -----------------------------------------------------------------------------
; CASE FOLDING FOR NAME COMPARISONS
; -----------------------------------------------------------------------------
; FOLD_CASE_DE: A = (DE); if B is 0 the byte is folded as below, except FFH.
; FOLD_CASE: a-z becomes A-Z; the accented letters 80H-88H and 90H-98H (and
; their 00H-08H / 10H-18H forms) become 00H-08H. Other bytes are unchanged.
; -----------------------------------------------------------------------------
FOLD_CASE_DE:
    LD A,(DE)
    INC B
    DEC B
    RET NZ                              ; B not 0: no folding
    CP FFH
    RET Z                               ; the terminator
    AND 7FH

FOLD_CASE:
    CP 20H
    JR C,FOLD_CASE_ACCENT
    CP 61H
    RET C
    CP 7BH
    RET NC
    AND DFH                             ; a-z -> A-Z
    RET

FOLD_CASE_ACCENT:
    CP 10H
    RET C
    CP 19H
    RET NC
    AND EFH                             ; 10H-18H -> 00H-08H
    RET

; Pop a line number from the BASIC stack and find that line. A must be 02H
; (a number was evaluated), else error 01H. Exit: as FIND_BASIC_LINE, error
; 02H if there is no such line.

POP_LINE_NUMBER_FIND:
    CP 02H
    JP NZ,ERROR_NOT_UNDERSTOOD
    CALL STACK_NUMBER_TO_INTEGER        ; HL = line number
    CALL DD44H                          ; look it up (D4 FIND_BASIC_LINE - 1)
    RET NC
    RST 08H
    DB 02H                                ; error code 02H: Line missing

; -----------------------------------------------------------------------------
; CHANNEL SELECTION (#n)
; -----------------------------------------------------------------------------
; Statements that do character I/O take an optional "#n". The channel is the
; RST 30H device class: FUNC_CLASS = (n AND 7) * 10H, so #0 is video, #1
; keyboard, #2 editor (the default), #4 printer, #5 cassette.
;
;   CHANNEL_ONLY       [#n], then end of statement (":" is skipped); else
;                      error 01H. Default class 20H.
;   CHANNEL_DEFAULT_ED SET_CHANNEL with C = 20H.
;   SET_CHANNEL        FUNC_CLASS = C, then PARSE_CHANNEL.
;   PARSE_CHANNEL      if the current token is "#": read n, set FUNC_CLASS
;                      and C, return Z; otherwise NZ. A = the current token.
; -----------------------------------------------------------------------------
CHANNEL_ONLY:
    LD C,20H                            ; editor

CHANNEL_ONLY_C:
    CALL SET_CHANNEL
    RET NZ                              ; no "#": done
    CP FDH                              ; ":" follows: skip it
    JR Z,GET_TOKEN
    CP FEH                              ; end of statement or line
    RET NC
    RST 08H
    DB 01H                                ; error code 01H: Not understood

CHANNEL_DEFAULT_ED:
    LD C,20H                            ; editor

SET_CHANNEL:
    LD (IX+05H),C                       ; FUNC_CLASS = default

PARSE_CHANNEL:
    EXX
    LD A,B                              ; current token
    EXX
    CP A7H                              ; "#"?
    RET NZ
    CALL STACK_NUMBER_TO_BYTE           ; the channel number
    AND 07H
    ADD A,A
    ADD A,A
    ADD A,A
    ADD A,A
    LD (FUNC_CLASS),A                   ; class = n * 10H
    LD C,A
    XOR A                               ; Z
    EXX
    LD A,B                              ; A = the token after the number
    EXX
    RET

; Make messages visible: output to the editor, and if INK equals PAPER, use
; another INK (PAPER + 1, or NOT PAPER in 16-colour mode).

MESSAGE_COLOURS:
    LD (IX+05H),20H                     ; FUNC_CLASS = editor
    LD A,(PAPER)
    LD C,A
    LD A,(INK)
    CP C
    RET NZ
    INC A
    LD (INK),A
    LD A,(PORT06_MIRROR)
    BIT 1,A                             ; 16-colour mode?
    RET Z
    LD A,C
    CPL
    LD (INK),A
    RET

; Close an open cassette file (BASIC_FLAGS bit 3); CLOSE_TAPE_FILES closes
; both directions unconditionally.

CLOSE_OPEN_FILE:
    BIT 3,(IX+00H)
    RET Z
    RES 3,(IX+00H)

CLOSE_TAPE_FILES:
    RST 30H
    DB 54H                                ; RST 30H fn 54H: cassette 4 -> CAS_CLOSE
    RST 30H
    DB D4H                                ; RST 30H fn D4H: cassette 4, input -> CAS_CLOSE
    RET

; -----------------------------------------------------------------------------
; GET TOKEN
; -----------------------------------------------------------------------------
; Reads the next item of the tokenized statement at HL' and returns its kind
; in A and B', skipping spaces:
;
;   80H-FDH  a keyword or operator token, consumed (INKEY$, C5H, gives 01H)
;   FEH/FFH  "!" comment or end of line, not consumed
;   00H      a quoted string, pushed on the BASIC stack
;   02H      a number, pushed on the BASIC stack
;   01H/03H  a string / numeric variable (found or created); C = its type
;
; Exit:    Z if the token is ":" (FDH). HL' advanced past the item.
; -----------------------------------------------------------------------------
GET_TOKEN:
    EXX

GET_TOKEN_SKIP:
    LD A,(HL)
    LD B,A
    CP FEH
    JR NC,GET_TOKEN_DONE                ; "!" or end of line: stay on it
    INC HL
    CP C5H                              ; INKEY$: a string function
    JR Z,GET_TOKEN_INKEY
    CP 80H
    JR NC,GET_TOKEN_DONE                ; other tokens
    CP 20H
    JR Z,GET_TOKEN_SKIP                 ; skip spaces
    DEC HL                              ; an operand: read it from its start
    LD B,00H
    CP 22H
    SCF
    JR Z,GET_TOKEN_LITERAL              ; quoted string: B = 00H
    SET 1,B                             ; B = 02H
    CP 41H
    JR C,GET_TOKEN_LITERAL              ; below "A": a number
    CP 5BH
    CCF
    JR C,GET_TOKEN_LITERAL              ; above "Z": a number (error later)
    CALL SYMBOL_LOOKUP                  ; a name
    CALL NC,SYMBOL_CREATE_VALUE         ; new: create it
    LD A,C
    AND 02H
    OR 01H
    LD B,A                              ; B = 01H string, 03H numeric

GET_TOKEN_LITERAL:
    CALL C,PUSH_LITERAL                        ; push the literal

GET_TOKEN_TYPE:
    LD A,B

GET_TOKEN_DONE:
    EXX
    CP FDH                              ; Z for ":"
    RET

GET_TOKEN_INKEY:
    LD C,A
    LD B,01H                            ; a string
    JR GET_TOKEN_TYPE

; HL = |HL| (ABS_HL) or -HL (NEG_HL).

ABS_HL:
    BIT 7,H
    RET Z

NEG_HL:
    DEC HL
    LD A,L
    CPL
    LD L,A
    LD A,H
    CPL
    LD H,A
    RET

; -----------------------------------------------------------------------------
; MEMORY CHECK
; -----------------------------------------------------------------------------
; CHECK_MEMORY_DE: error 06H unless SYMBOL_TOP + DE stays below the BASIC
; stack (IY) and the Z80 stack is above PAINT_STACK_MIN. CHECK_MEMORY_256
; asks for 256 bytes and preserves HL and DE.
; -----------------------------------------------------------------------------
CHECK_MEMORY_256:
    PUSH HL
    PUSH DE
    LD DE,0100H
    CALL CHECK_MEMORY_DE
    POP DE
    POP HL
    RET

CHECK_MEMORY_DE:
    LD HL,(SYMBOL_TOP)
    ADD HL,DE
    JR C,ERROR_NO_MEMORY                ; past FFFFH
    EX DE,HL
    PUSH IY
    POP HL
    SBC HL,DE                           ; into the BASIC stack?
    JR C,ERROR_NO_MEMORY
    SBC HL,HL                           ; HL = 0 (Cy is clear)
    ADD HL,SP
    LD DE,(PAINT_STACK_MIN)
    SBC HL,DE                           ; Z80 stack too deep?
    RET NC

ERROR_NO_MEMORY:
    RST 08H
    DB 06H                                ; error code 06H: No memory

; HL = BC * DE, low 16 bits (MUL16). MUL16_A starts with H = A instead of
; 00H; the extension ROM calls it through the gateway.

MUL16:
    XOR A
    LD L,A

MUL16_A:
    LD H,A
    LD A,10H                            ; 16 bits of BC

MUL16_BIT:
    DEC A
    RET M
    ADC HL,HL
    SLA C
    RL B
    JR NC,MUL16_BIT
    ADD HL,DE
    JR MUL16_BIT

; -----------------------------------------------------------------------------
; STATEMENT SKIPPING
; -----------------------------------------------------------------------------
; NEXT_STATEMENT_HL: from HL' (copied to HL), or SKIP_STATEMENT from HL, skip
; to the next statement of the line: Cy and HL -> its first non-space byte,
; or NC at the end of the line (A = FEH or FFH). FIND_STATEMENT_KEYWORD keeps
; skipping until a statement starts with a keyword token (CAH or above), so
; assignments without LET are passed over.
; -----------------------------------------------------------------------------
FIND_STATEMENT_KEYWORD:
    CALL NEXT_STATEMENT_HL

FIND_STATEMENT_LOOP:
    RET NC                              ; end of line
    CP CAH
    RET NC
    CALL SKIP_STATEMENT
    JR FIND_STATEMENT_LOOP

NEXT_STATEMENT_HL:
    EXX
    PUSH HL
    EXX
    POP HL

SKIP_STATEMENT:
    LD A,(HL)
    CP FEH
    RET NC                              ; "!" or end of line
    INC HL
    CP FDH
    JR NZ,SKIP_STATEMENT                ; until ":"

SKIP_SPACES:
    LD A,(HL)
    INC HL
    CP 20H
    JR Z,SKIP_SPACES
    DEC HL
    SCF
    RET

; -----------------------------------------------------------------------------
; FIND A BASIC STACK ELEMENT
; -----------------------------------------------------------------------------
; Discards BASIC stack elements from IY until one with type byte A. An element
; with type byte n is n bytes long, the type byte included (09H a number, 2BH
; a FOR frame, 06H a GOSUB frame); type 01H (a string) is followed by a length
; byte and that many characters. Type 00H marks the bottom.
;
; Exit:    Z, IY -> the element; or Cy if the bottom was reached.
; -----------------------------------------------------------------------------
FIND_STACK_ELEMENT:
    LD B,00H
    PUSH IY
    POP HL

FIND_STACK_ELEMENT_NEXT:
    LD C,(HL)                           ; type
    CP C
    RET Z                               ; found
    INC C
    DEC C
    SCF
    RET Z                               ; the bottom
    DEC C
    JR NZ,FIND_STACK_SKIP
    INC HL                              ; a string: its length
    LD C,(HL)

FIND_STACK_SKIP:
    INC C
    ADD HL,BC                           ; past the element
    PUSH HL
    POP IY
    JR FIND_STACK_ELEMENT_NEXT

; Evaluate a numeric expression (EVAL_WORD) or take the stack number
; (STACK_NUMBER_TO_WORD) as an unsigned 16-bit value 0-65535: offset by
; -32768 for the signed converter, then add 8000H back.

EVAL_WORD:
    CALL EVAL_NUMERIC_EXPRESSION

STACK_NUMBER_TO_WORD:
    LD HL,8000H
    PUSH HL
    CALL INTEGER_TO_STACK               ; push -32768
    CALL FP_ADD
    CALL STACK_NUMBER_TO_INTEGER
    POP DE
    ADD HL,DE
    RET

; Look up byte A in a table of (key, offset) pairs ending with 00H. On a
; match: HL += offset, read the next token and jump to HL (D4 DBADH:
; JP (HL)); NC (A unchanged) if A is not in the table.

TOKEN_TABLE_JUMP:
    LD C,A

TOKEN_TABLE_NEXT:
    LD A,(HL)
    OR A
    LD A,C
    RET Z                               ; end of the table
    SUB (HL)
    INC HL
    LD E,(HL)                           ; offset
    INC HL
    JR NZ,TOKEN_TABLE_NEXT
    LD D,A                              ; D = 00H
    ADD HL,DE
    CALL GET_TOKEN
    CALL DBADH                          ; JP (HL)
    SCF
    RET

; Parse a substring range after "(": A$(a), A$(a:b), A$(a:), A$(:b), then
; ")". (In the emulator, with A$ = "HELLO": A$(2:3) = "EL", A$(2) = "E",
; A$(:2) = "HE".) E = a (default 1); D = b, or FFH when b is left out after ":", or a
; when there is no ":". Values are clamped to 00H-FFH.

PARSE_SUBSTRING_RANGE:
    CALL GET_TOKEN
    LD E,01H
    JR Z,PARSE_RANGE_END_VALUE          ; "(:" : start at 1
    CALL CLAMP_BYTE_ARG
    LD E,D                              ; E = a (and D = a)
    CP FDH
    JR NZ,PARSE_RANGE_CLOSE             ; no ":": a single character

PARSE_RANGE_END_VALUE:
    CALL GET_TOKEN
    LD D,FFH                            ; ":)" : to the end
    CP 95H                              ; ")"?
    CALL NZ,CLAMP_BYTE_ARG

PARSE_RANGE_CLOSE:
    LD A,95H                            ; expect ")"
    JP EXPECT_TOKEN

; Evaluate a number and clamp it to a byte: D = 00H if negative, FFH if
; above 255, else the value.

CLAMP_BYTE_ARG:
    CALL EVAL_INTEGER
    LD D,00H
    INC H
    RET Z                               ; negative
    DEC D
    DEC H
    RET NZ                              ; above 255
    LD D,L
    RET

; EXPECT_TOKEN_NEXT: read a token, then EXPECT_TOKEN: the current token must
; be A (error 01H otherwise); read the next one.

EXPECT_TOKEN_NEXT:
    CALL GET_TOKEN

EXPECT_TOKEN:
    EXX
    CP B
    EXX
    JP Z,GET_TOKEN

ERROR_NOT_UNDERSTOOD:
    LD A,01H                            ; error 01H: Not understood

; -----------------------------------------------------------------------------
; BASIC ERROR HANDLER
; -----------------------------------------------------------------------------
; Reached through RST 08H / RST 10H with A = error code. Resets the BASIC
; stack, closes open files, prints "*** <message>." on the editor and lists
; the current line, then ends the program (BASIC_END: END). Error 06H (No memory)
; first clears the variables. F5H (CTRL+ESC) is handled as STOP. Codes 80H
; and up print "System error <code>". Unknown codes below 80H print the
; table's last message, "BASIC corrupted".
; -----------------------------------------------------------------------------
BASIC_ERROR:
    LD IY,(BASIC_SP)                    ; empty the BASIC stack
    CP F5H
    JP Z,STOP_FROM_ERROR
    PUSH AF
    CP 06H
    CALL Z,BASIC_WORKSPACE_INIT         ; No memory: drop the variables
    CALL CLOSE_OPEN_FILE
    CALL MESSAGE_COLOURS
    CALL PRINT_INLINE_TEXT
    DB 06H, 0DH, 0AH, "*** "              ; inline text, 6 bytes
    POP AF
    BIT 7,A
    JR NZ,BASIC_SYSTEM_ERROR
    LD HL,BASIC_ERROR_MESSAGES
    LD BC,FFFFH

BASIC_ERROR_FIND:
    INC BC                              ; skip the previous message
    ADD HL,BC
    LD C,(HL)                           ; code
    INC HL
    INC C
    DEC C
    JR Z,BASIC_ERROR_FOUND              ; 00H: the last entry
    CP C
    LD C,(HL)                           ; length
    JR NZ,BASIC_ERROR_FIND

BASIC_ERROR_FOUND:
    INC HL
    CALL LIST_TEXT                      ; tokens expand to their keywords
    JR BASIC_ERROR_LINE

BASIC_SYSTEM_ERROR:
    LD L,A
    CALL PRINT_INLINE_TEXT
    DB 0DH, "System error "               ; inline text, 13 bytes
    XOR A
    LD H,A
    LD B,A
    CALL PRINT_INTEGER_B                ; the code in decimal

BASIC_ERROR_LINE:
    CALL PRINT_INLINE_TEXT
    DB 04H, ".", 0BH, 0DH, 0AH            ; inline text, 4 bytes
    SET 1,(IX+00H)                      ; no "Ok" after this
    LD HL,(CUR_LINE)
    XOR A
    CALL BASIC_PRINT_LINE               ; list the line in error
    JP BASIC_END                            ; END

; Error messages: code, length (text + FFH), text, FFH. Bytes 8FH-93H in
; the text are keyword tokens used as fragments ("Cannot ", "No ", "Bad ",
; "rgument", " missing"), and FBH, F2H, F0H, F8H, DBH are DATA, FOR, GOSUB,
; CONTINUE, READ. Code 00H ends the table.

BASIC_ERROR_MESSAGES:
    DB 01H, 0FH, "Not understood", FFH
    DB 02H, 06H, "Line", 93H, FFH         ; Line missing
    DB 03H, 04H, "A", 92H, 93H, FFH       ; Argument missing
    DB 04H, 04H, 91H, "a", 92H, FFH       ; Bad argument
    DB 05H, 0BH, 91H, "subscript", FFH
    DB 06H, 08H, 90H, "memory", FFH       ; No memory
    DB 07H, 03H, 90H, FBH, FFH            ; No DATA
    DB 08H, 03H, 90H, F2H, FFH            ; No FOR
    DB 09H, 03H, 90H, F0H, FFH            ; No GOSUB
    DB 0AH, 03H, 8FH, F8H, FFH            ; Cannot CONTINUE
    DB 0BH, 0DH, 8FH, "divide by 0", FFH
    DB 0CH, 03H, 8FH, DBH, FFH            ; Cannot READ
    DB 0DH, 09H, "Overflow", FFH
    DB 0EH, 0EH, "Type mismatch", FFH
    DB 0FH, 18H, "Variable declared twice", FFH
    DB 10H, 06H, 91H, "file", FFH         ; Bad file
    DB 00H, 0FH, "BASIC corrupted", FFH

; -----------------------------------------------------------------------------
; TEXT OUTPUT
; -----------------------------------------------------------------------------
; Output goes to the current channel (FUNC_CLASS) through RST 30H function 1.
; PRINT_CHAR raises the device's error if it fails and preserves AF, BC, DE.
;
;   PRINT_INLINE_TEXT  counted string after the CALL
;   PRINT_LENGTH_TEXT  counted string at HL (length 0: nothing)
;   PRINT_NEWLINE_CLR  Z: clear to end of line (0BH) first; then CR, LF
;   PRINT_CRLF         CR, LF
;   PRINT_CHAR         character A
; -----------------------------------------------------------------------------
PRINT_INLINE_TEXT:
    EX (SP),HL                          ; HL -> the text after the CALL
    CALL PRINT_LENGTH_TEXT
    EX (SP),HL                          ; return after it
    RET

PRINT_LENGTH_TEXT:
    LD A,(HL)
    INC HL
    OR A
    RET Z
    PUSH BC
    LD B,A

PRINT_TEXT_NEXT:
    LD A,(HL)
    INC HL
    CALL PRINT_CHAR
    DJNZ PRINT_TEXT_NEXT
    POP BC
    RET

PRINT_NEWLINE_CLR:
    LD A,0BH                            ; clear to the end of the line
    CALL Z,PRINT_CHAR

PRINT_CRLF:
    LD A,0DH
    CALL PRINT_CHAR
    LD A,0AH

PRINT_CHAR:
    PUSH AF
    PUSH BC
    PUSH DE
    LD C,A
    CALL CHANNEL_CHAR_OUT
    RST 10H                             ; device error: report it
    POP DE
    POP BC
    POP AF
    RET

; Character I/O on the current channel: RST 30H with function
; (FUNC_CLASS OR 01H OR D) AND E. CHANNEL_CHAR_OUT clears bit 7 (output);
; BASIC_LINE_INPUT uses D = 80H for input. C = the character.

CHANNEL_CHAR_OUT:
    LD DE,007FH

CHANNEL_CHAR_IO:
PRINT_NUMBER_OR_SPECIAL:
    LD A,(FUNC_CLASS)
    OR 01H                              ; function 1: character I/O
    OR D
    AND E
    JP RST30_A_ENTRY

; Print A, then continue in the extension ROM at the address on the stack.
; The extension ROM calls this through the gateway.

PRINT_CHAR_RETURN_EXT:
    CALL PRINT_CHAR

RETURN_TO_EXT:
    POP HL
    JP CALL_EXTENSION_HL

; Print the number at IY with a leading space if it is not negative, and a
; trailing space (PRINT_STACK_NUMBER). PRINT_NUMBER_TEXT has no leading space;
; PRINT_SPACE prints one space.

PRINT_STACK_NUMBER:
    BIT 7,(IY+08H)                      ; sign
    CALL Z,PRINT_SPACE

PRINT_NUMBER_TEXT:
    CALL FP_TO_ASCII
    CALL PRINT_LENGTH_TEXT

PRINT_SPACE:
    LD A,20H
    JR PRINT_CHAR

; -----------------------------------------------------------------------------
; LIST TOKENIZED TEXT
; -----------------------------------------------------------------------------
; Prints tokenized text from HL up to its FFH, expanding keyword tokens from
; BASIC_KEYWORD_TABLE. Bytes 00H-1FH print as 80H-9FH (the accented letters,
; stored shifted down by BASIC_LINE_INPUT). Inside quotes, and after REM,
; DATA or "!" until the next ":", bytes 80H and up print as characters, not
; keywords. C is the state: 00H normal, 22H in quotes, FFH after REM/DATA.
; -----------------------------------------------------------------------------
LIST_CHARACTER:
    ADD A,A
    CP 40H                              ; Cy for 00H-1FH
    RRA                                 ; ... which get bit 7
    CALL PRINT_CHAR
    CP 22H
    JR NZ,LIST_NEXT
    CP C                                ; a quote: leave or enter quotes
    JR Z,LIST_QUOTE_END
    LD B,C
    DB 0EH                                ; = LD C,78H when run from here, hiding the entry below

LIST_QUOTE_END:
    LD A,B                              ; back to the state before the quote
    DB 0EH                                ; = LD C,AFH when run from here, hiding the entry below

LIST_TEXT:
    XOR A
    LD C,A                              ; C = 22H in quotes, else as before

LIST_NEXT:
    LD A,(HL)
    INC HL
    INC A
    RET Z                               ; FFH: end
    DEC A
    JP P,LIST_CHARACTER                 ; below 80H
    PUSH HL
    INC C
    DEC C
    PUSH AF                             ; Z: not quoted
    CP FBH                              ; DATA, REM, "!" start raw text
    JR Z,LIST_RAW_START
    CP FCH
    JR C,LIST_NOT_RAW

LIST_RAW_START:
    LD C,FFH

LIST_NOT_RAW:
    CP FDH                              ; ":" ends it
    JR NZ,LIST_TOKEN
    POP AF
    INC C
    PUSH AF

LIST_TOKEN:
    POP AF
    JR NZ,LIST_TOKEN_CHAR               ; quoted or raw: print the byte itself
    CPL                                 ; A = FFH - token: the keyword number
    LD HL,BASIC_KEYWORD_TABLE

LIST_FIND_KEYWORD:
    BIT 7,(HL)                          ; skip that many keywords
    INC HL
    JR Z,LIST_FIND_KEYWORD
    DEC A
    JR NZ,LIST_FIND_KEYWORD

LIST_KEYWORD_CHAR:
    LD A,(HL)
    INC HL
    BIT 7,A                             ; NZ on the last letter
    RES 7,A

LIST_TOKEN_CHAR:
    CALL PRINT_CHAR
    JR Z,LIST_KEYWORD_CHAR
    POP HL
    JR LIST_NEXT

; -----------------------------------------------------------------------------
; PRINT INTEGER IN HL
; -----------------------------------------------------------------------------
; Prints HL (0-9999; the digit table starts at 1000) in decimal without
; leading zeros. That covers line numbers: BASIC rejects a line numbered
; 12345 with "Not understood" (checked in the emulator). PRINT_INTEGER_HL adds a trailing space; PRINT_INTEGER_B with
; B = 00H does not. On entry Cy set pads leading zeros with spaces instead.
; -----------------------------------------------------------------------------
PRINT_INTEGER_HL:
    LD B,FFH                            ; trailing space

PRINT_INTEGER_B:
    SBC A,A
    AND 20H
    LD C,A                              ; C = fill: space or nothing
    PUSH HL
    LD HL,DECIMAL_POWERS

PRINT_INTEGER_DIGIT:
    LD E,(HL)
    INC HL
    LD D,(HL)
    INC HL
    EX (SP),HL                          ; HL = value
    XOR A

PRINT_INTEGER_SUB:
    SBC HL,DE
    INC A
    JR NC,PRINT_INTEGER_SUB
    ADD HL,DE
    DEC A                               ; A = digit
    JR Z,PRINT_INTEGER_ZERO
    LD C,30H                            ; from now on zeros are printed
    ADD A,C
    CALL PRINT_CHAR
    LD A,C

PRINT_INTEGER_ZERO:
    XOR C                               ; leading zero: the fill, if any
    CALL NZ,PRINT_CHAR
    EX (SP),HL
    DEC E                               ; the last power is 1
    JR NZ,PRINT_INTEGER_DIGIT
    POP HL
    LD A,C
    AND B
    JR NZ,PRINT_SPACE                   ; trailing space if wanted
    RET

DECIMAL_POWERS:
    DW 1000, 100, 10, 1

; -----------------------------------------------------------------------------
; READ AND TOKENIZE A BASIC LINE
; -----------------------------------------------------------------------------
; Reads characters from the current channel (input function) into
; INPUT_BUFFER as a length byte, the characters and FFH, until CR. Control
; characters are ignored; 80H-9FH are stored as 00H-1FH (see LIST_TEXT);
; after 251 characters further ones are dropped.
;
; Exit:    Z, A = 00H: line read. NZ, A = F5H (CTRL+ESC) or ECH (a pending
;          tape error) with an empty buffer. Other device errors are raised.
; -----------------------------------------------------------------------------
BASIC_LINE_INPUT:
    LD HL,INPUT_BUFFER
    PUSH HL
    LD B,00H                            ; B = length

BASIC_INPUT_CHAR:
    PUSH BC
    LD DE,80FFH                         ; input
    CALL CHANNEL_CHAR_IO                ; C = character
    POP DE
    LD B,D
    JR Z,BASIC_INPUT_GOT

BASIC_INPUT_FAIL:
    POP HL
    LD B,00H
    LD (HL),B                           ; empty line
    INC HL
    LD (HL),FFH
    DEC HL
    CP F5H
    JR Z,BASIC_INPUT_EXIT
    CP ECH
    JR Z,BASIC_INPUT_EXIT
    OR A
    RST 10H                             ; other errors: report

BASIC_INPUT_GOT:
    LD A,(STOP_FLAG)
    OR A
    LD A,F5H
    JR NZ,BASIC_INPUT_FAIL              ; CTRL+ESC
    LD A,C
    CP 0DH
    JR Z,BASIC_INPUT_STORE              ; CR ends the line
    CP 20H
    JR C,BASIC_INPUT_CHAR               ; other control characters: ignored
    SUB 80H
    JR C,BASIC_INPUT_ROOM
    CP 20H
    JR NC,BASIC_INPUT_ROOM
    LD C,A                              ; 80H-9FH -> 00H-1FH

BASIC_INPUT_ROOM:
    LD A,B
    CP FBH
    JR NC,BASIC_INPUT_CHAR              ; full: drop it
    INC B

BASIC_INPUT_STORE:
    INC HL
    LD (HL),C
    JR NZ,BASIC_INPUT_CHAR              ; (Z only for CR)
    LD (HL),FFH                         ; CR becomes the terminator
    XOR A
    POP HL
    LD (HL),B                           ; length

BASIC_INPUT_EXIT:
    OR A

LFF9C:
    RET

; -----------------------------------------------------------------------------
; STOP AND CTRL+ESC
; -----------------------------------------------------------------------------
; CHECK_STOP_FLAG returns if STOP_FLAG is clear. Otherwise, and for the STOP
; statement and error F5H: clear the flag, close files, print "STOP", and in
; a running program " at line n", recording the resume point for CONTINUE
; (NEXT_STMT = HL after the EXX, NEXT_LINE = CUR_LINE). Then back to the
; command loop (D4 BASIC_READY).
; -----------------------------------------------------------------------------
CHECK_STOP_FLAG:
    LD A,(STOP_FLAG)
    OR A
    RET Z
    EXX

STOP_FROM_ERROR:
    EXX                                 ; HL = the token pointer

STOP_STATEMENT:
    XOR A
    LD (STOP_FLAG),A
    CALL CLOSE_OPEN_FILE
    CALL MESSAGE_COLOURS
    CALL PRINT_INLINE_TEXT
    DB 06H, 0DH, 0AH, "STOP"              ; inline text, 6 bytes
    BIT 2,(IX+00H)                      ; running a program?
    JR Z,STOP_DONE
    LD (NEXT_STMT),HL                   ; CONTINUE resumes here
    LD HL,(CUR_LINE)
    LD (NEXT_LINE),HL
    CALL PRINT_INLINE_TEXT
    DB 09H, " at line "                   ; inline text, 9 bytes
    LD HL,(CUR_LINE)
    INC HL
    LD E,(HL)                           ; the line number
    INC HL
    LD D,(HL)
    EX DE,HL
    OR A
    CALL PRINT_INTEGER_HL

STOP_DONE:
    XOR A
    CALL PRINT_NEWLINE_CLR
    JP BASIC_READY                            ; command loop

; PEEK/POKE addresses C000H-FFFFH reach video RAM: Cy for addresses below
; C000H (normal memory); otherwise HL -= 4000H and A = 50H, the page map
; with video RAM in page 2.

VIDEO_ADDRESS_MAP:
    LD A,H
    CP C0H
    RET C
    RES 6,H
    LD A,50H
    RET

; -----------------------------------------------------------------------------
; BRIDGE TO EXTENSION ROM
; -----------------------------------------------------------------------------
; Maps U0 U1 U2 EXT (port 02H = F0H, recorded in P_SAVE) and jumps to HL.
; Flags and A are preserved.
; -----------------------------------------------------------------------------
CALL_EXTENSION_HL:
    PUSH AF
    LD A,F0H
    LD (P_SAVE),A
    OUT (02H),A
    POP AF
    JP (HL)

    DB 79H, FEH, 0DH, 28H, 13H, FEH       ; unused
