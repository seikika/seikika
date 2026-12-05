// Measured results: a linter's own report, read in its own format. The four formats are what CI
// jobs already publish: ESLint's built-in `json` formatter, SARIF 2.1.0, Oxlint's `json` format,
// and GitLab Code Quality (Code Climate) JSON, which eslint-formatter-gitlab and Biome's `gitlab`
// reporter write.

/**
 * Normalise a reported file path to a path relative to the project root.
 * CI reports carry absolute runner paths (GitLab: /builds/<project path>/...).
 */
export function relativize(file, projectPath, base = '', root = null) {
  let p = String(file).replace(/^file:\/\//, '').replace(/\\/g, '/');
  if (root && p.startsWith(`${root}/`)) return p.slice(root.length + 1); // a local run in this checkout
  if (projectPath) {
    const marker = `/${projectPath}/`;
    const at = p.indexOf(marker);
    if (at >= 0) return p.slice(at + marker.length);
  }
  if (p.startsWith('/')) return null; // an absolute path outside the project: not attributable
  p = p.replace(/^\.\//, '');
  return base ? `${base}/${p}` : p;
}

/** Parse a report into findings: [{file, rule, severity: 'error'|'warning', suppressed}]. */
export function parseReport(text, projectPath, base = '', root = null) {
  let doc;
  try {
    doc = JSON.parse(text);
  } catch {
    return { format: 'invalid', findings: [], files: [] };
  }
  // `[]` is a clean Code Quality report (ESLint fails instead of linting no files): either way the
  // job's directory ran clean.
  if (Array.isArray(doc) && !doc.every((d) => d !== null && typeof d === 'object')) return { format: 'invalid', findings: [], files: [] };
  if (Array.isArray(doc) && doc.length > 0 && 'filePath' in doc[0]) return eslintJson(doc, projectPath, base, root);
  if (Array.isArray(doc)) return codeQuality(doc, projectPath, base, root);
  if (doc && doc.version === '2.1.0' && Array.isArray(doc.runs)) return sarif(doc, projectPath, base, root);
  if (doc && Array.isArray(doc.diagnostics)) return oxlintJson(doc, projectPath, base, root);
  return { format: 'unknown', findings: [], files: [] };
}

function eslintJson(doc, projectPath, base, root) {
  const findings = [];
  const files = [];
  for (const result of doc) {
    const file = relativize(result.filePath, projectPath, base, root);
    if (!file) continue;
    files.push(file);
    for (const m of result.messages ?? []) {
      findings.push({ file, rule: m.ruleId ?? 'parse-error', severity: m.severity === 2 ? 'error' : 'warning', suppressed: false });
    }
    // Inline directives (eslint-disable comments) have kind "directive". Bulk suppressions from
    // eslint-suppressions.json have kind "file"; they are counted from that file instead.
    for (const m of result.suppressedMessages ?? []) {
      if (!(m.suppressions ?? []).some((s) => s.kind === 'directive')) continue;
      findings.push({ file, rule: m.ruleId ?? 'unknown', severity: m.severity === 2 ? 'error' : 'warning', suppressed: true });
    }
  }
  return { format: 'eslint-json', findings, files };
}

function sarif(doc, projectPath, base, root) {
  const findings = [];
  const files = new Set();
  for (const run of doc.runs) {
    for (const a of run.artifacts ?? []) {
      const f = a.location?.uri && relativize(a.location.uri, projectPath, base, root);
      if (f) files.add(f);
    }
    for (const r of run.results ?? []) {
      const uri = r.locations?.[0]?.physicalLocation?.artifactLocation?.uri;
      const file = uri && relativize(uri, projectPath, base, root);
      if (!file) continue;
      files.add(file);
      findings.push({
        file,
        rule: r.ruleId ?? 'unknown',
        severity: r.level === 'error' ? 'error' : 'warning',
        suppressed: Array.isArray(r.suppressions) && r.suppressions.length > 0,
      });
    }
  }
  return { format: 'sarif', findings, files: [...files].sort() };
}

function oxlintJson(doc, projectPath, base, root) {
  const findings = [];
  const files = new Set();
  for (const d of doc.diagnostics) {
    const file = d.filename && relativize(d.filename, projectPath, base, root);
    if (!file) continue;
    files.add(file);
    const code = String(d.code ?? 'unknown');
    // Oxlint writes "plugin(rule)": eslint(no-unused-vars) is ESLint's no-unused-vars, and
    // @acme(no-legacy-http), a JS plugin's rule, is ESLint's @acme/no-legacy-http.
    const rule = code.replace(/^(.+)\((.+)\)$/, (_, plugin, name) => (plugin === 'eslint' ? name : `${plugin}/${name}`));
    findings.push({ file, rule, severity: d.severity === 'error' ? 'error' : 'warning', suppressed: false });
  }
  // Oxlint lists only files with diagnostics; it reports how many it linted.
  return { format: 'oxlint-json', findings, files: [...files].sort(), filesLinted: doc.number_of_files ?? null };
}

function codeQuality(doc, projectPath, base, root) {
  const findings = [];
  const files = new Set();
  for (const issue of doc) {
    const file = issue.location?.path && relativize(issue.location.path, projectPath, base, root);
    if (!file) continue;
    files.add(file);
    const severity = ['blocker', 'critical', 'major'].includes(issue.severity) ? 'error' : 'warning';
    findings.push({ file, rule: issue.check_name ?? 'unknown', severity, suppressed: false });
  }
  // Code Quality lists issues only: an empty report is a clean run, so the job's own directory
  // counts as measured even when no file is named.
  return { format: 'codequality', findings, files: [...files].sort(), findingsOnly: true };
}

/**
 * Attribute a parsed report to units: each file belongs to the deepest unit containing it.
 * Returns Map<unit, {files, errors, warnings, suppressed, rules}>.
 */
export function byUnit(report, unitDirs, base = '') {
  const sorted = [...unitDirs].sort((a, b) => b.length - a.length);
  const owner = (file) => sorted.find((u) => u === '' || file.startsWith(`${u}/`));
  const out = new Map();
  const slot = (u) => {
    if (!out.has(u)) out.set(u, { files: 0, errors: 0, warnings: 0, suppressed: 0, rules: {} });
    return out.get(u);
  };
  for (const f of report.files) {
    const u = owner(f);
    if (u !== undefined) slot(u).files += 1;
  }
  // Oxlint and Code Quality name only files with findings. The directory the job ran in was
  // linted either way; a clean Oxlint run also says how many files it read.
  if (report.findingsOnly || report.filesLinted) {
    const u = owner(base ? `${base}/x` : 'x');
    if (u !== undefined) {
      const s = slot(u);
      if (report.filesLinted && report.files.length === 0) s.files += report.filesLinted;
    }
  }
  for (const f of report.findings) {
    const u = owner(f.file);
    if (u === undefined) continue;
    const s = slot(u);
    if (f.suppressed) s.suppressed += 1;
    else if (f.severity === 'error') s.errors += 1;
    else s.warnings += 1;
    if (!f.suppressed) s.rules[f.rule] = (s.rules[f.rule] ?? 0) + 1;
  }
  return out;
}
