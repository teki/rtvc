# C80 Compile-Time Functions and Tables

## Goal

Let C80 source compute lookup tables and constants at compile time instead of
pasting precomputed bytes. On the Z80, tables replace multiply, divide, and
trigonometry: screen row addresses, `x * 40` offsets, sine and cosine,
reciprocal and bit-reverse tables. Today a C80 program has to generate them
with an outside script, or with rtvc-asm `REPT` in an ASM unit, and copy them
into a brace list.

Corresponding backlog entry: [TODO.md](../../TODO.md), "Mature the C80
compiler". Language reference: [info/c80.md](../../info/c80.md).

The yardstick is the same as in [c80-hardening.md](c80-hardening.md): the
feature is judged by how simple and explicit the source stays, not by
resemblance to C or Zig. Nothing in this plan changes generated code for
existing programs.

## Design

### Source form

```c80
@comptime u16 row_addr(u16 y) { return 0x8000 + y * 64; }
@comptime i8  sine(u16 i)     { return i8(ct::sin(i32(i), 256, 127)); }

const u16 ROWS[240] = @table(row_addr);   // row_addr(0) .. row_addr(239)
const i8  SIN[256]  = @table(sine);
const u16 STRIDE    = row_addr(1) - row_addr(0);
u8 line[STRIDE];
```

- `@comptime` is a function attribute, like `@inline`. A `@comptime`
  function runs in the compiler and never reaches lowering: it has no
  out-of-line copy, no calling convention, and no address.
- A call to a `@comptime` function whose arguments are all constant is a
  constant expression. It may appear wherever a constant is accepted today:
  `const` initializers, global and `static` initializers, brace-list
  elements, array sizes, and `const` locals.
- `@table(f)` is an initializer for an array global or `static`. It calls
  `f(0)`, `f(1)`, … `f(N - 1)`, with `N` the declared array length. `f` must
  be `@comptime`, take exactly one `u16` parameter, and return the element
  type (a scalar, or a struct for record tables, returned as a brace value;
  see open questions).
- A call to a `@comptime` function from runtime code, or with an argument
  that is not constant, is an error (`ty-comptime`).

### What a `@comptime` body may do

It is ordinary C80 statements and expressions with these differences:

- **Allowed in addition:** `*`, `/`, `%` (and the compound forms) on every
  integer type. They cost nothing at runtime, so the reason for rejecting
  them elsewhere does not apply. Division and modulo truncate toward zero;
  `x / 0` and `x % 0` are errors.
- **`i32`**, a comptime-only type for fixed-point intermediates. Conversions
  to and from the other integer types are explicit, as elsewhere. `i32`
  outside a `@comptime` function, or as a table element, is an error.
- **`ct::` built-ins**, integer-in, integer-out, so the language has no
  floating point:
  - `ct::sin(i, period, amp)` and `ct::cos(...)`: `round(amp * sin(2π i /
    period))` as `i32`;
  - `ct::sqrt(x)`: floor square root;
  - `ct::log2(x)`: floor log2 for `x > 0`.
  They run on the host in `f64` and round half away from zero. The list is
  closed; adding one is a reference change.
- **Rejected:** `asm`, `cpu::` built-ins, reads or writes of runtime globals
  and `static`s, `static` locals, pointers and `&`, `str`, calls to functions
  that are not `@comptime`, pins, and the calling-convention attributes
  (`@fastcall`, `@stackcall`, `@preserves`, `@inline`, `@noinline`).
  Recursion is already rejected for every function.
- **Allowed:** reading `const` globals and `const` arrays (including tables
  built by other `@comptime` functions), locals, `if`/`while`/`for`/`do`,
  `break`/`continue`, calls to other `@comptime` functions.

Arithmetic wraps at the operand width, exactly as at runtime, so a
`@comptime` function that uses none of the additions above means the same
thing at compile time and at runtime. The tests depend on that.

### `const` arrays

A `const` global has no storage today. A `const` array gets storage, because
code indexes it at runtime:

- It is emitted in source order with the other globals, like a non-`const`
  array.
- A store into it (assignment, compound assignment, `++`/`--`, an `out:`
  asm destination) is `ty-not-lvalue`. `&T[K]` is allowed and gives a
  pointer, as for other arrays; the compiler does not track writes through it.
- A read with a constant index folds to the element's value.
- A `const` scalar keeps today's behavior: folded, no storage.

`@table` is also allowed on non-`const` arrays, for tables the program later
updates.

### Diagnostics and limits

- New code `ty-comptime`, reported at the call or `@table` site, with the
  inner location as a related span. A failure inside a table entry names the
  index: "division by zero (in 'row_addr(17)', for 'ROWS[17]')".
- A narrowing conversion keeps the low bits, as at runtime. That is not an
  error: write the conversion explicitly.
- A per-evaluation step budget (default 10 million IR operations, counted
  across nested calls) gives `ty-comptime` "evaluation exceeded the step
  budget" instead of hanging the compiler. A `--comptime-steps N` CLI option
  can raise it.
- Use-before-assign, missing-return, and type rules are the existing checks;
  they run on the body before any evaluation.

### Listing

Each table is emitted as `DB`/`DW` rows, 16 bytes per line, under a
`; table ROWS = row_addr(0..239)` comment, so its size stays visible next to
the code. `CompilerMap` records the table, its generator, and its byte range.

## Integration Points

- **Lexer and parser** ([lexer.rs](../../c80/src/lexer.rs),
  [parser.rs](../../c80/src/parser.rs), [ast.rs](../../c80/src/ast.rs)): the
  `@comptime` attribute; `@table(ident)` as an initializer form; `i32` as a
  type keyword; `*`, `/`, `%` parsed everywhere (they are rejected today with
  `parse-unsupported`, which moves to the type checker so it can allow them
  inside `@comptime` bodies). `ct` becomes a built-in namespace like `cpu`.
- **Types** ([types.rs](../../c80/src/types.rs)): `CType::I32`, legal only
  inside `@comptime` bodies.
- **IR** ([ir.rs](../../c80/src/ir.rs)): `IrBinary::Mul`, `Div`, `Mod`, and
  an op for `ct::` calls. Lowering asserts they never reach it.
- **Semantics** ([semantics.rs](../../c80/src/semantics.rs)):
  - Check `@comptime` function bodies before global initializers, since
    initializers call them. Today constant values travel as `Option<u16>`
    bits (`eval_const_expr`, `eval_static_value`); an evaluated call returns
    bits of the declared return type, so that boundary stays `u16` and only
    the interpreter uses `i32`.
  - Resolve a constant-argument call to a `@comptime` function by running
    the interpreter on its typed IR.
  - Expand `@table(f)` into the existing `StaticValue` list for the array.
  - `const` array rules: storage, rejected stores, constant-index folding.
  - The extra rejections listed above.
- **Interpreter** (new module `comptime.rs`): walks a `TypedFunction`'s
  blocks with a value map per vreg and the step budget. It reuses `unary`,
  `binary`, and `cast` from [fold.rs](../../c80/src/fold.rs), extended with
  `Mul`/`Div`/`Mod` and with `i32` values. Keeping wrapping semantics in one
  place is the reason to share them rather than write new ones.
- **Optimization and lowering** ([optimize.rs](../../c80/src/optimize.rs),
  [lower.rs](../../c80/src/lower.rs), [inline.rs](../../c80/src/inline.rs)):
  drop `@comptime` functions from the program before optimization and
  lowering, as a private fully inlined function is dropped today.
- **Listing and map** (`lower.rs`, `CompilerMap`): the table comment and the
  map entry.

## Implementation Order

1. **`*`, `/`, `%` in constant expressions.** Move the rejection from the
   parser to the type checker, allow these operators when both operands are
   constant (`const u16 N = 40 * 25;`), and keep them rejected in runtime
   code. Small, useful on its own, and it adds the fold support the
   interpreter needs. (The existing TODO item "`*` by a compile-time
   constant" is a different, runtime feature and stays separate.)
2. **`const` arrays** with storage, store rejection, and constant-index
   folding, using today's brace-list initializers.
3. **`@comptime` functions with scalar results**: attribute, body rules,
   interpreter, step budget, calls in constant contexts.
4. **`@table`** for scalar elements, with the listing comment and map entry.
5. **`i32` and `ct::` built-ins.**
6. **Struct elements** in `@table`, once the open question below is settled.

Each step updates [info/c80.md](../../info/c80.md) and the tutorial
([info/c80/tutorial.md](../../info/c80/tutorial.md)) for what it adds.

## Validation

- Doc blocks in the reference, both accepted forms and `c80 error=` blocks
  for each rejection; they are compiled by
  [docs.rs](../../c80/tests/docs.rs).
- Interpreter unit tests: wrapping at every width, signed and unsigned
  division and modulo, shifts at and above the width, short-circuit
  operators, loops, nested calls, the step budget, and division by zero with
  the index in the message.
- **Differential test:** for each `@comptime` test function that uses no
  `*`, `/`, `%`, `i32`, or `ct::`, compile the same body as a runtime
  function, run it in the emulator harness for every table index, and compare
  with the table the compiler built.
- `ct::sin`/`cos` against known values at the quarter points and a few
  rounding edge cases.
- A TVC example: a row-address table used by a plotting routine, checked by
  the existing TVC test path.

## Open Questions

- **Struct results.** C80 does not return structs by value. Options: let a
  `@comptime` function, and only that, return a struct built from a brace
  value; or have `@table` take one generator per field. The first is
  simpler to write; the second keeps the "no struct returns" rule universal.
- **Scratch arrays inside `@comptime` bodies** (needed for CRC, Huffman, or
  multi-pass tables). Automatic local arrays are rejected for runtime code
  because of stack cost; that reason does not apply at compile time, so they
  could be allowed there. Deferred until a real program needs them.
- **Comptime parameters on runtime functions** (Zig-style specialization of a
  runtime function on a constant argument). Out of scope; the design should
  not block it.
- **Index type.** `@table` passes a `u16` index. A `u8` index for tables of
  at most 256 entries would avoid conversions in the generator; it could be
  chosen from the parameter's declared type.

## Related Finding (2026-11-28)

Inline `asm` bodies are classified line by line by
[inline_asm.rs](../../c80/src/inline_asm.rs) before rtvc-asm assembles them.
The classifier does not know `REPT`, `MACRO`, or macro calls and treats them
as instructions with no effect. `REPT 3 / add a,a / ENDR` happened to
assemble correctly; `REPT 2 / push hl / ENDR / pop hl` failed with
`cg-internal: assembled line count 4 does not match generated items 5`, and
the stack check never saw the extra `PUSH`. Repetition and macros in inline
asm should either be expanded before classification or rejected with a
located error. This is separate from this plan, but compile-time tables
remove one reason to reach for `REPT` in inline asm.
