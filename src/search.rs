use std::{collections::HashSet, fmt};

pub mod small;

type Wiring = (Vec<Gate>, Vec<usize>);

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct TruthTable {
    input_count: usize,
    bits: u64,
    mask: u64,
}

impl TruthTable {
    pub const MAX_INPUTS: usize = 6;

    /// Each row is an assignment, with input A in its lowest bit.
    pub fn from_fn(input_count: usize, f: impl Fn(usize) -> bool) -> Self {
        assert!((1..=Self::MAX_INPUTS).contains(&input_count));
        let rows = 1 << input_count;
        let mut bits = 0;
        for row in 0..rows {
            bits |= u64::from(f(row)) << row;
        }
        Self {
            input_count,
            bits,
            mask: u64::MAX >> (64 - rows),
        }
    }

    fn input_tables(self) -> Vec<Self> {
        (0..self.input_count)
            .map(|wire| Self::from_fn(self.input_count, |row| row & (1 << wire) != 0))
            .collect()
    }

    pub fn input_symmetries(self) -> Vec<Vec<usize>> {
        let mut pins: Vec<_> = (0..self.input_count).collect();
        permutations(&mut pins)
            .into_iter()
            .filter(|permutation| {
                (0..1 << self.input_count).all(|row| {
                    let renamed = permutation
                        .iter()
                        .enumerate()
                        .fold(0, |renamed, (pin, &new_pin)| {
                            renamed | (((row >> pin) & 1) << new_pin)
                        });
                    ((self.bits >> row) ^ (self.bits >> renamed)) & 1 == 0
                })
            })
            .collect()
    }

    fn required_inputs(self) -> u64 {
        let mut required = 0;
        for wire in 0..self.input_count {
            let bit = 1 << wire;
            for row in 0..(1 << self.input_count) {
                if row & bit == 0 && ((self.bits >> row) ^ (self.bits >> (row | bit))) & 1 != 0 {
                    required |= 1 << wire;
                    break;
                }
            }
        }
        required
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Not,
    Nand,
    Nor,
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Not => "NOT",
            Self::Nand => "NAND",
            Self::Nor => "NOR",
        })
    }
}

#[derive(Clone, Copy)]
pub struct Gate {
    pub kind: Kind,
    pub left: usize,
    pub right: Option<usize>,
}

pub struct Circuit {
    pub gates: Vec<Gate>,
    pub output: usize,
    pub depth: usize,
}

/// Canonical wiring up to input permutations that preserve the truth table.
pub fn wiring_class_key(symmetries: &[Vec<usize>], gates: &[Gate], output: usize) -> String {
    symmetries
        .iter()
        .map(|pins| wiring_key(pins.iter().copied(), gates, output))
        .min()
        .expect("identity is an input symmetry")
}

/// Canonical wiring for a minimum circuit with named inputs. At a certified
/// minimum, two distinct gates cannot implement the same structural subtree.
pub fn wiring_key(pins: impl Iterator<Item = usize>, gates: &[Gate], output: usize) -> String {
    let mut keys: Vec<_> = pins.map(|pin| pin.to_string()).collect();
    for gate in gates {
        let left = &keys[gate.left];
        let expression = if let Some(right) = gate.right {
            let right = &keys[right];
            let (left, right) = if left <= right {
                (left, right)
            } else {
                (right, left)
            };
            format!("{}({left},{right})", gate.kind)
        } else {
            format!("{}({left})", gate.kind)
        };
        keys.push(expression);
    }
    keys.swap_remove(output)
}

pub fn permutations(wires: &mut [usize]) -> Vec<Vec<usize>> {
    fn visit(wires: &mut [usize], fixed: usize, output: &mut Vec<Vec<usize>>) {
        if fixed == wires.len() {
            output.push(wires.to_vec());
            return;
        }
        for index in fixed..wires.len() {
            wires.swap(fixed, index);
            visit(wires, fixed + 1, output);
            wires.swap(fixed, index);
        }
    }

    let mut result = Vec::new();
    visit(wires, 0, &mut result);
    result
}

#[derive(Clone, Copy)]
struct Signal {
    bits: u64,
    depth: usize,
}

struct Search {
    target: TruthTable,
    signals: Vec<Signal>,
    gates: Vec<Gate>,
    best: Option<Circuit>,
    ties: Option<Vec<Circuit>>,
    depth_floor: usize,
    max_depth: usize,
    budget: usize,
}

/// Find a minimum-gate circuit, breaking ties by minimum depth.
/// Inputs and gate outputs can be reused freely. No constants are supplied.
pub fn find_optimal(target: TruthTable, gate_limit: usize) -> Option<Circuit> {
    find_bounded(target, gate_limit, usize::MAX, usize::MAX).0
}

/// Return a circuit and whether the search finished within its work budget.
pub fn find_bounded(
    target: TruthTable,
    gate_limit: usize,
    max_depth: usize,
    budget: usize,
) -> (Option<Circuit>, bool) {
    assert!(gate_limit <= u64::BITS as usize - target.input_count);
    let inputs = target.input_tables();
    if let Some(output) = inputs.iter().position(|input| input.bits == target.bits) {
        return (
            Some(Circuit {
                gates: Vec::new(),
                output,
                depth: 0,
            }),
            true,
        );
    }

    let required = target.required_inputs();
    let mut search = Search::new(target, inputs, required, max_depth, budget);
    let depth_gate_limit = 1usize
        .checked_shl(max_depth.min(usize::BITS as usize) as u32)
        .map_or(usize::MAX, |nodes| nodes - 1);
    if max_depth < search.depth_floor {
        return (None, true);
    }
    for size in 1..=gate_limit.min(depth_gate_limit) {
        search.visit(size, required);
        if search.best.is_some() || search.budget == 0 {
            return (search.best, search.budget != 0);
        }
    }
    (None, true)
}

/// Enumerate distinct wirings at a certified gate count and depth.
pub fn find_ties(
    target: TruthTable,
    gate_count: usize,
    depth: usize,
    budget: usize,
) -> (Vec<Circuit>, bool) {
    if gate_count == 0 {
        return (Vec::new(), true);
    }
    assert!(gate_count <= u64::BITS as usize - target.input_count);
    let required = target.required_inputs();
    let mut search = Search::new(target, target.input_tables(), required, depth, budget);
    search.ties = Some(Vec::new());
    search.visit(gate_count, required);
    let mut seen = HashSet::new();
    let mut ties = search.ties.unwrap();
    ties.retain(|circuit| {
        seen.insert(wiring_key(
            0..target.input_count,
            &circuit.gates,
            circuit.output,
        ))
    });
    (ties, search.budget != 0)
}

impl Search {
    fn new(
        target: TruthTable,
        inputs: Vec<TruthTable>,
        required: u64,
        max_depth: usize,
        budget: usize,
    ) -> Self {
        Self {
            target,
            signals: inputs
                .into_iter()
                .map(|input| Signal {
                    bits: input.bits,
                    depth: 0,
                })
                .collect(),
            gates: Vec::new(),
            best: None,
            ties: None,
            depth_floor: required.count_ones().max(1).next_power_of_two().ilog2() as usize,
            max_depth,
            budget,
        }
    }

    // Every required input and every constructed gate must have a path to the
    // output. The pending mask tracks the ones no gate has used yet.
    fn visit(&mut self, remaining: usize, pending: u64) -> bool {
        if pending.count_ones() as usize > remaining + 1 {
            return false;
        }

        for left in 0..self.signals.len() {
            let left_signal = self.signals[left];
            let after_left = pending & !(1 << left);
            if self.try_gate(
                remaining,
                after_left,
                Kind::Not,
                left,
                None,
                Signal {
                    bits: !left_signal.bits & self.target.mask,
                    depth: left_signal.depth + 1,
                },
            ) {
                return true;
            }

            // NAND and NOR commute. With both operands equal they reduce to NOT.
            for right in left + 1..self.signals.len() {
                let after_right = after_left & !(1 << right);
                let right_signal = self.signals[right];
                let depth = left_signal.depth.max(right_signal.depth) + 1;
                for (kind, bits) in [
                    (Kind::Nand, !(left_signal.bits & right_signal.bits)),
                    (Kind::Nor, !(left_signal.bits | right_signal.bits)),
                ] {
                    if self.try_gate(
                        remaining,
                        after_right,
                        kind,
                        left,
                        Some(right),
                        Signal {
                            bits: bits & self.target.mask,
                            depth,
                        },
                    ) {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn try_gate(
        &mut self,
        remaining: usize,
        pending: u64,
        kind: Kind,
        left: usize,
        right: Option<usize>,
        signal: Signal,
    ) -> bool {
        if self.budget == 0 {
            return true;
        }
        self.budget -= 1;
        if signal.depth > self.max_depth
            || (remaining > 1 && signal.depth == self.max_depth)
            || self
                .best
                .as_ref()
                .is_some_and(|best| signal.depth >= best.depth)
        {
            return false;
        }

        let gate = Gate { kind, left, right };
        let output = self.signals.len();
        if remaining == 1 {
            if pending == 0 && signal.bits == self.target.bits {
                let mut gates = self.gates.clone();
                gates.push(gate);
                let circuit = Circuit {
                    gates,
                    output,
                    depth: signal.depth,
                };
                if let Some(ties) = &mut self.ties {
                    if signal.depth == self.max_depth {
                        ties.push(circuit);
                    }
                    return false;
                }
                self.best = Some(circuit);
                return signal.depth == self.depth_floor;
            }
            return false;
        }

        // Each remaining intermediate gate can reduce the pending count by at
        // most one, and the final gate can consume at most two pending signals.
        if pending.count_ones() as usize >= remaining {
            return false;
        }
        // An equivalent signal arriving no later can replace this gate.
        if self
            .signals
            .iter()
            .any(|earlier| earlier.bits == signal.bits && earlier.depth <= signal.depth)
        {
            return false;
        }

        self.gates.push(gate);
        self.signals.push(signal);
        let optimal = self.visit(remaining - 1, pending | (1 << output));
        self.signals.pop();
        self.gates.pop();
        optimal
    }
}
