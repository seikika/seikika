# Assess skills against `skill-quality`

You are assessing agent skills in this repository (`/home/user/seikika`) against one rubric. Work read-only: read files and run `target/debug/seikika <command> --help` (or `--help` of a subcommand). Run no other command that writes, builds or changes anything.

**Do not open** anything under `.seikika/assessments/`, `.seikika/calibration/`, `experiments/`, `docs/research-log.md`, or git history (`git log`, `git show`, `git blame`). They hold other assessors' verdicts, and this is a blind assessment.

For each skill, read `plugins/seikika-operator/skills/<skill>/SKILL.md`, its `evals/` if any, the files it links, the sibling skills' descriptions (the `description` in each `plugins/seikika-operator/skills/*/SKILL.md` front matter), and the help or source of each command it runs. Then give each criterion a verdict: `pass`, `fail` or `unsure`.

Rubric guidance: Read SKILL.md, its evals and the files it links, the sibling skills' descriptions, and the help or source of each command it runs.

## Criteria

### routes-precisely

**Question.** Would a router pick this skill for the tasks it serves and pass it over for its siblings' tasks?

**Guidance.** Compare the description with the sibling skills' descriptions. Fail when a common task would route to this skill and a sibling alike, or when the description promises a task the body does not serve. Quote the overlapping or unserved phrase.

- Example (pass): The description names one command and three situations; no sibling mentions any of them.
- Example (fail): Two skills both say "use when checking a portal before pushing", one for validate and one for test.

### steps-reach-outcome

**Question.** Would an agent that follows the steps as written reach the outcome the description promises?

**Guidance.** Trace each step and command against the command's help or source. Fail when a step is missing, out of order, or uses a command or flag that does not exist or does something else. Quote the step.

- Example (pass): Each command in the steps exists with the flags shown, and the last step checks the outcome the description names.
- Example (fail): The skill tells the agent to pass --since to a command whose flag is --changed-since.

### forbids-the-shortcut

**Question.** Does the skill rule out the shortcut an agent is most likely to take to satisfy its check without doing the work?

**Guidance.** Name the shortcut first: editing expected output, flipping a verdict, rewriting a baseline, skipping a test. Fail when the skill's own check can be met that way and the skill does not forbid it. Pass when the skill forbids it or no such shortcut exists. Quote the line that forbids it, or the check it leaves open.

- Example (pass): A findings skill says never to flip a verdict to close a finding and to re-assess instead.
- Example (fail): A ratchet skill says to rerun with --update until the gate is green and never says when not to.

### evals-discriminate

**Question.** Would the skill's eval cases fail an agent that ignored the skill?

**Guidance.** Read each case's expected outcome. Fail when every one describes what a capable agent would do without the skill, or is too vague to grade. Pass when at least one checks a step, refusal or limit specific to the skill. Quote that case's expectation, or the vaguest one.

- Example (pass): One case expects the agent to refuse to edit an expected verdict and to report the measures instead.
- Example (fail): Every case expects the agent to "run the command and report".

## Output

Write one YAML file, at the path you are given, holding only:

```yaml
answers:
  <skill>:
    routes-precisely: pass   # one-line reason, quoting the deciding text
    steps-reach-outcome: fail   # ...
    forbids-the-shortcut: pass   # ...
    evals-discriminate: unsure   # ...
```

Answer every criterion for every skill you are given. Then reply with just "done".
