# Refunds

Issues full and partial refunds. The Payments team owns it.

## How it works

A refund always points at a payment. The service checks that the amount is not larger than what is left on that payment, books it in Ledger, and sends the money back to the card.

| Part | Job |
|---|---|
| api | Accepts full and partial refunds |
| rules | Refuses refunds after 180 days |

## Limits

One refund at a time for each payment. A second request gets status 409 until the first is done.

## Ask for help

Write in #payments. For something urgent, follow [On call](on-call.md).
