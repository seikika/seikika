// Embedded by the CLI. Measurement requires explicit trust in the local tools and build.
const fs = require("node:fs");
const path = require("node:path");
const { execFileSync } = require("node:child_process");
const { createRequire } = require("node:module");
const crypto = require("node:crypto");
const root = process.cwd();
const tools = createRequire(path.resolve(process.env.SEIKIKA_NODE_TOOLS || root, "package.json"));
const config = JSON.parse(process.env.SEIKIKA_SCOPES);
const hash = s => crypto.createHash("sha256").update(s).digest("hex");
const read = p => fs.readFileSync(p, "utf8");
const slash = p => p.split(path.sep).join("/");
const relative = p => slash(path.relative(root, p));
const profile = { schema: 2, node: process.versions.node.split(".")[0], config };
const files = Object.create(null);

function local(p) {
  const full = fs.realpathSync(p);
  if ((full !== root && !full.startsWith(root + path.sep)) || full !== path.resolve(p))
    throw Error("Outside scope or symlink: " + p);
  return full;
}

function collect(p, selected) {
  if (fs.lstatSync(p).isSymbolicLink()) throw Error("Review linked source: " + p);
  if (fs.statSync(p).isDirectory()) {
    for (const f of fs.readdirSync(p).sort()) {
      if (![".git", "node_modules", "dist", "target", "coverage"].includes(f))
        collect(path.join(p, f), selected);
    }
  } else if (/\.[cm]?[jt]sx?$/.test(p) && !/\.d\.[cm]?ts$/.test(p)) {
    const file = relative(p);
    const scope = Object.keys(config.scopes || {}).filter(k => file === k || file.startsWith(k + "/"))
      .sort((a, b) => b.length - a.length)[0];
    if (!scope || config.scopes[scope] === "maintained") selected.add(p);
  }
}

function typeCheck(ts, paths, strict) {
  const opts = {
    checkJs: true, allowJs: true, noEmit: true, strict, skipLibCheck: true,
    module: ts.ModuleKind.NodeNext, target: ts.ScriptTarget.ES2024,
    lib: ["lib.es2024.d.ts"], allowImportingTsExtensions: true,
    types: ["node"], typeRoots: [path.dirname(path.dirname(tools.resolve("@types/node/package.json")))]
  };
  const program = ts.createProgram(paths, opts);
  if (program.getOptionsDiagnostics().length || program.getGlobalDiagnostics().length)
    throw Error("Cannot establish TypeScript program. Check Node types and options.");
  for (const p of paths) {
    const source = program.getSourceFile(p);
    if (!source) throw Error("Missing compiler input: " + p);
    const row = files[relative(p)];
    const errors = [...program.getSyntacticDiagnostics(source), ...program.getSemanticDiagnostics(source)];
    row[strict ? "strict" : "types"] = errors.map(d =>
      "TS" + d.code + ":" + hash(ts.flattenDiagnosticMessageText(d.messageText, " ").replaceAll(root, ".")));
    if (!strict) row.unresolved = errors.filter(d => [2307, 2688, 2792, 7016].includes(d.code)).length;
    if (source.checkJsDirective?.enabled === false) row.disabled = true;
  }
}

async function nodeFiles() {
  const selected = new Set();
  for (const scope of config.node) {
    const paths = new Set();
    collect(local(scope), paths);
    if (!paths.size) throw Error("Empty Node scope: " + scope);
    for (const p of paths) selected.add(p);
  }
  const ts = tools("typescript"), { ESLint } = tools("eslint");
  const js = tools("@eslint/js"), globals = tools("globals"), typed = tools("typescript-eslint");
  Object.assign(profile, { typescript: ts.version, eslint: ESLint.version, parser: typed.parser.meta.version,
    rules: hash(JSON.stringify([js.configs.recommended.rules, globals.node])),
    declarations: tools("@types/node/package.json").version });
  const engine = new ESLint({ overrideConfigFile: true, ignore: false, overrideConfig: [
    { linterOptions: { noInlineConfig: true } },
    { files: ["**/*.{js,cjs,mjs,jsx}"], languageOptions: { globals: globals.node, parserOptions: { ecmaFeatures: { jsx: true } } },
      rules: js.configs.recommended.rules },
    { files: ["**/*.{ts,cts,mts,tsx}"], languageOptions: { globals: globals.node, parser: typed.parser },
      plugins: { "@typescript-eslint": typed.plugin },
      rules: { ...js.configs.recommended.rules, "no-undef": "off", "no-unused-vars": "off", "@typescript-eslint/no-unused-vars": "error" } }
  ] });
  for (const p of selected) {
    const text = read(p);
    const [r] = await engine.lintText(text, { filePath: p });
    if (!r || r.fatalErrorCount || !await engine.calculateConfigForFile(p)) throw Error("Incomplete lint: " + p);
    files[relative(p)] = {
      typed: /\.[cm]?tsx?$/.test(p),
      lint: r.messages.map(m => m.ruleId + ":" + hash(m.message)),
      waivers: text.split("\n").filter(s => /^\s*(?:\/\/\/?|\/\*+|\*)\s*@ts-(?:ignore|expect-error|nocheck)\b/.test(s)).map(s => hash(s.trim()))
    };
  }
  typeCheck(ts, [...selected], false);
  typeCheck(ts, [...selected], true);
}

function cargo(cwd, args) {
  return execFileSync("cargo", args, { cwd, encoding: "utf8", maxBuffer: 128 * 1024 * 1024, stdio: ["ignore", "pipe", "pipe"] });
}

function rust(scope) {
  const cwd = local(scope);
  if (process.env.RUSTFLAGS || process.env.CARGO_ENCODED_RUSTFLAGS)
    throw Error("Review custom Rust flags before measuring");
  const flags = ["--locked", "--offline"];
  const meta = JSON.parse(cargo(cwd, ["metadata", "--no-deps", "--format-version", "1", ...flags]));
  if (meta.workspace_root !== cwd || !meta.workspace_members.length) throw Error("Expected workspace root: " + scope);
  const members = new Map();
  const version = cargo(cwd, ["clippy", "--version"]).trim();
  for (const pkg of meta.packages.filter(p => meta.workspace_members.includes(p.id))) {
    const key = relative(local(pkg.manifest_path));
    if (files[key]) throw Error("Duplicate package: " + key);
    members.set(pkg.id, key);
    files[key] = { clippy: [], waivers: [], tool: version };
  }
  const events = cargo(cwd, ["clippy", "--workspace", "--all-targets", ...flags, "--message-format=json"])
    .trim().split("\n").map(s => JSON.parse(s));
  const seen = new Set(), warnings = new Set();
  for (const event of events) {
    const key = members.get(event.package_id);
    if (!key) continue;
    if (event.reason === "compiler-artifact") seen.add(key);
    if (event.reason !== "compiler-message" || event.message.level !== "warning") continue;
    const msg = event.message, span = msg.spans.find(s => s.is_primary);
    const location = span?.file_name || key;
    const fingerprint = [location, msg.code?.code, hash(msg.message)].join(":");
    const occurrence = [key, fingerprint, span?.byte_start, span?.byte_end].join(":");
    if (!warnings.has(occurrence)) files[key].clippy.push(fingerprint);
    warnings.add(occurrence);
  }
  if (events.at(-1)?.success !== true || seen.size !== meta.workspace_members.length)
    throw Error("Incomplete Clippy coverage: " + scope);
  // Conservatively scan direct source attributes and lint tables for new waivers.
  for (const key of members.values()) {
    const dir = path.dirname(key);
    const sources = [key];
    function visit(folder) {
      for (const item of fs.readdirSync(folder, { withFileTypes: true })) {
        const file = path.join(folder, item.name);
        if (item.isDirectory() && !["target", ".git", "node_modules"].includes(item.name)
            && !fs.existsSync(path.join(file, "Cargo.toml"))) visit(file);
        if (item.isFile() && file.endsWith(".rs")) sources.push(file);
      }
    }
    visit(dir);
    for (const file of sources) {
      for (const m of read(file).matchAll(/#!?\s*\[\s*(?:cfg_attr\s*\([^\]]*?)?(?:allow|expect)\s*\([^\]]*\]|^[^#\n]*=\s*["']allow["']/gm))
        files[key].waivers.push(slash(file) + ":" + hash(m[0]));
    }
  }
}

function quality(r) {
  if (r.clippy) return { clean: r.clippy.length === 0 };
  return { linted: !r.lint.length, checked: !r.disabled && !r.types.length,
    strict: !r.disabled && !r.strict.length, typed: r.typed };
}

function compare(base) {
  const issues = [], gains = { linted: 0, checked: 0, converted: 0 };
  if (!["pass", "observed"].includes(base.status) || !require("node:util").isDeepStrictEqual(base.profile, profile) || !base.files || !Object.keys(base.files).length)
    throw Error("Different profile or empty baseline. Review scope and tool versions.");
  const remaining = new Set(Object.keys(files));
  const prior = new Set(Object.keys(base.files));
  if (base.summary?.files + base.summary?.crates !== prior.size) throw Error("Incomplete baseline");
  for (const [p, old] of Object.entries(base.files)) {
    const q = files[p] ? p : p.replace(/\.([cm]?)js(x?)$/, ".$1ts$2");
    if (p !== q && prior.has(q)) { issues.push("Ambiguous rename: " + p); continue; }
    if (!remaining.delete(q)) { issues.push("Missing " + p); continue; }
    const row = files[q], before = quality(old), after = quality(row);
    if (row.disabled && !old.disabled) issues.push(q + " disabled checking");
    if (row.tool !== old.tool) throw Error("Clippy version changed: " + p);
    for (const field of Object.keys(before)) {
      if (before[field] && !after[field]) issues.push(q + " lost " + field);
      if (!before[field] && after[field] && field in gains) gains[field]++;
    }
    if (p !== q && after.typed && after.strict && after.checked && after.linted) gains.converted++;
    for (const tag of ["types", "strict", "lint", "clippy", "waivers"]) {
      const debt = [...(old[tag] || [])];
      for (const item of row[tag] || []) {
        const pos = debt.indexOf(item);
        if (pos < 0) issues.push(q + " new " + tag + " " + item.split(":")[0]);
        else debt.splice(pos, 1);
      }
    }
  }
  for (const p of remaining) {
    const row = files[p], q = quality(row);
    if (!(q.clean ?? (q.checked && q.linted)) || row.waivers.length) issues.push("Uncovered addition: " + p);
    // New files must be clean, but milestones apply to previously enrolled paths.
  }
  const goal = process.env.SEIKIKA_ADVANCE;
  if (goal && !gains[goal]) issues.push("No gain in " + goal);
  return { issues, gains, status: issues.length ? "fail" : "pass" };
}

function report(result) {
  if (process.env.SEIKIKA_FORMAT === "json") console.log(JSON.stringify(result));
  else console.log(result.status, result.reason || result.summary, ...(result.issues || []));
}

async function run() {
  if (!config.node.length && !config.rust.length) throw Error("Enroll at least one node or rust scope");
  if (config.node.length) await nodeFiles();
  for (const scope of config.rust) rust(scope);
  const summary = { unresolved: 0, files: 0, crates: 0, checked: 0, strict: 0, linted: 0, typed: 0, clean: 0 };
  for (const row of Object.values(files)) {
    if (row.unresolved) summary.unresolved++;
    summary[row.clippy ? "crates" : "files"]++;
    for (const [key, value] of Object.entries(quality(row))) summary[key] += Number(value);
  }
  const result = process.env.SEIKIKA_BASE ? compare(JSON.parse(read(process.env.SEIKIKA_BASE))) : { status: "observed" };
  report({ ...result, profile, summary, files });
  if (result.status === "fail") process.exitCode = 1;
}
run().catch(e => {
  report({ status: "unknown", reason: e.message.split("\n")[0] });
  process.exitCode = 2;
});
