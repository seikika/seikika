# Maintainer retrospectives: find what costs sessions time, and fix it that round

*Status: decided, 2026-12-26 (D01MASA671JDC82786A8VK650PK). This is the maintainer SDLC's loop for improving itself.
It is about neither the box nor a tool. It adds to [friction reports](./friction-reports.md), which
depend on someone noticing.*

---

## 1. Conclusion

**While maintainers are at work, hold a retrospective each day. Read what sessions did as well as what
they said, fix the costliest causes in the same round, and check that the last round's fixes held.**

Agents forgive bad tooling. On 2026-12-26 every session that shipped a change had written its own
scripts in `/tmp` to run CI's checks, set up its tools and commit with a review trailer. Of 218 CI jobs
that failed in 24 hours, 149 had run into GitHub's API quota. No session filed friction for the scripts.
Nobody was hiding it. Each had found a way past and moved on, so the next paid again.

| Question | Answer |
|---|---|
| When? | Daily while several sessions work, otherwise after a release |
| Who? | One session owns the round. Working sessions send it what slowed them and carry on |
| What does it produce? | Merged fixes, a research-log entry with the numbers, and friction issues for what was left |
| When is it done? | The costliest cause is fixed, or its issue says what blocks the fix |

## 2. A round

1. **Check the last round.** Run `mise run retro:evidence` and compare it with the previous entry in the
   [research log](../research-log/README.md). A cause that came back is a failed fix: reopen its issue.
2. **Read what sessions did.** Take the transcripts of the sessions that worked since then, resolved ones
   too, and look for the signs in §3. Then ask the sessions that are still working.
3. **Rank by total cost:** minutes lost each time, times the sessions that hit it. A slow step that
   everyone runs outranks a striking failure that one session met.
4. **Fix the top causes now.** Prefer removing the cause, then a command that does the whole job, then a
   message that names the next command. A paragraph in a guide comes last, because the next session has to
   find it first.
5. **Use the fix in the next real change**, or ask another session to. Record what it still got wrong.
6. **File the rest** with `scripts/friction.py report`, so that a second sighting counts.

## 3. Signs that a session worked around something

| Sign in a transcript | What it usually means |
|---|---|
| A script in `/tmp` that calls repository commands | A command is missing. Several sessions with the same script settle it |
| The same `export` or `PATH` line in many commands | Setup that does not last, or that has to be known |
| `sleep` loops and repeated `tail` | A long command that cannot be waited for |
| A CI run cancelled by hand just after a push | The run costs more than it tells |
| The same command run again without a change | A flaky check, or an outcome nobody trusts |
| A passing check run on nothing | Output that reads as a pass |
| A guess at the cause that later proves wrong | An error that names a symptom |

## 4. What the evidence does not show

`retro:evidence` counts what GitHub ran. It labels a failure as the machinery's when the job's log has a
known sign, such as an exhausted quota, so a new kind of failure counts as the change's until someone adds
its sign. It cannot see time lost in a session. Transcripts can, but they stay private: record the pattern
and its cost, never the conversation.

## 5. Options rejected

| Option | Why |
|---|---|
| Rely on friction reports alone | Sessions met the quota for two days and filed one report. Reporting needs someone to see the cost as unusual |
| Copy CI's steps into a second list to run locally | It drifts. One maintained by hand in `/tmp` missed steps, and each miss cost a push |
| Run CI locally with [act](https://github.com/nektos/act) | It needs runner images and a container for each job, and would build the workspace once for each. `ci:local` shares one build. Reopen this if ci.yml outgrows the subset that `ci:local` reads |
| A gate on retrospectives | A gate gets a document written. The aim is a shorter list of causes |

## Sources

- Measurements: [the first round](../research-log/2026-12-26-first-maintainer-retrospective.md).
- act, *README*: <https://github.com/nektos/act>.
