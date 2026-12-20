# Backlog

## Now

## Later

- [Certify what the small search can](backlog/certify-small.md): MAJ3 reads "Known points"
  though CLA1, the same majority, is certified at 5 gates and depth 4. DEMUX2, CMP1, HALF-ADDER
  and ENCODER4 certify in milliseconds, DEMUX2's 3-gate point with them.
- Light: XOR5 and XNOR5 show 9 calls, though `XOR3(XOR(A, B), C, XOR(D, E))` makes 3 at the
  same 16 gates and depth 9. `Builder::xor` (four NANDs) isn't wired like the XOR2 block (NAND,
  NOR, NOT, NOR), so grouping misses it. Wired like the block, it changes only those two entries.
- [Check every circuit the site shows](backlog/site-tests.md): only the carry lookaheads' are
  simulated (`tests/carry.test.mjs`, against its own copy of `play`). Nothing says how to run
  the JS tests, and nothing checks that `docs/catalog.json` is what `logic export` writes.
- [Distinct wirings for the entries the small search certifies](backlog/small-wirings.md): the
  README offers the picker at every certified point, but DECODER2, DECODER2-EN and CLA1 get none.

## Done

- Logic Atlas plots the fewest-calls circuit on the frontier wherever nothing beats it, and keeps
  a beaten construction as a marker of its own: CLA3's and CLA4's, for carry-in through two gates.
- A review of logic, which left four findings under Later and a decision for the owner under Now.
