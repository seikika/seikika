#!/usr/bin/env python3
"""Tests for ci-changes.py: which gated ci.yml jobs a pull request's changed files select, and
whether a workflow started by its pull_request paths should run (--workflow).

    python3 scripts/test_ci_changes.py      (mise run test:ci-changes)

The first tests build a small repository in a temporary directory, so each rule is shown on its
own. The last ones read this repository: every job in ci.yml is gated, always run or a control
job, each gated job is wired to the `changes` job, and some everyday changes select what they should.
"""

import importlib.util
import json
from pathlib import Path
import os
import re
import subprocess
import tempfile
import unittest

import yaml

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location(
    "ci_changes", ROOT / "scripts/ci-changes.py"
)
ci_changes = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ci_changes)

CI = """\
name: ci
on: {pull_request: {}}
jobs:
  changes:
    runs-on: ubuntu-latest
  rust:
    steps:
      - run: mise run test:rust
  scale:
    steps:
      - uses: ./.github/actions/outer
      - run: mise run check:scale
  docs:
    steps:
      - run: mise run check:docs
  merge-readiness:
    needs: [changes, rust, scale, docs]
"""

MISE = """\
min_version = "2026.1.0"
[tools]
python = "3.13"
[tasks."check:scale"]
run = "python3 scale.py"
depends = ["build:derive"]
[tasks."build:derive"]
run = "cargo build -p derive"
[tasks."check:docs"]
run = ["mise run lint:docs"]
[tasks."lint:docs"]
run = "vale docs"
[tasks."test:rust"]
run = "cargo test"
"""


def manifest(name, **dependencies):
    lines = [f'[package]\nname = "{name}"\n']
    for section, deps in dependencies.items():
        lines.append(f"[{section.replace('_', '-')}]")
        lines += [f'{dep} = {{ path = "../{dep}" }}' for dep in deps]
    return "\n".join(lines) + "\n"


class Fixture(unittest.TestCase):
    """A repository with three crates, an example including a package, and two local actions."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        files = {
            ".github/workflows/ci.yml": CI,
            "mise.toml": MISE,
            "Cargo.toml": '[workspace]\nmembers = ["crates/*"]\n[workspace.dependencies]\ncore = { path = "crates/core" }\n',
            "crates/derive/Cargo.toml": manifest(
                "derive", dependencies=["model"], dev_dependencies=["bench"]
            )
            + "core = { workspace = true }\n",
            "crates/model/Cargo.toml": manifest("model"),
            "crates/core/Cargo.toml": manifest("core"),
            "crates/bench/Cargo.toml": manifest("bench", dev_dependencies=["cli"]),
            "crates/cli/Cargo.toml": manifest("cli", dependencies=["derive"]),
            ".github/actions/outer/action.yml": "runs:\n  steps:\n    - uses: ./.github/actions/inner\n",
            ".github/actions/inner/action.yml": "runs:\n  steps:\n    - run: mise run build:derive\n",
            "examples/demo/seikika.yaml": "include: [{package: ../../packages/first}]\n",
            "packages/first/seikika-package.yaml": "include:\n  - package: ../second\n",
            "packages/second/seikika-package.yaml": "name: second\n",
            "packages/unused/seikika-package.yaml": "name: unused\n",
            ".seikika/assessment-pr.json": json.dumps(
                {"routes": [{"paths": ["docs/design/*"], "checks": ["report-states"]}]}
            ),
        }
        for path, text in files.items():
            (self.root / path).parent.mkdir(parents=True, exist_ok=True)
            (self.root / path).write_text(text)
        self.jobs = {
            "scale": [ci_changes.Crates("derive", dev=True), "scale.py"],
            "docs": ["docs/**", "examples/**"],
        }
        self.base = {}

    def tearDown(self):
        self.tmp.cleanup()

    def select(self, *paths, base=True):
        reading = (
            (lambda path: self.base.get(path, (self.root / path).read_text()))
            if base
            else None
        )
        repository = ci_changes.Repository(
            root=self.root, base_files=reading, jobs=self.jobs
        )
        return {job for job, reason in repository.select(list(paths)).items() if reason}


class Patterns(Fixture):
    def test_a_file_outside_every_job_selects_none(self):
        self.assertEqual(self.select("README.md"), set())

    def test_a_directory_pattern_matches_everything_under_it(self):
        self.assertEqual(self.select("docs/guide/deep/page.md"), {"docs"})
        self.assertEqual(self.select("docsite/page.md"), set())

    def test_a_change_to_the_selector_selects_every_job(self):
        self.assertEqual(self.select("scripts/ci-changes.py"), {"scale", "docs"})


class Crates(Fixture):
    def test_a_crate_and_its_path_dependencies_select_the_job(self):
        for crate in ("derive", "model", "core"):
            self.assertEqual(
                self.select(f"crates/{crate}/src/lib.rs"), {"scale"}, crate
            )

    def test_only_the_named_crate_brings_its_dev_dependencies(self):
        self.assertEqual(self.select("crates/bench/src/lib.rs"), {"scale"})
        # bench's own dev-dependency is not built for derive's example.
        self.assertEqual(self.select("crates/cli/src/main.rs"), set())

    def test_the_lockfile_and_toolchain_select_every_crate_job(self):
        self.assertEqual(self.select("Cargo.lock"), {"scale"})
        self.assertEqual(self.select("rust-toolchain.toml"), {"scale"})

    def test_an_unknown_crate_is_an_error(self):
        self.jobs["scale"] = [ci_changes.Crates("missing")]
        with self.assertRaises(SystemExit):
            self.select("README.md")


class Includes(Fixture):
    def test_an_example_brings_the_packages_it_includes_transitively(self):
        self.assertEqual(self.select("packages/second/rule.yaml"), {"docs"})
        self.assertEqual(self.select("packages/unused/rule.yaml"), set())


class LocalActions(Fixture):
    def test_a_job_runs_when_an_action_it_uses_changes_directly_or_through_another(
        self,
    ):
        self.assertEqual(self.select(".github/actions/outer/action.yml"), {"scale"})
        self.assertEqual(self.select(".github/actions/inner/action.yml"), {"scale"})


class Workflow(Fixture):
    def test_an_edited_job_block_selects_that_job(self):
        self.base[".github/workflows/ci.yml"] = CI.replace(
            "mise run check:docs", "mise run check:docs --all"
        )
        self.assertEqual(self.select(".github/workflows/ci.yml"), {"docs"})

    def test_an_edit_to_an_always_run_job_selects_no_gated_job(self):
        self.base[".github/workflows/ci.yml"] = CI.replace(
            "mise run test:rust", "cargo test"
        )
        self.assertEqual(self.select(".github/workflows/ci.yml"), set())

    def test_the_header_a_control_job_or_a_new_job_selects_every_job(self):
        for before in (
            CI.replace("pull_request: {}", "push: {}"),
            CI.replace("runs-on: ubuntu-latest", "runs-on: ubuntu-24.04"),
            CI.replace("needs: [changes, rust, scale, docs]", "needs: [changes]"),
            CI.replace("  docs:\n    steps:\n      - run: mise run check:docs\n", ""),
        ):
            self.base[".github/workflows/ci.yml"] = before
            self.assertEqual(self.select(".github/workflows/ci.yml"), {"scale", "docs"})

    def test_without_a_base_a_workflow_change_selects_every_job(self):
        self.assertEqual(
            self.select(".github/workflows/ci.yml", base=False), {"scale", "docs"}
        )


class Tasks(Fixture):
    def test_a_changed_task_selects_the_jobs_that_run_it(self):
        self.base["mise.toml"] = MISE.replace('run = "vale docs"', 'run = "vale ."')
        self.assertEqual(self.select("mise.toml"), {"docs"})

    def test_a_task_run_by_a_local_action_or_as_a_dependency_counts(self):
        self.base["mise.toml"] = MISE.replace(
            "cargo build -p derive", "cargo build --locked -p derive"
        )
        self.assertEqual(self.select("mise.toml"), {"scale"})

    def test_a_task_no_gated_job_runs_selects_none(self):
        self.base["mise.toml"] = MISE.replace(
            'run = "cargo test"', 'run = "cargo nextest run"'
        )
        self.assertEqual(self.select("mise.toml"), set())

    def test_a_new_task_selects_none_until_a_job_runs_it(self):
        self.base["mise.toml"] = MISE.replace(
            '[tasks."test:rust"]\nrun = "cargo test"\n', ""
        )
        self.assertEqual(self.select("mise.toml"), set())

    def test_a_change_outside_the_tasks_selects_every_job(self):
        self.base["mise.toml"] = MISE.replace('python = "3.13"', 'python = "3.12"')
        self.assertEqual(self.select("mise.toml"), {"scale", "docs"})


REHEARSAL = """\
name: rehearsal
on:
  pull_request:
    paths:
      - image/**
      - mise.toml
  workflow_call:
jobs:
  build:
    steps:
      - uses: ./.github/actions/outer
      - run: mise run check:docs
"""


class OtherWorkflow(Fixture):
    """--workflow: a workflow started by its pull_request paths reads mise.toml task by task."""

    def run_for(self, *paths):
        path = ".github/workflows/rehearsal.yml"
        (self.root / path).write_text(REHEARSAL)
        repository = ci_changes.Repository(
            root=self.root,
            base_files=lambda p: self.base.get(p, (self.root / p).read_text()),
            jobs=self.jobs,
        )
        return repository.select_workflow(list(paths), path)

    def test_a_listed_path_runs_it_and_an_unlisted_one_does_not(self):
        self.assertEqual(self.run_for("image/Dockerfile"), "image/Dockerfile")
        self.assertIsNone(self.run_for("crates/derive/src/lib.rs"))

    def test_a_task_it_does_not_run_does_not_run_it(self):
        self.base["mise.toml"] = MISE.replace(
            'run = "cargo test"', 'run = "cargo nextest run"'
        )
        self.assertIsNone(self.run_for("mise.toml"))

    def test_a_task_it_runs_directly_or_through_an_action_runs_it(self):
        self.base["mise.toml"] = MISE.replace('run = "vale docs"', 'run = "vale ."')
        self.assertIsNotNone(self.run_for("mise.toml"))
        self.base["mise.toml"] = MISE.replace(
            "cargo build -p derive", "cargo build --locked -p derive"
        )
        self.assertIsNotNone(self.run_for("mise.toml"))

    def test_a_change_outside_the_tasks_runs_it(self):
        self.base["mise.toml"] = MISE.replace('python = "3.13"', 'python = "3.12"')
        self.assertIsNotNone(self.run_for("mise.toml"))

    def test_a_workflow_without_paths_is_an_error(self):
        with self.assertRaises(SystemExit):
            ci_changes.trigger_paths("on:\n  pull_request:\njobs: {}\n")


class AssessmentRoutes(Fixture):
    def test_the_ui_job_runs_for_the_routes_it_records_evidence_for(self):
        self.jobs["ui"] = ["npm/**"]
        self.assertEqual(self.select("docs/design/audit.md"), {"ui", "docs"})


class ThisRepository(unittest.TestCase):
    """The real ci.yml and JOBS agree, and everyday changes select what they should."""

    @classmethod
    def setUpClass(cls):
        cls.ci = (ROOT / ".github/workflows/ci.yml").read_text()
        _, cls.blocks = ci_changes.job_blocks(cls.ci)

    def select(self, *paths):
        repository = ci_changes.Repository(
            base_files=lambda path: (ROOT / path).read_text()
        )
        return {job for job, reason in repository.select(list(paths)).items() if reason}

    def test_job_classification_gating_and_merge_readiness_agree(self):
        known = set(ci_changes.JOBS) | ci_changes.ALWAYS | ci_changes.CONTROL_JOBS
        self.assertEqual(
            set(self.blocks) - known, set(), "classify the new job in ci-changes.py"
        )
        self.assertEqual(
            known - set(self.blocks), set(), "remove the job ci.yml no longer has"
        )

        block = self.blocks["merge-readiness"]
        self.assertIn("- changes\n", block)
        self.assertIn('.changes.result == "success"', block)

        changes = self.blocks["changes"]
        for job in ci_changes.JOBS:
            block = self.blocks[job]
            self.assertIn("    needs: changes\n", block, job)
            self.assertIn(
                f"    if: ${{{{ needs.changes.outputs.{job} != 'false' }}}}\n",
                block,
                job,
            )
            self.assertIn(
                f"      {job}: ${{{{ steps.select.outputs.{job} }}}}", changes, job
            )

    def test_the_merge_queue_runs_what_a_pull_request_runs(self):
        self.assertIn("  merge_group: {types: [checks_requested], branches: [main]}\n", self.ci)
        base = "github.event.pull_request.base.sha"
        both = base + " || github.event.merge_group.base_sha }}"
        self.assertEqual(self.ci.count(base), self.ci.count(both), "a step has no base in the queue")
        # A step that compares with a base must not be skipped in the queue.
        for job, block in self.blocks.items():
            for step in block.split("\n      - ")[1:]:
                if base in step or "HEAD^1" in step.partition("run:")[2] and "\n        if:" in step:
                    said = " ".join(step.split())  # The YAML formatter wraps long conditions.
                    self.assertIn("github.event_name == 'merge_group'", said, f"{job}: {step[:60]}")

    def test_always_run_jobs_do_not_wait_for_the_selection(self):
        for job in ci_changes.ALWAYS:
            self.assertNotIn("needs.changes", self.blocks[job], job)

    def test_a_skipped_required_job_blocks_but_an_unaffected_job_can_skip(self):
        gate = yaml.safe_load(self.ci)["jobs"]["merge-readiness"]["steps"][-1]["run"]
        selected = {"acceptance": "false"}
        jobs = {"changes": {"result": "success", "outputs": selected},
                "acceptance": {"result": "skipped"}, "rust-workspace": {"result": "success"},
                "observation-shadow": {"result": "skipped"}, "npm-candidate": {"result": "skipped"}}

        def ready():
            result = subprocess.run(["bash", "-c", gate], env={"RESULTS": json.dumps(jobs)},
                                    capture_output=True, text=True)
            self.assertIn(result.returncode, (0, 1), result.stderr)
            return result.returncode == 0

        self.assertTrue(ready())
        selected["acceptance"] = "true"
        self.assertFalse(ready())
        selected.clear()
        self.assertFalse(ready())
        jobs["acceptance"]["result"] = "success"
        jobs["rust-workspace"]["result"] = "skipped"
        self.assertFalse(ready())

    def test_acceptance_tasks_run_once_and_both_jobs_gate_merge(self):
        jobs = yaml.safe_load(self.ci)["jobs"]
        suites = {
            "acceptance": "m5 observations m2 m3 dx m4 sign-in docs",
            "acceptance-examples": "argocd kubernetes tool-panels singer backstage port ui-bundles self-pages "
                                   "create-service backstage-templates service-catalog",
        }
        for key, tasks in suites.items():
            job = jobs[key]
            self.assertIn(key, jobs["merge-readiness"]["needs"])
            self.assertEqual(job["needs"], "changes")
            self.assertFalse(job.get("continue-on-error"))
            expected = ["acceptance:" + task for task in tasks.split()]
            if key == "acceptance-examples":
                expected.extend(["test:jira-answers", "test:package-registries"])
            actual = []
            for step in job["steps"]:
                self.assertFalse(step.get("continue-on-error") or step.get("if"))
                actual.extend(re.findall(r"mise run ((?:acceptance|test):[\w-]+)", step.get("run", "")))
            self.assertCountEqual(actual, expected)

    def test_only_main_waits_for_a_mac(self):
        runner = yaml.safe_load(self.ci)["jobs"]["embedded-ui-portability"]["strategy"]["matrix"]["runner"]
        lists = re.fullmatch(
            r"\$\{\{ fromJSON\(github\.event_name == 'push' && '(.+)' \|\| '(.+)'\) \}\}", runner)
        self.assertEqual(json.loads(lists[1]), ["windows-2025", "macos-15-intel", "macos-15"])
        self.assertEqual(json.loads(lists[2]), ["windows-2025"])

    def test_deployment_defaults_is_covered_by_the_two_producers(self):
        contracts = yaml.safe_load((ROOT / ".seikika/testing/contracts.yaml").read_text())
        contract = next(c for c in contracts if c["id"] == "product-security-deployment-defaults")
        self.assertEqual(contract["ci"], ".github/workflows/ci.yml")
        self.assertEqual(contract["ciCommands"], {
            "rust-workspace": ["mise run test:rust", "mise run test:rust:receipts"],
            "rust-rehearsals": ["mise run check:security"],
        })
        self.assertTrue(any(t.endswith(".rs") for t in contract["tests"]))
        self.assertEqual([t for t in contract["tests"] if not t.endswith(".rs")],
                         ["scripts/security-smoke.py"])

    def test_failed_receipt_check_cannot_emit_deployment_evidence(self):
        job = yaml.safe_load(self.ci)["jobs"]["rust-workspace"]
        step = next(s for s in job["steps"] if s.get("id") == "cases")
        self.assertEqual(step["shell"], "bash")
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "output"
            output.touch()
            env = {"RUNNER_TEMP": directory, "SEIKIKA_TEST_RECEIPTS": directory + "/receipts",
                   "PATH": os.environ["PATH"], "GITHUB_OUTPUT": str(output),
                   "GITHUB_SHA": "abc", "GITHUB_RUN_ID": "91", "GITHUB_RUN_ATTEMPT": "2"}
            for failed in ("test:rust", "test:rust:receipts", ""):
                stub = 'mise() { [[ "$2" != "' + failed + '" ]]; }\n'
                rc = subprocess.run(["bash", "-ec", stub + step["run"]], env=env).returncode
                self.assertEqual(rc == 0, not failed)
                self.assertEqual(output.read_text(), "" if failed else "deployment=abc/91/2\n")

    def test_deployment_defaults_requires_both_results_from_this_attempt(self):
        workflow = yaml.safe_load(self.ci)["jobs"]
        summary = workflow["merge-readiness"]["steps"][0]["run"]
        current = "abc/91/2"
        rust = {"result": "success", "outputs": {"deployment": current}}
        smoke = {"result": "success", "outputs": {}}
        jobs = {"rust-workspace": rust, "rust-rehearsals": smoke}

        def expect(outcome):
            with tempfile.TemporaryDirectory() as directory:
                path = Path(directory) / "summary"
                env = {"RESULTS": json.dumps(jobs), "GITHUB_STEP_SUMMARY": str(path),
                       "GITHUB_SHA": "abc", "GITHUB_RUN_ID": "91", "GITHUB_RUN_ATTEMPT": "2"}
                subprocess.run(["bash", "-ec", summary], env=env, check=True)
                self.assertIn(f"{outcome} for {current}", path.read_text())

        expect("unknown")
        smoke["outputs"]["deployment"] = current
        expect("verified")
        for mismatch in ("def/91/2", "abc/92/2", "abc/91/1"):
            rust["outputs"]["deployment"] = mismatch
            expect("unknown")
        rust["outputs"]["deployment"] = current
        smoke["result"] = "skipped"
        expect("unknown")
        smoke["result"] = "failure"
        expect("job failed")

    def test_merge_readiness_waits_for_every_check(self):
        # The sole downstream job is a main-only response to an already failed gate.
        dispatch = yaml.safe_load(self.ci)["jobs"]["inspect-capacity"]
        self.assertIn("merge-readiness", dispatch["needs"])
        self.assertEqual(
            " ".join(dispatch["if"].split()),
            "always() && github.repository == 'seikika/seikika' && "
            "github.event_name == 'push' && github.ref == 'refs/heads/main' && "
            "needs.merge-readiness.result == 'failure' && "
            "needs.embedded-ui-portability.result != 'success'",
        )
        self.assertEqual(dispatch["permissions"], {"actions": "write"})
        self.assertEqual(len(dispatch["steps"]), 1)
        step = dispatch["steps"][0]
        self.assertEqual(set(step), {"name", "env", "run"})
        self.assertEqual(step["env"], {"GH_TOKEN": "${{ github.token }}"})
        self.assertEqual(
            step["run"].strip(),
            'gh workflow run release-recovery.yml --repo "$GITHUB_REPOSITORY" '
            '--ref main -f run_id="$GITHUB_RUN_ID"',
        )
        block = self.blocks["merge-readiness"]
        needs = set(re.findall(r"^      - ([\w-]+)$", block, re.M))
        self.assertEqual(
            set(self.blocks) - {"merge-readiness", "inspect-capacity"} - needs,
            set(),
            "a job merge-readiness does not wait for can fail without blocking a merge",
        )

    def test_a_docs_page_selects_no_gated_job(self):
        self.assertEqual(self.select("docs/research-log/2026-12-06-example.md"), set())

    def test_the_derive_crate_selects_the_scale_gate_and_a_connector_does_not(self):
        self.assertIn("scale-gate", self.select("crates/seikika-derive/src/lib.rs"))
        self.assertNotIn(
            "scale-gate", self.select("crates/seikika-connector-singer/src/main.rs")
        )

    def test_a_crate_the_cli_builds_selects_the_release_build_and_a_connector_does_not(self):
        for path in (
            "crates/seikika-api/src/lib.rs", "Cargo.lock", "npm/ui/src/app.css",
            "scripts/check-cli-size.sh", "CHANGELOG.md",
            "examples/sql-standards/production.yaml", "examples/sql-standards/deployments.json",
            "examples/sql-standards/governance.yaml", "crates/seikika-org/src/lib.rs",
        ):
            self.assertIn("release-build", self.select(path), path)
        self.assertNotIn(
            "release-build", self.select("crates/seikika-connector-singer/src/main.rs")
        )

    def test_the_site_runs_the_ui_checks_but_not_the_windows_and_macos_builds(self):
        selected = self.select("npm/site/src/content/docs/index.md")
        self.assertIn("ui", selected)
        self.assertNotIn("embedded-ui-portability", selected)

    def test_independent_installs_run_on_manifest_and_lock_edits(self):
        for directory in (
            "examples/catalog-ui-extensions",
            "examples/catalog-ui-extensions/performance",
            "examples/cloudflare-containers",
            "experiments/federation-load/browser-tools",
            "openclausespec/independent",
            "scripts/github-emulate",
            "scripts/playwright-ci",
        ):
            for name in ("package.json", "package-lock.json"):
                path = f"{directory}/{name}"
                with self.subTest(path=path):
                    self.assertIn("ui", self.select(path))

    def test_connector_manifest_runs_the_ui_package_checks(self):
        self.assertIn("ui", self.select("extensions/connectors/node/package.json"))
        for path in ("eslint.config.mjs", "eslint-suppressions.json"):
            self.assertIn("ui", self.select(path), path)

    def test_the_embedded_ui_action_runs_on_windows_and_macos(self):
        self.assertIn(
            "embedded-ui-portability",
            self.select(".github/actions/build-embedded-ui/action.yml"),
        )

    def test_sql_observation_rehearsal_runs_postgres(self):
        self.assertIn("acceptance", self.select("experiments/evidence-contract/operation.py"))

    def test_a_package_an_acceptance_example_includes_runs_the_acceptance_job(self):
        selected = self.select("packages/service-catalog/README.md")
        self.assertTrue({"acceptance", "acceptance-examples"} <= set(selected))

    def test_port_package_surface_and_oracle_changes_run_acceptance(self):
        for path in [
            "packages/port/fragments/standards.yaml",
            "crates/seikika-surface-port/tests/catalog.rs",
            "examples/port-federation/oracle.py",
        ]:
            with self.subTest(path=path):
                self.assertIn("acceptance", self.select(path))

    def test_the_image_rehearsal_reads_mise_toml_task_by_task(self):
        workflow = ".github/workflows/image-rehearsal.yml"
        text = (ROOT / workflow).read_text()
        self.assertIn("      - mise.toml\n", text)
        self.assertIn(  # yamark may fold the step's run line
            f"mise run check:workflow-changes {workflow} HEAD^1", " ".join(text.split())
        )
        self.assertIn("    if: ${{ needs.changes.outputs.run != 'false' }}\n", text)
        mise = (ROOT / "mise.toml").read_text()
        repository = ci_changes.Repository(
            base_files=lambda path: (
                mise + '\n[tasks."example:unused"]\nrun = "true"\n'
                if path == "mise.toml"
                else (ROOT / path).read_text()
            )
        )
        self.assertIsNone(repository.select_workflow(["mise.toml"], workflow))
        stage = 'run = "scripts/stage-image-archives.sh'
        self.assertIn(stage, mise)
        repository = ci_changes.Repository(
            base_files=lambda path: (
                mise.replace(stage, 'run = "bash scripts/stage-image-archives.sh')
                if path == "mise.toml"
                else (ROOT / path).read_text()
            )
        )
        self.assertIsNotNone(repository.select_workflow(["mise.toml"], workflow))

    def test_a_base_mise_toml_that_does_not_parse_runs_every_job(self):
        workflow = ".github/workflows/image-rehearsal.yml"
        mise = (ROOT / "mise.toml").read_text()
        duplicate = '\n[tasks."example:twice"]\nrun = "true"\n'
        repository = ci_changes.Repository(
            base_files=lambda path: (
                mise + duplicate * 2
                if path == "mise.toml"
                else (ROOT / path).read_text()
            )
        )
        self.assertIsNotNone(repository.select_workflow(["mise.toml"], workflow))
        jobs, reason = repository.mise_changes(["a", "b"], {})
        self.assertEqual(
            (jobs, reason), ({"a", "b"}, "mise.toml (the base does not parse)")
        )

    def test_the_command_line_prints_github_output_lines(self):
        import contextlib
        import io

        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            self.assertEqual(ci_changes.main(["--all"]), 0)
        lines = out.getvalue().splitlines()
        self.assertEqual(len(lines), len(ci_changes.JOBS))
        self.assertTrue(
            all(re.fullmatch(r"[a-z-]+=true", line) for line in lines), lines
        )


if __name__ == "__main__":
    unittest.main()
