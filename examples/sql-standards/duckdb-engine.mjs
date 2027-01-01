// A deliberately small protocol v1 example for controlled, single-line reads.
// Use a dedicated OS account. This process and DuckDB have its privileges.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { isAbsolute } from "node:path";

const duckdb = process.argv[2];
assert.ok(isAbsolute(duckdb));
const input = readFileSync(0);
assert.ok(input.length <= 1024 * 1024);
const { version, query, projection, tables } = JSON.parse(input);
assert.equal(version, 1);
assert.match(query, /^\s*(?:SELECT|WITH)\s/i);
assert.doesNotMatch(query, /[\r\n\0;]/);

function identifier(s) {
  assert.match(s, /^[a-z][a-z0-9_]*$/);
  return `"${s}"`;
}

function literal(value) {
  if (value === null) return "NULL";
  if (typeof value === "boolean") return String(value);
  if (Number.isSafeInteger(value)) return String(value);
  const text = typeof value === "string" ? value : JSON.stringify(value);
  return `decode(from_hex('${Buffer.from(text).toString("hex")}'))`;
}

const statements = ["SET threads=1", "SET memory_limit='128MB'"];
for (const [name, { columns, rows }] of Object.entries(tables)) {
  const [schema, table] = name.split(".").map(identifier);
  statements.push(`CREATE SCHEMA IF NOT EXISTS ${schema}`);
  const target = `${schema}.${table}`;
  const fields = columns.map((column, i) => {
    const value = rows.find(row => row[i] !== null)?.[i];
    const type = { number: "BIGINT", boolean: "BOOLEAN" }[typeof value] ?? "VARCHAR";
    return `${identifier(column)} ${type}`;
  });
  statements.push(`CREATE TABLE ${target} (${fields.join(",")})`);
  if (rows.length) {
    const values = rows.map(row => "(" + row.map(literal).join(",") + ")");
    statements.push(`INSERT INTO ${target} VALUES ${values.join(",")}`);
  }
}
// Keep data off the command line. The host validated the read before acquisition.
statements.push(query);
const result = spawnSync(duckdb, ["-batch", "-bail", "-safe", "-json", ":memory:"], {
  input: statements.join(";\n") + "\n;\n.quit\n", encoding: "utf8", timeout: 5000,
});
assert.equal(result.status, 0);
const rows = JSON.parse(result.stdout.trim() || "[]").map(row => {
  assert.deepEqual(Object.keys(row), projection);
  return projection.map(key => row[key]);
});
console.log(JSON.stringify({ version, columns: projection, count: rows.length, complete: true, rows }));
