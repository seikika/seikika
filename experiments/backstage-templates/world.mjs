// The world that both arms run in: who starts the template, when, with which integrations, and what the
// catalog answers. Nothing here touches the network or depends on the machine.

export const NOW = "2026-01-15T12:00:00.000Z";
export const TASK_ID = "00000000-0000-4000-8000-000000000001";
export const COMMIT = "0".repeat(40);
export const BACKSTAGE_TOKEN = "backstage-token";
export const USER_TOKEN = "user-token";

export const USER = {
  apiVersion: "backstage.io/v1alpha1",
  kind: "User",
  metadata: { name: "ann", namespace: "default" },
  spec: { profile: { displayName: "Ann Lee", email: "ann@acme.example" }, memberOf: ["group:default/platform"] },
};
export const USER_REF = "user:default/ann";

const KINDS = { api: "API" };
const canonical = (kind) => KINDS[kind] ?? kind[0].toUpperCase() + kind.slice(1);

/** The entity that the catalog holds under a reference in the form kind:namespace/name. */
export function entityByRef(ref) {
  if (ref === USER_REF) return structuredClone(USER);
  const [, kind, namespace, name] = /^([^:]+):([^/]+)\/(.+)$/.exec(ref);
  const spec = { user: { memberOf: ["group:default/platform"], profile: { displayName: name, email: `${name}@acme.example` } },
    group: { type: "team", children: [], profile: { displayName: name, email: `${name}@acme.example` } } }[kind]
    ?? { type: "service", lifecycle: "production", owner: "group:default/platform", system: "sample" };
  return {
    apiVersion: "backstage.io/v1alpha1",
    kind: canonical(kind),
    metadata: {
      name, namespace, title: name, description: `The ${name} ${kind}`, tags: ["java"],
      annotations: {
        "github.com/project-slug": `acme/${name}`,
        "backstage.io/source-location": `url:https://github.com/acme/${name}/`,
      },
    },
    spec,
  };
}

const isObject = (v) => v !== null && typeof v === "object" && !Array.isArray(v);

function* walk(value) {
  if (Array.isArray(value)) for (const v of value) yield* walk(v);
  else if (isObject(value)) {
    yield value;
    for (const v of Object.values(value)) yield* walk(v);
  }
}

const PUBLIC = { "github.com": "github", "gitlab.com": "gitlab", "bitbucket.org": "bitbucketCloud", "dev.azure.com": "azure" };
const BY_NAME = [[/gitlab/, "gitlab"], [/bitbucket/, "bitbucketServer"], [/gitea|forgejo/, "gitea"], [/gerrit/, "gerrit"], [/azure|visualstudio/, "azure"], [/github|ghe/, "github"]];
const BY_ACTION = [[/gitlab/, "gitlab"], [/bitbucket/, "bitbucketServer"], [/gitea/, "gitea"], [/gerrit/, "gerrit"], [/azure/, "azure"]];

/**
 * The source hosts that the operator of this template has configured: the four public ones, and every
 * host that the template names in a repository picker or in a literal repository URL. Its type follows
 * from its name, else from the actions the template uses, else it is GitHub. `named` adds the hosts that
 * a run turned out to need, when the template computes them.
 */
export function integrationsOf(spec, named = []) {
  const hosts = new Set(named);
  for (const node of walk(spec?.parameters)) {
    const allowed = isObject(node["ui:options"]) ? node["ui:options"].allowedHosts : undefined;
    for (const host of [allowed ?? []].flat()) if (typeof host === "string") hosts.add(host);
  }
  for (const node of walk(spec?.steps))
    for (const [key, value] of Object.entries(node)) {
      if (typeof value !== "string") continue;
      const host = /^([a-z0-9_.-]+(?::\d+)?)(?:\/[^?\s]*)?\?(?=.*(?:owner|repo|project)=)/i.exec(value)
        ?? (key === "repoContentsUrl" && /^https?:\/\/([a-z0-9.-]+(?::\d+)?)\//i.exec(value));
      if (host) hosts.add(host[1]);
    }
  const actions = [...walk(spec?.steps)].map((n) => n.action).filter((a) => typeof a === "string").join(" ");
  const custom = [...new Set([...hosts].map((h) => h.toLowerCase()))].filter((h) => !(h in PUBLIC) && /^[a-z0-9_-]+(\.[a-z0-9_-]+)*(:\d+)?$/i.test(h)).sort();
  const match = (rules, text) => rules.find(([pattern]) => pattern.test(text))?.[1];
  return [
    ...Object.entries(PUBLIC).map(([host, type]) => ({ host, type })),
    ...custom.map((host) => ({ host, type: match(BY_NAME, host) ?? match(BY_ACTION, actions) ?? "github" })),
  ];
}

/** Backstage's `integrations` configuration for those hosts. */
export function integrationsConfig(integrations) {
  const config = {};
  for (const { host, type } of integrations) {
    if (host in PUBLIC) continue;
    const entry = { host };
    if (type === "github") Object.assign(entry, { apiBaseUrl: `https://${host}/api/v3`, rawBaseUrl: `https://${host}/raw` });
    if (type === "gitlab") Object.assign(entry, { apiBaseUrl: `https://${host}/api/v4`, baseUrl: `https://${host}` });
    if (type === "bitbucketServer") Object.assign(entry, { apiBaseUrl: `https://${host}/rest/api/1.0` });
    if (type === "gitea" || type === "gerrit") Object.assign(entry, { baseUrl: `https://${host}` });
    if (type === "gerrit") Object.assign(entry, { gitilesBaseUrl: `https://${host}/plugins/gitiles`, cloneUrl: `https://${host}` });
    (config[type] ??= []).push(entry);
  }
  return config;
}

/** Freeze the clock and every source of randomness, before any library is loaded. */
export function freeze(crypto) {
  const now = Date.parse(NOW);
  const RealDate = Date;
  globalThis.Date = class Date extends RealDate {
    constructor(...args) {
      super(...(args.length ? args : [now]));
    }
    static now() {
      return now;
    }
  };
  let seed = 1;
  Math.random = () => {
    seed = (seed * 48271) % 2147483647;
    return seed / 2147483647;
  };
  // Nunjitsu's `random` filter draws from randomInt, so it takes the first item.
  crypto.randomInt = (min, max, callback) => {
    const low = typeof max === "number" ? min : 0;
    const done = typeof max === "function" ? max : callback;
    return done ? done(null, low) : low;
  };
  let uuid = 0;
  crypto.randomUUID = () => `00000000-0000-4000-9000-${String(++uuid).padStart(12, "0")}`;
}
