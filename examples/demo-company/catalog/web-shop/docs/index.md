# Web shop

The public web shop. The Storefront team owns it.

## How it works

Pages are rendered on the server and cached at the edge for one minute. Basket and account pages are never cached.

| Part | Job |
|---|---|
| pages | Renders product, search and account pages |
| edge | Caches public pages |

## Limits

Aim for pages under 200 KB of script.

## Ask for help

Write in #storefront. For something urgent, follow [On call](on-call.md).
