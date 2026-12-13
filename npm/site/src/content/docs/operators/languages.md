---
title: Resolve files to languages and owners
description: Tell people and agents what a file is written in, which projects own it and which checks apply, from the portal's languages section.
sidebar:
  order: 5
---

Add a `languages` section to the portal manifest when people or agents ask which checks apply to a file they are about to change. Seikika then answers three questions for any path, including a file that does not exist yet:

- **What is it?** The language, named as GitHub's [Linguist](https://github.com/github-linguist/linguist) names it, so the answer matches the language bar on a GitHub repository.
- **What owns it?** Every project whose directory contains it: a Cargo crate, an npm package, a Python or Go module, a Bazel package, a Helm chart, a Terraform module, a directory you name, and the whole checkout.
- **What checks it?** The tools, standards, review checklists and agent skill that your profile for that language lists.

The answer comes from the manifest and the checkout alone, so it takes milliseconds and needs no connector. The same answer feeds two catalog kinds that every portal has, `Language` and `Unit`. File resolution is available from Seikika 0.10.

## Find programming languages without standards

Include [meta-scoring](/packages/meta-scoring/) and add `languages: {}` to your
manifest to start with an inventory. If you already have a `languages` section,
use your existing configuration. Run a report from your checkout root.

```sh
seikika report .seikika -o failures
```

Look for `meta-language/has-standards`. Its evidence gives the number of eligible
files without a standards assignment and up to five example paths. Resolve one
of those paths to see its profile and units. To inspect the path’s recorded file type review, run
`seikika tools coverage --path PATH`, replacing `PATH` with the example path.

Add an appropriate scorecard to `standards.viaLanguage` or `standards.viaUnit`
on the profile or a dialect that matches the file. The rule reaches bronze
when every eligible file in that language has an assignment. Check the assigned
scorecards' own results for conformance.

The card starts in advisory mode. To enforce it, set
`languageStandardsAdvisory: false` under `with` on your meta-scoring package
include and [establish a report baseline](/operators/ratchets/).

## Resolve a file

Run this from the root of a clone of [the Seikika repository](https://github.com/seikika/seikika), whose own portal in `.seikika` has a `languages` section:

```sh
seikika resolve crates/seikika-cli/src/main.rs --portal .seikika
```

The command prints one JSON object per path. These are the fields that answer the three questions, abridged from the output for that file:

```json
{
  "path": "crates/seikika-cli/src/main.rs",
  "language": "Rust",
  "id": "language:rust",
  "status": "profiled",
  "units": [
    {"id": "unit:cargo/crates/seikika-cli", "subject": "crate:seikika-cli"},
    {"id": "unit:cargo/.", "name": "seikika"},
    {"id": "unit:repository/.", "subject": "repo:seikika/seikika"}
  ],
  "checks": [
    {"tool": "rustfmt", "role": "formatter", "mode": "file", "measured": "now"},
    {"tool": "clippy", "role": "linter", "mode": "unit", "measured": "last run"}
  ],
  "skill": "edit-seikika-rust"
}
```

A check whose `measured` is `now` runs on the file alone, so run it before you hand the change over. The other checks run on the whole unit or repository, and their results come from the last full report. `seikika skills preflight PATH` begins its answer with the same `resolution` block. Without `--portal`, the command still finds the language and the units, and lists no checks.

The `status` field tells you how far the portal's policy reaches the file:

| Status | Meaning |
| --- | --- |
| `profiled` | Its language has a profile. |
| `excluded` | An `exclude` entry takes it out, with the reason. |
| `ignored` | It is generated (by Linguist's rules or `.gitattributes`) or `.gitattributes` marks it `linguist-vendored`, and no dialect names it. |
| `unprofiled` | Its language has no profile yet, so nothing says what checks it. |
| `ambiguous` | Linguist can't choose between the candidates it lists. Add a `prefer` entry. |
| `unknown` | It is binary, or no rule recognises it. |

## Add the section

Start with an empty section. Every key is optional:

```yaml
languages: {}
```

With it, `seikika report` runs the `seikika-languages` connector, which creates a `Language` entity for every language in the checkout and a `Unit` entity for every project. The report's home page then opens with the share of each language, in the colours GitHub uses, and names the languages whose files no profile covers yet. Both kinds are listed with your other kinds in the catalog. The Language list sorts languages by share. Each card says whether the language's profile is:

- *yes*, when it has one;
- *missing*, when some of its files have no policy at all;
- *not needed*, when every file is left out.

A file is left out when an `exclude` entry matches it, or when it is generated or vendored by `.gitattributes` and no dialect names it. Each card also counts the files needing a profile and the files left out, and the Language grid groups languages by profile. A crate's or package's page says which languages its unit is written in, and a Language page shows its share, its tools and the scorecards that apply.

Then add profiles for the languages you maintain. A profile lists tools by role and by run mode (`file`, `unit` or `repository`), and the scorecards that apply. A dialect adds to a profile for the paths it names:

```yaml
languages:
  profiles:
    Rust:
      tools:
        - {tool: rustfmt, role: formatter, mode: file}
        - {tool: clippy, role: linter, mode: unit}
      standards: {viaUnit: [crate-health]}
      skill: edit-rust
    YAML:
      dialects:
        github-workflow:
          paths: [.github/workflows/*.yml]
          tools: [{tool: actionlint, role: linter, mode: file}]
  exclude:
    - {paths: [docs/audits/**], reason: recorded audit data}
```

`viaUnit` standards rate the project that owns the file, and `viaLanguage` standards apply because of what the file is. Run `seikika validate` after each change. It rejects a profile for a language Linguist does not know, and a standard that is not one of the portal's scorecards.

## Connect units to your own entities

Tell Seikika which of your kinds each kind of project is, so that a resolved file leads to the entity your scorecards rate:

```yaml
languages:
  units:
    attach:
      cargo: {kind: Crate, id: "crate:{name}"}
      npm: {kind: PackageJson, id: "package-json:{manifest}"}
      repository: {kind: Repository, id: "repo:acme/app"}
```

The id template can use `{name}`, `{path}`, `{manifest}` and `{ecosystem}`. A Unit page then links to that entity, and preflight looks up its scorecards.

| Key | Use it to |
| --- | --- |
| `registry` | Declare a language Linguist does not know, with its `type` and extensions, or add extensions, file names and paths to one it does. |
| `prefer` | Choose a language for an extension Linguist leaves ambiguous, such as `{.h: C}`. |
| `everyFile` | List tools that apply to every file, such as a spell checker, with `skip` patterns. |
| `units.manifests`, `units.globs` | Treat a file name, or directories, as projects of an ecosystem you name. |
| `root` | Resolve a checkout other than the git work tree that holds the portal. |

Line counts come from the [languages package](/packages/languages/), which adds tokei's counts to each `Language` entity. [Manifest reference](/operators/manifest/) · [Manifest schema](https://github.com/seikika/seikika/blob/main/crates/seikika-model/schema/manifest.schema.json)
