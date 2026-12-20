import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

import { layoutCircuit } from "../docs/layout.js";

const catalog = JSON.parse(readFileSync(new URL("../docs/catalog.json", import.meta.url), "utf8"));
const overlaps = (aStart, aEnd, bStart, bEnd) => Math.max(aStart, bStart) < Math.min(aEnd, bEnd);

test("wires stay outside gate interiors in every exported view", () => {
  for (const component of catalog) {
    const points = [...component.points, ...component.kept].flatMap((point) => [point, ...(point.alternatives ?? [])]);
    for (const variant of [...points, component.fewest]) {
      for (const graph of [variant.primitive, variant.blocks]) {
        const { edges, nodes } = layoutCircuit(graph, component.inputs);
        for (const edge of edges) {
          for (const { x, y, right, left, end, nextY } of edge.segments) {
            assert.ok(x <= right && right < left && left <= end, component.name);
            for (const node of nodes) {
              const x0 = node.x - node.width / 2;
              const x1 = node.x + node.width / 2;
              const y0 = node.y - node.height / 2;
              const y1 = node.y + node.height / 2;
              const leavesThroughGate = y0 < y && y < y1 && overlaps(x, right, x0, x1);
              const entersThroughGate = y0 < nextY && nextY < y1 && overlaps(left, end, x0, x1);
              const gutterContainsGate = overlaps(right, left, x0, x1);
              assert.ok(!(leavesThroughGate || entersThroughGate || gutterContainsGate), component.name + " " + node.name);
            }
          }
        }
      }
    }
  }
});

test("reorders independent gates to avoid crossing parallel wires", () => {
  const graph = {
    nodes: [
      { name: "NOT", inputs: [1], outputs: [2] },
      { name: "NOT", inputs: [0], outputs: [3] },
    ],
    outputs: [["Y0", 3], ["Y1", 2]],
  };
  const { nodes, edges } = layoutCircuit(graph, ["A", "B"]);
  const gate = (wire) => nodes.find((node) => node.outputs[0] === wire);
  assert.ok(gate(3).y < gate(2).y);
  assert.ok(edges.every(({ segments }) => segments.length === 1));
});

test("uses flexible pin order only for symmetric gates", () => {
  function inputsAtGate(name) {
    const graph = {
      nodes: [{ name, inputs: [1, 0], outputs: [2] }],
      outputs: [["Y", 2]],
    };
    return layoutCircuit(graph, ["A", "B"]).edges
      .filter(({ wire }) => wire < 2)
      .sort((a, b) => a.wire - b.wire)
      .map(({ segments }) => segments.at(-1).nextY);
  }
  const [nandA, nandB] = inputsAtGate("NAND");
  assert.ok(nandA < nandB);
  const [impliesA, impliesB] = inputsAtGate("IMPLIES");
  assert.ok(impliesA > impliesB);
});
