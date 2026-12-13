"""Two trusted local demonstration adapters for small fixture files only."""
import gzip
import json
import os
from pathlib import Path
import shutil
import sys
import tempfile


def restore(source, kind):
    with tempfile.TemporaryDirectory() as folder:
        destination = Path(folder) / 'recovered'
        try:
            if kind == 'copy':
                shutil.copyfile(source / 'backup', destination)
            elif kind == 'gzip':
                destination.write_bytes(gzip.decompress((source / 'backup.gz').read_bytes()))
            else:
                raise ValueError('choose copy or gzip')
            actual = destination.read_bytes()
        except (gzip.BadGzipFile, EOFError, FileNotFoundError):
            return dict(restored=False)
        facts = dict(restored=True)
        original = source / 'original'
        if original.is_file():
            facts['identical'] = actual == original.read_bytes()
        return facts


if __name__ == '__main__':
    print(json.dumps(dict(predicateType='https://seikika.com/evidence/export-restore/v1',
                          predicate=restore(Path(os.environ['SEIKIKA_SUBJECT']), sys.argv[1]))))
