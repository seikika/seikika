---
"seikika": minor
---

A Helm chart installs a portal on Kubernetes: `oci://ghcr.io/seikika/charts/seikika`, with the same version as the image. It runs several instances under the `restricted` Pod Security Standard, reads its credentials from a Secret that you own, and has options for an Ingress, an HTTPRoute, a NetworkPolicy, autoscaling and a ServiceMonitor. A new guide takes you from installation to removal, and `examples/linux-host` does the same for one Linux host with systemd and HTTPS.
