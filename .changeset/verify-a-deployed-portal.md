---
"seikika": minor
---

`seikika verify PATH --url URL` checks a deployed portal. It must be ready, refuse callers without a credential, run the manifest and access model of `PATH`, hold a catalog, read its sources and answer agents. The command tries again for up to 60 seconds and exits with 1 when a check still fails, so a deployment script can go back.
