# Deploy tool

Ships builds to the clusters. The Platform team owns it.

## How it works

A deployment starts when a build on the main branch passes. One in ten copies gets the new version first. If errors rise in the next five minutes, the tool rolls it back by itself.

| Part | Job |
|---|---|
| cli | The `deploy` command |
| controller | Moves copies to the new version |

## Limits

One deployment at a time for each service.

## Ask for help

Write in #platform. For something urgent, follow [On call](on-call.md).
