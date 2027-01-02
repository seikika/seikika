"""Maintainer policy. Schedule work from the handbook, never from a command in a clause."""
from collections import Counter
from datetime import date, datetime, timezone
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess

from catalog import REF, matches, require

# Local policy. Unclassified controls default to professional review.
HUMAN = {'security-review', 'permissions', 'release-advisories', 'release-learning',
         'experience', 'design-panel', 'product-excellence', 'agreement', 'exceptions'}
CRITICAL = {'security-review', 'permissions', 'release-advisories', 'evidence-boundaries',
            'module-review', 'policy-replay', 'behavior', 'supply-chain'}
SENSORS = {'publication', 'layout', 'focus', 'restore', 'partial', 'refusal', 'preview'}
COST = {'sensor': 0, 'agent': 5, 'human': 20}


def options(sub):
    p = sub.add_parser('inspect', help='plan inspections for a committed revision')
    p.add_argument('--phase', choices=['change', 'sample', 'audit', 'release', 'incident'], required=True)
    p.add_argument('--base', help='previous revision, e.g. last shipped tag for release')
    p.add_argument('--history', type=Path)
    p.add_argument('--summary', type=Path, help='write an advisory tracker handoff in Markdown')
    p.add_argument('--day', type=date.fromisoformat, default=datetime.now(timezone.utc).date())
    p.add_argument('--carry', type=Path, help='previous sample plan, for outstanding work only')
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
    # Keep one weekly slot per nonempty lane, adding only enough slots
    # to visit every control in 52 weeks. Allocation still enforces budgets.
    selected = set()
    for role in ('agent', 'human'):
        pool = sorted(s for s, p in pages.items() if lane(s, p['guide']) == role)
        if pool:
            slots = max(52, len(pool))
            start = week * slots // 52
            end = (week + 1) * slots // 52
            selected.update(pool[i % len(pool)] for i in range(start, end))
    return selected


def outstanding(previous, pages, day):
    """Carry demand, never a verdict, across weekly samples."""
    require(isinstance(previous, dict) and previous.get('phase') == 'sample'
            and isinstance(previous.get('inspections'), list), 'expected a sample plan')
    observed = date.fromisoformat(previous['day'])
    require(observed <= day, 'future sample plan')
    backlog = {}
    for row in previous['inspections']:
        if row['role'] == 'sensor' or row['work'] == 'verified':
            continue
        slug = row['slug']
        require(slug in pages and slug not in backlog, f'reconcile outstanding control: {slug}')
        since = date.fromisoformat(row.get('dueSince', previous['day']))
        require(since <= observed, 'invalid due date')
        backlog[slug] = since.isoformat()
    return backlog


def select_receipts(page, subject, day, phase):
    current = []
    for receipt in page['observations']:
        if (receipt.get('subject_sha256') != subject or receipt['edition'] != page['sha256']['clause']
                or receipt['date'] > day.isoformat()):
            continue
        # A new sample requires fresh affirmative evidence. Preserve dissent.
        if receipt['status'] == 'pass':
            if phase == 'sample' and (day - date.fromisoformat(receipt['date'])).days >= 7:
                continue
            if phase == 'audit' and (not receipt.get('independent')
                                     or receipt['date'][:7] != day.isoformat()[:7]):
                continue
        current.append(receipt)
    outcomes = {r['status'] for r in current}
    status = 'fail' if 'fail' in outcomes else 'pass' if outcomes == {'pass'} else 'unknown'
    return status, current


def allocate(rows, minutes):
    rows.sort(key=lambda row: (not row['required'], row['status'] != 'fail',
                               row['dueSince'], not row['critical'], row['slug']))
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
    return left


def plan(pages, revision, changed, phase, day, minutes, incidents, case=None, *, previous=None):
    require(previous is None or phase == 'sample', 'use --carry with sample only')
    backlog = outstanding(previous, pages, day) if previous is not None else {}
    require(all(v >= 0 for v in minutes.values()), 'negative budget')
    require(bool(incidents) == (phase == 'incident'), 'incident phase requires affected slugs')
    require(set(incidents) <= pages.keys(), 'unknown incident slug')
    require((case is None and not incidents) or
            (incidents and case and re.fullmatch(r'[A-Za-z0-9._-]{1,100}', case)), 'use --case ID for incidents')
    sample = rotation(pages, (day.toordinal() - 1) // 7) if phase == 'sample' else set()
    # Reinspect one high-consequence control each calendar month, including sensors.
    audit = None
    if phase == 'audit':
        pool = sorted(CRITICAL & pages.keys())
        require(bool(pool), 'no critical controls to audit')
        audit = pool[(day.year * 12 + day.month - 1) % len(pool)]
    unmapped = set(changed)
    # The local subject is an exact Git commit ID with a single final newline.
    suffix = f'incident {case}\n' if case else f'audit {day:%Y-%m}\n' if audit else ''
    subject = sha256((revision + '\n' + suffix).encode()).hexdigest()
    rows = []
    for slug, page in pages.items():
        g = page['guide']
        paths = sorted(path for path in changed if matches(page, path))
        unmapped.difference_update(paths)
        role = lane(slug, g)
        sensor = role == 'sensor'
        why = []
        if paths:
            why.append('changed')
        if slug in sample:
            why.append('rotation')
        if slug in backlog:
            why.append('carry')
        if slug == audit:
            why.append('independent-audit')
            role = 'human'
        if slug in incidents:
            why.append('incident')
            role = 'human'
        if phase == 'release' and slug in {'release-advisories', 'security-review', 'behavior'}:
            why.append('release')
        if sensor and phase in ('change', 'sample', 'release'):
            why.append('routine')
        if not why:
            continue
        required = (slug in incidents or slug == audit or (phase == 'release' and
                    (slug in CRITICAL or g.get('trial') == 'gate')))
        status, current = select_receipts(page, subject, day, phase)
        if status == 'fail' and slug in CRITICAL and role == 'sensor':
            why.append('failed-critical-sensor')
            role = 'human'
            required = True
        rows.append(dict(slug=slug, clause=page['clause']['id'], edition=page['sha256']['clause'],
                         evidence=page['clause']['evidence'], contract=g['contract'],
                         require=page['clause']['require'], title=g['title'], owner=g['owner'], role=role, required=required,
                         dueSince=backlog.get(slug, day.isoformat()), critical=slug in CRITICAL,
                         reasons=why, paths=paths, status=status, receipts=current,
                         excluded=len(page['observations']) - len(current), guide=page['source']))
    left = allocate(rows, minutes)
    demand = {role: sum(COST[role] for row in rows if row['role'] == role and row['status'] != 'pass')
              for role in minutes}
    holds = [r['slug'] for r in rows if r['required'] and r['status'] != 'pass']
    if unmapped and phase == 'release':
        holds.append('unmapped-scope')
    return dict(phase=phase, case=case, revision=revision, day=day.isoformat(), subjectSha256=subject,
                demandMinutes=demand, minutes=minutes, remaining=left, estimate=COST, holds=holds,
                counts=Counter(r['work'] for r in rows), outside=len(pages)-len(rows),
                unmapped=sorted(unmapped), inspections=rows)


def handoff(result):
    """A copyable view of outstanding judgments. Keep the JSON as the complete record."""
    rows = result['inspections']
    work = [r for r in rows if r['work'] != 'verified' and
            (r['role'] != 'sensor' or r['status'] == 'fail' or r['required'])]
    counts = Counter(r['work'] for r in rows)
    lines = [
        '## Inspection handoff', '',
        f"Revision `{result['revision']}` · {result['phase']} · {result['day']}", '',
        f"{len(rows)} in scope · {result['outside']} outside · {len(result['unmapped'])} unmapped paths",
        f"{counts['verified']} verified · {counts['measure']} to measure · {counts['deferred']} deferred",
        f"{len(result['holds'])} holds · {len(work) - counts['deferred']} active owner actions", '',
        'Estimated effort and remaining budget in minutes', '',
        *[f"- {role} · {demand} needed · {result['remaining'][role]} remaining"
          for role, demand in result['demandMinutes'].items()], '',
        'Unknown evidence needs investigation. This plan grants no approval.',
        'Keep assignments in the tracker. Record the reviewer, evidence, disposition and superseded decision there.',
        'See the accompanying JSON for all subjects, holds, excluded evidence and estimated effort.', '',
    ]
    if 'unmapped-scope' in result['holds']:
        lines.extend(['**Release hold · unmapped-scope**. Maintainers must assign the unclassified paths '
                      'in the JSON report to a scope owner before release.', ''])
    # Code spans prevent owner names, incident IDs and titles from becoming markup.
    def inert(value):
        return '`' + ' '.join(value.replace('`', "'").split()) + '`'
    for r in work:
        case = r['slug'] + ('/' + result['case'] if result['case'] else '')
        lines.extend([
            f"- {inert(r['owner'])} · {inert(case)} · {r['work']} ({r['status']})"
            + (' · required' if r['required'] else ''),
            f"  - {inert(r['title'])} · due since {r['dueSince']}",
            f"  - {inert(r['clause'])} · edition {inert(r['edition'])}",
            f"  - Evidence {inert(r['evidence'])} · {len(r['paths'])} affected paths",
        ])
    return '\n'.join(lines) + '\n'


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
                  {'agent': args.agent_minutes, 'human': args.human_minutes}, args.incident, args.case,
                  previous=REF['read_json'](args.carry.read_bytes()) if args.carry else None)
    if args.base:
        result['base'] = base
    if args.summary:
        args.summary.write_text(handoff(result), encoding='utf-8')
    print(json.dumps(result, indent=2))
    return int(args.enforce and bool(result['holds']))
