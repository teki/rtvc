# C80 correctness and Z80 code generation — Terra execution plan

**Status** — Ready for assignment, 2026-12-16. No implementation increments completed.
This is a follow-up to [H0–H6](c80-hardening.md), not a restart of that work.
The intended implementer is Terra. Reading this plan does not start a task,
change models or authorize delegation or Git operations.

## Assignment

When assigned the whole plan, work through R0–R8 in order. For a narrower
assignment, do the requested increments and verify their prerequisites.
Follow [AGENTS.md](../../AGENTS.md) and the [development skill](../skills/development/SKILL.md).
Preserve unrelated work. Do not stage, commit or push without explicit permission.

Read the [language reference](../../info/c80.md), the current-status section
of the [design](c80-compiler.md), the [hardening results](c80-hardening-progress.md)
and the [backlog](../../TODO.md). Where older designs differ, use the current
documented language and ABI. Report genuine conflicts with a minimal example.
Resolve ordinary implementation choices independently.

The user wants an alternative to macro assembly. A successful compiler
preserves observable behavior, makes costs predictable and visible, and
produces ordinary Z80 with source provenance. The existing user yardstick
is parity on tiny leaves and roughly 1.3× hand-written Z80 on loops.
Measure both bytes and T-states per routine. The first objective here is
to stop generating wrong results. The second is to close the largest
measured gaps without making other routines worse.

**Outside scope** — New syntax, multiplication operators, compile-time
functions or tables, changing the ABI, changing ROM or CPU behavior, new
interrupt support, IDE integration, and replacing the compiler backend.
The multiplication fixture is an existing shift-and-add program.

## Working method and evidence

At R0 create a sibling progress document named `c80-correctness-codegen-progress.md`
and link it from the [plan index](README.md). Keep historical H0–H6 records
intact. For each increment record status, changed files, reproducer and
observed result before the fix, commands and test counts, after-result,
remaining risks and next step. Include the Git revision and working-tree
differences relevant to comparisons. Keep transient dumps outside the tree.

- Add a focused failing test before each fix. Verify that it fails for the
  intended reason. Keep each increment buildable, with its tests and docs.
  No ignored regressions, new conformance gaps or relaxed budgets.
- Exercise both optimization modes. They share semantic analysis and lowering,
  so agreement alone cannot establish correctness. Check an independent
  expected value, diagnostic, effect trace or assembly reference.
- When source is invalid, require a located diagnostic and no program or
  generated code. A panic, a backend error or a timeout fails the test.
- Preserve register pins, strict `@fastcall`, `@preserves`, stack bounds,
  spill reports, inline origins and listing byte coverage. Keep observable
  accesses in source order, including repeated reads and writes. Track
  compiler-private traffic separately.
- Run focused checks after edits and the gates below at each boundary.
  Record pre-existing failures separately. Do not attribute a different
  failure to the baseline merely because the same test failed. If blocked,
  document the evidence, continue independent work within the assignment
  and leave dependent steps open.

## R0 — Establish the baseline

Run the full validation commands below before edits. Save the quality table
and generated listings. Check the current fixture inputs and reference
assembly in [quality_tests.rs](../../c80/src/quality_tests.rs).
The review observed 258 passing tests and two failing Pong tests. Recheck
on the current tree. These numbers are evidence, not a required test count.

| Fixture | C80 bytes | ASM bytes | C80 T | ASM T | T ratio |
| --- | ---: | ---: | ---: | ---: | ---: |
| count | 14 | 8 | 1595 | 994 | 1.60 |
| walk | 16 | 8 | 1564 | 960 | 1.63 |
| fill | 14 | 8 | 2601 | 1689 | 1.54 |
| put_row | 34 | 23 | 302 | 202 | 1.50 |
| fill_rows h=24 | 45 | 34 | 3829 | 2723 | 1.41 |
| step | 49 | 44 | 573 | 512 | 1.12 |
| sum | 35 | 30 | 1464 | 1384 | 1.06 |
| bubble sort | 159 | 27 | 8616 | 1340 | 6.43 |
| shift-add multiply | 80 | 21 | 9178 | 2560 | 3.59 |

Capture every row, including those omitted above. The current `measure`
uses function size and **sums** T-states across the fixed runs. It is
neither a worst-case bound nor a per-call average. Keep the original
inputs and references unchanged. Put additional correctness cases in
separate tests to preserve comparability. Report the Pong row in absolute
units because it has no hand-written reference.

**Exit** — Reproducible baseline, known failures characterized, listings
available for comparison. If measurements differ, explain and use the
verified current baseline for deltas.

## R1 — Make the machine test observe interrupt recovery

In [tvc.rs](../../c80/tests/tvc.rs) the final Pong check samples IFF1
once after ten frames. In both modes the review saw PC=F22BH and IFF1=0.
After 47 instructions EI at 0B47H re-enabled interrupts. The CPU later
entered 0038H and re-enabled interrupts again. A frame boundary can fall
inside the handler.

1. Reproduce with a bounded instruction trace. Reuse the self-check test's
   interrupt detection and the existing frame clock budget. Keep the game,
   score, screen, restored vector and completion assertions.
2. Replace the single sample with a bounded observation after restoration.
   Observe interrupts enabled, a subsequent accepted frame interrupt, and
   re-enabling after service. Allow an initial in-progress handler. Use a
   small number of emulated frames, with a step bound as a backstop.
   Do not hard-code review PCs, assume a host delay or force IFF1.
3. On timeout report mode, PC, IFF1, elapsed cycles, vector and last
   observed transition. Demonstrate that a permanently disabled trace fails
   and entry during an active handler succeeds, using a helper test or
   a temporary negative control.

**Exit** — Run the TVC integration suite twice, including both self-checks
and both Pong variants. No emulator changes. Establish a green full suite
before judging compiler changes.

## R2 — Evaluate indexed expressions left to right

[semantics.rs](../../c80/src/semantics.rs) currently checks the index
before the base in `check_index_addr`. Both modes executed this program
with A=11. The required result is 22.

```c80
u8 a[2] = {11, 22};
u8 i;
@noinline ptr<u8> base() { i = 1; return &a[0]; }
@noinline u8 index() { return i; }
u8 f() { i = 0; return base()[index()]; }
```

1. Add an executed regression in [conformance_tests.rs](../../c80/src/conformance_tests.rs)
   or [codegen_tests.rs](../../c80/src/codegen_tests.rs). Assert the ordered
   effects on i (write 0, write 1, read 1) followed by reading a[1].
   Repeat with inline helpers. Use [harness.rs](../../c80/src/harness.rs)
   and filter the trace by resolved source addresses.
2. Separate binding and type discovery from emission where needed. Resolve
   the base once, then evaluate the index once, then widen, scale and form
   the address. Reuse that address through a read-modify-write. Preserve
   string prefix handling, immutability, qualified globals and field offsets.
3. Test reads, address-of, simple stores, compound stores and postfix updates.
   For a compound store with three effectful calls require base, index,
   old-value read, RHS, store, each exactly once. Include a word element,
   a pointer changed by the index expression and a local shadowing a global.

**Exit** — Correct independent results and traces in both modes. The compiler
keeps the computed base live across a clobbering index call. Inspect any
new spill or changed golden listing.

## R3 — Track definite assignment on control-flow edges

Reproduce both failures in [semantics_tests.rs](../../c80/src/semantics_tests.rs).
The review saw both compile to a path returning an uninitialized B register.

```c80
u8 shorty(bool b) { u8 x; b && ((x = 7) == 7); return x; }
u8 early(bool b) { u8 x; do { if (b) break; x = 7; } while (false); return x; }
```

- Inspect `FnCtx.assigned`, `LoopCtx`, `check_branch`, `check_short_circuit`,
  `check_if` and all loop builders. Model the set of assigned local IDs on
  each reachable outgoing edge. Intersect reachable predecessors at a join.
  Exclude terminated paths. Never let checking a conditional RHS mutate
  the skipped path. Preserve assignments made by the left operand.
- For conditions carry separate true and false sets. Swap them for `!`.
  In `&&` feed only true into the RHS and merge false exits. Reverse for
  `||`. For a materialized boolean intersect both final exits.
- Collect break and continue sets on the innermost loop. Merge continues
  at the correct target (test or for-update), and breaks with normal exits.
  While/for must account for zero trips. Do-while enters the body first.
  Use a fixed point if analyzing the completed CFG. Avoid duplicate
  diagnostics during iteration. Account for parameters, shadowing, scope
  exit and explicit asm outputs. Do not silently initialize a local.

| Test family | Must reject | Must accept |
| --- | --- | --- |
| Short circuit | assignment only on skipped RHS of either operator, then unconditional read | read inside a branch where RHS assignment is guaranteed |
| Branches | one reaching arm omits the assignment | every reaching arm assigns or the other arm returns |
| Loops | break bypasses assignment, continue bypasses assignment read by test/update, zero-trip body only | assignment before every break and normal exit, unconditional first do-body assignment |
| Nested control | inner break mistaken for outer assignment, shadow-only assignment | outer assignment survives inner scope, valid asm output before use |

**Exit** — One located `ty-use-before-assign` per affected local and
function, at the first offending read. Positive controls execute correctly.
Include nested `!`, `&&`, `||`, return and loop cases in both modes.

## R4 — Enforce constant expressions and bounds consistently

In [semantics.rs](../../c80/src/semantics.rs) compare local declarations,
`check_name`, `eval_const_expr`, `const_index_i32`, `check_index_addr`
and static address resolution. The syntax-only index helper misses typed
constants. Separately, a value with known bits can still have side effects.
The review observed `u8 g; u8 a = (g = 7);` emit g=0 and a=7.

1. Establish a single typed rule for a permitted compile-time expression.
   Reuse existing width, wrap, shift and cast semantics. Distinguish pure
   constants from values known after a store. Keep link-time relocations
   separate. Reject side-effecting initializers without dropping effects
   silently. Preserve the existing restrictions on static addresses.
2. Require local const initializers to be compile-time values. Bind the
   typed bits in lexical scope and use them without a local home, spill or
   runtime initialization. Diagnose missing initializers, self-reference,
   runtime parameters, calls, mutable reads and attempted writes. Honor
   earlier constants and shadowing. Keep taking a constant's address invalid.
3. For known-length arrays and strings, use the typed constant value before
   address scaling. Interpret signed negatives correctly. Check reads,
   writes and address-of, including struct fields and qualified names.
   Keep variable indexing and raw pointer indexing free of runtime checks.
   Do not evaluate an expression twice or fold away side effects.

**Regression cases** — For `u8 a[2];` reject `a[1+1]`, `a[u8(2)]`,
`a[-1]` and `a[n]` for global or local const n=2 with `ty-literal-range`.
Accept 0, the last element, a typed wrapping expression yielding 0 and a
variable index. Reject `u8 f(u8 x) { const u8 k = x; return k; }` with
a located type diagnostic. Accept a chain of local constants and verify
its final value and lack of storage even without optimization. Cover the
static assignment example, a legal address initializer and a string bound.

**Exit** — Semantic, execution, project, examples and documentation tests
pass. Update the [reference](../../info/c80.md) with tested examples.
Run the full suite. Record a separate post-correctness quality baseline
before R5. Explain any changed code instead of masking it with a budget edit.

## R5 — Lower word conditions without unnecessary temporaries

Start with `emit_compare_flags`, `lower_compare_branch`, `lower_binary16`
and operand consumption in [lower.rs](../../c80/src/lower.rs). Inspect
[Z80 operations](../../c80/src/z80.rs), [liveness](../../c80/src/liveness.rs)
and [peepholes](../../c80/src/optimize.rs) before adding instructions.

- The multiply listing builds a 16-bit masked value, spills BC, loads
  zero into BC, clears carry and subtracts. The loop test also spills DE
  for a zero pair. Capture these sequences and their live operands.
- For equality or inequality against zero, test both bytes with a load
  and OR when legal. For a one-bit mask used only as a zero/nonzero
  condition, test the selected byte directly with BIT or AND. Handle
  reversed equality operands. Keep the general path when the masked
  value has further uses. Do not substitute a zero test for ordered
  comparisons or claim equivalent flags beyond those proved live.
- Preserve A and live flags when needed. Evaluate memory operands fully
  and once, even for a high-byte mask. Avoid introducing a new spill
  merely to force a pattern. Carry all contributing spans into fused
  operations and update operation effects and timing if needed.

**Exit** — Test values 0, 1, 00FFH, 0100H, 8000H and FFFFH, both byte
halves, signed equality, live inputs, pinned registers, condition vs
materialized boolean, and reversed comparisons. Verify the simple
register-only branch no longer needs a zero pair or spill. Show an
improvement on multiply and no quality regression elsewhere.

## R6 — Keep hot loop values in registers

Work in small separable changes. Inspect `weighted_homes_by`,
`local_live_after`, `plan_homes`, `spill_or_swap`, `free_rr_or_spill`
and `restore_homes` in [lower.rs](../../c80/src/lower.rs).

1. Annotate the multiply and sort loop listings with local homes, live
   values, pair conflicts, save/restore sites and reasons. Count static
   slot bytes, pushes/pops and dynamic spill traffic per fixed run. Reuse
   existing reports and traces. Separate setup from repeated costs.
2. Prefer compatible homes for loop-carried values. On multiply, try
   keeping the accumulator in HL for ADD HL,rr and shifted values in the
   other pairs. Consider move costs at entry and return. On sort, keep
   active counters away from pairs needed for address formation. Respect
   byte/pair overlap and pinned or reserved registers.
3. Prefer reuse of dead operands, then cheap moves, then eviction with
   low expected reload cost. Keep choices deterministic and bounded.
   Reconcile homes on every back edge, continue, break and call. Retain
   a valid conservative lowering when a cheaper placement cannot be proven.
   Do not introduce recursion, new stack frames or unreported scratch space.

**Exit** — Demonstrate fewer repeated spill operations on at least one
hot loop and reduced T-states without increased bytes on that row. Test
zero/one/many trips, nested loops, a clobbering call, inline asm, pins,
strict fastcall rejection, live values after the loop and preserved
registers. Include a renamed or structurally varied example to rule out
fixture-specific behavior. Check compilation latency and determinism.

## R7 — Reduce repeated address work in counted loops

The sort fixture rebuilds the base and widens j for each a[j] and a[j+1].
Its reference walks HL and still performs the extra source reads on a
swap. The walk fixture also maintains two counters with equivalent updates.

1. First improve one address operation at a time. Reuse a live computed
   address or adjust it by a known small displacement when cheaper.
   Track the address independently of the memory value. Never replace
   two source reads with one. Test aliases and intervening writes.
2. Then consider a narrow induction-variable transformation for fixed
   bases, known element widths and an invariant stride. Prove initialization,
   update on every path, trip guard, wrap behavior and exit values. A
   wrapping byte index widened to a word can differ from an incrementing
   pointer. Require a range proof or retain ordinary lowering. Reject
   candidates with unproven mutation, escaping counters, unsafe calls or
   incompatible control flow. Preserve zero trips and nested loop resets.
3. Check existing loop rotation and DJNZ rules before adding a new loop
   shape. Account for B, flag liveness and the zero-to-256 behavior.
   Remove duplicate counters only if all uses and live-out values agree.

**Exit** — Reduce sort address setup and measured cost. Test sorted,
reverse, equal and mixed inputs, byte and word strides, boundary wrap,
zero/one trips, early exits and a deliberately ineligible loop. Verify
ordered access addresses and values as well as final memory. Exercise
count, walk, fill and the existing application fixtures. Show before/after
assembly for one repeated address and one conservative fallback.

## Measurement and validation gates

For R5–R7 compare every row against both R4 and the previous accepted
increment. No increase in bytes or T-states on any original row. Keep
the references, input sets, optimization modes and effect checks intact.
Tighten individual `BUDGET` entries to measured improvements only after
reviewing the listing and verifying correctness. Never tune by fixture
name or change a program to make its numbers look better.

The 1.3× target is a design goal. For example, at the current reference
costs it means at most 1742 T for sort and 3328 T for multiply across
the fixed runs. Report the actual remaining gap in **both** dimensions.
If a proposed optimization loses on another row, refine its eligibility
or retain the old lowering there. If an increment cannot meet its exit
criteria, record the measured tradeoff and leave it open. Do not label
a passing regression budget as meeting the design goal.

Run from the repository root. Use focused test filters during development,
checking that each filter runs the intended tests.

```sh
cargo test -p rtvc-c80 --lib
cargo test -p rtvc-c80 --test tvc
cargo test -p rtvc-c80 --test examples
cargo test -p rtvc-c80 --test docs
C80_QUALITY_LISTINGS=1 cargo test -p rtvc-c80 --lib quality_table -- --nocapture
```

At R0, R1, R4, each backend increment and final handoff run the full gate.
At R2 and R3 run at least the library, examples, TVC and docs checks.

```sh
cargo fmt -p rtvc-c80 -- --check
cargo test -p rtvc-c80
cargo test --bin rtvc-tocas --no-default-features --features cli-tools
git diff --check
git status --short
```

Inspect golden differences before any regeneration. Use the
[documented update command](../skills/development/SKILL.md) only for
understood changes, then retest with regeneration off. Preserve timing
assertions unless the changed timing is independently verified. Update
the development skill if adding tests or changing the workflow.

## R8 — Independent workload and handoff

Select an existing independent C80 program if one is available locally
and suitable for testing. Otherwise write a small original TVC workload
outside the benchmark set, for example a tile-map update with a moving
cursor, dirty cells and a frame checksum. Define expected memory and
checksum from a simple independent model before inspecting the assembly.
Do not describe a new compiler fixture as external adoption.

Run both modes with a bounded harness and, for the TVC workload, through
the existing [machine test support](../../c80/tests/support/mod.rs).
Check final memory, stack use, observable writes and deterministic
results. Record code size, cycles for a fixed update sequence and the
costliest remaining loop. Keep this workload separate from the original
quality totals. Include its source and repeatable validation in the tree.

Update the [reference](../../info/c80.md), [tutorial](../../info/c80/tutorial.md)
where affected, test documentation, progress and [backlog](../../TODO.md).
Include the new plan and progress links in the documentation link checks
in [docs.rs](../../c80/tests/docs.rs). Run the full gate. Hand back a
summary of fixed reproducers, remaining failures, all before/after rows,
target gaps, workload evidence and any unresolved decisions. Mark only
verified items complete.
