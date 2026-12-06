---
date: 2026-11-29
pr: 231
commit: 2be0a9adbe
---

# Entity detail availability

An internal inspection found that failed or snapshot-mismatched connector-detail and ownership-explanation requests were silently hidden on an otherwise visible entity. The entity now distinguishes restricted access, sign-in, retryable failures and snapshot mismatch, without hiding available sibling information. Simulated restricted ownership, unavailable connector details with retry, and a mismatched snapshot passed 12 Storybook views across desktop and mobile in light and dark. These fixtures do not replace reader research or a live authorization test.
