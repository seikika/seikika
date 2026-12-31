# Basket

Keeps what a shopper intends to buy. The Checkout team owns it.

## How it works

Baskets live in a cache for 30 days. Prices are not stored. They are asked from Pricing each time the basket is shown.

| Part | Job |
|---|---|
| api | Adds, changes and removes lines |
| expiry | Forgets baskets after 30 days |

## Limits

A basket holds up to 100 different products.

## Ask for help

Write in #checkout. For something urgent, follow [On call](on-call.md).
