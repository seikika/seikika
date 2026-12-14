"""Admission for new benchmark conclusions. Only a crossover supports preference."""
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy
import subprocess
import sys

import yaml

ROOT = Path(__file__).resolve().parents[2]
REF = runpy.run_path(str(ROOT / 'openclausespec/reference.py'))
CLAUSE = Path(__file__).with_name('experience.yaml').read_bytes()
EVIDENCE = 'https://seikika.com/evidence/benchmark-experience/v1'


def digest(value):
    return sha256(json.dumps(value, sort_keys=True, separators=(',', ':')).encode()).hexdigest()


def require(condition, why):
    if not condition:
        raise ValueError(why)


def preference(plan, responses, decision):
    """Participant IDs and arm codes are pseudonyms. Keep brand keys outside this record."""
    schedules = plan['schedule']
    require(plan['population'] in ('simulation', 'people'), 'name the population')
    arms = set(plan['arms'])
    require(len(arms) == len(plan['arms']) >= 2 and all(re.fullmatch('[A-Z]', a) for a in arms),
            'use distinct masked arms')
    require(len(schedules) >= 3 and schedules.keys() == responses.keys(), 'keep every attempt')
    positions, tasks, pairs = Counter(), Counter(), Counter()
    for participant, sequence in schedules.items():
        require(sorted(x['arm'] for x in sequence) == sorted(arms), 'incomplete exposure')
        require(len(set(x['task'] for x in sequence)) == len(arms), 'repeated task')
        row = responses[participant]
        require(len(row['work']) == len(arms), 'missing output')
        previous = 0
        for i, (trial, work) in enumerate(zip(sequence, row['work'], strict=True)):
            require(trial['task'].strip() and work['artifact'].strip() and
                    previous < work['start'] < work['finish'], 'missing or unordered work')
            previous = work['finish']
            for earlier in sequence[:i]:
                pairs[earlier['arm'], trial['arm']] += 1
            positions[trial['arm'], i] += 1
            tasks[trial['task'], trial['arm']] += 1
        require(row['feedbackAt'] > previous and row['recognition'].strip() and
                row['grounds'].strip() and row['choice'] in arms | {'tie'}, 'invalid feedback')
        require(row['reference'] in [w['artifact'] for w in row['work']], 'feedback lacks work')
    for task, _ in tasks:
        require(len({tasks[task, arm] for arm in arms}) == 1, 'unmatched tasks')
    for i in range(len(arms)):
        require(len({positions[arm, i] for arm in arms}) == 1, 'order imbalance')
    require(all(pairs[a, b] == pairs[b, a] for a, b in pairs), 'pairwise order imbalance')
    judge = decision['judge']
    require(judge.strip() and judge not in schedules and judge != plan['designer'], 'separate judge')
    require(decision['plan'] == digest(plan) and decision['responses'] == digest(responses),
            'review does not bind frozen evidence')
    require(decision['reason'].strip(), 'explain independent review')
    facts = dict(complete_exposure=True, balanced_order=True, recognition_recorded=True,
                 responses_sealed=True, identities_masked=decision['masked'],
                 feedback_grounded=decision['grounded'], independent_scoring=decision['independent'])
    return REF['evaluate'](CLAUSE, json.dumps(facts).encode(), evidence=EVIDENCE)


def git(*args):
    return subprocess.check_output(['git', *args], cwd=ROOT)


def read(ref, name):
    raw = git('show', f'{ref}:{name}')
    require(len(raw) <= 4_000_000, 'record too large')
    return raw


def admit(base):
    base = git('rev-parse', '--verify', '--end-of-options', base+'^{commit}').decode().strip()
    paths = git('diff', '--no-renames', '--name-only', '-z', base, 'HEAD', '--',
                '.seikika/benchmarks', 'experiments/claims').decode().split('\0')[:-1]
    names = set()
    for path in paths:
        if path.startswith('.seikika/benchmarks/') and path.endswith(('.yaml', '.yml')):
            names.add(path)
        elif path.startswith('experiments/claims/'):
            key = path.split('/')[2]
            if path.endswith('/decision.json'):
                names.add(f'.seikika/benchmarks/{key}.yaml')
            elif path.endswith(('/responses.json', '/plan.json')):
                require(not git('ls-tree', base, '--', path), 'frozen inputs changed, register another round')
                if path.endswith('/responses.json'):
                    read(base, f'experiments/claims/{key}/plan.json')
    for path in sorted(names):
        raw = read('HEAD', path)
        rows = yaml.safe_load(raw)['records']
        require(len(rows) == 1, 'keep a single benchmark record per file')
        for row in rows:
            if row['status'] not in ('complete', 'archived'):
                continue
            key = row['id']
            require(re.fullmatch('[a-z0-9-]+', key) and path == f'.seikika/benchmarks/{key}.yaml',
                    'use one canonical record per finished study')
            folder = f'experiments/claims/{key}/'
            decision = REF['read_json'](read('HEAD', folder+'decision.json'))
            require(decision['report'] == sha256(raw).hexdigest(), 'decision covers a different report')
            scope = decision['scope']
            require(scope in ('outcome', 'withheld', 'preference'), 'declare claim scope')
            if scope == 'preference':
                plan, results = [REF['read_json'](read(base, folder+n+'.json')) for n in ('plan','responses')]
                require(preference(plan, results, decision) == 'pass', 'withhold preference')
            print(key, scope)


if __name__ == '__main__':
    admit(sys.argv[1])
