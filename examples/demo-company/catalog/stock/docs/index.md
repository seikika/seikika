# Stock

How many of each product are where. The Fulfilment team owns it.

## How it works

Each warehouse sends its counts as they change. The service keeps one number for each product and warehouse, and holds a reservation for 20 minutes while a shopper pays.

| Part | Job |
|---|---|
| api | Reads and reserves stock |
| counts | Takes in changes from the warehouses |

## Limits

Counts can be up to a minute old.

## Ask for help

Write in #fulfilment. For something urgent, follow [On call](on-call.md).
