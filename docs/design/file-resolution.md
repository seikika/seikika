# File resolution: what a file is, what owns it and what checks it

*Status: built (D01M9CRSW2S96VQCG91H9CDSGZN). About the box: the core carries Linguist's rules
compiled in, reads the operator's `languages:` section, and remembers the answer as two reserved
kinds, `Language` and `Unit`. Tools such as tokei and Open Code Review add their facts to those
kinds instead of bringing their own notion of a language. Related:
[reserved-kinds.md](reserved-kinds.md), [language-statistics.md](language-statistics.md) (tokei),
[seikika-and-tools.md](seikika-and-tools.md), and the experiments in
[experiments/language-resolution](../../experiments/language-resolution/README.md).*

---

## 1. Conclusion

**One answer, from policy alone, in milliseconds.** `seikika resolve PATH` gives any path, even
one that doesn't exist yet, its language, the units that own it and the tools, standards,
checklists and skill that apply to it. Nothing is collected and no connector runs. The same
resolver writes the `language` and `unit` records that feed the reserved kinds, so the portal's
pages and scorecards show the same answer that preflight gives an agent.

| Question | Answered by | Where |
|---|---|---|
| What language is it? | GitHub Linguist's rules, through [`seikika-linguist`](https://github.com/seikika/linguist), plus the portal's `registry` and `prefer` | §3 |
| What owns it? | Ecosystem manifests (Cargo, npm, Python, Go, Bazel, Helm, Terraform), the portal's own manifests and globs, and always the checkout | §4 |
| What checks it? | The language's profile and its dialects: tools by role and run mode, standards by language or by unit, review checklists, a skill | §5 |
| What entity is the owner? | `units.attach`: a kind and an id template per ecosystem | §4.2 |
| Where does it show? | `seikika resolve`, preflight's `resolution` block, the `Language` and `Unit` pages | §6 |

## 2. The two kinds

Both are reserved and core-fed ([reserved-kinds.md](reserved-kinds.md) §2.1). The core connector
`seikika-languages`, a `builtin:runner` job of `seikika resolve --records --portal <portal>`, feeds
them. It is added only when the manifest has a `languages` key, even an empty one; without it,
both kinds take native values only and the portal's outputs don't change.

| Kind | Id | Holds |
|---|---|---|
| `Language` | `language:<slug>` | Linguist's type, color and group; files, bytes and share of the detectable code; generated, vendored, documentation and excluded file counts; whether it has a profile, its ungoverned files, its dialects, tools, standards, checklists and skill; the units it appears in |
| `Unit` | `unit:<ecosystem>/<path>` | Its manifest, name, whether it is only a workspace root, its parent unit, the portal entity it is (`subject`), files and bytes, its languages by bytes and its primary programming or markup language |

**The slug** is the Linguist name lowercased, with `++` as `pp`, `#` as `sharp`, and every other
run of characters outside `a-z0-9` as `-`: `C++` is `cpp`, `C#` is `csharp`, `Jupyter Notebook` is
`jupyter-notebook`. All 849 Linguist names have distinct slugs, and `validate` refuses a registry
language whose slug is empty or taken (`languages.registry`).

**Share** counts only detectable bytes: programming and markup files that are none of generated,
vendored and documentation, or that `.gitattributes` marks `linguist-detectable`, as GitHub's
language bar does.

## 3. Classification

The order is Linguist's, with the portal's own declarations first at each step:

| Step | Decides when | `strategy` |
|---|---|---|
| `.gitattributes` `linguist-language` | Any file under a matching pattern. Nested files win over the root's, later lines over earlier ones, and `!attr` resets | `gitattributes` |
| Registry `paths` | The path matches a registry language's globs | `registry` |
| Modeline | Vim or Emacs modeline in the file | `modeline` |
| Filename | Registry filenames, then Linguist's (`Dockerfile`, `Cargo.lock`) | `filename` |
| Shebang | Registry interpreters, then Linguist's (`#!/usr/bin/env python3`) | `shebang` |
| Extension | The longest registry extension, then Linguist's | `extension` |
| Heuristics | Linguist's content rules narrow the candidates | `heuristics` |
| `prefer` | The portal names a language for an extension that stays ambiguous | `prefer` |
| Popular | Exactly one remaining candidate is in Linguist's popular list | `popular` |

Each step narrows the candidates of the one before, as in Linguist. What no step settles is
`ambiguous`, with its candidates listed; there is no Bayesian classifier, so a guess is never
reported as an answer. Extensions match ignoring case, as in Linguist (`X.PY` is Python). A path
that doesn't exist yet is classified as the empty file it starts as. For a file with no text yet,
new or empty, the portal's `prefer` comes before the heuristics, because several of Linguist's
rules (`.h` is C, `.typ` is XML) fall back on text that has nothing in it. So a new `.yml` is YAML
and a new `.md` Markdown, `prefer: {.h: C++}` still settles a new header, and the answer doesn't
change when the file is first saved empty.

The flags come from Linguist too, each overridable by `.gitattributes`: `binary` (a NUL byte in
the first 8,000 bytes, git's rule), `generated` (Linguist's `generated.rb`), `vendored`
(`vendor.yml`), `documentation` (`documentation.yml`) and `detectable`.

## 4. Units

### 4.1 Discovery

| Ecosystem | Manifest | Name | Workspace root when |
|---|---|---|---|
| `cargo` | `Cargo.toml` | `[package].name` | it has `[workspace]` and no `[package]` |
| `npm` | `package.json` | `name` | it has `workspaces`, or `pnpm-workspace.yaml` sits beside it |
| `python` | `pyproject.toml` | `[project].name` or `[tool.poetry].name` | it has only `[tool.uv.workspace]` |
| `go` | `go.mod` | the module path | never |
| `bazel` | `BUILD`, `BUILD.bazel` | the directory's name | never |
| `helm` | `Chart.yaml` | `name` | never |
| `terraform` | any `*.tf` | the directory's name | never |
| a portal ecosystem | `units.manifests`: a file name or a path suffix | the directory's name | never |
| a glob ecosystem | `units.globs`: directories | the directory's name | never |
| `repository` | the checkout | the checkout's directory name | never |

A manifest that names no project is no unit: a `Cargo.toml` with neither `[package]` nor
`[workspace]`, or a `pyproject.toml` that only configures tools. A `package.json` without a `name`
is still a project (a private root) and takes its directory's name, as the other adapters do.

A file's units are every unit whose directory contains it, innermost first. One directory can hold
several (a Cargo crate that is also a Bazel package). `units.ecosystems` limits the built-in
adapters, and `units.exclude` skips manifests under the globs it lists. A unit's `parent` is the
nearest unit above it. Portal and glob ecosystems take names of their own: reusing a built-in one,
or `repository`, is a `languages.attach` error, and `attach` must name an ecosystem some unit can
have, so not one that `units.ecosystems` turns off.

`seikika resolve` for a few paths reads only the manifests above each path, so it never walks the
checkout; `--records` and the connector read the whole file list once.

### 4.2 Attach: the portal entity a unit is

```yaml
languages:
  units:
    attach:
      cargo: {kind: Crate, id: "crate:{name}"}
      npm: {kind: PackageJson, id: "package-json:{manifest}"}
      repository: {kind: Repository, id: "repo:acme/app"}
```

The template takes `{name}`, `{path}`, `{manifest}` and `{ecosystem}`. A workspace root names no
subject. `validate` checks the ecosystem, the kind and the template (`languages.attach`), and
refuses a `units.manifests` key that shadows a built-in ecosystem. Preflight looks the subject up
like any collected entity, labelled *via unit*.

### 4.3 Scope a component portal

In a Git monorepo, set `languages.root: ..` on a component manifest under
`.seikika/` to inventory that component directory. The default language root
is the Git work tree. A parent that owns code directly can exclude child-owned
paths in its own language policy. A grouping portal can publish its children's
language scores without enabling language inventory itself. The resolved path
and policy globs use the component's language root. Linguist attributes inherit
from Git ancestors, and an inventory with only ignored files stays empty.

Each component can include a shared package that declares both language
profiles and the scorecards they name. It can add a local dialect under an
imported profile. The usual include conflict rules apply to duplicate keys.
Tree reports preserve scores by component source path. Run the ratchet with
each component's own baseline to gate its local scores.
[Component portals](./component-portals.md)

## 5. Profiles

```yaml
languages:
  registry:
    CEL: {type: programming, extensions: [.cel]}
  prefer: {.h: C}
  exclude:
    - {paths: [docs/audits/**], reason: recorded audit data}
  everyFile:
    - {tool: typos, role: spelling, mode: file, skip: [vendor]}
  profiles:
    Rust:
      tools:
        - {tool: rustfmt, role: formatter, mode: file}
        - {tool: clippy, role: linter, mode: unit}
      standards: {viaUnit: [maintainer-crate], viaLanguage: [maintainer-review-languages]}
      review: {checklists: [.opencodereview/rules/edit-seikika-rust.md]}
      skill: edit-seikika-rust
    YAML:
      dialects:
        github-workflow:
          paths: [.github/workflows/*.yml]
          tools: [{tool: actionlint, role: linter, mode: file}]
```

| Key | Means | `validate` |
|---|---|---|
| `root` | The checkout, relative to the portal's directory; default the git work tree that holds the portal | |
| `registry` | Languages Linguist doesn't know (`type` required), or more extensions, filenames, interpreters and paths for ones it does | `languages.registry` |
| `prefer` | Extension → language, for what Linguist leaves ambiguous | `languages.unknown` |
| `exclude` | Paths no profile governs, with a reason; `except` keeps some back | |
| `everyFile` | Tools for every file, with `skip` globs or path segments | `languages.tool` (`skip` elsewhere) |
| `units` | §4 | `languages.attach` |
| `profiles` | Language name → tools, standards, review, skill, note, dialects | `languages.unknown`, `languages.scorecard` |

**Tools** have a `role` (formatter, linter, types, tests, coverage, security, metrics, build,
docs, spelling, review) and a `mode`: `file` tools run on the file alone, so preflight reports
them as measured *now*; `unit` and `repository` tools come from the *last run*. **Standards** are
`viaLanguage` (they apply because of what the file is) or `viaUnit` (they rate the unit's subject).
Every dialect whose `paths` match applies on top of the language's profile, and each check and
standard says which one it came from.

**Status** says how far policy reaches a file: `profiled`, `excluded`, `ignored` (generated, by
Linguist or `.gitattributes`, or vendored by `.gitattributes`, and no dialect names it),
`unprofiled` (a language with no profile), `ambiguous` and `unknown`. Linguist's own `vendored`
paths stay a flag on the file and don't change its status, because they take in `.github/` and
`.vscode/`. `everyFile` tools reach a file whatever its status; only their own `skip` leaves it
out. A `Language`'s `ungovernedFiles` counts its unprofiled files. For standards coverage,
`standardScopeFiles` counts profiled and unprofiled files, `filesWithoutStandards` counts those
whose effective policy names no scorecard, and `standardGapExamples` shows up to five paths.
The meta-scoring package uses these facts for
[`meta-language`](./meta-standards.md#314-language).

## 6. Where it shows

| Surface | What |
|---|---|
| `seikika resolve PATH... [--portal DIR]` | `seikika-resolution/v1` JSON per path. Works without a portal (Linguist and units only) |
| `seikika resolve --records` | The whole checkout as NDJSON `language` and `unit` records: the connector's job |
| `seikika skills preflight PATH` | A `resolution` block first; the subjects it reaches go through the same scorecard lookup as collected ones, each row labelled with how it was reached |
| Entity pages | `Language`: share, what's left out, the profile and ungoverned files, checks, standards, dialects, skill. `Unit`: ecosystem, directory and manifest, its subject, files, languages |

## 7. Tools on the anchor

tokei's counts are the `languages` package's `tokei.*` kind extension on `Language`, keyed by the
same slug: the connector maps each tokei name to its Linguist name (exact, case-insensitive, or a
table of 23 such as `BASH` → `Shell`). A language tokei counts that resolution did not find, such
as code embedded in Markdown, reaches no entity, because an extension cannot create one. The
package's per-directory counts are `tokei.*` on the core's `Unit`: a tokei unit group names the
ecosystem, so `code-unit:cargo/crates/api` lands on `unit:cargo/crates/api`. Open Code Review's
coverage is `ocr.*` on `Language`, and its language scorecard rates `Language`. Both packages'
own kinds, `CodeUnit` and `ReviewLanguage`, are gone
([D01M9G7X9HH856F7EC2M41ZZ1SE](../decisions/D01M9G7X9HH856F7EC2M41ZZ1SE.md)).

Follow-ups of the decision include `capabilities.json`, the
workspace connector's Cargo and npm discovery, the `.seikika/edit-*` recipes and `consumerChecks`.
The file-type review in `.seikika/coverage.json` still covers new file types, including formats
outside the programming-language scorecard's scope.

## 8. The Linguist fork

`seikika-linguist` is [seikika/linguist](https://github.com/seikika/linguist), a fork of
[drshade/linguist](https://github.com/drshade/linguist) that keeps the library name `linguist`. It
adds what Seikika needs as one topic branch each, written to be proposed upstream unchanged. Its
`UPSTREAM.md` says how agents keep the fork current and the topics proposed. The crate's only
caller here is `crates/seikika-languages/src/adapter.rs`, so moving back to upstream `linguist`
once it takes the topics changes one file and the dependency line.

The fork's main tracks upstream 0.2.1, which compiles Linguist's definitions into Rust tables with
its `linguist-codegen` crate, so nothing reads YAML at run time. Where each topic stands:

| Topic | Upstream |
|---|---|
| Shebang, binary detection, case-insensitive extensions, popularity (#41) | Merged |
| `serde_norway` (drshade/linguist#29), faster cold start (#33) | Closed: compiled tables need neither |
| Documentation (#42), generated (#43), `.gitattributes` (#44) | Proposed |

Retiring the fork takes an upstream release with #42 to #44; Seikika then depends on `linguist`
and the fork publishes a last version that points to it. If upstream declines a topic, its code
moves into `seikika-languages` instead.

Seikika requires `seikika-linguist` 0.2.0, the first release built on upstream 0.2. Ported code
may come only from sources whose licence allows it under MIT, such as github-linguist's Ruby
code; the fork's `UPSTREAM.md` makes that a rule for every topic.

| Versions | Why they are yanked |
|---|---|
| `seikika-linguist` 0.1.0 and 0.1.1 | `GitAttributes` translated git's `wildmatch.c` and carried cases from git's `t/t3070-wildmatch.sh`. git is GPLv2, so the crate could not offer them under MIT. 0.2.0 matches with `gix-attributes` (MIT OR Apache-2.0) and tests against `git check-attr` instead |
| `seikika-languages` and `seikika-cli` 0.10.0 to 0.12.1 | They depend on `seikika-linguist` 0.1.1 |

0.1.1 had fixed two things in 0.1.0: extensions matched case-sensitively, where Linguist ignores
case (E7's `Cinc.Dockerfile` got no language), and definitions were read with `serde_yaml_ng`,
whose `unsafe-libyaml` RustSec marks unmaintained (RUSTSEC-2024-0449). Upstream 0.2 fixes both: it
merged the extension fix and reads no YAML at run time.

The fork releases through crates.io trusted publishing from its `release.yml`, as its
`UPSTREAM.md` describes.

## 9. Measured

Measured with `seikika-linguist` 0.1.1, which read Linguist's YAML at run time.

| What | Result |
|---|---|
| One path, fresh release process, S4S portal | 23.1 ms p50, 29.4 ms p95 (E4's budget: 300 ms) |
| The whole S4S checkout (`--records`, 6,120 files) | 397 ms p50: 44 languages, 100 units |
| Against E1's prototype and GitHub, 6,074 files | Same language on 5,807 of 6,029 text files; the rest are the portal's registry and `prefer`, lockfiles the prototype missed, and one case bug fixed in the fork; language shares within 0.02 points of GitHub's |
| Tests | `crates/seikika-languages` unit and checkout tests; `seikika-model` validate cases; the `languages` package's test portal and S4S's expectations over fixtures |

## Sources

- GitHub Linguist: `lib/linguist/strategy/*.rb`, `generated.rb`, `vendor.yml`,
  `documentation.yml`, `popular.yml` and `heuristics.yml` at the commit the fork's definitions pin
  ([github-linguist/linguist](https://github.com/github-linguist/linguist)).
- [`gix-attributes`](https://crates.io/crates/gix-attributes), which matches `.gitattributes`
  patterns for the fork, and `git check-attr`, its test oracle.
- [drshade/linguist](https://github.com/drshade/linguist), the Rust crate the fork tracks.
- Experiments E1 to E7 ([research log](../research-log/2026-12-09-language-resolution-experiments-e1-to-e4.md),
  [follow-ups](../research-log/2026-12-09-language-resolution-follow-ups-e5-and-e6.md),
  [E7](../research-log/2026-12-09-language-resolution-e7-the-built-resolver-against-the-prototype.md)).
