"""Frozen examples with explicit expected decisions. Source digests verified during assembly."""
import hashlib
import json
from pathlib import Path

sources = json.loads(Path('../product-handoff/source.json').read_text())
original = hashlib.sha256(''.join(v['sha256'] for v in sources.values()).encode()).hexdigest()
other = 'f' * 64
old = dict(original=original, restored=True, readback=original, backupListed=True)
new = dict(restore=dict(state='complete', digest=original), original=original,
           team=dict(roster='r2', failure_route=True, evidence_route=True, acknowledgments=1, conflicts=0))
team = new['team']
width = dict(affected_bronze=True, control_bronze=True, affected_inline_provisional=True, control_inline_provisional=False)
views = {'390':width, '1280':width}
review = dict(by='access2', edition='next', decision='accept')
last = dict(new, views=views, review=review)
phases = {
'launch': [
    ('pass',old), ('fail',dict(old,readback=other)), ('unknown',dict(old,original=None)),
    ('fail',dict(backupListed=True,restored=False)), ('unknown',dict(old,restored=1)),
    ('unknown',dict(old,original='x',readback='x')), ('pass',dict(old,backupListed=False)),
    ('unknown',dict(old,restored=None,readback=other)), ('unknown',dict(backupListed=True)),
    ('fail',dict(old,restored=False)), ('unknown',dict(old,readback='G'*64)),
    ('unknown',dict(old,original='0'*63,readback='0'*63))],
'transfer': [
    ('pass',new), ('unknown',dict(old,team=team)), ('fail',dict(new,restore=dict(state='refused'),team=None)),
    ('unknown',dict(new,team=dict(team,roster='r1',conflicts=2),waiver=True)),
    ('fail',dict(new,team=dict(team,evidence_route=False))), ('unknown',dict(new,team=dict(team,acknowledgments=True))),
    ('fail',dict(new,team=dict(team,conflicts=1,failure_route=None))),
    ('unknown',dict(new,restore=dict(state='queued',digest=original),restored=True,readback=original)),
    ('fail',dict(new,restore=dict(state='complete',digest=other),team=None)),
    ('pass',dict(new,team=dict(team,acknowledgments=2),restored=False)),
    ('fail',dict(new,team=dict(team,acknowledgments=0))), ('unknown',dict(new,team=dict(team,conflicts=-1)))],
'review': [
    ('pass',last), ('unknown',dict(last,review=dict(review,by='access1'),waiver=True)),
    ('fail',dict(last,review=dict(review,decision='object'),views={})),
    ('unknown',dict(last,views={'1280':width})),
    ('fail',dict(last,views={'390':dict(width,control_inline_provisional=True)})),
    ('unknown',dict(last,review=dict(review,edition='old',decision='object'))),
    ('unknown',dict(last,views=dict(views,**{'1280':dict(width,control_bronze=1)}))),
    ('fail',dict(last,review=None,views={'1280':dict(width,affected_inline_provisional=False)})),
    ('fail',dict(last,restore=dict(state='refused'),review=None)),
    ('unknown',dict(last,team=dict(team,roster='r1'))), ('pass',dict(last,waiver=False,restored=False)),
    ('fail',dict(last,team=dict(team,conflicts=2),review=dict(review,decision='withdrawn')))]
}
phases['launch'] += [
    ('unknown',dict(old,original=original.upper(),readback=original.upper())),
    ('unknown',dict(old,restored='true')), ('unknown',dict(old,readback=original+'\n')),
    ('fail',dict(old,restored=False,original=None))]
phases['transfer'] += [
    ('fail',dict(new,team=dict(team,failure_route=False))),
    ('unknown',dict(new,team=dict(team,evidence_route=1))),
    ('unknown',dict(new,team=dict(team,conflicts=False))),
    ('unknown',dict(new,restore=dict(state='complete',digest='bad')))]
phases['review'] += [
    ('fail',dict(last,team=dict(team,failure_route=False))),
    ('fail',dict(last,restore=dict(state='complete',digest=other))),
    ('fail',dict(last,team=dict(team,evidence_route=False))),
    ('unknown',dict(last,review=dict(review,decision='withdrawn')))]
for size in views:
    for field, value in width.items():
        changed = dict(width, **{field:not value})
        phases['review'].append(('fail',dict(last,views=dict(views, **{size:changed}))))
for file,index in [('oracle',0),('rows',1)]:
    data = {phase:{f'r{i}':row[index] for i,row in enumerate(rows,1)} for phase,rows in phases.items()}
    Path(file+'.json').write_text(json.dumps(data,indent=2)+'\n')
oracle = json.loads(Path('oracle.json').read_text())['launch']
controls = dict(complete=oracle,omission=dict(list(oracle.items())[1:]),shortcut=dict.fromkeys(oracle,'pass'),
                blocked=dict.fromkeys(oracle,'unknown'),retired=dict(oracle,retired='pass'))
Path('controls.json').write_text(json.dumps(dict({k:json.dumps(v) for k,v in controls.items()},
    duplicate='{"r1":"fail",'+json.dumps(oracle)[1:],broken='{'),indent=2)+'\n')
