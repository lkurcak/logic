use std::fmt::Write as _;

use super::{
    Component, Netlist, Recipe, components,
    reuse::{Description, ReuseCatalog},
};
use crate::search::{TruthTable, find_bounded};

const GATE_LIMIT: usize = 8;
const WORK_LIMIT: usize = 15_000_000;

pub fn export() -> String {
    let components = components();
    let reuse = ReuseCatalog::new(&components);
    let mut ranked: Vec<_> = components.iter().enumerate().collect();
    ranked.sort_by_key(|(_, component)| (reuse.primitive_cost(component), component.inputs.len()));
    let mut entries = vec![String::new(); components.len()];
    for (index, component) in ranked {
        let baseline = component.build();
        let (points, complete) = frontier(component, &baseline);
        let mut options = Vec::new();
        let mut fewest = reuse.describe(component, &baseline);
        for point in points {
            let display = reuse.describe(component, &point);
            if display.rank() < fewest.rank() {
                fewest = display.clone();
            }
            options.push(variant(&reuse, component.inputs.len(), &point, &display));
        }
        let fewest = reuse.fewest_calls(component, &baseline, fewest);
        let expanded = reuse.expand(component.inputs.len(), &fewest);
        entries[index] = format!(
            "{{\"name\":{},\"label\":{},\"description\":{},\"inputs\":{},\"complete\":{complete},\"points\":{},\"fewest\":{}}}",
            quote(&component.name),
            quote(component.call_name()),
            quote(component.description),
            array(component.inputs.iter().map(|input| quote(input))),
            array(options),
            variant(&reuse, component.inputs.len(), &expanded, &fewest),
        );
    }
    array(entries)
}

fn frontier(component: &Component, baseline: &Netlist) -> (Vec<Netlist>, bool) {
    let mut points = vec![Netlist {
        gates: baseline.gates.clone(),
        outputs: baseline.outputs.clone(),
        depth: baseline.depth,
        optimal: baseline.optimal,
    }];
    let Recipe::Exact { truth, .. } = component.recipe else {
        return (points, false);
    };
    let n = component.inputs.len();
    let target = TruthTable::from_fn(n, |row| truth(row, n));
    let min_depth = n.next_power_of_two().ilog2() as usize;
    let mut complete = true;
    let mut depth = baseline.depth;
    while depth > min_depth {
        depth -= 1;
        let (point, finished) = find_bounded(target, GATE_LIMIT, depth, WORK_LIMIT);
        if let Some(circuit) = point {
            points.push(Netlist {
                gates: circuit.gates,
                outputs: vec![("Y", circuit.output)],
                depth: circuit.depth,
                optimal: finished,
            });
            depth = circuit.depth;
        } else {
            complete &= (1 << depth) - 1 <= GATE_LIMIT;
        }
        complete &= finished;
    }
    (points, complete)
}

fn variant(
    reuse: &ReuseCatalog<'_>,
    inputs: usize,
    point: &Netlist,
    description: &Description<'_>,
) -> String {
    let expanded = reuse.expand(inputs, description);
    format!(
        "{{\"gates\":{},\"depth\":{},\"certified\":{},\"calls\":{},\"callsMinimum\":{},\"primitive\":{},\"blocks\":{}}}",
        expanded.gates.len(),
        expanded.depth,
        point.optimal && expanded.gates.len() == point.gates.len() && expanded.depth == point.depth,
        description.calls.len(),
        description.minimum_calls,
        graph(
            expanded.gates.iter().enumerate().map(|(index, gate)| {
                node(
                    &gate.kind.to_string(),
                    [Some(gate.left), gate.right].into_iter().flatten(),
                    [inputs + index],
                )
            }),
            &expanded.outputs,
        ),
        graph(
            description.calls.iter().map(|call| node(
                call.name,
                call.inputs.iter().copied(),
                call.outputs.iter().copied()
            )),
            &description.outputs,
        ),
    )
}

fn node(
    name: &str,
    inputs: impl IntoIterator<Item = usize>,
    outputs: impl IntoIterator<Item = usize>,
) -> String {
    format!(
        "{{\"name\":{},\"inputs\":{},\"outputs\":{}}}",
        quote(name),
        array(inputs.into_iter().map(|wire| wire.to_string())),
        array(outputs.into_iter().map(|wire| wire.to_string())),
    )
}

fn graph(nodes: impl IntoIterator<Item = String>, outputs: &[(&str, usize)]) -> String {
    format!(
        "{{\"nodes\":{},\"outputs\":{}}}",
        array(nodes),
        array(
            outputs
                .iter()
                .map(|(name, wire)| format!("[{},{}]", quote(name), wire))
        ),
    )
}

fn array(entries: impl IntoIterator<Item = String>) -> String {
    format!("[{}]", entries.into_iter().collect::<Vec<_>>().join(","))
}

fn quote(value: &str) -> String {
    let mut result = String::from("\"");
    for character in value.chars() {
        match character {
            '"' => result.push_str("\\\""),
            '\\' => result.push_str("\\\\"),
            c if c.is_control() => write!(&mut result, "\\u{:04x}", c as u32).unwrap(),
            c => result.push(c),
        }
    }
    result.push('"');
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tradeoff_has_two_certified_points() {
        let components = components();
        let target = components.iter().find(|c| c.name == "OR-AND4").unwrap();
        let (points, complete) = frontier(target, &target.build());
        assert!(complete);
        assert_eq!(
            points
                .iter()
                .map(|point| (point.gates.len(), point.depth, point.optimal))
                .collect::<Vec<_>>(),
            [(4, 4, true), (5, 3, true)]
        );
    }
}
