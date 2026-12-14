"""Discover local standards, inspect worked decisions and publish an offline handbook."""
import argparse
import datetime
import json
import os
from pathlib import Path
import subprocess
import sys

import yaml

from catalog import REF, catalog, local, matches, require, slug_ok, text
from reader import markdown, render



def draft(root, slug, clause):
    require(slug_ok(slug), 'use a lowercase slug')
    c = REF['load_clause'](local(root, clause).read_bytes())
    companion = f'standards/{slug}.guide.yaml'
    contract = f'standards/{slug}.contract.yaml'
    require(not any(local(root, p).exists() for p in [companion, contract]), 'draft already exists')
    doc = dict(title='TODO decision', clause=clause, contract=contract, owner='TODO owner',
               paths=[clause], scope='TODO scope', implementation='TODO path',
               reopen='TODO when to ask again', related=[],
               history=[dict(date=datetime.date.today().isoformat(), decision='TODO decision')],
               examples=[dict(situation='TODO observation', facts={}, expect=result, reason='TODO reasoning')
                         for result in ('pass', 'fail', 'unknown')])
    definition = dict(id=c['evidence'], procedure='TODO method', insufficient='TODO proxy',
                      unknown='TODO boundary', fields=dict.fromkeys(c['require'], 'TODO definition'))
    for name, obj in [(contract, definition), (companion, doc)]:
        path = local(root, name)
        path.parent.mkdir(exist_ok=True)
        with path.open('x', encoding='utf-8') as out:
            yaml.safe_dump(obj, out, sort_keys=False)
    print(f'Complete {companion} and {contract}, enroll {slug} in standards/adopted.yaml and run check.')


def replay(root, pages, ledger):
    """Only from an operator-selected local ledger. No commands in the content."""
    records = REF['read_json'](ledger.read_bytes())
    require(isinstance(records, list), 'expected a list of local observations')
    for row in records:
        require(isinstance(row, dict) and set(row) - {'review'} == {'slug', 'date', 'subject', 'receipt', 'edition'},
                'expected slug, date, subject, receipt and edition')
        page = pages[row['slug']]
        day = datetime.date.fromisoformat(row['date']).isoformat()
        require(text(row['edition']), 'missing edition')
        item = dict(date=day, subject=row['subject'], receipt=row['receipt'], edition=row['edition'])
        if 'review' in row:
            review = row['review']
            require(isinstance(review, dict) and set(review) == {'author', 'reviewer'}
                    and all(isinstance(v, str) and v.strip() for v in review.values()),
                    'expected author and reviewer identities')
            item['review'] = review
            item['independent'] = len({v.strip().casefold() for v in review.values()}) == 2
        subject, receipt = (local(ledger.resolve().parent, row[k]) for k in ('subject', 'receipt'))
        if page['sha256']['clause'] != row['edition']:
            item.update(status='unknown', reasons=['Earlier clause edition. Reassess the decision.'])
        else:
            g = page['guide']
            proc = subprocess.run([os.environ.get('VERIFY', 'seikika-verify'), 'verify', root / g['clause'],
                                   subject, receipt, '--profile', root / g['contract'], '--json'],
                                  capture_output=True, text=True)
            require(proc.returncode in (0, 1, 2), proc.stderr)
            report = json.loads(proc.stdout)
            result = report['rows'][0]
            item.update(status=report['status'], reasons=result['reasons'], basis=result['basis'],
                        receipt_sha256=result.get('receipt_sha256'), subject_sha256=result.get('expected_sha256'))
        page['observations'].append(item)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--root', type=Path, default=Path.cwd())
    subs = parser.add_subparsers(required=True, dest='action')
    import inspection
    inspection.options(subs)
    portal = subs.add_parser('portal', help='publish the handbook with the compiled internal portal reference')
    portal.add_argument('--out', required=True, type=Path, help='new output directory')
    portal.add_argument('--history', type=Path, help='operator-selected trusted local receipt ledger')
    init = subs.add_parser('init', help='start two sidecars for an existing portable clause')
    init.add_argument('slug')
    init.add_argument('clause')
    for name in ('find', 'show', 'build', 'check', 'export', 'list'):
        sub = subs.add_parser(name)
        if name == 'find':
            sub.add_argument('path')
            sub.add_argument('--brief', action='store_true', help='list matches without full examples')
        if name == 'list':
            sub.add_argument('query', nargs='?', default='', help='search titles, text, fields and identifiers')
        if name == 'show':
            sub.add_argument('slug')
        if name == 'build':
            sub.add_argument('--out', required=True, type=Path)
        elif name != 'export':
            sub.add_argument('--json', action='store_true')
        if name in ('show', 'build'):
            sub.add_argument('--history', type=Path, help='operator-selected trusted local receipt ledger')
    args = parser.parse_args()
    root = args.root.resolve(strict=True)
    if args.action == 'init':
        draft(root, args.slug, args.clause)
        return 0
    pages = catalog(root)
    failed = [s for s, p in pages.items() if p['publication']['status'] != 'pass']
    if args.action == 'check':
        results = {s: p['publication'] for s, p in pages.items()}
        print(json.dumps(results, indent=2) if args.json else '\n'.join(
            f"{s}  {r['status']}  {r['facts']}" for s, r in results.items()))
        return int(bool(failed))
    require(not failed, f'publication failed for {failed}. Run check for details')
    if getattr(args, 'history', None):
        replay(root, pages, args.history)
    if args.action == 'inspect':
        return inspection.run(root, pages, args)
    if args.action == 'portal':
        from portal import publish
        publish(root, pages, args.out)
        return 0
    if args.action == 'export':
        print(json.dumps(list(pages.values()), indent=2))
        return 0
    if args.action == 'build':
        html = render(pages)
        with args.out.open('x', encoding='utf-8') as out:
            out.write(html)
        return 0
    if args.action == 'list':
        selected = [page for page in pages.values()
                    if args.query.casefold() in markdown(page).casefold()]
    elif args.action == 'find':
        local(root, args.path)
        selected = []
        for page in pages.values():
            if selectors := matches(page, args.path):
                selected.append(dict(page, matched=selectors))
        if not selected:
            print('[]' if args.json else 'No matches. Applicability is undecided.')
            return 2
    else:
        require(args.slug in pages, f"choose from {', '.join(pages)}")
        selected = [pages[args.slug]]
    if args.action == 'list' or getattr(args, 'brief', False):
        rows = [dict(slug=p['slug'], title=p['guide']['title'], chapter=p['guide']['chapter'],
                     id=p['clause']['id'], owner=p['guide']['owner'], matched=p.get('matched', []))
                for p in selected]
        print(json.dumps(rows, indent=2) if args.json else '\n'.join(
            f"{r['slug']}  {r['chapter']} · {r['title']}" for r in rows))
        return 0 if rows else 2
    if args.json:
        print(json.dumps(selected if args.action == 'find' else selected[0], indent=2))
    else:
        for page in selected:
            print(markdown(page))
    return 0


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (OSError, subprocess.CalledProcessError, ValueError, TypeError, KeyError, RecursionError, yaml.YAMLError) as e:
        sys.exit(f'handbook: {e}')
