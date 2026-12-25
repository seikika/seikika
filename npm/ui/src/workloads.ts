// The body of GET /v1/entities/{id}/workloads (docs/design/kubernetes-workloads.md).

export interface Problem {
  reason: string;
  object: string;
  container: string | null;
  message: string;
  detail: string | null;
  severity: "failure" | "warning";
}

export interface Pod {
  name: string;
  phase: string;
  ready: boolean;
  containers: number;
  readyContainers: number;
  restarts: number;
  reason: string | null;
  startedAt: string | null;
}

export interface Workload {
  id: string;
  cluster: string;
  namespace: string;
  kind: string;
  name: string;
  controller: string | null;
  url: string | null;
  status: "healthy" | "progressing" | "degraded" | "failed" | "stopped" | "completed";
  images: string[];
  replicas: { desired: number; ready: number; updated: number; available: number } | null;
  problems: Problem[];
  pods: Pod[];
  podCount: number;
  services: { name: string; type: string; ports: string[] }[];
  ingresses: { name: string; addresses: string[] }[];
  autoscaler: { name: string; min: number; max: number; current: number; desired: number } | null;
  schedule: {
    cron: string;
    timeZone: string | null;
    suspended: boolean;
    lastScheduledAt: string | null;
    active: number;
    recent: { name: string; status: string; startedAt: string | null; finishedAt: string | null }[];
  } | null;
  unread: string[];
}

export interface Workloads {
  selection: { selector: string; namespace: string | null; cluster: string | null } | null;
  clusters: { connector: string; cluster: string | null; last_read: string | null; stale: boolean }[];
  /** A `redacted` marker instead, for a caller who may see the entity and not what it runs. */
  items: Workload[] | { redacted: true };
  total: number;
  problem?: string;
}

export const needsAttention = (w: Workload) => w.status === "failed" || w.status === "degraded";

export const tones = {
  healthy: "success", progressing: "accent", degraded: "danger", failed: "danger", stopped: "neutral", completed: "neutral",
} as const;

/** One entry per distinct problem: ten pods that crash alike are one thing to fix. */
export function distinct(problems: Problem[]) {
  const groups = new Map<string, Problem & { objects: string[] }>();
  for (const p of problems) {
    const key = JSON.stringify([p.reason, p.container, p.message, p.object.split("/")[0]]);
    const group = groups.get(key);
    if (group) group.objects.push(p.object);
    else groups.set(key, { ...p, objects: [p.object] });
  }
  return [...groups.values()];
}

/** Only a web address becomes a link: an ingress may answer any host, so its address can start with a star. */
export const isWeb = (address: string) => /^https?:\/\//.test(address);
