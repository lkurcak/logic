[← Backlog](../BACKLOG.md)

# Certify what the small search can

`src/search/small.rs` searches circuits of up to four inputs and any number of outputs
exhaustively. It certifies DECODER2, DECODER2-EN and CLA1. It could certify more.

## MAJ3

MAJ3 reads "Known points". For depth 3, `frontier` (`src/catalog/site.rs`) asks the general
search, `find_bounded`, which spends its 15 million candidate gates without an answer. CLA1 is
the same function, the majority of CIN, A0 and B0, and the small search certifies it at 5 gates
and depth 4. A circuit of depth 3 has at most 7 gates that reach its output, and `small::find`
rules out all of them in 20 ms.

Where `find_bounded` runs out of work for an `Exact` entry of four inputs or fewer, ask
`small::find` instead, with a cap of `(1 << depth) - 1` gates. MAJ3 is the only such entry now.
Keep MAJ3 `Exact`: its Distinct wirings come from `find_ties`.

## Four constructions

As `SmallExact` recipes, four constructions certify in at most 21 ms each (a release build,
2026-12-20):

| Entry | Now | Certified frontier |
| --- | --- | --- |
| DEMUX2 | 3 gates at depth 3 (its fewest calls), and 4 at depth 2 | the same, proven |
| CMP1 | 4 gates, depth 3 | the same, proven |
| HALF-ADDER | 4 gates, depth 3 | the same, proven |
| ENCODER4 | 7 gates, depth 3 | the same, proven |

FULL-ADDER didn't finish in 15 minutes. That wasn't for its gates, as 8 are ruled out in 1.5 s:
the search can't rule out depth 4. [Plot the shallower parities and full adder](parities.md) has
the way around it.

With the four certified, one test fails: `equal_call_counts_prefer_fewer_primitive_gates`
(`src/catalog/reuse.rs`) relies on DEMUX2's 4-gate construction, and DEMUX2 now starts at
3 gates. Have it build that construction directly (`component.construct(demux2)`). Extend
`decoders_have_complete_certified_frontiers` with the four, and regenerate
`docs/catalog.json`.
