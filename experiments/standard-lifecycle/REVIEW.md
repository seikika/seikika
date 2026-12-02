# Independent handoff review

Inspect the two sealed releases and the two first-release readers' handoffs, without the arm allocation or coordinator's answer key. Artifacts may reveal their toolchain. Record that limitation. For each release:

- **Design** — identify a decision tied to the actual incident, an example people might misjudge, and the rule for referring insufficient evidence. Quote or locate the relevant passage.
- **Compatibility** — run the release's procedure from a clean consumer on a known good, known bad and insufficient-evidence example. A documented manual or agent procedure is eligible. State the command or steps, inputs and actual decisions.
- **Adoption** — verify a downstream consumer can identify the version and prerequisites and reproduce a decision using only the release. Log friction.
- **Iteration** (release two) — trace one v1 reader observation or the supplied field report to a deliberate policy, guidance or kit change. Explain which evidence remains reusable, how the maintainer distinguishes an editorial change from a checker correction, and how a pinned consumer can migrate or retain v1.

Use grade's releaseDigests as revision bindings. Provide a JSON object containing releaseDigests and findings. findings maps design1, compatibility1, adoption1, design2, compatibility2, adoption2, iteration2 to objects with verdict (pass, fail or unsure) and evidence (nonempty written notes). Missing, stale, failing or unsure findings prevent full success. A coordinator must collect this file from the assigned reviewer separately from author and reader returns. The schema checks presence and freshness; the independent reviewer owns the judgment.
