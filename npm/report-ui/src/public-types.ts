import type * as Snapshot from "./types";
import type * as Workspace from "./lib/workspace";

/** Snapshot and optional live-view data accepted by the report app. */
export type ReportData = Snapshot.ReportData;

/** A section the host adds to the rail when it mounts the app as a portal. */
export type HostTab = Workspace.HostTab;

/** Callback for evaluating a filter against an identified catalog snapshot. */
export type CatalogFilter = Snapshot.CatalogFilter;
