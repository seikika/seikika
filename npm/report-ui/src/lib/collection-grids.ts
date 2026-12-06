import type { DataGridColumn } from "@seikika/ui/data-grid";
import { campaignStanding, campaignState, includeProgress } from "./campaigns";
import { hrefTo } from "./nav";
import { campaignRole, trackRole } from "./roles";
import { title } from "./rings";
import { trackPath } from "./routes";
import { daysLeft } from "./status";
import type { trackStats } from "./tracks";
import { trackTitle } from "./tracks";
import type { ReportData } from "../types";
import { enc } from "./href";
import { rankLevel } from "./rules";

type Track = ReturnType<typeof trackStats>;
const roleWord = (role: string | null) => role === "meta" ? "Meta-standard" : role === "standard" ? "Standard" : "—";

/** One track as a row of the tracks grid. */
export interface TrackRow {
  name: string; title: string; href: string; description: string; role: string;
  standing: string; standingSort: number; scorecards: number; atNone: number;
  lowest: string; lowestSort: number; lowestCard: string; campaigns: number;
}

export function trackRows(D: ReportData, tracks: Track[]): TrackRow[] {
  return tracks.map(t => {
    const first = t.cards.find(c => c.floor) ?? null;
    return {
      name: t.name, title: t.def.title || t.name, href: hrefTo(trackPath(D, t.name)),
      description: t.def.description || "", role: roleWord(trackRole(D, t.name)),
      standing: t.compare ? (t.verdicts.ahead + t.verdicts.parity) + " of " + t.rows.length + " factors at parity or ahead" : t.pct == null ? "not scored" : t.pct + "% at the top level",
      standingSort: t.pct ?? -1,
      scorecards: t.rows.length, atNone: t.none || 0,
      lowest: first?.floor ?? "", lowestSort: first?.floor ? rankLevel(first.floor) : 99,
      lowestCard: first ? title(D, first.row.name) : "",
      campaigns: t.campaigns.length,
    };
  });
}

export const TRACK_COLUMNS: DataGridColumn<TrackRow>[] = [
  { id: "track", header: "Track", value: row => row.title, href: row => row.href, context: row => row.description.split(/(?<=\.)\s/)[0] || undefined, groupable: false, size: 340 },
  { id: "role", header: "Role", value: row => row.role, aggregate: "count", size: 130 },
  { id: "standing", header: "Standing", value: row => row.standing, sortValue: row => row.standingSort, groupable: false, size: 200 },
  { id: "lowest", header: "Lowest level", value: row => row.lowest, presentation: "level", sortValue: row => row.lowestSort, context: row => row.lowestCard || undefined, size: 180 },
  { id: "scorecards", header: "Scorecards", value: row => row.scorecards, groupable: false, size: 110 },
  { id: "none", header: "Entities at none", value: row => row.atNone, groupable: false, size: 140 },
  { id: "campaigns", header: "Campaigns", value: row => row.campaigns, groupable: false, size: 110 },
];

/** One campaign as a row of the campaigns grid. */
export interface CampaignRow {
  name: string; title: string; href: string; description: string; role: string; status: string;
  state: string; stateKey: string; progress: string; progressSort: number; target: string;
  toGo: number; end: string; endSort?: number; daysLeft: string; track: string; trackHref?: string; owner: string;
}

export function campaignRows(D: ReportData, names: string[]): CampaignRow[] {
  return names.map(name => {
    const c = (D.campaigns || {})[name];
    const state = campaignState(c);
    const standing = state === "empty" ? campaignStanding(D, c) : state;
    const each = includeProgress(D, c);
    const rated = each.reduce((n, p) => n + (p.known ? p.rated : 0), 0);
    const meeting = each.reduce((n, p) => n + (p.known ? p.rated - p.below : 0), 0);
    const pct = state === "empty" ? (rated ? Math.floor((100 * meeting) / rated) : null) : c.percent ?? 0;
    const toGo = state === "empty" ? each.reduce((n, p) => n + (p.met ? 0 : p.below), 0) : (c.inScope || 0) - (c.meeting || 0);
    const days = daysLeft(c.end);
    return {
      name, title: c.title || name, href: hrefTo("campaign/" + enc(name)), description: c.description || "",
      role: roleWord(campaignRole(D, name)), status: c.status || "",
      state: standing === "on" ? "on target" : standing === "empty" ? "not scored yet" : "behind target",
      stateKey: standing === "on" ? "pass" : standing === "empty" ? "unknown" : "fail",
      progress: pct == null ? "—" : pct + "%", progressSort: pct ?? -1,
      target: (c.targetPercent == null ? 100 : c.targetPercent) + "%",
      toGo, end: c.end || "", endSort: c.end ? Date.parse(c.end) : undefined,
      daysLeft: c.status === "ended" ? "ended" : days != null && days >= 0 ? days + " days" : "",
      track: c.track ? trackTitle(D, c.track) : "", trackHref: c.track && D.tracks?.[c.track] ? hrefTo(trackPath(D, c.track)) : undefined,
      owner: (c.owner || "").replace(/^group:/, ""),
    };
  });
}

export const CAMPAIGN_COLUMNS: DataGridColumn<CampaignRow>[] = [
  { id: "campaign", header: "Campaign", value: row => row.title, href: row => row.href, groupable: false, size: 280 },
  { id: "state", header: "Standing", value: row => row.state, presentation: "status", status: row => row.stateKey, aggregate: "count", size: 150 },
  { id: "progress", header: "Meeting the goal", value: row => row.progress, sortValue: row => row.progressSort, groupable: false, size: 150 },
  { id: "target", header: "Target", value: row => row.target, size: 90 },
  { id: "togo", header: "Entities to go", value: row => row.toGo, groupable: false, size: 130 },
  { id: "end", header: "Ends", value: row => row.end, sortValue: row => row.endSort, context: row => row.daysLeft || undefined, groupable: false, size: 130 },
  { id: "track", header: "Track", value: row => row.track, href: row => row.trackHref, size: 200 },
  { id: "role", header: "Role", value: row => row.role, size: 130, visible: false },
  { id: "status", header: "Status", value: row => row.status, size: 110, visible: false },
  { id: "owner", header: "Owner", value: row => row.owner, size: 140, visible: false },
];
