---
"seikika": patch
---

A kind follows the permission model's type of the same name, such as `component` for `Component`. When an item of that kind gets an ID with another prefix, such as `cmp:web`, the portal hides the item. Administrators read which IDs to correct under **Operations**, and may still see such an ID in a field of another item. A mapping can choose another type that the model restricts by writing its prefix, such as `'api:' + record.name`. A prefix that comes from a record or an alias table doesn't count as chosen.
