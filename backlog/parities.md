[← Backlog](../BACKLOG.md)

# Plot the shallower parities and full adder

Five entries have a shallower circuit than the one Logic Atlas plots. `small::find`
(`src/search/small.rs`) found the three small ones, simulated since by a script that shares no
code with the repo (2026-12-27):

| Entry | Plotted | Exists |
| --- | --- | --- |
| XOR3, XNOR3 | 8 gates at depth 6 | **8 at 5**, proven the whole frontier |
| FULL-ADDER | 9 at 6 | 9 at 6 and **10 at 5**, proven the whole frontier |
| XOR5, XNOR5 | 16 at 9 | **16 at 8**: the three-input parity, then XOR with the other two's |

The wirings, with `g1 = NOR(A, B)`, `g2 = NAND(A, B)`, `g3 = NOR(C, g1)` and `g4 = NAND(C, g1)` in
all three:

- XOR3: `g5 = NAND(g2, g4)`, `g6 = NAND(g2, g3)`, `g7 = NAND(C, g5)`, `Y = NAND(g6, g7)`.
- XNOR3: `g5 = NOR(g2, g3)`, `g6 = NAND(g2, g3)`, `g7 = NAND(g4, g6)`, `Y = NOR(g5, g7)`.
- FULL-ADDER, with CIN as C: `g5 = NAND(C, g4)`, `g6 = NAND(g2, g4)`, `g7 = NAND(g2, g3)`,
  `g8 = NAND(C, g6)`, `COUT = NAND(g2, g5)`, `SUM = NAND(g7, g8)`.

## The proofs

- **Fewer gates.** `small::find` rules out 7 gates for the parities in under half a second and 8
  for the full adder in 1.5 s (release builds), at any depth. `find_bounded` rules out the same 7.
- **The full adder's 9 gates at depth 5** are ruled out in about 15 s.
- **Depth 4.** `small_frontier` (`src/catalog/site.rs`) can't rule it out: it tries every gate count
  up to 15 for a parity and 30 for the adder, and hadn't finished after 100 s. Listing the functions a circuit
  reaches by each depth does it at once: at depth 4 that's 254 of the 256 of three inputs, all but
  the two parities. The backlog's item on AND5 and OR5 wants the same list.

## What was tried

In a scratch copy, with the list asked before each depth, XOR3 and XNOR3 as `SmallExact` and
`parity_tree` using them for three inputs:

- The two are certified, with complete frontiers, and XOR5 and XNOR5 get depth 8.
- XOR4 and XNOR4 keep 12 gates at depth 6, but lose their two-call description: it relied on the old
  XOR3's first pin, 3 gates from the output (its pins are 3, 6 and 6 from it, the new one's 5, 5
  and 4). With `Builder::xor` wired like the XOR2 block (the backlog's item on XOR5's 9 calls), XOR4
  gets three calls, and so does XOR5.
- The export goes from 4.6 s to 10. The full adder adds about 15 s each time it's built, and the
  export builds every entry twice: in `ReuseCatalog::new` and again in `plot`.
- In a debug build, `descriptions_expand_within_budget_and_match_all_outputs` was still running
  after a minute. In a release build all the tests take 4 s. That test then fails, as it holds
  XOR3 to two calls: within 8 gates and depth 5 the search finds 8.

## To do

1. Add the list to `src/search/small.rs`, and ask it first at each depth, in `Component::build` and
   in `small_frontier`.
2. The parities: the new wirings as `SmallExact`, used by `parity_tree` too, with the XOR wired like
   its block. An optimized test profile (`[profile.test] opt-level = 3`) keeps the tests to
   seconds.
3. The full adder, `SmallExact` with the 10-gate wiring as `faster`. Build each entry once: `plot`
   takes the circuit `ReuseCatalog` holds, and the tests share one catalog. `small_frontier` needs
   no search at `faster`'s own gate count, only below it.
4. Extend `decoders_have_complete_certified_frontiers` with the three, and regenerate
   `docs/catalog.json`.

The numbers for XOR5 and XNOR5 in [Find the fewest calls the search misses](fewest-calls.md) are
from before this.
