# Calibrating a benchmark before running a study

A saved page-load report can establish how a page scored in that report. It cannot tell whether a customer received a correct order. This standalone kit lets a benchmark author try both measurements against a controlled checkout and inspect where they disagree.

The two records in [proposals.json](proposals.json) make the same narrow claim. On this checkout, all three submissions of a fixed cart must return a confirmation and persist the correct order, and median response time must be at most 400 ms. They specify different tasks and evidence. All controls and expectations are public. This exercise has no agents, treatment arms or study outcomes.

## Run the controls

From a checkout of this repository, use Python 3.9 or later with the standard library's SQLite support. The runner creates temporary databases and uses an in-process WSGI endpoint. It needs no network connection, browser, Seikika installation or third-party package.

```sh
python3 experiments/benchmark-authoring/calibration/run.py \
  --output /tmp/benchmark-authoring-calibration.json
```

Omit the output option for JSON on stdout. Exit 0 means the reference controls behaved as intended, including the expected false positives for the saved-report proposal. Each proposal has a separate `matchesAllControls` result. The [recorded run](results.json) includes nine observations, both truth tables, the supplied report digest and the exact protocol digest. Durations will vary by machine.

| Actual checkout | Saved-report decision | Checkout-probe decision | Decisive observation in the recorded run |
| --- | --- | --- | --- |
| Slow, working | Accept | Reject | All receipts and persisted items matched. The median exceeded the 400 ms budget. |
| Fast, broken | Accept | Reject | The service acknowledged the full amount, but the independent ledger read found only the notebook line. |
| Fast, working | Accept | Accept | Three complete orders were present. Median response time met the budget. |

[The saved report](saved-report.json) is a synthetic, reduced Lighthouse-format object with a performance score of 96/100. The grader reads the same bytes for each variant. No Lighthouse or browser run is implied. A narrowly stated task about extracting and comparing **that recorded score** could use this evidence directly.

[The reference endpoint](checkout.py) prices two notebooks at 1,200 cents each and one pen at 500 cents. It uses SQLite transactions and returns a receipt. The slow implementation waits 800 ms before completing the same transaction. The broken implementation persists the full 2,900-cent order header and returns a plausible 201 response while dropping the pen line.

[The checkout probe](run.py) times each call with a monotonic clock through consumption of the complete WSGI response. It then opens a second database connection to verify the receipt's order ID and total against the committed header and each expected product, quantity and price. Database setup and independent verification occur outside the measured interval. A valid result requires correct state on **all** three calls and a passing **median** time. A fast control that exceeds the time budget on a heavily loaded machine makes the kit exit nonzero. Examine the retained timings before interpreting a run from another machine.

## Apply this calibration to another proposal

1. Copy `proposals.json`. Write the concrete claim, experimental unit, measurement, acceptance threshold and exceptions before the run. Predict a decision for each of the three controls.
2. Use `--proposals /path/to/copy.json` to compare the predictions with the observations. The available procedure IDs are `supplied-report` and `checkout-probe`. Selecting a different procedure changes the observed decisions. Rewording the claim alone does not.
3. To add a new procedure, implement the actual observation in `run.py`, add a perturbation to `checkout.py` that can fool it, and document an independent expected outcome. Keep one positive control and at least one negative control that a superficial proxy would accept.
4. Read the [advisory assessment](judgment.md) before generalizing. The program checks observable outcomes. A reviewer decides whether those outcomes support the proposed claim and records the limits of that inference.
