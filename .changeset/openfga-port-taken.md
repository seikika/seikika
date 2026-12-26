---
"seikika": patch
---

A portal starts even when another program takes the port meant for OpenFGA. It used to wait 20 seconds for a server that had already stopped, and then give up. Now it tries other ports, and says so if OpenFGA keeps stopping.
