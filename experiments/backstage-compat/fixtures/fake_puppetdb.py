#!/usr/bin/env python3
"""A stand-in PuppetDB: answers GET /pdb/query/v4/factsets with fixtures/puppetdb-factsets.json,
the endpoint @backstage/plugin-catalog-backend-module-puppetdb reads. Usage: fake_puppetdb.py PORT [FILE]"""
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

FILE = Path(sys.argv[2]) if len(sys.argv) > 2 else Path(__file__).with_name("puppetdb-factsets.json")


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        if not self.path.startswith("/pdb/query/v4/factsets"):
            self.send_error(404)
            return
        body = FILE.read_bytes()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *args):
        pass


ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), Handler).serve_forever()
