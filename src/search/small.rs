use super::{Gate, Kind, TruthTable, Wiring};

/// Search a small multi-output circuit, sorting gates by arrival depth and
/// then by truth table. Replacement by a no-later equivalent signal preserves
/// every output and can only reduce the gate count.
pub fn find(targets: &[TruthTable], gate_limit: usize, depth_limit: usize) -> Option<Wiring> {
    let target = targets[0];
    assert!(target.input_count <= 4);
    let mut search = Search {
        mask: target.mask as u16,
        depth_limit,
        targets: targets.iter().map(|target| target.bits as u16).collect(),
        signals: target
            .input_tables()
            .iter()
            .map(|input| (0, input.bits as u16))
            .collect(),
        present: vec![false; 1 << (1 << target.input_count)],
        gates: Vec::new(),
    };
    for &(_, truth) in &search.signals {
        search.present[truth as usize] = true;
    }
    search.visit(gate_limit).then(|| {
        let outputs = search
            .targets
            .iter()
            .map(|target| {
                search
                    .signals
                    .iter()
                    .position(|&(_, truth)| truth == *target)
                    .unwrap()
            })
            .collect();
        (search.gates, outputs)
    })
}

struct Search {
    mask: u16,
    depth_limit: usize,
    targets: Vec<u16>,
    signals: Vec<(usize, u16)>,
    present: Vec<bool>,
    gates: Vec<Gate>,
}

impl Search {
    fn visit(&mut self, remaining: usize) -> bool {
        let mut missing_targets = self
            .targets
            .iter()
            .copied()
            .filter(|&truth| !self.present[truth as usize]);
        let first = missing_targets.next();
        let missing = usize::from(first.is_some()) + missing_targets.count();
        if missing == 0 || missing > remaining {
            return missing == 0;
        }
        if remaining == 1 {
            return self.finish(first.unwrap());
        }

        let last = self.gates.last().map(|_| *self.signals.last().unwrap());
        let mut generated_at_last_depth = [false; 256];
        for left in 0..self.signals.len() {
            let (left_depth, a) = self.signals[left];
            for right in left..self.signals.len() {
                let (right_depth, b) = self.signals[right];
                let depth = left_depth.max(right_depth) + 1;
                if depth > self.depth_limit || last.is_some_and(|(previous, _)| depth < previous) {
                    continue;
                }

                let first = if left == right { Kind::Not } else { Kind::Nand };
                let gates = [
                    (first, self.mask ^ (a & b)),
                    (Kind::Nor, self.mask ^ (a | b)),
                ];
                for &(kind, truth) in &gates[..1 + usize::from(left != right)] {
                    let signal = (depth, truth);
                    if self.present[truth as usize]
                        || last.is_some_and(|last| signal <= last)
                        || ((remaining == missing || depth == self.depth_limit)
                            && !self.targets.contains(&truth))
                    {
                        continue;
                    }
                    if last.is_some_and(|(previous, _)| depth == previous)
                        && generated_at_last_depth
                            .get_mut(truth as usize)
                            .is_some_and(|seen| std::mem::replace(seen, true))
                    {
                        continue;
                    }
                    self.present[truth as usize] = true;
                    self.signals.push(signal);
                    self.gates.push(Gate {
                        kind,
                        left,
                        right: (left != right).then_some(right),
                    });
                    if self.visit(remaining - 1) {
                        return true;
                    }
                    self.gates.pop();
                    self.signals.pop();
                    self.present[truth as usize] = false;
                }
            }
        }
        false
    }

    fn finish(&mut self, wanted: u16) -> bool {
        let complement = self.mask ^ wanted;
        for (left, &(left_depth, a)) in self.signals.iter().enumerate() {
            if left_depth >= self.depth_limit {
                continue;
            }
            if a == complement {
                self.signals.push((left_depth + 1, wanted));
                self.gates.push(Gate {
                    kind: Kind::Not,
                    left,
                    right: None,
                });
                return true;
            }
            for (right, &(right_depth, b)) in self.signals.iter().enumerate().skip(left + 1) {
                if right_depth >= self.depth_limit {
                    continue;
                }
                let kind = if a & b == complement {
                    Kind::Nand
                } else if a | b == complement {
                    Kind::Nor
                } else {
                    continue;
                };
                self.signals.push((left_depth.max(right_depth) + 1, wanted));
                self.gates.push(Gate {
                    kind,
                    left,
                    right: Some(right),
                });
                return true;
            }
        }
        false
    }
}
