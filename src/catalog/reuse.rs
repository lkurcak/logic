use super::{Component, Netlist};
use crate::search::{Gate, Kind, TruthTable, permutations};

pub struct ReuseCatalog<'a> {
    blocks: Vec<Block<'a>>,
}

struct Block<'a> {
    component: &'a Component,
    circuit: Netlist,
}

struct Replacement<'a> {
    first_gate: usize,
    last_gate: usize,
    name: &'a str,
    inputs: Vec<usize>,
}

impl<'a> ReuseCatalog<'a> {
    pub fn new(components: &'a [Component]) -> Self {
        let mut blocks: Vec<_> = components
            .iter()
            .filter(|component| component.inputs.len() <= TruthTable::MAX_INPUTS)
            .filter_map(|component| {
                let circuit = component.build();
                (!circuit.gates.is_empty()).then_some(Block { component, circuit })
            })
            .collect();

        // Prefer reusing multi-gate blocks when several expressions cost the same.
        blocks.sort_by_key(|block| std::cmp::Reverse(block.circuit.gates.len()));
        Self { blocks }
    }

    pub(super) fn primitive_cost(&self, target: &Component) -> usize {
        self.blocks
            .iter()
            .find(|block| block.component.name == target.name)
            .map_or_else(
                || target.build().gates.len(),
                |block| block.circuit.gates.len(),
            )
    }

    fn building_blocks(&self, target: &Component) -> impl Iterator<Item = &Block<'_>> {
        let target_arity = target.inputs.len();
        let target_family = target.family_name();
        let target_cost = self.primitive_cost(target);
        self.blocks.iter().filter(move |block| {
            if block.component.name == target.name {
                return false;
            }
            let cost = block.circuit.gates.len();
            if block.component.family_name() == target_family {
                cost <= target_cost && block.component.inputs.len() < target_arity
            } else {
                // Across families, only primitive leaves can bypass strict gate-cost descent.
                block.is_primitive() || cost < target_cost
            }
        })
    }

    fn replacements(&self, target: &Component, circuit: &Netlist) -> Vec<Replacement<'_>> {
        let input_count = target.inputs.len();
        let mut costs = vec![0; circuit.gates.len() + 1];
        let mut choices: Vec<_> = (0..circuit.gates.len()).map(|_| None).collect();
        for start in (0..circuit.gates.len()).rev() {
            costs[start] = 1 + costs[start + 1];
            for block in self.building_blocks(target) {
                if block.circuit.gates.len() < 2 || block.circuit.outputs.len() != 1 {
                    continue;
                }
                if let Some(replacement) = match_window(block, circuit, input_count, start) {
                    let cost = 1 + costs[replacement.last_gate + 1];
                    if cost < costs[start] {
                        costs[start] = cost;
                        choices[start] = Some(replacement);
                    }
                }
            }
        }

        let mut replacements = Vec::new();
        let mut start = 0;
        while start < choices.len() {
            if let Some(replacement) = choices[start].take() {
                start = replacement.last_gate + 1;
                replacements.push(replacement);
            } else {
                start += 1;
            }
        }
        replacements
    }
}

impl Block<'_> {
    fn is_primitive(&self) -> bool {
        matches!(self.component.name.as_str(), "NAND2" | "NOR2" | "NOT")
    }
}

fn match_window<'a>(
    block: &'a Block<'_>,
    circuit: &Netlist,
    input_count: usize,
    start: usize,
) -> Option<Replacement<'a>> {
    let gate_count = block.circuit.gates.len();
    let block_arity = block.component.inputs.len();
    let end = start + gate_count;
    let gates = circuit.gates.get(start..end)?;
    let first_wire = input_count + start;
    let output_wire = input_count + end - 1;
    if block.circuit.outputs[0].1 != block_arity + gate_count - 1 {
        return None;
    }

    // Only the last gate's output can be referenced outside the block.
    let hidden = first_wire..output_wire;
    if circuit
        .outputs
        .iter()
        .any(|&(_, wire)| hidden.contains(&wire))
        || circuit.gates[end..].iter().any(|gate| {
            hidden.contains(&gate.left) || gate.right.is_some_and(|wire| hidden.contains(&wire))
        })
    {
        return None;
    }

    let mut inputs: Vec<_> = gates
        .iter()
        .flat_map(|gate| [Some(gate.left), gate.right].into_iter().flatten())
        .filter(|&wire| wire < first_wire)
        .collect();
    inputs.sort_unstable();
    inputs.dedup();
    if inputs.len() != block_arity {
        return None;
    }

    let inputs = permutations(&mut inputs).into_iter().find(|pins| {
        let wire = |index| {
            pins.get(index)
                .copied()
                .unwrap_or_else(|| first_wire + index - block_arity)
        };
        gates
            .iter()
            .zip(&block.circuit.gates)
            .all(|(gate, pattern)| {
                let left = wire(pattern.left);
                let right = pattern.right.map(wire);
                gate.kind == pattern.kind
                    && ((gate.left == left && gate.right == right)
                        || (Some(gate.left) == right && gate.right == Some(left)))
            })
    })?;
    Some(Replacement {
        first_gate: start,
        last_gate: end - 1,
        name: block.component.call_name(),
        inputs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::components;

    #[test]
    fn catalog_dependencies_always_descend_to_primitives() {
        let components = components();
        let catalog = ReuseCatalog::new(&components);
        for target in &catalog.blocks {
            for block in catalog.building_blocks(target.component) {
                assert_ne!(block.component.name, target.component.name);
                if !block.is_primitive() {
                    let block_rank = (block.circuit.gates.len(), block.component.inputs.len());
                    let target_rank = (target.circuit.gates.len(), target.component.inputs.len());
                    assert!(
                        block_rank < target_rank,
                        "{} cannot depend on {}",
                        target.component.name,
                        block.component.name
                    );
                }
            }
        }
    }

    #[test]
    fn reuse_follows_family_arity_and_cross_family_gate_cost() {
        let components = components();
        let catalog = ReuseCatalog::new(&components);
        let allowed = |name| {
            let target = components.iter().find(|entry| entry.name == name).unwrap();
            catalog
                .building_blocks(target)
                .map(|block| block.component.name.as_str())
                .collect::<HashSet<_>>()
        };
        let label = |name| {
            components
                .iter()
                .find(|entry| entry.name == name)
                .unwrap()
                .call_name()
        };
        assert_eq!(label("OR2"), "OR");
        assert_eq!(label("OR3"), "OR3");
        assert!(allowed("OR4").contains("OR3"));
        assert!(!allowed("OR3").contains("OR4"));
        assert!(allowed("XOR2").contains("NAND3"));
        assert!(!allowed("XOR2").contains("XNOR2"));
    }

    #[test]
    fn fewest_calls_does_not_pad_a_two_input_gate() {
        let components = components();
        let catalog = ReuseCatalog::new(&components);
        let target = components.iter().find(|entry| entry.name == "OR2").unwrap();
        let original = target.build();
        let allowed: Vec<_> = catalog
            .building_blocks(target)
            .map(|block| block.component.name.as_str())
            .collect();
        assert_eq!(allowed, ["NOT", "NAND2", "NOR2"]);
        let fewest = catalog.fewest_calls(target, &original, catalog.describe(target, &original));
        assert!(fewest.minimum_calls);
        assert_eq!((fewest.calls.len(), fewest.gates, fewest.depth), (2, 2, 2));
    }

    #[test]
    fn equal_call_counts_prefer_fewer_primitive_gates() {
        let components = components();
        let catalog = ReuseCatalog::new(&components);
        let target = components
            .iter()
            .find(|entry| entry.name == "DEMUX2")
            .unwrap();
        let original = target.build();
        let fallback = catalog.describe(target, &original);
        assert_eq!(fallback.rank(), (3, 4, 2));
        let fewest = catalog.fewest_calls(target, &original, fallback);
        assert!(fewest.minimum_calls);
        assert_eq!(fewest.rank(), (3, 3, 3));
    }

    #[test]
    fn descriptions_expand_within_budget_and_match_all_outputs() {
        let components = components();
        let catalog = ReuseCatalog::new(&components);
        for component in &components {
            let original = component.build();
            let description = catalog.describe(component, &original);
            let input_count = component.inputs.len();
            let expanded = catalog.expand(input_count, &description);
            let gates = expanded.gates;
            assert_eq!(gates.len(), description.gates, "{}", component.name);
            assert!(gates.len() <= original.gates.len(), "{}", component.name);
            let mut depths = vec![0; input_count];
            for gate in &gates {
                let right = gate.right.map_or(0, |pin| depths[pin]);
                depths.push(depths[gate.left].max(right) + 1);
            }
            let depth = expanded
                .outputs
                .iter()
                .map(|&(_, pin)| depths[pin])
                .max()
                .unwrap();
            assert_eq!(depth, description.depth, "{}", component.name);
            assert!(depth <= original.depth, "{}", component.name);
            for row in 0..1 << input_count {
                let expected = crate::catalog::simulate(&original.gates, input_count, row);
                let actual = crate::catalog::simulate(&gates, input_count, row);
                assert_eq!(description.outputs.len(), original.outputs.len());
                for ((name, pin), (expected_name, expected_pin)) in
                    expanded.outputs.iter().zip(&original.outputs)
                {
                    assert_eq!(name, expected_name);
                    assert_eq!(
                        actual[*pin], expected[*expected_pin],
                        "{} {name} row {row}",
                        component.name
                    );
                }
            }
            let minimum = match component.name.as_str() {
                "HALF-ADDER" | "MAJ3" => 3,
                "OR5" | "XOR2" | "XNOR2" | "XOR3" => 2,
                _ => continue,
            };
            assert!(description.minimum_calls, "{}", component.name);
            assert_eq!(description.calls.len(), minimum, "{}", component.name);
        }
    }

    #[test]
    fn reuse_groups_half_adder_carry_and_keeps_shared_wires_visible() {
        let components = components();
        let catalog = ReuseCatalog::new(&components);
        let half_adder = components
            .iter()
            .find(|entry| entry.name == "HALF-ADDER")
            .unwrap();
        let mut circuit = half_adder.build();
        let blocks = catalog.replacements(half_adder, &circuit);
        assert_eq!(blocks.len(), 1);
        let carry = &blocks[0];
        assert_eq!(
            (carry.first_gate, carry.last_gate, carry.name),
            (1, 2, "AND")
        );
        assert_eq!(carry.inputs, [0, 1]);

        circuit.outputs.push(("NEGATED_CARRY", 3));
        assert!(catalog.replacements(half_adder, &circuit).is_empty());
    }
}

#[derive(Clone)]
pub struct Description<'a> {
    pub calls: Vec<Call<'a>>,
    pub outputs: Vec<(&'static str, usize)>,
    pub gates: usize,
    pub depth: usize,
    pub minimum_calls: bool,
}

impl Description<'_> {
    pub fn rank(&self) -> (usize, usize, usize) {
        (self.calls.len(), self.gates, self.depth)
    }
}

#[derive(Clone)]
pub struct Call<'a> {
    pub name: &'a str,
    pub inputs: Vec<usize>,
    pub outputs: Vec<usize>,
}

// This limit counts pin assignments, including assignments rejected by a bound.
const SEARCH_BUDGET: usize = 500_000;

impl ReuseCatalog<'_> {
    pub fn describe(&self, target: &Component, circuit: &Netlist) -> Description<'_> {
        let fallback = self.group(target, circuit);
        self.search(
            target,
            circuit,
            fallback,
            circuit.gates.len(),
            circuit.depth,
        )
    }

    pub fn fewest_calls<'a>(
        &'a self,
        target: &Component,
        circuit: &Netlist,
        fallback: Description<'a>,
    ) -> Description<'a> {
        self.search(target, circuit, fallback, usize::MAX, usize::MAX)
    }

    pub(super) fn group(&self, target: &Component, circuit: &Netlist) -> Description<'_> {
        let input_count = target.inputs.len();
        let mut replacements = self.replacements(target, circuit).into_iter().peekable();
        let mut description = Description {
            calls: Vec::new(),
            outputs: circuit.outputs.clone(),
            gates: circuit.gates.len(),
            depth: circuit.depth,
            minimum_calls: false,
        };
        let mut index = 0;
        while index < circuit.gates.len() {
            let call = if let Some(block) = replacements.next_if(|block| block.first_gate == index)
            {
                index = block.last_gate + 1;
                Call {
                    name: block.name,
                    inputs: block.inputs,
                    outputs: vec![input_count + index - 1],
                }
            } else {
                let gate = circuit.gates[index];
                let call = Call {
                    name: match gate.kind {
                        Kind::Not => "NOT",
                        Kind::Nand => "NAND",
                        Kind::Nor => "NOR",
                    },
                    inputs: [Some(gate.left), gate.right]
                        .into_iter()
                        .flatten()
                        .collect(),
                    outputs: vec![input_count + index],
                };
                index += 1;
                call
            };
            description.calls.push(call);
        }

        description
    }

    fn search<'a>(
        &'a self,
        target: &Component,
        circuit: &Netlist,
        mut description: Description<'a>,
        gate_limit: usize,
        depth_limit: usize,
    ) -> Description<'a> {
        let input_count = target.inputs.len();
        description.minimum_calls = false;
        if input_count > TruthTable::MAX_INPUTS {
            if target.family_name() == "CLA"
                && let Some(split) = self.two_stage_carry(target, circuit, gate_limit, depth_limit)
                && split.rank() <= description.rank()
            {
                return split;
            }
            return description;
        }
        let rows = 1 << input_count;
        let mask = u64::MAX >> (64 - rows);
        let inputs: Vec<_> = (0..input_count)
            .map(|pin| Signal {
                truth: (0..rows)
                    .filter(|row| row & (1 << pin) != 0)
                    .map(|row| 1u64 << row)
                    .sum(),
                depth: 0,
            })
            .collect();

        let flat_signals = evaluate(circuit, &inputs, mask);
        let wanted = circuit
            .outputs
            .iter()
            .map(|&(name, wire)| (name, flat_signals[wire].truth))
            .collect();
        let mut blocks: Vec<_> = self
            .building_blocks(target)
            .filter(|block| block.circuit.gates.len() <= gate_limit)
            .collect();
        blocks.sort_by_key(|block| (block.circuit.gates.len(), block.component.inputs.len()));
        let mut search = Search {
            blocks,
            signals: inputs,
            wanted,
            calls: Vec::new(),
            budget: SEARCH_BUDGET,
            mask,
            depth_limit,
            failed: HashSet::new(),
        };

        // Exhaust smaller descriptions in increasing call count. The existing
        // wiring supplies a valid upper bound, including if the budget runs out.
        for limit in 0..description.calls.len() {
            match search.visit(limit, gate_limit, 0) {
                SearchResult::Found(solution) => {
                    description = solution;
                    break;
                }
                SearchResult::Exhausted => return description,
                SearchResult::NoMatch => {}
            }
        }
        description.minimum_calls = true;
        search.prefer_simpler(description)
    }

    fn two_stage_carry<'a>(
        &'a self,
        target: &Component,
        circuit: &Netlist,
        gate_limit: usize,
        depth_limit: usize,
    ) -> Option<Description<'a>> {
        let inputs = target.inputs.len();
        let width = circuit.outputs.len();
        let blocks: Vec<_> = self
            .building_blocks(target)
            .filter(|block| block.component.family_name() == "CLA")
            .collect();
        // The last carry depends on every primary input.
        let minimum_calls = self
            .building_blocks(target)
            .all(|block| block.component.inputs.len() < inputs);
        let primary = Signal { truth: 0, depth: 0 };
        let mut best: Option<Description<'a>> = None;
        // Pass the last carry of the low block into the first pin of the high block.
        for &low in &blocks {
            let low_width = low.circuit.outputs.len();
            let low_inputs = low.component.inputs.len();
            let low_wires = evaluate(&low.circuit, &vec![primary; low_inputs], 0);
            let carry_signal = low_wires[low.circuit.outputs[low_width - 1].1];
            for &high in &blocks {
                let high_width = high.circuit.outputs.len();
                let gates = low.circuit.gates.len() + high.circuit.gates.len();
                if low_width + high_width != width || gates > gate_limit {
                    continue;
                }
                let mut high_inputs = vec![primary; high.component.inputs.len()];
                high_inputs[0] = carry_signal;
                let high_wires = evaluate(&high.circuit, &high_inputs, 0);
                let depth = low
                    .circuit
                    .outputs
                    .iter()
                    .map(|&(_, wire)| low_wires[wire].depth)
                    .chain(
                        high.circuit
                            .outputs
                            .iter()
                            .map(|&(_, wire)| high_wires[wire].depth),
                    )
                    .max()
                    .unwrap();
                if depth > depth_limit
                    || best
                        .as_ref()
                        .is_some_and(|best| (2, gates, depth) >= best.rank())
                {
                    continue;
                }
                let carry = inputs + low_width - 1;
                best = Some(Description {
                    calls: vec![
                        Call {
                            name: low.component.call_name(),
                            inputs: (0..low_inputs).collect(),
                            outputs: (inputs..=carry).collect(),
                        },
                        Call {
                            name: high.component.call_name(),
                            inputs: std::iter::once(carry).chain(low_inputs..inputs).collect(),
                            outputs: (carry + 1..inputs + width).collect(),
                        },
                    ],
                    outputs: circuit
                        .outputs
                        .iter()
                        .zip(inputs..)
                        .map(|(&(name, _), wire)| (name, wire))
                        .collect(),
                    gates,
                    depth,
                    minimum_calls,
                });
            }
        }
        best
    }

    pub fn expand(&self, input_count: usize, description: &Description<'_>) -> Netlist {
        let mut wires: HashMap<_, _> = (0..input_count).map(|pin| (pin, pin)).collect();
        let mut gates = Vec::new();
        for call in &description.calls {
            let block = self
                .blocks
                .iter()
                .find(|block| {
                    block.component.call_name() == call.name
                        && block.component.inputs.len() == call.inputs.len()
                })
                .expect("call refers to a catalog block");
            let mut local: Vec<_> = call.inputs.iter().map(|pin| wires[pin]).collect();
            for gate in &block.circuit.gates {
                let output = input_count + gates.len();
                gates.push(Gate {
                    kind: gate.kind,
                    left: local[gate.left],
                    right: gate.right.map(|pin| local[pin]),
                });
                local.push(output);
            }
            for (&wire, &(_, pin)) in call.outputs.iter().zip(&block.circuit.outputs) {
                wires.insert(wire, local[pin]);
            }
        }
        Netlist {
            gates,
            outputs: description
                .outputs
                .iter()
                .map(|&(name, pin)| (name, wires[&pin]))
                .collect(),
            depth: description.depth,
            optimal: false,
        }
    }
}

#[derive(Clone, Copy)]
struct Signal {
    truth: u64,
    depth: usize,
}

fn evaluate(circuit: &Netlist, inputs: &[Signal], mask: u64) -> Vec<Signal> {
    let mut wires = inputs.to_vec();
    for gate in &circuit.gates {
        let left = wires[gate.left];
        let right = gate.right.map(|wire| wires[wire]).unwrap_or(left);
        let truth = match gate.kind {
            Kind::Not => !left.truth,
            Kind::Nand => !(left.truth & right.truth),
            Kind::Nor => !(left.truth | right.truth),
        } & mask;
        wires.push(Signal {
            truth,
            depth: left.depth.max(right.depth) + 1,
        });
    }
    wires
}

enum SearchResult<'a> {
    Found(Description<'a>),
    NoMatch,
    Exhausted,
}

type SearchState = (usize, usize, Vec<(u64, usize)>);

struct Search<'a> {
    blocks: Vec<&'a Block<'a>>,
    signals: Vec<Signal>,
    wanted: Vec<(&'static str, u64)>,
    calls: Vec<Call<'a>>,
    budget: usize,
    mask: u64,
    depth_limit: usize,
    failed: HashSet<SearchState>,
}

impl<'a> Search<'a> {
    fn prefer_simpler(&mut self, mut best: Description<'a>) -> Description<'a> {
        let calls = best.calls.len();
        while let Some(bound) = best.gates.checked_sub(1) {
            match self.visit(calls, bound, 0) {
                SearchResult::Found(candidate) => best = candidate,
                SearchResult::NoMatch => break,
                SearchResult::Exhausted => return best,
            }
        }
        while let Some(bound) = best.depth.checked_sub(1) {
            self.depth_limit = bound;
            self.failed.clear();
            match self.visit(calls, best.gates, 0) {
                SearchResult::Found(candidate) => best = candidate,
                SearchResult::NoMatch | SearchResult::Exhausted => break,
            }
        }
        best
    }

    fn visit(&mut self, remaining: usize, gate_budget: usize, gates: usize) -> SearchResult<'a> {
        let mut outputs = Vec::new();
        let mut depth = 0;
        let mut missing = Vec::new();
        for &(name, truth) in &self.wanted {
            if let Some((wire, signal)) = self
                .signals
                .iter()
                .enumerate()
                .filter(|(_, signal)| signal.truth == truth && signal.depth <= self.depth_limit)
                .min_by_key(|(_, signal)| signal.depth)
            {
                outputs.push((name, wire));
                depth = depth.max(signal.depth);
            } else if !missing.contains(&truth) {
                missing.push(truth);
            }
        }
        if outputs.len() == self.wanted.len() {
            return SearchResult::Found(Description {
                calls: self.calls.clone(),
                outputs,
                gates,
                depth,
                minimum_calls: true,
            });
        }
        if remaining == 0 || gate_budget == 0 {
            return SearchResult::NoMatch;
        }

        // Future calls only depend on the available truth tables and their
        // earliest arrivals. Different wirings can reach the same state.
        let mut available: Vec<_> = self
            .signals
            .iter()
            .filter(|signal| signal.depth <= self.depth_limit)
            .map(|signal| (signal.truth, signal.depth))
            .collect();
        available.sort_unstable();
        available.dedup_by_key(|signal| signal.0);
        let key = (remaining, gate_budget, available);
        if self.failed.contains(&key) {
            return SearchResult::NoMatch;
        }

        for index in 0..self.blocks.len() {
            let block = self.blocks[index];
            let cost = block.circuit.gates.len();
            if cost > gate_budget || (remaining == 1 && block.circuit.outputs.len() < missing.len())
            {
                continue;
            }
            let mut pins = Vec::with_capacity(block.component.inputs.len());
            let mut try_call = |search: &mut Self, pins: &[usize]| {
                search.try_call(block, pins, remaining - 1, gate_budget - cost, gates + cost)
            };
            let result = self.bind(block.component.inputs.len(), &mut pins, &mut try_call);
            if !matches!(result, SearchResult::NoMatch) {
                return result;
            }
        }
        self.failed.insert(key);
        SearchResult::NoMatch
    }

    fn bind(
        &mut self,
        arity: usize,
        pins: &mut Vec<usize>,
        try_call: &mut impl FnMut(&mut Self, &[usize]) -> SearchResult<'a>,
    ) -> SearchResult<'a> {
        if pins.len() == arity {
            if self.budget == 0 {
                return SearchResult::Exhausted;
            }
            self.budget -= 1;
            return try_call(self, pins);
        }
        for wire in 0..self.signals.len() {
            let signal = self.signals[wire];
            // A block call represents distinct arguments. Tying equivalent
            // signals together can disguise a smaller-arity call.
            if signal.depth >= self.depth_limit
                || pins
                    .iter()
                    .any(|&pin| self.signals[pin].truth == signal.truth)
            {
                continue;
            }
            pins.push(wire);
            let result = self.bind(arity, pins, try_call);
            pins.pop();
            if !matches!(result, SearchResult::NoMatch) {
                return result;
            }
        }
        SearchResult::NoMatch
    }

    fn try_call(
        &mut self,
        block: &'a Block<'a>,
        pins: &[usize],
        remaining: usize,
        gate_budget: usize,
        gates: usize,
    ) -> SearchResult<'a> {
        let inputs: Vec<_> = pins.iter().map(|&wire| self.signals[wire]).collect();
        let expansion = evaluate(&block.circuit, &inputs, self.mask);
        let outputs = block
            .circuit
            .outputs
            .iter()
            .map(|&(_, wire)| expansion[wire]);
        let useful = outputs.clone().any(|output| {
            output.depth <= self.depth_limit
                && !self
                    .signals
                    .iter()
                    .any(|earlier| earlier.truth == output.truth && earlier.depth <= output.depth)
        });
        if !useful {
            return SearchResult::NoMatch;
        }

        let first = self.signals.len();
        self.signals.extend(outputs);
        self.calls.push(Call {
            name: block.component.call_name(),
            inputs: pins.to_vec(),
            outputs: (first..self.signals.len()).collect(),
        });
        let result = self.visit(remaining, gate_budget, gates);
        self.calls.pop();
        self.signals.truncate(first);
        result
    }
}
use std::collections::{HashMap, HashSet};
