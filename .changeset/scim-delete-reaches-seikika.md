---
"seikika": patch
---

The SCIM connector sends a delete to Seikika before forgetting the user or group. Before, it forgot the resource first, so when the push failed the identity provider's retry got 404 and the deprovision never reached the portal. It also answers SCIM PATCH with 501 Not Implemented instead of storing the PatchOp body as the resource, which pushed a group with no name and left a removed member in place. Providers must send full replacements with PUT.
