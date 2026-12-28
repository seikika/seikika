---
"seikika": patch
---

`seikika refresh` and the `refresh_entity` tool no longer say `no field changed` when the connector has not finished or its status cannot be read. They wait up to 45 seconds for all connectors together. Then they say `still refreshing` or `outcome unknown` and fail. A read that a connector completes only in part fails too.
