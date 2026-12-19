# Google Cloud Storage inventory

Use the Google Cloud CLI with bucket list access. Each scope is a project number.
The adapter requests raw bucket metadata and checks each project number before
mapping bucket name and location. This leaves object ACLs and network controls
outside the review. [Run the package](../../README.md) with gcp-plan.json and gcp.json.

```json
{"provider":"gcp","scopes":{"123456789012":{"minimum":{"buckets":1},"owners":{"blue":"group:storage"}}}}
```

Add `"options":{"iam":true}` to the project and an `assignments` minimum
alongside `buckets` to read the project IAM policy. The minimum counts bindings
before expanding members. Each member gets one direct assignment per role.
Conditional grants stop the scan. Review inherited policies and group membership
separately.
