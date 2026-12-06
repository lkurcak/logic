const GATE_HEIGHT = 28;
const COLUMN_GAP = 58;
const PADDING = 17;
const SYMMETRIC = /^(AND|NAND|OR|NOR|XOR|XNOR)\d*$|^MAJ3$/;

export function layoutCircuit(graph, inputNames) {
  const sources = new Map();
  const columns = [[]];
  const edges = [];

  function addNode(name, inputs, outputs, level) {
    const node = {
      name, inputs, outputs, level,
      width: Math.max(34, 7 * name.length + 13),
      incoming: [], outgoing: [],
    };
    (columns[level] ??= []).push(node);
    inputs.forEach((wire, pin) => {
      const source = sources.get(wire);
      const vertices = [source];
      for (let layer = source.node.level + 1; layer < level; layer++) {
        const waypoint = { width: 0, level: layer, incoming: [], outgoing: [] };
        columns[layer].push(waypoint);
        vertices.push({ node: waypoint, pin: 0 });
      }
      vertices.push({ node, pin });
      for (let index = 1; index < vertices.length; index++) {
        const from = vertices[index - 1];
        const to = vertices[index];
        const segment = { from, to };
        from.node.outgoing.push(segment);
        to.node.incoming.push(segment);
      }
      edges.push({ wire, vertices });
    });
    outputs.forEach((wire, pin) => sources.set(wire, { node, pin }));
  }

  inputNames.forEach((name, wire) => addNode(name, [], [wire], 0));
  for (const { name, inputs, outputs } of graph.nodes) {
    const level = Math.max(...inputs.map((wire) => sources.get(wire).node.level)) + 1;
    addNode(name, inputs, outputs, level);
  }
  const last = columns.length;
  graph.outputs.forEach(([name, wire]) => addNode(name, [wire], [], last));

  orderLayers(columns);

  const tallest = Math.max(...columns.map((column) => column.reduce((height, node) => height + slotHeight(node), 0)));
  const height = Math.max(220, tallest + 2 * PADDING);
  const widths = columns.map((column) => Math.max(24, ...column.map((node) => node.width)));
  const naturalWidth = 2 * PADDING + widths.reduce((a, b) => a + b, 0) + last * COLUMN_GAP;
  const width = Math.max(310, naturalWidth);
  const gap = COLUMN_GAP + (width - naturalWidth) / last;
  let left = PADDING;
  for (const [level, column] of columns.entries()) {
    const colWidth = widths[level];
    const slots = column.reduce((total, node) => total + slotHeight(node), 0);
    const spacing = (height - slots) / (column.length + 1);
    let top = spacing;
    for (const node of column) {
      node.x = left + colWidth / 2;
      node.y = top + slotHeight(node) / 2;
      node.left = left;
      node.right = left + colWidth;
      top += slotHeight(node) + spacing;
    }
    left += colWidth + gap;
  }

  return {
    width, height,
    nodes: columns.flat().filter((node) => node.width).map((node) => ({
      name: node.name, inputs: node.inputs, outputs: node.outputs,
      isCall: node.level > 0 && node.level < last,
      x: node.x, y: node.y, width: node.width, height: GATE_HEIGHT,
    })),
    edges: edges.map(route),
  };
}

function slotHeight(node) {
  return node.width ? 38 : 14;
}

function orderLayers(columns) {
  function rank() {
    columns.forEach((column) => column.forEach((node, index) => { node.rank = index; }));
    for (const column of columns) {
      for (const node of column) {
        if (!SYMMETRIC.test(node.name ?? "")) continue;
        // These gates keep the same meaning when their input pins are swapped.
        const ordered = [...node.incoming].sort((a, b) => endpoint(a.from, "outputs") - endpoint(b.from, "outputs"));
        ordered.forEach((edge, pin) => { edge.to.visualPin = pin; });
      }
    }
  }

  function endpoint(vertex, direction) {
    const count = vertex.node[direction]?.length || 1;
    return vertex.node.rank + ((vertex.visualPin ?? vertex.pin) + 1) / (count + 1) - 0.5;
  }

  function between(left) {
    const segments = columns[left].flatMap((node) => node.outgoing);
    let count = 0;
    for (const [index, a] of segments.entries()) {
      for (const b of segments.slice(index + 1)) {
        const before = endpoint(a.from, "outputs") - endpoint(b.from, "outputs");
        const after = endpoint(a.to, "inputs") - endpoint(b.to, "inputs");
        if (before * after < 0) count++;
      }
    }
    return count;
  }

  rank();
  let best = columns.map((column) => [...column]);
  const crossingCount = () => columns.slice(0, -1).reduce((total, _, index) => total + between(index), 0);
  let score = crossingCount();

  // Alternate which neighboring layer guides the sort. Keep the best pass
  // because improving one boundary can make the next boundary worse.
  for (let pass = 0; pass < 8 && score > 0; pass++) {
    const forward = pass % 2 === 0;
    for (let step = 1; step < columns.length - 1; step++) {
      const level = forward ? step : columns.length - 1 - step;
      const column = columns[level];
      const weights = new Map(column.map((node) => {
        const links = forward ? node.incoming : node.outgoing;
        const neighbors = links.map((edge) => forward ? endpoint(edge.from, "outputs") : endpoint(edge.to, "inputs"));
        const average = neighbors.length ? neighbors.reduce((a, b) => a + b, 0) / neighbors.length : node.rank;
        return [node, average];
      }));
      column.sort((a, b) => weights.get(a) - weights.get(b));
      rank();
    }
    const candidate = crossingCount();
    if (candidate < score) {
      score = candidate;
      best = columns.map((column) => [...column]);
    }
  }

  best.forEach((column, level) => { columns[level] = column; });
  rank();
  // Refine each layer locally without giving up the improvements from the sweeps.
  for (let pass = 0; pass < 2; pass++) {
    for (let level = 1; level < columns.length - 1; level++) {
      const column = columns[level];
      for (let index = 0; index + 1 < column.length; index++) {
        const previous = between(level - 1) + between(level);
        const first = column[index];
        const second = column[index + 1];
        column[index] = second;
        column[index + 1] = first;
        rank();
        if (between(level - 1) + between(level) >= previous) {
          column[index] = first;
          column[index + 1] = second;
          rank();
        }
      }
    }
  }
}

function portOffset(pin, count) {
  return (pin - (count - 1) / 2) * Math.min(7, 23 / Math.max(1, count - 1));
}

function route({ wire, vertices }) {
  const source = vertices[0];
  const target = vertices.at(-1);
  let x = source.node.x + source.node.width / 2;
  let y = source.node.y + portOffset(source.pin, source.node.outputs.length);
  const start = [x, y];
  const segments = [];
  for (const vertex of vertices.slice(1)) {
    const from = vertices[segments.length].node;
    const to = vertex.node;
    const nextY = to.y + (vertex === target ? portOffset(vertex.visualPin ?? vertex.pin, to.inputs.length) : 0);
    const end = vertex === target ? to.x - to.width / 2 : to.right;
    // Curves cross between columns. Within a column each wire stays in its
    // own track, so a connection can't pass through another gate.
    segments.push({ x, y, right: from.right, left: to.left, end, nextY });
    x = end;
    y = nextY;
  }
  return { wire, start, segments };
}

export function wirePath(edge) {
  let path = "M" + edge.start.join(",");
  for (const { y, right, left, end, nextY } of edge.segments) {
    const bend = (right + left) / 2;
    path += "H" + right + "C" + bend + "," + y + " " + bend + "," + nextY + " " + left + "," + nextY + "H" + end;
  }
  return path;
}
