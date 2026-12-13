"""Rebuild both sealed experiments and check the experience standard on each reviewed record."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

import desk
import runpy

HERE = Path(__file__).resolve().parent
CLAUSE = HERE.parent / 'benchmark-authoring/experience.yaml'
strict = runpy.run_path(str(HERE.parent / "product-handoff/grade.py"))["strict"]

def read(path):
    return json.loads(path.read_bytes(), object_pairs_hook=strict)

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def check(folder, tmp):
    review = read(folder/'review.json')
    sources = ['ADVISORY.md','QUALITY.md','USE.md','ADJUDICATION.md','observations.json','schedule.json']
    if review['review'] != {name:digest(folder/name) for name in sources}:
        raise ValueError('independent review no longer matches the inputs')
    # The reviewers decide the quality of the masking, feedback and independence.
    facts = review['facts']
    if set(facts) != {'identities_masked','feedback_grounded','independent_scoring'}:
        raise ValueError('missing or unexpected reviewed facts')
    plan, results = read(folder/'schedule.json'), read(folder/'observations.json')
    if results['truth'] != read(HERE/'oracle.json'):
        raise ValueError('independent judgment disagrees')
    assignments = sorted([code,i,method] for code,seq in plan.items() for i,(_,method) in enumerate(seq,1))
    if sorted(results['key'].values()) != assignments:
        raise ValueError('invalid masked assignment')
    home = tmp/'sessions'
    for code, seq in plan.items():
        # Directory and method names are fixed by the local protocol.
        if not code.isascii() or len(code)!=2 or not code.isdecimal():
            raise ValueError('invalid operator ID')
        (home/code).mkdir(parents=True)
        for i,(case,method) in enumerate(seq,1):
            for verb in ('view','answer'):
                name = f'{code}/{verb}{i}.json'
                event = results['events'].pop(name)
                if verb == 'view':
                    event['body'] = desk.view(case,method)
                (home/name).write_text(json.dumps(event,indent=2))
        name = code+'/feedback.json'
        feedback = results['events'].pop(name)
        if feedback['choice'] not in ('1','2','3','tie'):
            raise ValueError('unsupported vote')
        (home/name).write_text(json.dumps(feedback,indent=2))
    seal = home/'seal.json'
    seal.write_text(json.dumps({str(p.relative_to(home)):digest(p) for p in sorted(home.glob('*/*.json'))},indent=2))
    if results['events'] or digest(seal) != results['seal']:
        raise ValueError('unplanned entries or changed observations')
    # Run the exact frozen replay in isolation with the appropriate schedule.
    study = tmp/'trial'
    study.mkdir()
    for name in ('desk.py','grade.py','replay.py','cases.json','policies.json','oracle.json'):
        shutil.copy(HERE/name,study)
    shutil.copy(folder/'schedule.json',study)
    shutil.copytree(HERE/'tools',study/'tools')
    (tmp/'product-handoff').mkdir()
    shutil.copy(HERE.parent/'product-handoff/grade.py',tmp/'product-handoff')
    subprocess.run([sys.executable,'-B',study/'replay.py',home],check=True,timeout=90)
    if folder != HERE:
        subprocess.run([sys.executable,'-B',folder/'order.py',home],check=True,timeout=10)
    facts.update(complete_exposure=True, balanced_order=True, recognition_recorded=True, responses_sealed=True)
    statement = tmp/'receipt.json'
    target = folder/'review.json'
    statement.write_text(json.dumps({'_type':'https://in-toto.io/Statement/v1',
        'subject':[{'name':'.','digest':{'sha256':digest(target)}}],
        'predicateType':'https://seikika.com/evidence/benchmark-experience/v1','predicate':facts}))
    subprocess.run([desk.ENGINE,'verify',CLAUSE,target,statement],check=True,timeout=10)

if __name__ == '__main__':
    for folder in (HERE,HERE/'reversal'):
        with tempfile.TemporaryDirectory() as tmp:
            check(folder, Path(tmp))
