"""Apply only after independent exposure and quality checks."""
from pathlib import Path
import json
import sys

schedule = json.loads(Path(__file__).with_name('schedule.json').read_bytes())

def result(votes):
    if votes.keys()!=schedule.keys() or any(v not in ('1','2','3','tie') for v in votes.values()):
        return 'void'
    hits = [seq[0][0][:-1] for code,seq in schedule.items() if votes[code]==str(max(i for i,(_,m) in enumerate(seq,1) if m in ('md','yaml')))]
    return 'holds' if len(hits)>=10 and len(set(hits))>=3 else 'fails' if len(hits)<=4 else 'inconclusive'

if __name__ == '__main__':
    positive = {c:str(max(i for i,(_,m) in enumerate(seq,1) if m in ('md','yaml'))) for c,seq in schedule.items()}
    assert result(positive)=='holds'
    assert result({c:'1' for c in schedule})=='fails'
    assert result({c:v for c,v in positive.items() if c!='31'})=='void'
    assert result({c:'3' for c in schedule})=='inconclusive'
    print('controls verified')
    if len(sys.argv)==2:
        votes = {p.parent.name:json.loads(p.read_bytes())['choice'] for p in Path(sys.argv[1]).glob('*/feedback.json')}
        print(result(votes),sum(v==positive[k] for k,v in votes.items()))
