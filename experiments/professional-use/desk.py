"""Administer one ordered packet at a time. Keep assignment and source code outside operator scope."""
import hashlib
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parent
STORE = ROOT / 'sessions'
ENGINE = os.environ.get('VERIFY', 'seikika-verify')

def load(name):
    return json.loads((ROOT / name).read_bytes())

def evaluate(rule, facts):
    if rule.suffix == '.py':
        return runpy.run_path(str(rule))['decide'](facts)
    if rule.suffix == '.md':
        return None
    with tempfile.TemporaryDirectory() as tmp:
        subject, receipt = Path(tmp)/'facts', Path(tmp)/'receipt'
        subject.write_text(json.dumps(facts))
        receipt.write_text(json.dumps({
            '_type':'https://in-toto.io/Statement/v1',
            'subject':[{'name':'.','digest':{'sha256':hashlib.sha256(subject.read_bytes()).hexdigest()}}],
            'predicateType':'https://example.org/facts/' + rule.stem + '/v1','predicate':facts}))
        p = subprocess.run([ENGINE,'verify',rule,subject,receipt,'--json'], capture_output=True, timeout=10)
        result = json.loads(p.stdout)
        status = result['status']
        if p.returncode != {'pass':0,'fail':1,'unknown':2}[status] or result['rows'][0].get('facts') != facts:
            raise ValueError((p.returncode, result['rows'][0]))
        return status, result['rows'][0]['reasons']

def view(case, method):
    domain = case[:-1]
    policy = load('policies.json')[domain]
    rule = ROOT / 'tools' / (domain + '.' + method)
    rows = load('cases.json')[case]
    lines = [policy['job'],policy['test'],rule.read_text().strip(),
             'All records refer to separate current decisions unless a note limits evidence. Check scope before using any field result.']
    for key, row in rows.items():
        result = evaluate(rule, row['facts'])
        line = key + ' ' + json.dumps(row['facts']) + ' ' + row['note']
        if result:
            line += ' | field check ' + result[0] + ' ' + str(result[1])
        lines.append(line.rstrip())
    return '\n'.join(lines)

def log(path, **data):
    with path.open('x') as f:
        json.dump(dict(time_ns=time.time_ns(), **data), f, indent=2)

def main(code, verb, *args):
    schedule = load('schedule.json')[code]
    home = STORE / code
    home.mkdir(parents=True, exist_ok=True)
    for i, (case, method) in enumerate(schedule, start=1):
        packet, answer = home/f'view{i}.json', home/f'answer{i}.json'
        if answer.exists():
            continue
        if not packet.exists():
            if verb != 'open':
                raise ValueError('open the next packet')
            body = view(case, method)
            log(packet, body=body)
        elif verb == 'submit' and len(args) == 1:
            log(answer, raw=args[0])
            print('Recorded', i)
            return
        elif verb != 'open':
            raise ValueError('submit your decision')
        print('Workflow', i, json.loads(packet.read_bytes())['body'], sep='\n')
        return
    if verb == 'feedback' and len(args) == 3 and args[0] in ('1','2','3','tie'):
        log(home/'feedback.json', choice=args[0], grounds=args[1], recognition=args[2])
        print('Feedback locked')
    else:
        print('Submit feedback now.')

if __name__ == '__main__':
    main(*sys.argv[1:])
