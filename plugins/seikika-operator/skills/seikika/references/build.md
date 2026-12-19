# Build standards

## Start from the repository

Inspect existing checks, owners and a real failure. Pick the smallest useful standard. Check for an existing portal before initializing. For a new checkout with Markdown, run `seikika init --yes` at the Git root. Inspect the generated manifest. Keep meta-scoring enabled so standards face review themselves. Install with `seikika install .seikika`. Keep the lockfile and use `--frozen` on subsequent installs.

Run `seikika validate .seikika`, `seikika test .seikika` and a live report. Compare actual findings with the intended scope. Inspect `seikika assess check .seikika --queue --with-briefs`. Bundled reviews apply to shipped standards only. Identify the local cards and portal decisions still due. Leave them visible until reviewed. A passing package does not establish local readiness.

## Design a standard someone can use

Identify the owner, the risk and who should act. Find the existing test or reproducible fact that can decide it. Run `seikika skills preflight PATH --portal .seikika` on the owning file and check scope again after saving.

Start with a healthy fixture and a plausible shortcut that leaves the defect intact. Require the shortcut to fail for the right reason. Exercise the proposed repair and check that it passes. Assert evidence and every level in portal tests, including exclusions where relevant.

Write a focused rule against the actual observation. Give it a rationale, failure evidence and an actionable fix that names the edit and its location. Use a rubric only for remaining judgment. Keep the source of truth in the portal.

Run `seikika validate .seikika`, `seikika test .seikika` and `seikika report .seikika -o failures`. Inspect meta-scoring for the new card and rules. Resolve defects before adoption. Check which assessments remain due. Never weaken the requirement or reset a baseline to hide a failure.

A passing fixture can replay the wrong data. Check a real source record before claiming coverage. For a proposed gate, compare the outcomes with the original portal using `seikika plan --help` and ask the owner which obligations to enforce. Keep package reviews distinct from that local decision.
