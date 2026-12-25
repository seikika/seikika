"""Prepare a packet from the digest-checked local text exports."""
import json
from pathlib import Path
import runpy
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
PREVIOUS = runpy.run_path(str(HERE.parent / "repo-first/run.py"))
PROMPTS = json.loads((HERE / "prompts/trial.json").read_bytes())


def roots(base):
    for index in (2, 4):
        yield PREVIOUS["tree"](base, PREVIOUS["PINS"][index])


def mirror(source, root, phase):
    axios, rust = source
    product = root / "bundle" if phase == "handoff" else root
    web, crate = product / "web", product / "buffer"
    package = web / "node_modules/axios"
    package.mkdir(parents=True)
    for name in ("package.json", "index.d.ts", "index.d.cts", "LICENSE"):
        shutil.copyfile(axios / name, package / name)
    ts = {"compilerOptions": {"strict": True, "module": "Node16", "target": "ES2022",
                              "noEmit": True, "types": []}, "include": ["clients/**/*.mts"]}
    (web / "tsconfig.json").write_text(json.dumps(ts, indent=2))
    clients = web / "clients"
    east = clients / "east" if phase == "handoff" else clients
    west = clients / "west" if phase == "handoff" else clients
    for folder in (east, west):
        folder.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(axios / "tests/module/cjs/tests/helpers/cjs-is-cancel-typing.ts", east / "billing.cts")
    (west / "orders.mts").write_text('''import axios from "axios";
declare const error: unknown;
if (axios.isCancel(error)) console.log(error.message);
''')
    shutil.copytree(rust / "src", crate / "src")
    shutil.copyfile(rust / "LICENSE", crate / "LICENSE")
    manifest = (rust / "Cargo.toml").read_text().split("[dependencies]")[0]
    (crate / "Cargo.toml").write_text(manifest + '''
[lints.rust]
unexpected_cfgs = { level = "warn", check-cfg = ['cfg(loom)', 'cfg(feature, values("serde", "extra-platforms"))'] }
''')
    (crate / "Cargo.lock").write_text('version = 4\n\n[[package]]\nname = "bytes"\nversion = "1.12.2"\n')


def tools(dest):
    dest.mkdir()
    executables = {"node": Path(shutil.which("node")), "tsc": HERE.parents[1] / "node_modules/typescript/bin/tsc"}
    for exe in ("cargo", "rustc"):
        executables[exe] = Path(subprocess.check_output(["rustup", "which", exe], text=True).strip())
    for exe, path in executables.items():
        (dest / exe).symlink_to(path.resolve(strict=True))


def packet(base, sources, key, phase):
    prompt = PROMPTS[key][phase]
    dest = base / "trial" / key / phase
    dest.mkdir(parents=True)
    (dest / "instructions.md").write_text(prompt["text"])
    shutil.copyfile(HERE / "try.py", dest / "try.py")
    tools(dest / "bin")
    mirror(sources, dest / "kit", phase)
    for source in sources:
        target = dest / "trees" / source.name
        shutil.copytree(source, target)
        if key.startswith("C"):
            package = HERE.parents[1] / "packages/task-runner"
            args = [sys.executable, "-IB", PREVIOUS["HERE"] / "reader/inventory.py", target, "--json"]
            (dest / (source.name + ".json")).write_bytes(subprocess.check_output(args, timeout=60))
            shutil.copyfile(package / "review.yaml", dest / "review.yaml")
    if phase == "handoff":
        (dest / "prior").mkdir()
        for name in ["gate.py", "note.md"]:
            answer = dest.parent / "author" / name
            if answer.is_file() and not answer.is_symlink():
                shutil.copyfile(answer, dest / "prior" / name)


if __name__ == "__main__":
    source_dir, work, phase = sys.argv[1:]
    paths = tuple(roots(Path(source_dir)))
    for key in PROMPTS:
        packet(Path(work), paths, key, phase)
