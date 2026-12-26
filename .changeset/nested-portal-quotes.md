---
"seikika": patch
---

Assessment quotes and citations in a portal nested in its repository now resolve from the root of the Git checkout everywhere. Before, a report run from inside the portal looked for them under the portal, so its `quotes-hold` check rejected quotes that `seikika assess check` accepted. Briefs and quote errors now say where the paths start.

Outside Git, the report now resolves them from the portal directory, as `seikika assess check` already did, or from its parent when the portal is `.seikika`. A report from an exported tree without `.git` can therefore stop finding files outside a nested portal.
