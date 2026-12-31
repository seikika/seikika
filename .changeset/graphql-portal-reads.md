---
"seikika": patch
---

The signed-in portal now batches compatible reads through `POST /v1/graphql`. If your proxy restricts HTTP methods, allow this path before rolling out the new portal. Existing REST clients can keep using the same URLs.
