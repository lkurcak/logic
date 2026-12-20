pub mod reuse;
pub mod site;

use crate::search::{Gate, Kind, TruthTable, find_optimal, small};

type Outputs = Vec<(&'static str, usize)>;
type Construction = fn(&mut Builder) -> Outputs;

pub struct Component {
    pub name: String,
    pub inputs: &'static [&'static str],
    pub description: &'static str,
    /// What the catalog circuit is for beyond its gate count and depth. Logic Atlas keeps
    /// it on the plot by this name when a circuit with fewer gates beats it.
    pub purpose: Option<&'static str>,
    recipe: Recipe,
}

enum Recipe {
    Exact {
        truth: fn(usize, usize) -> bool,
        limit: usize,
    },
    SmallExact {
        build: Construction,
        faster: Option<Construction>,
    },
    Constructed(Construction),
}

#[derive(Clone)]
pub struct Netlist {
    pub gates: Vec<Gate>,
    pub outputs: Outputs,
    pub depth: usize,
    pub optimal: bool,
}

impl Component {
    pub fn family_name(&self) -> &str {
        let family = self.name.trim_end_matches(|c: char| c.is_ascii_digit());
        match family {
            "AND" | "NAND" | "OR" | "NOR" | "XOR" | "XNOR" | "CLA" => family,
            _ => &self.name,
        }
    }

    pub fn call_name(&self) -> &str {
        if self.inputs.len() == 2 {
            self.family_name()
        } else {
            &self.name
        }
    }

    pub fn build(&self) -> Netlist {
        let input_count = self.inputs.len();
        match self.recipe {
            Recipe::Exact { truth, limit } => {
                let target = TruthTable::from_fn(input_count, |row| truth(row, input_count));
                let circuit =
                    find_optimal(target, limit).expect("catalog target fits its gate limit");
                Netlist {
                    gates: circuit.gates,
                    outputs: vec![("Y", circuit.output)],
                    depth: circuit.depth,
                    optimal: true,
                }
            }
            Recipe::SmallExact { build, .. } => {
                let mut best = self.construct(build);
                let targets = best.truth_tables(input_count);
                while let Some(bound) = best.gates.len().checked_sub(1) {
                    let Some((gates, outputs)) = small::find(&targets, bound, bound) else {
                        break;
                    };
                    best = best.with_wiring(input_count, gates, outputs);
                }
                while let Some(depth) = best.depth.checked_sub(1) {
                    let Some((gates, outputs)) = small::find(&targets, best.gates.len(), depth)
                    else {
                        break;
                    };
                    best = best.with_wiring(input_count, gates, outputs);
                }
                best.optimal = true;
                best
            }
            Recipe::Constructed(build) => self.construct(build),
        }
    }

    fn construct(&self, build: Construction) -> Netlist {
        let mut builder = Builder {
            gates: Vec::new(),
            depths: vec![0; self.inputs.len()],
        };
        let outputs = build(&mut builder);
        let depth = outputs
            .iter()
            .map(|&(_, wire)| builder.depths[wire])
            .max()
            .unwrap();
        Netlist {
            gates: builder.gates,
            outputs,
            depth,
            optimal: false,
        }
    }
}

impl Netlist {
    fn truth_tables(&self, input_count: usize) -> Vec<TruthTable> {
        let rows: Vec<_> = (0..1 << input_count)
            .map(|row| simulate(&self.gates, input_count, row))
            .collect();
        self.outputs
            .iter()
            .map(|&(_, wire)| TruthTable::from_fn(input_count, |row| rows[row][wire]))
            .collect()
    }

    fn with_wiring(&self, input_count: usize, gates: Vec<Gate>, wires: Vec<usize>) -> Self {
        let mut depths = vec![0; input_count];
        for gate in &gates {
            let right_depth = gate.right.map_or(0, |wire| depths[wire]);
            depths.push(depths[gate.left].max(right_depth) + 1);
        }
        let depth = wires.iter().map(|&wire| depths[wire]).max().unwrap_or(0);
        let outputs = self
            .outputs
            .iter()
            .zip(wires)
            .map(|(&(name, _), wire)| (name, wire))
            .collect();
        Self {
            gates,
            outputs,
            depth,
            optimal: true,
        }
    }
}

pub fn components() -> Vec<Component> {
    use Recipe::{Constructed, Exact, SmallExact};
    let mut catalog = Vec::new();
    let mut add = |name: &str, inputs: &'static [&'static str], description, recipe| {
        catalog.push(Component {
            name: name.into(),
            inputs,
            description,
            purpose: None,
            recipe,
        });
    };
    add(
        "BUF",
        &["A"],
        "Buffer (direct wire)",
        Exact {
            truth: |r, _| r != 0,
            limit: 0,
        },
    );
    add(
        "NOT",
        &["A"],
        "Inverter",
        Exact {
            truth: |r, _| r == 0,
            limit: 1,
        },
    );

    type GateFamily = (&'static str, &'static str, fn(usize, usize) -> bool);
    let families: [GateFamily; 4] = [
        ("AND", "All inputs set", |r, n| r == (1 << n) - 1),
        ("NAND", "Complement of AND", |r, n| r != (1 << n) - 1),
        ("OR", "Any input set", |r, _| r != 0),
        ("NOR", "Complement of OR", |r, _| r == 0),
    ];
    let data_inputs = &["A", "B", "C", "D", "E"];
    for (name, description, truth) in families {
        for n in 2..=data_inputs.len() {
            add(
                &format!("{name}{n}"),
                &data_inputs[..n],
                description,
                Exact {
                    truth,
                    limit: 2 * (n - 1),
                },
            );
        }
    }
    for (name, description, even) in [("XOR", "Odd parity", false), ("XNOR", "Even parity", true)] {
        let truth: fn(usize, usize) -> bool = if even {
            |r, _| r.count_ones().is_multiple_of(2)
        } else {
            |r: usize, _| !r.count_ones().is_multiple_of(2)
        };
        add(
            &format!("{name}2"),
            &data_inputs[..2],
            description,
            Exact { truth, limit: 4 },
        );
        for n in 3..=data_inputs.len() {
            let build: fn(&mut Builder) -> Outputs = if even {
                |b: &mut Builder| b.parity(true)
            } else {
                |b: &mut Builder| b.parity(false)
            };
            add(
                &format!("{name}{n}"),
                &data_inputs[..n],
                description,
                Constructed(build),
            );
        }
    }

    add(
        "IMPLIES",
        &["A", "B"],
        "A implies B",
        Exact {
            truth: |r, _| r != 1,
            limit: 2,
        },
    );
    add(
        "AOI21",
        &["A", "B", "C"],
        "Inverted AND-OR, with A and B paired",
        Exact {
            truth: |r, _| r & 3 != 3 && r & 4 == 0,
            limit: 3,
        },
    );
    add(
        "OAI21",
        &["A", "B", "C"],
        "Inverted OR-AND, with A and B paired",
        Exact {
            truth: |r, _| r & 3 == 0 || r & 4 == 0,
            limit: 3,
        },
    );
    add(
        "OR-AND4",
        &["A", "B", "C", "D"],
        "D OR (NOT C) OR (B AND (NOT A))",
        Exact {
            truth: |r, _| r & 8 != 0 || r & 4 == 0 || r & 3 == 2,
            limit: 4,
        },
    );
    add(
        "MAJ3",
        &["A", "B", "C"],
        "Three-input majority",
        Exact {
            truth: |r, _| r.count_ones() >= 2,
            limit: 5,
        },
    );
    add(
        "MUX2",
        &["D0", "D1", "S"],
        "2-to-1 multiplexer",
        Exact {
            truth: |r, _| r & (1 << (r >> 2)) != 0,
            limit: 4,
        },
    );
    add(
        "MUX4",
        &["D0", "D1", "D2", "D3", "S0", "S1"],
        "4-to-1 multiplexer",
        Constructed(mux4),
    );
    add(
        "DEMUX2",
        &["D", "S"],
        "1-to-2 demultiplexer",
        Constructed(demux2),
    );
    add(
        "DECODER2",
        &["A0", "A1"],
        "2-to-4 active-high decoder",
        SmallExact {
            build: decoder2,
            faster: None,
        },
    );
    add(
        "DECODER2-EN",
        &["A0", "A1", "E"],
        "2-to-4 active-high decoder with active-high enable",
        SmallExact {
            build: |b| decoder2_enabled(b, false),
            faster: Some(|b| decoder2_enabled(b, true)),
        },
    );
    add(
        "ENCODER4",
        &["I0", "I1", "I2", "I3"],
        "4-to-2 priority encoder, I3 highest, with valid output",
        Constructed(encoder4),
    );
    add(
        "CMP1",
        &["A", "B"],
        "Unsigned one-bit comparator",
        Constructed(compare1),
    );
    add(
        "HALF-ADDER",
        &["A", "B"],
        "One-bit sum and carry",
        Constructed(half_adder),
    );
    add(
        "FULL-ADDER",
        &["A", "B", "CIN"],
        "One-bit sum and carry with carry-in",
        Constructed(full_adder),
    );
    let carry_inputs = &["CIN", "A0", "B0", "A1", "B1", "A2", "B2", "A3", "B3"];
    for (index, build) in [
        carry_lookahead::<1> as Construction,
        carry_lookahead::<2>,
        carry_lookahead::<3>,
        carry_lookahead::<4>,
    ]
    .into_iter()
    .enumerate()
    {
        let width = index + 1;
        catalog.push(Component {
            name: format!("CLA{width}"),
            inputs: &carry_inputs[..2 * width + 1],
            description: "Carry lookahead with carry-in and a carry output for each bit",
            // `carry_lookahead` takes CIN to every carry through two gates.
            purpose: Some("Carry-in through two gates"),
            recipe: if width == 1 {
                SmallExact {
                    build,
                    faster: None,
                }
            } else {
                Constructed(build)
            },
        });
    }
    catalog
}

struct Builder {
    gates: Vec<Gate>,
    depths: Vec<usize>,
}

impl Builder {
    fn push(&mut self, kind: Kind, left: usize, right: Option<usize>) -> usize {
        let output = self.depths.len();
        let depth = right.map_or(self.depths[left], |wire| {
            self.depths[left].max(self.depths[wire])
        });
        self.gates.push(Gate { kind, left, right });
        self.depths.push(depth + 1);
        output
    }

    fn not(&mut self, wire: usize) -> usize {
        self.push(Kind::Not, wire, None)
    }

    fn nand(&mut self, left: usize, right: usize) -> usize {
        self.push(Kind::Nand, left, Some(right))
    }

    fn nor(&mut self, left: usize, right: usize) -> usize {
        self.push(Kind::Nor, left, Some(right))
    }

    fn and(&mut self, left: usize, right: usize) -> usize {
        let negated = self.nand(left, right);
        self.not(negated)
    }

    fn xor(&mut self, left: usize, right: usize) -> (usize, usize) {
        let product_negated = self.nand(left, right);
        let left_only_negated = self.nand(left, product_negated);
        let right_only_negated = self.nand(right, product_negated);
        (
            self.nand(left_only_negated, right_only_negated),
            product_negated,
        )
    }

    fn xnor(&mut self, left: usize, right: usize) -> usize {
        let neither = self.nor(left, right);
        let left_only = self.nor(left, neither);
        let right_only = self.nor(right, neither);
        self.nor(left_only, right_only)
    }

    fn parity(&mut self, even: bool) -> Outputs {
        let inputs: Vec<_> = (0..self.depths.len()).collect();
        vec![("Y", self.parity_tree(&inputs, even))]
    }

    fn parity_tree(&mut self, inputs: &[usize], even: bool) -> usize {
        if let [wire] = inputs {
            return *wire;
        }
        let (left, right) = inputs.split_at(inputs.len() / 2);
        let left = self.parity_tree(left, false);
        let right = self.parity_tree(right, false);
        if even {
            self.xnor(left, right)
        } else {
            self.xor(left, right).0
        }
    }

    fn mux(&mut self, d0: usize, d1: usize, select: usize, select_negated: usize) -> usize {
        let low = self.nand(d0, select_negated);
        let high = self.nand(d1, select);
        self.nand(low, high)
    }
}

fn mux4(b: &mut Builder) -> Outputs {
    let not_s0 = b.not(4);
    let not_s1 = b.not(5);
    let low = b.mux(0, 1, 4, not_s0);
    let high = b.mux(2, 3, 4, not_s0);
    vec![("Y", b.mux(low, high, 5, not_s1))]
}

fn demux2(b: &mut Builder) -> Outputs {
    let not_d = b.not(0);
    let not_s = b.not(1);
    vec![("Y0", b.nor(not_d, 1)), ("Y1", b.nor(not_d, not_s))]
}

fn decoder2(b: &mut Builder) -> Outputs {
    let neither = b.nor(0, 1);
    let not_both = b.nand(0, 1);
    vec![
        ("Y0", neither),
        ("Y1", b.nor(1, neither)),
        ("Y2", b.nor(0, neither)),
        ("Y3", b.nor(neither, not_both)),
    ]
}

fn decoder2_enabled(b: &mut Builder, shallow: bool) -> Outputs {
    let block_high = b.nand(1, 2);
    let block_low = b.nand(2, block_high);
    let y0 = b.nor(0, block_low);
    let y2 = b.nor(0, block_high);
    let y1_source = if shallow { b.nor(0, 1) } else { y0 };
    let y1 = b.nor(block_low, y1_source);
    vec![
        ("Y0", y0),
        ("Y1", y1),
        ("Y2", y2),
        ("Y3", b.nor(block_high, y2)),
    ]
}

fn encoder4(b: &mut Builder) -> Outputs {
    let no_high = b.nor(2, 3);
    let no_low = b.nor(0, 1);
    let low_bit_negated = b.nand(1, no_high);
    let not_i3 = b.not(3);
    vec![
        ("Y0", b.nand(not_i3, low_bit_negated)),
        ("Y1", b.not(no_high)),
        ("VALID", b.nand(no_low, no_high)),
    ]
}

fn compare1(b: &mut Builder) -> Outputs {
    let neither = b.nor(0, 1);
    let gt = b.nor(1, neither);
    let lt = b.nor(0, neither);
    let eq = b.nor(gt, lt);
    vec![("LT", lt), ("EQ", eq), ("GT", gt)]
}

fn half_adder(b: &mut Builder) -> Outputs {
    let neither = b.nor(0, 1);
    let carry = b.and(0, 1);
    vec![("SUM", b.nor(neither, carry)), ("COUT", carry)]
}

fn full_adder(b: &mut Builder) -> Outputs {
    let (propagate, not_generate) = b.xor(0, 1);
    let (sum, not_propagated_carry) = b.xor(propagate, 2);
    let carry = b.nand(not_generate, not_propagated_carry);
    vec![("SUM", sum), ("COUT", carry)]
}

#[derive(Clone, Copy)]
struct CarryGroup {
    not_generate: usize,
    not_propagate: usize,
}

impl CarryGroup {
    fn bit(b: &mut Builder, a_wire: usize, b_wire: usize) -> Self {
        Self {
            not_generate: b.nand(a_wire, b_wire),
            not_propagate: b.nor(a_wire, b_wire),
        }
    }
}

// For adjoining groups, G = Ghigh OR (Phigh AND Glow) and P = Phigh AND Plow.
fn combine_carry_groups(b: &mut Builder, low: CarryGroup, high: CarryGroup) -> (usize, usize) {
    let high_generate = b.not(high.not_generate);
    let propagated = b.nor(high.not_propagate, low.not_generate);
    let not_generate = b.nor(high_generate, propagated);
    let propagate = b.nor(high.not_propagate, low.not_propagate);
    (not_generate, propagate)
}

fn carry_lookahead<const WIDTH: usize>(b: &mut Builder) -> Outputs {
    // Every output uses CIN directly with its group signals: C = G OR (P AND CIN).
    let cin = 0;
    let carry_out = |b: &mut Builder, not_generate, propagate| {
        let not_propagated_cin = b.nand(propagate, cin);
        b.nand(not_generate, not_propagated_cin)
    };

    let bit0 = CarryGroup::bit(b, 1, 2);
    let propagate0 = b.not(bit0.not_propagate);
    let mut outputs = vec![("C1", carry_out(b, bit0.not_generate, propagate0))];
    if WIDTH == 1 {
        return outputs;
    }

    let bit1 = CarryGroup::bit(b, 3, 4);
    let (not_generate01, propagate01) = combine_carry_groups(b, bit0, bit1);
    outputs.push(("C2", carry_out(b, not_generate01, propagate01)));
    if WIDTH == 2 {
        return outputs;
    }

    let low_pair = CarryGroup {
        not_generate: not_generate01,
        not_propagate: b.not(propagate01),
    };
    let bit2 = CarryGroup::bit(b, 5, 6);
    let (not_generate012, propagate012) = combine_carry_groups(b, low_pair, bit2);
    outputs.push(("C3", carry_out(b, not_generate012, propagate012)));
    if WIDTH == 3 {
        return outputs;
    }

    let bit3 = CarryGroup::bit(b, 7, 8);
    let (not_generate23, propagate23) = combine_carry_groups(b, bit2, bit3);
    let high_pair = CarryGroup {
        not_generate: not_generate23,
        not_propagate: b.not(propagate23),
    };
    let (not_generate, propagate) = combine_carry_groups(b, low_pair, high_pair);
    outputs.push(("C4", carry_out(b, not_generate, propagate)));
    outputs
}

fn simulate(gates: &[Gate], input_count: usize, row: usize) -> Vec<bool> {
    let mut wires: Vec<_> = (0..input_count).map(|bit| row & (1 << bit) != 0).collect();
    for gate in gates {
        let left = wires[gate.left];
        wires.push(match (gate.kind, gate.right) {
            (Kind::Not, None) => !left,
            (Kind::Nand, Some(right)) => !(left && wires[right]),
            (Kind::Nor, Some(right)) => !(left || wires[right]),
            _ => panic!("incorrect gate arity"),
        });
    }
    wires
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_netlists_match_every_input_assignment() {
        for component in components() {
            let input_count = component.inputs.len();
            let circuit = component.build();
            for row in 0..1 << input_count {
                let wires = simulate(&circuit.gates, input_count, row);
                let actual: Vec<_> = circuit
                    .outputs
                    .iter()
                    .map(|&(name, wire)| (name, wires[wire]))
                    .collect();
                let ones = usize::count_ones(row);
                let a = row & 1 != 0;
                let b = row & 2 != 0;
                let c = row & 4 != 0;
                let active_input = (0..4).rev().find(|&bit| row & (1 << bit) != 0);
                let expected = match component.name.as_str() {
                    "BUF" => vec![("Y", a)],
                    "NOT" => vec![("Y", !a)],
                    "IMPLIES" => vec![("Y", !a || b)],
                    "AOI21" => vec![("Y", !((a && b) || c))],
                    "OAI21" => vec![("Y", !((a || b) && c))],
                    "OR-AND4" => vec![("Y", row & 8 != 0 || !c || (b && !a))],
                    "MAJ3" => vec![("Y", (a && b) || (a && c) || (b && c))],
                    "MUX2" => vec![("Y", if c { b } else { a })],
                    "MUX4" => vec![("Y", row & (1 << (row / 16)) != 0)],
                    "DEMUX2" => vec![("Y0", a && !b), ("Y1", a && b)],
                    "DECODER2" => vec![
                        ("Y0", row == 0),
                        ("Y1", row == 1),
                        ("Y2", row == 2),
                        ("Y3", row == 3),
                    ],
                    "DECODER2-EN" => vec![
                        ("Y0", row == 4),
                        ("Y1", row == 5),
                        ("Y2", row == 6),
                        ("Y3", row == 7),
                    ],
                    "ENCODER4" => {
                        let index = active_input.unwrap_or(0);
                        vec![
                            ("Y0", index & 1 != 0),
                            ("Y1", index & 2 != 0),
                            ("VALID", active_input.is_some()),
                        ]
                    }
                    "CMP1" => vec![("LT", !a && b), ("EQ", a == b), ("GT", a && !b)],
                    "HALF-ADDER" | "FULL-ADDER" => {
                        vec![("SUM", ones & 1 != 0), ("COUT", ones >= 2)]
                    }
                    "CLA1" | "CLA2" | "CLA3" | "CLA4" => {
                        let width = (input_count - 1) / 2;
                        let operand = |first_pin| {
                            (0..width)
                                .map(|bit| ((row >> (first_pin + 2 * bit)) & 1) << bit)
                                .sum::<usize>()
                        };
                        let (a, b) = (operand(1), operand(2));
                        ["C1", "C2", "C3", "C4"][..width]
                            .iter()
                            .enumerate()
                            .map(|(bit, &name)| {
                                let limit = 1 << (bit + 1);
                                let mask = limit - 1;
                                (name, (a & mask) + (b & mask) + (row & 1) >= limit)
                            })
                            .collect()
                    }
                    name => vec![(
                        "Y",
                        match name.trim_end_matches(char::is_numeric) {
                            "AND" => ones as usize == input_count,
                            "NAND" => (ones as usize) < input_count,
                            "OR" => ones > 0,
                            "NOR" => ones == 0,
                            "XOR" => ones & 1 != 0,
                            "XNOR" => ones & 1 == 0,
                            _ => panic!("missing truth table for {name}"),
                        },
                    )],
                };
                assert_eq!(actual, expected, "{} at input row {row}", component.name);
            }
        }
    }
}
