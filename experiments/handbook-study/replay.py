"""Retain every attempt. Review the submitted Python first and use an isolated offline checkout."""
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from prepare import CHAINS, HERE, HOME, PHASES, key
from grade import score


def seal(phase):
    i = PHASES.index(phase)
    for j in range(len(CHAINS[i])):
        name = key(i,j)
        path = HERE/'sealed'/name
        path.mkdir(parents=True)
        for file in ['gate.py','HANDOFF.md','FEEDBACK.md','opened','tested']:
            source = HOME/name/file
            if source.is_file() and not source.is_symlink():
                (path/file).write_bytes(source.read_bytes())
        (path/'seal.json').write_text(json.dumps({
            f.name:sha256(f.read_bytes()).hexdigest() for f in sorted(path.iterdir())},indent=2)+'\n')


def evaluate(path, rows):
    with tempfile.TemporaryDirectory() as tmp:
        if not (path/'gate.py').exists():
            return b''
        (Path(tmp)/'gate.py').write_bytes((path/'gate.py').read_bytes())
        try:
            proc = subprocess.run([sys.executable,'-B','-S','-c',
                'import gate,json,sys; print(json.dumps({k:gate.decide(v) for k,v in json.load(sys.stdin).items()}))'],
                input=json.dumps(rows).encode(),capture_output=True,cwd=tmp,env={'PATH':os.defpath},timeout=5)
            return proc.stdout if not proc.returncode else b''
        except subprocess.TimeoutExpired:
            return b''


def replay():
    results = {}
    for i,phase in enumerate(PHASES):
        oracle = json.loads((HERE/'oracle.json').read_bytes())[phase]
        rows = json.loads((HERE/'rows.json').read_bytes())[phase]
        for j in range(6):
            name = key(i,j)
            path = HERE/'sealed'/name
            manifest = json.loads((path/'seal.json').read_bytes())
            if manifest != {p.name:sha256(p.read_bytes()).hexdigest() for p in path.iterdir() if p.name!='seal.json'}:
                raise ValueError(name)
            raw = evaluate(path, rows)
            results[name] = dict(raw=raw.decode(errors='replace'),grade=score(oracle,raw),
                                 complete=all(k in manifest for k in ['gate.py','HANDOFF.md','FEEDBACK.md','opened','tested']))
    print(json.dumps(results,indent=2))


if __name__ == '__main__':
    if len(sys.argv) == 2:
        seal(sys.argv[1])
    else:
        replay()
