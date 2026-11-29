"""Run one fresh benchmark author with Pi and two tools in a disposable offline container."""

import argparse
import fcntl
import hashlib
import json
import os
import re
import shutil
import signal
import stat
import subprocess
import sys
import tempfile
import time
import urllib.request
import uuid
from pathlib import Path

HERE = Path(__file__).resolve().parent
IMAGE = "python@sha256:5b5fe805d367f8f5a359ded6ab2652b7f9a206453ee6ee789c0045ba6ec15016"
MODEL = "@cf/zai-org/glm-4.7-flash"
PI_VERSION = "0.73.1"
DEADLINE = 900
MAX_TURNS = 32
MAX_OUTPUT = 4096
LIMIT = 32768
PROMPT = (
    "Read TASK.md in /work and complete it. If an authoring skill is available under "
    ".agents/skills, read and use it, including its documented check. "
    "Use run_benchmark for each requested measured run. Save the requested files."
)


def dump(path, obj):
    path.write_text(json.dumps(obj, indent=2, ensure_ascii=False) + "\n")


def sha(path):
    with path.open("rb") as data:
        return hashlib.file_digest(data, "sha256").hexdigest()


def inventory(root):
    # A sandbox can create links; never follow one back into the host checkout.
    return {
        p.relative_to(root).as_posix(): sha(p)
        for p in sorted(root.rglob("*"))
        if stat.S_ISREG(p.lstat().st_mode) and p.stat().st_nlink == 1
    }


def docker():
    return [
        "docker",
        "--host",
        os.environ.get("AUTHOR_DOCKER_HOST", "unix:///var/run/docker.sock"),
    ]


def tool(name):
    case, private = Path(os.environ["AUTHOR_CASE"]), Path(os.environ["AUTHOR_PRIVATE"])
    args = json.load(sys.stdin)
    if name == "shell":
        cmd = ["/bin/sh", "-c", args["command"]]
    elif name == "run_benchmark" and args["subject"] in ("baseline", "candidate"):
        cmd = ["python3", "benchmark.py", "subjects/" + args["subject"] + ".py"]
    else:
        raise ValueError("Unrecognized author operation")
    with (private / "lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        ledger = json.loads((private / "ledger.json").read_text())
        before = inventory(case)
        container = "author-" + uuid.uuid4().hex
        base = docker() + [
            "run",
            "--pull",
            "never",
            "--rm",
            "--name",
            container,
            "--label",
            "benchmark-author=" + ledger["label"],
            "--network",
            "none",
            "--read-only",
            "--cap-drop",
            "ALL",
            "--security-opt",
            "no-new-privileges",
            "--pids-limit",
            "64",
            "--memory",
            "768m",
            "--cpus",
            "1",
            "--user",
            f"{os.getuid()}:{os.getgid()}",
            "--workdir",
            "/work",
            "--tmpfs",
            "/tmp:rw,nosuid,nodev,size=64m",
            "-e",
            "PYTHONDONTWRITEBYTECODE=1",
            "-e",
            "PATH=/usr/local/bin:/opt/tools:/usr/bin:/bin",
            "-e",
            "HTTP_PROXY=",
            "-e",
            "HTTPS_PROXY=",
            "-e",
            "ALL_PROXY=",
            "-e",
            "http_proxy=",
            "-e",
            "https_proxy=",
            "-e",
            "all_proxy=",
            "--mount",
            f"type=bind,src={HERE / 'runner-cli.py'},dst=/usr/local/bin/seikika,readonly",
            "-e",
            "SEIKIKA_CONNECTORS_DIR=/opt/tools",
            "--mount",
            f"type=bind,src={case},dst=/work",
            "--mount",
            f"type=bind,src={os.environ['AUTHOR_BINARIES']},dst=/opt/tools,readonly",
            IMAGE,
        ]
        started = time.monotonic()
        # Files avoid pipe-size deadlock. Limit tool output retained in receipts and in context.
        with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
            try:
                ret = subprocess.run(
                    base + cmd, stdout=out, stderr=err, timeout=90
                ).returncode
            except subprocess.TimeoutExpired:
                subprocess.run(docker() + ["rm", "-f", container], capture_output=True)
                ret = 124

            def read(file):
                file.seek(0)
                data = file.read(LIMIT + 1)
                return data[:LIMIT].decode(errors="replace") + (
                    "\n[truncated]" if len(data) > LIMIT else ""
                )

            stdout, stderr = read(out), read(err)
        markers = []
        normal = []
        for line in stderr.splitlines(keepends=True):
            if line.startswith("AUTHOR_STUDY_CLI "):
                try:
                    markers.append(json.loads(line.removeprefix("AUTHOR_STUDY_CLI ")))
                    continue
                except ValueError:
                    pass
            normal.append(line)
        stderr = "".join(normal)
        after = inventory(case)
        elapsed = round(time.monotonic() - ledger["origin"], 3)
        row = dict(
            sequence=len(ledger["tools"]) + 1,
            tool=name,
            argv=cmd,
            exitCode=ret,
            elapsedSeconds=elapsed,
            durationSeconds=round(time.monotonic() - started, 3),
            stdout=stdout,
            stderr=stderr,
            changedFiles=[
                p
                for p in sorted(before.keys() | after.keys())
                if before.get(p) != after.get(p)
            ],
        )
        if markers:
            row["cliChecks"] = markers
        if name == "run_benchmark":
            row.update(
                planSha256=before.get("PLAN.md"),
                benchmarkSha256=before.get("benchmark.py"),
                subjectSha256=before.get(cmd[-1]),
            )
        if ledger["planFirstObservedSeconds"] is None and "PLAN.md" in after:
            ledger["planFirstObservedSeconds"] = elapsed
            ledger["planFirstObservedSha256"] = after["PLAN.md"]
        ledger["tools"].append(row)
        dump(private / "ledger.json", ledger)
        print(f"Exit {ret}\n{stdout}\n{stderr}"[: LIMIT + 80])


def provider_url():
    if configured := os.environ.get("AUTHOR_PROVIDER_URL"):
        return configured
    base = "https://api.cloudflare.com/client/v4/accounts"
    req = urllib.request.Request(
        base, headers={"Authorization": "Bearer " + os.environ["CLOUDFLARE_API_TOKEN"]}
    )
    with urllib.request.urlopen(req, timeout=20) as res:
        accounts = json.load(res)["result"]
    if len(accounts) != 1:
        raise ValueError("Set AUTHOR_PROVIDER_URL for the intended Workers AI account.")
    return f"{base}/{accounts[0]['id']}/ai/v1"


def session(a):
    if not re.fullmatch(r"[a-zA-Z0-9-]+", a.id):
        raise ValueError("Use a simple opaque author ID")
    private = a.state.resolve() / a.id
    private.mkdir(parents=True, exist_ok=False)
    case = private / "work"
    shutil.copytree(a.packet, case)
    if a.treatment:
        shutil.copytree(a.treatment, case, dirs_exist_ok=True)
    before = inventory(case)
    common = inventory(a.packet)
    skill = case / ".agents/skills/author-benchmark/SKILL.md"
    skill_text = skill.read_text().strip() if skill.is_file() else None
    # Pi reads only this empty host cwd and its explicit extension. Model tools can
    # access only /work and the three mounted executables inside the Docker container.
    empty = private / "empty"
    empty.mkdir()
    config = private / "pi"
    config.mkdir()
    pi = a.pi.resolve()
    package = pi.parent.parent / "package.json"
    if json.loads(package.read_text())["version"] != PI_VERSION:
        raise ValueError("Wrong Pi version")
    cli = a.binaries.resolve()
    allowed = {"seikika", "seikika-connector-runner", "seikika-connector-workspace"}
    if {p.name for p in cli.iterdir()} != allowed or any(
        p.is_symlink() for p in cli.iterdir()
    ):
        raise ValueError(
            "Pass a directory containing only the three copied Seikika executables"
        )
    dump(
        config / "models.json",
        {
            "providers": {
                "study": {
                    "baseUrl": provider_url(),
                    "api": "openai-completions",
                    "apiKey": "CLOUDFLARE_API_TOKEN",
                    "compat": {
                        "supportsDeveloperRole": False,
                        "supportsReasoningEffort": False,
                        "supportsStore": False,
                    },
                    "models": [
                        {
                            "id": MODEL,
                            "name": "Study model",
                            "contextWindow": 64000,
                            "maxTokens": MAX_OUTPUT,
                        }
                    ],
                }
            }
        },
    )
    args = [
        str(pi),
        "--no-session",
        "--no-extensions",
        "-e",
        str(HERE / "runner-tools.mjs"),
        "--no-context-files",
        "--no-skills",
        "--no-prompt-templates",
        "--no-themes",
        "--tools",
        "shell,run_benchmark",
        "--provider",
        "study",
        "--model",
        MODEL,
        "--mode",
        "json",
        "--print",
        PROMPT,
    ]
    env = {
        k: os.environ[k]
        for k in (
            "PATH",
            "HOME",
            "LANG",
            "HTTPS_PROXY",
            "HTTP_PROXY",
            "NO_PROXY",
            "SSL_CERT_FILE",
            "NODE_EXTRA_CA_CERTS",
            "CLOUDFLARE_API_TOKEN",
            "AUTHOR_DOCKER_HOST",
        )
        if k in os.environ
    }
    env.update(
        AUTHOR_CASE=str(case),
        AUTHOR_PRIVATE=str(private),
        AUTHOR_BINARIES=str(cli),
        AUTHOR_RUNNER=str(HERE / "runner.py"),
        PI_CODING_AGENT_DIR=str(config),
        PI_SKIP_VERSION_CHECK="1",
        NODE_USE_ENV_PROXY="1",
    )
    origin = time.monotonic()
    ledger = dict(
        origin=origin,
        label=uuid.uuid4().hex,
        planFirstObservedSeconds=None,
        planFirstObservedSha256=None,
        tools=[],
    )
    dump(private / "ledger.json", ledger)
    turns, final, diagnostics = [], "", []
    status = "finished"
    transcript = private / "events.jsonl"
    with transcript.open("w") as output, (private / "stderr").open("w") as err:
        proc = subprocess.Popen(
            args,
            cwd=empty,
            env=env,
            stdout=output,
            stderr=err,
            stdin=subprocess.DEVNULL,
            start_new_session=True,
        )
        with transcript.open() as events:
            while True:
                pos = events.tell()
                line = events.readline()
                if line.endswith("\n"):
                    e = json.loads(line)
                    if (
                        e["type"] == "message_end"
                        and e["message"]["role"] == "assistant"
                    ):
                        message = e["message"]
                        turns.append(message.get("usage"))
                        final = "\n".join(
                            c["text"] for c in message["content"] if c["type"] == "text"
                        )
                        if message.get("errorMessage"):
                            diagnostics.append(message["errorMessage"][:240])
                    continue_reading = True
                else:
                    events.seek(pos)
                    continue_reading = False
                if time.monotonic() - origin >= DEADLINE or len(turns) >= MAX_TURNS:
                    status = (
                        "walltime limit"
                        if time.monotonic() - origin >= DEADLINE
                        else "turn limit"
                    )
                    if proc.poll() is None:
                        os.killpg(proc.pid, signal.SIGTERM)
                    break
                if not continue_reading:
                    if proc.poll() is not None:
                        break
                    time.sleep(0.1)
        code = proc.wait(timeout=20)
    ledger = json.loads((private / "ledger.json").read_text())
    active = subprocess.run(
        docker()
        + ["ps", "-q", "--filter", "label=benchmark-author=" + ledger["label"]],
        capture_output=True,
        text=True,
        check=True,
    ).stdout.split()
    if active:
        subprocess.run(
            docker() + ["rm", "-f", *active], capture_output=True, check=True
        )
    artifacts = inventory(case)
    saved = a.out / "submissions" / a.id
    saved.mkdir(parents=True, exist_ok=False)
    for path, digest in artifacts.items():
        if before.get(path) == digest:
            continue
        dest = saved / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(case / path, dest)
    attestation = {
        key: ledger[key]
        for key in ("planFirstObservedSeconds", "planFirstObservedSha256")
    }
    attestation.update(
        sharedPacketChanges=[p for p in common if common[p] != artifacts.get(p)],
        artifacts=inventory(saved),
        runs=[r for r in ledger["tools"] if r["tool"] == "run_benchmark"],
    )
    (a.out / "attestations").mkdir(parents=True, exist_ok=True)
    dump(a.out / "attestations" / (a.id + ".json"), attestation)
    receipt = dict(
        id=a.id,
        arm="standard" if a.treatment else "scratch",
        model=MODEL,
        harness=f"Pi {PI_VERSION}",
        revision=a.revision,
        image=IMAGE,
        prompt=PROMPT,
        inputFiles=before,
        executableHashes=inventory(cli),
        status=status,
        exitCode=code,
        final=final,
        diagnostics=diagnostics,
        wallSeconds=round(time.monotonic() - origin, 3),
        modelTurns=len(turns),
        toolCalls=len(ledger["tools"]),
        tokenUsage={
            k: sum(t[k] for t in turns)
            for k in ("input", "output", "cacheRead", "cacheWrite", "totalTokens")
        }
        if turns and all(t and "totalTokens" in t for t in turns)
        else None,
        tools=ledger["tools"],
    )
    receipt["uptake"] = {
        "completeSkillReadAt": [
            t["sequence"]
            for t in ledger["tools"]
            if skill_text and skill_text in t["stdout"]
        ],
        "cliChecks": [
            dict(sequence=t["sequence"], **check)
            for t in ledger["tools"]
            for check in t.get("cliChecks", [])
        ],
    }
    receipt["pythonVersion"] = subprocess.run(
        docker() + ["run", "--rm", "--network", "none", IMAGE, "python3", "--version"],
        capture_output=True,
        text=True,
        check=True,
    ).stdout.strip()
    # Custodian reviews these records and releases allocation only after blind scoring.
    dump(private / "receipt.json", receipt)
    print(
        json.dumps(
            {
                k: receipt[k]
                for k in ("id", "modelTurns", "toolCalls", "status", "exitCode")
            }
        )
    )


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "tool":
        tool(sys.argv[2])
    else:
        parser = argparse.ArgumentParser(description=__doc__)
        for name in ("packet", "binaries", "pi", "out", "state"):
            parser.add_argument("--" + name, type=Path, required=True)
        parser.add_argument("--id", required=True)
        parser.add_argument("--revision", required=True)
        parser.add_argument("--treatment", type=Path)
        session(parser.parse_args())
