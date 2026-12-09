# Receipt module standard

Compile a scorecard, rubric and guide for an editing agent and a code reviewer.
The line-count check replays `receipt-records.json`. The arithmetic check
below runs the Python module itself. See the [design for generated skills](../../docs/design/compiled-skill-rollout.md).

## Verify the receipt calculation

Run the arithmetic check from the sample checkout after editing the module.
With price 2 and tax 3, the total must be 5.

```sh
python3 -B -c 'from src.receipt import total; assert total(2, 3) == 5'
```

A shorter module can still return the wrong amount. Keep this behavior check
when splitting a module to meet the line limit.
