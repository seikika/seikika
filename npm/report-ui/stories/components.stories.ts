import { h, type VNodeChild } from "vue";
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
