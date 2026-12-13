"""Check the assembled Pages artifact against docs/design/site-standards.md."""

import json
import re
import sys
from html.parser import HTMLParser
from pathlib import Path
from xml.etree import ElementTree

ORIGIN = "https://seikika.com"
INDEX = ORIGIN + "/sitemap-index.xml"
NS = "{http://www.sitemaps.org/schemas/sitemap/0.9}"
SITE = Path(__file__).resolve().parents[1]
ROUTES = json.loads((SITE / "src/data/site-routes.json").read_text())
REPORTS = {ROUTES[key].strip("/") for key in ("report", "organization", "previousReport")}


class Page(HTMLParser):
    def __init__(self, html):
        super().__init__()
        self.titles = []
        self.descriptions = []
        self.canonicals = []
        self.directives = set()
        self.schemas = []
        self.links = set()
        self.in_head = False
        self.capture = None
        self.feed(html)
        self.close()

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if tag == "head":
            self.in_head = True
        if tag == "a":
            self.links.add(attrs.get("href"))
        if tag == "script" and attrs.get("type") == "application/ld+json":
            self.capture = self.schemas
            self.schemas.append("")
        if not self.in_head:
            return
        if tag == "title":
            self.capture = self.titles
            self.titles.append("")
        if tag == "link" and "canonical" in attrs.get("rel", "").lower().split():
            self.canonicals.append(attrs.get("href"))
        if tag == "meta":
            name = attrs.get("name", "").lower()
            content = attrs.get("content", "").strip()
            if name == "description":
                self.descriptions.append(content)
            if name in ("robots", "googlebot"):
                self.directives.update(re.split(r"[\s,]+", content.lower()))

    def handle_data(self, data):
        if self.capture is not None:
            self.capture[-1] += data

    def handle_endtag(self, tag):
        if tag in ("title", "script"):
            self.capture = None
        if tag == "head":
            self.in_head = False


def read_head(path):
    # Some standalone reports inline large stylesheets before their robots tag.
    with path.open() as stream:
        html = ""
        while chunk := stream.read(8192):
            start = max(0, len(html) - len("</head>"))
            html += chunk
            end = html.find("</head>", start)
            if end >= 0:
                return Page(html[:end])
    raise ValueError(f"{path}: missing </head>")


def locations(path, root, item):
    tree = ElementTree.parse(path)
    if tree.getroot().tag != NS + root:
        raise ValueError(f"{path}: expected {root} in the sitemap namespace")
    urls = []
    for entry in tree.getroot():
        loc = entry.findall(NS + "loc")
        if entry.tag != NS + item or len(loc) != 1 or not loc[0].text:
            raise ValueError(f"{path}: expected one loc per {item}")
        urls.append(loc[0].text.strip())
    if not urls or len(set(urls)) != len(urls):
        raise ValueError(f"{path}: empty or duplicate sitemap entries")
    return urls


def sitemap(dist):
    urls = set()
    for url in locations(dist / "sitemap-index.xml", "sitemapindex", "sitemap"):
        name = url.removeprefix(ORIGIN + "/")
        if not re.fullmatch(r"sitemap-\d+\.xml", name):
            raise ValueError(f"unexpected sitemap URL {url}")
        for page in locations(dist / name, "urlset", "url"):
            if page in urls:
                raise ValueError(f"{url}: duplicate URL {page}")
            urls.add(page)
    return urls


def audit(dist):
    robots = (dist / "robots.txt").read_text().splitlines()
    if [line.strip() for line in robots if line.strip()] != [
        "User-agent: *",
        "Allow: /",
        f"Sitemap: {INDEX}",
    ]:
        raise ValueError(f"robots.txt: allow all crawlers and advertise {INDEX}")
    listed = sitemap(dist)
    errors = []
    docs = set()
    if not (dist / "next/index.html").is_file() or list((dist / "next").glob("sitemap*.xml")):
        errors.append("next/: expected a preview homepage and no separate sitemap")
    for path in dist.rglob("*.html"):
        if not path.is_file():
            continue
        relative = path.relative_to(dist)
        section = relative.parts[0]
        # Reports can embed megabytes of data. Only inspect the head.
        if section in REPORTS or section == "next":
            page = read_head(path)
            if not page.directives.intersection({"noindex", "none"}):
                errors.append(f"{relative}: missing noindex")
            continue
        if path.name != "index.html" or section in ("action-playground", ROUTES["storybook"].strip("/")):
            continue
        route = "/" + relative.as_posix().removesuffix("index.html")
        url = ORIGIN + route
        docs.add(url)
        page = Page(path.read_text()) if route == "/" else read_head(path)
        if page.canonicals != [url]:
            errors.append(f"{route}: expected one canonical {url}, got {page.canonicals}")
        if len(page.titles) != 1 or not re.fullmatch(r".*\S \| Seikika", page.titles[0].strip()):
            errors.append(f"{route}: expected one branded title")
        if len(page.descriptions) != 1 or not page.descriptions[0]:
            errors.append(f"{route}: expected one nonempty description")
        if page.directives.intersection({"noindex", "none", "nofollow"}):
            errors.append(f"{route}: robots directive blocks indexing or following links")
        if route == "/":
            identity = {"@context": "https://schema.org", "@type": "WebSite", "name": "Seikika", "url": url}
            schemas = [json.loads(data) for data in page.schemas]
            websites = [s for s in schemas if isinstance(s, dict) and s.get("@type") == "WebSite"]
            if len(websites) != 1 or not identity.items() <= websites[0].items():
                errors.append("/: expected one Seikika WebSite JSON-LD record")
            if not {"/start/", "/start/quickstart/"} <= page.links:
                errors.append("/: link to Start and Quickstart with HTML anchors")
    for route in ("/", "/start/", "/start/quickstart/"):
        if ORIGIN + route not in docs:
            errors.append(f"{route}: missing required landing page")
    errors.extend(f"{url}: missing from sitemap" for url in sorted(docs - listed))
    errors.extend(f"{url}: unexpected sitemap entry" for url in sorted(listed - docs))
    if errors:
        raise ValueError(f"{len(errors)} SEO failures\n" + "\n".join(errors[:20]))
    return len(docs)


if __name__ == "__main__":
    try:
        print(f"SEO passed for {audit(SITE / 'dist')} stable documentation URLs")
    except (ValueError, OSError, ElementTree.ParseError) as error:
        sys.exit(str(error))
