# Backlog

## Now

## Later

- [Plot the shallower parities and full adder](backlog/parities.md): 8 gates make XOR3 and XNOR3 at
  depth 5, not 6, which takes XOR5 and XNOR5 from depth 9 to 8, and 10 make FULL-ADDER at depth 5.
  XOR3, XNOR3 and FULL-ADDER can all be certified.
- [Plot the carry chains](backlog/carry-chains.md): the site calls 18 gates CLA3's "Fewest gates",
  though three CLA1 calls make 15. CLA4 has 20 for its 26, and CLA2 its 10 at depth 6, not 7.
- Certify AND5 and OR5, which read "Known points": listing every function a circuit reaches by
  depth 3 takes 20 ms and has neither, nor MAJ3. Ask that in `frontier` (`src/catalog/site.rs`)
  before `find_bounded`, which gives up on all three after 15 million candidates.
- [Find the fewest calls the search misses](backlog/fewest-calls.md): MUX4 shows 11 calls where 3
  do, ENCODER4 7 for 3, XOR5 and XNOR5 9 for 2.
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
- Light: `docs/app.js` falls back to a component's `name` where its `label` is missing, in
  `componentHref`, `setComponent`, `renderCatalog` and twice in `calledComponent`. `export` writes
  every label, and every call is found by it: drop the fallbacks.

## Done

- A review of logic, which left two findings under Later.
- Every pull request runs forge's shared Rust CI (fmt, clippy, the tests) and has its title checked.
  For clippy to pass, `src/catalog/reuse.rs` has its tests last and its `use` first; `site::export`
  no longer sorts, and writes the same catalog.
- A review of logic, which left four findings under Later.
- Logic Atlas plots the fewest-calls circuit on the frontier wherever nothing beats it, and keeps
  a beaten construction as a marker of its own: CLA3's and CLA4's, for carry-in through two gates.
- A review of logic, which left four findings under Later and a decision for the owner under Now.
