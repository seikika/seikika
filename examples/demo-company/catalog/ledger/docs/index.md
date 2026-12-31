# Ledger

Double-entry record of all money movements. The Payments team owns it.

## How it works

Every movement of money is two entries that add up to zero. Entries are never changed. A mistake is corrected with a new pair of entries.

| Part | Job |
|---|---|
| api | Accepts balanced pairs |
| closer | Closes each day at 02:00 UTC |

## Limits

The database holds seven years of entries. Reads older than a year can take several seconds.

## Ask for help

Write in #payments. For something urgent, follow [On call](on-call.md).
