---
"seikika": minor
---

`seikika connector records --strict` exits with 1 when the connector logs an error, so a CI job can check catalog files in one line. The Git files connector logs one when a mistake in a file leaves something out.
