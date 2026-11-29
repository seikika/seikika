"""Run the registered Workers AI participants through the frozen lifecycle coordinator."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import lifecycle as lc  # noqa: E402

MODEL = "@cf/zai-org/glm-4.7-flash"
IMAGE = "python@sha256:5b5fe805d367f8f5a359ded6ab2652b7f9a206453ee6ee789c0045ba6ec15016"
SYSTEM = """You are a participant doing a real local software task. Use the supplied files and complete the current request. You control an offline Linux workspace (/work), with Python and Git. Respond with exactly one JSON object. To inspect files, run a program or write via shell: {"shell":"command"}. To complete a requested checkpoint or final handoff: {"files":{"relative/file":"complete text contents"}}. Files in this response are written under /work/return and persist through this phase. You may also create files in /work/return via shell. A handoff with an empty files map submits the existing files. No network or other participants. Decisions and implementation choices are yours."""
PHASES = {
    "design": "Read TASK.md. Submit a design note as design.md before implementing.",
    "impact": "Read TASK.md, prior release and adoption feedback. Submit an impact note as impact.md before implementing.",
    "kit": "Build your working compatibility kit in return/. Test it. Submit the actual kit and identify one working kit file with the additional JSON property kitPath (relative to return/).",
    "author": "Package the complete release in return/ and submit it, including adoption instructions and version. Preserve your own choices.",
    "reader": "Independently apply the released material to the supplied pages. Use local commands as appropriate. Submit answers.json and feedback.json in return/ as requested by TASK.md.",
}


def request(url, messages, available, deadline):
    body = dict(model=MODEL, messages=messages, temperature=0, max_tokens=min(6000, available))
    for attempt in range(4):
        timeout = min(160, deadline - time.monotonic())
        if timeout < 1:
            raise TimeoutError("role deadline")
        req = urllib.request.Request(url, data=json.dumps(body).encode(), headers={
            "Authorization": "Bearer " + os.environ["CLOUDFLARE_API_TOKEN"], "Content-Type": "application/json"})
        try:
            with urllib.request.urlopen(req, timeout=timeout) as response:
                return json.load(response)
        except urllib.error.HTTPError as exc:
            if exc.code not in (429, 502, 503, 504) or attempt == 3:
                raise
            time.sleep(min(2 ** (attempt + 1), max(0, deadline-time.monotonic())))


def shell(work, command, tools, enabled, remaining):
    args = ["docker", "run", "--rm", "--network=none", "--read-only", "--cap-drop=ALL",
            "--security-opt=no-new-privileges", "--pids-limit=64", "--memory=512m", "--cpus=1",
            "--user", f"{os.getuid()}:{os.getgid()}", "--tmpfs", "/tmp:rw,size=64m",
            "-e", "HOME=/tmp", "-e", "PYTHONDONTWRITEBYTECODE=1",
            "-v", f"{work}:/work", "-w", "/work", "-v", "/usr/bin/git:/usr/bin/git:ro"]
    if enabled:
        args += ["-v", f"{tools}/bin:/opt/seikika:ro", "-v", f"{tools}/docs:/opt/reference:ro",
                 "-e", "PATH=/opt/seikika:/usr/local/bin:/usr/bin:/bin", "-e", "SEIKIKA_CONNECTORS_DIR=/opt/seikika"]
    with tempfile.TemporaryFile() as out:
        proc = subprocess.run(args + [IMAGE, "timeout", str(max(1,min(45,int(remaining)))), "sh", "-c", command],
                              stdout=out, stderr=subprocess.STDOUT, timeout=max(2,min(60,remaining+1)))
        out.seek(0)
        return f"Exit {proc.returncode}\n" + out.read(20000).decode(errors="replace")


def safe_path(root, name):
    if not isinstance(name, str) or Path(name).is_absolute() or ".." in Path(name).parts:
        raise ValueError("Use a relative return path")
    path = root / name
    if not path.resolve().is_relative_to(root) or root.is_symlink() or any(p.is_symlink() for p in [path, *path.parents]):
        raise ValueError("Unexpected return link")
    return path


def stage(root, tools, url, state, slot, arm, role, memory):
    # Deliberately construct prompts only from the released phase packet.
    out = lc.start(state, role)
    work = root / "work" / slot / role
    shutil.copytree(out, work)
    returned = work / "return"
    returned.mkdir()
    author = role.startswith("author")
    enabled = arm == "seikika"
    seconds = 1500 if author else 900
    deadline = time.monotonic() + seconds
    messages = [{"role":"system","content":SYSTEM}] + memory.copy()
    inventory = [str(p.relative_to(work)) for p in work.rglob("*") if p.is_file()]
    brief = (work / "TASK.md").read_text() + "\nFiles: " + json.dumps(sorted(inventory))
    if enabled:
        brief += "\nSeikika 0.2.1 and workspace/runner connectors are on PATH. Generic reference material is in /opt/reference."
    # Each reader gets the complete actual release and its own unlabeled task.
    for path in sorted(work.rglob("*")):
        if path.is_file() and path.name != "TASK.md" and path.stat().st_size < 48000:
            brief += "\n--- " + str(path.relative_to(work)) + " ---\n" + path.read_text(errors="replace")
    messages.append({"role":"user","content":brief})
    phases = (["design" if role == "author1" else "impact", "kit", "author"] if author else ["reader"])
    telemetry = {"requests":0,"shellCalls":0,"promptTokens":0,"completionTokens":0,"shell":[]}
    status = "finished"
    final = False
    try:
        for phase in phases:
            messages.append({"role":"user","content":PHASES[phase]})
            while True:
                remaining = 24000 - telemetry["completionTokens"]
                if remaining < 100 or telemetry["requests"] >= 18:
                    raise TimeoutError("role token or request limit")
                reply = request(url, messages, remaining, deadline)
                telemetry["requests"] += 1
                usage = reply["usage"]
                telemetry["completionTokens"] += usage["completion_tokens"]
                telemetry["promptTokens"] += usage["prompt_tokens"]
                content = reply["choices"][0]["message"].get("content") or ""
                messages.append({"role":"assistant","content":content})
                try:
                    clean = content.strip()
                    if clean.startswith("```"):
                        clean = clean.split("\n",1)[1].rsplit("```",1)[0]
                    action = json.loads(clean)
                    if "shell" in action:
                        result = shell(work,action["shell"],tools,enabled,deadline-time.monotonic())
                        telemetry["shellCalls"] += 1
                        telemetry["shell"].append({"command":action["shell"],"output":result})
                        messages.append({"role":"user","content":result})
                        continue
                    files = action["files"]
                    if not isinstance(files,dict):
                        raise ValueError("files must be a mapping")
                    for name, value in files.items():
                        path = safe_path(returned,name)
                        path.parent.mkdir(exist_ok=True, parents=True)
                        path.write_text(value if isinstance(value,str) else json.dumps(value,indent=2))
                    if phase in ("design","impact","kit"):
                        name = action.get("kitPath","") if phase == "kit" else phase+".md"
                        lc.checkpoint(state,role,phase,safe_path(returned,name))
                    break
                except (ValueError, KeyError, TypeError, OSError) as exc:
                    messages.append({"role":"user","content":f"Action could not be accepted: {str(exc)[:200]}. Use the specified JSON format and required file."})
        final = time.monotonic() <= deadline
    except Exception as exc:
        status = type(exc).__name__ + ": " + str(exc)[:200]
    lc.finish(state,role,returned if final else None,
              telemetry["completionTokens"]+telemetry["promptTokens"],telemetry["shellCalls"])
    log = root/"logs"/slot
    log.mkdir(parents=True,exist_ok=True)
    lc.write(log/(role+".json"),dict(status=status,**telemetry))
    print(slot,role,status,"requests",telemetry["requests"],flush=True)
    memory[:] = messages[1:]
    return final


def team(root, tools, url, slot, arm):
    state = root/"states"/slot
    lc.init(state, root/"bank.json",arm,slot)
    history = {key: [] for key in ('author','a','b')}
    for v in (1,2):
        if not stage(root,tools,url,state,slot,arm,"author"+str(v),history["author"]):
            break
        with ThreadPoolExecutor(max_workers=2) as pool:
            futures = [pool.submit(stage,root,tools,url,state,slot,arm,"reader"+str(v)+suffix,history[suffix]) for suffix in "ab"]
            for future in futures:
                future.result()
    lc.write(root/"reports"/(slot+".json"),lc.grade(state))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root",type=Path)
    parser.add_argument("tools",type=Path)
    a=parser.parse_args()
    account_req=urllib.request.Request("https://api.cloudflare.com/client/v4/accounts", headers={
        "Authorization":"Bearer "+os.environ["CLOUDFLARE_API_TOKEN"]})
    accounts=json.load(urllib.request.urlopen(account_req,timeout=20))["result"]
    if len(accounts)!=1:
        raise SystemExit("Expected one Workers AI account")
    url="https://api.cloudflare.com/client/v4/accounts/"+accounts[0]["id"]+"/ai/v1/chat/completions"
    registration=lc.read(a.root/"registration/allocation.json")
    for name in ("states","reports"):
        (a.root/name).mkdir(exist_ok=True)
    with ThreadPoolExecutor(max_workers=6) as pool:
        jobs=[]
        for slot in registration["order"]:
            arm=next(arm for pair in registration["pairs"] for arm,s in pair.items() if s==slot)
            jobs.append(pool.submit(team,a.root,a.tools,url,slot,arm))
        for job in jobs:
            job.result()
