# Logic circuit catalog

Look up combinational circuits built from two-input NAND and NOR gates and one-input NOT gates.

```sh
cargo run --release -- list
cargo run --release -- OR5 MUX2 FULL-ADDER
cargo run --release -- --reuse OR5 NAND5
cargo run --release -- CLA1 CLA2 CLA3 CLA4
cargo run --release -- all
```

Lookups are case-insensitive. Binary gates use bare names such as `OR` and `XOR`, with `OR2` and `XOR2` accepted as aliases. Larger gates keep their arity suffix, as in `OR3`. Running without arguments prints OR3, OR4, and OR5.

Each entry shows the input pins, gate connections, output pins, gate count, and maximum input-to-output depth. An **optimal** entry minimizes gate count first, then depth, as established by exhaustive search. A **construction** entry provides working wiring with unverified optimality. Multi-output entries report the total gate count across all outputs, counting shared gates once.

`CLA1` through `CLA4` compute carries for two unsigned operands and an active-high `CIN`. Bit 0 is the least significant bit. `Ck` is the carry out of the lowest `k` bits, so `Cn` is the final carry for width `n`. `CLA1.C1` matches `FULL-ADDER.COUT` for the same operand bits and carry-in.

| Component | Inputs | Outputs | Gates | Depth |
| --- | --- | --- | ---: | ---: |
| `CLA1` | `CIN`, `A0`, `B0` | `C1` | 5 | 4 |
| `CLA2` | `CIN`, `A0`, `B0`, `A1`, `B1` | `C1`, `C2` | 13 | 4 |
| `CLA3` | `CIN`, `A0`, `B0`, `A1`, `B1`, `A2`, `B2` | `C1`, `C2`, `C3` | 22 | 6 |
| `CLA4` | `CIN`, `A0`, `B0`, `A1`, `B1`, `A2`, `B2`, `A3`, `B3` | `C1`, `C2`, `C3`, `C4` | 35 | 6 |

Each bit generates a carry when `Ai AND Bi` is high and can propagate a carry when `Ai OR Bi` is high. The generate and propagate signals for the lowest `k` bits give `Ck = G OR (P AND CIN)`. In the listed constructions, `CIN` reaches every carry through two gates. The catalog certifies the `CLA1` frontier. `CLA2` reaches the minimum depth of four required by `C1`. The optimal gate counts for `CLA2` through `CLA4` remain open.

The fewest-call wiring for `CLA3` uses `CLA2` followed by `CLA1` at 18 gates. `CLA4` uses two `CLA2` blocks at 26 gates. Both have depth six, so they beat the constructions on gates. The low block's final carry feeds the high block's `CIN`, which then takes four gates to the high block's carries. The final carry depends on every primary input, and no eligible block has enough input pins to compute it in one call. [MIT 6.004 carry-lookahead equations](https://ocw.mit.edu/courses/6-004-computation-structures-spring-2009/aa4f35432eb0ff79aa53822063af62e7_MIT6_004s09_lab_project.pdf#page=6)

With `--reuse`, the catalog minimizes the number of component calls, counting primitive gates as calls too. It tries equivalent wirings in increasing call count, reusing signals across calls where helpful. The expanded circuit must match all outputs and stay within the catalog entry's primitive gate count and depth. The entry under lookup is excluded from reuse to avoid a call to itself.

Within a family, a reusable block must have fewer inputs and cost at most as many primitive gates as the target. Across families, the block must use strictly fewer primitive gates and may have more inputs. The exporter finds primitive implementations first, then searches for reusable descriptions in increasing gate count and arity. Every dependency descends in this order or ends at NAND2, NOR2, or NOT. Given the same call count, the search prefers fewer expanded gates, then lower depth.

**Minimum** means every smaller call count was ruled out using the catalog's fixed block implementations. **Best found** reports the result when the search reaches its limit of 500,000 pin assignments. For entries with more than six inputs, reuse groups matching portions of the construction into existing blocks and also tries two-stage splits for carry lookahead. Each call uses logically distinct signals for its input pins, so padding a gate with repeated arguments never counts as reuse. A signal can feed any number of separate calls. Look up a block without `--reuse` to see its primitive implementation.

Run `cargo test` to simulate every catalog entry over all input assignments.

## Website

[Logic Atlas](https://lkurcak.github.io/logic/) plots the known primitive gate-count/depth frontier. Select a point to inspect its circuit, switch between component calls and primitive gates, or toggle the inputs to simulate it. In the Components view, select a reusable block to open its catalog entry. The diamond marks the fewest-calls result from a separate search without a gate or depth cap. Where no frontier point has as few gates at as little depth, that circuit joins the frontier. A construction it beats stays on the plot as a square, off the frontier line, named for what it's for: `CLA3` and `CLA4` keep their constructions as "Carry-in through two gates".

Certified frontier points offer a **Distinct wirings** picker when multiple primitive circuits achieve the same gate count and depth. The picker groups wirings that differ only by a permutation of inputs that preserves the target truth table. Swapping the two pins of a NAND or NOR, reordering independent gates, and spelling NOT as a tied-input NAND or NOR also count as the same wiring. The picker marks partial results if enumeration reaches its work limit.

Complete frontier labels indicate that every shallower depth was resolved. The exporter searches at most eight primitive gates and 15 million candidate gates per depth for smaller-depth points. Entries supplied as constructions have partial coverage. The fewest-calls search reports whether it proved its result with the catalog's fixed blocks, within its 500,000-assignment work limit.

Regenerate the static catalog and preview it locally.

```sh
cargo run --release -- export > docs/catalog.json
python3 -m http.server 8000 --directory docs
```

GitHub Pages serves `main` from `/docs`.
