/** One place in a flow: a person, a program, a file or a store. */
export interface FlowNode {
  /** Names the node in edges. Unique in the map. */
  id: string;
  /** What it is, in a few words. */
  label: string;
  /** A short second line, such as its state in this step. */
  detail?: string;
  /** Position along the flow, from 0. The flow runs left to right, and top to bottom on a narrow screen. */
  col: number;
  /** Position across the flow, from 0. A half places a node between two others. */
  row: number;
  /** `active` takes part in this step, `quiet` is present and idle, and `off` is gone or switched off. */
  state?: "active" | "quiet" | "off";
}

/** One movement between two nodes, drawn as an arrow towards `to`. */
export interface FlowEdge {
  /** The id of the node it leaves. */
  from: string;
  /** The id of the node it reaches. */
  to: string;
  /** What moves, as a verb phrase of a few words: "reads files". */
  label: string;
  /** An idle edge is a dashed line without a label or arrowhead, so readers see the way that this step does not use. */
  idle?: boolean;
}

/** A node's place in the drawing, in percent of its width and height. */
export interface FlowBox {
  /** The node drawn here. */
  node: FlowNode;
  /** Its left edge. */
  x: number;
  /** Its top edge. */
  y: number;
  /** Its width. */
  width: number;
  /** Its height. */
  height: number;
}

/** An edge's line, arrowhead and label position, in percent of the drawing. */
export interface FlowLine {
  /** The edge drawn here. */
  edge: FlowEdge;
  /** The corners of the line as x and y, from the first node to the arrowhead. */
  points: [number, number][];
  /** The way the arrowhead points. */
  heading: "right" | "left" | "down" | "up";
  /** The middle of the label, as x and y. */
  label: [number, number];
}

/** A drawing that needs no measuring, so it renders on the server and scales with its container. */
export interface FlowLayout {
  /** Every node, in the order given. */
  boxes: FlowBox[];
  /** Every edge, in the order given. */
  lines: FlowLine[];
  /** Its height in node heights, gaps included. */
  tracks: number;
}

/** Gaps between nodes as a share of a node's size, along and across the flow. */
const GAPS = { wide: { along: 0.72, across: 0.5 }, tall: { along: 0.72, across: 0.42 } };

/**
 * Place nodes and route edges. `wide` runs left to right and `tall` top to bottom. Lines leave along the
 * flow and turn once in the gap beside the target. Nodes in one column are joined across the flow.
 * Throws when an edge names a node that is not in the map, or when two nodes share an id.
 */
export function flowLayout(nodes: FlowNode[], edges: FlowEdge[], direction: "wide" | "tall"): FlowLayout {
  const gap = GAPS[direction];
  const byId = new Map(nodes.map(node => [node.id, node]));
  if (byId.size !== nodes.length) throw new Error("flow map: two nodes share an id");
  const span = (value: number, size: number) => 1 + value * (1 + size);
  const along = span(Math.max(0, ...nodes.map(n => n.col)), gap.along);
  const across = span(Math.max(0, ...nodes.map(n => n.row)), gap.across);
  // Percent along and across the flow. `point` turns the pair into x and y.
  const start = (n: FlowNode) => n.col * (1 + gap.along) / along * 100;
  const top = (n: FlowNode) => n.row * (1 + gap.across) / across * 100;
  const [length, breadth] = [100 / along, 100 / across];
  const point = (a: number, c: number): [number, number] => direction === "wide" ? [a, c] : [c, a];

  const boxes = nodes.map(node => {
    const [x, y] = point(start(node), top(node));
    const [width, height] = point(length, breadth);
    return { node, x, y, width, height };
  });
  const lines = edges.map((edge): FlowLine => {
    const from = byId.get(edge.from), to = byId.get(edge.to);
    if (!from || !to) throw new Error("flow map: " + edge.from + " to " + edge.to + " names a node that is not in the map");
    const forward = direction === "wide" ? "right" : "down", back = direction === "wide" ? "left" : "up";
    if (from.col === to.col) {
      const down = to.row > from.row, middle = start(from) + length / 2;
      const a = top(from) + (down ? breadth : 0), b = top(to) + (down ? 0 : breadth);
      const heading = direction === "wide" ? (down ? "down" : "up") : (down ? "right" : "left");
      return { edge, points: [point(middle, a), point(middle, b)], heading, label: point(middle, (a + b) / 2) };
    }
    const ahead = to.col > from.col;
    const a = start(from) + (ahead ? length : 0), b = start(to) + (ahead ? 0 : length);
    const ca = top(from) + breadth / 2, cb = top(to) + breadth / 2;
    const turn = b + (ahead ? -1 : 1) * length * gap.along / 2;
    const straight = Math.abs(ca - cb) < 1e-9;
    return {
      edge, heading: ahead ? forward : back,
      points: straight ? [point(a, ca), point(b, cb)] : [point(a, ca), point(turn, ca), point(turn, cb), point(b, cb)],
      label: straight ? point((a + b) / 2, ca) : point(turn, (ca + cb) / 2),
    };
  });
  return { boxes, lines, tracks: direction === "wide" ? across : along };
}

/** The flow in words, for readers who do not see the drawing: "Catalog files to Connector: reads files". */
export function flowSentences(nodes: FlowNode[], edges: FlowEdge[]): string[] {
  const label = (id: string) => nodes.find(node => node.id === id)?.label ?? id;
  return edges.filter(edge => !edge.idle).map(edge => label(edge.from) + " to " + label(edge.to) + ": " + edge.label);
}
