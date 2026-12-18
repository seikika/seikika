import { link } from "./federation-directory";
import { states } from "../model/practices";
import type { Comparison } from "../model/comparison";
export { comparePublications } from "../model/comparison";

export const chooseSource = (left = "", scope = "") =>
  link("overview", { view:"sources", scope, left });
export const compareSources = (left: string, right: string, scope = "") =>
  link("overview", { view:"practices", scope, left, right });

// Only summarize outcomes as checks when each publisher has one result per
// check. For a collection of records a difference can be purely in volume.
export function pairSummary(pair: { rows: Pick<Comparison["rows"][number],"counts">[] }, names:string[]) {
  const lines = new Map<string,number>();
  for (const {counts} of pair.rows) {
    if (counts.some(side => Object.values(side).reduce((total,n) => total+n,0) > 1)) return;
    const [a,b] = counts.map(side => states.find(state => side[state]));
    const describe = {pass:"passed",fail:"failed",skipped:"skipped",unknown:"unknown"};
    const label = !a || !b ? "only from " + names[a ? 0 : 1] :
      a === b ? describe[a] + " on both sides" :
        describe[a] + " for " + names[0] + " and " + describe[b] + " for " + names[1];
    lines.set(label,(lines.get(label) ?? 0)+1);
  }
  if (lines.size > 4) return;
  return [...lines].map(([label,n]) => n + " " + label);
}
