[← Backlog](../BACKLOG.md)

# Find the fewest calls the search misses

The fewest-calls search (`Search` in `src/catalog/reuse.rs`) stops after 500,000 pin assignments
and falls back to the catalog circuit's own grouping. Four entries end that way, "Fewest calls
found", and all four have a much shorter answer:

| Entry | Shown | Exists |
| --- | --- | --- |
| XOR5 | 9 calls | 2, proven fewest: `XOR` and `XOR4`, at the same 16 gates and depth 9 |
| XNOR5 | 9 calls | 2, proven fewest: `XOR` and `XNOR4`, the same |
| ENCODER4 | 7 calls | 3, proven fewest: `OR`, `OR3` and `MUX2`, 9 gates at depth 5 |
| MUX4 | 11 calls | 3: three `MUX2`, 12 gates at depth 6 |

The README says the search prefers fewer gates, then lower depth. When the work runs out during
that tie-break, the result still reads "Proven fewest calls" and nothing says a better tie may
exist. CLA2 is one: two calls at depth 7, where depth 6 exists.

## What was tried

In a scratch copy, in a release build on a busy home-server (2026-12-24):

- **A larger limit alone.** CLA2 needs up to 1 million assignments, XOR5 and XNOR5 up to 2, and
  ENCODER4 up to 4 (about 3 s). MUX4 still shows 11 calls after 100 million (41 s).
- **Less waste.** The search tries all 24 pin orders of AND4, though they're the same call. Two
  rules together find XOR5, XNOR5 and CLA2 at depth 6 within today's 500,000:
  - skip a pin order when swapping pins that keep the block's truth tables and each pin's delay
    gives an earlier one (`input_symmetries` has the first half);
  - skip a call that leaves more unused inputs and unused calls than the calls after it have
    pins for.
- With both rules ENCODER4 is still missed at 500,000 and found at 4 million. MUX4 is still
  missed at 4 million.

## To do

1. Add the two rules, and raise the limit as far as the export's time allows (4.7 s before).
2. MUX4 needs another way in: let a construction name a wiring in calls (`mux4` as three `MUX2`)
   that the search starts from instead of the grouping. It reads "found" until it's proven.
3. Say when the tie-break ran out, in the export and on the site, or let the README claim less.
4. Regenerate `docs/catalog.json`, and correct the README's limit in its two places.

This makes the backlog's item on XOR5's and XNOR5's wiring unneeded: it gets them to 3 calls.
