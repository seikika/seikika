#!/usr/bin/env python3
"""Link the added Backstage guide where Backstage's own docs send an administrator of a new app."""

import pathlib
import sys

docs = pathlib.Path(sys.argv[1])
LINKS = [
    (
        "getting-started/index.md",
        "  - [Configuring a database](./config/database.md)\n",
        "  - [Set up a portal over existing catalog files](./catalog-files.md)\n",
    ),
    (
        "features/software-catalog/configuration.md",
        "### Local File (`type: file`) Configurations\n",
        "\nTo serve a directory of repositories that already hold descriptor files, see\n"
        "[Set up a portal over existing catalog files](../../getting-started/catalog-files.md).\n",
    ),
]
for name, after, link in LINKS:
    page = docs / name
    text = page.read_text()
    if text.count(after) != 1:
        sys.exit(f"{name}: no single place for the link")
    page.write_text(text.replace(after, after + link))
