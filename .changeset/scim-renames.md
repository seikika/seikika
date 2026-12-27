---
"seikika": minor
---

The SCIM connector follows a rename. When the identity provider changes a group's name or a user's `userName`, the connector removes the record under the old name and updates the groups that list the user. Before, the old group stayed in the portal with its members.
