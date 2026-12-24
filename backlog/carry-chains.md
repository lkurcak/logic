[← Backlog](../BACKLOG.md)

# Plot the carry chains

Chain the catalog's own carry blocks, each one's last carry into the next one's CIN, and the
result beats what Logic Atlas plots as "Fewest gates" for CLA2, CLA3 and CLA4. Simulated on every
input assignment from the blocks in `docs/catalog.json` (2026-12-24):

| Entry | Plotted | With every chain |
| --- | --- | --- |
| CLA2 | 10 gates at depth 7, 13 at 4 | **10 at 6** (1+1), 13 at 4 |
| CLA3 | 18 at 6 | **15 at 8** (1+1+1), 18 at 6 |
| CLA4 | 26 at 6 | **20 at 10** (1+1+1+1), **23 at 8** (such as 2+1+1), 26 at 6 |

The constructions of CLA3 (22 gates) and CLA4 (35) stay beaten at depth 6, so they stay off the
frontier, as now.

## Why they're missing

- Only the fewest-calls circuit joins the frontier, and `two_stage_carry`
  (`src/catalog/reuse.rs`) tries chains of two blocks only.
- CLA2 has five inputs, so it goes through the general search instead. That finds two MAJ3 calls,
  then spends its 500,000 pin assignments before it finds the same gates at depth 6. MAJ3 and CLA1
  are the same function at 5 gates, but CLA1 takes CIN through two gates.

## To do

1. Turn `two_stage_carry` into one that tries every split of the width, for CLA2 as well. The
   fewest calls stay the best chain of two.
2. In `plot` (`src/catalog/site.rs`), every chain that nothing beats joins the frontier, by the
   rule the fewest-calls circuit follows now. That's the decision in `CLAUDE.md` ("Logic Atlas
   plots what's known"): reword it to name the chains.
3. While there, `plot` picks the carry entries out by `name.starts_with("CLA")`, to keep the
   construction's own wiring. `purpose` says the same without the name.
4. `fewest_calls_join_the_frontier_unless_beaten` and `tests/carry.test.mjs` hold today's points.
   Regenerate `docs/catalog.json`, and correct the README's paragraph on the fewest-call wiring.
