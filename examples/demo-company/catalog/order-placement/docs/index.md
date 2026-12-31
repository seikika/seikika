# Order placement

Turns a basket into an order. The Checkout team owns it.

## How it works

When a shopper pays, the service reserves stock, takes the payment and creates the order, in that order. If a step fails, it undoes the steps before it.

| Part | Job |
|---|---|
| api | Turns a basket into an order |
| saga | Runs the three steps and undoes them |

## Limits

An order can hold 100 lines. Larger orders go through the sales team.

## Ask for help

Write in #checkout. For something urgent, follow [On call](on-call.md).
