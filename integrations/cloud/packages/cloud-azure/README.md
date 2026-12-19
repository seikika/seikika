# Azure storage accounts

Use the Azure CLI with read-only access to the listed subscription IDs. The adapter
checks that each returned resource ID belongs to the requested subscription. Use full
lowercase resource IDs for owner keys. Account inventory does not establish container
permissions or blob visibility. [Run the package](../../README.md) with azure-plan.json
and azure.json.

```json
{"provider":"azure","scopes":{"00000000-0000-0000-0000-000000000000":{"minimum":{"accounts":1},"owners":{}}}}
```

Add `"options":{"iam":true}` to the subscription and an `assignments` minimum
alongside `accounts` to collect direct role assignments. This requires role
assignment list access. The adapter checks the subscription boundary and retains
the principal ID, role definition, assignment and scope. Conditional grants stop
the scan. Review inherited access and group membership separately.
