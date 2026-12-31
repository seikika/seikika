# Pricing

Works out prices, tax and discounts. The Checkout team owns it.

## How it works

The price of a product is its list price, minus the best discount that applies, plus tax for the delivery address. Rules are plain data, and marketing changes them in the pricing console.

| Part | Job |
|---|---|
| api | Prices one product or a whole basket |
| rules | Loads discount rules every minute |

## Limits

A price is valid for 15 minutes. After that, ask again.

## Ask for help

Write in #checkout. For something urgent, follow [On call](on-call.md).
