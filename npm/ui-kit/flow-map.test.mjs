import assert from "node:assert/strict";
import test from "node:test";
import { flowLayout, flowSentences } from "./src/flow-map.ts";

const nodes = [
  { id: "files", label: "Files", col: 0, row: 0 },
  { id: "tools", label: "Tools", col: 0, row: 1 },
  { id: "portal", label: "Portal", col: 1, row: 0.5, detail: "keeps a copy" },
  { id: "people", label: "People", col: 2, row: 0.5 },
];
const box = (layout, id) => layout.boxes.find(b => b.node.id === id);
const at = (layout, i) => layout.lines[i];
const near = (a, b) => assert.ok(Math.abs(a - b) < 1e-9, a + " is not " + b);

test("the drawing fills its frame, and a half row sits between its neighbours", () => {
  for (const direction of ["wide", "tall"]) {
    const layout = flowLayout(nodes, [], direction);
    near(Math.max(...layout.boxes.map(b => b.x + b.width)), 100);
    near(Math.max(...layout.boxes.map(b => b.y + b.height)), 100);
  }
  const wide = flowLayout(nodes, [], "wide");
  near(box(wide, "portal").y * 2, box(wide, "tools").y);
});

test("an edge starts and ends on its nodes' sides, in both directions", () => {
  const edges = [{ from: "files", to: "portal", label: "reads" }, { from: "people", to: "portal", label: "asks" }];
  const wide = flowLayout(nodes, edges, "wide");
  const files = box(wide, "files"), portal = box(wide, "portal"), people = box(wide, "people");
  assert.equal(at(wide, 0).heading, "right");
  near(at(wide, 0).points[0][0], files.x + files.width);
  near(at(wide, 0).points.at(-1)[0], portal.x);
  assert.equal(at(wide, 1).heading, "left");
  near(at(wide, 1).points[0][0], people.x);
  near(at(wide, 1).points.at(-1)[0], portal.x + portal.width);
  const tall = flowLayout(nodes, edges, "tall");
  assert.equal(at(tall, 0).heading, "down");
  assert.equal(at(tall, 1).heading, "up");
  near(at(tall, 0).points.at(-1)[1], box(tall, "portal").y);
});

test("lines only run along or across the flow, so arrowheads fit them", () => {
  const edges = [{ from: "files", to: "people", label: "x" }, { from: "tools", to: "files", label: "y" }];
  for (const direction of ["wide", "tall"]) {
    for (const line of flowLayout(nodes, edges, direction).lines) {
      for (let i = 1; i < line.points.length; i++) {
        const [[x1, y1], [x2, y2]] = [line.points[i - 1], line.points[i]];
        assert.ok(Math.abs(x1 - x2) < 1e-9 || Math.abs(y1 - y2) < 1e-9);
      }
    }
  }
  assert.equal(flowLayout(nodes, edges, "wide").lines[1].heading, "up");
  assert.equal(flowLayout(nodes, edges, "tall").lines[1].heading, "left");
});

test("an edge to a missing node and a repeated id are refused", () => {
  assert.throws(() => flowLayout(nodes, [{ from: "files", to: "gone", label: "x" }], "wide"), /gone/);
  assert.throws(() => flowLayout([...nodes, nodes[0]], [], "wide"), /share an id/);
});

test("the words name every edge that is in use", () => {
  assert.deepEqual(flowSentences(nodes, [{ from: "files", to: "portal", label: "reads" }, { from: "tools", to: "portal", label: "reads", idle: true }]),
    ["Files to Portal: reads"]);
});
