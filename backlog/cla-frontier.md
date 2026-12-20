[← Backlog](../BACKLOG.md)

# Should the carry lookaheads' frontier plot the two-call circuits that beat the constructions?

Logic Atlas plots each entry's primitive frontier, gates against depth, and apart from it a
diamond: the circuit with the fewest component calls. For three carry lookaheads, the diamond
holds a circuit the frontier lacks (`docs/catalog.json` as of 2026-12-20):

| Entry | Frontier: the construction | Fewest calls, expanded |
| --- | --- | --- |
| CLA2 | 13 gates, depth 4 | 10 gates, depth 7 (two MAJ3s) |
| CLA3 | 22 gates, depth 6 | 18 gates, depth 6 (CLA2, then CLA1) |
| CLA4 | 35 gates, depth 6 | 26 gates, depth 6 (two CLA2s) |

CLA3's and CLA4's two-call circuits have fewer gates at the same depth. Yet the site labels each
construction "Fewest gates", and the README's table lists the constructions. CLA2's is a second
point its frontier lacks.

What the constructions have that the plot can't show: CIN reaches every carry through two gates.
Through the two calls, CIN takes four gates to the high block's carries (CLA3's C3, CLA4's C3
and C4), and seven to CLA2's C2. `tests/carry.test.mjs` checks the constructions' two gates.

DEMUX2 had the same problem: its fewest-calls circuit has 3 gates at depth 3, against its 4
gates at depth 2. Certifying it, an item under Later, puts both points on its frontier, so it
doesn't wait on this.

## Options

Choose one.

1. **Plot what's known.** The fewest-calls circuit joins the frontier wherever nothing there
   beats it. CLA2 gains a point. CLA3 and CLA4 plot the two-call circuits in place of the
   constructions, which stay in the command line and the README.
2. **Plot what's known, keep the constructions.** As 1, but a beaten construction stays on the
   plot as a marker of its own, off the frontier line, named for what it's for: carry-in through
   two gates.
3. **Rename only.** The plot stays as it is. Where nothing proves the first point, it's called
   "Construction" rather than "Fewest gates", and the README says the diamond can beat it.

## Pick

2: carry-in through two gates is what CLA3 and CLA4 were published for. The plot stops calling
a circuit with more gates at the same depth the fewest.
