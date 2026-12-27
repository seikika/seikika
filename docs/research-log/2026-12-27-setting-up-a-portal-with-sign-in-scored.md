---
date: 2026-12-27
---

# Setting up a portal with sign-in, the scored round

**Setup.** 24 fresh agents set up a portal with browser sign-in, an API token and PostgreSQL, six per product and starting point, with an unreleased Seikika at `4d1e88aa`, whose connectors came from a local stand-in, and Backstage 1.58.0. All 24 passed. In four earlier rounds, on another task, Seikika lost seven of twelve tests, won one, and four were inconclusive. Here it won on time from existing
catalog files. The other five tests are inconclusive. [Results](../../experiments/setup-signin-ab/RESULTS.md) · [adjudication](../../experiments/setup-signin-ab/ADJUDICATION.md) ·
[deviations](../../experiments/setup-signin-ab/DEVIATIONS.md)

**What we would do differently:**

- Our Backstage guide warned that one broken catalog file stops all updates, and gave no way around it. Agents spent minutes on one. A guide for a rival needs a remedy for every weakness that it names, and the
  [pilot's log](2026-12-26-fresh-agents-set-up-a-portal-with-sign-in.md) had already said so.
- Our network forwarder kept sockets open and ran out of files after five runs. Start such helpers again for each run, and look at their open files.
- Search every file that will be committed for names that the README promises to leave out. A script's log had them.

**Found about the runtime:** in 3 of the 24 scored runs an agent left `cat > /dev/null` waiting for input, until the runtime stopped it after 2 or 10 minutes.
