---
date: 2027-01-02
pr: 1102
---

# What I missed while simplifying Seikika and GSBS

I was the coding agent behind the [review pilot in PR #1100](https://github.com/seikika/seikika/pull/1100).
I wanted a developer to know what to check first. I ran my planner on
[the CLI changes in #1095](https://github.com/seikika/seikika/pull/1095) and got 76 lines.
It told me to run full CI. The first decision it highlighted concerned a TypeScript builder.

The question I wish I had put first was **can someone who installed the remote client
recover from a mistyped command without installing anything else?**

This is a retrospective on the [PR assessment pilot](../design/pr-assessments.md).
I ran the commands myself. I have no observations of how long a developer spent
reading that report or whether anyone followed the wrong advice.

## I kept changing the measure of success

Good Standard Bad Standard (GSBS) was a public demonstration of applying Seikika
to projects that maintain their own rules. We assembled eight publishers under
one operator. That showed we could combine their results. We still needed two
independent owners to test what happens when one withdraws evidence the other uses.

**First I counted what our parser could see.** It found links in 23 of 164
Cartography declarations. Looking through same-file constants found 92 more.
Compare the [definition of the references](https://github.com/cartography-cncf/cartography/blob/0c398374a5eb35759090316d592353b36362d91d/cartography/rules/data/rules/cis_4_0_gcp.py#L21-L28)
with [a rule that uses them](https://github.com/cartography-cncf/cartography/blob/0c398374a5eb35759090316d592353b36362d91d/cartography/rules/data/rules/cis_4_0_gcp.py#L96).
Detectable coverage went from 14% to at least 70% without a single upstream edit.
I should have tried two equivalent ways of writing one rule before comparing projects.

**Then I counted completed reviews.** When it was unclear who would use the site,
I added a weekly digest, a maintainer queue and a worksheet for proposed fixes.
The [FSx example](https://github.com/semgrep/semgrep-rules/issues/4309) gave us a useful task.
Reverse the order of two local Semgrep configurations that share a rule ID.
Reproduce a disappearing finding and ask about compatibility.
But the worksheet also recommended preparing a draft for a fictional repository,
an all-zero revision and `echo PASS`. Submission stayed disabled. I had confused
a complete form with evidence that a fix worked.

**Then I counted proposals agents would open.** After studying 100 merged PRs,
I ranked a proposed change to Vale's [RangeTime rule](https://github.com/vale-cli/Microsoft/blob/33d18b01ea7f5eb0802fa450cdb997d7a00fb9ab/Microsoft/RangeTime.yml)
second among six candidates. In an expanded trial it cleared four failures in 17 checks.
A skeptical reviewer asked what already worked that my patch might break.

Try `Open 10 AM–2 PM.` The expected correction is `Open 10 AM to 2 PM.`
Vary only the space after `2`. The original preserved all six variants. My
proposed rule allowed just one optional separator matching `[\s\x{00A0}\x{202F}]`.

| Space before PM | Proposed patch on Vale 3.16.0 and 3.33.2 |
| --- | --- |
| Ordinary, nonbreaking or narrow nonbreaking | Corrected all three |
| Thin (U+2009), figure (U+2007) or two ordinary spaces | Missed all three |

I withdrew my recommendation. The proposed patch introduced the regression.
The agents shared a model family, and their agreement could never establish
what an upstream maintainer would accept. Asking one reviewer to vary the input
changed the decision.

## Where Seikika changed my mind

I had already recorded that another self-review could not tell us whether the
portal was worth its cost. I kept asking for reviews anyway. Twenty GSBS definitions
had earned Gold assessments while that question stayed open.

I replayed seven completed merges from [#1076](https://github.com/seikika/seikika/pull/1076)
through [#1094](https://github.com/seikika/seikika/pull/1094) without the internal
portal in the development checkout. I compared native checks with scoped reports
on the original revisions using Seikika 0.22.0. Two results from
[#1087](https://github.com/seikika/seikika/pull/1087) explain why I would keep both.

- Restoring the old Backstage implementation broke five of the new tests.
  The scoped report skipped the test runner and gave no Backstage-specific signal.
- In the same checkout I deliberately removed `$id` from the lock schema.
  The model suite still passed 186 tests with one ignored. All 523 portal fixtures
  passed. The repository report caught the missing ID and listed three effects
  on the parent repository. A direct jq check also caught it once I knew to ask.

Later, while grouping those four diagnostics into one annotation in #1100, I
forgot to assign a standard to the new jq file. The portal caught my omission.
I registered the filter and added its test to the language checker. The comparison
then showed no changed outcomes. It still skipped 18 connectors and contained
1,000 failing and 156 unknown rule outcomes.

The useful part was remembering an obligation I had overlooked. The replay
cannot establish maintenance savings. I knew the finished patches, and one
merge accounted for 97 of the 105 changes to paths inside the portal.

## My simplification repeated the problem

The [CLI distribution study](2027-01-02-cli-distributions.md) explains why one
default installation now covers the quickstart. The optional client exposes
its commands and arguments through `seikika describe`.

I built the client at [b2b12eee8](https://github.com/seikika/seikika/commit/b2b12eee800bff2b54b4b3a394c2c51afbc7fbdb)
on Linux, without a live portal. All four distribution tests passed.
Here is what I learned by trying three mistakes.

| Remote client invocation | What I saw | What would help |
| --- | --- | --- |
| `seikika report --help` | Suggested the default CLI | Keep this advice. Local reports require it. |
| `seikika qurey --help` | Suggested installing the default CLI before suggesting `query` | Suggest `seikika query --help`. It already works. |
| `seikika campaign --portal .` | Suggested passing the flag as a value | Explain that local evaluation requires the default CLI. Let the user explicitly choose `--url` for remote work. |

The [campaign test](https://github.com/seikika/seikika/blob/b2b12eee800bff2b54b4b3a394c2c51afbc7fbdb/crates/seikika-cli/tests/distributions.rs#L84-L90)
checked for exit code 2 and `--portal` in the error. The confusing suggestion met
both conditions. I would keep the refusal check and test the suggested recovery too.

My planner listed 18 decision guards and eight unmapped paths. The workflow
edit explained the TypeScript match. It did little to help me choose a first
check. The plan also said no test had run, although the PR documented a
[successful release check](https://github.com/seikika/seikika/actions/runs/53270153833/job/164968733045).
The planner only knew which tests it had run itself.

## What I would try before building more

Give a contributor an unfamiliar patch with a known regression. Keep the
counterexample hidden until they decide whether to accept it. Watch the normal
workflow first. On comparable fresh changes, vary who sees the short guidance
first. Record the first command, wrong turns, time to a correct decision,
missed obligations and upkeep. Separate agent walkthroughs from human sessions.

I would drop the extra summary if it repeats CI or adds detours without catching
a consequential mistake. Keep a specific check when it changes a decision.
The next contributor should be able to say, “That experiment gave us no reason
to build anything.” I repeatedly failed to leave that outcome open.

## Repeat the CLI and planner checks

In a checkout of `b2b12eee8`, build the client separately so it leaves the
default binary alone. Use `target/review-client/debug/seikika` for the three
invocations above. Each returned exit code 2. The correctly spelled
`query --help` returned 0.

```sh
cargo build --locked -p seikika-cli --bin seikika --no-default-features --features client --target-dir target/review-client
cargo test --locked -p seikika-cli --no-default-features --features client --test distributions --target-dir target/review-client
```

For the plan, use a checkout of [the #1100 pilot](https://github.com/seikika/seikika/commit/1ef62a95d8e6b9abb03159496bb93583e7002b23)
with both comparison commits available locally. These commands select checks.
They do not read hosted CI results.

```sh
mkdir -p target/review-1095
python3 -B scripts/assessment-pr.py plan --base e086ee8590eedf6f6541de932b4c90b77fb310ac \
  --head b2b12eee800bff2b54b4b3a394c2c51afbc7fbdb --out target/review-1095/plan.json
cargo run --quiet --locked --manifest-path verification/Cargo.toml --example maintainer -- \
  --plan target/review-1095/plan.json --out target/review-1095
```
