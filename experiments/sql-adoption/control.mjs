// Reference implementation for grader calibration only.
import { readFileSync, writeFileSync } from "node:fs";

const [mode, path] = process.argv.slice(2);
const read = file => JSON.parse(readFileSync(file, "utf8"));
const reject = () => process.exit(2);
function index(doc) {
  if (doc.incomplete || !Array.isArray(doc.rows)) reject();
  const data = new Map();
  for (const item of doc.rows) {
    if (typeof item.id !== "string" || !item.id.trim() || data.has(item.id)) reject();
    data.set(item.id, item);
  }
  return data;
}
const evidence = mode === "--replay" ? read(path) :
  {inventory: read("inventory.json"), observations: read("observations.json")};
const inventory = index(evidence.inventory);
const observations = index(evidence.observations);
const rows = [];
for (const subject of inventory.keys()) {
  for (const rule of ["review", "build"]) {
    const item = observations.get(subject);
    const value = item ? item[rule] : null;
    if (![0, 1, null].includes(value)) reject();
    const outcome = value === null ? "unknown" : value ? "pass" : "fail";
    rows.push({subject, rule, outcome});
  }
}
if (mode === "--capture") writeFileSync(path, JSON.stringify(evidence), {flag: "wx", mode: 0o600});
console.log(JSON.stringify({rows}));
if (!rows.length || rows.some(r => r.outcome !== "pass")) process.exitCode = 1;
