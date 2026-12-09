use super::*;
use crate::bus::FakeBus;
use crate::disasm::disassemble_at;

fn round_trip(source: &str, pc: u16, expected_bytes: &[u8], expected_text: &str) {
    let bytes = assemble_line(source, pc).unwrap();
    assert_eq!(bytes, expected_bytes);

    let mut bus = FakeBus::new();
    for (offset, byte) in bytes.iter().enumerate() {
        bus.mem[pc.wrapping_add(offset as u16) as usize] = *byte;
    }
    assert_eq!(disassemble_at(&mut bus, pc).text, expected_text);
}

#[test]
fn assembles_base_and_immediate_instructions() {
    round_trip("nop", 0, &[0x00], "NOP");
    round_trip("LD BC,1234H", 0, &[0x01, 0x34, 0x12], "LD BC,1234H");
    round_trip("ld a, 42", 0, &[0x3E, 42], "LD A,2AH");
    round_trip("XOR (HL)", 0, &[0xAE], "XOR (HL)");
    round_trip("CALL NZ,$4567", 0, &[0xC4, 0x67, 0x45], "CALL NZ,4567H");
}

#[test]
fn assembles_relative_targets_using_the_current_address() {
    round_trip("JR NZ,1000H", 0x1000, &[0x20, 0xFE], "JR NZ,1000H");
    round_trip("DJNZ 0x1081", 0x1000, &[0x10, 0x7F], "DJNZ 1081H");
    assert!(assemble_line("JR 1100H", 0x1000).is_err());
}

#[test]
fn assembles_indexed_and_bit_instructions() {
    round_trip(
        "LD (IX-2),99H",
        0x2000,
        &[0xDD, 0x36, 0xFE, 0x99],
        "LD (IX-02H),99H",
    );
    round_trip(
        "ADC A,(IY+5)",
        0x2000,
        &[0xFD, 0x8E, 0x05],
        "ADC A,(IY+05H)",
    );
    round_trip(
        "BIT 0,(IX-128)",
        0x2000,
        &[0xDD, 0xCB, 0x80, 0x46],
        "BIT 0,(IX-80H)",
    );
}

#[test]
fn assembles_ed_and_data_directives() {
    round_trip(
        "LD BC,(4000H)",
        0,
        &[0xED, 0x4B, 0x00, 0x40],
        "LD BC,(4000H)",
    );
    round_trip("IM 2", 0, &[0xED, 0x5E], "IM 2");
    round_trip("IN A,(C)", 0, &[0xED, 0x78], "IN A,(C)");
    round_trip("OUT (C),A", 0, &[0xED, 0x79], "OUT (C),A");
    round_trip("EX AF,AF'", 0, &[0x08], "EX AF,AF'");
    round_trip("LDIR", 0, &[0xED, 0xB0], "LDIR");
    assert_eq!(
        assemble_line("DB 12H, 34, 0x56 ; bytes", 0).unwrap(),
        [0x12, 34, 0x56]
    );
    assert_eq!(
        assemble_program("DB 'A,B;C' ; string", 0).unwrap().bytes,
        [b'A', b',', b'B', b';', b'C']
    );
}

#[test]
fn reports_bad_input() {
    assert_eq!(
        assemble_line("JR PE,1000H", 0).unwrap_err().to_string(),
        "JR condition must be NZ, Z, NC, or C, got 'PE'"
    );
    assert!(assemble_line("LD A,300", 0).is_err());
    assert!(assemble_line("WAT A,B", 0).is_err());
}

#[test]
fn assembles_program_with_labels_and_expressions() {
    let program = assemble_program(
        r#"
                ORG 8000H
start:          LD HL,message
                LD B,message_end-message
loop:           DJNZ loop
                JP start
message:        DB "OK", 0
message_end:
            "#,
        0,
    )
    .unwrap();

    assert_eq!(program.origin, 0x8000);
    assert_eq!(program.next_addr, 0x800D);
    assert_eq!(program.symbols["START"], 0x8000);
    assert_eq!(program.symbols["LOOP"], 0x8005);
    assert_eq!(program.symbols["MESSAGE"], 0x800A);
    assert_eq!(program.symbols["MESSAGE_END"], 0x800D);
    assert_eq!(
        program.bytes,
        vec![
            0x21, 0x0A, 0x80, // LD HL,message
            0x06, 0x03, // LD B,message_end-message
            0x10, 0xFE, // DJNZ loop
            0xC3, 0x00, 0x80, // JP start
            b'O', b'K', 0,
        ]
    );
    assert_eq!(program.segments.len(), 1);
    assert_eq!(program.segments[0].addr, 0x8000);
}

#[test]
fn assembles_program_directives_and_segments() {
    let program = assemble_program(
        r#"
base EQU 4000H
            ORG base
first:      DB 1, 2
            DW first, $+2
            DS 3, 0FFH
            ORG base+10H
second:     NOP
            "#,
        0x2000,
    )
    .unwrap();

    assert_eq!(program.origin, 0x4000);
    assert_eq!(program.symbols["BASE"], 0x4000);
    assert_eq!(program.symbols["FIRST"], 0x4000);
    assert_eq!(program.symbols["SECOND"], 0x4010);
    assert_eq!(
        program.bytes,
        vec![1, 2, 0x00, 0x40, 0x04, 0x40, 0xFF, 0xFF, 0xFF, 0x00]
    );
    assert_eq!(program.segments.len(), 2);
    assert_eq!(program.segments[0].addr, 0x4000);
    assert_eq!(
        program.segments[0].bytes,
        vec![1, 2, 0x00, 0x40, 0x04, 0x40, 0xFF, 0xFF, 0xFF]
    );
    assert_eq!(program.segments[1].addr, 0x4010);
    assert_eq!(program.segments[1].bytes, vec![0x00]);
}

#[test]
fn org_declares_persistent_named_address_mappings() {
    let program = assemble_program(
        r#"
            ORG C000H, SYS0, 0000H, SYS1, 4000H
start:      JP MAIN@SYS0
main:       NOP
            ORG C100H
table:      DW TABLE@SYS0, TABLE@SYS1, MAIN
            ORG D000H, SYS2, 8000H
other:      JP TABLE@SYS0
        "#,
        0,
    )
    .unwrap();

    assert_eq!(program.symbols["START"], 0xC000);
    assert_eq!(program.symbols["MAIN"], 0xC003);
    assert_eq!(program.symbols["TABLE"], 0xC100);
    assert_eq!(program.symbols["OTHER"], 0xD000);
    assert_eq!(
        program.bytes,
        vec![
            0xC3, 0x03, 0x00, // JP MAIN@SYS0
            0x00, // MAIN: NOP
            0x00, 0x01, // TABLE@SYS0
            0x00, 0x41, // TABLE@SYS1
            0x03, 0xC0, // MAIN
            0xC3, 0x00, 0x01, // JP TABLE@SYS0
        ]
    );
    assert_eq!(
        program.mappings,
        vec![
            AsmMapping {
                name: "SYS0".to_string(),
                source_base: 0xC000,
                mapped_base: 0x0000,
            },
            AsmMapping {
                name: "SYS1".to_string(),
                source_base: 0xC000,
                mapped_base: 0x4000,
            },
            AsmMapping {
                name: "SYS2".to_string(),
                source_base: 0xD000,
                mapped_base: 0x8000,
            },
        ]
    );
}

#[test]
fn rejects_incomplete_org_mapping() {
    let error = assemble_program("ORG 8000H, SYS0\n", 0).unwrap_err();
    assert_eq!(
        error.to_string(),
        "line 1: ORG mappings require a name and mapped address pair"
    );
}

#[test]
fn mapping_expressions_work_in_equ_and_data_directives() {
    let program = assemble_program(
        "ORG C000H, SYS0, 0000H\nMAIN: NOP\nMAPPED EQU MAIN@SYS0\nDB MAIN@SYS0, MAPPED\nDW MAIN@SYS0+1\nDS MAIN@SYS0+1, MAIN@SYS0+7\n",
        0,
    )
    .unwrap();

    assert_eq!(program.symbols["MAPPED"], 0);
    assert_eq!(program.bytes, vec![0x00, 0x00, 0x00, 0x01, 0x00, 0x07]);
}

#[test]
fn rejects_unknown_and_duplicate_mappings() {
    let error =
        assemble_program("ORG 8000H, SYS0, 0000H\nJP START@MISSING\nSTART: NOP\n", 0).unwrap_err();
    assert_eq!(error.to_string(), "line 2: unknown mapping 'MISSING'");

    let error =
        assemble_program("ORG 8000H, SYS0, 0000H\nORG 9000H, sys0, 4000H\n", 0).unwrap_err();
    assert_eq!(error.to_string(), "line 2: duplicate mapping 'SYS0'");
}

#[test]
fn rejects_the_old_map_directive() {
    let error = assemble_program("MAP SYS,0000H,C000H\n", 0).unwrap_err();
    assert_eq!(
        error.to_string(),
        "line 1: MAP is no longer supported; declare mappings on ORG"
    );
}

#[test]
fn assembles_basic_start_program() {
    let program = assemble_program(
        r#"
            BASIC_START
entry:      LD A,02H
            OUT (00H),A
            JP BASIC_START
            "#,
        0,
    )
    .unwrap();

    assert_eq!(program.origin, 0x19EF);
    assert_eq!(program.symbols["BASIC_START"], 0x1A30);
    assert_eq!(program.symbols["ENTRY"], 0x1A30);
    assert_eq!(program.segments.len(), 1);
    assert_eq!(program.segments[0].addr, 0x19EF);
    assert_eq!(
        program.segments[0].bytes[0..16],
        [
            0x0F, 0x0A, 0x00, 0x43, 0x9A, b'U', b'S', b'R', 0x96, b'6', b'7', b'0', b'4', 0x95,
            0xFF, 0x00,
        ]
    );
    assert_eq!(
        &program.segments[0].bytes[0x41..],
        &[0x3E, 0x02, 0xD3, 0x00, 0xC3, 0x30, 0x1A]
    );
    assert_eq!(program.next_addr, 0x1A37);
}

#[test]
fn assembles_program_compatibility_edges() {
    let program = assemble_program(
        r#"
                OUT (C),0
                DB "A\"B"
            "#,
        0x9000,
    )
    .unwrap();

    assert_eq!(program.bytes, vec![0xED, 0x71, b'A', b'"', b'B']);
}

#[test]
fn reports_program_errors_with_line_numbers() {
    let err = assemble_program(
        r#"
                JR missing
            "#,
        0x1000,
    )
    .unwrap_err();
    assert_eq!(err.to_string(), "line 2: unknown symbol 'MISSING'");

    let err = assemble_program("again: NOP\nagain: RET", 0).unwrap_err();
    assert_eq!(err.to_string(), "line 2: duplicate label 'AGAIN'");
}

#[test]
fn assembles_index_halves_and_cb_result_copies() {
    round_trip("LD IXH,12H", 0, &[0xDD, 0x26, 0x12], "LD IXH,12H");
    round_trip("ld a,iyl", 0, &[0xFD, 0x7D], "LD A,IYL");
    round_trip("LD IXL,IXH", 0, &[0xDD, 0x6C], "LD IXL,IXH");
    round_trip("LD IYH,B", 0, &[0xFD, 0x60], "LD IYH,B");
    round_trip("INC IXL", 0, &[0xDD, 0x2C], "INC IXL");
    round_trip("DEC IYH", 0, &[0xFD, 0x25], "DEC IYH");
    round_trip("ADD A,IXH", 0, &[0xDD, 0x84], "ADD A,IXH");
    round_trip("CP IYL", 0, &[0xFD, 0xBD], "CP IYL");
    round_trip(
        "RLC (IX+5),B",
        0,
        &[0xDD, 0xCB, 0x05, 0x00],
        "RLC (IX+05H),B",
    );
    round_trip(
        "SET 3,(IY-1),A",
        0,
        &[0xFD, 0xCB, 0xFF, 0xDF],
        "SET 3,(IY-01H),A",
    );
    for bad in [
        "LD IXH,IYL",
        "LD IXH,H",
        "LD L,IYH",
        "LD IXL,(HL)",
        "RLC (IX+1),(HL)",
        "RES 1,(HL),A",
    ] {
        assert!(assemble_line(bad, 0).is_err(), "{bad} should not assemble");
    }

    let program = assemble_program("ld ixh,a\ninc iyl\n", 0x4000).unwrap();
    assert_eq!(program.bytes, vec![0xDD, 0x67, 0xFD, 0x2C]);
}

#[test]
fn reassembles_every_disassembled_opcode() {
    const PREFIXES: [u8; 4] = [0xCB, 0xDD, 0xED, 0xFD];
    let mut sequences: Vec<Vec<u8>> = Vec::new();
    for op in 0..=255u8 {
        if !PREFIXES.contains(&op) {
            sequences.push(vec![op, 0x05, 0x12]);
        }
        sequences.push(vec![0xCB, op]);
        sequences.push(vec![0xED, op, 0x34, 0x12]);
        for prefix in [0xDD, 0xFD] {
            if !PREFIXES.contains(&op) {
                sequences.push(vec![prefix, op, 0x05, 0x12]);
            }
            sequences.push(vec![prefix, 0xCB, 0x05, op]);
        }
    }

    let pc = 0x1000;
    let mut failures = Vec::new();
    for sequence in sequences {
        let mut bus = FakeBus::new();
        for (offset, byte) in sequence.iter().enumerate() {
            bus.mem[pc as usize + offset] = *byte;
        }
        let original = disassemble_at(&mut bus, pc);
        if original.text.starts_with("DB ") {
            continue;
        }
        // Redundant DD/FD prefixes reassemble to the unprefixed form, so
        // compare the reassembled instruction text rather than the bytes.
        match assemble_line(&original.text, pc) {
            Ok(bytes) => {
                let mut bus = FakeBus::new();
                for (offset, byte) in bytes.iter().enumerate() {
                    bus.mem[pc as usize + offset] = *byte;
                }
                let text = disassemble_at(&mut bus, pc).text;
                if text != original.text {
                    failures.push(format!("{} -> {}", original.text, text));
                }
            }
            Err(err) => failures.push(format!("{}: {}", original.text, err.message)),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn rept_repeats_blocks_with_nesting_counters_and_zero_counts() {
    let program = assemble_program(
        r#"
                PADDING EQU 2
        START:  REPT PADDING+1
                NOP
        BODY_END: ENDR
                REPT 2, ROW
                REPT 2, col
                DB ROW, COL, "row"
                ENDR
                ENDR
                REPT 0
                HALT
                ENDR
            "#,
        0x8000,
    )
    .unwrap();

    assert_eq!(
        program.bytes,
        vec![
            0x00, 0x00, 0x00, //
            0, 0, b'r', b'o', b'w', //
            0, 1, b'r', b'o', b'w', //
            1, 0, b'r', b'o', b'w', //
            1, 1, b'r', b'o', b'w',
        ]
    );
    assert_eq!(program.symbols["START"], 0x8000);
    assert_eq!(program.symbols["BODY_END"], 0x8003);
    assert!(!program.symbols.contains_key("ROW"));
    let nop_lines: Vec<_> = program.lines.iter().filter(|line| line.line == 4).collect();
    assert_eq!(nop_lines.len(), 3);
    assert_eq!(nop_lines[2].addr, 0x8002);
    assert!(
        program
            .lines
            .iter()
            .any(|line| line.source.contains("DB 1, 0, \"row\""))
    );
}

#[test]
fn rept_counts_can_use_labels_defined_above() {
    let program = assemble_program(
        "START: NOP\n NOP\nEND: REPT END-START\n RET\n ENDR\n",
        0x4000,
    )
    .unwrap();
    assert_eq!(program.bytes, vec![0x00, 0x00, 0xC9, 0xC9]);
}

#[test]
fn rept_reports_structure_errors() {
    let err = assemble_program("NOP\nREPT 2\nNOP\n", 0).unwrap_err();
    assert_eq!(err.to_string(), "line 2: REPT without ENDR");

    let err = assemble_program("NOP\nENDR\n", 0).unwrap_err();
    assert_eq!(err.to_string(), "line 2: ENDR without REPT");

    let err = assemble_program("REPT LATER\nNOP\nENDR\nLATER EQU 2\n", 0).unwrap_err();
    assert_eq!(err.to_string(), "line 1: unknown symbol 'LATER'");

    let err = assemble_program("REPT 2\nLOOP: NOP\nENDR\n", 0).unwrap_err();
    assert_eq!(err.to_string(), "line 2: duplicate label 'LOOP'");

    let err = assemble_program("REPT 2048\nREPT 1024\nNOP\nENDR\nENDR\n", 0).unwrap_err();
    assert!(err.to_string().contains("expand to more than"));
}

#[test]
fn assert_checks_comparisons_and_values_after_all_symbols_are_known() {
    let program = assemble_program(
        r#"
                ASSERT DONE-START = 3
        START:  LD A,1
                NOP
        DONE:
                ASSERT $ == DONE
                ASSERT DONE <> START
                ASSERT DONE-START >= 3, "block is too short"
                ASSERT DONE > START
                ASSERT START <= DONE
                ASSERT START < DONE
                ASSERT DONE != 0
                ASSERT DONE
            "#,
        0x1000,
    )
    .unwrap();
    assert_eq!(program.bytes, vec![0x3E, 0x01, 0x00]);

    let err = assemble_program("A: NOP\nB: ASSERT B-A = 2\n", 0).unwrap_err();
    assert_eq!(
        err.to_string(),
        "line 2: assertion failed: B-A = 2 (left is 1, right is 2)"
    );

    let err = assemble_program("ASSERT $+3 < 2, \"too far\"\n", 0).unwrap_err();
    assert_eq!(
        err.to_string(),
        "line 1: assertion failed: too far (left is 3, right is 2)"
    );

    let err = assemble_program("ASSERT 0\n", 0).unwrap_err();
    assert_eq!(err.to_string(), "line 1: assertion failed: 0 (value is 0)");

    let err = assemble_program("ASSERT 1 < 2 < 3\n", 0).unwrap_err();
    assert!(err.to_string().contains("more than one comparison"));

    let err = assemble_program("ASSERT 1, 2\n", 0).unwrap_err();
    assert!(err.to_string().contains("optional quoted message"));
}

fn eval_equ(expr: &str) -> u16 {
    let program = assemble_program(&format!("V EQU {expr}\n"), 0).unwrap();
    program.symbols["V"]
}

#[test]
fn expressions_follow_c_precedence() {
    assert_eq!(eval_equ("2+3*4"), 14);
    assert_eq!(eval_equ("(2+3)*4"), 20);
    assert_eq!(eval_equ("89*64"), 0x1640);
    assert_eq!(eval_equ("100/7"), 14);
    assert_eq!(eval_equ("100%7"), 2);
    assert_eq!(eval_equ("1<<4+1"), 32);
    assert_eq!(eval_equ("0F0H|0FH&3"), 0xF3);
    assert_eq!(eval_equ("0FFH^0FH"), 0xF0);
    assert_eq!(eval_equ("~0&0FFH"), 0xFF);
    assert_eq!(eval_equ("!0+!5"), 1);
    assert_eq!(eval_equ("-(-3)"), 3);
    assert_eq!(eval_equ("8000H>>4"), 0x800);
    assert_eq!(eval_equ("10-4-3"), 3);
    assert_eq!(eval_equ("LOW(1234H)"), 0x34);
    assert_eq!(eval_equ("HIGH(0B000H)"), 0xB0);
    assert_eq!(eval_equ("HIGH(LOW(1234H)*256)+1"), 0x35);
}

#[test]
fn table_functions_compute_values() {
    assert_eq!(eval_equ("MIN(5,3,9)"), 3);
    assert_eq!(eval_equ("MAX(5, 3, 9)"), 9);
    assert_eq!(eval_equ("MIN(-2,1)+10"), 8);
    assert_eq!(eval_equ("ABS(3-10)"), 7);
    assert_eq!(eval_equ("SIN(0,256,127)"), 0);
    assert_eq!(eval_equ("SIN(64,256,127)"), 127);
    assert_eq!(eval_equ("128+SIN(192,256,127)"), 1);
    assert_eq!(eval_equ("COS(0,256,100)"), 100);
    assert_eq!(eval_equ("100+COS(128,256,100)"), 0);
    assert_eq!(eval_equ("10+COS(64,256,10)"), 10);
    // sin(30 degrees) is 0.5, which rounds away from zero.
    assert_eq!(eval_equ("SIN(1,12,1)"), 1);
    assert_eq!(eval_equ("10+SIN(-1,12,1)"), 9);
    // Angles wrap at the period.
    assert_eq!(eval_equ("SIN(64+256*3,256,127)"), 127);

    let program = assemble_program(
        "SINE: REPT 8, I\nDB 128+SIN(I, 8, 100)\nENDR\nDB MAX(LATER, 1)\nLATER: NOP\n",
        0,
    )
    .unwrap();
    assert_eq!(program.bytes, [128, 199, 228, 199, 128, 57, 28, 57, 9, 0]);

    for (source, message) in [
        ("V EQU SIN(1,0,1)\n", "SIN() period 0 is not positive"),
        ("V EQU COS(1,2)\n", "COS() takes 3 arguments, got 2"),
        ("V EQU MIN(1)\n", "MIN() takes at least 2 arguments, got 1"),
        ("V EQU LOW(1,2)\n", "LOW() takes 1 argument, got 2"),
    ] {
        let err = assemble_program(source, 0).unwrap_err();
        assert_eq!(err.message(), message, "{source}");
    }
}

#[test]
fn local_labels_belong_to_the_last_global_label() {
    let program = assemble_program(
        "\
ORG 8000H
FIRST:  LD B,2
.loop:  DJNZ .loop
        JR .done
.done:  RET
SECOND: LD B,3
.loop:  DJNZ .Loop      ; case-insensitive
        JP FIRST.done
.x      EQU 5
        DB .x, '.', \".loop\"
",
        0,
    )
    .unwrap();
    assert_eq!(program.symbols["FIRST.LOOP"], 0x8002);
    assert_eq!(program.symbols["FIRST.DONE"], 0x8006);
    assert_eq!(program.symbols["SECOND.LOOP"], 0x8009);
    assert_eq!(program.symbols["SECOND.X"], 5);
    assert_eq!(
        program.bytes,
        [
            0x06, 0x02, 0x10, 0xFE, 0x18, 0x00, 0xC9, // FIRST
            0x06, 0x03, 0x10, 0xFE, 0xC3, 0x06, 0x80, // SECOND
            0x05, b'.', b'.', b'l', b'o', b'o', b'p',
        ]
    );
    // Listings keep the source spelling.
    assert!(
        program
            .lines
            .iter()
            .any(|line| line.source.contains(".loop:  DJNZ .loop"))
    );
    assert!(
        !program
            .lines
            .iter()
            .any(|line| line.source.contains("FIRST.LOOP"))
    );

    let err = assemble_program("A: NOP\nB: JR .missing\n", 0).unwrap_err();
    assert_eq!(err.message(), "unknown symbol 'B.MISSING'");
    let err = assemble_program("A:\n.x: NOP\n.x: NOP\n", 0).unwrap_err();
    assert_eq!(err.message(), "duplicate label 'A.X'");
    // EX AF,AF' is not a character literal.
    assemble_program("A: EX AF,AF'\n.x: JR .x\n", 0).unwrap();
}

#[test]
fn rept_copies_have_their_own_local_labels() {
    let program = assemble_program(
        "\
ORG 8000H
MAIN:   REPT 2
        LD B,4
.wait:  DJNZ .wait
        JR .out
        ENDR
.out:   RET
",
        0,
    )
    .unwrap();
    assert_eq!(
        program.bytes,
        [
            0x06, 0x04, 0x10, 0xFE, 0x18, 0x06, // copy 0, JR .out
            0x06, 0x04, 0x10, 0xFE, 0x18, 0x00, // copy 1
            0xC9,
        ]
    );
    assert_eq!(program.symbols["MAIN._R1_0.WAIT"], 0x8002);
    assert_eq!(program.symbols["MAIN._R1_1.WAIT"], 0x8008);
    assert_eq!(program.symbols["MAIN.OUT"], 0x800C);

    // Nested blocks and a counter.
    let program = assemble_program(
        "ORG 0\nT:\nREPT 2, I\nREPT 2\n.l: DB I\nENDR\n.e: DB 0FFH\nENDR\n",
        0,
    )
    .unwrap();
    assert_eq!(program.bytes, [0, 0, 0xFF, 1, 1, 0xFF]);
    assert_eq!(program.symbols["T._R1_0.E"], 2);
    assert_eq!(program.symbols["T._R1_1.E"], 5);
}

#[test]
fn structs_define_sizes_and_offsets() {
    let program = assemble_program(
        "\
POINT   EQU 0           ; a symbol, not a struct
        STRUCT POS
X       BYTE
Y:      BYTE            ; a colon is allowed
        ENDS
        STRUCT SPRITE
AT      POS
FRAME   WORD
        BLOCK 2         ; unnamed padding
FLAGS   BYTE
NAME    BLOCK POS*3
        ENDS
        STRUCT VARS, 0B000H
COUNT   WORD
        ENDS
        ORG 8000H
        LD A,(IX+SPRITE.FLAGS)
        LD DE,SPRITE
        LD HL,(VARS.COUNT)
        LD B,SPRITE.AT.Y
TABLE:  DS SPRITE*2
",
        0,
    )
    .unwrap();
    let symbol = |name: &str| program.symbols[name];
    assert_eq!(symbol("POS"), 2);
    assert_eq!(symbol("POS.Y"), 1);
    assert_eq!(symbol("SPRITE"), 13);
    assert_eq!(symbol("SPRITE.AT"), 0);
    assert_eq!(symbol("SPRITE.AT.Y"), 1);
    assert_eq!(symbol("SPRITE.FRAME"), 2);
    assert_eq!(symbol("SPRITE.FLAGS"), 6);
    assert_eq!(symbol("SPRITE.NAME"), 7);
    assert_eq!(symbol("VARS"), 2);
    assert_eq!(symbol("VARS.COUNT"), 0xB000);
    assert_eq!(symbol("TABLE"), 0x800B);
    assert_eq!(
        program.bytes[..11],
        [
            0xDD, 0x7E, 0x06, // LD A,(IX+6)
            0x11, 0x0D, 0x00, // LD DE,13
            0x2A, 0x00, 0xB0, // LD HL,(0B000H)
            0x06, 0x01, // LD B,1
        ]
    );
    assert_eq!(program.bytes[11..], [0; 26]);
    assert_eq!(program.segments.len(), 1);

    for (source, message) in [
        ("STRUCT S\nX BYTE\n", "STRUCT without ENDS"),
        ("ENDS\n", "ENDS without STRUCT"),
        ("STRUCT S\nX BYTE\nX WORD\nENDS\n", "duplicate field 'S.X'"),
        (
            "STRUCT S\nX LONG\nENDS\n",
            "unknown STRUCT member kind 'LONG'",
        ),
        ("STRUCT S\nX BYTE 3\nENDS\n", "BYTE takes no operand"),
        (
            "STRUCT S\nREPT 2\nENDR\nENDS\n",
            "only BYTE, WORD, BLOCK and struct members are allowed inside STRUCT",
        ),
        (
            "S: STRUCT T\nENDS\n",
            "STRUCT takes its name as an operand, not a label",
        ),
        ("STRUCT S\nENDS\nS: NOP\n", "duplicate label 'S'"),
    ] {
        let err = assemble_program(source, 0).unwrap_err();
        assert_eq!(err.message(), message, "{source}");
    }
}

#[test]
fn expressions_work_in_operands_and_directives() {
    let program = assemble_program(
        r#"
        GLYPHS  EQU 89
        SIZE    EQU GLYPHS*64
                ORG 8000H
        START:  LD BC,SIZE
                LD A,HIGH(TABLE)
                LD A,(TABLE+2*2)
                LD A,(2+1)*(1+1)
                LD (IX+2*3),A
                OUT (60H+1*2),A
                DB LOW(START), HIGH(START), (1+1)*3
                DW TABLE+SIZE/GLYPHS
        TABLE:
                ASSERT SIZE = 1640H
                ASSERT 1<<3 = 8
            "#,
        0,
    )
    .unwrap();
    let table = program.symbols["TABLE"];
    let table_bytes = table.to_le_bytes();
    let plus_64 = (table + 64).to_le_bytes();
    let plus_4 = (table + 4).to_le_bytes();
    #[rustfmt::skip]
    let expected = vec![
            0x01, 0x40, 0x16, // LD BC,1640H
            0x3E, table_bytes[1], // LD A,HIGH(TABLE)
            0x3A, plus_4[0], plus_4[1], // LD A,(TABLE+4)
            0x3E, 6, // LD A,(2+1)*(1+1): an expression, not memory
            0xDD, 0x77, 6, // LD (IX+6),A
            0xD3, 0x62, // OUT (62H),A
            0x00, 0x80, 6, // DB
            plus_64[0], plus_64[1], // DW
    ];
    assert_eq!(program.bytes, expected);
}

#[test]
fn forward_references_in_expressions_resolve_in_pass_two() {
    let program = assemble_program(
        "LD A,HIGH(LATER)*2/WIDTH\nDB LOW(LATER)/WIDTH\nORG 1234H\nLATER: NOP\nWIDTH EQU 2\n",
        0,
    )
    .unwrap();
    assert_eq!(program.bytes[..3], [0x3E, 0x12, 0x1A]);
}

#[test]
fn expressions_report_errors() {
    let err = assemble_program("V EQU 1/0\n", 0).unwrap_err();
    assert_eq!(err.to_string(), "line 1: division by zero in '1/0'");

    let err = assemble_program("V EQU 5%(2-2)\n", 0).unwrap_err();
    assert!(err.to_string().contains("division by zero"));

    let err = assemble_program("V EQU 1<<32\n", 0).unwrap_err();
    assert!(err.to_string().contains("larger than 31"));

    let err = assemble_program("V EQU (1+2\n", 0).unwrap_err();
    assert_eq!(err.to_string(), "line 1: invalid expression '(1+2'");

    let err = assemble_program("V EQU 2*\n", 0).unwrap_err();
    assert!(err.to_string().contains("invalid expression"));

    let err = assemble_program("V EQU MID(1)\n", 0).unwrap_err();
    assert_eq!(err.to_string(), "line 1: unknown function 'MID'");

    let err = assemble_program("LD A,HIGH(1234H)*16\n", 0).unwrap_err();
    assert!(err.to_string().contains("outside 0..255"));
}

#[test]
fn errors_carry_their_source_line() {
    let err = assemble_program("NOP\nNOP\nLD A,MISSING\n", 0).unwrap_err();
    assert_eq!(err.line(), Some(3));
    assert_eq!(err.message(), "unknown symbol 'MISSING'");
    assert_eq!(err.to_string(), "line 3: unknown symbol 'MISSING'");
    assert_eq!(
        err.display_in("game.asm"),
        "game.asm:3: unknown symbol 'MISSING'"
    );

    let err = assemble_program("A: NOP\nA: NOP\n", 0).unwrap_err();
    assert_eq!(err.display_in("-"), "-:2: duplicate label 'A'");

    // An error inside a REPT copy keeps the line of the original source line.
    let err = assemble_program("REPT 2\nNOP\nLD A,BAD\nENDR\n", 0).unwrap_err();
    assert_eq!(err.line(), Some(3));

    let err = assemble_line("LD A,", 0).unwrap_err();
    assert_eq!(err.line(), None);
    assert_eq!(err.display_in("x.asm"), format!("x.asm: {}", err.message()));
}

#[test]
fn phase_assembles_code_for_its_run_address() {
    let program = assemble_program(
        r#"
                ORG 8000H
        COPY:   LD HL,BLOCK_LOAD
                LD DE,BLOCK_RUN
                LD BC,BLOCK_LEN
                LDIR
                JP BLOCK_RUN
        BLOCK_LOAD:
                PHASE 2000H
        BLOCK_RUN:
                LD A,(DATA)
        LOOP:   JR LOOP
        DATA:   DB $-BLOCK_RUN
        BLOCK_END:
                DEPHASE
        BLOCK_LEN EQU BLOCK_END-BLOCK_RUN
        AFTER:  NOP
                ASSERT AFTER = BLOCK_LOAD+BLOCK_LEN
            "#,
        0,
    )
    .unwrap();

    assert_eq!(program.symbols["BLOCK_LOAD"], 0x800E);
    assert_eq!(program.symbols["BLOCK_RUN"], 0x2000);
    assert_eq!(program.symbols["LOOP"], 0x2003);
    assert_eq!(program.symbols["DATA"], 0x2005);
    assert_eq!(program.symbols["BLOCK_LEN"], 6);
    assert_eq!(program.symbols["AFTER"], 0x8014);
    assert_eq!(program.next_addr, 0x8015);

    // One contiguous segment at the load address.
    assert_eq!(program.segments.len(), 1);
    assert_eq!(program.segments[0].addr, 0x8000);
    assert_eq!(
        program.bytes[0x0E..],
        [
            0x3A, 0x05, 0x20, // LD A,(2005H)
            0x18, 0xFE, // JR LOOP, relative to the run address
            0x05, // DB $-BLOCK_RUN
            0x00, // NOP after DEPHASE
        ]
    );

    let block: Vec<_> = program
        .lines
        .iter()
        .map(|line| (line.addr, line.run_addr))
        .collect();
    assert_eq!(block[0], (0x8000, 0x8000));
    assert_eq!(block[5], (0x800E, 0x2000));
    assert_eq!(block[7], (0x8013, 0x2005));
    assert_eq!(block[8], (0x8014, 0x8014));
}

#[test]
fn phase_reports_structure_errors() {
    let err = assemble_program("PHASE 2000H\nNOP\n", 0).unwrap_err();
    assert_eq!(err.to_string(), "line 1: PHASE without DEPHASE");

    let err = assemble_program("NOP\nDEPHASE\n", 0).unwrap_err();
    assert_eq!(err.to_string(), "line 2: DEPHASE without PHASE");

    let err = assemble_program("PHASE 2000H\nPHASE 3000H\nDEPHASE\n", 0).unwrap_err();
    assert_eq!(
        err.to_string(),
        "line 2: PHASE inside PHASE; the block from line 1 has no DEPHASE"
    );

    let err = assemble_program("PHASE 2000H\nORG 3000H\nDEPHASE\n", 0).unwrap_err();
    assert!(err.to_string().starts_with("line 2: ORG inside PHASE"));

    let err = assemble_program("PHASE 2000H\nBASIC_START\nDEPHASE\n", 0).unwrap_err();
    assert_eq!(err.to_string(), "line 2: BASIC_START inside PHASE");

    let err = assemble_program("PHASE\n", 0).unwrap_err();
    assert_eq!(err.to_string(), "line 1: PHASE requires a run address");

    let err = assemble_program("PHASE LATER\nDEPHASE\nLATER EQU 2000H\n", 0).unwrap_err();
    assert_eq!(err.to_string(), "line 1: unknown symbol 'LATER'");
}

#[test]
fn phase_labels_on_the_directive_lines() {
    // A label on PHASE is the load address; one on DEPHASE is the run address
    // just past the block.
    let program = assemble_program(
        "ORG 8000H\nLOAD: PHASE 0C000H\nNOP\nNOP\nRUN_END: DEPHASE\nNEXT: NOP\n",
        0,
    )
    .unwrap();
    assert_eq!(program.symbols["LOAD"], 0x8000);
    assert_eq!(program.symbols["RUN_END"], 0xC002);
    assert_eq!(program.symbols["NEXT"], 0x8002);
}

/// In-memory files for INCLUDE, INCBIN and IMPORT tests. Paths are looked up
/// as written; `from` is recorded to check what the assembler passes.
struct MemFiles(std::collections::BTreeMap<&'static str, Vec<u8>>);

impl MemFiles {
    fn new(files: &[(&'static str, &[u8])]) -> Self {
        Self(
            files
                .iter()
                .map(|(name, bytes)| (*name, bytes.to_vec()))
                .collect(),
        )
    }
}

impl AsmFiles for MemFiles {
    fn read(
        &self,
        path: &str,
        _from: &str,
        _kind: AsmFileKind,
    ) -> Result<(String, Vec<u8>), String> {
        self.0
            .get(path)
            .map(|bytes| (path.to_string(), bytes.clone()))
            .ok_or_else(|| format!("cannot find '{path}'"))
    }
}

fn assemble_with(source: &str, files: &MemFiles) -> Result<AssembledProgram, AsmError> {
    assemble_program_with(source, 0x8000, "main.asm", Some(files))
}

#[test]
fn include_assembles_other_files_in_place() {
    let files = MemFiles::new(&[
        ("ports.inc", b"PORT_PAL EQU 60H\nINCLUDE \"deeper.inc\"\n"),
        ("deeper.inc", b"SETUP: LD A,1\n OUT (PORT_PAL),A\n"),
    ]);
    let program = assemble_with("START: INCLUDE \"ports.inc\"\n JP SETUP\n", &files).unwrap();
    assert_eq!(program.symbols["START"], 0x8000);
    assert_eq!(program.symbols["SETUP"], 0x8000);
    assert_eq!(program.symbols["PORT_PAL"], 0x60);
    assert_eq!(
        program.bytes,
        vec![0x3E, 0x01, 0xD3, 0x60, 0xC3, 0x00, 0x80]
    );
    assert_eq!(program.files, ["main.asm", "ports.inc", "deeper.inc"]);
    let lines: Vec<_> = program
        .lines
        .iter()
        .map(|line| (line.file, line.line))
        .collect();
    assert_eq!(lines, [(2, 1), (2, 2), (0, 2)]);
}

#[test]
fn include_reports_errors_in_the_included_file() {
    let files = MemFiles::new(&[("bad.inc", b"NOP\nLD A,NOPE\n")]);
    let err = assemble_with("NOP\nINCLUDE \"bad.inc\"\n", &files).unwrap_err();
    assert_eq!(err.file(), Some("bad.inc"));
    assert_eq!(err.line(), Some(2));
    assert_eq!(err.to_string(), "bad.inc:2: unknown symbol 'NOPE'");
    assert_eq!(
        err.display_in("main.asm"),
        "bad.inc:2: unknown symbol 'NOPE'"
    );

    let err = assemble_with("NOP\nINCLUDE \"missing.inc\"\n", &files).unwrap_err();
    assert_eq!(
        err.display_in("main.asm"),
        "main.asm:2: cannot find 'missing.inc'"
    );

    let files = MemFiles::new(&[
        ("a.inc", b"INCLUDE \"b.inc\"\n"),
        ("b.inc", b"INCLUDE \"a.inc\"\n"),
    ]);
    let err = assemble_with("INCLUDE \"a.inc\"\n", &files).unwrap_err();
    assert_eq!(
        err.to_string(),
        "b.inc:1: INCLUDE cycle: main.asm -> a.inc -> b.inc -> a.inc"
    );

    let err = assemble_program("INCLUDE \"a.inc\"\n", 0).unwrap_err();
    assert_eq!(
        err.to_string(),
        "line 1: INCLUDE needs file access, which this assembler call does not have"
    );

    let err = assemble_program("INCLUDE a.inc\n", 0).unwrap_err();
    assert_eq!(err.to_string(), "line 1: expected a quoted path, got a.inc");
}

#[test]
fn include_inside_rept_repeats_the_included_lines() {
    let files = MemFiles::new(&[("row.inc", b" DB I*2\n")]);
    let program = assemble_with("REPT 3, I\nINCLUDE \"row.inc\"\nENDR\n", &files).unwrap();
    assert_eq!(program.bytes, vec![0, 2, 4]);
}

#[test]
fn incbin_emits_file_bytes() {
    let files = MemFiles::new(&[("font.bin", &[1, 2, 3, 4, 5, 6, 7, 8])]);
    let program = assemble_with(
        "ALL: INCBIN \"font.bin\"\nPART: INCBIN \"font.bin\", 2, 3\nTAIL: INCBIN \"font.bin\", 6\nEND: NOP\n",
        &files,
    )
    .unwrap();
    assert_eq!(program.symbols["PART"], 0x8008);
    assert_eq!(program.symbols["TAIL"], 0x800B);
    assert_eq!(program.symbols["END"], 0x800D);
    assert_eq!(
        program.bytes,
        vec![1, 2, 3, 4, 5, 6, 7, 8, 3, 4, 5, 7, 8, 0x00]
    );

    // Offsets can use a REPT counter, for example to interleave a table.
    let program = assemble_with("REPT 4, I\nINCBIN \"font.bin\", I*2, 1\nENDR\n", &files).unwrap();
    assert_eq!(program.bytes, vec![1, 3, 5, 7]);

    let err = assemble_with("INCBIN \"font.bin\", 9\n", &files).unwrap_err();
    assert_eq!(
        err.to_string(),
        "line 1: INCBIN offset 9 is past the end of the 8-byte file"
    );
    let err = assemble_with("INCBIN \"font.bin\", 4, 5\n", &files).unwrap_err();
    assert!(err.to_string().contains("range 4..9 is past the end"));
}

#[test]
fn import_defines_another_modules_symbols() {
    let module = br#"format = "rtvc-asm-v1"
source = "boot.asm"
requested_origin = 0x0000
origin = 0x2000
next_addr = 0x2010

[symbols]
KEY_SCAN = 0x21BC
MAIN_ENTRY = 0x2000
"#;
    let files = MemFiles::new(&[("boot.toml", module)]);
    let program = assemble_with(
        "IMPORT \"boot.toml\"\nIMPORT \"boot.toml\", BOOT_\nSTART: CALL KEY_SCAN\n JP BOOT_MAIN_ENTRY\n",
        &files,
    )
    .unwrap();
    assert_eq!(program.bytes, vec![0xCD, 0xBC, 0x21, 0xC3, 0x00, 0x20]);
    // Imported symbols belong to their own module and are not exported.
    assert_eq!(program.symbols.keys().collect::<Vec<_>>(), ["START"]);

    let err = assemble_with("KEY_SCAN EQU 1\nIMPORT \"boot.toml\"\n", &files).unwrap_err();
    assert_eq!(err.to_string(), "line 2: duplicate label 'KEY_SCAN'");

    let files = MemFiles::new(&[("bad.toml", b"format = \"other\"\n")]);
    let err = assemble_with("IMPORT \"bad.toml\"\n", &files).unwrap_err();
    assert!(
        err.to_string()
            .starts_with("line 1: cannot import 'bad.toml'")
    );
}

#[test]
fn break_records_debugger_breakpoints_at_run_addresses() {
    let files = MemFiles::new(&[("loop.inc", b" BREAK\n NOP\n")]);
    let program = assemble_with(
        "BREAK\nSTART: LD A,1\nPHASE 2000H\nRUN: BREAK\n NOP\nDEPHASE\nREPT 2\nBREAK\nNOP\nENDR\nINCLUDE \"loop.inc\"\n",
        &files,
    )
    .unwrap();
    let marks: Vec<_> = program
        .breakpoints
        .iter()
        .map(|mark| (mark.addr, mark.file, mark.line))
        .collect();
    assert_eq!(
        marks,
        [
            (0x8000, 0, 1),
            (0x2000, 0, 4), // the run address inside PHASE
            (0x8003, 0, 8),
            (0x8004, 0, 8),
            (0x8005, 1, 1),
        ]
    );
    // BREAK emits nothing.
    assert_eq!(program.bytes, vec![0x3E, 0x01, 0x00, 0x00, 0x00, 0x00]);

    let err = assemble_program("BREAK 1\n", 0).unwrap_err();
    assert_eq!(err.to_string(), "line 1: BREAK takes no operands");
}

#[test]
fn toml_reader_keeps_breakpoints() {
    let program = parse_rtvc_asm_v1(
        "format = \"rtvc-asm-v1\"\norigin = 0x8000\nnext_addr = 0x8001\n\n[[breakpoints]]\naddr = 0x8000\nline = 3\n\n[[breakpoints]]\naddr = 0x9000\nfile = 2\nline = 7\n",
    )
    .unwrap();
    assert_eq!(
        program.breakpoints,
        [
            AsmBreakpoint {
                addr: 0x8000,
                file: 0,
                line: 3
            },
            AsmBreakpoint {
                addr: 0x9000,
                file: 2,
                line: 7
            },
        ]
    );
}

#[test]
fn macros_expand_with_arguments_and_defaults() {
    let program = assemble_program(
        "\
        MACRO SETPAL index, colour=0    ; palette ports 60H-63H
        LD A,colour
        OUT (60H+index),A
        ENDM
        MACRO TWICE body
        body
        body
        ENDM
        ORG 8000H
START:  SETPAL 1, 0F0H
        setpal 2
        SETPAL 3,
        TWICE <LD A,(HL)>
        DB \"index\"
",
        0,
    )
    .unwrap();
    assert_eq!(
        program.bytes,
        [
            0x3E, 0xF0, 0xD3, 0x61, // SETPAL 1, 0F0H
            0x3E, 0x00, 0xD3, 0x62, // SETPAL 2
            0x3E, 0x00, 0xD3, 0x63, // an empty argument takes the default
            0x7E, 0x7E, // TWICE <LD A,(HL)>
            b'i', b'n', b'd', b'e', b'x',
        ]
    );
    assert_eq!(program.symbols["START"], 0x8000);
    // Expanded lines map to the call's source line.
    let lines = program
        .lines
        .iter()
        .filter(|line| line.line == 10)
        .map(|line| line.source.trim())
        .collect::<Vec<_>>();
    assert_eq!(lines, ["LD A,0F0H", "OUT (60H+1),A"]);
}

#[test]
fn macro_expansions_have_their_own_local_labels() {
    let program = assemble_program(
        "\
        MACRO DELAY count
        LD B,count
.wait:  DJNZ .wait
        ENDM
        MACRO DELAY2
        DELAY 1
        DELAY 2
        ENDM
        ORG 8000H
MAIN:   DELAY 10
        DELAY2
        REPT 2
        DELAY 3
        ENDR
        JR .wait
.wait:  RET
",
        0,
    )
    .unwrap();
    assert_eq!(
        program.bytes,
        [
            0x06, 10, 0x10, 0xFE, // DELAY 10
            0x06, 1, 0x10, 0xFE, 0x06, 2, 0x10, 0xFE, // DELAY2
            0x06, 3, 0x10, 0xFE, 0x06, 3, 0x10, 0xFE, // REPT 2 of DELAY 3
            0x18, 0x00, // JR .wait outside the macros: MAIN.WAIT
            0xC9,
        ]
    );
    assert_eq!(program.symbols["MAIN._M1.WAIT"], 0x8002);
    assert_eq!(program.symbols["MAIN.WAIT"], 0x8016);
}

#[test]
fn macro_errors_name_the_call_and_the_definition() {
    let files = MemFiles::new(&[(
        "lib.inc",
        b"MACRO PUT value\nLD A,value\nOUT (MISSING),A\nENDM\n",
    )]);
    let err = assemble_program_with(
        "INCLUDE \"lib.inc\"\nNOP\nPUT 1\n",
        0,
        "game.asm",
        Some(&files),
    )
    .unwrap_err();
    assert_eq!(
        err.display_in("game.asm"),
        "game.asm:3: in macro PUT (lib.inc:3): unknown symbol 'MISSING'"
    );

    for (source, message) in [
        (
            "MACRO M a1\nENDM\nM 1,2\n",
            "macro M takes 1 argument, got 2",
        ),
        (
            "MACRO M a1, b1\nENDM\nM 1\n",
            "macro M: missing argument 'B1'",
        ),
        (
            "MACRO M\nM\nENDM\nM\n",
            "in macro M (line 2): macro M calls itself (M -> M); recursion cannot stop without conditional assembly",
        ),
        (
            "MACRO LD\nENDM\n",
            "macro name 'LD' is a Z80 mnemonic or directive",
        ),
        (
            "MACRO M hl\nENDM\n",
            "macro parameter 'HL' is a register or condition name",
        ),
        ("MACRO M x, x\nENDM\n", "duplicate macro parameter 'X'"),
        ("MACRO M\nNOP\n", "MACRO M without ENDM"),
        ("ENDM\n", "ENDM without MACRO"),
        ("MACRO M\nENDM\nMACRO M\nENDM\n", "duplicate macro 'M'"),
        (
            "MACRO M\nMACRO N\nENDM\nENDM\n",
            "MACRO inside the body of macro M (line 2); macros cannot be defined inside macros",
        ),
        (
            "MACRO M a1\nENDM\nM <1,2\n",
            "unterminated '<' in macro arguments '<1,2'",
        ),
    ] {
        let err = assemble_program(source, 0).unwrap_err();
        assert_eq!(err.message(), message, "{source}");
    }
    // A macro must be defined before it is called.
    assert!(assemble_program("LATER 1\nMACRO LATER a1\nENDM\n", 0).is_err());
}

const Z80MACROS: &[u8] = include_bytes!("../../coding/lib/z80macros.inc");

/// Register names in `Z80State::r8` order.
const R8_NAMES: [char; 8] = ['A', 'F', 'B', 'C', 'D', 'E', 'H', 'L'];

/// Assemble `body` after `INCLUDE "z80macros.inc"` at 100H, run it on the
/// Z80 core from `regs` (A, F, B, C, D, E, H, L), and return the registers,
/// the memory, the T-states, and the code size.
fn run_macro(body: &str, regs: [u8; 8]) -> ([u8; 8], Box<crate::bus::FakeBus>, u32, usize) {
    let files = MemFiles::new(&[("z80macros.inc", Z80MACROS)]);
    let source = format!("INCLUDE \"z80macros.inc\"\nORG 100H\n{body}\nDONE: HALT\n");
    let program = assemble_program_with(&source, 0, "test.asm", Some(&files))
        .unwrap_or_else(|err| panic!("{body}: {err}"));
    let done = program.symbols["DONE"];
    let mut bus = Box::new(crate::bus::FakeBus::new());
    for segment in &program.segments {
        let start = segment.addr as usize;
        bus.mem[start..start + segment.bytes.len()].copy_from_slice(&segment.bytes);
    }
    let mut cpu = crate::z80::Z80::new();
    cpu.state.r8[..8].copy_from_slice(&regs);
    cpu.state.pc = 0x100;
    cpu.state.sp = 0xFF00;
    let mut tstates = 0;
    while cpu.state.pc != done {
        tstates += cpu.step(&mut *bus, 0);
        assert!(tstates < 100_000, "{body} does not finish");
    }
    let mut out = [0; 8];
    out.copy_from_slice(&cpu.state.r8[..8]);
    (out, bus, tstates, (done - 0x100) as usize)
}

/// The documented cost line of macro `name`: `(T, bytes, changed registers)`
/// when it is a fixed `N T, M bytes. Changes: ...` line.
fn documented_cost(name: &str) -> Option<(u32, usize, Vec<char>)> {
    let text = std::str::from_utf8(Z80MACROS).unwrap();
    let lines = text.lines().collect::<Vec<_>>();
    let header = lines
        .iter()
        .position(|line| line.trim().starts_with(&format!("MACRO {name}")))
        .unwrap_or_else(|| panic!("no macro {name}"));
    let cost = lines[..header]
        .iter()
        .rev()
        .find(|line| line.contains("Changes:"))
        .unwrap();
    let (numbers, changes) = cost.trim_start_matches("; ").split_once(". Changes: ")?;
    let (t, bytes) = numbers.split_once(" T, ")?;
    let t = t.parse().ok()?;
    let bytes = bytes.strip_suffix(" bytes")?.parse().ok()?;
    let mut registers = Vec::new();
    for item in changes.trim_end_matches('.').split(", ") {
        let item = item.split(" (").next().unwrap();
        match item {
            "HL" | "DE" | "BC" | "AF" => registers.extend(item.chars()),
            _ => registers.push(item.chars().next().unwrap()),
        }
    }
    Some((t, bytes, registers))
}

#[test]
fn z80macros_match_their_documented_costs() {
    // A, F, B, C, D, E, H, L
    let regs = [0x01, 0x00, 0x11, 0x22, 0x33, 0x44, 0x12, 0xFF];
    let pair = |r: &[u8; 8], hi: usize| u16::from_be_bytes([r[hi], r[hi + 1]]);
    type Check<'a> = &'a dyn Fn(&[u8; 8]) -> bool;
    let cases: &[(&str, &str, [u8; 8], Check)] = &[
        ("LD_HL_DE", "LD_HL_DE", regs, &|r| pair(r, 6) == 0x3344),
        ("LD_HL_BC", "LD_HL_BC", regs, &|r| pair(r, 6) == 0x1122),
        ("LD_DE_HL", "LD_DE_HL", regs, &|r| pair(r, 4) == 0x12FF),
        ("LD_DE_BC", "LD_DE_BC", regs, &|r| pair(r, 4) == 0x1122),
        ("LD_BC_HL", "LD_BC_HL", regs, &|r| pair(r, 2) == 0x12FF),
        ("LD_BC_DE", "LD_BC_DE", regs, &|r| pair(r, 2) == 0x3344),
        // The carry is set beforehand, and must not be subtracted.
        (
            "SUB16_HL",
            "SUB16_HL DE",
            [0, 1, 0, 0, 0, 1, 0x10, 0],
            &|r| pair(r, 6) == 0x0FFF,
        ),
        ("CP16_HL", "CP16_HL DE", [0, 0, 0, 0, 0, 6, 0, 5], &|r| {
            pair(r, 6) == 5 && r[1] & 0x01 != 0 && r[1] & 0x40 == 0
        }),
        ("CP16_HL", "CP16_HL DE", [0, 0, 0, 0, 0, 6, 0, 6], &|r| {
            r[1] & 0x01 == 0 && r[1] & 0x40 != 0
        }),
        ("CP16_HL", "CP16_HL DE", [0, 0, 0, 0, 0, 6, 0, 7], &|r| {
            r[1] & 0x41 == 0
        }),
        ("NEG_HL", "NEG_HL", [0, 0, 0, 0, 0, 0, 0x12, 0x34], &|r| {
            pair(r, 6) == 0xEDCC
        }),
        ("NEG_HL", "NEG_HL", [0, 0, 0, 0, 0, 0, 0, 0], &|r| {
            pair(r, 6) == 0
        }),
        ("NEG_HL", "NEG_HL", [0, 0, 0, 0, 0, 0, 0, 1], &|r| {
            pair(r, 6) == 0xFFFF
        }),
        ("ADD_A_TO_HL", "ADD_A_TO_HL", regs, &|r| {
            pair(r, 6) == 0x1300
        }),
        (
            "ADD_A_TO_HL",
            "ADD_A_TO_HL",
            [0xFF, 0, 0, 0, 0, 0, 0xFF, 0x02],
            &|r| pair(r, 6) == 0x0001,
        ),
        (
            "ADD_A_TO_DE",
            "ADD_A_TO_DE",
            [0xF0, 0, 0, 0, 0x01, 0x20, 0, 0],
            &|r| pair(r, 4) == 0x0210,
        ),
        (
            "ADD_A_TO_BC",
            "ADD_A_TO_BC",
            [0x05, 0, 0x00, 0xFE, 0, 0, 0, 0],
            &|r| pair(r, 2) == 0x0103,
        ),
    ];
    for (name, call, start, check) in cases {
        let (end, _, tstates, bytes) = run_macro(call, *start);
        assert!(check(&end), "{call}: wrong result {end:02X?}");
        let (doc_t, doc_bytes, changes) = documented_cost(name).unwrap();
        assert_eq!(
            (tstates, bytes),
            (doc_t, doc_bytes),
            "{call}: T-states and bytes"
        );
        for (index, register) in R8_NAMES.iter().enumerate() {
            if !changes.contains(register) {
                assert_eq!(start[index], end[index], "{call} changed {register}");
            }
        }
    }

    // DEC_BC_JR_NZ: two taken jumps and one fall-through.
    let (end, _, tstates, bytes) = run_macro("LOOP: DEC_BC_JR_NZ LOOP", [0, 0, 0, 3, 0, 0, 0, 0]);
    assert_eq!((pair(&end, 2), tstates, bytes), (0, 26 * 2 + 21, 5));

    // DELAY_B keeps the flags, and two calls have their own `.wait`.
    let (end, _, tstates, bytes) =
        run_macro("DELAY_B 10\nDELAY_B 256", [0, 0xD7, 9, 0, 0, 0, 0, 0]);
    assert_eq!(
        (end[2], end[1], tstates, bytes),
        (0, 0xD7, 13 * 10 + 2 + 13 * 256 + 2, 8)
    );

    // LDI_N copies, OUTI_N sends.
    let (end, bus, tstates, bytes) = run_macro(
        "LD HL,SRC\nLD DE,DST\nLDI_N 3\nJR DONE\nSRC: DB 1,2,3\nDST: DS 3",
        [0, 0, 0, 3, 0, 0, 0, 0],
    );
    let dst = pair(&end, 4) as usize - 3;
    assert_eq!(&bus.mem[dst..dst + 3], [1, 2, 3]);
    assert_eq!(pair(&end, 2), 0);
    assert_eq!(
        (tstates, bytes),
        (10 + 10 + 16 * 3 + 12, 3 + 3 + 2 * 3 + 2 + 6)
    );
    let (end, _, tstates, _) = run_macro("OUTI_N 4", [0, 0, 4, 0x60, 0, 0, 0x80, 0]);
    assert_eq!((end[2], pair(&end, 6), tstates), (0, 0x8004, 16 * 4));
}

#[test]
fn incgfx_emits_packed_rows_and_size_symbols() {
    let files = MemFiles::new(&[(
        "ship.gfx",
        b"mode 4\npalette PAL 0 15 10 9\nsprite ship 8x2\n..1111..\n.322221.\n",
    )]);
    let source = "GFX: INCGFX \"ship.gfx\"\n LD BC,SHIP_W*256+SHIP_H\n LD A,SHIP_BW\n";
    let program = assemble_with(source, &files).unwrap();
    assert_eq!(program.symbols["GFX"], 0x8000);
    assert_eq!(program.symbols["PAL"], 0x8000);
    assert_eq!(program.symbols["SHIP"], 0x8004);
    assert_eq!(program.symbols["SHIP_W"], 8);
    assert_eq!(program.symbols["SHIP_H"], 2);
    assert_eq!(program.symbols["SHIP_BW"], 2);
    assert_eq!(
        program.bytes,
        [
            0x00, 0x55, 0x44, 0x41, // palette port values
            0x30, 0xC0, 0x47, 0x2C, // two rows of two bytes
            0x01, 0x02, 0x08, // LD BC,0802H
            0x3E, 0x02, // LD A,2
        ]
    );
    // Data lines map to the .gfx lines.
    let lines: Vec<_> = program
        .lines
        .iter()
        .filter(|line| line.file == 1)
        .map(|line| line.line)
        .collect();
    assert_eq!(lines, [2, 4, 5]);
    assert_eq!(program.files, ["main.asm", "ship.gfx"]);
}

#[test]
fn incsfx_emits_tone_tables() {
    let files = MemFiles::new(&[
        ("fx.sfx", b"sfx beep 2\nC4 7\n- 3\n"),
        ("bad.sfx", b"sfx A\nC4 16\n"),
    ]);
    let program = assemble_with("FX: INCSFX \"fx.sfx\"\n LD A,BEEP_LEN\n", &files).unwrap();
    assert_eq!(program.symbols["FX"], 0x8000);
    assert_eq!(program.symbols["BEEP"], 0x8000);
    assert_eq!(program.symbols["BEEP_LEN"], 2);
    assert_eq!(
        program.bytes,
        [
            3, 7, 0x15, 0x0D, // C4 for 2 ticks, plus the one the ROM takes off
            3, 0, 0xFF, 0x0F, // the last step: a rest of 3
            0,    // end
            0x3E, 2, // LD A,2
        ]
    );
    let err = assemble_with(" INCSFX \"bad.sfx\"\n", &files).unwrap_err();
    assert_eq!(err.to_string(), "bad.sfx:2: volume must be 0-15");
    assert!(assemble_with(" INCSFX\n", &files).is_err());
}

#[test]
fn incmus_emits_song_data_and_constants() {
    let files = MemFiles::new(&[
        (
            "song.mus",
            b"song tune\ninstrument lead\nvol 15 | 9\nsection a\nC4 lead x2\nplay a\n",
        ),
        (
            "fx.mus",
            b"instrument bang priority=3 note=C2\nvol 15 8 0\n",
        ),
        ("fx3.mus", b"song S engine=3ch_adsr\ninstrument bang\n"),
    ]);
    let program = assemble_with("MUSIC: INCMUS \"song.mus\"\n", &files).unwrap();
    assert_eq!(program.symbols["MUSIC"], 0x8000);
    assert_eq!(program.symbols["TUNE_DATA"], 0x8000);
    assert_eq!(program.symbols["TUNE"], 0x8000);
    assert_eq!(program.symbols["TUNE_ENGINE"], 0);
    assert_eq!(
        usize::from(program.symbols["TUNE_SIZE"]),
        program.bytes.len()
    );
    assert_eq!(program.bytes[..2], [6, 6]);
    // Data lines map to the song line.
    assert!(
        program
            .lines
            .iter()
            .filter(|l| l.file == 1)
            .all(|l| l.line == 1)
    );
    // Effects only: labels from the file name.
    let program = assemble_with(" INCMUS \"fx.mus\"\n", &files).unwrap();
    assert_eq!(program.symbols["FX_I_BANG"], 0x8000);
    let err = assemble_with(" INCMUS \"fx3.mus\"\n", &files).unwrap_err();
    assert!(err.to_string().starts_with("fx3.mus:1:"), "{err}");
    assert!(assemble_with(" INCMUS\n", &files).is_err());
}

#[test]
fn incmus_reads_sfx_effects_as_instruments() {
    let files = MemFiles::new(&[
        ("fx.sfx", b"sfx JUMP 2\nC4 15\nE4 12\n"),
        ("bad.sfx", b"sfx A\nC4 16\n"),
    ]);
    let program = assemble_with(" INCMUS \"fx.sfx\"\n", &files).unwrap();
    assert_eq!(program.symbols["FX_I_JUMP"], 0x8000);
    // Priority, note (C4), slide.
    assert_eq!(program.bytes[..3], [crate::music::SFX_PRIORITY, 60, 0]);
    let err = assemble_with(" INCMUS \"bad.sfx\"\n", &files).unwrap_err();
    assert_eq!(err.to_string(), "bad.sfx:2: volume must be 0-15");
}

#[test]
fn incgfx_errors_point_into_the_gfx_file() {
    let files = MemFiles::new(&[
        ("bad.gfx", b"mode 2\nsprite A 8x1\n..2.....\n"),
        ("twice.gfx", b"mode 2\nsprite A 8x1\n........\n"),
    ]);
    let err = assemble_with(" INCGFX \"bad.gfx\"\n", &files).unwrap_err();
    assert_eq!(
        err.to_string(),
        "bad.gfx:3: pixel 2 is out of range in 2-colour mode"
    );
    let err = assemble_with("A: NOP\n INCGFX \"twice.gfx\"\n", &files).unwrap_err();
    assert_eq!(err.file(), Some("twice.gfx"));
    assert_eq!(err.line(), Some(2));
    let err = assemble_with(" INCGFX \"none.gfx\"\n", &files).unwrap_err();
    assert_eq!(err.line(), Some(1));
    assert!(err.to_string().contains("none.gfx"), "{err}");
    assert!(assemble_with(" INCGFX\n", &files).is_err());
}
