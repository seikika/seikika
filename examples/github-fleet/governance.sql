-- A missing observation stays in scope. An orphan (including a stale
-- revision) produces a NULL subject, which --standard refuses.
SELECT 'service:' || r.repo AS subject, r.revision,
       c.owner_team, c.approvals, c.requires_ci, c.policy,
       CASE
         WHEN trim(c.owner_team) = '' OR c.approvals < 1 OR NOT c.requires_ci THEN 0
         WHEN c.owner_team IS NULL OR c.approvals IS NULL OR c.requires_ci IS NULL THEN NULL
         ELSE 1
       END AS passed
FROM byo.roster r FULL OUTER JOIN byo.controls c
  ON r.repo = c.repo AND r.revision = c.revision
ORDER BY subject
