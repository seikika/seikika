# On call

The component's page in the portal shows who is on call now.

## Refunds are refused with status 409

Another refund for the same payment is stuck. Find it with `refunds list --payment ID`, then run `refunds retry REFUND_ID`.
