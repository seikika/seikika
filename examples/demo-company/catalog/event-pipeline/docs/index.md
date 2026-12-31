# Event pipeline

Moves events into the warehouse. The Data team owns it.

## How it works

Services publish events. The pipeline checks each against its schema and writes it to the warehouse within five minutes.

| Part | Job |
|---|---|
| intake | Checks events |
| loader | Writes batches to the warehouse |

## Limits

Events that do not match their schema go to a side table for 14 days.

## Ask for help

Write in #data. For something urgent, follow [On call](on-call.md).
