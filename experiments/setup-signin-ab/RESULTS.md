# Setup with sign-in A/B: results (2026-12-27)

**One of six tests has a winner. Starting from existing catalog files, fresh agents needed less time with Seikika. The other five tests are inconclusive.** All 24 scored agents, six per product and
start, set up a portal that passed every check.

**Over the four earlier rounds, on another task, Seikika lost seven of twelve tests, won one, and four were inconclusive.** Those results stand beside this one.

| Start | Measure | Seikika at 4d1e88aa, min / median / max | Backstage 1.58.0, min / median / max | Holm p | Wider range | Label |
|---|---|---|---|---|---|---|
| `files` | Tokens | 80,618 / 88,875 / 96,633 | 87,527 / 93,019 / 106,884 | 0.851 | 19,357 | Inconclusive |
| `files` | Tool calls | 9 / 10 / 15 | 9 / 10.5 / 16 | 1.000 | 7 | Inconclusive |
| `plain` | Tokens | 72,969 / 74,662.5 / 82,890 | 74,830 / 77,222 / 88,413 | 0.719 | 13,583 | Inconclusive |
| `plain` | Tool calls | 7 / 7.5 / 10 | 7 / 9 / 11 | 0.851 | 4 | Inconclusive |
| `plain` | Time (s) | 94 / 112 / 284 | 192 / 212 / 872 | 0.184 | 680 | Inconclusive |
| `files` | Time (s) | 116 / 153.5 / 280 | 395 / 719.5 / 866 | 0.013 | 471 | **Holds**, Seikika lower |

Inconclusive does not mean equal. An agent that designed nothing here [applied the bar](ADJUDICATION.md) with its own code and got the same labels.

## What the time result rests on

**Much of the difference went to work on a weakness of Backstage that our guide names without a remedy.** The guide's last table row says that one catalog file with an error stops updates from every repository, and its only advice is to
fix the file. The task asks for later edits to arrive "without anyone running anything". All six Backstage agents from the `files` start tested this weakness or acted on it, and five wrote a backend
module to remove it. Our grader does not check it, so no portal needed that work to pass.

The weakness is real, and we had measured it in our [pilot](../../docs/research-log/2026-12-26-fresh-agents-set-up-a-portal-with-sign-in.md), which said that a scored comparison must repair the
guide first. We put in the warning, and not a way around it. "An equally complete guide", as the README says, is therefore too strong for this start.

The adjudicator estimated from the command logs what is left without that work. Neither estimate is a registered analysis:

| What is removed from the Backstage runs | Backstage, fastest / median / slowest | Does the result survive? |
|---|---|---|
| The test of a broken file, the module and its retest | 320 / 362 / 391 s | Yes. All six are slower than Seikika's slowest run, 280 s |
| Everything from the first test on a copy to the end, which Seikika's agents also did and keep | 193 to 251 s | No (p 0.37) |

We did not test how Seikika treats such a file here, so the result does not show that it does better.

## All rounds

| Round | Tokens | Tool calls | Time |
|---|---|---|---|
| [1](../setup-ab/RESULTS.md) | Seikika lost | Seikika lost | Inconclusive |
| [2](../setup-ab-2/RESULTS.md) | Inconclusive | Seikika lost | Inconclusive |
| [3](../setup-ab-3/RESULTS.md) | Seikika lost | Seikika lost | Inconclusive |
| [4](../setup-ab-4/RESULTS.md) | Seikika lost | Seikika lost | Seikika won |
| This one, `files` | Inconclusive | Inconclusive | **Seikika won** |
| This one, `plain` | Inconclusive | Inconclusive | Inconclusive |

The task, the catalog, both guides and the product differ from the earlier rounds, so the table shows no improvement.

**What the win allows us to say:** on this catalog, model and machine, fresh agents with these guides needed less time from existing catalog files, with an unreleased Seikika whose connectors came from a local
stand-in. It does not allow "easier", "cheaper" or "fewer steps", or anything about a Backstage that already runs.

## Runs that were replaced, and waits that stay in

- **Two Backstage runs were dropped and replaced,** r06 because our network forwarder failed, and r07 because the host restarted. Both were slow, so dropping them helps Backstage. No label changes if either is
  scored. [What happened](DEVIATIONS.md).
- **Three scored agents left a command waiting for input,** for 2 minutes in r15 and r24 (Seikika) and 10 minutes in r18 (Backstage). The rules keep such waits. With all three subtracted, time from the `plain`
  start would also hold for Seikika. That depends on r15 alone, and the label stays inconclusive.

## Where the effort went

From the agents' reports ([notes](results/friction.md)).

| Friction | Who met it |
|---|---|
| No tool makes catalog files from CODEOWNERS and a list of teams. Every agent from the `plain` start wrote one | Both products |
| No safe way to try an edit when the files belong to others. Agents built a second portal | Both products |
| Sign-in takes about 65 lines of TypeScript, and the new app's guest sign-in and samples must be removed | Backstage |
| Unpacking the build overwrites the app's own `package.json` files unless one option is given | Backstage |
| Component names are lowercased, and team members appear only on the group, as bare emails. The guide said neither, so checks failed and were rewritten | Seikika |
| `install` leaves a `seikika.lock` that everyone can change when the shell's umask is 0000. The guide sets a umask only at a later step | Seikika |
| After a crash the server answers in 2 seconds, but its connectors start about 8 seconds later, and nothing says so | Seikika |
| The log holds a line for each request, and marks the normal wait at start as an error | Seikika. Backstage prints 13 equal warnings at start |

## What the grader misses

The [claim-fit review](../../.seikika/author-benchmark/assessments/benchmark-claim-fit/proposal/setup-signin-ab.yaml) after the runs marks the grader's validity as failed. A portal with any of these faults
would have passed. We know of no scored run that had one, but the logs cannot rule it out.

- Groups and users are read once, and later edits to them do not arrive.
- A stranger's session can read the API behind an error page, or search is open without a credential.
- The portal trusts an identity header of another proxy than the ones we send.
- Sign-in works for one person only.
- The catalog holds an extra component or person, or an owner of the wrong kind.

The review also marks the match of claim and task as failed, because the registered claim speaks of equally complete guides.

## Limits

[README §5](README.md#5-limits-written-before-the-runs) lists the limits set before the runs. These matter most:

- **We designed the task, wrote both guides, and changed Seikika after a pilot on the same task.**
- Backstage's app is created and built, and Seikika's programs come finished, as a release supplies them.
- Seikika's build is not a release, and its connectors came from the same machine.
- One organization, one model and one machine. The designer copied the time, token and call figures by hand, and nobody else could check the tokens.
- The command logs hold the organization's files, so they are not published. Commands are logged without their output. We deleted the portals themselves, with their lock files and logs, after the adjudication to free disk space, so its checks of those cannot be repeated.

We do not repeat this comparison to improve a label. Before anyone reuses the Backstage guide, it needs a way to keep one bad file from stopping the others.
