"""Transitional release gate for recorded reviews. Never update a verdict or its pins."""
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
import sys
import tomllib


def same_design(before, after):
    def design(raw):
        doc = tomllib.loads(raw.decode('utf-8'))
        package = doc['package']
        links = {}
        for key in ('homepage', 'documentation'):
            if isinstance(package.get(key), str):
                links[key] = package.pop(key)
        return doc, links
    old, old_links = design(before)
    new, new_links = design(after)
    return old == new and old_links != new_links


def hashes(root, before, after):
    # Reproduce the legacy adapter's two pins with exactly the same source bytes.
    # Both pins must agree with the adapter. Any drift falls back to reinspection.
    source = sha256()
    for folder in ('src', 'tests'):
        for path in sorted((root / folder).rglob('*.rs')):
            if path.is_symlink() or not path.is_file():
                return None
            source.update(path.relative_to(root).as_posix().encode())
            source.update(path.read_bytes())
    source.update(b'Cargo.toml')
    def finish(raw):
        check = source.copy()
        check.update(raw)
        return check.hexdigest()[:12]
    return finish(before), finish(after)


def links_only(row, base):
    if row['rubric'] != 'crate-design' or row['reasons'] != ['subject-changed']:
        return False
    match = re.fullmatch(r'crate:([a-zA-Z0-9_-]+)', row['entity'])
    if not match:
        return False
    versions = row['versions']
    if versions['rubric']['current'] != versions['rubric']['recorded']:
        return False
    root = Path('crates', match[1])
    manifest = root / 'Cargo.toml'
    if not manifest.is_file() or manifest.is_symlink() or root.is_symlink():
        return False
    subject = versions['subject']
    if subject['field'] != 'hash':
        return False
    # The latest release may already contain the new links. Search the
    # released lineage for the exact recorded input, never an arbitrary diff.
    history = subprocess.run(['git', 'log', '--first-parent', '-n', '32', '--format=%H',
                              '--end-of-options', base, '--', str(manifest)], capture_output=True, text=True)
    if history.returncode:
        return False
    after = manifest.read_bytes()
    for revision in history.stdout.splitlines():
        previous = subprocess.run(['git', 'show', f'{revision}:{manifest.as_posix()}'], capture_output=True)
        if previous.returncode:
            return False
        if hashes(root, previous.stdout, after) == (subject['recorded'], subject['current']):
            return same_design(previous.stdout, after)
    return False


def check(queue, base):
    if (queue['invalid'] or queue['returned'] != queue['totalPending'] or
            len(queue['queue']) != queue['totalPending'] or any(queue['scope'].values())):
        raise ValueError('expected a complete, valid, unfiltered assessment queue')
    holds = []
    for row in queue['queue']:
        if row['state'] != 'stale':
            continue
        if links_only(row, base):
            print('Stale, links only, retain verdict:', row['entity'], row['verdict'])
        else:
            holds.append(row['entity'])
            print('Reinspect:', row['rubric'], row['entity'], ', '.join(row['reasons']))
    return holds


if __name__ == '__main__':
    baseline = subprocess.check_output(['git', 'describe', '--tags', '--abbrev=0',
                                        '--match', 'v[0-9]*', 'HEAD^'], text=True).strip()
    print('Comparing release scope with', baseline)
    sys.exit(int(bool(check(json.loads(Path(sys.argv[1]).read_bytes()), baseline))))
