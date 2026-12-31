# Payments service

Takes card and wallet payments. The Payments team owns it.

## How it works

A client sends an order number, an amount and a card token. The service writes the payment to its database, asks Payment gateway for authorisation, and answers within two seconds. Settlement happens later, in Payments worker.

| Part | Job |
|---|---|
| api | Checks the request and the idempotency key |
| store | Writes to `payments-db` |
| publisher | Announces each change on `payments-events` |

## Limits

A client can send 200 requests a second. After that it gets status 429 and should wait a second.

## Ask for help

Write in #payments. For something urgent, follow [On call](on-call.md).
