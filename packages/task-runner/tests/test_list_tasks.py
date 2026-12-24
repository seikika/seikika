#!/usr/bin/env python3
"""Unit tests for list-tasks.py's command classification. The end-to-end records are checked
by `seikika test packages/task-runner/tests` against fixtures from the real runners."""

import importlib.util
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest import mock

HERE = Path(__file__).resolve().parent
SPEC = importlib.util.spec_from_file_location("list_tasks", HERE.parent / "list-tasks.py")
lt = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(lt)


class ShellSyntax(unittest.TestCase):
    def test_one_command_is_portable(self):
        self.assertEqual(lt.shell_syntax("cargo test --locked"), [])
        self.assertEqual(lt.portable(["python3 scripts/check.py --write"]), "portable")

    def test_templates_are_not_shell_syntax(self):
        self.assertEqual(lt.shell_syntax("seikika test {{usage.tests}}"), [])
        self.assertEqual(lt.shell_syntax("seikika validate .seikika {{.CLI_ARGS}}"), [])

    def test_constructs_cmd_does_not_read(self):
        self.assertEqual(lt.shell_syntax("echo $(date) $HOME"), ["command-substitution", "variable"])
        self.assertEqual(lt.shell_syntax("FOO=1 cargo test"), ["env-prefix"])
        self.assertEqual(lt.shell_syntax("shfmt -d tests/*.bats"), ["glob"])
        self.assertEqual(lt.shell_syntax("cd a; make"), ["semicolon"])

    def test_scripts_need_a_posix_shell(self):
        self.assertEqual(lt.portable(["scripts/m5-acceptance.sh"]), "needs-sh")
        self.assertEqual(lt.portable(["bash scripts/x.sh"]), "needs-sh")
        self.assertEqual(lt.portable(["pnpm build"], shell_ok=False), "needs-sh")

    def test_segments_split_compound_commands(self):
        self.assertEqual(lt.segments("a && b || c; d | e"), ["a", "b", "c", "d", "e"])

    def test_template_filters_are_not_pipes(self):
        body = "seikika test {{usage.portal | quote}} && seikika validate {{usage.portal | quote}}"
        self.assertEqual(lt.segments(body), ["seikika test {{usage.portal | quote}}",
                                             "seikika validate {{usage.portal | quote}}"])
        record = lt.task_record("mise", "t", description="x", hidden=False, depends=[],
                                commands=[body], windows="portable", command="c")
        self.assertEqual(record["data"]["programs"], ["seikika"])

    def test_positional_arguments(self):
        record = lt.task_record("mise", "greet", description="x", hidden=False, depends=[],
                                commands=["echo $1"], windows="portable", command="c")
        self.assertTrue(record["data"]["rawArgs"])


class Stages(unittest.TestCase):
    def test_stage_tags(self):
        self.assertEqual(lt.stages_of(["seikika:operator:validate", "ci", "seikika:x"]), ["operator:validate"])

    def test_seikika_subcommand_must_serve_the_stage(self):
        self.assertFalse(lt.stage_mismatch(["operator:monitor"], "report"))
        self.assertTrue(lt.stage_mismatch(["operator:monitor"], "test"))
        self.assertFalse(lt.stage_mismatch(["maintainer:test"], "test"))
        self.assertFalse(lt.stage_mismatch(["operator:validate"], ""))

    def test_seikika_call(self):
        self.assertEqual(lt.seikika_call(["target/debug/seikika report .seikika"]), "report")
        self.assertEqual(lt.seikika_call(["pnpm --silent verify:package {{usage.slug}}"]), "")


class CiCommands(unittest.TestCase):
    def test_checks(self):
        for line in ("cargo test --locked", "pnpm check:ui", "python3 scripts/decision-id.py --self-test",
                     "target/debug/seikika validate .seikika", "node --test a.test.mjs",
                     "bats tests/shell", "scripts/m5-acceptance.sh", "npm --prefix x test",
                     "pnpm --filter seikika-release-tools check"):
            self.assertTrue(lt.is_check(line), line)

    def test_setup_and_task_calls(self):
        for line in ("mise run check", "pnpm install --frozen-lockfile", "cargo build --locked",
                     "python3 -m pip install -r r.txt", "corepack enable pnpm", "rustup show",
                     "scripts/ci-tools.sh dir openfga", "seikika tools install .seikika --via pip",
                     "python3 -c 'print(1)'", "echo ok"):
            self.assertFalse(lt.is_check(line), line)

    def test_shell_keywords_and_assignments(self):
        self.assertEqual(lt._strip_keywords("if ! cargo test; then"), "cargo test; then")
        self.assertEqual(lt._strip_keywords("PATH=x SEIKIKA=y python3 a.py"), "python3 a.py")
        self.assertEqual(lt._strip_keywords("done"), "")
        self.assertEqual(lt._strip_keywords("export A=1"), "")
        self.assertEqual(lt._strip_keywords("for t in a b"), "")


class PullRequestScope(unittest.TestCase):
    """ci_commands keeps only the commands a pull request runs in this checkout."""

    def scan(self, files):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name, text in files.items():
                (root / name).parent.mkdir(parents=True, exist_ok=True)
                (root / name).write_text(text)
            return [(where.split("/")[-1], line) for where, line in lt.ci_commands(root)]

    def test_post_merge_workflows_are_not_pull_request_checks(self):
        found = self.scan({
            ".github/workflows/after.yml": "on: {pull_request: {types: [closed]}}\n"
                                           "jobs: {a: {steps: [{run: python3 a.py}]}}\n",
            ".github/workflows/ci.yml": "on: {pull_request: {types: [opened, closed]}}\n"
                                        "jobs: {b: {steps: [{run: python3 b.py}]}}\n",
        })
        self.assertEqual(found, [("ci.yml#b", "python3 b.py")])

    def test_jobs_and_steps_gated_to_another_event(self):
        found = self.scan({".github/workflows/ci.yml": """on: [pull_request, workflow_dispatch]
jobs:
  recover:
    if: github.event_name == 'workflow_dispatch' && inputs.run != ''
    steps: [{run: node recover.ts}]
  either:
    if: github.event_name == 'schedule' || github.event_name == 'pull_request'
    steps:
      - {run: node either.ts}
      - {if: "github.event_name != 'pull_request'", run: node main-only.ts}
      - {if: "github.event_name == 'pull_request'", run: node pr-only.ts}
      - {if: "inputs.release-sha != ''", run: node recovered.ts}
"""})
        self.assertEqual(found, [("ci.yml#either", "node either.ts"), ("ci.yml#either", "node pr-only.ts")])

    def test_consumer_directories_and_second_checkouts(self):
        found = self.scan({".github/workflows/ci.yml": """on: pull_request
jobs:
  pilot:
    defaults: {run: {working-directory: sub}}
    steps:
      - {uses: actions/checkout@v7, with: {path: ./harness/}}
      - {working-directory: "${{ runner.temp }}/pilot", run: seikika test .seikika}
      - {working-directory: "${{ github.workspace }}/sub", run: seikika validate x}
      - {run: "python harness/scripts/smoke.py install\\npython3 scripts/own.py"}
"""})
        self.assertEqual(found, [("ci.yml#pilot", "seikika validate x"), ("ci.yml#pilot", "python3 scripts/own.py")])

    def test_lines_inside_a_quoted_argument(self):
        script = ("docker run image sh -ec '\n  seikika connector drive -- x\n  echo \"done\"\n' | jq .\n"
                  "echo \"it's\" # it's\nnode after.mjs\n")
        self.assertEqual(lt._command_lines(script),
                         ["docker run image sh -ec '", "echo \"it's\" # it's", "node after.mjs"])

    def test_heredocs_ansi_quotes_and_unclosed_quotes(self):
        self.assertEqual(lt._command_lines("cat <<EOF\ndon't stop\nEOF\nmise run x"),
                         ["cat <<EOF", "mise run x"])
        self.assertEqual(lt._command_lines("x=$'a\\'b'\nnode a.mjs"), ["x=$'a\\'b'", "node a.mjs"])
        self.assertEqual(lt._command_lines("echo don't\nnode a.mjs"), ["echo don't", "node a.mjs"])
        self.assertEqual(lt._command_lines("jq . <<< x\nnode a.mjs"), ["jq . <<< x", "node a.mjs"])

    def test_heredoc_markers_in_quotes_and_arithmetic_are_not_heredocs(self):
        output = ('echo "paths<<EOF" >> "$GITHUB_OUTPUT"\nls dist >> "$GITHUB_OUTPUT"\n'
                  'echo EOF >> "$GITHUB_OUTPUT"\nnode check.mjs')
        self.assertEqual(lt._command_lines(output)[-1], "node check.mjs")
        self.assertEqual(lt._command_lines("echo $((1<<x))\nnode a.mjs"), ["echo $((1<<x))", "node a.mjs"])
        self.assertEqual(lt._command_lines("cat <<'EOF'\nit's\nEOF\nnode a.mjs"), ["cat <<'EOF'", "node a.mjs"])
        self.assertEqual(lt._command_lines("cat <<EOF\nno end\nnode a.mjs"),
                         ["cat <<EOF", "no end", "node a.mjs"])

    def test_composite_actions_count_where_pull_requests_use_them(self):
        action = "runs: {using: composite, steps: [{shell: bash, run: node %s.ts}]}\n"
        found = self.scan({
            ".github/workflows/ci.yml": "on: pull_request\njobs: {a: {steps: [{uses: ./.github/actions/used}]}}\n",
            ".github/workflows/publish.yml": "on: push\njobs: {a: {steps: [{uses: ./.github/actions/release}]}}\n",
            ".github/actions/used/action.yml": action % "used",
            ".github/actions/release/action.yml": action % "release",
        })
        self.assertEqual(found, [("action.yml#action", "node used.ts")])


class TaskReferences(unittest.TestCase):
    def test_refs(self):
        self.assertEqual(lt.task_refs("run `mise run check` and mise run -f seikika:report -- --ci", "mise"),
                         ["check", "seikika:report"])
        self.assertEqual(lt.task_refs("just fmt\ncd x; just mod::lint", "just"), ["fmt", "mod::lint"])
        self.assertEqual(lt.task_refs("task -x build:ui", "task"), ["build:ui"])

    def test_prose_is_not_a_task_call(self):
        doc = ("Each task runs in order. It is just a wrapper; just run the tests.\n"
               "Run `just fmt` and `task -x build:ui`, or:\n\n```sh\njust lint && task test\n```\n")
        commands = "\n".join(lt.command_spans(doc))
        self.assertEqual(lt.task_refs(commands, "just"), ["fmt", "lint"])
        self.assertEqual(lt.task_refs(commands, "task"), ["build:ui", "test"])
        self.assertEqual(lt.task_refs("use mise and mise run check", "mise"), ["check"])

    def test_shorthand_only_for_task_names(self):
        self.assertEqual(lt.mise_shorthands("mise check, mise run check, mise install", {"check", "install"}),
                         ["check"])

    def test_npm_calls(self):
        scripts = {"build": "", "check": "", "check:ui": ""}
        self.assertEqual(lt._npm_calls("pnpm check:ui && npm run build && pnpm --filter x check", scripts),
                         ["check:ui", "build"])


class Collect(unittest.TestCase):
    def test_npm_only_repository(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            subprocess.run(["git", "init", "-q"], cwd=root, check=True)
            (root / "package.json").write_text(json.dumps({
                "packageManager": "pnpm@11.25.0",
                "scripts": {"test": "node --test", "lint": "eslint src/*.js"},
            }))
            records = lt.collect(root, ["maintainer:test"])
        runner = records[-1]["data"]
        self.assertEqual(runner["runner"], "npm")
        self.assertTrue(runner["primary"])
        self.assertEqual(runner["stagesWithoutTask"], ["maintainer:test"])
        windows = {r["data"]["name"]: r["data"]["windows"] for r in records if r["kind"] == "task"}
        self.assertEqual(windows, {"test": "portable", "lint": "needs-sh"})

    def test_mise_monorepo(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            config = root / "mise.toml"
            config.write_text('monorepo_root = true\n[monorepo]\nconfig_roots = ["app"]\n')
            child = root / "app/mise.toml"
            child.parent.mkdir()
            child.write_text('[tasks.test]\nconfirm = "Test?"\n')
            listing = [
                {"source": str(config), "name": "//:ci", "run": [{"task": "//app:test"}]},
                {"source": str(config), "name": "//:test"},
                {"source": str(child), "name": "//app:build"},
                {"source": str(child), "name": "//app:test", "depends": ["build", "//:test"]},
            ]
            with mock.patch.object(lt, "run", side_effect=[(0, json.dumps(listing)), (0, "{}")]) as run:
                records, info = lt.mise_tasks(root)
            self.assertIn("--all", run.call_args_list[0].args[0])
            root_task, app = records[0]["data"], records[-1]["data"]
            self.assertEqual((root_task["name"], root_task["depends"]), ("ci", ["//app:test"]))
            self.assertEqual(app["nameParts"], ["app", "test"])
            self.assertEqual(app["depends"], ["//app:build", "test"])
            self.assertTrue(app["confirm"])
            runner = lt.runner_record(root, "mise", info, records, primary=True, stages=[], ci=[],
                                      docs="`mise run app:test` and `mise run //:test`", primary_tasks=[])
            self.assertEqual(runner["data"]["danglingTaskRefs"], [])

    def test_mise_listing_and_toml_gaps(self):
        listing = [{
            "name": "serve", "description": "Serve", "hide": False, "depends": [], "depends_post": [],
            "run": ["scripts/serve.sh"], "sources": [], "outputs": {"auto": True}, "tags": [],
            "usage": "", "file": None, "global": False, "cache": {}, "secrets": [], "daemons": [],
        }]
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            config = root / "mise.toml"
            config.write_text('min_version = "2026.11.14"\n[tasks.serve]\nrun = "scripts/serve.sh"\n'
                              'run_windows = "pwsh scripts/serve.ps1"\nconfirm = "Serve?"\n')
            listing[0]["source"] = str(config)
            outputs = {"ls": (0, json.dumps(listing)), "validate": (0, json.dumps({"issues": []}))}
            with mock.patch.object(lt, "run", side_effect=lambda argv, cwd, ok=(0,): outputs[argv[2]]):
                records, runner = lt.mise_tasks(root)
        data = records[0]["data"]
        self.assertEqual((data["windows"], data["confirm"], data["outputs"]), ("variant", True, []))
        self.assertEqual((runner["minVersion"], runner["validateErrors"]), ("2026.11.14", 0))


if __name__ == "__main__":
    unittest.main()
