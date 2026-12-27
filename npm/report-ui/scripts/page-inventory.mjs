import { createHash } from "node:crypto";
import { existsSync, globSync, readFileSync } from "node:fs";
import { dirname, posix, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { inspect } from "./page-discovery.mjs";
import { destination, examples } from "./page-stories.mjs";

const root = fileURLToPath(new URL("../../../",import.meta.url));
const read = path => readFileSync(resolve(root,path),"utf8");

/**
 * What a page was made of when someone reviewed it: the file that declares it and the ones that file
 * imports from beside it. A change further away, such as a shared style, does not change the hash.
 */
export function sourceHash(path, text = read, exists = file => existsSync(resolve(root,file))) {
  const code = text(path);
  const hash = createHash("sha256").update(code);
  const near = [...code.matchAll(/(?:from|import)\s*\(?\s*["'](\.[^"']+)["']/g)].map(match => posix.join(dirname(path),match[1]))
    .map(file => [file,file + ".ts",file + ".vue"].find(candidate => /\.\w+$/.test(candidate) && exists(candidate))).filter(Boolean);
  for (const file of [...new Set(near)].sort()) hash.update("\0" + file + "\0" + text(file));
  return hash.digest("hex").slice(0,12);
}

export function reconcile(routes, declarations, stories, journeys, hashOf = () => "") {
  const mapped = new Set(journeys.flatMap(j => j.scenarios.map(s => s.id)));
  // Two shells can use the same address. Only an explicit selection can
  // distinguish them. Never let a story claim an unrelated route.
  const direct = new Map();
  for (const story of stories) {
    const target = routes.get(destination(story.route,routes));
    const candidates = target && [...routes.values()].filter(r => r.route === target.route);
    if (story.pageId !== undefined && !candidates?.some(r => r.id === story.pageId)) {
      throw new Error("Mismatched story destination " + story.id);
    }
    if (!target || (candidates.length > 1 && !story.pageId)) continue;
    const key = story.pageId ?? target.id;
    if (!direct.has(key)) direct.set(key,[]);
    direct.get(key).push(story.id);
  }
  const rows = [];
  for (const id of new Set([...routes.keys(),...declarations.map(d => d.id)])) {
    if (!/^[a-z][a-z0-9.-]*$/.test(id)) throw new Error("Invalid page ID " + id);
    const owners = declarations.filter(d => d.id === id);
    const found = routes.get(id);
    const doc = owners[0];
    const problems = owners.flatMap(d => d.problems);
    if (!found) problems.push("No matching destination");
    if (!doc) problems.push("Missing @pageId " + id);
    if (owners.length > 1) problems.push("Duplicate declarations at " + owners.map(d => d.path + ":" + d.line).join(", "));
    const related = (direct.get(id) ?? []).sort();
    rows.push({ id, route:found?.route ?? "", router:found?.router ?? "", problems,
      path:doc?.path ?? "", line:doc?.line ?? 0, audience:doc?.audience ?? "", task:doc?.task ?? "",
      entry:doc?.entry ?? false, hash:doc?.path ? hashOf(doc.path) : "",
      purpose:doc?.purpose ?? "", alternative:doc?.alternative ?? "", reason:doc?.reason ?? "",
      alternativeExists: Boolean(doc && doc.alternative !== id && routes.has(doc.alternative)),
      stories:related, mapped:related.filter(s => mapped.has(s)) });
  }
  return rows.sort((a,b) => a.id.localeCompare(b.id,"en"));
}

export function inventory() {
  const routes = new Map();
  const declarations = [];
  for (const path of globSync(["npm/report-ui/src/**/*.{vue,ts}","npm/ui/src/**/*.{vue,ts}"],{cwd:root}).sort()) {
    inspect(path,read(path),routes,declarations);
  }
  if (!routes.has("overview") || !routes.has("search")) throw new Error("Expected report and hosted routers");
  const stories = globSync("npm/report-ui/stories/*.stories.ts",{cwd:root}).sort().flatMap(path => examples(path,read(path)));
  const journeys = JSON.parse(read("npm/report-ui/stories/review-map.json"));
  return {pages:reconcile(routes,declarations,stories,journeys,sourceHash),stories};
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  for (const data of inventory().pages) {
    console.log(JSON.stringify({type:"record",kind:"ui-page",externalId:"page:"+data.id,data}));
  }
}
