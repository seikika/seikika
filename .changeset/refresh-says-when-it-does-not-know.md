---
"seikika": patch
---

`seikika refresh` and the `refresh_entity` tool no longer say `no field changed` when the connector has not finished, its status cannot be read, or the portal does not show the new data yet. They wait up to 45 seconds for all connectors together. Then they say `still refreshing`, `outcome unknown` or `read again, but not visible yet`, and fail. A read that a connector completes only in part fails too.
