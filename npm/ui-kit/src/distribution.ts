/**
 * Geometry for a small distribution chart: one value among its peers, drawn as stacked dots,
 * bars or a smoothed curve, with optional thresholds and a better direction. Pure functions, so
 * the chart and its tests share one source; `Distribution.vue` draws what these return.
 */

/** How the peers are drawn. `auto` picks from the data (see `chooseShape`). */
export type DistributionShape = "auto" | "dots" | "bars" | "curve";
/** Which way is better for the value, when known. */
export type Better = "higher" | "lower";

/** A line across the chart where a level begins, such as `silver` at `≤ 30`. */
export interface DistributionThreshold {
  /** The value where the level begins, in the values' own units. */
  at: number;
  /** A level name, used for the line's colour and its label. */
  level: string;
  /** Whether this value meets the threshold. */
  met?: boolean;
}

/** The members a dot chart can still draw one dot each for. */
export const MAX_DOTS = 30;

/**
 * Dots while each member can be one dot, bars when the values are too few to smooth, and a curve
 * otherwise. Too many members in one bin for the height falls back from dots to bars.
 */
export function chooseShape(values: readonly number[], shape: DistributionShape = "auto"): Exclude<DistributionShape, "auto"> {
  if (shape !== "auto") return shape;
  if (values.length <= MAX_DOTS) return "dots";
  return new Set(values).size < 6 ? "bars" : "curve";
}

/** Whether the values are skewed enough that a log scale shows them better (largest over eight medians). */
export function skewed(values: readonly number[]): boolean {
  if (values.some(v => v < 0) || values.length < 3) return false;
  const sorted = [...values].sort((a, b) => a - b);
  const median = sorted[Math.floor(sorted.length / 2)];
  return sorted[sorted.length - 1] > 8 * Math.max(median, 1);
}

/** An x scale: where a value sits in pixels, after an optional log transform. */
export interface Scale {
  /** The transform applied before placing a value (identity or log1p). */
  t: (v: number) => number;
  /** The smallest transformed value on the scale. */
  lo: number;
  /** The largest transformed value on the scale. */
  hi: number;
  /** A value's x position in pixels. */
  x: (v: number) => number;
}

/** An x scale over the peers and thresholds, inset by `pad` pixels at each end. */
export function scaleFor(values: readonly number[], thresholds: readonly DistributionThreshold[], width: number, pad = 3): Scale {
  const log = skewed(values);
  const t = (v: number) => log ? Math.log1p(Math.max(v, 0)) : v;
  const all = [...values, ...thresholds.map(h => h.at)].map(t);
  const lo = Math.min(...all), hi = Math.max(...all), span = hi - lo || 1;
  return { t, lo, hi, x: v => pad + (width - 2 * pad) * (t(v) - lo) / span };
}

/** Whether a peer's value is one this value does better than (when `better` is known) or sits above. */
export function beats(value: number, peer: number, better?: Better): boolean {
  return better === "lower" ? peer > value : peer < value;
}

/** One bar of a histogram. */
export interface Bin {
  /** Position from the left, from 0. */
  index: number;
  /** Values that fall in it. */
  count: number;
  /** Of those, the ones the value beats (see `beats`). */
  beaten: number;
  /** Whether the value itself falls in it. */
  mine: boolean;
}

/** Counts per bin, how many in each this value beats, and which bin holds it. */
export function binsFor(values: readonly number[], value: number, scale: Scale, bins: number, better?: Better): Bin[] {
  const span = scale.hi - scale.lo || 1;
  const at = (v: number) => Math.min(bins - 1, Math.max(0, Math.floor((scale.t(v) - scale.lo) / span * bins)));
  const out: Bin[] = Array.from({ length: bins }, (_, index) => ({ index, count: 0, beaten: 0, mine: false }));
  for (const v of values) {
    const b = out[at(v)];
    b.count++;
    if (beats(value, v, better)) b.beaten++;
  }
  out[at(value)].mine = true;
  return out;
}

/** One member drawn as a dot, in pixels. */
export interface Dot {
  /** Centre, from the left. */
  cx: number;
  /** Centre, from the top. */
  cy: number;
  /** Radius. */
  r: number;
  /** Whether this dot is the value itself (only the first member with that value). */
  mine: boolean;
  /** Whether the value beats this member. */
  beaten: boolean;
}

/**
 * One dot per peer, piled in its bin from the baseline up, smallest values first. Returns null when
 * the tallest pile can't fit dots of a readable size, so the caller draws bars instead.
 */
export function dotsFor(values: readonly number[], value: number, scale: Scale, width: number, height: number, better?: Better, bins = 18, minRadius = 1.8): Dot[] | null {
  const counts = binsFor(values, value, scale, bins, better);
  const tallest = Math.max(...counts.map(b => b.count));
  const bw = (width - 6) / bins;
  const r = Math.min(bw / 2 - 0.3, 3.2, (height - 8) / (2 * tallest));
  if (r < minRadius) return null;
  const span = scale.hi - scale.lo || 1;
  const at = (v: number) => Math.min(bins - 1, Math.max(0, Math.floor((scale.t(v) - scale.lo) / span * bins)));
  const filled = new Array<number>(bins).fill(0);
  let placed = false;
  return [...values].sort((a, b) => a - b).map(v => {
    const b = at(v), y = filled[b]++;
    const mine = !placed && v === value && (placed = true);
    return { cx: 3 + (b + 0.5) * bw, cy: height - 2 - r - y * 2 * r, r, mine, beaten: !mine && beats(value, v, better) };
  });
}

/** A Gaussian kernel density over the transformed values, sampled at `samples + 1` points from lo to hi. */
export function density(values: readonly number[], scale: Scale, samples = 60): number[] {
  const xs = values.map(scale.t);
  const span = scale.hi - scale.lo || 1;
  const mean = xs.reduce((a, b) => a + b, 0) / xs.length;
  const sd = Math.sqrt(xs.reduce((a, b) => a + (b - mean) ** 2, 0) / xs.length) || span / 4;
  // Silverman's rule, floored so a handful of values still reads as one shape.
  const bw = Math.max(1.06 * sd * xs.length ** -0.2, span / 14);
  return Array.from({ length: samples + 1 }, (_, i) => {
    const x = scale.lo + span * i / samples;
    return xs.reduce((a, v) => a + Math.exp(-(((x - v) / bw) ** 2) / 2), 0);
  });
}

/** Where a value sits among its peers, in words, honest about ties and about direction. */
export function standingWords(values: readonly number[], value: number, plural: string, better?: Better): string {
  const n = values.length;
  const same = values.filter(v => v === value).length;
  if (same === n) return `same as all ${n} ${plural}`;
  const below = values.filter(v => v < value).length;
  if (!better) {
    // Without a direction, the ends are named as lowest and highest rather than as a share.
    if (below === 0) return same > 1 ? `lowest, tied with ${same - 1}` : `lowest of ${n}`;
    if (below + same === n) return same > 1 ? `highest, tied with ${same - 1}` : `highest of ${n}`;
    return `higher than ${Math.round(100 * below / n)}% of ${plural}`;
  }
  const beaten = values.filter(v => beats(value, v, better)).length;
  if (beaten === 0) return same > 1 ? `worst, tied with ${same - 1}` : `worst of ${n}`;
  if (beaten + same === n) return same > 1 ? `best, tied with ${same - 1}` : `best of ${n}`;
  return `better than ${Math.round(100 * beaten / n)}% of ${plural}`;
}
