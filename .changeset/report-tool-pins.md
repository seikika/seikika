---
"seikika": patch
"seikika-operator": patch
---

Commands that run connectors (`seikika report`, `assess brief`, `assess check`) warn when a declared tool is missing or at another version than its pin, and a ratchet regression line names those tools, so findings from an off-pin tool are not mistaken for regressions.
