"""Maintainer policy. Schedule work from the handbook, never from a command in a clause."""
from collections import Counter
from datetime import date
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess

from catalog import matches, require

# Local policy. Unclassified controls default to professional review.
HUMAN = {'security-review', 'permissions', 'release-advisories', 'release-learning',
         'experience', 'design-panel', 'product-excellence', 'agreement', 'exceptions'}
CRITICAL = {'security-review', 'permissions', 'release-advisories', 'evidence-boundaries',
            'module-review', 'policy-replay', 'behavior', 'supply-chain'}
SENSORS = {'publication', 'layout', 'focus', 'restore', 'partial', 'refusal', 'preview'}
COST = {'sensor': 0, 'agent': 5, 'human': 20}


def options(sub):
    p = sub.add_parser('inspect', help='plan inspections for a committed revision')
    p.add_argument('--phase', choices=['change', 'sample', 'release', 'incident'], required=True)
    p.add_argument('--base', help='previous revision, e.g. last shipped tag for release')
    p.add_argument('--history', type=Path)
    p.add_argument('--day', type=date.fromisoformat, default=date.today())
    p.add_argument('--agent-minutes', type=int, default=30)
    p.add_argument('--human-minutes', type=int, default=20)
    p.add_argument('--incident', action='append', default=[], metavar='SLUG')
    p.add_argument('--case', help='incident identifier for a separate review subject')
    p.add_argument('--enforce', action='store_true', help='fail on a hold')


def lane(slug, guide):
    if slug in HUMAN:
        return 'human'
    if slug in SENSORS or guide.get('trial') in ('gate', 'report'):
        return 'sensor'
    return 'agent'


def rotation(pages, week):
    # Each lane has its own round robin. One complete period visits every control.
    selected = set()
    for role in ('agent', 'human'):
        pool = sorted(s for s, p in pages.items() if lane(s, p['guide']) == role)
        if pool:
            selected.add(pool[week % len(pool)])
    return selected


def plan(pages, revision, changed, phase, day, minutes, incidents, case=None):
    require(all(v >= 0 for v in minutes.values()), 'negative budget')
    require(bool(incidents) == (phase == 'incident'), 'incident phase requires affected slugs')
    require(set(incidents) <= pages.keys(), 'unknown incident slug')
    require((case is None and not incidents) or
            (incidents and case and re.fullmatch(r'[A-Za-z0-9._-]{1,100}', case)), 'use --case ID for incidents')
    sample = rotation(pages, day.toordinal() // 7) if phase == 'sample' else set()
    unmapped = set(changed)
    # The local subject is an exact Git commit ID with a single final newline.
    subject = sha256((revision + '\n' + (f'incident {case}\n' if case else '')).encode()).hexdigest()
    rows = []
    for slug, page in pages.items():
        g = page['guide']
        paths = sorted(path for path in changed if matches(page, path))
        unmapped.difference_update(paths)
        role = lane(slug, g)
        why = []
        if paths:
            why.append('changed')
        if slug in sample:
            why.append('rotation')
        if slug in incidents:
            why.append('incident')
            role = 'human'
        if phase == 'release' and slug in {'release-advisories', 'security-review', 'behavior'}:
            why.append('release')
        if role == 'sensor' and phase in ('sample', 'release'):
            why.append('routine')
        if not why:
            continue
        required = (slug in incidents or (phase == 'release' and
                    (slug in CRITICAL or g.get('trial') == 'gate')))
        current = [r for r in page['observations'] if r.get('subject_sha256') == subject
                   and r['edition'] == page['sha256']['clause'] and r['date'] <= day.isoformat()]
        outcomes = {r['status'] for r in current}
        status = 'fail' if 'fail' in outcomes else 'pass' if outcomes == {'pass'} else 'unknown'
        rows.append(dict(slug=slug, clause=page['clause']['id'], edition=page['sha256']['clause'],
                         title=g['title'], owner=g['owner'], role=role, required=required,
                         reasons=why, paths=paths, status=status, receipts=current,
                         excluded=len(page['observations']) - len(current), guide=page['source']))
    rows.sort(key=lambda row: (not row['required'], row['status'] != 'fail',
                               'rotation' not in row['reasons'], row['slug']))
    left = minutes.copy()
    for row in rows:
        role = row['role']
        if row['status'] == 'pass':
            row['work'] = 'verified'
        elif role == 'sensor':
            row['work'] = 'measure' if row['status'] == 'unknown' else 'repair'
        elif left[role] >= COST[role]:
            left[role] -= COST[role]
            row['work'] = 'review' if row['status'] == 'unknown' else 'investigate'
        else:
            row['work'] = 'deferred'
    holds = [r['slug'] for r in rows if r['required'] and r['status'] != 'pass']
    if unmapped and phase == 'release':
        holds.append('unmapped-scope')
    return dict(phase=phase, case=case, revision=revision, day=day.isoformat(), subjectSha256=subject,
                minutes=minutes, remaining=left, estimate=COST, holds=holds,
                counts=Counter(r['work'] for r in rows), outside=len(pages)-len(rows),
                unmapped=sorted(unmapped), inspections=rows)


def run(root, pages, args):
    def git(*arguments):
        return subprocess.check_output(['git', *arguments], cwd=root)
    revision = git('rev-parse', 'HEAD').decode().strip()
    require(bool(args.base) == (args.phase in ('change', 'release')), 'set --base for change and release only')
    changed = []
    if args.base:
        base = git('rev-parse', '--verify', '--end-of-options', args.base + '^{commit}').decode().strip()
        changed = git('diff', '--name-only', '-z', '--no-renames', base, revision, '--').decode().split('\0')[:-1]
    result = plan(pages, revision, changed, args.phase, args.day,
                  {'agent': args.agent_minutes, 'human': args.human_minutes}, args.incident, args.case)
    if args.base:
        result['base'] = base
    print(json.dumps(result, indent=2))
    return int(args.enforce and bool(result['holds']))
