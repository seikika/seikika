"""Build the SDKs and run their public examples against installed distributions."""

import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from jsonschema import Draft202012Validator

from check import AREA, config, fixture, grafana_checks, line, messages, raw, success

ROOT = AREA.parents[1]


def run(*command, cwd=None):
    subprocess.run(command, cwd=cwd, check=True, timeout=180)


def check_starter(cli, directory, generate, runtime, filename):
    run(*generate, directory)
    reader = directory / filename
    output = subprocess.check_output(
        [
            cli,
            "connector",
            "test",
            "--name",
            "example",
            "--portal",
            directory,
            "--",
            *runtime,
            reader,
        ],
        timeout=60,
    )
    assert b"0 failed" in output, output
    reader.write_text("existing connector")
    existing = subprocess.run([*generate, directory], capture_output=True, timeout=10)
    assert existing.returncode != 0 and reader.read_text() == "existing connector"


def installed_examples(work, cli):
    # uv builds the wheel from the sdist, exercising both release archives.
    run("uv", "build", "--out-dir", work, AREA / "python")
    (wheel,) = work.glob("*.whl")
    venv = work / "venv"
    run("uv", "venv", "--python", sys.executable, venv)
    python = venv / "bin/python"
    run("uv", "pip", "install", "--no-index", "--no-deps", "--python", python, wheel)
    # PEP 561 requires the marker inside the import package, not at the wheel root.
    run(
        python,
        "-I",
        "-c",
        "from importlib.resources import files; "
        "assert files('seikika_connector').joinpath('py.typed').is_file()",
        cwd=work,
    )
    reader = work / "grafana_dashboards.py"
    shutil.copyfile(AREA / "python" / reader.name, reader)

    run(
        "npm", "pack", "--ignore-scripts", "--pack-destination", work, cwd=AREA / "node"
    )
    (tarball,) = work.glob("*.tgz")
    (work / "package.json").write_text(
        '{"name":"sdk-consumer","private":true,"type":"module"}'
    )
    run(
        "npm",
        "install",
        "--offline",
        "--no-audit",
        "--no-fund",
        "--ignore-scripts",
        tarball,
        cwd=work,
    )
    # Node strips TypeScript only outside node_modules, as in the author's project.
    example = work / "grafana-dashboards.mts"
    shutil.copyfile(work / "node_modules/@seikika/connector" / example.name, example)
    run(
        ROOT / "node_modules/.bin/tsc",
        "--strict",
        "--noEmit",
        "--module",
        "NodeNext",
        "--target",
        "ES2022",
        example,
        cwd=work,
    )
    check_starter(
        cli,
        work / "python starter",
        [python, "-I", "-m", "seikika_connector", "init"],
        [python, "-I"],
        "connector.py",
    )
    check_starter(
        cli,
        work / "node starter",
        [work / "node_modules/.bin/seikika-connector-init"],
        ["node"],
        "connector.mjs",
    )
    return {
        "Python wheel": [python, "-I", reader],
        "npm tarball": [shutil.which("node"), example],
    }


def negotiation(program, url):
    legacy = (
        ROOT
        / "crates/seikika-connect-core/tests/fixtures"
        / "connector-messages.v0.5.0.schema.json"
    )
    current = ROOT / "crates/seikika-model/schema/connector-messages.schema.json"
    command = line(
        {
            "type": "command",
            "command": "resync",
            "command_id": "cmd_retry",
            "kinds": ["dashboard"],
        }
    )
    for features in (None, ["future"], ["future", "retry"]):
        welcome = (
            b""
            if features is None
            else line(
                {
                    "type": "welcome",
                    "protocol": "v1",
                    "seikika": "0.10.0",
                    "features": features,
                }
            )
        )
        output = messages(
            success(raw(program, config(url, "unavailable"), welcome + command))
        )
        assert [item["type"] for item in output] == ["register", "ack", "complete"], (
            output
        )
        schema = legacy if features is None else current
        validator = Draft202012Validator(json.loads(schema.read_text()))
        for message in output:
            validator.validate(message)
        end = output[-1]
        assert end["status"] == "failed" and end["command_id"] == "cmd_retry", end
        (detail,) = end["errors"]
        assert detail["code"] == "upstream", detail
        if features and "retry" in features:
            assert detail["retryable"] is True and detail["retry_after"] == 5, detail
        else:
            assert "retryable" not in detail and "retry_after" not in detail, detail


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--seikika", type=Path, default=ROOT / "target/debug/seikika")
    cli = parser.parse_args().seikika.resolve()
    # The report's built-in inventory reader calls this same CLI by name.
    os.environ["PATH"] = str(cli.parent) + os.pathsep + os.environ["PATH"]
    with tempfile.TemporaryDirectory() as directory, fixture() as url:
        work = Path(directory)
        for language, program in installed_examples(work, cli).items():
            negotiation(program, url)
            grafana_checks(cli, program, language, url, None, work, legacy_host=False)


if __name__ == "__main__":
    main()
