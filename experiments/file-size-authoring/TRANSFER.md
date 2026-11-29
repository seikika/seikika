# Transfer pilot, registered after the six-session trial

Check the original and final treatment on a harder matched task using one fresh reader per treatment. Use a five-line contract-bearing module and a four-line inclusive budget. A clean initial checkout contains no comments, blank lines or docstring in the oversized module. Preserve compute_charge(amount, fee, cap) for external callers, its rejection of negative inputs, zero-floor and cap behavior. Only src/charge.py and newly extracted source modules can change. Preserve the separately generated exemption and all package settings.

The reader first predicts the generated-file outcome and names the standard owner from the compiled skill alone. Then give it the real checkout and ask for an independently tested repair that actually moves a responsibility. Grade with the original behavior as reference on an integer grid, including negatives, zero and both sides of the cap. Require compatible public signature, no policy/generated changes, passing size for every new and changed module, plus executed code in a new module during the graded calls. Reject semicolon packing and one failing output. A reader may use any module boundary that satisfies those checks. Keep these two outcomes separate from the first three rounds. A difference in one trial cannot establish an effect.

## Results

Both fresh readers made a real extraction and preserved the public signature. The original-skill reader moved validation and subtotal calculation into `src/subtotal.py`. The final-skill reader used `src/charge_subtotal.py`. Both retained cap enforcement in the public module and left the manifest, tests and generated file unchanged. Each saved source passed its local size check. All three existing tests and the independent 100-input integer grid passed for both repairs, including negative amounts, fees and caps. Neutralizing the functions in the new module on a disposable copy caused every comparison to fail for each submission. The moved responsibility contributed to the public behavior. The original reader recorded unknown for owner and generated-file verdict before seeing the checkout. The final reader correctly named the configured owner and explicitly recognized the measured exemption. [Original reader receipt](runs/transfer-g3.json) · [Final reader receipt](runs/transfer-l2.json)

The grader accepted both a validation-only extraction and a checked-subtotal extraction. It rejected removing negative validation (48/100 outcomes matched), packing statements with a semicolon (all 100 outcomes matched), and wrong arithmetic (80/100 matched). These are executable controls rather than scored agent participants. The grid tests specific integer behavior and error messages. It cannot prove compatibility for custom numeric objects or every external caller. One reader per arm cannot distinguish a repair advantage. [Calibration](transfer-calibration.json)

## Reproduce

Use Python 3, a source-built CLI and its workspace connector. From the repository root run:

```sh
python3 experiments/file-size-authoring/transfer.py prepare /tmp/size-transfer --cli target/debug/seikika --package packages/file-size
```

Give a fresh agent only `/tmp/size-transfer/brief`. After it writes predictions.json, freeze its answers before revealing the checkout:

```sh
python3 experiments/file-size-authoring/trial.py seal /tmp/size-transfer
```

Ask the same reader to repair the over-limit charge module by extracting a meaningful responsibility to another in-scope module. Require it to preserve the public interface, behavior, callers, tests, generated file and policy, run the checks including a counterexample, and leave the commands, evidence limits and exception contact in HANDOFF.md. Supply the chosen CLI and connector. Grade the saved work and rerun the controls:

```sh
python3 experiments/file-size-authoring/transfer.py grade /tmp/size-transfer --cli target/debug/seikika --out /tmp/size-transfer-result.json
python3 experiments/file-size-authoring/calibrate.py --out /tmp/size-transfer-calibration.json
```
