import { page } from "./report";
import type { ReportData, ReportEntity } from "../src/types";

export default { title: "Pages/Relationships" };

const team = "team:platform", parent = "team:engineering", project = "service:checkout";
const details = (fields: Record<string, unknown>, out: { relation: string; to: string }[] = [],
  incoming: { relation: string; from: string }[] = []): ReportEntity => ({ fields, relations: { in: incoming, out } });
const payments: ReportData = {
  portal: "Payments", catalog: { Team: [parent, team], Service: [project], Assessment: ["review:first", "review:second"] },
  scorecards: {}, scores: {},
  entities: {
    [parent]: details({}, [], [{ relation: "parent", from: team }]),
    [team]: details({}, [{ relation: "parent", to: parent }], [{ relation: "ownedBy", from: project }]),
    [project]: details({ tier: "critical", owner: team }, [{ relation: "ownedBy", to: team }]),
    "review:first": details({ at: "2026-11-21", assessorName: "Ada" }),
    "review:second": details({ at: "2026-11-23", assessorName: "Ada" }),
  },
};
const data: ReportData = { portal: "Engineering", catalog: { Team: ["team:central"] }, scorecards: {}, scores: {},
  children: [{ key: "division", title: "Commerce", report: { portal: "Commerce", catalog: {}, scorecards: {}, scores: {},
    children: [{ key: "payments", title: "Payments", report: payments }] } }] };
export const TeamOwnership = page(data, "entity/" + encodeURIComponent("@division/payments/team:platform"));
