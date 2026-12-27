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
  /** What the cluster can be asked about it now. */
  reads: ("activity" | "logs")[];
}

/** An amount in use beside what the container asked for, in one unit. */
export interface Amounts { used: number | null; request: number | null; limit: number | null }

export interface Container {
  name: string;
  init: boolean;
  state: "running" | "waiting" | "terminated" | null;
  reason: string | null;
  restarts: number;
  previous: boolean;
  cpuMillicores: Amounts;
  memoryBytes: Amounts;
}

export interface WorkloadEvent {
  type: string;
  reason: string;
  object: string;
  message: string | null;
  /** The message may quote a container, and the reader may not read logs. */
  withheld: boolean;
  count: number;
  lastAt: string | null;
}

/** The body of GET /v1/entities/{id}/workloads/activity. */
export interface Activity {
  read_at: string;
  pods: { name: string; phase: string; ready: boolean; containers: Container[] }[];
  podCount: number;
  events: WorkloadEvent[];
  eventCount: number;
  /** Why a part is missing, or null when it was read. */
  missing: { events: string | null; usage: string | null };
}

/** The body of GET /v1/entities/{id}/workloads/logs. */
export interface Log {
  read_at: string;
  pod: string;
  container: string;
  previous: boolean;
  lines: number;
  text: string;
  /** Older lines of those asked for were left out. */
  cut: boolean;
  problem: string | null;
}

export interface Workloads {
  selection: { selector: string; namespace: string | null; cluster: string | null } | null;
  clusters: { connector: string; cluster: string | null; last_read: string | null; stale: boolean }[];
  /** A `redacted` marker instead, for a caller who may see the entity and not what it runs. */
  items: Workload[] | { redacted: true };
  total: number;
  /** Whether the reader may read logs: null where the portal shows none, a marker for who may. */
  logs: true | null | { redacted: true };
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

export const cpu = (millicores: number) => millicores < 1000 ? millicores + "m" : +(millicores / 1000).toFixed(2) + " cores";

export const memory = (bytes: number) => {
  const mebibytes = bytes / 2 ** 20;
  return mebibytes < 1024 ? Math.ceil(mebibytes) + " MiB" : +(mebibytes / 1024).toFixed(1) + " GiB";
};

/** What is in use, against the limit that stops the container or else what it asked for. */
export function use(amounts: Amounts, shown: (n: number) => string) {
  if (amounts.used == null) return "–";
  const used = shown(amounts.used);
  if (amounts.limit) return `${used} of ${shown(amounts.limit)}`;
  return amounts.request ? `${used}, asked for ${shown(amounts.request)}` : used;
}
