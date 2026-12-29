/** Counts by day from the portal's history of results, as a chart needs them. */
export interface Day { day: string; inScope: number; meeting?: number; levels?: Record<string, number> }
export interface Series { key: string; label: string; color: string }
/** One day: what each series holds, in the order of the series. */
export interface Point { day: string; values: number[]; total: number }

export function points(days: Day[], series: Series[]): Point[] {
  return days.map(d => ({
    day: d.day,
    total: d.inScope,
    values: series.map(s => (d.levels ? d.levels[s.key] : d.meeting) ?? 0),
  }));
}

/** The days on which something changed, newest first: a table of them says all that the chart does. */
export function changes(all: Point[]): Point[] {
  const same = (a: Point, b: Point) => a.total === b.total && a.values.every((v, i) => v === b.values[i]);
  return all.filter((p, i) => i === 0 || !same(p, all[i - 1])).reverse();
}

/** A stepped area for each series in a box of `all.length` by `top`, stacked from the first up. */
export function areas(all: Point[], top: number): string[] {
  const count = all[0]?.values.length ?? 0;
  const below = all.map(() => 0);
  return Array.from({ length: count }, (_, s) => {
    const lower = [...below];
    all.forEach((p, i) => { below[i] += p.values[s]; });
    const y = (v: number) => +(top - v).toFixed(3);
    const upper = all.map((_, i) => (i ? "V" : "M0 ") + y(below[i]) + "H" + (i + 1)).join("");
    const back = lower.map((_, i) => lower.length - 1 - i).map(i => "V" + y(lower[i]) + "H" + i).join("");
    return upper + back + "Z";
  });
}

/** A round number at or above the largest total, for the top of the axis. */
export function ceiling(all: Point[]): number {
  const most = Math.max(1, ...all.map(p => p.total));
  const step = 10 ** Math.floor(Math.log10(most));
  const round = [1, 2, 4, 5, 8, 10].map(n => n * step).find(n => n >= most) ?? most;
  return Math.max(round, 2);
}

export const percent = (part: number, whole: number) => whole ? Math.floor((100 * part) / whole) : 0;
