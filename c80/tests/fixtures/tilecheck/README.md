# Tile update workload

This original workload initializes eight tiles, adds three to tiles 2–5,
and sums the result. An independent model gives `0, 1, 5, 6, 7, 8, 6, 7`
and checksum 40. It is separate from the quality benchmark.

Run `cargo test -p rtvc-c80 --test tvc tilecheck -- --nocapture` to check
both compiler modes on the bounded flat-bus harness and on a cold TVC boot.
The harness checks the number of tile writes, final values, stack use and
determinism; the machine test checks the final tiles and checksum.
The test reports code size, stack use, and total and per-loop T-states
from the flat-bus execution. Per-loop counts use the compiler's source
mapping and the observed branch outcomes.
