"use strict";
// These pages use the same published evidence and URL routes as the project directory.
const languages = {
  go: [
    "Go",
    "go.mod or go.work",
    "Go ships its own test runner and formatting tools. Many teams combine additional analyzers through golangci-lint.",
  ],
  rust: [
    "Rust",
    "Cargo.toml",
    "Cargo manages packages and runs tests. Clippy adds lints, while rustfmt handles formatting. A workspace manifest can cover many crates.",
  ],
  js: [
    "JavaScript",
    "package.json",
    "Read the scripts section first. An npm test script may delegate to another tool. TypeScript projects often add a separate compiler check.",
  ],
  python: [
    "Python",
    "pyproject.toml, setup.cfg, setup.py or requirements.txt",
    "Python projects often combine independent tools for tests, types and formatting. A requirements file can support utilities in a project written primarily in another language.",
  ],
};
const practices = {
  go: {
    test: tools.test,
    lint: tools.lint,
    vet: tools.vet,
    static: tools.static,
    format: tools.format,
    tidy: tools.tidy,
    race: tools.race,
    coverage: tools.coverage,
    vuln: tools.vuln,
    fuzz: tools.fuzz,
    config: tools.config,
  },
  rust: {
    test: [
      "cargo test",
      "Exercise the code",
      "Runs Rust tests, including documentation examples by default. The detector also recognizes cargo nextest run.",
      "https://doc.rust-lang.org/cargo/commands/cargo-test.html",
    ],
    lint: [
      "cargo clippy",
      "Spot likely mistakes",
      "Clippy catches suspicious code and suggests more idiomatic Rust. The enabled lints and failure policy matter.",
      "https://doc.rust-lang.org/clippy/",
    ],
    check: [
      "cargo check",
      "Check compilation",
      "Checks types and compilation without producing the final executable. Linking and runtime errors can remain.",
      "https://doc.rust-lang.org/cargo/commands/cargo-check.html",
    ],
    format: [
      "cargo fmt",
      "Standardize formatting",
      "rustfmt makes mechanical style consistent. A check flag can turn it into a review gate.",
      "https://github.com/rust-lang/rustfmt",
    ],
    audit: [
      "cargo audit or deny",
      "Review dependencies",
      "Checks for known advisories or dependency policy. Read the actual policy before assuming coverage.",
      "https://rustsec.org/",
    ],
  },
  js: {
    test: [
      "Test scripts",
      "Run the project tests",
      "Look for npm test, its package manager equivalents or a direct Jest, Vitest, Mocha, Ava or node --test invocation. Wrapper scripts can do very little.",
      "https://docs.npmjs.com/cli/commands/npm-test/",
    ],
    lint: [
      "ESLint or Biome",
      "Analyze code",
      "A lint command checks patterns selected by the project. Two configurations may enforce very different practices.",
      "https://eslint.org/docs/latest/use/",
    ],
    check: [
      "tsc or vue-tsc",
      "Check types",
      "The compiler can catch incompatible interfaces. Check which files and compiler options are included.",
      "https://www.typescriptlang.org/docs/handbook/compiler-options.html",
    ],
    format: [
      "Prettier or Biome",
      "Keep style consistent",
      "A formatter standardizes layout. A check-only invocation can flag a formatting difference without rewriting files.",
      "https://prettier.io/docs/cli",
    ],
    audit: [
      "Package audits",
      "Review dependencies",
      "npm, pnpm and Yarn can query known dependency advisories. A report still needs a decision on exposure.",
      "https://docs.npmjs.com/cli/commands/npm-audit/",
    ],
  },
  python: {
    test: [
      "pytest or unittest",
      "Run the test suite",
      "pytest discovers test functions and supports fixtures. unittest is built into Python. Discovery settings determine what runs.",
      "https://docs.pytest.org/en/stable/getting-started.html",
    ],
    lint: [
      "Ruff, Flake8 or Pylint",
      "Find likely errors",
      "Linters inspect source without running it. Enabled rules can range from unused imports to bug detection.",
      "https://docs.astral.sh/ruff/linter/",
    ],
    check: [
      "mypy or Pyright",
      "Check annotations",
      "Type checkers compare how values are used against declared types. Untyped code can be outside their scope.",
      "https://mypy.readthedocs.io/",
    ],
    format: [
      "Black, Ruff or isort",
      "Standardize style",
      "These tools format code or sort imports. A formatting pass says little about correctness.",
      "https://black.readthedocs.io/",
    ],
    audit: [
      "pip-audit",
      "Check dependencies",
      "Looks for known vulnerabilities in installed packages or requirements. The selected environment matters.",
      "https://github.com/pypa/pip-audit",
    ],
  },
};
const languageKeys = Object.keys(languages);
const marked = (r, lang) => !!r.guide?.roots[lang];
function tabs(view, lang) {
  return (
    '<div class="languageTabs">' +
    languageKeys
      .map(
        (k) =>
          `<a ${lang === k ? 'aria-current="page"' : ""} href="#${view}/${k}">${languages[k][0]} <b>${count(projects, (r) => marked(r, k))}</b></a>`,
      )
      .join("") +
    "</div>"
  );
}
function trace(r, chain) {
  return chain
    ? '<ol class="trace">' + chain.map((path) => "<li>" + file(r, path) + "</li>").join("") + "</ol>"
    : "Unobserved";
}
const outcome = (word) =>
  `<span class="state ${word === "SUCCESS" ? "pass" : word === "FAILURE" ? "fail" : "unknown"}">${esc(word.toLowerCase().replaceAll("_", " "))}</span>`;
function stepLink([key, result, job, url, num]) {
  return `<div>${link(url + "#step:" + num + ":1", "Step " + num)} ${outcome(result)}<small>Job · ${esc(job.toLowerCase())}</small></div>`;
}
const signalType = (chain) => (chain ? (chain.length > 1 ? "Delegated" : "Direct") : "Unobserved");
function languagePage(language, query) {
  const lang = languageKeys.includes(language) ? language : "go";
  const choices = practices[lang];
  const tool = Object.hasOwn(choices, query.get("tool")) ? query.get("tool") : "test";
  const s = stages.includes(query.get("stage")) ? query.get("stage") : "";
  const rows = projects.filter((r) => marked(r, lang) && (!s || r.stage === s));
  const key = lang + "." + tool;
  const chain = (r) => r.guide.found[key];
  const jobs = (r) => r.guide.steps.filter((j) => j[0] === key);
  const direct = count(rows, (r) => chain(r)?.length === 1);
  const linked = count(rows, (r) => chain(r)?.length > 1);
  const [name, root, intro] = languages[lang],
    [title, question, body, url] = choices[tool];
  main.innerHTML = `${kicker("Language field guide")}<h1>Engineering practices</h1>
 ${tabs("languages", lang)}
 <div class="spread"><h2>${name} in this portfolio</h2><select aria-label="Project stage" id="langstage">${list([["", "All stages"], ...stages.map((k) => [k, cap(k)])], s)}</select></div>
 <p>${intro} The ${rows.length} projects here have a root ${root}. Projects can appear in several guides.</p>
 <div class="split"><section class="panel"><h2>Which tools appear?</h2><p class="note">Choose a signal to explore. Bars show the share with source evidence.</p>
 ${Object.entries(choices)
   .map(([k, v]) => {
     const hits = count(rows, (r) => r.guide.found[lang + "." + k]);
     return `<button class="bar" data-choice="${k}" aria-pressed="${tool === k}"><span>${esc(v[0])}</span><span class="meter"><i style="width:${pct(hits, rows.length)}"></i></span><b>${hits}</b></button>`;
   })
   .join("")}
 </section><section class="panel guide"><code>${esc(title)}</code><h2>${esc(question)}</h2><p>${esc(body)} ${link(url, "Official guide")}</p>
 <div class="big">${direct + linked} / ${rows.length}</div><b>${direct} direct · ${linked} additional through delegation</b>
 <p>${count(rows, (r) => jobs(r).length)} projects have a matching CI step name. Review the linked run before inferring what executed.</p>
 <div class="actions">${link("#history/" + lang, "Explore history")} ${lang === "go" ? link("#go", "Original Go survey") : ""}</div>
 </section></div>
 ${learn(rows, lang, tool)}
 <div class="spread"><h2>Follow the evidence</h2><select id="evidenceFilter" aria-label="Evidence type">${list(
   [
     ["", "All projects"],
     ["delegated", "Delegated"],
     ["direct", "Direct"],
     ["job", "Reported CI step"],
     ["unobserved", "Unobserved in source"],
   ],
   query.get("filter"),
 )}</select></div>
 <p class="note">Direct means a root recipe, root package script, workflow or configuration. Delegated means we followed a local reference. Unobserved means the scanner found no matching source. A CI step can still appear.</p>
 <div id="traces"></div>`;
  const show = () => {
    const mode = document.querySelector("#evidenceFilter").value;
    const rank = (r) => (jobs(r).length ? 0 : chain(r)?.length > 1 ? 1 : chain(r) ? 2 : 3);
    const selected = rows
      .filter(
        (r) => !mode || (mode === "job" ? jobs(r).length : signalType(chain(r)).toLowerCase() === mode),
      )
      .sort((a, b) => rank(a) - rank(b) || a.name.localeCompare(b.name));
    document.querySelector("#traces").innerHTML = selected.length
      ? '<div class="table">' +
        selected
          .map(
            (r) =>
              `<div class="evidenceRow"><div>${projectLink(r)}<small>${signalType(chain(r))}</small></div><div>${trace(r, chain(r))}</div><div>${jobs(r).length ? stepLink(jobs(r)[0]) : "<small>No matching step</small>"}</div></div>`,
          )
          .join("") +
        "</div>"
      : "<p>No matches in this selection.</p>";
  };
  show();
  const change = (k, v) => {
    query.set(k, v);
    history.replaceState(null, "", "#languages/" + lang + "?" + query);
  };
  document.querySelector("#evidenceFilter").onchange = (e) => {
    change("filter", e.target.value);
    show();
  };
  document.querySelector("#langstage").onchange = (e) => {
    change("stage", e.target.value);
    languagePage(lang, query);
    document.querySelector("#langstage").focus({ preventScroll: true });
  };
  main.querySelectorAll("[data-choice]").forEach(
    (btn) =>
      (btn.onclick = () => {
        change("tool", btn.dataset.choice);
        languagePage(lang, query);
        main.querySelector("[data-choice][aria-pressed=true]").focus({ preventScroll: true });
      }),
  );
}
const dayLabels = () => [...window.study.cutoffs, observed];
const states = (r) => [...r.guide.past, r.guide];
const measures = { testing: "Test entry point", analysis: "Static analysis" };
function historyPage(language, query) {
  const lang = languageKeys.includes(language) ? language : "go";
  const metric = query.get("metric") === "analysis" ? "analysis" : "testing";
  const present = projects.filter((r) => marked(r, lang));
  const stable = present.filter((r) => states(r).every((state) => state?.roots[lang]));
  const hit = (state) => state?.direct[lang]?.[metric] === "pass";
  const appeared = count(stable, (r) => !hit(r.guide.past[0]) && hit(r.guide));
  const disappeared = count(stable, (r) => hit(r.guide.past[0]) && !hit(r.guide));
  const points = dayLabels().map((day, i) => ({ day, n: count(stable, (r) => hit(states(r)[i])) }));
  main.innerHTML = `${kicker("Historical evidence")}<h1>How practices change</h1>${tabs("history", lang)}
 <div class="spread head"><h2>${languages[lang][0]} · ${measures[metric]}</h2><select id="metric" aria-label="Practice over time">${list(Object.entries(measures), metric)}</select></div>
 <p>Follow ${stable.length} projects with the same language marker at all four observations. ${present.length - stable.length} current projects lack a comparable baseline. Earlier samples use commits reachable from the current head by midnight UTC on each cutoff date.</p>
 <div class="split historySplit"><div class="panel"><h2>Direct evidence in source</h2>
 ${points.map(({ day, n }) => `<div class="timeBar"><span>${day}</span><span class="meter"><i style="width:${pct(n, stable.length)}"></i></span><b>${n} / ${stable.length}</b></div>`).join("")}</div>
 <div class="panel guide"><h2>First to latest</h2><div class="big">${appeared} gained · ${disappeared} lost</div>
 <p>These counts describe visible commands. A change can mean a command moved into a script. Historical comparisons omit delegated sources and CI results at every date.</p></div></div>
 <h2>Compare revisions</h2><p class="note">Each observation links to the pinned revision. Incomplete histories appear last. A dash means no matching root marker or revision.</p>
 <div class="table">${[
   ...stable.sort(
     (a, b) =>
       Number(hit(b.guide) !== hit(b.guide.past[0])) - Number(hit(a.guide) !== hit(a.guide.past[0])),
   ),
   ...present.filter((r) => !stable.includes(r)),
 ]
   .map(
     (r) =>
       `<div class="historyRow"><div>${projectLink(r)}</div>${states(r)
         .map(
           (state, i) =>
             `<div><small>${dayLabels()[i]}</small>${!state?.roots[lang] ? "—" : `<span class="state ${hit(state) ? "pass" : "unknown"}">${hit(state) ? "Seen" : "Unknown"}</span><small>${at(r.repo, state.sha)}</small>`}</div>`,
         )
         .join("")}</div>`,
   )
   .join("")}</div>
 <section class="panel"><h2>Live policy observations</h2>
 ${window.study.failedSamples.map((x) => `<p>Incomplete collection · ${esc(x.at)} · ${esc(x.error)}. This attempt contributes no policy results.</p>`).join("")}<p>Branch settings and required checks are recorded at collection time. Historical commits cannot recover these settings. The initial observation is ${observed}.</p>
 ${window.study.archive.map((x) => `<p>${esc(x.observed)} · ${x.paired} matched by repository ID · ${x.added} only in the census · ${x.removed} only in this sample</p>`).join("") || "One observation so far. No policy trend yet."}
 </section>`;
  document.querySelector("#metric").onchange = (e) =>
    (location.hash = "history/" + lang + "?metric=" + e.target.value);
}
function strength(r, lang, key) {
  const row = r.guide.support[lang][key];
  const clause = window.study.languageClauses[key];
  const reviews = r.guide.reviews?.[lang]?.[key] || {};
  const lines = [
    ["declared", "Declared", "A policy statement or configuration"],
    ["connected", "Connected", "A test or analysis command in source"],
    ["executed", "Executed", "A reviewed run for this exact revision"],
    ["enforced", "Enforced", "A required gate tied to this practice"],
    ["effective", "Effective", "A measured outcome over a defined period"],
  ];
  return `<details class="strength"><summary>Evidence behind this decision</summary>
   ${lines
     .map(([k, name, help]) => {
       const review = reviews[k];
       return `<div class="layer"><div class="spread"><b>${name}</b><span class="state ${row[k] === "unknown" ? "unknown" : row[k] === "failure" ? "fail" : "pass"}">${esc(row[k])}</span></div>
     <small>${help}</small>${review ? `<p>${esc(review.basis)} · ${link(review.url, review.reviewer)} · ${esc(review.date)}</p>` : ""}
     ${k === "effective" && review ? `<p>${esc(review.metric)} · ${esc(review.window)} · ${esc(review.result)}</p>` : ""}
     ${k === "executed" && row.steps.length ? `<p>Step labels · ${row.steps.map(outcome).join(" ")}. Inspect the steps below to verify the command.</p>` : ""}</div>`;
     })
     .join("")}
   <p class="note">These observations are independent. A source pass establishes a discoverable command. A green job alone cannot establish enforcement.</p>
   <div class="actions">${link("clauses/" + key + ".yaml", "Reuse this clause")} ${correction(r, lang, key, clause)}</div></details>`;
}
function correction(r, lang, key, clause) {
  if (!profile.corrections) return "";
  const params = new URLSearchParams({
    title: "Evidence correction · " + r.name + " · " + lang + " " + key,
    body: [
      profile.title,
      r.repo + " @ " + r.sha,
      observed,
      clause.id,
      "Edition " + clause.edition,
      "Observation: " + r.guide.decisions[lang][key],
      "",
      "What should change? Please include a public, pinned source link. Omit secrets and personal data.",
    ].join("\n"),
  });
  return link(profile.corrections + "?" + params, "Draft a public correction");
}
function learn(rows, lang, tool) {
  const key = lang + "." + tool;
  const refs = rows.filter((r) => r.guide.found[key]);
  const traced = refs.find((r) => r.guide.found[key].length > 1);
  const direct = refs.find((r) => r.guide.found[key].length === 1);
  const example = traced || direct;
  const standard =
    tool === "test" ? "testing" : ["lint", "vet", "static"].includes(tool) ? "analysis" : null;
  if (!example)
    return "<p>No matching example in this cohort. Try another stage or inspect the project’s build documentation.</p>";
  return `<section class="panel lesson">
 <div class="spread"><h2>Learn from ${projectLink(example)}</h2>
 ${traced && direct ? link("#compare/" + direct.key + "/" + traced.key, "Compare two approaches") : ""}</div>
 <p>${traced ? "Follow the entry point through each local file to find the command." : "Inspect the project’s implementation at the pinned revision."}</p>
 ${trace(example, example.guide.found[key])}
 <p class="note">${tool === "config" ? "A config file can exist without any execution." : "Before adopting this example, check which targets it covers, where it runs and what a failure blocks."}</p>
 <div class="actions">${standard ? link("#standards/" + standard, "Read the requirement") + " " + link("clauses/" + standard + ".yaml", "Download clause") : ""}
 ${link("https://github.com/" + example.repo + "/tree/" + example.sha, "Inspect revision")}</div></section>`;
}

function guideDetail(r) {
  const g = r.guide;
  if (!g) return "";
  const toolsFound = Object.entries(g.roots);
  const runs = g.steps
    .map(([key, result, job, url, num]) => {
      const [lang, tool] = key.split(".");
      const title = lang === "general" ? "General " + tool : practices[lang]?.[tool]?.[0] || key;
      return `<div class="item"><b>${esc(title)}</b>${stepLink([key, result, job, url, num])}</div>`;
    })
    .join("");
  return `<section class="panel"><h2>Language evidence</h2>
 ${
   toolsFound
     .map(([lang, root]) => {
       const hits = Object.entries(g.found).filter(([k]) => k.startsWith(lang + "."));
       return `<h3>${link("#languages/" + lang, languages[lang][0])} · ${file(r, root)}</h3>
 ${Object.entries(measures)
   .map(
     ([k, label]) =>
       `<div class="spread">${link("#standards/" + k, label)} ${badge(g.decisions[lang][k])}</div>${strength(r, lang, k)}`,
   )
   .join("")}
 <details ${hits.some(([, chain]) => chain.length > 1) ? "open" : ""}><summary>Command sources (${hits.length})</summary>
 ${hits.map(([key, chain]) => `<div class="item"><b>${esc(practices[lang][key.split(".")[1]][0])}</b>${trace(r, chain)}</div>`).join("") || "No direct or delegated commands observed."}</details>
 <details><summary>Earlier source revisions</summary>${g.past
   .map(
     (
       state,
       i,
     ) => `<div class="spread">${window.study.cutoffs[i]} ${state ? at(r.repo, state.sha) : "—"}</div>
 <small>${
   state?.roots[lang]
     ? Object.entries(measures)
         .map(([k, label]) => label + " · " + (state.direct[lang][k] === "pass" ? "seen" : "unknown"))
         .join(" / ")
     : "No marker or revision"
 }</small>`,
   )
   .join("")}
 ${link("#history/" + lang, "Compare this language over time")}</details>`;
     })
     .join("") || "<p>No supported root marker detected.</p>"
 }
 ${g.skipped.length || g.limited ? "<p>Some files were unreadable or the reference budget was exhausted.</p>" : ""}
 <h3>Steps reported by GitHub</h3>
 <p class="note">These are step labels and conclusions for this commit. A step may have a custom name, and a passing step may belong to a failed job. Inspect the run for commands and logs. ${g.truncated ? "Some steps or jobs are outside the sample." : ""}</p>
 ${runs || "No matching steps observed."}
 ${
   r.timeline?.length
     ? `<h3>Policy snapshots</h3>${r.timeline
         .map(
           (t) =>
             `<details><summary>${esc(t.date)} · ${esc(t.sha.slice(0, 8))}</summary>${Object.entries(
               t.results,
             )
               .map(
                 ([k, v]) =>
                   `<div class="spread">${esc(titles[k])} ${!t.sameMembers && k.startsWith("member-") ? "Scope changed" : badge(v)}</div>`,
               )
               .join("")}</details>`,
         )
         .join("")}`
     : ""
 }
 </section>`;
}
function languageCards(first) {
  return Object.entries(window.study.languageClauses)
    .sort(([a], [b]) => Number(b === first) - Number(a === first))
    .map(([key, c]) => {
      const values = projects.flatMap((r) => Object.values(r.guide?.decisions || {}).map((d) => d[key]));
      return `<section class="panel"><h2>${link("#standards/" + key, measures[key])}</h2><p>${esc(c.must)} ${esc(c.why)}</p>
 <b>${count(values, (x) => x === "pass")} of ${values.length} language entries observed</b><p>${esc(c.fix)}</p>
 <details><summary>Clause identity and edition</summary><p>${esc(c.id)}</p><code>${esc(c.edition)}</code></details>
 ${link("clauses/" + key + ".yaml", "OpenClauseSpec YAML")}</section>`;
    })
    .join("");
}

render();
