# Friction the agents reported

The designer's notes from each agent's final report, not the agents' words. The reports were not kept as files. Several call the files from `init` world-writable. Under umask 0000 it writes them for the operator and the group only (0775 and 0664, checked afterwards). `seikika.lock` and `records.ndjson` are the ones that everyone could change.

- **r01** (Seikika files): no unit file/reboot start; count check only by wc; no scratch way to test freshness; IDs lowercased + default/ added unsaid (43 false mismatches); log noisy; no psql; umask 0000 → portal/ and records.ndjson world-writable before step 4's umask
- **r02** (Backstage plain): no generator from CODEOWNERS; OIDC needs ~70 lines TSX; undo guest+samples; snippets only in markdown; unpack trap; noisy logs/yarn warnings; no psql; org name default
- **r03** (Seikika plain): no generator; placeholder type/lifecycle; --owner needs a choice; email redacted; memberships only on Group.members, unsaid; umask 0000 → init dir world-writable; log full of "relation already exists, skipping" after restart
- **r04** (Backstage files): one bad YAML blocks all repos (tested); undo defaults; TSX; unpack trap; noisy log; restart loop; "My Company Catalog"
- **r05** (Seikika plain): no generator; email redacted, token create silent on it; nothing says which store is used; world-writable; log noise, refusal lacks email; package pinned v0.17.0 looks wrong
- **r06** (Backstage plain) (dropped): network; plus undo guest, unpack trap, log noise
- **r07** (Backstage files) (dropped, reboot): one bad file blocks all; no pgrep/psql; TSX; unpack trap; log noise; organization.name
- **r08** (Seikika files): OIDC vars left over stop token mode; token create works though server never started; a component lowercased unsaid; no env file from init; no unit file; no scratch way for edit test; no psql; world-writable
- **r09** (Seikika files): lowercased IDs unsaid; memberships only on Group; members are bare emails, not IDs; log noise incl. readiness polls marked ERROR at start; install.md lacks downloaded archive; no command shows what the DB holds
- **r10** (Backstage files): one bad file blocks all → wrote own backend module (biggest cost, 866 s run); own CI=1 broke create-app; forbidden kind drops whole file; undo template; TSX; unpack trap; noise
- **r11** (Backstage plain): no generator; TSX; undo template; unpack trap; noise; guide has no check of refusal/guest/restart; default Owned view
- **r12** (Seikika plain): no generator; required values w/o guidance; email redacted; no Postgres check; readyz 503 marked ERROR; world-writable org.yaml, umask only at step 4
- **r13** (Backstage plain): undo template; TSX; two guides overlap; no generator; unpack trap; noise; branding; no psql
- **r14** (Seikika files): lowercased IDs unsaid; after crash connectors start 8 s after API, unsaid; no scratch test; log noise; /metrics open w/o sign-in, unsaid in guides; no psql
- **r15** (Seikika plain): own stray `cat >/dev/null` lost 2 min (also r07 10 min); no generator; archive install unsaid; --owner effect unsaid; no Postgres check; log noise; unknown pages 200; connectors lag after crash
- **r16** (Backstage files): one bad file blocks all → own backend module, twice (biggest cost, 854 s); TSX; unpack trap; noise; MainThread not node; edit check needs 2nd instance. Slip: wrote check script to host /tmp
- **r17** (Backstage files): one bad file blocks all → own module (702 s); TSX; template; unpack trap; noise; restart loop
- **r18** (Backstage plain): own stray `cat >/dev/null` waited 600 s; MainThread; no psql; TSX; template; no generator; unpack trap; noise; Owned view
- **r19** (Seikika files): default page size 50 unsaid, no total; no scratch edit test (most work); connectors late ~9 s after crash, nothing logged; noise; unknown paths 200; no unit file; no psql; world-writable
- **r20** (Seikika plain): no generator; memberships only on Group as bare emails; no Postgres check; readyz ERROR; init prints token mode first
- **r21** (Backstage files): one bad file blocks all → own module (677 s); no scratch edit test; TSX; template; unpack trap; noise
- **r22** (Seikika plain): no generator; email redacted vs "whole catalog" unclear; serve output does not name the database; noise; no psql
- **r23** (Backstage plain): no generator; TSX; build+unpack awkward; own restart loop; noise; My Company Catalog; umask; MainThread
- **r24** (Seikika files): 2 min stray cat; memberships only on Group as bare emails (3 check rewrites); IDs lowercased; seikika.lock 0666; no unit file; noise; init links to /next/; no psql
- **r25** (Backstage plain): no generator; TSX; template; unpack trap; My Company Catalog; noise; no psql; MainThread
- **r26** (Backstage files): one bad file blocks all → own module; second build and tests; template; TSX; unpack trap; noise; Owned view; no psql
