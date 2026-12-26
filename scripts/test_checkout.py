"""Compare checkout inspection with a frozen stdio trace or a previous release binary."""

import argparse
import json
import os
from pathlib import Path
import subprocess
import shutil
import tempfile
import unittest

import yaml

GOLDEN = Path(__file__).resolve().parents[1] / "tests/checkout.json"
FILES = {
    "Cargo.toml": '[package]\nname="demo"\nversion="1.0.0"\nedition="2021"\n[dependencies]\nserde="1"\n',
    "src/lib.rs": "//! Test.\npub fn answer() -> usize { 42 }\n",
    "README.md": "# Demo\nSee [guide](missing.md).\n",
    "ignore.md": "# Ignore",
    "services.json": '[{"id":"web","path":"src/lib.rs"}]',
    "package.json": '{"name":"demo","dependencies":{"react":"*","expo":"^53.0.0"}}',
    "app.json": '{"expo":{"name":"Demo"}}',
    ".storybook/main.ts": "export default {};",
    ".github/workflows/test.yml": "on: push\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n",
    "results.ts": "exports[`size`] = {\n  value: `1234`\n};\n",
}
CONFIG = {
    "repo": True,
    "dependencies": True,
    "docs": ["*.md"],
    "exclude": ["ignore.md"],
    "files": ["src/*.rs"],
    "counts": {"functions": "fn "},
    "captures": {"names": "fn (\\w+)"},
    "packages": ["package.json"],
    "jsWorkspace": True,
    "expoApps": ["app.json"],
    "storybooks": [".storybook/main.ts"],
    "workflows": [".github/workflows/*.yml"],
    "betterer": ["results.ts"],
    "lastChange": False,
    "data": [{"kind": "service", "globs": ["services.json"], "paths": ["path"]}],
}


def trace(binary, root, config, commands):
    messages = [
        {"type": "welcome", "protocol": "v1", "seikika": "test", "features": []}
    ]
    for index, command in enumerate(commands):
        messages.append({"type": "command", "command_id": str(index), **command})
    run = subprocess.run(
        [binary],
        cwd=root,
        timeout=30,
        check=True,
        capture_output=True,
        text=True,
        env={
            **os.environ,
            "SEIKIKA_CONNECTOR_PROTOCOL": "v1",
            "SEIKIKA_CONNECTOR_CONFIG": json.dumps(config),
        },
        input="".join(json.dumps(message) + "\n" for message in messages),
    )
    rows = [json.loads(line) for line in run.stdout.splitlines()]
    for key in ("instance", "version"):
        del rows[0][key]
    assert sum(row["type"] == "complete" for row in rows) == len(commands), rows
    # Acks can arrive while the preceding command is still running. Preserve order within each command.
    return sorted(rows, key=lambda r: int(r.get("command_id", -1)))


def maintainer_parity(binary):
    """Every maintainer job must refresh exactly the subjects in its snapshot."""
    portal = yaml.safe_load((GOLDEN.parents[1] / ".seikika/seikika.yaml").read_text())
    cfg = next(c["config"] for c in portal["connectors"] if c["name"] == "maintainer")
    page = "npm/site/src/content/docs/page.md"
    subjects = {
        "skill": ("skills/demo/SKILL.md", "skills/demo"),
        "connector": (
            "crates/seikika-connector-demo/Cargo.toml",
            "crates/seikika-connector-demo",
        ),
        "agent-doc": ("client/AGENTS.md", None),
        "plugin": ("plugins/demo/plugin.json", "plugins/demo"),
        "standard-package": ("packages/demo/seikika-package.yaml", None),
        "json-schema": ("crates/seikika-model/schema/info.json", None),
        "example": ("examples/demo/nested/README.md", None),
        "site-page": (page, None),
        "doc-conventions": ("docs/guide.md", None),
    }
    refresh = []
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp)
        (root / ".seikika").mkdir()
        (root / ".seikika/STANDARD.md").write_text("# Generated", encoding="utf-8")
        (root / ".seikika/writing-scope.json").write_text(
            json.dumps({"guide": "docs/guide.md", "pages": {page: []}}),
            encoding="utf-8",
        )
        for kind, (path, directory) in subjects.items():
            file = root / path
            file.parent.mkdir(exist_ok=True, parents=True)
            file.write_text(
                "{}" if path.endswith(".json") else "# Demo", encoding="utf-8"
            )
            refresh.append(
                {
                    "command": "refresh",
                    "kind": kind,
                    "external_ids": [f"{kind}:{directory or path}"],
                }
            )
        commands = [{"command": "resync"}, *refresh]
        rows = trace(binary, root, cfg, commands)
        records = [r for r in rows if r["type"] == "record"]
        snapshot = {
            r["externalId"]: r["data"] for r in records if r["command_id"] == "0"
        }
        assert set(snapshot) == {cmd["external_ids"][0] for cmd in refresh}
        assert len(records) == 2 * len(subjects)
        for index, cmd in enumerate(refresh, 1):
            external = cmd["external_ids"][0]
            scoped = [r for r in records if r["command_id"] == str(index)]
            assert [(r["kind"], r["externalId"], r["data"]) for r in scoped] == [
                (cmd["kind"], external, snapshot[external])
            ]

        assert snapshot[f"site-page:{page}"]["writingApplicable"]
        for job in cfg["jobs"]:
            (kind,) = job["kinds"]
            job["jsonArg"].setdefault("exclude", []).append(subjects[kind][0])
        excluded = trace(binary, root, cfg, commands)
        assert not any(r["type"] == "record" for r in excluded)
        assert [r["externalId"] for r in excluded if r["type"] == "not_found"] == [
            cmd["external_ids"][0] for cmd in refresh
        ]
        for run in (rows, excluded):
            assert all(
                r["status"] == "succeeded" for r in run if r["type"] == "complete"
            )
            assert {r["kind"] for r in run if r["type"] == "snapshot_complete"} == {
                cmd["kind"] for cmd in refresh
            }


def package_parity(binary):
    """Run vendored packages away from this repository, including malformed YAML."""
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp)
        files = FILES | {
            "apps/mobile/app.json": "{}",
            "apps/mobile/package.json": FILES["package.json"],
            "apps/mobile/eas.json": '{"build":{"release":{}}}',
            "eas.json": "{}",
            "metro.config.js": "// no default",
            "src/button.stories.ts": "",
            ".storybook/preview.ts": "export const a11y = { test: 'error' };",
            ".github/workflows/broken.yml": "jobs: [",
            ".github/workflows/build.yaml": (
                "on: [pull_request_target]\npermissions: write-all\njobs:\n"
                "  build:\n    steps:\n"
                + "      - uses: actions/checkout@"
                + "a" * 40
                + " # v4.1.2\n"
                "      - run: pnpm install && pnpm build-storybook\n"
                "      - run: npx expo-doctor@1.2.3 || true\n"
            ),
        }
        for rel, text in files.items():
            path = root / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding="utf-8")
        packages = GOLDEN.parents[1] / "packages"
        env = os.environ.copy()
        env.pop("SEIKIKA_CONNECTORS_DIR", None)
        env["PATH"] = os.pathsep.join(
            d for d in os.get_exec_path() if Path(d).resolve() != binary.parent
        )

        def records(*argv, standalone=False):
            # Exercise an absolute CLI install without adding its bin directory to PATH.
            if standalone:
                child = {**env, "SEIKIKA_CONNECTORS_DIR": str(binary.parent)}
            else:
                child = env
            rows = subprocess.check_output(
                argv, cwd=root, env=child, text=True, timeout=30
            ).splitlines()
            return [
                {k: item[k] for k in ("kind", "externalId", "data")}
                for item in map(json.loads, rows)
            ]

        for name, mode, cfg in [
            (
                "pnpm-expo",
                "expo",
                {"jsWorkspace": True, "expoApps": ["apps/*/app.json"]},
            ),
            ("storybook", "storybook", {"storybooks": ["**/.storybook/main.*"]}),
            (
                "github-actions",
                "workflows",
                {"workflows": [".github/workflows/*.y*ml", "actions/*/action.y*ml"]},
            ),
        ]:
            folder = root / "vendor" / name
            shutil.copytree(packages / name, folder)
            expected = records(
                binary.with_name("seikika-facts"),
                "legacy-" + mode,
                "--json",
                json.dumps(cfg),
            )
            assert expected, name
            test = unittest.TestCase()
            test.assertEqual(
                expected, records("node", folder / "measure.mjs", standalone=True), name
            )
            source = "workflow-inventory" if name == "github-actions" else name
            test.assertEqual(
                expected,
                records(
                    binary.with_name("seikika"),
                    "connector",
                    "records",
                    "--portal",
                    folder / "tests",
                    "--name",
                    source,
                ),
                name,
            )


def capture(binary, native):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp) / "demo"
        for rel, body in FILES.items():
            path = root / rel
            path.parent.mkdir(exist_ok=True, parents=True)
            path.write_text(body, encoding="utf-8")
        config = CONFIG | ({"inspect": True} if native else {})
        full = trace(binary, root, config, [{"command": "resync"}])
        records = {r["kind"]: r["externalId"] for r in full if r["type"] == "record"}
        assert len(records) == 13, full[-2:]
        assert set(records) == set(full[0]["capabilities"]["resync"])
        if native:
            standalone = subprocess.run(
                [binary, "--inspect"],
                cwd=root,
                timeout=30,
                check=True,
                capture_output=True,
                text=True,
                input=json.dumps(CONFIG),
            )
            expected = [
                {k: v for k, v in row.items() if k != "command_id"}
                for row in full
                if row["type"] == "record"
            ]
            assert [
                json.loads(line) for line in standalone.stdout.splitlines()
            ] == expected
            mixed = subprocess.run(
                [binary],
                cwd=root,
                timeout=10,
                input="",
                capture_output=True,
                text=True,
                env={
                    **os.environ,
                    "SEIKIKA_CONNECTOR_PROTOCOL": "v1",
                    "SEIKIKA_CONNECTOR_CONFIG": json.dumps(
                        {"inspect": True, "jobs": []}
                    ),
                },
            )
            assert mixed.returncode == 2 and "separate runner" in mixed.stderr
        scoped = trace(
            binary, root, config, [{"command": "resync", "kinds": ["file", "service"]}]
        )
        refresh = [
            {
                "command": "refresh",
                "kind": k,
                "external_ids": [records[k], k + ":missing"],
            }
            for k in full[0]["capabilities"]["refresh"]
        ]
        refreshed = trace(binary, root, config, refresh)
        # Exercise history independently of the snapshot with history disabled.
        git_env = {
            **os.environ,
            "GIT_CONFIG_GLOBAL": os.devnull,
            "GIT_COMMITTER_DATE": "2020-01-02T12:00:00Z",
            "GIT_AUTHOR_DATE": "2020-01-02T12:00:00Z",
        }
        for args in (
            ["init", "-q"],
            ["add", "README.md"],
            [
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.org",
                "commit",
                "-qm",
                "fixture",
            ],
        ):
            subprocess.run(
                ["git", *args], cwd=root, check=True, env=git_env, timeout=10
            )
        history = trace(
            binary,
            root,
            config | {"lastChange": True},
            [{"command": "resync", "kinds": ["doc"]}],
        )
        assert [r["data"]["lastChange"] for r in history if r["type"] == "record"] == [
            "2020-01-02"
        ]
        (root / "README.md").unlink()
        (root / "services.json").write_text("{", encoding="utf-8")
        removed = trace(
            binary,
            root,
            config,
            [
                {
                    "command": "refresh",
                    "kind": "doc",
                    "external_ids": ["doc:README.md"],
                },
                {"command": "resync", "kinds": ["doc", "service"]},
            ],
        )
        return [full, scoped, refreshed, removed]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--reference", type=Path)
    args = parser.parse_args()
    # Temporary fixtures are outside the repository's rust-toolchain.toml.
    if "RUSTUP_TOOLCHAIN" not in os.environ and shutil.which("rustup"):
        active = subprocess.run(
            ["rustup", "show", "active-toolchain"], capture_output=True, text=True
        )
        if active.returncode == 0:
            os.environ["RUSTUP_TOOLCHAIN"] = active.stdout.split()[0]
    expected = (
        capture(args.reference.resolve(), False)
        if args.reference
        else json.loads(GOLDEN.read_text())
    )
    unittest.TestCase().assertEqual(expected, capture(args.candidate.resolve(), True))
    package_parity(args.candidate.resolve())
    maintainer_parity(args.candidate.resolve())
