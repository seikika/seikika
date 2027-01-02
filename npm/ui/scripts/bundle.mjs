// Run after both Astro builds. Emit complete files for the site and small templates
// for Rust, which already owns the same script and stylesheet in seikika-api.
import { readFile, readdir, writeFile } from "node:fs/promises";
import { reportBody, sharedTemplate, wrapClient } from "./report.mjs";
import { gunzipSync } from "node:zlib";
import { inventory, checkBudget } from "./budget.mjs";

const portal = new URL("../../../crates/seikika-api/ui-dist/", import.meta.url);
const report = new URL("../../../crates/seikika-cli/report-dist/", import.meta.url);
const assets = await readdir(new URL("assets/", portal));
const read = (base, file) => readFile(new URL(file, base), "utf8");
async function write(file, text) {
  if (await read(report, file).catch(() => null) !== text) await writeFile(new URL(file, report), text);
}
const extensions = Boolean(process.env.SEIKIKA_UI_EXTENSIONS);

async function shared(type) {
  const matches = assets.filter(name => name.startsWith("report.") && name.endsWith("." + type));
  if (matches.length !== 1) throw new Error("Expected exactly one shared report " + type);
  return read(portal, "assets/" + matches[0]);
}

if (!extensions) {
  const body = reportBody(await shared("js"));
  const css = await shared("css");
  const shell = await read(new URL("../../report-ui/dist/", import.meta.url), "template.html");
  const template = sharedTemplate(shell, css);
  await write("embedded.html", template);
  await write("embedded.js", wrapClient("/*REPORT_BODY*/"));
  await write("report.html", template.replace("/*REPORT_CSS*/", () => css));
  await write("seikika-report.js", wrapClient(body));
}

const files = new Map();
for (const name of assets) {
  const plain = await readFile(new URL("assets/" + name, portal));
  const gzip = await readFile(new URL(name + ".gz", portal));
  if (!gunzipSync(gzip).equals(plain)) throw new Error("Invalid gzip for " + name);
  files.set(name, { plain: plain.length, gzip: gzip.length });
}
const size = async (base, name) => Buffer.byteLength(await read(base, name));
const shell = await read(portal, "index.html");
const totals = inventory(files, shell, {
  diagram: await size(portal, "diagram.html"),
  template: await size(report, "embedded.html"),
  client: await size(report, "embedded.js"),
  report: await size(report, "report.html") + await size(report, "seikika-report.js"),
});
console.log("Embedded UI (bytes)", totals);
const external = process.env.SEIKIKA_MERMAID && process.env.SEIKIKA_MERMAID !== "embedded";
checkBudget(totals, Boolean(external), extensions);
