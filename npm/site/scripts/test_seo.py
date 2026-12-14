"""Run from the checkout with python3 -B npm/site/scripts/test_seo.py."""

import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

from seo import audit


class SearchTest(unittest.TestCase):
    def write(self, name, body):
        path = self.dist / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(body)

    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.dist = Path(temp.name)
        origin = "https://seikika.com"
        ns = 'xmlns="http://www.sitemaps.org/schemas/sitemap/0.9"'
        self.write("robots.txt", f"User-agent: *\nAllow: /\nSitemap: {origin}/sitemap-index.xml")
        self.write(
            "sitemap-index.xml",
            f"<sitemapindex {ns}><sitemap><loc>{origin}/sitemap-0.xml</loc></sitemap></sitemapindex>",
        )
        entries = []
        for route in ("/", "/start/", "/start/quickstart/", "/demo/report/"):
            entries.append(f"<url><loc>{origin}{route}</loc></url>")
            html = f"""<head><title>Guide {route} | Seikika</title>
                <meta content="Read this guide" name="description">
                <link href="{origin}{route}" rel="canonical"></head>"""
            if route == "/":
                html += """<a href="/start/">Start</a><a href="/start/quickstart/">Try it</a>
                    <script type="application/ld+json">{"@type":"WebSite","@context":"https://schema.org",
                    "name":"Seikika","url":"https://seikika.com/"}</script>"""
            self.write(route.lstrip("/") + "index.html", html)
        self.write("sitemap-0.xml", f"<urlset {ns}>{''.join(entries)}</urlset>")
        for route in ("next", "report", "organization-report", "report-hosted"):
            self.write(f"{route}/index.html", '<head><meta name="robots" content="noindex"></head>')

    def test_stable_guides_and_excluded_views(self):
        self.assertEqual(audit(self.dist), 4)

    def test_preview_sitemap(self):
        self.write("next/sitemap-0.xml", "<urlset/>")
        with self.assertRaisesRegex(ValueError, "separate sitemap"):
            audit(self.dist)

    def test_large_head_and_body_directives(self):
        style = "<style>" + " " * 220000 + "</style>"
        tag = '<meta name="robots" content="noindex">'
        self.write("next/index.html", f"<head>{style}{tag}</head>")
        self.assertEqual(audit(self.dist), 4)
        self.write("next/index.html", f"<head>{style}</head><body>{tag}</body>")
        with self.assertRaisesRegex(ValueError, "missing noindex"):
            audit(self.dist)

    def test_regressions(self):
        for file, old, new, error in [
            ("robots.txt", "Allow: /", "Disallow: /", "robots.txt"),
            ("sitemap-index.xml", "seikika.com", "preview.example", "unexpected sitemap"),
            ("sitemap-0.xml", "/demo/report/", "/report/", "missing from sitemap"),
            ("sitemap-0.xml", "/demo/report/", "/next/", "unexpected sitemap entry"),
            ("sitemap-0.xml", "/demo/report/", "/start/", "duplicate"),
            ("index.html", "WebSite", "Thing", "JSON-LD"),
            ("index.html", 'href="/start/"', 'href="#"', "HTML anchors"),
            ("start/index.html", "seikika.com", "preview.example", "canonical"),
            ("start/index.html", "Read this guide", " ", "description"),
            ("start/index.html", "Seikika", "Other", "title"),
            (
                "index.html",
                "</head>",
                '<meta name="Googlebot" content="follow, NOINDEX"></head>',
                "blocks indexing",
            ),
            ("next/index.html", "noindex", "index", "missing noindex"),
            ("organization-report/index.html", "noindex", "index", "missing noindex"),
            ("report/index.html", "noindex", "index", "missing noindex"),
        ]:
            with self.subTest(file=file, error=error):
                path = self.dist / file
                original = path.read_text()
                try:
                    path.write_text(original.replace(old, new))
                    with self.assertRaisesRegex(ValueError, error):
                        audit(self.dist)
                finally:
                    path.write_text(original)


if __name__ == "__main__":
    unittest.main()
