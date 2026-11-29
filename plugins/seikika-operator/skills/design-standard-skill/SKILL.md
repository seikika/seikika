---
name: design-standard-skill
description: Helps portal operators and standard package authors decide when editing guidance will help, compile it from the owner's sources, and test it in a consumer checkout. Use before rolling out a skill for a local or packaged scorecard.
---

# Design and test a skill for a standard

Give consumers evidence of when the standard helps and where it can fail. A versioned package should let another team reproduce both cases with its own tools. [Project charter](https://seikika.com/philosophy/)

1. Ask for the recent finding, challenge or adoption failure. Identify the editing task, accountable owner, configured scorecard and intended consumer outcome. Inspect the portal with `seikika describe portal PATH` and the current report. If evidence exists only in a remote environment, identify who can obtain it before promising working-tree verification.
2. Have the author choose a stable level-two heading in an owner-reviewed guide that consumers can read. Include a permitted case, a near miss and a consumer check that distinguishes them. Run the package's fixtures from the package checkout. If the near miss exposes a defective standard, record the evidence and route it to its owner.
3. From a disposable consumer checkout, configure the local portal and bind the scorecard to the guide. Give the JSON recipe a unique skill `name`, a task-specific `description`, the checkout-relative `portal` and `guide` paths, the local `scorecard` name, exact `sections` and a real `exampleEntity`. Package parameters and aliases come from this consumer. Review the compiled text before installing it.
4. Run the consumer's own behavior check alongside the scoped score. Introduce one structural failure, one behavior-only failure and a repair. Record exit codes, named evidence and the cases that still need judgment. Do not claim a behavioral pass from a gold score alone.
5. Change one selected heading's content or package parameter. Confirm the installed skill is stale, regenerate it, and check again. Add a discovery cue where agents start this task. Have another agent try the edit with ordinary guidance and compare artifacts before expanding the rollout.

For the file-size example, from the consumer root with the workspace connector installed:

```sh
seikika skills compile recipe.json --out-dir .agents/skills
seikika skills check recipe.json receipt-size:src/receipt.py
python3 -B -c 'from src.receipt import total; assert total(2, 3) == 5'
seikika skills compile recipe.json --check .agents/skills/edit-receipt-modules/SKILL.md
```

On error, verify the entity belongs to the selected scorecard and the guide is available from this checkout. Use the equivalent consumer command for the actual domain. [Worked author and operator procedure](https://seikika.com/operators/compiled-skills/)
