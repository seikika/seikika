---
date: 2026-11-29
pr: 230
commit: 7dc162c6dd
---

# Unconfirmed action submission

An internal inspection of the action form found that a previous run remained visible if a later dispatch had an uncertain outcome, making that run easy to mistake for the new request. It also advised checking the new run's status without having a run ID. A new dispatch now clears the old run before it is sent; an uncertain result advises checking with the portal operator before retrying. A simulated successful run followed by an unconfirmed submission passed four Storybook views across desktop and mobile in light and dark. The example does not execute a real action or establish the outcome of a lost response.
