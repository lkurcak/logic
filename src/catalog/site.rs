use std::{collections::HashSet, fmt::Write as _};

use super::{
    Component, Netlist, Recipe, components,
    reuse::{Description, ReuseCatalog},
};
use crate::search::{TruthTable, find_bounded, find_ties, small, wiring_class_key};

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
            // Keep the carry-in paths of the lookahead construction in the frontier view.
            let display = if component.name.starts_with("CLA") {
                reuse.group(component, &point)
            } else {
                reuse.describe(component, &point)
            };
            if display.rank() < fewest.rank() {
                fewest = display.clone();
            }
            options.push(point_variant(&reuse, component, &point, &display));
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

fn point_variant(
    reuse: &ReuseCatalog<'_>,
    component: &Component,
    point: &Netlist,
    display: &Description<'_>,
) -> String {
    let input_count = component.inputs.len();
    let mut entry = variant(reuse, input_count, point, display);
    let Recipe::Exact { truth, .. } = component.recipe else {
        return entry;
    };
    if !point.optimal || point.gates.is_empty() {
        return entry;
    }

    let target = TruthTable::from_fn(input_count, |row| truth(row, input_count));
    let (ties, complete) = find_ties(target, point.gates.len(), point.depth, WORK_LIMIT);
    let displayed = reuse.expand(input_count, display);
    let symmetries = target.input_symmetries();
    let mut represented = HashSet::from([wiring_class_key(
        &symmetries,
        &displayed.gates,
        displayed.outputs[0].1,
    )]);
    let alternatives = array(ties.into_iter().filter_map(|circuit| {
        if !represented.insert(wiring_class_key(
            &symmetries,
            &circuit.gates,
            circuit.output,
        )) {
            return None;
        }
        let alternative = Netlist {
            gates: circuit.gates,
            outputs: vec![("Y", circuit.output)],
            depth: circuit.depth,
            optimal: true,
        };
        let grouped = reuse.group(component, &alternative);
        Some(variant(reuse, input_count, &alternative, &grouped))
    }));
    entry.pop();
    write!(
        entry,
        ",\"alternatives\":{alternatives},\"alternativesComplete\":{complete}}}"
    )
    .unwrap();
    entry
}

fn frontier(component: &Component, baseline: &Netlist) -> (Vec<Netlist>, bool) {
    if let Recipe::SmallExact { faster, .. } = component.recipe {
        return (
            small_frontier(
                component,
                baseline,
                faster.map(|build| component.construct(build)),
            ),
            true,
        );
    }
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

fn small_frontier(
    component: &Component,
    baseline: &Netlist,
    faster: Option<Netlist>,
) -> Vec<Netlist> {
    let input_count = component.inputs.len();
    let targets = baseline.truth_tables(input_count);
    if let Some(point) = &faster {
        assert!(point.truth_tables(input_count) == targets);
    }
    let mut points = vec![baseline.clone()];
    let mut depth = baseline.depth;
    let mut min_gates = baseline.gates.len() + 1;
    while let Some(bound) = depth.checked_sub(1) {
        let preferred = faster.as_ref().filter(|point| point.depth <= bound);
        // Separate formulas for all outputs can fit in this many gates.
        let cap = preferred.map_or(targets.len() * ((1 << bound) - 1), |point| {
            point.gates.len()
        });
        let Some((gates, outputs)) =
            (min_gates..=cap).find_map(|size| small::find(&targets, size, bound))
        else {
            break;
        };
        let mut point = baseline.with_wiring(input_count, gates, outputs);
        if let Some(preferred) = preferred
            && (preferred.gates.len(), preferred.depth) == (point.gates.len(), point.depth)
        {
            point = preferred.clone();
            point.optimal = true;
        }
        depth = point.depth;
        min_gates = point.gates.len() + 1;
        points.push(point);
    }
    points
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
    use crate::search::{Gate, Kind, wiring_key};

    #[test]
    fn nand4_alternatives_include_parallel_nands() {
        let target = TruthTable::from_fn(4, |row| row != 15);
        let (ties, complete) = find_ties(target, 4, 3, WORK_LIMIT);
        let expected = [
            Gate {
                kind: Kind::Nand,
                left: 0,
                right: Some(1),
            },
            Gate {
                kind: Kind::Nand,
                left: 2,
                right: Some(3),
            },
            Gate {
                kind: Kind::Nor,
                left: 4,
                right: Some(5),
            },
            Gate {
                kind: Kind::Not,
                left: 6,
                right: None,
            },
        ];
        let keys: HashSet<_> = ties
            .iter()
            .map(|circuit| wiring_key(0..4, &circuit.gates, circuit.output))
            .collect();
        assert!(complete);
        assert_eq!(ties.len(), 39);
        assert_eq!(keys.len(), ties.len());
        assert!(keys.contains(&wiring_key(0..4, &expected, 7)));

        let symmetries = target.input_symmetries();
        let classes: HashSet<_> = ties
            .iter()
            .map(|circuit| wiring_class_key(&symmetries, &circuit.gates, circuit.output))
            .collect();
        assert_eq!(symmetries.len(), 24);
        assert_eq!(classes.len(), 4);
        let parallel = wiring_class_key(&symmetries, &expected, 7);
        assert!(classes.contains(&parallel));
        let ordinary = crate::search::find_optimal(target, 4).unwrap();
        assert_ne!(
            wiring_class_key(&symmetries, &ordinary.gates, ordinary.output),
            parallel
        );
    }

    #[test]
    fn input_symmetries_preserve_noninterchangeable_pins() {
        let aoi21 = TruthTable::from_fn(3, |row| row & 3 != 3 && row & 4 == 0);
        assert_eq!(aoi21.input_symmetries(), [vec![0, 1, 2], vec![1, 0, 2]]);
    }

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

    #[test]
    fn decoders_have_complete_certified_frontiers() {
        let components = components();
        for (name, expected) in [
            ("DECODER2", &[(5, 2)][..]),
            ("DECODER2-EN", &[(6, 4), (7, 3)][..]),
        ] {
            let decoder = components
                .iter()
                .find(|component| component.name == name)
                .unwrap();
            let (points, complete) = frontier(decoder, &decoder.build());
            assert!(complete);
            assert!(points.iter().all(|point| point.optimal));
            assert_eq!(
                points
                    .iter()
                    .map(|point| (point.gates.len(), point.depth))
                    .collect::<Vec<_>>(),
                expected,
            );
        }
    }
}
