use super::*;
use crate::ir::function_by_name;

fn compile_src(src: &str) -> CompilationResult {
    compile_source("test.c80", src)
}

fn codes(result: &CompilationResult) -> Vec<&'static str> {
    result
        .diagnostics
        .iter()
        .filter(|d| d.is_error())
        .map(|d| d.code.as_str())
        .collect()
}

fn ok(src: &str) -> CompilationResult {
    let result = compile_src(src);
    assert!(!result.has_errors(), "{:?}\n{src}", result.diagnostics);
    assert!(result.program.is_some(), "expected typed IR");
    result
}

#[test]
fn signed_unsigned_limits_and_wrapping() {
    let src = r#"
u8 wrap() { return 255 + 1; }
i8 min() { return -128; }
u16 wide() { return 255 + 1; }
"#;
    // H5: optimized builds fold the literal add to a u8 0 (255 + 1 wraps).
    let folded = ok(src);
    let wrap = function_by_name(folded.program.as_ref().unwrap(), "wrap").unwrap();
    assert!(
        wrap.blocks.iter().any(|b| b.ops.iter().any(|op| matches!(
            op,
            IrOp::Const {
                ty: CType::U8,
                bits: 0,
                ..
            }
        ))),
        "{:?}",
        wrap.blocks
    );
    let wide = function_by_name(folded.program.as_ref().unwrap(), "wide").unwrap();
    assert!(
        wide.blocks.iter().any(|b| b.ops.iter().any(|op| matches!(
            op,
            IrOp::Const {
                ty: CType::U16,
                bits: 256,
                ..
            }
        ))),
        "{:?}",
        wide.blocks
    );
    let result = compile(CompileInput {
        files: vec![SourceInput {
            name: "test.c80",
            text: src,
        }],
        origin: DEFAULT_CODE_ORIGIN,
        optimize: false,
        target: C80Target::GenericZ80,
    });
    assert!(!result.has_errors(), "{:?}", result.diagnostics);
    let wrap = function_by_name(result.program.as_ref().unwrap(), "wrap").unwrap();
    let has_u8_add = wrap.blocks.iter().any(|b| {
        b.ops.iter().any(|op| {
            matches!(
                op,
                IrOp::Binary {
                    ty: CType::U8,
                    op: IrBinary::Add,
                    ..
                }
            )
        })
    });
    assert!(has_u8_add, "{:?}", wrap.blocks);

    let result = compile_src("i8 bad() { return 128; }");
    assert!(
        codes(&result).contains(&"ty-literal-range"),
        "{:?}",
        codes(&result)
    );
    assert!(result.program.is_none());

    let result = compile_src("i8 okcast() { return i8(128); }");
    assert!(!result.has_errors(), "{:?}", result.diagnostics);
}

#[test]
fn narrowing_widening_and_bool_conversion() {
    ok(r#"
u16 widen(u8 x) { return u16(x); }
u8 narrow(u16 x) { return u8(x); }
bool flag(u8 x) { return bool(x); }
u8 from_bool(bool b) { return u8(b); }
"#);
    let result = compile_src("bool b() { return 1; }");
    assert!(
        codes(&result).contains(&"ty-mismatch"),
        "{:?}",
        codes(&result)
    );
}

#[test]
fn mixed_typed_operands_rejected() {
    let result = compile_src(
        r#"
u8 mix(u8 a, u16 b) { return a + b; }
"#,
    );
    assert!(
        codes(&result).contains(&"ty-mismatch"),
        "{:?}",
        codes(&result)
    );
}

#[test]
fn contextual_literals() {
    ok("u8 x() { u8 a = 255; return a; }");
    let result = compile_src("u8 x() { u8 a = 256; return a; }");
    assert!(
        codes(&result).contains(&"ty-literal-range"),
        "{:?}",
        codes(&result)
    );
    let result = compile_src("i8 x() { return -128; }");
    assert!(!result.has_errors(), "{:?}", result.diagnostics);
}

#[test]
fn local_shadowing_and_duplicates() {
    ok(r#"
u8 f() {
    u8 x = 1;
    {
        u8 x = 2;
        return x;
    }
}
"#);
    let result = compile_src("u8 f() { u8 x = 1; u8 x = 2; return x; }");
    assert!(
        codes(&result).contains(&"ty-duplicate-name"),
        "{:?}",
        codes(&result)
    );
}

#[test]
fn branches_definite_assignment() {
    let result = compile_src(
        r#"
u8 one(bool c) {
    u8 x;
    if (c) { x = 1; }
    return x;
}
"#,
    );
    assert!(
        codes(&result).contains(&"ty-use-before-assign"),
        "{:?}",
        codes(&result)
    );

    ok(r#"
u8 all(bool c) {
    u8 x;
    if (c) { x = 1; } else { x = 2; }
    return x;
}
"#);
}

#[test]
fn zero_trip_loop_does_not_assign() {
    let result = compile_src(
        r#"
u8 z(bool c) {
    u8 x;
    while (c) { x = 1; break; }
    return x;
}
"#,
    );
    assert!(
        codes(&result).contains(&"ty-use-before-assign"),
        "{:?}",
        codes(&result)
    );
}

#[test]
fn break_continue_and_returns() {
    ok(r#"
void loop(bool c) {
    while (c) {
        if (c) { continue; }
        break;
    }
    return;
}
u8 val() { return 1; }
"#);
    let result = compile_src("u8 missing() { }");
    assert!(
        codes(&result).contains(&"ty-missing-return"),
        "{:?}",
        codes(&result)
    );
    let result = compile_src("void v() { return 1; }");
    assert!(result.has_errors());
}

#[test]
fn use_before_assignment() {
    let result = compile_src("u8 f() { u8 x; return x; }");
    assert!(
        codes(&result).contains(&"ty-use-before-assign"),
        "{:?}",
        codes(&result)
    );
}

#[test]
fn one_error_per_unassigned_rejected_or_unresolved_name() {
    // A rejected local array is reported once; its uses add nothing.
    let result =
        compile_src("u8 f(u8 x) { u8 buf[4]; buf[0] = x; buf[1] = buf[0] + 1; return buf[1]; }");
    assert_eq!(codes(&result), ["ty-mismatch"], "{:?}", result.diagnostics);
    // One use-before-assignment error per local, counting the rest.
    let result =
        compile_src("u8 f(u8 x) { u8 y; u8 z = y; u8 w = y; if (x != 0) { return y; } return y; }");
    assert_eq!(codes(&result), ["ty-use-before-assign"]);
    assert!(
        result.diagnostics[0]
            .message
            .ends_with("(3 further uses in this function not reported)"),
        "{}",
        result.diagnostics[0].message
    );
    // Separate functions and separate locals each get their own error.
    let result =
        compile_src("u8 f() { u8 a; u8 b; u8 c = a; return b; } u8 g() { u8 a; return a; }");
    assert_eq!(codes(&result), ["ty-use-before-assign"; 3]);
    // One unresolved-name error per name and function.
    let result = compile_src("u8 f(u8 x) { q = x; x = q; x += q; zz(x); zz(x); return q; }");
    assert_eq!(
        codes(&result),
        ["ty-unresolved-name"; 2],
        "{:?}",
        result.diagnostics
    );
    assert!(result.diagnostics[0].message.contains("(3 further uses"));
    assert!(result.diagnostics[1].message.contains("(1 further use in"));
}

#[test]
fn address_of_a_pinned_local_is_one_error_without_the_dangling_warning() {
    let result = compile_src("ptr<u8> k() { u8 n @ b = 3; return &n; }");
    assert_eq!(codes(&result), ["ty-not-lvalue"]);
    assert!(
        !result
            .diagnostics
            .iter()
            .any(|d| d.code.as_str() == "ty-return-local-addr"),
        "{:?}",
        result.diagnostics
    );
}

#[test]
fn recursive_calls_rejected() {
    let result = compile_src("void f() { f(); }");
    assert!(
        codes(&result).contains(&"ty-recursion"),
        "{:?}",
        codes(&result)
    );
    let result = compile_src(
        r#"
void a() { b(); }
void b() { a(); }
"#,
    );
    assert!(
        codes(&result).contains(&"ty-recursion"),
        "{:?}",
        codes(&result)
    );
}

#[test]
fn rejected_c_syntax() {
    let result = compile_src("int f() { return 0; }");
    assert!(result.has_errors());
    let result = compile_src("void f() { a++; }");
    assert!(result.has_errors());
}

#[test]
fn sizeof_named_struct() {
    let result = ok(r#"
struct Sprite { u8 x; u8 y; u16 bitmap; bool visible; };
u16 size() { return sizeof(Sprite); }
"#);
    let f = function_by_name(result.program.as_ref().unwrap(), "size").unwrap();
    let consts: Vec<u16> = f
        .blocks
        .iter()
        .flat_map(|b| b.ops.iter())
        .filter_map(|op| match op {
            IrOp::Const { bits, .. } => Some(*bits),
            _ => None,
        })
        .collect();
    assert!(consts.contains(&5), "{consts:?}");
}

#[test]
fn unsupported_aggregates_and_layout() {
    let local = compile_src("struct S { u8 x; }; void f() { S s; }");
    assert!(
        codes(&local).contains(&"ty-mismatch"),
        "{:?}",
        codes(&local)
    );
    let by_value = compile_src("struct S { u8 x; }; void f(S s) {}");
    assert!(
        codes(&by_value).contains(&"ty-mismatch"),
        "{:?}",
        codes(&by_value)
    );
    let empty = compile_src("struct Empty {};");
    assert!(
        codes(&empty).contains(&"ty-mismatch"),
        "{:?}",
        codes(&empty)
    );
    let recursive = compile_src("struct Node { Node n; };");
    assert!(
        codes(&recursive).contains(&"ty-mismatch"),
        "{:?}",
        codes(&recursive)
    );
    let excess = compile_src("u8 a[2] = { 1, 2, 3 };");
    assert!(
        codes(&excess).contains(&"ty-literal-range"),
        "{:?}",
        codes(&excess)
    );
    let ok_ptr = ok("struct Node { ptr<Node> next; u8 v; }; Node n;");
    assert!(ok_ptr.program.is_some());
}

#[test]
fn sizeof_scalar() {
    let result = ok("u16 f() { return sizeof(u8) + sizeof(u16); }");
    let f = function_by_name(result.program.as_ref().unwrap(), "f").unwrap();
    let consts: Vec<u16> = f
        .blocks
        .iter()
        .flat_map(|b| b.ops.iter())
        .filter_map(|op| match op {
            IrOp::Const { bits, .. } => Some(*bits),
            _ => None,
        })
        .collect();
    assert!(consts.contains(&1), "{consts:?}");
    assert!(consts.contains(&2), "{consts:?}");
}

#[test]
fn sizeof_ptr_and_str() {
    let result = ok("u16 f() { return sizeof(ptr<u8>) + sizeof(str); }");
    let f = function_by_name(result.program.as_ref().unwrap(), "f").unwrap();
    let consts: Vec<u16> = f
        .blocks
        .iter()
        .flat_map(|b| b.ops.iter())
        .filter_map(|op| match op {
            IrOp::Const { bits, .. } => Some(*bits),
            _ => None,
        })
        .collect();
    assert_eq!(consts.iter().filter(|&&c| c == 2).count(), 2, "{consts:?}");
}

#[test]
fn array_and_string_constant_bounds() {
    let result = compile_src("u8 a[4]; u8 f() { return a[4]; }");
    assert!(
        codes(&result).contains(&"ty-literal-range"),
        "{:?}",
        codes(&result)
    );
    let result = compile_src("u8 a[4]; u8 f() { return a[-1]; }");
    assert!(
        codes(&result).contains(&"ty-literal-range"),
        "{:?}",
        codes(&result)
    );
    let result = compile_src(r#"str s = "hi"; u8 f() { return s[2]; }"#);
    assert!(
        codes(&result).contains(&"ty-literal-range"),
        "{:?}",
        codes(&result)
    );
    let result = compile_src(r#"u8 f(str s) { return s[200]; }"#);
    assert!(!result.has_errors(), "{:?}", result.diagnostics);
}

#[test]
fn str_payload_length_limits() {
    let empty = ok(r#"str s = ""; u8 f() { return s.len; }"#);
    assert!(empty.program.is_some());
    let too_long = "x".repeat(256);
    let src = format!(r#"str s = "{too_long}";"#);
    let result = compile_src(&src);
    assert!(
        codes(&result).contains(&"ty-literal-range"),
        "{:?}",
        codes(&result)
    );
}

#[test]
fn returning_local_address_is_a_warning() {
    let result = compile_src("ptr<u8> f() { u8 x = 1; return &x; }");
    assert!(!result.has_errors(), "{:?}", result.diagnostics);
    assert!(
        result
            .diagnostics
            .iter()
            .any(|d| d.code.as_str() == "ty-return-local-addr" && !d.is_error()),
        "{:?}",
        result.diagnostics
    );
    assert!(result.code.is_some());
}

#[test]
fn asm_overlapping_inputs_rejected() {
    let result = compile_src(
        r#"
u8 f(u8 x, u8 y) {
    asm(in: a = x, in: a = y, clobber: flags) { nop }
    return x;
}
"#,
    );
    assert!(
        codes(&result).contains(&"ty-mismatch"),
        "{:?}",
        codes(&result)
    );
    let pair = compile_src(
        r#"
u8 f(u16 p, u8 q) {
    asm(in: hl = p, in: l = q, clobber: flags) { nop }
    return q;
}
"#,
    );
    assert!(codes(&pair).contains(&"ty-mismatch"), "{:?}", codes(&pair));
}

#[test]
fn asm_inout_requires_assignment_and_out_assigns() {
    let unassigned = compile_src(
        r#"
u8 f() {
    u8 x;
    asm(inout: a = x, clobber: flags) { inc a }
    return x;
}
"#,
    );
    assert!(
        codes(&unassigned).contains(&"ty-use-before-assign"),
        "{:?}",
        codes(&unassigned)
    );
    let assigned = ok(r#"
u8 f() {
    u8 r;
    asm(out: a = r, clobber: flags) { ld a, 3 }
    return r;
}
"#);
    assert!(assigned.code.is_some());
}

#[test]
fn asm_rejects_org_and_ret() {
    let org = compile_src("void f() { asm { org 0x1000 } }");
    assert!(codes(&org).contains(&"cg-unsupported"), "{:?}", codes(&org));
    let ret = compile_src("void f() { asm { ret } }");
    assert!(codes(&ret).contains(&"cg-unsupported"), "{:?}", codes(&ret));
}

#[test]
fn asm_call_without_stack_is_a_warning() {
    let result = compile_src(
        r#"
u8 f() {
    u8 r;
    asm(out: a = r, clobber: flags) { call 0x9000 }
    return r;
}
"#,
    );
    assert!(!result.has_errors(), "{:?}", result.diagnostics);
    assert!(
        result
            .diagnostics
            .iter()
            .any(|d| d.code.as_str() == "ln-stack" && !d.is_error()),
        "{:?}",
        result.diagnostics
    );
}

#[test]
fn cpu_intrinsics_are_reserved_and_typed() {
    let result = ok(r#"
u8 read_device(u8 port) { return cpu::in(port); }
void write_device(u8 port, u8 value) { cpu::out(port, value); }
void imm() { cpu::out(0x06, 0x80); cpu::in(0x58); }
void ints() { cpu::di(); cpu::ei(); }
void copy(ptr<u8> hl, ptr<u8> de, u16 bc) { cpu::ldir(hl, de, bc); }
"#);
    let read = function_by_name(result.program.as_ref().unwrap(), "read_device").unwrap();
    assert!(
        read.blocks
            .iter()
            .any(|b| b.ops.iter().any(|op| matches!(op, IrOp::PortIn { .. }))),
        "{:?}",
        read.blocks
    );
    let write = function_by_name(result.program.as_ref().unwrap(), "write_device").unwrap();
    assert!(
        write
            .blocks
            .iter()
            .any(|b| b.ops.iter().any(|op| matches!(op, IrOp::PortOut { .. }))),
        "{:?}",
        write.blocks
    );

    let ints = function_by_name(result.program.as_ref().unwrap(), "ints").unwrap();
    assert!(
        ints.blocks
            .iter()
            .any(|b| b.ops.iter().any(|op| matches!(op, IrOp::Di { .. }))),
        "{:?}",
        ints.blocks
    );
    assert!(
        ints.blocks
            .iter()
            .any(|b| b.ops.iter().any(|op| matches!(op, IrOp::Ei { .. }))),
        "{:?}",
        ints.blocks
    );
    let copy = function_by_name(result.program.as_ref().unwrap(), "copy").unwrap();
    assert!(
        copy.blocks
            .iter()
            .any(|b| b.ops.iter().any(|op| matches!(op, IrOp::Ldir { .. }))),
        "{:?}",
        copy.blocks
    );

    let value = compile_src("u8 f() { return cpu::in; }");
    assert!(
        codes(&value).contains(&"ty-mismatch"),
        "{:?}",
        codes(&value)
    );

    let arity = compile_src("void f() { cpu::out(1); }");
    assert!(
        codes(&arity).contains(&"ty-mismatch"),
        "{:?}",
        codes(&arity)
    );

    let wide = compile_src("void f(u16 p) { cpu::out(p, 1); }");
    assert!(codes(&wide).contains(&"ty-mismatch"), "{:?}", codes(&wide));

    let range = compile_src("void f() { cpu::out(256, 1); }");
    assert!(
        codes(&range).contains(&"ty-literal-range"),
        "{:?}",
        codes(&range)
    );

    let as_value = compile_src("u8 f() { return cpu::out(1, 2); }");
    assert!(
        codes(&as_value).contains(&"ty-void-value"),
        "{:?}",
        codes(&as_value)
    );

    let di_value = compile_src("u8 f() { return cpu::di(); }");
    assert!(
        codes(&di_value).contains(&"ty-void-value"),
        "{:?}",
        codes(&di_value)
    );

    let ldir_ty = compile_src("void f(str s, ptr<u8> d) { cpu::ldir(s, d, 1); }");
    assert!(
        codes(&ldir_ty).contains(&"ty-mismatch"),
        "{:?}",
        codes(&ldir_ty)
    );

    let unknown = compile_src("void f() { cpu::halt(); }");
    assert!(
        codes(&unknown).contains(&"ty-unresolved-name"),
        "{:?}",
        codes(&unknown)
    );

    let imp = compile_src("import cpu;\nvoid f() { }");
    assert!(
        codes(&imp).contains(&"ty-duplicate-name"),
        "{:?}",
        codes(&imp)
    );
}

#[test]
fn short_circuit_and_break_do_not_assign_skipped_paths() {
    for src in [
        "u8 shorty(bool b) { u8 x; b && ((x = 7) == 7); return x; }",
        "u8 early(bool b) { u8 x; do { if (b) break; x = 7; } while (false); return x; }",
    ] {
        let result = compile_src(src);
        assert_eq!(
            codes(&result),
            ["ty-use-before-assign"],
            "{src}: {:?}",
            result.diagnostics
        );
        assert!(result.program.is_none());
        assert!(result.code.is_none());
    }
}

#[test]
fn definite_assignment_follows_condition_edges() {
    for src in [
        "u8 f(bool b) { u8 x; if (b && ((x = 7) == 7)) return x; return 0; }",
        "u8 f(bool b) { u8 x; if (!(b || ((x = 7) != 7))) return x; return 0; }",
        "u8 f() { u8 x; while ((x = 7) == 0) {} return x; }",
        "u8 f(bool b) { u8 x; for (;;) { x = 7; break; } return x; }",
    ] {
        ok(src);
    }
    for src in [
        "u8 f(bool b) { u8 x; b || ((x = 7) == 7); return x; }",
        "u8 f(bool b) { u8 x; do { if (b) continue; x = 7; } while (x == 0); return x; }",
        "u8 f(bool b) { u8 x; for (; b; x = x + 1) { if (b) continue; x = 1; } return 0; }",
    ] {
        let result = compile_src(src);
        assert!(
            codes(&result).contains(&"ty-use-before-assign"),
            "{src}: {:?}",
            result.diagnostics
        );
    }
}

#[test]
fn definite_assignment_nested_loops_and_terminated_paths() {
    for src in [
        "u8 f(bool b) { u8 x; if (b) return 1; else x = 7; return x; }",
        "u8 f(bool b) { u8 x; do { x = 7; if (b) break; } while (false); return x; }",
        "u8 f() { u8 x = 7; { u8 x = 1; } return x; }",
        "u8 f() { u8 x; do { return 7; } while (x == 0); }",
        "u8 f() { u8 x; for (;; x = x + 1) { return 7; } }",
    ] {
        ok(src);
    }
    for src in [
        "u8 f(bool b) { u8 x; if (b) x = 7; else { u8 x = 1; } return x; }",
        "u8 f(bool b) { u8 x; do { if (b) { do { break; } while (false); break; } x = 7; } while (false); return x; }",
    ] {
        let result = compile_src(src);
        assert_eq!(
            codes(&result),
            ["ty-use-before-assign"],
            "{src}: {:?}",
            result.diagnostics
        );
    }
}

#[test]
fn constants_and_typed_indexes_are_checked() {
    for src in [
        "u8 g; u8 a = (g = 7);",
        "u8 f(u8 x) { const u8 k = x; return k; }",
        "u8 a[2]; u8 f() { return a[1+1]; }",
        "u8 a[2]; u8 f() { return a[u8(2)]; }",
        "const u8 n = 2; u8 a[2]; u8 f() { return a[n]; }",
    ] {
        let result = compile_src(src);
        assert!(result.has_errors(), "{src}");
        assert!(result.program.is_none() && result.code.is_none());
    }
}

#[test]
fn typed_bounds_and_constant_scope() {
    for src in [
        "u8 a[2]; u8 f() { const u8 n = 2; return a[n]; }",
        "u8 a[2]; u8 f() { a[u8(2)] = 1; return 0; }",
        "u8 a[2]; ptr<u8> f() { return &a[1+1]; }",
        "u8 a[2]; u8 f() { return a[-1]; }",
        "u8 a[2]; u8 f() { return a[i8(255)]; }",
        "struct S { u8 a[2]; }; S s; u8 f() { return s.a[u8(2)]; }",
        "struct S { u8 a[2]; }; S s; void f() { s.a[u8(2)] = 1; }",
        "struct S { u8 a[2]; }; S s; ptr<u8> p = &s.a[u8(2)];",
        "str s = \"hi\"; u8 f() { const u8 n = 2; return s[n]; }",
        "u8 f() { return \"hi\"[u8(2)]; }",
    ] {
        let result = compile_src(src);
        assert!(
            codes(&result) == ["ty-literal-range"],
            "{src}: {:?}",
            result.diagnostics
        );
        assert!(result.program.is_none() && result.code.is_none());
        assert!(result.diagnostics.iter().all(|d| d.span.start < d.span.end));
    }
    for src in [
        "u8 f() { const u8 a = 1; const u8 b = a + 1; return b; }",
        "u8 a[2]; u8 f(u8 i) { return a[i]; }",
        "u8 a[2]; u8 f() { return a[u8(255) + u8(1)]; }",
        "u8 a[2]; u8 f() { return a[0] + a[1]; }",
        "u8 f(ptr<u8> p) { return p[i8(-1)]; }",
        "u8 g; ptr<u8> p = &g;",
    ] {
        let result = compile_src(src);
        assert!(!result.has_errors(), "{src}: {:?}", result.diagnostics);
    }
}

#[test]
fn invalid_local_constants_are_diagnosed() {
    for src in [
        "u8 f() { const u8 a; return a; }",
        "u8 f() { const u8 a = a; return a; }",
        "u8 g; u8 f() { const u8 a = g; return a; }",
        "u8 g() { return 1; } u8 f() { const u8 a = g(); return a; }",
        "u8 f() { const u8 a = 1; a = 2; return a; }",
        "u8 f() { const u8 a = 1; ptr<u8> p = &a; return 0; }",
    ] {
        let result = compile_src(src);
        assert!(result.has_errors(), "{src}");
        assert!(
            result
                .diagnostics
                .iter()
                .any(|d| d.is_error() && d.span.end > d.span.start),
            "{src}: {:?}",
            result.diagnostics
        );
    }
}

#[test]
fn invalid_local_constants_report_the_primary_error() {
    for (src, expected) in [
        (
            "u8 f(u8 n) { const u8 x = n; return x; }",
            &[(DiagCode::TyMismatch, "n")][..],
        ),
        (
            "u8 f() { u8 n = 1; const u8 x = n + 1; return x; }",
            &[(DiagCode::TyMismatch, "n + 1")],
        ),
        (
            "u8 g; u8 f() { const u8 x = g; return x; }",
            &[(DiagCode::TyMismatch, "g")],
        ),
        (
            "u8 g() { return 1; } u8 f() { const u8 x = g(); return x; }",
            &[(DiagCode::TyMismatch, "g()")],
        ),
        (
            "u8 f() { u8 n; const u8 x = n; return x; }",
            &[(DiagCode::TyUseBeforeAssign, "n")],
        ),
        (
            "u8 f() { const u8 x = missing; return x; }",
            &[(DiagCode::TyUnresolvedName, "missing")],
        ),
        (
            "u8 f() { const u8 x = x; return x; }",
            &[(DiagCode::TyMismatch, "x")],
        ),
        (
            "u8 f() { const u8 x; return x; }",
            &[(DiagCode::TyMismatch, "const u8 x;")],
        ),
        (
            "u8 f() { const u8 x = 1; x = 2; return x; }",
            &[(DiagCode::TyAssignConst, "x")],
        ),
        (
            "u8 f(u8 n) { const u8 x = n; u8 y = x; u8 z = x; return missing; }",
            &[
                (DiagCode::TyMismatch, "n"),
                (DiagCode::TyUnresolvedName, "missing"),
            ],
        ),
    ] {
        for optimize in [false, true] {
            let result = compile(CompileInput {
                files: vec![SourceInput {
                    name: "test.c80",
                    text: src,
                }],
                origin: DEFAULT_CODE_ORIGIN,
                optimize,
                target: C80Target::GenericZ80,
            });
            let errors: Vec<_> = result
                .diagnostics
                .iter()
                .filter(|d| d.is_error())
                .map(|d| (d.code, &src[d.span.start as usize..d.span.end as usize]))
                .collect();
            assert_eq!(errors, expected, "{src}: {:?}", result.diagnostics);
            assert!(result.program.is_none() && result.code.is_none());
        }
    }
}

#[test]
fn unreachable_loop_expressions_still_check_names_and_types() {
    for optimize in [false, true] {
        for (src, code, at) in [
            (
                "u8 test() { do { break; } while (missing); return 0; }",
                "ty-unresolved-name",
                "missing",
            ),
            (
                "u8 test() { do { return 0; } while (missing); }",
                "ty-unresolved-name",
                "missing",
            ),
            (
                "u8 update() { for (;; missing()) { break; } return 0; }",
                "ty-unresolved-name",
                "missing",
            ),
            (
                "u8 update() { for (;; missing()) { return 0; } }",
                "ty-unresolved-name",
                "missing",
            ),
            (
                "u8 f() { do { break; } while (u8(1)); return 0; }",
                "ty-mismatch",
                "u8(1)",
            ),
            (
                "u8 f() { for (u8 i = 0;; i = true) { break; } return 0; }",
                "ty-mismatch",
                "true",
            ),
            (
                "u8 f() { u8 x; for (;; x = 1) { break; } return x; }",
                "ty-use-before-assign",
                "x",
            ),
        ] {
            let result = compile(CompileInput {
                files: vec![SourceInput {
                    name: "test.c80",
                    text: src,
                }],
                origin: DEFAULT_CODE_ORIGIN,
                optimize,
                target: C80Target::GenericZ80,
            });
            assert_eq!(codes(&result), [code], "{src}: {:?}", result.diagnostics);
            let span = result
                .diagnostics
                .iter()
                .find(|d| d.is_error())
                .unwrap()
                .span;
            assert_eq!(&src[span.start as usize..span.end as usize], at, "{src}");
            assert!(result.program.is_none() && result.code.is_none(), "{src}");
        }
    }
}
