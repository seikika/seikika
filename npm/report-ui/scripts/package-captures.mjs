import { captureReports } from './capture-reports.mjs';
import { selectCaptures } from './select-captures.mjs';

// Package, fixture portal, catalog identity, visible report region and heading.
const captures = [
  ["capability-coverage", "packages/capability-coverage/tests", "coverage:web/lint", ".rc-row", "Team capability coverage"],
  ["file-size", "packages/file-size/tests", "module-size:src/big.rs", ".rc-row", "Files have at most 800 lines"],
  ["fixture-sensitivity", "packages/fixture-sensitivity/tests", "mutation:demo/error/true", ".rc-row", "A witnessing suite returns an explicit false assertion"],
  ["github-actions", "packages/github-actions/tests", "workflow:.github/workflows/ci.yml", ".rule", "Main not stuck red"],
  ["infrastructure", "packages/infrastructure/tests", "stack:partial", ".rule", "Preview and policy coverage"],
  ["languages", "packages/languages/tests", "language:typescript", "section", "How does it relate to the rest?"],
  ["port", "packages/port/tests", "portscorecard:acme/service/readiness", ".rule", "Rules have descriptions"],
  ["backstage", "packages/backstage/tests", "api:acme/identity", "section", "How does it relate to the rest?"],
  ["local-code-review", "packages/local-code-review/tests", "commit:missing", ".rc-row", "The commit carries a review of the staged diff"],
  ["meta-scoring", "packages/meta-scoring/tests", "scorecard:meta-package-test/stale-rubric", ".rule", "Assessed"],
  ["openssf-scorecard", "packages/openssf-scorecard/tests", "openssf:Pinned-Dependencies", ".rc-row", "Ten"],
  ["package-contract", "packages/package-contract/tests", "package:pkg-fixture/leaky", ".rc-row", "Packages with a stable contract"],
  ["pattern-count", "packages/pattern-count/tests", "person-orm:app/api/team.py", ".rc-row", "No matches"],
  ["pnpm-expo", "packages/pnpm-expo/tests", "expo-app:apps/legacy", ".rule", "Single canonical eas"],
  ["sarif", "packages/sarif/tests", "py-lint:app/messy.py", ".rc-row", "No findings"],
  ["semgrep", "packages/semgrep/tests", "no-orm:app/a.py", ".rc-row", "No findings"],
  ["service-catalog", "packages/service-catalog/tests", "service:checkout", "section", "Cron Triggers (UTC)"],
  ["service-inventory", "packages/service-inventory/tests", "service:checkout", "section", "What is it?"],
  ["repository-catalog", "packages/repository-catalog/tests", "repository:gitlab/gitlab.com/42", ".report-entity", "acme/commerce"],
  ["shell", "packages/shell/tests", "shell:scripts/lint.sh", ".rc-row", "Shellcheck clean"],
  ["sre", "packages/sre/tests", "sre-readiness:checkout@production", ".rc-row", "SRE readiness for checkout (production)"],
  ["storybook", "packages/storybook/tests", "storybook:apps/legacy", ".rule", "Has config"],
  ["task-runner", "packages/task-runner/tests", "task:mise:lint", ".rc-row", "Tasks anyone can find and run"],
];

// Slugs as arguments capture only those: `node npm/report-ui/scripts/package-captures.mjs task-runner`.
await captureReports('packages', selectCaptures(captures, process.argv.slice(2)));
