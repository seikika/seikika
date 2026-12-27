// Where each entry of a technology radar sits (packages/tools/tech-radar).

export interface Entry {
  id: string;
  title: string;
  ring: string;
  quadrant: string;
  ringOrder: number;
  quadrantOrder: number;
  moved: "in" | "out" | "stayed" | null;
  description: string | null;
}

export interface Dot extends Entry { number: number; x: number; y: number }

/** A radar's names in order, each at the place its entries give it. */
export function places(entries: Entry[], order: "ringOrder" | "quadrantOrder", name: "ring" | "quadrant") {
  const names: string[] = [];
  for (const e of entries) names[e[order]] ??= e[name];
  return Array.from(names, n => n ?? "");
}

const DOT = 11;

/** How far a ring reaches. Rings cover equal areas, so the inner ones have room for as many dots. */
export const reach = (ring: number, rings: number, radius: number) => radius * Math.sqrt((ring + 1) / rings);

/**
 * One dot per entry, inside its ring and quadrant. The first quadrant is at the top right and the
 * next ones follow the clock. Dots spread over their area by the golden ratio, so the same radar
 * is always drawn the same.
 */
export function layout(entries: Entry[], radius: number): Dot[] {
  const rings = Math.max(1, places(entries, "ringOrder", "ring").length);
  const quadrants = Math.max(1, places(entries, "quadrantOrder", "quadrant").length);
  const sorted = [...entries].sort((a, b) =>
    a.quadrantOrder - b.quadrantOrder || a.ringOrder - b.ringOrder || a.title.localeCompare(b.title));
  const angle = 2 * Math.PI / quadrants;
  const areas = new Map<string, number>();
  return sorted.map((entry, index) => {
    const area = entry.quadrantOrder + "/" + entry.ringOrder;
    const at = areas.get(area) ?? 0;
    areas.set(area, at + 1);
    const inner = reach(entry.ringOrder - 1, rings, radius) + DOT + 2;
    const outer = Math.max(inner, reach(entry.ringOrder, rings, radius) - DOT - 2);
    const along = (0.5 + at * 0.6180339887) % 1;
    const across = (0.5 + at * 0.7548776662) % 1;
    const distance = Math.sqrt(inner ** 2 + across * (outer ** 2 - inner ** 2));
    // Keep a dot off the line between two quadrants.
    const edge = Math.min(angle / 2, Math.asin(Math.min(1, (DOT + 2) / distance)));
    const turn = entry.quadrantOrder * angle + edge + along * (angle - 2 * edge);
    return { ...entry, number: index + 1, x: distance * Math.sin(turn), y: -distance * Math.cos(turn) };
  });
}
