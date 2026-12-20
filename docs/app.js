import { layoutCircuit, wirePath } from "./layout.js";

const $ = (id) => document.getElementById(id);
const svgNS = "http://www.w3.org/2000/svg";
const select = { component: null, option: 0, wiring: 0, mode: "blocks", inputs: [] };
let catalog = [];

function html(tag, text, properties = {}) {
  const element = document.createElement(tag);
  Object.assign(element, properties);
  if (text !== null) element.textContent = text;
  return element;
}

function svg(tag, attributes = {}, text = null) {
  const element = document.createElementNS(svgNS, tag);
  for (const [name, value] of Object.entries(attributes)) element.setAttribute(name, value);
  if (text !== null) element.textContent = text;
  return element;
}

// The frontier, then the points the fewest-calls circuit beats, then that circuit.
function variants() {
  const { points, kept, fewest } = select.component;
  return [...points, ...kept, fewest];
}

function role(index) {
  const { points, kept } = select.component;
  if (index < points.length) return "frontier";
  return index < points.length + kept.length ? "kept" : "fewest";
}

function currentPoint() {
  return variants()[select.option];
}

function current() {
  const point = currentPoint();
  return select.wiring === 0 ? point : point.alternatives[select.wiring - 1];
}

function componentHref(component) {
  return "#" + encodeURIComponent(component.label ?? component.name);
}

function calledComponent(name, arity) {
  return catalog.find((part) =>
    part.inputs.length === arity && (part.label === name || part.name === name || part.name === name + arity)
  );
}

// The catalog circuit, which a call to the component expands into.
function blockCircuit(component) {
  return [...component.points, ...component.kept].find((point) => point.block);
}

function setComponent(component, updateHash) {
  select.component = component;
  select.option = 0;
  select.wiring = 0;
  select.inputs = component.inputs.map(() => false);
  if (updateHash) history.replaceState(null, "", componentHref(component));
  renderCatalog();
  const label = component.label ?? component.name;
  $("name").textContent = label;
  document.title = label + " · Logic Atlas";
  $("description").textContent = component.description;
  $("pins").replaceChildren(...component.inputs.map((pin) => html("span", pin)));
  $("coverage").textContent = component.complete ? "Complete frontier" : "Known points";
  $("coverage").dataset.partial = !component.complete;
  $("coverage").title = component.complete
    ? "Every non-dominated primitive gate count and depth was found."
    : "The search did not establish the entire primitive frontier for this component.";
  renderOptions();
  renderAlternatives();
  renderCircuit();
}

function renderCatalog() {
  const filter = $("filter").value.trim().toLowerCase().replaceAll("_", "-");
  const matches = catalog.filter((c) => (c.name + " " + c.description).toLowerCase().includes(filter));
  $("count").textContent = filter ? matches.length + " / " + catalog.length : catalog.length;
  const buttons = matches.map((component) => {
    const button = html("button", component.label ?? component.name, { type: "button", title: component.description });
    if (component === select.component) button.setAttribute("aria-current", "true");
    button.addEventListener("click", () => {
      setComponent(component, true);
      $("components").querySelector('[aria-current="true"]')?.focus({ preventScroll: true });
    });
    return button;
  });
  $("components").replaceChildren(...(buttons.length ? buttons : [html("p", "No matches")]));
}

function renderOptions() {
  const { points } = select.component;
  const buttons = variants().map((point, index) => {
    const kind = role(index);
    let label = "Frontier circuit";
    if (kind === "fewest") label = "Fewest calls";
    else if (kind === "kept") label = point.purpose ?? "Construction";
    else if (index === 0) label = "Fewest gates";
    else if (index === points.length - 1) label = "Lowest depth";
    const button = html("button", null, { type: "button" });
    button.dataset.kind = kind;
    button.setAttribute("aria-pressed", index === select.option);
    const marker = html("span", { frontier: "●", kept: "■", fewest: "◆" }[kind], { className: "marker" });
    marker.setAttribute("aria-hidden", "true");
    button.append(marker, html("span", label), html("span", point.gates + " gates · depth " + point.depth, { className: "coordinates" }));
    button.addEventListener("click", () => choose(index, "list"));
    return button;
  });
  $("choices").replaceChildren(...buttons);
  drawPlot();
}

function choose(index, focus) {
  if (index !== select.option) select.wiring = 0;
  select.option = index;
  renderOptions();
  renderAlternatives();
  renderCircuit();
  const element = focus === "plot" ? $("plot").querySelectorAll(".point")[index] : $("choices").children[index];
  element.focus({ preventScroll: true });
}

function renderAlternatives() {
  const point = currentPoint();
  const alternatives = point.alternatives ?? [];
  const partial = point.alternativesComplete === false;
  $("alternatives").hidden = !partial && alternatives.length === 0;
  $("wiring-choice").hidden = alternatives.length === 0;
  $("wiring-status").textContent = partial ? "Partial list" : "";
  const total = alternatives.length + 1;
  $("wiring").replaceChildren(...[point, ...alternatives].map((wiring, index) => {
    const gates = wiring.primitive.nodes.map((node) => node.name).join(", ");
    return html("option", (index + 1) + " of " + total + " · " + gates, { value: index });
  }));
  $("wiring").value = select.wiring;
}

function drawPlot() {
  const { points } = select.component;
  const plotted = variants();
  const width = 370, height = 228, left = 44, right = 349, top = 20, bottom = 181;
  const xMax = Math.max(4, ...plotted.map((p) => p.gates + 1));
  const yMax = Math.max(4, ...plotted.map((p) => p.depth + 1));
  const x = (n) => left + n * (right - left) / xMax;
  const y = (n) => bottom - n * (bottom - top) / yMax;
  const chart = svg("svg", { viewBox: [0, 0, width, height].join(" "), role: "group", "aria-label": "Gate count versus depth" });
  for (let i = 0; i <= xMax; i++) {
    chart.append(svg("line", { x1: x(i), x2: x(i), y1: top, y2: bottom, class: "gridline" }));
    if (xMax <= 12 || i % 2 === 0) chart.append(svg("text", { x: x(i), y: bottom + 17, "text-anchor": "middle" }, i));
  }
  for (let i = 0; i <= yMax; i++) {
    chart.append(svg("line", { x1: left, x2: right, y1: y(i), y2: y(i), class: "gridline" }));
    chart.append(svg("text", { x: left - 12, y: y(i) + 4, "text-anchor": "end" }, i));
  }
  chart.append(
    svg("path", { d: "M" + left + " " + top + "V" + bottom + "H" + right, class: "axis", fill: "none" }),
    svg("text", { x: (left + right) / 2, y: 222, "text-anchor": "middle", class: "axis-title" }, "Primitive gates"),
    svg("text", { x: 13, y: (top + bottom) / 2, transform: "rotate(-90 13 " + (top + bottom) / 2 + ")", "text-anchor": "middle", class: "axis-title" }, "Depth"),
  );
  if (points.length > 1) {
    chart.append(svg("polyline", { points: points.map((point) => x(point.gates) + "," + y(point.depth)).join(" "), class: "frontier-line" }));
  }
  plotted.forEach((point, index) => {
    const kind = role(index);
    const px = x(point.gates);
    const py = y(point.depth);
    const overlap = kind === "fewest" && points.some((other) => other.gates === point.gates && other.depth === point.depth);
    const name = kind === "fewest" ? "Fewest calls"
      : kind === "kept" ? (point.purpose ?? "Construction") + ", off the frontier"
      : "Frontier circuit";
    const label = name + ", " + point.gates + " gates, depth " + point.depth;
    const marker = svg("g", { class: "point", role: "button", tabindex: 0, "aria-label": label, "aria-pressed": index === select.option });
    marker.append(svg("title", {}, label));
    if (kind === "fewest") {
      const offset = overlap ? 13 : 0;
      if (overlap) marker.append(svg("line", { x1: px + 6, y1: py - 6, x2: px + offset, y2: py - offset, stroke: "#aaa9d5" }));
      marker.append(svg("polygon", { points: "0,-7 7,0 0,7 -7,0", transform: "translate(" + (px + offset) + " " + (py - offset) + ")" }));
    } else if (kind === "kept") {
      marker.append(svg("rect", { x: px - 6, y: py - 6, width: 12, height: 12 }));
    } else {
      marker.append(svg("circle", { cx: px, cy: py, r: 7 }));
    }
    marker.addEventListener("click", () => choose(index, "plot"));
    marker.addEventListener("keydown", (event) => {
      if (event.key === " " || event.key === "Enter") {
        event.preventDefault();
        choose(index, "plot");
      }
    });
    chart.append(marker);
  });
  $("plot").replaceChildren(chart);
}

function play(graph, inputs) {
  const wires = [...inputs];
  for (const node of graph.nodes) {
    const pins = node.inputs.map((wire) => wires[wire]);
    let values;
    if (node.name === "NOT") values = [!pins[0]];
    else if (node.name === "NAND" && pins.length === 2) values = [!(pins[0] && pins[1])];
    else if (node.name === "NOR" && pins.length === 2) values = [!(pins[0] || pins[1])];
    else {
      const primitive = blockCircuit(calledComponent(node.name, pins.length)).primitive;
      const expanded = play(primitive, pins);
      values = primitive.outputs.map(([, wire]) => expanded[wire]);
    }
    node.outputs.forEach((wire, index) => { wires[wire] = values[index]; });
  }
  return wires;
}

function renderCircuit() {
  const variant = current();
  const graph = variant[select.mode];
  const values = play(graph, select.inputs);
  const kind = role(select.option);
  let proof = variant.certified ? "Proven primitive optimum at this depth" : "Best known at this depth";
  let title = {};
  if (kind === "fewest") {
    proof = variant.callsMinimum ? "Proven fewest calls" : "Fewest calls found";
    title = { title: "Reuse uses cheaper blocks across families or smaller arities within a family. Ties favor fewer gates, then lower depth." };
  } else if (kind === "kept") {
    proof = "Off the frontier";
    title = { title: "A frontier circuit has fewer gates at no greater depth." };
  }
  $("metrics").replaceChildren(
    html("span", variant.gates + " primitive gates"),
    html("span", "Depth " + variant.depth),
    html("span", variant.calls + " calls"),
    html("strong", proof, title),
  );
  drawCircuit(graph, values);
  drawStimulus(graph, values);
}

function drawStimulus(graph, values) {
  const controls = select.component.inputs.map((name, index) => {
    const value = select.inputs[index];
    const button = html("button", name + " " + Number(value), { type: "button" });
    button.setAttribute("aria-pressed", value);
    button.setAttribute("aria-label", "Toggle " + name + ", currently " + Number(value));
    button.onclick = () => {
      select.inputs[index] = !value;
      renderCircuit();
      $("stimulus").querySelectorAll("button")[index].focus({ preventScroll: true });
    };
    return button;
  });
  const result = html("div", null, { className: "signal-results" });
  for (const [name, wire] of graph.outputs) {
    const value = values[wire];
    result.append(html("output", name + " " + Number(value), { className: value ? "high" : "" }));
  }
  $("stimulus").replaceChildren(html("span", "Toggle inputs"), ...controls, result);
}

function drawCircuit(graph, values) {
  const { width, height, nodes, edges } = layoutCircuit(graph, select.component.inputs);
  const componentView = select.mode === "blocks";
  const diagram = svg("svg", { width, height, viewBox: [0, 0, width, height].join(" "), role: componentView ? "group" : "img", "aria-label": "Circuit wiring diagram" });
  const wires = svg("g");
  const gates = svg("g");
  // A subtle halo at crossings keeps separate wires visually distinct.
  for (const edge of edges) {
    const d = wirePath(edge);
    const path = svg("path", { d, class: values[edge.wire] ? "wire high" : "wire" });
    wires.append(svg("path", { d, class: "wire-halo" }), path);
  }

  for (const node of nodes) {
    const observed = node.outputs.length ? node.outputs : node.inputs;
    const active = observed.some((wire) => values[wire]);
    const group = svg("g");
    group.append(
      svg("title", {}, node.name),
      svg("rect", { x: node.x - node.width / 2, y: node.y - node.height / 2, width: node.width, height: node.height, rx: 5, class: active ? "gate high" : "gate" }),
      svg("text", { x: node.x, y: node.y + 4, "text-anchor": "middle" }, node.name),
    );
    const primitive = node.name === "NOT" || node.name === "NAND" || node.name === "NOR";
    const component = componentView && node.isCall && !primitive && calledComponent(node.name, node.inputs.length);
    if (component && component !== select.component) {
      const link = svg("a", { href: componentHref(component), class: "gate-link", "aria-label": "Open " + node.name + " catalog entry", tabindex: 0 });
      link.append(group);
      gates.append(link);
    } else {
      gates.append(group);
    }
  }

  diagram.append(wires, gates);
  const scroller = $("diagram");
  const { scrollLeft, scrollTop } = scroller;
  scroller.replaceChildren(diagram);
  scroller.scrollTo(scrollLeft, scrollTop);
}

function fromHash() {
  return catalog.find((component) =>
    componentHref(component) === location.hash || "#" + encodeURIComponent(component.name) === location.hash
  );
}

function defaultComponent() {
  return catalog.find((item) => item.points.length > 1) ?? catalog.find((item) => item.name === "OR5");
}

$("filter").addEventListener("input", renderCatalog);
$("wiring").addEventListener("change", (event) => {
  select.wiring = Number(event.target.value);
  renderCircuit();
});
document.querySelectorAll("[data-mode]").forEach((button) => {
  button.onclick = () => {
    select.mode = button.dataset.mode;
    document.querySelectorAll("[data-mode]").forEach((other) => other.setAttribute("aria-pressed", other === button));
    renderCircuit();
  };
});
window.addEventListener("hashchange", () => {
  const component = fromHash() ?? defaultComponent();
  if (component) {
    setComponent(component, false);
    $("name").focus();
  }
});

try {
  const response = await fetch("./catalog.json");
  if (!response.ok) throw new Error("HTTP " + response.status);
  catalog = await response.json();
  setComponent(fromHash() ?? defaultComponent(), false);
  $("panels").hidden = false;
} catch (error) {
  $("name").textContent = "Catalog unavailable";
  $("description").textContent = "Reload the page to try again.";
  console.error(error);
} finally {
  $("detail").setAttribute("aria-busy", "false");
}
