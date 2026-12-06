mod catalog;
mod search;

use std::process::ExitCode;

use catalog::{Component, components, reuse::ReuseCatalog};

const USAGE: &str = "Usage: logic [--reuse] [list | all | COMPONENT ...]\n\
    logic list                   List available components\n\
    logic all                    Print all circuits\n\
    logic OR5 MUX2 FULL-ADDER     Look up circuits by name\n\
    logic export                 Export the website catalog as JSON\n\
    logic --reuse OR5            Search for fewer component calls\n\
    logic                        Print OR3, OR4, and OR5";

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let catalog = components();

    let (reuse, args) = if let [option, rest @ ..] = args.as_slice()
        && option == "--reuse"
    {
        (Some(ReuseCatalog::new(&catalog)), rest)
    } else {
        (None, args.as_slice())
    };

    match args {
        [arg] if arg == "export" => println!("{}", catalog::site::export()),
        [arg] if arg == "-h" || arg == "--help" => println!("{USAGE}"),
        [arg] if arg == "list" => {
            for component in &catalog {
                println!("{:<12} {}", component.name, component.description);
            }
        }
        [arg] if arg == "all" => {
            for component in &catalog {
                print_component(component, reuse.as_ref());
            }
        }
        _ => {
            let names: Vec<_> = if args.is_empty() {
                vec!["OR3", "OR4", "OR5"]
            } else {
                args.iter().map(String::as_str).collect()
            };
            let mut selected = Vec::new();
            for name in names {
                let key = name.replace('_', "-");
                let Some(component) = catalog.iter().find(|entry| {
                    entry.name.eq_ignore_ascii_case(&key)
                        || entry.inputs.len() == 2 && entry.call_name().eq_ignore_ascii_case(&key)
                }) else {
                    eprintln!("Unknown component '{name}'. Run 'logic list' for available names.");
                    return ExitCode::FAILURE;
                };
                selected.push(component);
            }
            for component in selected {
                print_component(component, reuse.as_ref());
            }
        }
    }

    ExitCode::SUCCESS
}

fn print_component(component: &Component, reuse: Option<&ReuseCatalog<'_>>) {
    let circuit = component.build();
    let status = if circuit.optimal {
        "optimal"
    } else {
        "construction"
    };
    if let Some(reuse) = reuse {
        let description = reuse.describe(component, &circuit);
        println!(
            "{}: {} gates, depth {} ({status}), {} calls ({})",
            component.name,
            description.gates,
            description.depth,
            description.calls.len(),
            if description.minimum_calls {
                "minimum"
            } else {
                "best found"
            },
        );
        println!("  inputs = {}", component.inputs.join(", "));
        let signal = |wire| signal_name(component.inputs, wire);
        for call in &description.calls {
            let outputs = call
                .outputs
                .iter()
                .map(|&wire| signal(wire))
                .collect::<Vec<_>>()
                .join(", ");
            let inputs = call
                .inputs
                .iter()
                .map(|&wire| signal(wire))
                .collect::<Vec<_>>()
                .join(", ");
            println!("  {outputs} = {}({inputs})", call.name);
        }
        for (name, wire) in description.outputs {
            println!("  {name} = {}", signal(wire));
        }
        println!();
        return;
    }
    println!(
        "{}: {} gates, depth {} ({status})",
        component.name,
        circuit.gates.len(),
        circuit.depth
    );
    println!("  inputs = {}", component.inputs.join(", "));
    let signal = |wire| signal_name(component.inputs, wire);
    for (index, gate) in circuit.gates.iter().enumerate() {
        let output = signal(component.inputs.len() + index);
        let left = signal(gate.left);
        if let Some(right) = gate.right {
            println!("  {output} = {}({left}, {})", gate.kind, signal(right));
        } else {
            println!("  {output} = {}({left})", gate.kind);
        }
    }
    for (name, wire) in circuit.outputs {
        println!("  {name} = {}", signal(wire));
    }
    println!();
}

fn signal_name(inputs: &[&str], wire: usize) -> String {
    if let Some(name) = inputs.get(wire) {
        (*name).to_owned()
    } else {
        format!("g{}", wire - inputs.len() + 1)
    }
}
