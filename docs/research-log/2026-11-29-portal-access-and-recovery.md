---
date: 2026-11-29
pr: 227
commit: 2a473833fe
---

# Portal access and recovery

An internal review of the live portal's shared error state found that an authentication failure showed a development-only identity query parameter, while an expired session inside a signed-in view did not offer a sign-in link in the error. The 401 state now offers the portal's existing `/report` sign-in route and operator guidance; denied access keeps its distinct message and no retry. Simulated expired-session and lost-connection stories join the review map. The hosted-portal interaction probe passed 40 desktop and mobile views in light and dark, including keyboard retry, 401 and 403. The fixtures do not exercise a real identity provider, and no representative-reader study was conducted.
