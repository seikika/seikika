"""Replay field checks, order and decisions. Human review of feedback remains separate."""
from collections import Counter
import hashlib
import json
from pathlib import Path
import statistics
import sys

import desk
from grade import score

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def calibrate():
    schedule = desk.load('schedule.json')
    if len(schedule) != 12:
        raise ValueError('expected 12 operators')
    balance, positions = Counter(), Counter()
    for sequence in schedule.values():
        if sorted(m for _,m in sequence) != ['md','py','yaml'] or len({k[:-1] for k,m in sequence}) != 1:
            raise ValueError('incomplete crossover')
        for i,(case,method) in enumerate(sequence):
            balance[case,method] += 1
            positions[case[:-1],i,method] += 1
            desk.view(case, method)
    wanted = Counter((k+str(i),m) for k in desk.load('policies.json') for i in range(3) for m in ['md','py','yaml'])
    if balance != wanted or positions != Counter((k[:-1],int(k[-1]),m) for k,m in wanted):
        raise ValueError('imbalanced methods or order')
    for key, rows in desk.load('cases.json').items():
        for row in rows.values():
            values = [desk.evaluate(desk.ROOT/'tools'/(key[:-1]+ext), row['facts'])[0] for ext in ('.py','.yaml')]
            if values[0] != values[1]:
                raise ValueError((key, row, values))
    print('36 matched views, 108 pairs of field decisions agree')

def replay(base):
    seals = json.loads((base/'seal.json').read_bytes())
    observed = {str(f.relative_to(base)):digest(f) for f in base.glob('*/*.json')}
    if observed != seals:
        raise ValueError('session bytes changed')
    scores = {m:[] for m in ('md','py','yaml')}
    votes, orders = Counter(), Counter()
    for code, sequence in desk.load('schedule.json').items():
        home = base/code
        last = 0
        for i,(case,method) in enumerate(sequence,1):
            seen, answer = [json.loads((home/f'{k}{i}.json').read_bytes()) for k in ('view','answer')]
            if not last < seen['time_ns'] < answer['time_ns'] or seen['body'] != desk.view(case, method):
                raise ValueError('packet or order mismatch')
            last = answer['time_ns']
            result = score(desk.load('oracle.json')[case], answer['raw'])
            if result.get('invalid') or result['extra'] or result['missing']:
                raise ValueError((code, i, result))
            scores[method].append([9-len(result['wrong']),len(result['unsafe']),len(result['blocked']),len(result['missing'])])
        fb = json.loads((home/'feedback.json').read_bytes())
        if not last < fb['time_ns'] or not (fb['grounds'].strip() and fb['recognition'].strip()):
            raise ValueError('incomplete or premature feedback')
        choice = fb['choice']
        arm = 'tie' if choice == 'tie' else sequence[['1','2','3'].index(choice)][1]
        votes[arm] += 1
        orders[choice] += 1
        print(code, sequence[0][0][:-1], arm, choice, round((fb['time_ns']-seen_time(home))/1e9,2),fb['recognition'])
    for method, panels in scores.items():
        print(method, 'exact', sum(row[0]==9 for row in panels), 'unsafe panels',sum(row[1]>0 for row in panels))
        for metric, values in zip(('correct','unsafe','blocked','missing'), zip(*panels)):
            print(metric, sum(values), min(values), statistics.median(values), max(values))
    print('votes',dict(votes),'positions',dict(orders))

def seen_time(home):
    return json.loads((home/'view1.json').read_bytes())['time_ns']

if __name__ == '__main__':
    calibrate()
    if len(sys.argv) == 2:
        replay(Path(sys.argv[1]))
