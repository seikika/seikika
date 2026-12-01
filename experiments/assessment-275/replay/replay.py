"""Verify the published ZIP and print its derived brief table as CSV.

Run from a full seikika/seikika Git checkout with Python 3 and PyYAML.
Read-only; reads Git objects and ZIP members without checking them out.
"""
import argparse
import csv
from collections import Counter
from functools import lru_cache
from hashlib import sha256
import io
import json
from pathlib import Path
import subprocess
import sys
from zipfile import ZipFile

import yaml


ARCHIVE_HASH = '16a77e23d6f4bef05c3c107892e13e1697131545bfbbcb533fbe5e403934b8c3'
FIRST = 'b4dd7aebc254a43a188c4d5581352fa67bb8f065'
FINAL = '8b906edfcd096f42a8731dd3ae0fd0c96f55b8bc'
AUTHZ = 'crates/seikika-api/tests/authz.rs'
FIELDS = ('specification', 'implementation', 'tests', 'fixtures', 'ci')


def require(condition, message):
    if not condition:
        raise ValueError(message)


def verified_members(archive):
    require(sha256(archive.read_bytes()).hexdigest() == ARCHIVE_HASH, 'wrong published ZIP')
    with ZipFile(archive) as zipped:
        files = {name: zipped.read(name) for name in zipped.namelist()}
    inventory = {}
    for line in files['SHA256SUMS'].decode().splitlines():
        digest, name = line.split('  ', 1)
        inventory[name] = digest
    require(set(inventory) == files.keys() - {'SHA256SUMS'}, 'unexpected archive inventory')
    for name, digest in inventory.items():
        require(sha256(files[name]).hexdigest() == digest, name)
    raw_index = csv.DictReader(io.StringIO(files['raw-index.csv'].decode()))
    raw_names = set()
    for record in raw_index:
        name = 'raw/' + record['filename']
        raw_names.add(name)
        data = files[name]
        require(len(data) == int(record['bytes']) and sha256(data).hexdigest() == record['sha256'], name)
    require(raw_names == {name for name in files if name.startswith('raw/')}, 'raw inventory')
    return files


@lru_cache(maxsize=None)
def git_blob(revision, path):
    return subprocess.check_output(['git', 'cat-file', 'blob', revision + ':' + path])


def subject_hash(revision, contract, substitutions):
    declaration = json.dumps(contract, sort_keys=True, separators=(',', ':'), ensure_ascii=False)
    h = sha256(declaration.encode())
    for field in FIELDS:
        values = contract[field]
        for value in [values] if isinstance(values, str) else values:
            path = value.split('#', 1)[0]
            # All declared paths exist in these four historical contracts.
            data = substitutions[path] if path in substitutions else git_blob(revision, path)
            h.update(b'\x01' + sha256(data).digest())
    return h.hexdigest()[:12]


def check_git(files):
    # The historical intermediate blob is unreachable from public refs. Reassemble it
    # solely from lines of two publicly committed versions and check its Git object ID.
    before = git_blob(FIRST, AUTHZ).splitlines(keepends=True)
    after = git_blob(FINAL, AUTHZ).splitlines(keepends=True)
    intermediate = b''.join(after[:110] + before[100:139] + after[187:])
    oid = subprocess.check_output(['git', 'hash-object', '--stdin'], input=intermediate).strip()
    require(oid == b'eff249398333e3faeb7bc124ec6a708142233819', 'historical test blob')
    stamps = {}
    for revision in (FIRST, FINAL):
        prefix = 'revisions/' + revision[:8] + '/'
        declarations = git_blob(revision, '.seikika/testing/contracts.yaml')
        require(declarations == files[prefix + 'contracts.yaml'], 'archived declarations')
        contracts = [c for c in yaml.safe_load(declarations) if c['id'].startswith('product-security-')]
        require(len(contracts) == 4, 'contract count')
        for contract in contracts:
            filename = contract['id'] + '.yaml'
            receipt = git_blob(revision, '.seikika/assessments/testing-contract-quality/testing-contract/' + filename)
            require(receipt == files[prefix + filename], 'archived receipt ' + filename)
            saved = yaml.safe_load(receipt)
            digest = subject_hash(revision, contract, {})
            require(digest == saved['subjectHash'], 'subject hash ' + filename)
            stamps.setdefault((saved['entity'], digest), []).append(revision[:8])
            if revision == FINAL and contract['id'] == 'product-security-deployment-defaults':
                require(digest == '374e923320b3', 'final deployment hash')
                require(subject_hash(revision, contract, {AUTHZ: intermediate}) == '2259fb81e6b3',
                        'isolated test file substitution')
    return stamps


def check_cases(files):
    draft = files['raw/257-deployment-defaults-review.txt'].decode()
    draft_rows = yaml.safe_load('verdicts:\n' + draft)['verdicts']
    receipt = yaml.safe_load(files['revisions/b4dd7aeb/product-security-deployment-defaults.yaml'])
    def reason(rows):
        return next(v['reason'] for v in rows if v['criterion'] == 'meaningful-oracles')
    require(reason(draft_rows).replace('The smoke', 'scripts/security-smoke.py', 1)
            == reason(receipt['verdicts']), 'citation-only oracle wording')
    require(b'cites-everything: + meaningful-oracles' in files['raw/257-baseline-frozen'], 'citation failure')
    require(b'left: 404\n right: 503' in files['raw/264-preview-red.log'], 'historical red output')
    require(b'10 passed; 0 failed' in files['raw/264-preview-final-authz-rebuilt.log'], 'rebuilt suite')
    conflicts = [line.rsplit('/', 1)[-1] for line in files['raw/264-merge'].decode().splitlines()
                 if line.startswith('CONFLICT')]
    require(set(conflicts) == {'product-security-deployment-defaults.yaml',
                               'product-security-connector-isolation.yaml'}, 'merge conflicts')
    final = json.loads(files['raw/264-posterr-validated.json'])['rubrics']['testing-contract-quality']
    require(len(final) == 4 and all(r['state'] == 'fresh' and r['verdict'] == 'pass' for r in final),
            'final four receipts')


def brief_rows(files, stamps):
    rows = []
    for name, data in sorted(files.items()):
        if not name.startswith('raw/') or not name.endswith('.json'):
            continue
        brief = json.loads(data)
        if not isinstance(brief, dict) or brief.get('kind') != 'TestingContract' or 'template' not in brief:
            continue
        pair = (brief['entity'], brief['subjectHash'])
        facts = brief['facts']
        rows.append(dict(source=name, entity=pair[0], subjectHash=pair[1], rubricHash=brief['rubricHash'],
                         reviewState=facts['reviewState'], reviewGaps=json.dumps(facts['reviewGaps']),
                         matchingCommittedSubjectHashes=' '.join(stamps.get(pair, []))))
    pairs = {(r['entity'], r['subjectHash']) for r in rows}
    require(len(rows) == 17 and len(pairs) == 12, 'retained briefs')
    require(len({r['rubricHash'] for r in rows}) == 1, 'rubric changed')
    require(Counter(r['reviewState'] for r in rows) == {'stale': 11, 'missing': 4, 'fresh': 2}, 'brief states')
    require(all(r['reviewGaps'] == '[]' for r in rows), 'brief review gaps')
    return rows


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('zip', type=Path)
    files = verified_members(parser.parse_args().zip)
    rows = brief_rows(files, check_git(files))
    check_cases(files)
    writer = csv.DictWriter(sys.stdout, fieldnames=list(rows[0]), lineterminator='\n')
    writer.writeheader()
    writer.writerows(rows)
