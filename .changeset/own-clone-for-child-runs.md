---
"seikika": patch
---

The server runs a federated child's actions in its own clone, fetched from the URL in `federation.children`. A child without a Git URL runs in place only inside the portal's directory or a directory that the manifest gives the federation connector. Any other connector that asks for a directory under `federation` or `run-clones` in the state directory does not start, and its status says why. If you keep local child portals elsewhere, add their directory to the federation connector's configuration or list them by Git URL.
