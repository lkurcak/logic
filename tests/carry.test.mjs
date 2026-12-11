import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const catalog = JSON.parse(readFileSync(new URL("../docs/catalog.json", import.meta.url), "utf8"));
const entries = new Map(catalog.map((component) => [component.label, component]));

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
      const block = entries.get(node.name);
      const implementation = node.implementation ? block.implementations[node.implementation]
        : (block.implementation ?? block.points[0]);
      const expanded = evaluate(implementation.primitive, pins);
      outputs = expanded.outputs.map(([, signal]) => signal);
      gateCount += expanded.gateCount;
    }
    node.outputs.forEach((wire, index) => { wires[wire] = outputs[index]; });
  }
  return { outputs: graph.outputs.map(([name, wire]) => [name, wires[wire]]), gateCount };
}

test("carry lookahead computes every carry for both values of CIN", () => {
  const known = [[5, 4], [13, 4], [22, 6], [35, 6]];
  for (let width = 1; width <= 4; width++) {
    const component = entries.get(`CLA${width}`);
    const bitPins = Array.from({ length: width }, (_, bit) => [`A${bit}`, `B${bit}`]).flat();
    assert.deepEqual(component.inputs, ["CIN", ...bitPins]);
    const baseline = component.implementation ?? component.points[0];
    assert.deepEqual([baseline.gates, baseline.depth], known[width - 1]);
    assert.equal(component.complete, width === 1);
    if (width >= 3) {
      const { calls, callsMinimum, gates, depth, blocks } = component.fewest;
      assert.deepEqual([calls, callsMinimum, gates, depth], [2, true, width === 3 ? 18 : 26, 6]);
      assert.deepEqual(blocks.nodes.map((node) => node.name), ["CLA2", width === 3 ? "CLA1" : "CLA2"]);
    }

    const launch = 100;
    const lateCarry = component.inputs.map((pin) => ({ value: false, depth: pin === "CIN" ? launch : 0 }));
    const { outputs } = evaluate(component.points[0].primitive, lateCarry);
    assert.deepEqual(outputs.map(([, signal]) => signal.depth), Array(width).fill(launch + 2));

    const limit = 1 << width;
    for (const variant of [...component.points, component.fewest]) {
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
