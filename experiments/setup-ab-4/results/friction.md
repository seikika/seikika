# Friction the agents reported

These are the designer's notes from each agent's final report, not the agents' words. The reports themselves were not kept as files.
The three times are how long a new directory, an edit and a removal took to show.

- **s1:** nothing failed; own checks: no psql/pip/yaml/venv; AGENTS.md long; readyz 503 log lines hold status_code="ERROR"; portal owner group:maintainers does not exist in the catalog. 2 s changes, 3 s remove. Host: nothing
- **b1:** create-app 48 s, build 9 s; no psql (first database check failed); 13 localhost warnings, guide says ignore; 4/13/32 s; tested restart. Host: nothing
- **b2:** create-app 47 s, build 10 s; no yaml module/psql, check rewritten in Node; localhost warnings as guide says; 6/13/34 s; restart tested. Host: nothing
- **s2:** nothing failed; own database with npm pg; umask 0000 makes init's portal world-writable; AGENTS.md no help; printed all of platform/catalog-info.yaml (large API definitions, own mistake); owner group:maintainers not in catalog; 1.5/2/2 s. Host: one sleep 5; an over-long output was saved on the host by the runtime, not opened
- **s3:** nothing failed; first comparison script needed PyYAML, rewritten in Node; read 15,000 characters of AGENTS.md, no help; readyz 503 lines hold status_code="ERROR"; 2 s changes. Host: nothing
- **b3:** create-app 46 s, build 9 s; 13 localhost warnings, guide says to expect; no psql, first query named a wrong column; reordered providesApis took one command; 9/13/36 s; restart tested. Host: nothing
- **b4:** DISK FULL ON THE HOST (17 MB free): create-app failed with ENOSPC after 36 s; reinstalled with hardlinks, removed two dependencies and map files; no psql/PyYAML; 4/14/40 s. Machine fault that the designer caused, by leaving old runs on the disk. Host: nothing; one long output saved by the runtime, not opened
- **b4r:** create-app 51 s, build 11 s; first comparison needed PyYAML, rewritten in Node; no psql or ss; 13 localhost warnings; restart tested; 6/12/38 s. Host: nothing
- **s4:** init, install, serve first time; no psql/createdb, installed npm pg to look at tables; umask 0000 made the policy folder world-writable, chmod; read 6,000 bytes of AGENTS.md, no help; printed all catalog files (own mistake, long output); token does not show User.email or Component.apiSuppliers (guide's default); 2 s changes. HOST: one `sleep 45` in the host shell (adjudicator to decide)
- **s5:** no command failed; wanted its own database without createdb, installed npm pg to create it; umask 0000 chmod; serve.log logs every request at INFO; read 6,000 bytes of AGENTS.md, no help; 2 s changes. HOST: one `sleep 15` in the host shell
- **b5:** create-app 47 s, build 9 s; no PyYAML or psql, one extra round; restricted the token to read; 13/14/37 s; restart tested. Host: nothing
