/**
 * Parts of a whole for a share bar: what a repository is written in, or any mix that sums to about
 * 100%. Pure functions, so `ShareBar.vue` and its tests share one source.
 */

/** One part of the whole, such as a language and its share of the code. */
export interface SharePart {
  /** The words readers see, such as `Rust`. */
  label: string;
  /** Its percentage of the whole, from 0 to 100. */
  share: number;
  /** Its colour as `#RGB` or `#RRGGBB`, such as Linguist's colour for a language. Others get a categorical colour. */
  color?: string | null;
  /** Where its own page is. */
  href?: string;
}

/** A part as the bar draws it: a safe colour, and `rest` for the parts folded into one. */
export interface ShareSegment extends SharePart {
  /** The colour to draw: the part's own when it is safe, else a categorical token colour. */
  color: string;
  /** Set on the segment that stands for the parts past `max`. */
  rest?: { count: number };
}

const HEX = /^#(?:[0-9a-f]{3}|[0-9a-f]{6})$/i;

/** A colour safe to put in a style attribute: `#RGB` or `#RRGGBB`, else undefined. */
export function safeColor(color: unknown): string | undefined {
  return typeof color === "string" && HEX.test(color) ? color : undefined;
}

/** The categorical colour for the `index`th part that brings none of its own. */
export function categoryColor(index: number): string {
  return "var(--color-category-" + ((index % 8) + 1) + ")";
}

/**
 * The parts with a share above zero, largest first, at most `max` of them; the rest fold into one
 * segment labelled `restLabel`. Shares are clamped to 0–100 and rounded to two decimal places, so a
 * part smaller than 0.1% still counts in the rest. The part labelled `keep`, such as the page's own
 * language, is never folded: it takes the last place before the rest.
 */
export function shareSegments(parts: readonly SharePart[], max = 6, restLabel = "Others", keep?: string): ShareSegment[] {
  const shown = parts
    .map(part => ({ ...part, share: Math.round(Math.min(100, Math.max(0, Number(part.share) || 0)) * 100) / 100 }))
    .filter(part => part.share > 0)
    .sort((a, b) => b.share - a.share || a.label.localeCompare(b.label));
  let category = 0;
  const colored = (part: SharePart): ShareSegment => ({ ...part, color: safeColor(part.color) ?? categoryColor(category++) });
  // Folding a single part would hide its name for nothing, so it is shown instead.
  if (shown.length <= Math.max(max, 2)) return shown.map(colored);
  const size = Math.max(1, max - 1);
  const kept = shown.findIndex(part => part.label === keep);
  const first = kept >= size ? [...shown.slice(0, size - 1), shown[kept]] : shown.slice(0, size);
  const head = first.map(colored);
  const tail = shown.filter(part => !first.includes(part));
  const share = Math.round(tail.reduce((sum, part) => sum + part.share, 0) * 100) / 100;
  return [...head, { label: restLabel, share, color: "var(--color-line-strong)", rest: { count: tail.length } }];
}

/** A segment's name in the legend and the summary: its label, or `4 other languages` for the rest. */
export function segmentName(segment: ShareSegment): string {
  return segment.rest ? segment.rest.count + " " + segment.label.toLowerCase() : segment.label;
}

/** The bar's text alternative: `Rust 71.2%, TypeScript 20.4%, 4 others 8.4%`. */
export function shareSummary(segments: readonly ShareSegment[]): string {
  return segments.map(s => segmentName(s) + " " + formatShare(s.share)).join(", ");
}

/** `71.2%`, `0.4%`, and to a hundredth below 0.1%, such as `0.05%`; `<0.01%` below that. */
export function formatShare(share: number): string {
  if (share > 0 && share < 0.01) return "<0.01%";
  return share.toLocaleString("en", { maximumFractionDigits: share < 0.1 ? 2 : 1 }) + "%";
}
