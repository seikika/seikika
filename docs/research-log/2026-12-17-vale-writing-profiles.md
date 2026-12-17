---
date: 2026-12-17
---

# Vale writing profiles

The [maintainer writing profiles](../design/writing.md) can check link labels and
audience-specific wording locally. Keep example execution and review separate.
The [previous site decision](../decisions/D01M99YZSS9ZJTVZBBAVVTZEQ1J.md) and the
[writing skill study](../../experiments/writing-skills/RESEARCH.md) explain the gap.

## Practices we tested against this checkout

I followed the [adopter directory](https://vale.sh/adopters) to the following
first-party accounts and configurations. These are observations of the linked
public material on the entry date. I did not run their pipelines.

| Source | What we can reuse | Boundary here |
| --- | --- | --- |
| [Datadog engineering](https://www.datadoghq.com/blog/engineering/how-we-use-vale-to-improve-our-documentation-editing-process/) | Give authors editor and PR feedback, actionable substitutions and a way to report noise. | Use the same local rules in CI. Keep diagnostics in the existing report and job log. |
| [PostHog handbook](https://posthog.com/handbook/wizard-and-docs/vale) | Layer audience rules over shared rules and test examples with the change. | A reader needs a descriptive link. Maintainers also need exact decision IDs. |
| [Grafana Writers' Toolkit](https://grafana.com/docs/writers-toolkit/review/lint-prose/rules/) | Separate definite errors, warnings and suggestions. | Gate vague link labels immediately. Review adverbs in context. |
| [MongoDB configuration](https://github.com/mongodb/docs/blob/HEAD/vale.ini) | Treat generated material and verbatim issue titles separately from authored prose. | Select maintained sources explicitly and skip metadata. |
| [OpenShift docs](https://github.com/openshift/openshift-docs/blob/HEAD/.vale.ini) | Choose severities to fit the document type and protect example inputs. | Start with a small local style. No remote packages on a lint run. |
| [Backstage](https://github.com/backstage/backstage/blob/master/.vale.ini) and [Teleport](https://github.com/gravitational/teleport/blob/HEAD/docs/.vale.ini) | Backstage configures project vocabulary and disables a built-in rule. Teleport combines several styles for MDX. | Defer spelling pending a reviewed vocabulary. Use the pinned release's native MDX parser. |

[Vale's agent guide](https://docs.vale.sh/guides/agents) distinguishes instructions an
agent consumes from prose it writes. [Globs](https://docs.vale.sh/guides/globbing)
cross slashes in Vale. A section condition limits component READMEs to one level.
[Scopes](https://docs.vale.sh/topics/scopes) separate link labels from URLs.
[Front matter](https://docs.vale.sh/formats/front-matter) includes string fields by
default. A failing [MDX](https://docs.vale.sh/formats/mdx) control caught a second
alert in the title. Restricting rules to body text retained the JSX child.
The [template interface](https://docs.vale.sh/topics/templates) supports SARIF
without another parser. The [CLI](https://docs.vale.sh/topics/cli) reports warnings
with exit 0. That makes an explicit threshold and baseline comparison necessary.

## Adoption evidence

On Linux x86-64 with Vale 3.32.0 and the draft based on `c98948f8`, the initial
515 files had 30 warnings on 21 files after calibration. Of these, 29 involved
shorthand, mostly link labels. One README implied an easy step. Three adverbs
produced suggestions. Reviewing the raw matches also found literal uses of “out
of the box” in designs, quoted counterexamples in the style guides and a decision
path in a multiline MDX export. Keep the design vocabulary, protect quoted
examples in the teaching files and exclude the slash before a path ID.

From the root, `mise run check:writing README.md` and
`vale --no-global --config=.vale.ini README.md` reported no alerts.
`mise run test:writing` exercises the [rule cases](https://docs.vale.sh/topics/testing)
and profile boundaries. `mise run test:writing:portal` compared the Git
inventory and native JSON alerts with the collected records, including clean files.
The saved public guide reached Gold in the draft check.

I copied the config, styles and writing fragment into a temporary consumer
with the same rule and a local docs track. I recorded one warning in README.md and one
advisory suggestion in a design. The initial measure was one. With
`seikika report .seikika --baseline base.json --ci`, a line move passed, a same-count replacement failed,
adding a second warning failed, and updating after repair reduced the measure to
zero. Reintroducing the first warning and adding a new vague AGENTS.md each
failed independently. The corrected instructions passed. This tests the gate.
A fresh reader's ability to follow the instructions remains unmeasured.

## Permission review

Codex reviewed [Vale 3.32.0](https://github.com/vale-cli/vale/releases/tag/v3.32.0)
under its [MIT license](https://github.com/vale-cli/vale/blob/v3.32.0/LICENSE).
Local and CI execution on checkout files is permitted. Keep the copyright
and license with redistributed copies. We install upstream binaries, write
our own rules and send no drafts to a hosted service. Revisit before bundling
the binary, fetching styles or adding services. [Vale security model](https://docs.vale.sh/topics/security)
