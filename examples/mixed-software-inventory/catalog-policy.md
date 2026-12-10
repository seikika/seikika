# Payments catalog policy

This is the example team's source policy.

The Payments team records the repository-relative source path for each service it operates
and each library it distributes. The team uses this path to locate the source during an
incident. A nonempty path in the inventory is evidence that the team supplied a location.
If the source field was unavailable when the inventory was collected, the team checks the
collector before changing the asset. This policy covers the declaration of a path. Verifying
that the path exists in a particular revision requires an additional check.

The deployment registry gives each production registration its own stable ID. A service may
claim zero or one registration. Each registration belongs to exactly one service. The registry
owner investigates conflicting claims against the provider's inventory. A missing claim in a
partial snapshot calls for a refresh.
