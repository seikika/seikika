/** One part of a system, such as a module or a package. */
export interface LayerBlock {
  /** Names the block in `lit`. Unique in the map. */
  id: string;
  /** What it is called. */
  label: string;
  /** A short second line, such as its size. */
  note?: string;
}

/** A band of the system. Its blocks share one property, such as who owns them or how they are released. */
export interface Layer {
  /** Names the layer. Unique in the map. */
  id: string;
  /** The heading of the band. */
  label: string;
  /** What its blocks have in common, in one sentence. */
  detail?: string;
  /** Draw many small blocks as chips. */
  dense?: boolean;
  /** Its parts, in reading order. */
  blocks: LayerBlock[];
}

/** How many of a layer's blocks are lit, in words, for the layer's heading. Empty when nothing is lit anywhere. */
export function litCount(layer: Layer, lit: readonly string[]): string {
  if (!lit.length) return "";
  const n = layer.blocks.filter(block => lit.includes(block.id)).length;
  return n ? n + " of " + layer.blocks.length + " used" : "none used";
}

/** The lit ids that no layer has, so a host can refuse data that names a block that was removed. */
export function unknownBlocks(layers: Layer[], lit: readonly string[]): string[] {
  const known = new Set(layers.flatMap(layer => layer.blocks.map(block => block.id)));
  return lit.filter(id => !known.has(id));
}
