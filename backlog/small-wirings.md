[← Backlog](../BACKLOG.md)

# Distinct wirings for the entries the small search certifies

The README says: "Certified frontier points offer a **Distinct wirings** picker when multiple
primitive circuits achieve the same gate count and depth." The picker's wirings come from
`find_ties` (`src/search.rs`), which searches a single output, and `point_variant`
(`src/catalog/site.rs`) asks it only for `Exact` entries. The `SmallExact` ones get none:

- DECODER2 has at least two wirings at 5 gates and depth 2. Y3 can be `NOR(Y0, NAND(A0, A1))`,
  as published, or `NOT(NAND(A0, A1))`.
- DECODER2-EN gets none at either of its points.
- CLA1 has one output and is MAJ3 by another name. MAJ3 lists five wirings, CLA1 none.

The entries in [Certify what the small search can](certify-small.md) would join them.

## To do

- For a certified point with one output, ask `find_ties` whatever the recipe. That covers CLA1.
- For several outputs, have `small::find` enumerate the wirings at a gate count and depth, under
  a work limit as `find_ties` has. Group them as the picker does: by input permutations that
  keep every output's truth table (`input_symmetries` does it for one), with one key over all
  the outputs.
- If the second is more than it's worth, the README says the picker is for single-output
  entries.
