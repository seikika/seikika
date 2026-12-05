import { h, type VNodeChild } from "vue";
import Distribution from "@seikika/ui/components/Distribution.vue";
import BasisBadge from "../src/components/BasisBadge.vue";
import GoalBar from "../src/components/GoalBar.vue";
import KpiBar from "../src/components/KpiBar.vue";
import LevelBadge from "../src/components/LevelBadge.vue";
import MedalIcon from "../src/components/MedalIcon.vue";
import ProgressRing from "../src/components/ProgressRing.vue";
import TallyRing from "../src/components/TallyRing.vue";
import { component } from "./report";

export default { title: "Design system/Components/Scores and progress" };

const row = (...kids: VNodeChild[]) => h("div", { style: "display:flex;gap:16px;align-items:center;flex-wrap:wrap;margin-bottom:16px" }, kids);
const LEVELS = ["none", "bronze", "silver", "gold"];

export const Medals = component(() => row(...LEVELS.map((l) => h("div", [h(MedalIcon, { level: l, size: 48 }), h("div", l)]))));

export const LevelBadges = component(() => row(...LEVELS.concat(["skipped"]).map((l) => h(LevelBadge, { level: l }))));

export const Rings = component(() => row(
  h(ProgressRing, { pct: 0, size: 60 }), h(ProgressRing, { pct: 42, size: 60 }), h(ProgressRing, { pct: 100, size: 60 }),
  h(ProgressRing, { pct: null, size: 60, label: "not scored" }),
));

const tally = (v: { ahead: number; parity: number; behind: number; unknown: number }) => h(TallyRing, { v, n: 6, size: 88 });
export const TallyRings = component(() => [
  row(tally({ ahead: 4, parity: 1, behind: 1, unknown: 0 }), tally({ ahead: 0, parity: 0, behind: 6, unknown: 0 })),
  row(tally({ ahead: 2, parity: 0, behind: 1, unknown: 3 }), tally({ ahead: 0, parity: 0, behind: 0, unknown: 6 })),
]);

export const Basis = component(() => row(
  h(BasisBadge, { basis: "measured" }), h(BasisBadge, { basis: "judged" }),
  h(BasisBadge, { basis: "measured", mini: true }), h(BasisBadge, { basis: "judged", mini: true }),
));

export const CampaignBars = component(() => [
  h(GoalBar, { state: "", pct: 64, target: 80, big: true }),
  h(GoalBar, { state: "on", pct: 100, target: 80, big: true }),
  h(GoalBar, { state: "empty", pct: 0, target: 80, big: true, each: [{ met: true }, { met: false }, { met: true }] }),
  h(KpiBar, { pct: 37, label: "37% of rules pass" }),
  h(KpiBar, { pct: 62, label: "62% pass, 20% only because no agent has assessed them yet", short: false, hollowPct: 20 }),
  h(KpiBar, { pct: 62, label: "Below target, 20% only because no agent has assessed them yet", short: true, hollowPct: 20 }),
]);

// One value among its peers: dots while each peer can be one, bars for few distinct values, a curve
// for many. Tinted peers are the ones this value beats; dashed lines are scorecard thresholds.
const spread = (n: number, f: (i: number) => number) => Array.from({ length: n }, (_, i) => f(i));
const labelled = (label: string, chart: VNodeChild) => h("div", { style: "display:grid;gap:4px;font-size:13px" }, [chart, h("span", label)]);
export const Distributions = component(() => [
  row(
    labelled("dots, lower is better, silver ≤ 30 not met", h(Distribution, { values: spread(21, i => (i * 7) % 60), value: 52, better: "lower", thresholds: [{ at: 30, level: "silver", met: false }] })),
    labelled("dots, higher is better, silver ≥ 2 met", h(Distribution, { values: spread(21, i => (i * 3) % 14), value: 7, better: "higher", thresholds: [{ at: 2, level: "silver", met: true }] })),
    labelled("dots, no direction", h(Distribution, { values: spread(21, i => i * i), value: 144 })),
  ),
  row(
    labelled("bars: few distinct values", h(Distribution, { values: spread(40, i => i % 4), value: 2, better: "higher" })),
    labelled("curve: many values", h(Distribution, { values: spread(120, i => Math.round(50 + 30 * Math.sin(i) + (i % 17))), value: 70, better: "higher", thresholds: [{ at: 60, level: "bronze", met: true }, { at: 90, level: "gold", met: false }] })),
    labelled("curve, long tail on a log scale", h(Distribution, { values: spread(80, i => i < 70 ? i % 9 : 400 + i), value: 5, better: "lower" })),
  ),
]);
