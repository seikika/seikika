---
"seikika": minor
---

The SCIM connector removes a user whom the identity provider deactivates or deletes from the portal and from every group that lists them. Before, a user sent with `active: false` stayed, and a deleted user stayed on the member list of their groups.
