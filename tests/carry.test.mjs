import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const catalog = JSON.parse(readFileSync(new URL("../docs/catalog.json", import.meta.url), "utf8"));
const entries = new Map(catalog.map((component) => [component.label, component]));
const blockCircuit = (component) => [...component.points, ...component.kept].find((point) => point.block);

function evaluate(graph, inputs) {
  const wires = [...inputs];
  let gateCount = 0;
  for (const node of graph.nodes) {
    const pins = node.inputs.map((wire) => wires[wire]);
    const [left, right] = pins;
    let outputs;
    if (node.name === "NOT" || node.name === "NAND" || node.name === "NOR") {
      const value = node.name === "NOT" ? !left.value
        : node.name === "NAND" ? !(left.value && right.value)
        : !(left.value || right.value);
      outputs = [{ value, depth: Math.max(...pins.map((pin) => pin.depth)) + 1 }];
      gateCount++;
    } else {
      const expanded = evaluate(blockCircuit(entries.get(node.name)).primitive, pins);
      outputs = expanded.outputs.map(([, signal]) => signal);
      gateCount += expanded.gateCount;
    }
    node.outputs.forEach((wire, index) => { wires[wire] = outputs[index]; });
  }
  return { outputs: graph.outputs.map(([name, wire]) => [name, wires[wire]]), gateCount };
}

test("carry lookahead computes every carry for both values of CIN", () => {
  const constructions = [[5, 4], [13, 4], [22, 6], [35, 6]];
  // The two-call circuits join the frontier. Where they beat the construction, it stays off it.
  const plotted = [
    { points: [[5, 4]], kept: [] },
    { points: [[10, 7], [13, 4]], kept: [] },
    { points: [[18, 6]], kept: [[22, 6]] },
    { points: [[26, 6]], kept: [[35, 6]] },
  ];
  const coordinates = (points) => points.map((point) => [point.gates, point.depth]);
  for (let width = 1; width <= 4; width++) {
    const component = entries.get(`CLA${width}`);
    const bitPins = Array.from({ length: width }, (_, bit) => [`A${bit}`, `B${bit}`]).flat();
    assert.deepEqual(component.inputs, ["CIN", ...bitPins]);
    const construction = blockCircuit(component);
    assert.deepEqual([construction.gates, construction.depth], constructions[width - 1]);
    assert.equal(component.complete, width === 1);
    assert.deepEqual(coordinates(component.points), plotted[width - 1].points);
    assert.deepEqual(coordinates(component.kept), plotted[width - 1].kept);
    for (const point of component.kept) assert.equal(point.purpose, "Carry-in through two gates");
    if (width >= 2) {
      const { calls, callsMinimum, blocks } = component.fewest;
      assert.deepEqual(component.points[0], component.fewest);
      assert.deepEqual([calls, callsMinimum], [2, true]);
      assert.deepEqual(blocks.nodes.map((node) => node.name), [["MAJ3", "MAJ3"], ["CLA2", "CLA1"], ["CLA2", "CLA2"]][width - 2]);
    }

    const launch = 100;
    const lateCarry = component.inputs.map((pin) => ({ value: false, depth: pin === "CIN" ? launch : 0 }));
    const { outputs } = evaluate(construction.primitive, lateCarry);
    assert.deepEqual(outputs.map(([, signal]) => signal.depth), Array(width).fill(launch + 2));

    const limit = 1 << width;
    for (const variant of [...component.points, ...component.kept, component.fewest]) {
      for (let a = 0; a < limit; a++) {
        for (let b = 0; b < limit; b++) {
          for (const cin of [0, 1]) {
            const bits = [cin];
            const expected = [];
            for (let bit = 0; bit < width; bit++) {
              bits.push((a >> bit) & 1, (b >> bit) & 1);
              const threshold = 1 << (bit + 1);
              const mask = threshold - 1;
              expected.push([`C${bit + 1}`, (a & mask) + (b & mask) + cin >= threshold]);
            }
            const inputs = bits.map((bit) => ({ value: Boolean(bit), depth: 0 }));
            const message = `${component.name} with A=${a}, B=${b}, CIN=${cin}`;
            const primitive = evaluate(variant.primitive, inputs);
            const blocks = evaluate(variant.blocks, inputs);
            assert.deepEqual(primitive.outputs.map(([name, signal]) => [name, signal.value]), expected, message);
            assert.deepEqual(blocks, primitive, message);
            assert.equal(primitive.gateCount, variant.gates, message);
            assert.equal(Math.max(...primitive.outputs.map(([, signal]) => signal.depth)), variant.depth, message);
          }
        }
      }
    }
  }
});
