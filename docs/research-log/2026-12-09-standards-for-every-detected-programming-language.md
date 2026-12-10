---
date: 2026-12-09
---

# Standards for every detected programming language

This is the bottom-up maintainer and operator pilot for
[`meta-language`](../design/meta-standards.md#314-language). The inventory already exists
in the language resolver. The new card checks whether explicit standards reach every
eligible file, with a gap count and example paths for each programming language.

## What the existing paths establish

| Source | Observable evidence |
| --- | --- |
| `seikika resolve PATH` and `skills preflight PATH` | The language, owning units, declared tools and scorecards from the profile and matching dialects. The whole-checkout resolver supplies the same classifications to the reserved `Language` kind. |
| `seikika tools coverage --path PATH` | Tool recommendations and, when supplied a full report, results for enrolled subjects. The reviewed file-type inventory also covers formats outside the new scorecard. |
| tokei | Code and comment counts on the reserved `Language` entities. Embedded code statistics use their own denominator. |

Using the source build at `3bcd5806` plus this change,
`seikika resolve experiments/openfga-spicedb-compare/load/main.go --portal .seikika`
returned Go, its owning units, the profile's `gofmt`, `go-vet` and `go-test`, and an
empty `standards` list. For the same path, `seikika tools coverage --path PATH --format json`
suggested `gofmt`, `go-vet` and `golangci-lint`, with zero enrolled observations.
Those findings support asking the maintainer to choose an explicit standard and a way to check it.

## What comparable tools suggest

| Source | Implication |
| --- | --- |
| RepoWise's setup starts with what it found in the repository and keeps a code index available through agent tools. The graph records how each edge was derived. | Start from observed files, and include the path the operator can inspect or resolve. The existing Seikika resolver already provides the inventory for this question. |
| GitHub Linguist separates language classification from whether a file contributes to the language breakdown. | A language's share can round to zero. The standards scope depends on eligible files and honors the resolver's file policies. |
| Super-Linter documents supported linters and formatters per language and reports what those tools find. | Native tooling can supply evidence for a team's chosen standard after the team fixes its scope. |

These are observations from primary documentation. The RepoWise comparison used public
documentation from the AGPL-3.0 repository. It involved no installation, runtime comparison
or source integration.

## Self-portal inventory

`seikika resolve --records --portal .seikika` identified 13 programming languages with
eligible files. Six had declared standards for all eligible files. The other seven had 33
files with gaps.

| Programming language | Eligible files without declared standards |
| --- | ---: |
| OpenFGA | 12 |
| Go | 9 |
| Dockerfile | 6 |
| PLpgSQL | 2 |
| jq | 2 |
| Perl | 1 |
| Ruby | 1 |

Ruby was a single file under a package's test repository. Review that path with
the package owner to determine whether to declare a scope exclusion. The advisory
rollout preserves it in the inventory while the team reviews the policy.

## Verification

The Rust checkout test used a tool-only Python profile with a scorecard on one
dialect. The record counted two eligible Python paths, one gap and the expected
example. The same checkout covered generated, explicitly vendored and excluded
files, a covered Rust file and an unprofiled Ruby file. The package fixture portal
checked bronze, failure evidence, skipped languages and unknown coverage on an
older record.

In a disposable portal using the local package, a Python file with a declaration
established a baseline. Adding an unprofiled Ruby file made the report exit 1 when
`languageStandardsAdvisory` was false. The same file remained a visible failure in
the JSON report with advisory mode enabled and the report exited 0.

The self portal validated and passed 228 assertions. The package portal passed 78
assertions. A focused live self report reproduced the seven gaps, and the
`meta-rule` and `meta-scorecard` cards rated the new definition gold. The
public operator page passed all nine automated site rules. The package
verifier passed the manifest, fixtures, site build and Chromium guide check.

## Sources

- [Seikika file resolution](../design/file-resolution.md) · [Standards coverage](../design/standards-coverage.md) · [Language statistics](../design/language-statistics.md)
- [RepoWise quickstart](https://github.com/repowise-dev/repowise/blob/main/docs/start/QUICKSTART.md) · [Graph intelligence](https://github.com/repowise-dev/repowise/blob/main/docs/layers/GRAPH.md) · [License](https://github.com/repowise-dev/repowise/blob/main/LICENSE)
- [GitHub Linguist](https://github.com/github-linguist/linguist) · [Super-Linter supported linters and formatters](https://github.com/super-linter/super-linter#supported-linters-and-formatters)
