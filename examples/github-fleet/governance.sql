-- A missing observation stays in scope. An orphan (including a stale
-- revision) produces a NULL subject, which --standard refuses.
SELECT 'service:' || r.repo AS subject, r.revision,
       c.owner_team, c.approvals, c.requires_ci, c.policy,
       CASE
         -- Match Rust str::trim (Unicode White_Space). SQL trim defaults to spaces only.
         WHEN trim(E' \t\n\u000B\f\r\u0085\u00A0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200A\u2028\u2029\u202F\u205F\u3000'
                   FROM c.owner_team) = '' OR c.approvals < 1 OR NOT c.requires_ci THEN 0
         WHEN c.owner_team IS NULL OR c.approvals IS NULL OR c.requires_ci IS NULL THEN NULL
         ELSE 1
       END AS passed
FROM byo.roster r FULL OUTER JOIN byo.controls c
  ON r.repo = c.repo AND r.revision = c.revision
ORDER BY subject
