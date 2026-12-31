---
title: Look after your component
description: Add, change and find your team's software in a portal that reads catalog-info.yaml files.
availability:
  requires: [catalog-files]
---

This page is for people whose software is in a portal that reads `catalog-info.yaml` files. Your operator may have set up your portal in another way.

## Add or change it

| You want to | Do this |
| --- | --- |
| Add a component | Commit a `catalog-info.yaml` to your repository's default branch. There is no **Register** button. If the component does not appear, ask your operator which file paths and repositories the portal reads |
| Change its owner, description or system | Edit the file. The portal's pages do not change the catalog |
| Remove it | Delete the file, or the entity in it. It leaves the catalog at the next full read |
| Rename it | Change `metadata.name`, and the files that refer to it. The portal treats it as a new component, so links to the old name stop working |
| Fix a failing check | Open the rule on the component's page. It shows the evidence and how to fix it. The result changes when the portal has read the new facts |

If your portal reads GitHub, a change appears after the interval that your operator chose. You cannot [refresh](/users/refresh/) one component in this setup. If the page has a **Refresh** button, it answers that no connector can refresh the component.

## Find it

- The home page lists what your teams own and what needs your attention. It leaves out a component whose owner is a person, so search for that one.
- The search box finds components, APIs and documentation.
- A component's page shows what it depends on, from `dependsOn`, `providesApis` and `consumesApis` in the file.
- There are no stars. To keep a page at hand, open **Share** and save the view. The portal keeps it in that browser only.

## When something is wrong

| What you see | What to check |
| --- | --- |
| The page says that it names something that is not in the catalog | The owner or another reference is misspelled or missing, or you may not see it. A misspelled owner still shows as text, but no team has the component on its home page |
| Your change is not there | The page says when it was last read. Wait for the next read. If the page was read after your change and still shows the old value, **the file probably has an error**, such as invalid YAML or no `spec.owner`. The portal then keeps the old values, and the page does not say so. Ask your operator for the message |
| Your component is gone | Check that the file is still on the default branch, and that no other repository declares the same name. A new component does not appear while its file has an error |

## Who can see it

Your operator's permission policy decides. It applies to pages, search, the API and agents alike. The portal has no page that lists who can see a component, and you cannot make one private from the portal. Ask your operator which rule applies. Someone without access gets the same answer as for a component that does not exist.

Leave secrets out of the file. Under the policy that `seikika init` writes, everyone who signs in can read the catalog.
