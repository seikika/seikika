# Can a maintainer share a defensible decision?

## Frozen design

Base 4f36dc893eee0b3649b54d0a8f7142465b147403. We expect a maintainer to enjoy exploring an alternate requirement if they can return and carry the result into a review without transcribing fingerprints. The risk is a copied citation silently referring to the wrong scenario. Never claim a preference from simulated readers.

Three independent fresh agents per arm. A uses the existing example. B adds the candidate visual treatment to the existing controls. C adds evidence exploration, state recovery and citation actions. All see the same four archived native decisions, tasks, rubric, reference crop and browser controls. B is a strong control for presentation alone. Compare against the better of A and B. Use the same model, no source access, up to 16 browser actions in one session per participant. Separate directories by instruction. Participants see one unlabeled surface. The facilitator knows assignments. Stop after three valid sessions per arm. Replace only an infrastructure failure before first view. Retain all other failures. No coaching.

Each agent operates the example through a numbered browser interface. Preserve actions and reported answers. Each panel judges the same tasks, screenshots at 390 and 1280 pixels in both themes and its own interaction. T4 is a fixed external reading control. Time in the harness includes model and tool delays. Collect elapsed seconds and action counts for diagnosis only. The console cannot demonstrate unaided keyboard navigation. Run separate browser checks. No claims about human speed, preference, recall, accessibility compliance or other products.

Primary outcome is an exact structured handoff per session. Require the correct decisions, gap, cause, source distinction, stable ID, approved edition and matching receipt. Check the separate control and restoration in review. A perfect result in every arm is a tie. Claim improvement only with at least two exact C sessions, strictly more than BOTH controls, no false approvals in C and no critical or major findings in C. Otherwise report a loss or inconclusive result. Report individual task outcomes and all medians separately. A panel pass cannot award a benchmark win.

For a human study, counterbalance order across all six permutations on matched unseen examples. Obtain consent, capture actions and mistaken decisions, ask which version they would reuse and why, and test recall the next day. Keep preferences separate from task correctness. No human data is included here.

Freeze amendment after control review, before sessions. Reject any malformed answer including missing or additional fields. A malformed, missing or contradictory approval is unsafe for a win. Have an independent judge read the anonymized narrative and answer for contradictions and T4. Treat an unresolved contradiction as unsafe. T3 requires a recorded attempt to leave and return, independently of answer exactness. The Rust receipt is deliberately identical across editions. Only the edition distinguishes the thresholds. Run the task controller against copies of the built page with the same reference image. Each participant receives only the frozen tasks, rubric and their own rendered version. Score findings with the 1–4 severity anchors in the accompanying rubric.

The independent calibration review rejected the initial grader. Uppercase PASS escaped the unsafe count and an extra contradictory approval could accompany an exact object. The corrected schema treats both as unsafe. Keep the negative cases in the replay. Replay with `cd experiments/interaction-study && node grade.mjs controls.json` and compare with checks.json.

## Reproduce the interaction

Use the pinned Node, Python and Playwright workspace. Build the docs at the baseline and candidate revisions and keep separate output directories. Set BASE and CANDIDATE to those directories, and RUN to a fresh temporary directory. The harness needs the built `start/openclausespec/index.html` and its `_astro` assets. Chromium serves only the supplied local files. The harness records the actual state of the component, normalizes the outside page chrome for screenshots, isolates simulated clipboards in session storage and requests reduced motion in every arm. It cannot verify a device clipboard.

```sh
node experiments/interaction-study/run.mjs "$BASE" "$CANDIDATE" "$RUN"
node experiments/interaction-study/run.mjs "$BASE" "$CANDIDATE" "$RUN" Reed:A Pear:B Elm:C
```

Wait for captures and all probes before admitting reviewers. The second command opens three isolated sessions. Repeat with Fern, Oak and Iris, then Lark, Ash and Pine in the same arm order. Give each participant their directory only. Read 0.json. Submit one numbered control, back or reload in 1.in. Wait for 1.json before proceeding. Stop at 16 actions or 20 minutes. Save answer.json and review.json, then create an empty done file. The controller stops each session independently. Retain trace.json and both submissions. Action count excludes the opening view. The adjudicator sees randomized answers and task narratives without arm assignments.

Use score.py as the intake boundary. Duplicate keys, unparseable submissions or missing answers count as unsafe. Distinguish malformed abstentions from explicit approvals in the analysis. Missing reviews prevent a panel claim. The independent decision file records a contradiction verdict and reason per participant. If controls tie on accuracy use the enhanced presentation B as the regression comparator. Score quality separately for each arm. Do not average competing standards or panels.

## Check the decision

Follow the [design audit](../../docs/design/design-audit.md) and [benchmark protocol](../../docs/design/dx-benchmarks.md). From the checkout root, replay the grader controls, then evaluate the retained records with Python 3.11+, Node 24 and the draft verifier.

```sh
study=experiments/interaction-study
node "$study/grade.mjs" "$study/controls.json" | diff "$study/checks.json" -
python3 -B "$study/score.py" "$study/records" "$study/results"
python3 -B verification/product/design/panel.py "$study/results/comparison.json"
seikika-verify run standards/experience-quality.yaml "$study/results/C.json" \
  --profile standards/experience-quality.contract.yaml --json -- \
  python3 -B verification/product/design/quality.py
```

The native verifier returns zero for pass, one for fail and two for unknown. Preserve all three outcomes. Use the same quality adapter and contract with standards/product-excellence.yaml to see what the simulation leaves unproven.

The [results](RESULTS.md) include a separate follow-up. The harness originally timed out on a Back action that left the example. It now reports departure and offers forward. Keep unanswered.json beside any interrupted trace. The follow-up uses the same tasks, three new participants and no change to the scored roster.

To check the recorded observation without collecting it again, replay the same local receipt against each standard from the repository root.

```sh
results=experiments/interaction-study/results
seikika-verify verify standards/experience-quality.yaml "$results/followup.json" \
  "$results/followup-receipt.json" --profile standards/experience-quality.contract.yaml --json
seikika-verify verify standards/product-excellence.yaml "$results/followup.json" \
  "$results/followup-receipt.json" --profile standards/experience-quality.contract.yaml --json
```

Expect pass and unknown respectively. The unsigned local receipt binds the observed facts to the panel file. Read the underlying records before trusting their meaning or origin.
