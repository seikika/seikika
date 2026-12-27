"""Download each file that search.py found, at its commit. Private repositories are left out.

Usage: python3 -I fetch.py DATA_DIR
"""

import collections
import concurrent.futures
import hashlib
import json
import pathlib
import sys
import urllib.parse
import urllib.request


def fetch(entry, raw):
    if entry["private"] is not False:
        return "private"
    target = raw / (hashlib.sha1(f"{entry['repo']}\t{entry['path']}".encode()).hexdigest()[:16] + ".yaml")
    if target.exists():
        return "present"
    url = f"https://raw.githubusercontent.com/{entry['repo']}/{entry['ref']}/{urllib.parse.quote(entry['path'])}"
    reason = ""
    for _ in range(3):
        try:
            with urllib.request.urlopen(url, timeout=20) as response:
                target.write_bytes(response.read(2_000_000))
            return "fetched"
        except OSError as error:
            reason = str(error)[:60]
    return reason


def main():
    data = pathlib.Path(sys.argv[1])
    raw = data / "raw"
    raw.mkdir(exist_ok=True)
    entries = json.loads((data / "search.json").read_text())
    with concurrent.futures.ThreadPoolExecutor(12) as pool:
        print(collections.Counter(pool.map(lambda e: fetch(e, raw), entries)))


if __name__ == "__main__":
    main()
