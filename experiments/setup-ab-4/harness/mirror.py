#!/usr/bin/env python3
"""Serve this build's programs at the addresses a release would have, and send everything else on to GitHub.

    mirror.py PORT DIRECTORY

`seikika install` reads its downloads from SEIKIKA_RELEASES_URL. The build under test has no release, so its connectors
come from DIRECTORY. OpenFGA has a release, so the machine is redirected to it and downloads it from GitHub itself.
"""

import functools
import http.server
import pathlib
import sys


class Mirror(http.server.SimpleHTTPRequestHandler):
    def do_GET(self):
        if pathlib.Path(self.translate_path(self.path)).exists():
            super().do_GET()
            return
        # A line break would end the header and start another.
        path = self.path.replace("\r", "").replace("\n", "")
        self.send_response(302)
        self.send_header("Location", "https://github.com" + path)
        self.send_header("Content-Length", "0")
        self.end_headers()


if __name__ == "__main__":
    port, directory = sys.argv[1:]
    handler = functools.partial(Mirror, directory=directory)
    http.server.ThreadingHTTPServer(("127.0.0.1", int(port)), handler).serve_forever()
