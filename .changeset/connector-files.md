---
"seikika": minor
---

A shared server on Linux 6.2 or later now keeps its own files from the connectors in its image. A connector cannot read the state directory, or change the portal, the package cache or the user's Git and SSH settings. Each gets a temporary directory of its own. A directory that your manifest names for a connector stays open to it, with one exception: it cannot add files directly to a directory that also holds the state directory. If a Port connector's `journalDir` is such a directory, use one beside the state directory and move the journal's files there before you upgrade. `SEIKIKA_CONNECTOR_FILES=open` turns this off, and `dev` mode does not have it.
