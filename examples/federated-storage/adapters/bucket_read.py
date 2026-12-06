#!/usr/bin/env python3
"""Print the newest object under a key in a directory that stands in for an object-store
bucket (`<bucket>/<key>` or the highest-numbered `<bucket>/<key>.<n>`). A real adapter would be
`aws s3 cp s3://bucket/key -` or `gcloud storage cat`; the parent only needs the bytes on stdout.
"""

import pathlib
import sys

bucket, key = pathlib.Path(sys.argv[1]), sys.argv[2]
versions = sorted(bucket.glob(f"{key}.*"), key=lambda p: int(p.suffix[1:]))
target = versions[-1] if versions else bucket / key
if not target.is_file():
    sys.exit(f"no object {key} in {bucket}")
sys.stdout.buffer.write(target.read_bytes())
