"""Check the handbook itself and challenge producer meaning independently of verdicts."""
import csv
import gzip
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from catalog import HERE, REF, catalog, require
from portal import check_links, rubric_text, validate_definitions

ROOT = HERE.parents[1]
CLI = Path(sys.argv[1]).resolve()
GUIDE = [sys.executable, '-B', HERE]


def run(*args, code=0, **kwargs):
    proc = subprocess.run(args, capture_output=True, text=True, **kwargs)
    require(proc.returncode == code, f'{args}: {proc.stdout} {proc.stderr}')
    return proc.stdout


def test_review_portal():
    criterion = dict(name='repair', question='Can I fix it?', guidance='Try the documented command.',
                     examples=[dict(verdict='fail', case='Missing task', reason='The command fails.')])
    rubric = dict(name='instructions', kind='Practice', description='Check the guide.', criteria=[criterion])
    report = dict(scorecards={}, rubrics={'instructions': rubric})
    validate_definitions(report, 'review')
    require('Missing task' in rubric_text(rubric), 'missing review example')
    for broken in ({}, {'instructions': dict(rubric, criteria=[dict(criterion, examples=[])])}):
        try:
            validate_definitions(dict(report, rubrics=broken), 'review')
        except ValueError:
            continue
        raise AssertionError('accepted an empty portal or incomplete rubric')


def test_links():
    docs = {'index.html': '<a href="policy.html#rule">Policy</a>', 'policy.html': '<section id="rule"></section>'}
    check_links(docs)
    for broken in ('', '<i id="rule"></i><b id="rule"></b>', '<a id="rule" href="missing.html">Guide</a>'):
        try:
            check_links({**docs, 'policy.html': broken})
        except ValueError:
            continue
        raise AssertionError(f'accepted broken reading path {broken}')


def test_behavior(pages):
    """Each adopted comparison must independently reject a near miss."""
    rules = REF['load_clause']((HERE.parent / 'standards/behavior.yaml').read_bytes())['require']
    tested = 0
    for page in pages.values():
        examples = page['guide']['examples']
        accepted = next(case['facts'] for case in examples if case['expect'] == 'pass')
        trials = [(case['facts'], case['expect']) for case in examples]
        for name, value in accepted.items():
            rule = page['clause']['require'][name]
            if isinstance(rule, dict):
                bad = rule['min'] - 1 if 'min' in rule else rule['max'] + 1
                require(0 <= bad < 2**64, f'no counterexample for {name}')
            elif type(value) is bool:
                bad = not value
            else:
                bad = 0 if value else 1
            trials.append(({**accepted, name: bad}, 'fail'))
            trials.append(({k: v for k, v in accepted.items() if k != name}, 'unknown'))
            tested += 1
        facts, missing = REF['measure'](page['clause']['require'], trials)
        require(REF['decide'](rules, facts) == 'pass', (page['slug'], missing, facts))
    print(f'{tested} individual near misses and {tested} missing observations checked')


def test_publication(tmp):
    pages = catalog(ROOT)
    test_behavior(pages)
    require({'publication', 'experience', 'recovery', 'ownership', 'provisional', 'producer', 'reading', 'design-panel'} <= pages.keys(),
            'review required handbook coverage')
    published = [p['guide']['clause'] for p in pages.values()]
    foundation = ROOT / 'verification/standards'
    with (foundation / 'inventory.tsv').open() as stream:
        rows = list(csv.DictReader(stream, delimiter='\t'))
    enrolled = {p['slug'] for p in pages.values() if 'trial' in p['guide']}
    require(len(rows) == len(enrolled) and {r['clause'] for r in rows} == enrolled
            == {p.stem for p in foundation.glob('*.yaml')}, 'foundation adoption drift')
    for row in rows:
        page = pages[row['clause']]
        require(page['guide']['clause'] == f"verification/standards/{row['clause']}.yaml"
                and page['guide']['trial'] == row['mode'] and page['contract']['id'] == row['evidence'],
                f"inventory mismatch for {row['clause']}")
    product = {str(p.relative_to(ROOT)) for p in (ROOT / 'verification/product').rglob('*.yaml')}
    require(product == {p for p in published if p.startswith('verification/product/')},
            'complete the product handbook for every current definition')
    require(pages['focus']['sha256']['contract'] == pages['restore']['sha256']['contract'],
            'keyboard actions must share the search contract')
    for page in pages.values():
        require(page['contract']['fields'].keys() == page['clause']['require'].keys(),
                'a sibling requirement leaked into the guide')
        require(page['publication']['status'] == 'pass', page)
        for case in page['guide']['examples']:
            require(REF['evaluate']((ROOT / page['guide']['clause']).read_bytes(),
                                   json.dumps(case['facts']).encode()) == case['expect'], case)
    base = [*GUIDE, '--root', ROOT]
    run(*base, 'init', 'first-guide', 'standards/reading.yaml', code=1)
    # Independently chosen positive, overlapping, neighboring and future paths.
    routing = {
        'npm/report-ui/new.ts': {'design-panel', 'experience-quality', 'product-excellence', 'provisional', 'ownership', 'focus', 'layout', 'restore'},
        'npm/ui-kit/Next.vue': {'design-panel', 'experience-quality', 'product-excellence'},
        'verification/guide/reader.css': {'design-panel', 'experience-quality', 'product-excellence', 'publication', 'reading', 'experience', 'python-clean', 'python-line-report', 'python-line-coverage'},
        'verification/guide/recover.py': {'publication', 'recovery', 'experience', 'reading', 'producer',
                                          'python-clean', 'python-line-coverage', 'python-line-report'},
        'experiments/next/README.md': {'experience', 'benchmark-design', 'benchmark-results',
                                       'benchmark-protocol', 'benchmark-execution'},
        'AGENTS.md': {'publication', 'agent-guidance', 'documentation', 'secret-hygiene',
                      'change-review', 'decision-guard', 'metadata-placement', 'broad-review'},
    }
    routing['npm/report-ui/src/new.ts'] = routing['npm/report-ui/new.ts'] | {'metadata-placement', 'page-intent'}
    for path, expected in routing.items():
        found = json.loads(run(*base, 'find', path, '--json'))
        require({p['slug'] for p in found} == expected, f'review applicability at {path}')
        for page in found:
            require(page.pop('matched') and page == pages[page['slug']], 'discovery dropped context')
    require('[]' == run(*base, 'find', 'npm/report-ui-other/a', '--json', code=2).strip(), 'prefix leak')
    run(*base, 'find', '../other', code=1)
    run(*base, 'find', '/tmp', code=1)
    (tmp / "standards").mkdir(exist_ok=True)
    for page in pages.values():
        for key in ('clause', 'implementation', 'contract'):
            path = page['guide'][key]
            (tmp / path).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / path, tmp / path)
        shutil.copyfile(ROOT / page['source'], tmp / page['source'])
    shutil.copyfile(ROOT / 'standards/adopted.yaml', tmp / 'standards/adopted.yaml')
    base = [*GUIDE, '--root', tmp]
    run(*base, 'check')
    search = json.loads(run(*base, 'list', 'focus_on_editable_search', '--json'))
    require([hit['slug'] for hit in search] == ['focus'], 'search must follow the reader projection')
    duplicate = tmp / 'standards/another.contract.yaml'
    duplicate.write_bytes((tmp / 'standards/doc-search.contract.yaml').read_bytes() + b'\n')
    focus = tmp / 'standards/focus.guide.yaml'
    saved = focus.read_text()
    focus.write_text(saved.replace('doc-search.contract.yaml', 'another.contract.yaml'))
    run(*base, 'check', code=1)
    focus.write_text(saved)
    (tmp / 'escape').symlink_to(ROOT, target_is_directory=True)
    run(*base, 'find', 'escape/AGENTS.md', code=1)
    source = tmp / 'standards/publication.guide.yaml'
    contract = tmp / 'standards/publication.contract.yaml'
    content = contract.read_text()
    for old, new in [('context_present:', 'missing:'), ('inspection/v1', 'inspection/v2')]:
        require(old in content, old)
        contract.write_text(content.replace(old, new))
        run(*base, 'check', code=1)
    contract.write_text(content)
    original = source.read_text()
    for key, bad in [('expect: unknown', 'expect: pass'), ('related: [reading', 'related: [typo'),
                     ('context_present: true', 'context_present: 1'), ('title:', 'title: A\ntitle:'),
                     ('owner:', 'owner: TODO'), ('reopen:', 'renamed:')]:
        require(key in original, key)
        source.write_text(original.replace(key, bad))
        run(*base, 'check', code=1)
    source.write_text(original.replace('Teach the next', '<script>alert(1)</script> Teach the next'))
    out = tmp / 'guide.html'
    run(*base, 'build', '--out', out)
    require('&lt;script&gt;' in out.read_text() and '<script>' not in out.read_text(), 'escaping')
    run(*base, 'build', '--out', out, code=1)
    source.unlink()
    run(*base, 'check', code=1)
    run(*base, 'init', 'sample', 'standards/recovery.yaml')
    run(*base, 'init', 'sample', 'standards/recovery.yaml', code=1)
    run(*base, 'init', '../escape', 'standards/recovery.yaml', code=1)


def exercise(tmp):
    clause = ROOT / 'standards/recovery.yaml'
    profile = ROOT / 'standards/recovery.contract.yaml'
    ledger, seen = [], {}
    samples = [('exact', b'a\x00b', b'a\x00b', {'restored': True, 'identical': True}, 'pass'),
               ('stale', b'a\x00b', b'a\x00c', {'restored': True, 'identical': False}, 'fail'),
               ('missing', b'a', None, {'restored': False}, 'fail'),
               ('unbound', None, b'z', {'restored': True}, 'unknown')]
    for case, original, data, expected, verdict in samples:
        folder = tmp / case
        folder.mkdir()
        if original is not None:
            (folder / 'original').write_bytes(original)
        if data is not None:
            (folder / 'backup').write_bytes(data)
            (folder / 'backup.gz').write_bytes(gzip.compress(data, mtime=0))
        for name in ('copy', 'gzip', 'listing'):
            command = [sys.executable, '-B', HERE / 'recover.py', name]
            if name == 'listing':
                # A well-typed proxy that never attempts the restore.
                command = [sys.executable, '-c', """
import os, json
from pathlib import Path
ok = (Path(os.environ['SEIKIKA_SUBJECT'])/'backup').is_file()
print(json.dumps(dict(predicateType='https://seikika.com/evidence/export-restore/v1',
                      predicate=dict(restored=ok, identical=ok))))
"""]
            dest = tmp / f'{case}-{name}.json'
            run(CLI, 'measure', folder, '--profile', profile, '--save', dest, '--', *command)
            facts = json.loads(dest.read_bytes())['predicate']
            seen.setdefault(name, []).append(facts == expected)
            if name != 'listing':
                ledger.append(dict(slug='recovery', date='2026-12-13', subject=case, receipt=dest.name,
                                   edition=hashlib.sha256(clause.read_bytes()).hexdigest()))
            elif case == 'stale':
                report = json.loads(run(CLI, 'verify', clause, folder, dest, '--profile', profile, '--json'))
                require(report['status'] == 'pass' and facts != expected, 'proxy counterexample')
    admission = REF['load_clause']((ROOT / 'standards/producer.yaml').read_bytes())
    fields = ('success_preserved', 'counterexample_rejected', 'failure_preserved', 'boundary_preserved')
    admitted = {k: REF['decide'](admission['require'], dict(zip(fields, v, strict=True)))
                for k, v in seen.items()}
    require(admitted == {'copy': 'pass', 'gzip': 'pass', 'listing': 'fail'}, admitted)
    print('Producer qualification', admitted)
    path = tmp / 'history.json'
    path.write_text(json.dumps(ledger))

    def replay():
        return json.loads(run(*GUIDE, '--root', ROOT, 'show', 'recovery', '--history', path, '--json',
                              env=dict(os.environ, VERIFY=str(CLI))))['observations']

    require([x['status'] for x in replay()] == [s[-1] for s in samples for _ in range(2)], 'wrong replay')
    (tmp / 'exact/backup').write_bytes(b'changed')
    ledger[2]['edition'] = '0' * 64
    path.write_text(json.dumps(ledger))
    require(all(i['status'] == 'unknown' for i in replay()[:3]), 'stale history survived')
    run(CLI, 'verify', clause, tmp / 'stale', tmp / 'stale-copy.json', '--profile', clause, code=2)
    print('Producer agreement with the independent oracle', seen)


def test_audit(tmp):
    command = [*GUIDE, '--root', ROOT, 'inspect', '--day', '2026-12-14', '--phase', 'audit']
    plan = json.loads(run(*command))
    row, = plan['inspections']
    subject = tmp / 'audit'
    receipt = tmp / 'audit.json'
    history = tmp / 'reviews.json'
    subject.write_bytes((plan['revision'] + '\naudit 2026-12\n').encode())
    # Synthetic facts exercise attribution and binding only.
    payload = json.dumps(dict(predicateType=row['evidence'], predicate=row['require']))
    run(CLI, 'measure', subject, '--profile', ROOT / row['contract'], '--save', receipt,
        '--', sys.executable, '-c', 'import sys;print(sys.argv[1])', payload)
    record = dict(subject=subject.name, receipt=receipt.name, edition=row['edition'],
                  date=plan['day'], slug=row['slug'])
    for reviewer, expected in [(None, 1), (' ALICE ', 1), ('bob', 0)]:
        if reviewer:
            record['review'] = dict(author='alice', reviewer=reviewer)
        history.write_text(json.dumps([record]))
        admitted = json.loads(run(*command, '--history', history, '--enforce',
                                  env=dict(os.environ, VERIFY=str(CLI)), code=expected))
        require(bool(admitted['holds']) == bool(expected), 'incorrect audit attribution')


with tempfile.TemporaryDirectory() as folder:
    test_links()
    test_review_portal()
    test_audit(Path(folder))
    test_publication(Path(folder))
    exercise(Path(folder))
print('Handbook adoption, decisions, routing, drafting, publication and stale evidence checked')
