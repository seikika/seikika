# On call

The component's page in the portal shows who is on call now.

## The shop is slow

Open the dashboard. If the cache hit rate is below 80%, a release has probably changed the cache keys. Roll it back with `deploy rollback web-shop`.
