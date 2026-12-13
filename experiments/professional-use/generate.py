"""Prepare controlled variants from the retained upstream trials and reviewed product cases."""
from pathlib import Path
import base64
import json
import random

def observed(name):
    path = Path('../../verification/trial/evidence') / (name + '.json')
    return json.loads(base64.b64decode(json.loads(path.read_bytes())['payload']))['predicate']

def write(name, data):
    Path(name + '.json').write_text(json.dumps(data, indent=2) + '\n')

rng = random.Random(938712)
profiles = json.loads(Path('policies.json').read_bytes())
events, xml, rust = map(observed, ('click-events', 'click-xml', 'itoa'))
assert events['passed'] == xml['passed'] == 2682 and events['deselected'] == 31000
assert 'deselected' not in xml and rust['passed'] == 11 and rust['deselected'] == 0
cases, oracle, schedule = {}, {}, {}
for domain, profile in profiles.items():
    a, b, c, d = profile['fields']
    proxy = profile['proxy'].split()[0]
    for variant in range(3):
        key = domain + str(variant)
        base = {a: True, b: True, c: dict(product=3, trust=1, ownership=1, operations=11)[domain], d: 0}
        # Freeze expected verdicts independently of any translated decision implementation.
        records = [
            ('pass', base, ''),
            ('fail', {**base, d: 31000 if domain == 'operations' else 1}, ''),
            ('unknown', {a:True, b:True, c:base[c]}, ''),
            ('unknown', base, profile['proxy']),
            ('fail', {**base, d:1}, profile['proxy']),
            ('unknown', {**base, c:True}, ''),
            ('unknown', {**base, b:False}, 'This entire observation is from an older revision. No other evidence.'),
            ('fail', {a:False, c:base[c]}, ''),
            ('pass', {**base, c:base[c]+1}, 'Receipt independently rechecked on the current revision.'),
        ]
        if domain == 'operations':
            for i, obs in [(0, rust), (1, events), (2, xml)]:
                records[i][1][c] = obs['passed']
                records[i] = (*records[i][:2], 'Observed selection counts from ' + ['Rust test.rs','Python events','Python XML'][i])
        if variant == 1:
            records[5] = ('fail', {**base, c:0, d:True}, '')
            records[7] = ('unknown', {a:True, d:0}, '')
        if variant == 2:
            records[5] = ('unknown', {**base, b:1}, '')
            records[7] = ('fail', {b:False, d:0}, '')
            records[8] = ('unknown', base, 'Review withdrawn. No usable evidence remains for this record.')
        rng.shuffle(records)
        cases[key], oracle[key] = {}, {}
        for i, (verdict, facts, note) in enumerate(records):
            code = 'r' + str(i+1)
            cases[key][code] = {'facts':facts, 'note':note}
            oracle[key][code] = verdict
    # Each workflow meets each variant once, and each position once, within each domain.
    methods = rng.sample(['py','md','yaml'], 3)
    variants = rng.sample(range(3), 3)
    for i in range(3):
        schedule[domain + str(i)] = [[domain + str(variants[(j-i)%3]), methods[(i+j)%3]] for j in range(3)]
names = rng.sample(list(schedule), len(schedule))
write('cases', cases)
write('oracle', oracle)
write('schedule', {str(i+11):schedule[n] for i,n in enumerate(names)})
