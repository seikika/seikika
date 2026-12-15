"use strict";
const { projects, observed, clauses, windows, titles, digest } = window.study;
const main = document.querySelector("main");
const profile = window.study.profile;
const stages = [...new Set(projects.map((r) => r.stage))];
const featured = profile.featured || [];
const hasGroups = projects.some((r) => r.clo.length);
const hasInsights = projects.some((r) => r.lfx);
const fmt = (n) => (n == null ? "—" : Number(n).toLocaleString("en-US", { maximumFractionDigits: 2 }));
const esc = (value) =>
  String(value).replace(
    /[&<>"']/g,
    (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c],
  );
const cap = (word) => esc(word[0].toUpperCase() + word.slice(1));
const link = (url, label) =>
  /^(?:https:\/\/|#|clauses\/)/.test(url)
    ? '<a href="' + esc(url) + '">' + esc(label) + "</a>"
    : esc(label);
const gh = (repo) => "https://github.com/" + repo.split("/").map(encodeURIComponent).join("/");
const file = (r, path) =>
  link(gh(r.repo) + "/blob/" + r.sha + "/" + path.split("/").map(encodeURIComponent).join("/"), path);
const at = (repo, sha) => link(gh(repo) + "/tree/" + sha, sha.slice(0, 8));
const lfxUrl = (r) => "https://insights.linuxfoundation.org/project/" + encodeURIComponent(r.lfx.slug);
const pct = (n, total) => (total ? Math.round((n * 100) / total) + "%" : "—");
const count = (rows, test) => rows.filter(test).length;
const get = (id) => projects.find((r) => r.key === id || r.name.toLowerCase() === id?.toLowerCase());
const member = (r) => r.clo.filter((m) => m[4] === false);
const health = (r) => r.lfx?.scores.healthScoreV2;
const score = (r) =>
  health(r) == null ? "—" : fmt(health(r)) + " / " + fmt(r.lfx.scores.healthMaxScore);
const list = (values, current) =>
  values
    .map(([k, v]) => `<option value="${esc(k)}" ${k === current ? "selected" : ""}>${esc(v)}</option>`)
    .join("");
const badge = (v) =>
  `<span class="state ${v}">${{ pass: "Pass", fail: "Gap", unknown: "Unknown", na: "Outside scope" }[v]}</span>`;
const stage = (r) => `<span class="stage ${esc(r.stage)}">${cap(r.stage)}</span>`;
const projectLink = (r) => link("#project/" + r.key, r.name);
const eligible = (l) =>
  l.repos.filter((repo) => ![...l.archived, ...l.excluded, ...l.unavailable].includes(repo));
const goRows = projects.filter((r) => r.go);
const tools = {
  test: [
    "go test",
    "Run tests",
    "Runs package tests. A project can also wrap this in a script or another build system.",
    "https://pkg.go.dev/cmd/go#hdr-Test_packages",
  ],
  race: [
    "go test -race",
    "Catch data races",
    "Instruments the tested code to find concurrent memory access bugs. Only paths reached during the run are checked.",
    "https://go.dev/doc/articles/race_detector",
  ],
  coverage: [
    "go test -cover",
    "Measure test reach",
    "Reports which statements ran. A flag alone establishes neither a percentage nor a quality threshold.",
    "https://go.dev/blog/cover",
  ],
  format: [
    "gofmt and friends",
    "Keep formatting consistent",
    "gofmt applies Go conventions. go fmt, goimports and gofumpt are also counted here.",
    "https://go.dev/cmd/gofmt/",
  ],
  vet: [
    "go vet",
    "Find suspicious code",
    "Looks for likely mistakes such as incorrect formatting arguments. This counts explicit vet commands only.",
    "https://pkg.go.dev/cmd/vet",
  ],
  lint: [
    "golangci-lint",
    "Combine linters",
    "Runs a configurable collection of analyzers. The selected rules can vary widely between projects.",
    "https://golangci-lint.run/",
  ],
  config: [
    ".golangci configuration",
    "Share lint settings",
    "A root configuration file records lint policy. It can exist even when the linter never runs.",
    "https://golangci-lint.run/docs/configuration/file/",
  ],
  static: [
    "Staticcheck",
    "Analyze Go code",
    "Finds bugs, obsolete API usage and simplifications. Bundled analyzers may be invisible here.",
    "https://staticcheck.dev/docs/",
  ],
  tidy: [
    "go mod tidy",
    "Keep dependencies aligned",
    "Adds missing module requirements and removes unused ones. A script may also check for an unexpected diff.",
    "https://go.dev/ref/mod#go-mod-tidy",
  ],
  vuln: [
    "govulncheck",
    "Check known vulnerabilities",
    "Uses the Go vulnerability database to identify exposure. A command cannot tell us which findings remain open.",
    "https://go.dev/doc/security/vuln/",
  ],
  fuzz: [
    "go test -fuzz",
    "Explore unusual inputs",
    "Generates inputs to find unexpected behavior. This counts explicit fuzz runs, leaving seed tests and external fuzzing out.",
    "https://go.dev/doc/security/fuzz/",
  ],
};
function activity(r, full = false) {
  if (!r.history) return "Unknown";
  const peak = Math.max(...r.history, 1);
  return `<div class="${full ? "hist" : "spark"}" role="img" aria-label="Commits in four consecutive 90-day windows: ${r.history.join(", ")}">${r.history
    .map(
      (n, i) =>
        `<div title="${windows[i].join(" to ")} · ${n} commits"><i style="height:${n ? Math.max(3, (100 * n) / peak) : 1}%"></i>${full ? `<b>${fmt(n)}</b><small>${windows[i][0]}<br>to ${windows[i][1]}</small>` : ""}</div>`,
    )
    .join("")}</div>`;
}
const kicker = (text) => `<div class="eyebrow">${text} &nbsp; / &nbsp; ${observed}</div>`;
function intro() {
  const pairs = projects.filter(
    (r) => member(r).length > 1 && member(r).some((m) => m[0].toLowerCase() === r.repo?.toLowerCase()),
  );
  const first = count(pairs, (r) => r.protected),
    all = count(pairs, (r) => r.results["member-protection"] === "pass");
  return `<section class="hero"><div>${kicker("Engineering field guide")}<h1>${esc(profile.title)}</h1>
 <p>${esc(profile.description)}</p>
 <div class="actions"><a class="button" href="#languages">Explore languages</a>${projectLink(get(featured[0]) || projects[0])}</div></div>
 ${
   pairs.length
     ? `<div class="plot"><div class="spread"><b>Default branch protection</b><small>${pairs.length} multi-repo projects</small></div>
 ${[
   ["Primary repository", first],
   ["Every active member", all],
 ]
   .map(
     ([title, n]) =>
       `<div class="spread"><span>${title}</span><strong>${n} of ${pairs.length}</strong></div><div class="meter"><i style="width:${pct(n, pairs.length)}"></i></div>`,
   )
   .join("")}
 <a href="#projects?signal=gap">${first - all} projects with gaps beyond the primary</a></div>`
     : `<div class="plot"><h2>Evidence by language</h2>${languageKeys.map((k) => `<div class="spread">${link("#languages/" + k, languages[k][0])}<b>${count(projects, (r) => marked(r, k))} repositories</b></div>`).join("")}</div>`
 }</section>
 <div class="metrics">${[
   [projects.length, "Projects"],
   [goRows.length, "Root Go projects"],
   hasInsights
     ? [count(projects, (r) => health(r) != null), "LFX health scores"]
     : [count(projects, (r) => r.card), "OpenSSF scans"],
   [count(projects, (r) => r.history), "Commit histories"],
 ]
   .map(([n, t]) => `<div><strong>${n}</strong>${t}</div>`)
   .join("")}</div>`;
}
// A pinned reading example is kept separate from automatic detections.
function walkthrough(r) {
  const ex = profile.example;
  if (!ex || !r || r.repo !== ex.repo || r.sha !== ex.sha) return "";
  const base = gh(r.repo) + "/blob/" + r.sha + "/";
  return `<p class="note"><b>${esc(ex.topic)}</b> The ${link(base + ex.start, "entry point")} delegates to a ${link(base + ex.end, "test script")}. The language guide follows this chain. The direct scan stops at the root file.</p>`;
}
function fieldGuide(rows, tool) {
  const stageRows = stages.map((s) => rows.filter((r) => r.stage === s));
  const [name, purpose, body, ref] = tools[tool];
  const matches = count(rows, (r) => r.go.paths[tool]);
  return `<div class="sectionTop">${kicker("Go field guide")}<h1>How projects use Go</h1>
 <p>We found a root <code>go.mod</code> or <code>go.work</code> in <b>${goRows.length} of ${count(projects, (r) => r.goScanned)}</b> inspected primary repositories. Nested modules may be missing. Select a signal to see its meaning and where it appears.</p></div>
 <section class="split"><div class="panel"><h2>Practice signals</h2><p class="note">Share of ${rows.length} Go projects in the selected stage</p>
 ${Object.keys(tools)
   .sort((a, b) => count(rows, (r) => r.go.paths[b]) - count(rows, (r) => r.go.paths[a]))
   .map((k) => {
     const n = count(rows, (r) => r.go.paths[k]);
     return `<button class="bar" data-tool="${k}" aria-pressed="${tool === k}"><span>${tools[k][0]}</span><span class="meter"><i style="width:${pct(n, rows.length)}"></i></span><b>${n}</b></button>`;
   })
   .join("")}</div>
 <div class="panel guide"><code>${name}</code><h2>${purpose}</h2><p>${body} ${link(ref, "Tool guide")}</p>
 <div class="big">${pct(matches, rows.length)}</div><b>${matches} of ${rows.length} repositories</b>
 <p class="note">Detected in ${tool === "config" ? "a nonempty root file" : "a Make recipe or GitHub Actions step"}. An unobserved signal may live elsewhere.</p>
 <div class="stages">${stageRows
   .map((subset, i) => [subset, i])
   .filter(([s]) => s.length)
   .map(
     ([s, i]) => `<div>${cap(stages[i])} <b>${count(s, (r) => r.go.paths[tool])} / ${s.length}</b></div>`,
   )
   .join("")}</div>
 <a href="#standards">Read the detection rules</a></div></section>${tool === "test" && profile.example ? walkthrough(rows.find((r) => r.repo === profile.example.repo)) : ""}`;
}
function directory(go, params) {
  const tool = Object.hasOwn(tools, params.get("tool")) ? params.get("tool") : "test";
  const s = params.get("stage") || "";
  const base = (go ? goRows : projects).filter((r) => !s || s === r.stage);
  const signal = params.get("signal") || (go ? "found" : "all");
  const filters = go
    ? {
        found: ["Signal found", (r) => r.go.paths[tool]],
        absent: ["Not observed", (r) => !r.go.paths[tool]],
        all: ["All Go projects", () => true],
      }
    : {
        all: ["All evidence", () => true],
        gap: [
          "Member protection gaps",
          (r) =>
            r.protected &&
            r.results["member-protection"] === "fail" &&
            member(r).some((m) => m[0].toLowerCase() === r.repo?.toLowerCase()),
        ],
        unknown: ["Missing LFX grade", (r) => health(r) == null],
        security: ["No local security file", (r) => r.results.security === "fail"],
        unprotected: ["Primary unprotected", (r) => r.protected === false],
        card: ["With OpenSSF scan", (r) => r.card],
      };
  if (!hasGroups) delete filters.gap;
  if (!hasInsights) delete filters.unknown;
  const options = Object.entries(filters).map(([k, v]) => [k, v[0]]);
  main.innerHTML =
    (go ? fieldGuide(base, tool) : intro()) +
    `
 <div class="spread head"><h2>${go ? tools[tool][0] : "Project directory"}</h2><span id="summary" role="status"></span></div>
 <div class="controls"><input type="search" id="search" placeholder="Find a project or repository" aria-label="Find a project or repository">
 <select id="stage" aria-label="Maturity stage">${list([["", "All stages"], ...stages.map((s) => [s, cap(s)])], s)}</select>
 <select id="signal" aria-label="Evidence filter">${list(options, signal)}</select>
 <select id="sort" aria-label="Sort projects">${list(
   [
     ["featured", "Featured first"],
     ["name", "Name A–Z"],
     ["size", "Most members"],
     ["recent", "Most commits"],
   ],
   params.get("sort"),
 )}</select></div>
 <div id="table"></div>
 <p class="note">${go ? "Version comes from the root go directive. Open a project to see available CI results." : "Branch and checks refer to the primary only. External scores use their own dates and scopes."} Activity shows four 90-day windows, scaled to each row. A dash means unavailable.</p>`;
  const search = document.querySelector("#search");
  search.value = params.get("q") || "";
  function change(k, v) {
    params.delete("page");
    if (v) params.set(k, v);
    else params.delete(k);
    history.replaceState(null, "", "#" + (go ? "go" : "projects") + "?" + params);
  }
  function show() {
    const q = search.value.trim().toLowerCase(),
      filter = document.querySelector("#signal").value;

    const rank = (r) => (featured.includes(r.name) ? featured.indexOf(r.name) : 100);
    const sort = {
      featured: rank,
      name: () => 0,
      size: (r) => -member(r).length,
      recent: (r) => -(r.history?.[3] ?? -1),
    }[document.querySelector("#sort").value];
    const rows = base
      .filter(
        (r) =>
          filters[filter][1](r) &&
          [r.name, r.repo, ...r.clo.map((m) => m[0])].some((v) => v?.toLowerCase().includes(q)),
      )
      .sort((a, b) => sort(a) - sort(b) || a.name.localeCompare(b.name));
    const page = Math.min(
      Math.max(0, Math.trunc(Number(params.get("page"))) || 0),
      Math.max(0, Math.ceil(rows.length / 20) - 1),
    );
    document.querySelector("#summary").textContent = rows.length + " matching projects";
    const labels = go
      ? ["Project", "Go version", "Evidence in source", "Matched jobs", "Activity"]
      : [
          "Project",
          "Branch",
          "Named checks",
          hasGroups ? "Members" : "Languages",
          hasInsights ? "LFX health" : "OpenSSF /10",
          "Activity",
        ];
    document.querySelector("#table").innerHTML = !rows.length
      ? '<p>No projects match. <a href="#' + (go ? "go" : "projects") + '">Reset filters</a></p>'
      : `<div class="table"><div class="row labels ${go ? "g" : ""}">${labels.map((l) => "<b>" + l + "</b>").join("")}</div>${rows
          .slice(page * 20, page * 20 + 20)
          .map((r) => {
            const paths = r.go?.paths[tool],
              jobs = r.go?.jobs.filter((j) => j[0] === tool);
            const values = go
              ? [
                  esc(r.go.version || "—"),
                  paths
                    ? file(r, paths[0]) + (paths.length > 1 ? " +" + (paths.length - 1) : "")
                    : "Not observed",
                  jobs.length ? link(jobs[0][2], jobs[0][1]) : "—",
                  activity(r),
                ]
              : [
                  badge(r.results.protected),
                  fmt(r.contexts),
                  hasGroups
                    ? r.clo.length
                      ? member(r).length
                      : "—"
                    : Object.keys(r.guide?.roots || {}).length,
                  hasInsights ? score(r) : fmt(r.card?.score),
                  activity(r),
                ];
            return `<div class="row ${go ? "g" : ""}"><div><strong>${projectLink(r)}</strong>${stage(r)}<small>${esc(r.repo || "No primary")}</small></div>${values.map((v, i) => `<div data-label="${labels[i + 1]}">${v}</div>`).join("")}</div>`;
          })
          .join(
            "",
          )}</div><div class="pager"><button data-page="${page - 1}" ${page === 0 ? "disabled" : ""}>Previous</button>Page ${page + 1} of ${Math.ceil(rows.length / 20)}<button data-page="${page + 1}" ${page * 20 + 20 >= rows.length ? "disabled" : ""}>Next</button></div>`;
    main.querySelectorAll("[data-page]").forEach(
      (btn) =>
        (btn.onclick = () => {
          change("page", btn.dataset.page);
          show();
          search.scrollIntoView({ block: "center" });
          search.focus({ preventScroll: true });
        }),
    );
  }
  search.oninput = () => {
    change("q", search.value);
    show();
  };
  for (const key of ["stage", "signal", "sort"])
    document.querySelector("#" + key).onchange = (e) => {
      change(key, e.target.value);
      if (key === "stage") {
        directory(go, params);
        document.querySelector("#stage").focus({ preventScroll: true });
      } else show();
    };
  main.querySelectorAll("[data-tool]").forEach(
    (b) =>
      (b.onclick = () => {
        change("tool", b.dataset.tool);
        change("signal", "found");
        directory(true, params);
        main.querySelector("[aria-pressed=true]").focus({ preventScroll: true });
      }),
  );
  show();
}
function checks(r, keys) {
  return keys
    .map((k) => {
      const c = clauses[k],
        v = r.results[k];
      const fact = {
        protected: "Branch protected: " + esc(r.protected ?? "unknown"),
        checks: "Visible named contexts: " + fmt(r.contexts),
        security: r.security?.length
          ? r.security.map((p) => file(r, p)).join(", ")
          : r.org
            ? "Organization fallback found (blob " + esc(r.org.slice(0, 8)) + ")."
            : "No local file recorded.",
        "member-protection": "Protected members: " + fraction(r, 2),
        "member-checks": "Members with visible checks: " + fraction(r, 3),
        "go-version": "Go directive: " + esc(r.go?.version || "unobserved"),
        "go-tests": "Source signals below",
        "go-analysis": "Source signals below",
      }[k];
      return `<details><summary>${badge(v)} ${esc(titles[k])}</summary>
 <p>${esc(c.must)}</p><b>${fact}</b><p>${esc(c.why)} ${v === "pass" ? "" : esc(c.fix)}</p>
 ${link("#standards/" + k, "View standard and adoption steps")}</details>`;
    })
    .join("");
}
function fraction(r, index) {
  const group = member(r);
  return group.length ? count(group, (m) => m[index] > 0) + " / " + group.length : "—";
}
function goDetail(r) {
  if (!r.go)
    return `<p>${r.goScanned ? "No root go.mod or go.work detected. Nested modules were outside this scan." : "Go files were not assessed."}</p>`;
  const g = r.go;
  return `<p>${file(r, g.root)} · Go ${esc(g.version || "version unknown")} · ${link("#go", "Compare Go practices")}</p>
 ${checks(r, ["go-version", "go-tests", "go-analysis"])}
 <h3>Source signals</h3>
 ${walkthrough(r)}
 ${Object.entries(g.indirect || {})
   .map(
     ([source, target]) =>
       "<p>" +
       file(r, source) +
       " points to " +
       file(r, target) +
       ". The original scan stops here. See Language evidence for traced files.</p>",
   )
   .join("")}
 ${
   Object.entries(g.paths)
     .map(
       ([
         k,
         paths,
       ]) => `<div class="item"><div>${link("#go?tool=" + k, tools[k][0])}<small>${tools[k][1]}</small></div>
 <div>${paths.map((p) => file(r, p)).join("<br>")}</div></div>`,
     )
     .join("") || "No recognized commands or config."
 }
 ${g.skipped.length ? "<p>Unreadable inputs: " + g.skipped.map((p) => file(r, p)).join(", ") + "</p>" : ""}
 <h3>GitHub jobs at this commit</h3>
 <p class="note">Matched by job name. Inspect logs to confirm commands and outcomes. ${g.truncated ? "Limited to the first 100 contexts." : ""}</p>
 ${g.jobs.map(([k, result, url]) => `<div class="spread"><span>${tools[k][0]}</span>${link(url, result)}</div>`).join("") || "No matching job name observed."}`;
}
function external(r) {
  const l = r.lfx,
    c = r.card;
  return `${
    hasInsights
      ? `<h2>LFX Insights</h2>${
          l
            ? `<div class="big">${score(r)}</div>
 <p>${esc(l.scores.lifecycleLabel || "Lifecycle unavailable")} · ${link(lfxUrl(r), "Open LFX Insights")}</p>
 ${[
   ["Maintainers", "maintainerHealthScoreV2", 40],
   ["Security and supply chain", "securitySupplyChainScoreV2", 35],
   ["Development activity", "developmentActivityScoreV2", 25],
 ]
   .map(([label, k, max]) => `<div class="spread">${label}<b>${fmt(l.scores[k])} / ${max}</b></div>`)
   .join("")}
 <p>${eligible(l).length} of ${l.repos.length} repositories remain after listed exclusions. These are candidates, and actual inputs vary per metric.</p>
 <details><summary>Inventory and response times</summary>
 ${["Issue", "Pr"].map((k) => `<p>Median ${k === "Pr" ? "PR" : "issue"} response · ${l.signals["median" + k + "ResponseS"] == null ? "unknown" : fmt(l.signals["median" + k + "ResponseS"] / 3600) + " hours"}</p>`).join("")}
 <div class="scrollbox">${l.repos.map((repo) => `<div>${link(gh(repo), repo)}<small>${["archived", "unavailable", "excluded"].filter((k) => l[k].includes(repo)).join(", ") || "candidate"}</small></div>`).join("")}</div></details>`
            : "<p>Unknown. No verified project and primary repository match.</p>"
        }`
      : ""
  }
 <h2>OpenSSF Scorecard</h2>${
   c
     ? `<h3>${fmt(c.score)} / 10 · ${esc(c.date.slice(0, 10))}</h3><p>Primary repository · ${at(r.repo, c.commit)} · ${esc(c.version)} ${c.commit === r.sha ? "" : "· Different revision"}</p>
 <details><summary>Inspect ${Object.keys(c.checks).length} checks</summary>${Object.entries(c.checks)
   .map(([k, v]) => `<div class="spread">${esc(k)}<b>${fmt(v)}</b></div>`)
   .join("")}</details>`
     : "<p>No matching public scan in this snapshot.</p>"
 }
 <p class="note">External scores use different scopes, dates and methods. Seikika keeps them separate.</p>`;
}
function project(r) {
  const repos = member(r);
  main.innerHTML = `<a href="#projects">Project directory</a><div class="spread head"><h1>${esc(r.name)}</h1>
 <div class="actions">${stage(r)}<a class="button" href="#compare/${r.key}">Compare</a><button id="save">Save JSON</button></div></div>
 <p>Observed ${observed} · ${r.repo ? link(gh(r.repo), r.repo) + " · " + at(r.repo, r.sha) + " · " + esc(r.branch) + (r.archived ? " · Repository archived" : "") : "No verified primary repository"}</p>
 <div class="columns"><div><section class="panel"><h2>Primary repository</h2>
 ${checks(r, ["protected", "checks", "security"])}
 <p class="note">Zero named contexts can mean hidden rules. A missing local security file can coexist with inherited guidance.</p>
 <h3>Commit activity</h3>${activity(r, true)}
 <p class="note">Commits reachable from the pinned head in each 90-day window. Volume alone cannot establish quality.</p>
 ${r.prior ? changes(r) : ""}</section>
 ${guideDetail(r)}
 ${r.go ? '<section class="panel"><h2>Original Go survey</h2><p class="note">These eight project-level standards use the initial direct scan. Language evidence above includes additional linked files.</p>' + goDetail(r) + "</section>" : ""}
 ${
   hasGroups
     ? `<section class="panel"><h2>Member repositories</h2>
 <p>${repos.length} active of ${r.clo.length} registered in the supplied group. ${repos.length ? "" : "No member assessment available."}</p>
 ${checks(r, ["member-protection", "member-checks"])}
 ${r.clo.length ? `<label>Repository role <select id="role">${list([["all", "All roles"], ...Array.from(new Set(r.clo.map((m) => m[5])), (x) => [x, x])], "all")}</select></label><div id="repos"></div>` : ""}</section>`
     : ""
 }</div>
 <aside><section class="panel">${external(r)}</section><section class="panel"><h2>Reproduce this result</h2><p>Download the package, run it offline and inspect the same native decisions.</p><a href="#standards">Adoption guide</a></section></aside></div>`;
  const role = document.querySelector("#role");
  if (role) {
    role.onchange = () => {
      document.querySelector("#repos").innerHTML = r.clo
        .filter((m) => role.value === "all" || m[5] === role.value)
        .map(
          ([repo, sha, branch, n, archived, kind]) =>
            `<div class="item"><div>${link(gh(repo), repo)}<small>${esc(kind)} · ${at(repo, sha)}</small></div><div>${archived ? "Archived · excluded" : branch == null ? "Unknown" : branch ? "Protected" : "Unprotected"}<small>${fmt(n)} named checks</small></div></div>`,
        )
        .join("");
    };
    role.onchange();
  }
  document.querySelector("#save").onclick = () => {
    const a = document.createElement("a");
    a.href = URL.createObjectURL(
      new Blob([JSON.stringify({ observed, windows, clauses, project: r }, null, 2)], {
        type: "application/json",
      }),
    );
    a.download = r.key + ".json";
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 1000);
  };
}
function changes(r) {
  const p = r.prior;
  return (
    "<h3>Since " +
    esc(p.date) +
    "</h3>" +
    Object.keys(clauses)
      .map(
        (k) =>
          `<div class="spread">${esc(titles[k])}<b>${!p.sameMembers && k.startsWith("member-") ? "Scope changed" : p.results[k] + " to " + r.results[k]}</b></div>`,
      )
      .join("")
  );
}
function compare(a, b) {
  const one = get(a) || get(featured[0]) || projects[0],
    two =
      get(b) || featured.map(get).find((x) => x && x !== one) || projects.find((x) => x !== one) || one;
  const fields = [
    ["Stage", stage],
    ["Primary", (r) => (r.repo ? at(r.repo, r.sha) : "—")],
    ...(hasInsights
      ? [
          ["LFX health", score],
          ["LFX candidates", (r) => (r.lfx ? eligible(r.lfx).length : "—")],
        ]
      : []),
    ["OpenSSF primary", (r) => fmt(r.card?.score)],
    ["Primary protected", (r) => badge(r.results.protected)],
    ["Named checks", (r) => fmt(r.contexts)],
    ["Local security file", (r) => badge(r.results.security)],
    ...(hasGroups
      ? [
          ["Members protected", (r) => fraction(r, 2)],
          ["Members with checks", (r) => fraction(r, 3)],
        ]
      : []),
    ["Last 90 days · commits", (r) => fmt(r.history?.[3])],
    ...languageKeys.flatMap((lang) =>
      Object.entries(measures).map(([key, label]) => [
        link("#languages/" + lang, languages[lang][0] + " · " + label),
        (r) => (marked(r, lang) ? badge(r.guide.decisions[lang][key]) : "—"),
      ]),
    ),
    ["Go version", (r) => esc(r.go?.version || "—")],
    ...Object.keys(tools).map((k) => [
      link("#go?tool=" + k, tools[k][0]),
      (r) => (r.go?.paths[k] ? file(r, r.go.paths[k][0]) : "—"),
    ]),
  ];
  main.innerHTML = `${kicker("Side by side")}<h1>Compare projects</h1><p>Compare evidence from the same snapshot. Membership differs by source. A dash means no observation.</p>
 <div class="panel compare"><div class="pair"><b>Choose projects</b>${[one, two]
   .map(
     (r, i) =>
       `<div><select aria-label="Project ${i + 1}">${list(
         projects.map((p) => [p.key, p.name]),
         r.key,
       )}</select>${projectLink(r)}</div>`,
   )
   .join("")}</div>
 ${fields.map(([label, fn]) => `<div class="pair"><b>${label}</b><div>${fn(one)}</div><div>${fn(two)}</div></div>`).join("")}</div>`;
  const selects = main.querySelectorAll("select");
  for (const s of selects)
    s.onchange = () => (location.hash = "compare/" + selects[0].value + "/" + selects[1].value);
}
function standards(k) {
  const order = Object.keys(clauses).sort((a, b) => (b === k) - (a === k));
  main.innerHTML = `${kicker("Methods and reuse")}<h1>Standards and evidence</h1>
 <p>These are independent, illustrative checks. No overall grade is assigned. Evidence gaps stay unknown and leave the applicable denominator. The native report calls these skipped.</p>
 <div class="actions"><a class="button" href="practice-kit.zip" download>Download practice kit</a><a href="practice-kit.sha256" download>Kit checksum</a><a href="inputs.json" download>Evidence JSON</a><a href="report/index.html">Native report</a></div>
 <div class="columns"><div>${["testing", "analysis"].includes(k) ? languageCards(k) : ""}${order
   .map((key) => {
     const c = clauses[key],
       eligible = projects.filter((r) => !key.startsWith("go-") || r.go),
       n = (v) => count(eligible, (r) => r.results[key] === v);
     return `<section class="panel"><h2>${link("#standards/" + key, titles[key])}</h2><p>${esc(c.must)}</p><p>${esc(c.why)}</p>
 <div class="spread"><b>${n("pass")} pass</b><b>${n("fail")} gap</b><b>${n("unknown")} unknown</b></div><p>${esc(c.fix)}</p>
 <details><summary>Clause identity and edition</summary><p>${esc(c.id)}</p><code>${esc(c.edition)}</code></details>
 ${link("clauses/" + key + ".yaml", "OpenClauseSpec YAML")}</section>`;
   })
   .join("")}${["testing", "analysis"].includes(k) ? "" : languageCards(k)}</div>
 <aside><section class="panel"><h2>Run it locally</h2><p>Unzip the kit. With Seikika 0.12.1, Python 3.12 and PyYAML 6.0.3 installed, run</p>
 <pre>seikika report .seikika
python3 build.py out</pre><p>Use a clause on its own or adopt the included packages. The kit reads the frozen snapshot by default.</p>
 <small>Evidence SHA-256</small><code>${digest}</code></section>
 <section class="panel"><h2>Scope and sources</h2>
 <p>${esc(profile.description)}</p><p>${profile.sources.map(([title, url]) => link(url, title)).join(" · ")}</p><p>Branch settings were observed on the snapshot date and can change independently of code.</p>
 <p>${link("https://insights.linuxfoundation.org/docs/metrics/health-score/index.html", "LFX methodology")} uses separate maintainer, supply chain and activity dimensions. We display published figures when both slug and repository match. ${link("https://scorecard.dev/", "OpenSSF Scorecard")} checks refer to each scan’s own revision.</p>
 <h3>Evidence limits</h3>${profile.validation ? `<p>${esc(profile.validation)}</p>` : ""}<p>A source match does not prove that a check is required or effective. Missing evidence can mean an unsupported build system. Review a pinned example before adopting a practice.</p>
 <h3>Language guides</h3><p>Each root marker creates a separate language entry. A direct command or a traced entry point can establish source evidence. We inspect up to 32 additional files through three local references. External workflows, dynamic commands and nested modules can escape this scan. A command may be conditional or unused.</p>
 <p>The history view applies the same direct scan to three earlier commits. GitHub step evidence covers up to 40 contexts with 40 steps each at the current head. Step labels are separate from source decisions. Unknown evidence never earns a pass.</p>
 <a href="signals.json" download>Download language evidence</a><small>SHA-256</small><code>${window.study.signalDigest}</code>
 <h3>Original Go analysis</h3><p>Go results cover root projects only. We look for direct invocations in Makefile and GNUmakefile recipes and GitHub Actions run steps, plus three named actions. Configuration alone cannot pass static analysis. A missing invocation stays unknown. Scripts, reusable workflows, nested modules and most variable expansions can hide checks.</p>
 <p>Job labels are hints from up to 100 GitHub status contexts per revision. A matching label is not proof of command execution or test coverage. We do not run third-party code.</p></section></aside></div>`;
}
function render() {
  const [path, query] = location.hash.slice(1).split("?");
  const [view, a, b] = path.split("/");
  if (view === "main" && main.querySelector("h1")) {
    main.focus();
    return;
  }
  const r = view === "project" && get(a);
  const active = r
    ? "projects"
    : view === "go"
      ? "languages"
      : ["languages", "history", "compare", "standards"].includes(view)
        ? view
        : "projects";
  document.querySelectorAll("nav a").forEach((anchor) => {
    if (anchor.hash === "#" + active) anchor.setAttribute("aria-current", "page");
    else anchor.removeAttribute("aria-current");
  });
  if (r) project(r);
  else if (view === "languages") languagePage(a, new URLSearchParams(query));
  else if (view === "history") historyPage(a, new URLSearchParams(query));
  else if (view === "compare") compare(a, b);
  else if (view === "standards") standards(a);
  else directory(view === "go", new URLSearchParams(query));
  document.title = main.querySelector("h1").textContent + " · Seikika";
  window.scrollTo(0, 0);
  main.focus({ preventScroll: true });
}
addEventListener("hashchange", render);
