// These are intentionally the only catalog fields that can influence a verdict.
import rubric from "./rubric.json" with { type: "json" };
export { rubric };
export const rubricVersion = 1;
export const publishedOn = "2026-11-28";

function harnessKey(name) {
  const normalized = name
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]/g, "");
  const commonAliases = {
    codex: "openaicodex",
    codexcli: "openaicodex",
    openaicodexcli: "openaicodex",
    anthropicclaudecode: "claudecode",
    claudecodecli: "claudecode",
    googlegeminicli: "geminicli",
  };
  return commonAliases[normalized] ?? normalized;
}

function isHttps(value) {
  try {
    return new URL(value).protocol === "https:";
  } catch {
    return false;
  }
}

function checkedSource(fact, location) {
  if (!isHttps(fact.source))
    throw new Error(location + " needs an HTTPS source.");
  if (
    !/^\d{4}-\d{2}-\d{2}$/.test(fact.reviewedOn ?? "") ||
    !Number.isFinite(Date.parse(fact.reviewedOn)) ||
    new Date(fact.reviewedOn).toISOString().slice(0, 10) !== fact.reviewedOn
  ) {
    throw new Error(location + " needs a valid review date (YYYY-MM-DD).");
  }
  if (typeof fact.detail !== "string" || !fact.detail.trim()) {
    throw new Error(location + " needs a description of the cited evidence.");
  }
}

export function collect(entry) {
  const supplied = entry.evidence ?? {};
  const keys = new Set(rubric.map(({ id }) => id));
  for (const key of Object.keys(supplied)) {
    if (!keys.has(key))
      throw new Error(entry.id + ": unrecognized evidence dimension " + key);
  }
  const facts = {};
  for (const { id } of rubric) {
    const fact = supplied[id];
    const where = entry.id + "." + id;
    if (!fact) {
      facts[id] = {
        status: "unknown",
        evidence: "No reviewed evidence is recorded for this dimension.",
      };
      continue;
    }
    checkedSource(fact, where);
    if (!["verified", "contrary", "unknown"].includes(fact.status)) {
      throw new Error(
        where + " needs a verified, contrary or unknown determination.",
      );
    }
    const result = {
      status: fact.status,
      evidence: fact.detail,
      source: fact.source,
      kind: fact.kind ?? "Cited source",
      reviewedOn: fact.reviewedOn,
    };
    if (id === "portability") {
      const tests = fact.tests ?? [];
      const passed = new Set();
      const completed = new Set();
      for (const test of tests) {
        if (
          !test.harness?.trim() ||
          !isHttps(test.source) ||
          !["pass", "fail", "inconclusive"].includes(test.result)
        ) {
          throw new Error(
            where +
              " needs a named harness, result and HTTPS test artifact for each trial.",
          );
        }
        const key = harnessKey(test.harness);
        if (test.result !== "inconclusive") completed.add(key);
        if (test.result === "pass") passed.add(key);
      }
      if (fact.status === "verified" && passed.size < 2) {
        throw new Error(
          where + " needs passing tests in two distinct named harnesses.",
        );
      }
      if (
        fact.status === "contrary" &&
        (completed.size < 2 ||
          passed.size >= 2 ||
          !tests.some((test) => test.result === "fail"))
      ) {
        throw new Error(
          where +
            " needs a scoped comparison across two completed harness trials with a demonstrated failure.",
        );
      }
      if (tests.length) result.tests = tests;
    }
    facts[id] = result;
  }
  return facts;
}

// Seikika rule names use kebab case. Public evidence fields use the catalog schema.
export function engineRuleId(id) {
  return id.replace(/[A-Z]/g, (letter) => "-" + letter.toLowerCase());
}

export function asRecord(entry) {
  const facts = collect(entry);
  const signals = Object.fromEntries(
    Object.entries(facts).map(([id, fact]) => [id, fact.status]),
  );
  return {
    type: "record",
    kind: "standard",
    externalId: "standard:" + entry.id,
    data: { id: entry.id, signals },
  };
}

/** Keep the assessed evidence alongside its score and reconcile every rule with Seikika. */
export function verdict(entry, derived) {
  const facts = collect(entry);
  if (!derived || Object.keys(derived.rules).length !== rubric.length) {
    throw new Error("Incomplete Seikika result for " + entry.id);
  }
  const rules = rubric.map(({ id, label, question }) => {
    const fact = facts[id];
    const engine = derived.rules[engineRuleId(id)];
    if (
      !["pass", "fail"].includes(engine) ||
      (engine === "pass") !== (fact.status === "verified")
    ) {
      throw new Error(
        "Seikika and reviewed evidence disagree for " + entry.id + "." + id,
      );
    }
    const issue = new URL("https://github.com/seikika/seikika/issues/new");
    issue.searchParams.set(
      "title",
      `Evidence review · ${entry.name} · ${label}`,
    );
    issue.searchParams.set(
      "body",
      [
        `Practice: ${entry.id}
Criterion: ${id} (rubric v${rubricVersion})
${question}`,
        `Published judgment: ${fact.status}
${fact.evidence}`,
        "Proposed judgment and rationale:",
        "Public source or reproduction (include version, inputs and observed result):",
      ].join("\n\n"),
    );
    return {
      id,
      label,
      question,
      contributionUrl: issue.href,
      passed: engine === "pass",
      ...fact,
    };
  });
  const passed = rules.filter((rule) => rule.passed).length;
  const unknown = rules.filter((rule) => rule.status === "unknown").length;
  return {
    rubricVersion,
    reviewedOn: rules.reduce(
      (latest, rule) =>
        !rule.reviewedOn || rule.reviewedOn < latest ? latest : rule.reviewedOn,
      publishedOn,
    ),
    level:
      passed === rules.length
        ? "fully evidenced"
        : passed
          ? "partially evidenced"
          : "no verified dimensions",
    passed,
    total: rules.length,
    unknown,
    contrary: rules.length - passed - unknown,
    rules,
  };
}
