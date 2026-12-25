"""Read compiled maintainer policy without translating portal expressions into portable clauses."""
from html import escape
from html.parser import HTMLParser
import json
from pathlib import Path
import re
import subprocess
import tempfile

from catalog import HERE, load, require, text
from reader import render


def portals(root):
    yield '.seikika'
    for path in sorted((root / '.seikika').glob('*/seikika.yaml')):
        # The comparison snapshot shares the filename and contains records only.
        if path.parent.name != 'comparisons':
            yield path.parent.relative_to(root).as_posix()


def validate_definitions(report, location):
    require(report['scorecards'] or report['rubrics'], f'{location} has no scorecards or rubrics')
    for rubric in report['rubrics'].values():
        require(rubric['criteria'] and all(c.get('question') and c.get('guidance') and c.get('examples')
                for c in rubric['criteria']), f"incomplete rubric {rubric['name']}")


def compile_reference(root, pages):
    require(root == HERE.parents[1], 'build the portal reference from the trusted maintainer checkout')
    topics = load(root / 'standards/portal-links.yaml')
    result = {}
    covered = set()
    for location in portals(root):
        with tempfile.TemporaryDirectory() as folder:
            verdict = Path(folder) / 'verdict.json'
            proc = subprocess.run(['seikika', 'report', location, '--fixtures', '-o', 'web',
                                   '--out', folder, '--verdict', verdict], cwd=root,
                                  capture_output=True, text=True)
            # Fixtures intentionally omit real checkout files. The report's
            # machine verdict distinguishes missing coverage from an error.
            decision = json.loads(verdict.read_bytes()) if verdict.is_file() else {}
            if proc.returncode and not (proc.returncode == 1 and decision.get('result') == 'incomplete'
                                        and decision.get('mode') == 'report'):
                raise ValueError(f'{location} fixture export failed ({proc.returncode}): {proc.stderr[:500]}')
            report = json.loads((Path(folder) / 'report.json').read_bytes())
        validate_definitions(report, location)
        cards = report['scorecards']
        for name, card in cards.items():
            slugs = topics.get(name)
            require(isinstance(slugs, list) and slugs and set(slugs) <= pages.keys()
                    and len(slugs) == len(set(slugs)), f'review handbook links for {name}')
            covered.add(name)
            card['reading'] = slugs
            require((card['track'] is None or card['track'] in report['tracks']) and card['rules'], f'incomplete card {name}')
            for rule_id, rule in card['rules'].items():
                require(all(text(rule.get(k)) for k in ('rationale', 'check', 'fix', 'basis', 'level')),
                        f'incomplete rule {name}/{rule_id}')
                # Include at most one documented example of each observed outcome.
                # A fixture score is never a current result for the user's checkout.
                examples = {}
                for subject, score in sorted(report['scores'].get(name, {}).items()):
                    status = score.get('rules', {}).get(rule_id)
                    if status and status not in examples:
                        examples[status] = dict(subject=subject, evidence=score.get('evidence', {}).get(rule_id, []))
                rule['fixtures'] = examples
        # A snapshot also contains standings, entities and current exceptions.
        # Keep only the authored definitions and clearly labeled fixture examples.
        campaigns = {key: {k: c[k] for k in ('title', 'description', 'owner', 'track', 'start', 'end',
                                              'targetPercent', 'includes', 'draft')}
                     for key, c in report['campaigns'].items()}
        require(report['portalName'] not in result, f'duplicate portal at {location}')
        result[report['portalName']] = dict(fixtureVerdict=decision['result'], source=location, title=report['portal'], tracks=report['tracks'],
                                            scorecards=cards, rubrics=report['rubrics'], campaigns=campaigns)
    require(covered == topics.keys(), f'remove obsolete reading links {topics.keys() - covered}')
    return result


def esc(value):
    return '' if value is None else escape(str(value))


def sources(item):
    return ' · '.join(f'<a href="{esc(link["url"])}">{esc(link["title"])}</a>'
                      for link in item.get('links', []) if link['url'].startswith('https://'))


def rule_text(anchor, name, rule):
    body = [f'<h4 id="{anchor}-rule-{esc(name)}">{esc(name)} · {esc(rule["level"])} · {esc(rule["basis"])}</h4>',
            f'<strong>{esc(rule.get("title"))}</strong><p>{esc(rule["rationale"])}</p><pre>{esc(rule["check"])}</pre>',
            f'<p><strong>Repair</strong> {esc(rule["fix"])}</p>', sources(rule)]
    for status, example in rule['fixtures'].items():
        facts = ' · '.join(str(x) for x in example['evidence'])
        body.append(f'<p class="sample">Fixture {esc(status)} · {esc(example["subject"])} {esc(facts)}</p>')
    if not rule['fixtures']:
        body.append('<p>No example outcome in this fixture run. Current compliance is unknown.</p>')
    return ''.join(body)


def rubric_text(rubric):
    body = [f'<h3>{esc(rubric["name"])} · {esc(rubric["kind"])}</h3>',
            f'<p>{esc(rubric["description"])}</p>', sources(rubric)]
    for c in rubric['criteria']:
        revision = f' · revision {esc(c["revision"])}' if c.get('revision') else ''
        body += [f'<h4>{esc(c["name"])}{revision}</h4>',
                 f'<strong>{esc(c["question"])}</strong><p>{esc(c["guidance"])}</p>']
        for x in c['examples']:
            body.append(f'<p class="sample">{esc(x["verdict"])} · {esc(x["case"])} {esc(x["reason"])}</p>')
    return ''.join(body)


def reference_html(reference, pages):
    nav, body, backlinks = [], [], {slug: [] for slug in pages}
    for portal, data in reference.items():
        require(re.fullmatch('[a-z0-9-]+', portal), 'invalid portal name')
        nav.append(f'<h2>{esc(data["title"])}</h2>')
        body.append(f'<h2>{esc(data["title"])}</h2><code>{esc(data["source"])}</code>')
        body.append(f'<p>Fixture run · {esc(data["fixtureVerdict"])}. Current compliance is unknown.</p>')
        groups = list(data['tracks'].items())
        if any(c['track'] is None for c in data['scorecards'].values()):
            groups.append((None, None))
        for key, track in groups:
            if track:
                anchor = esc(portal + '-track-' + key)
                nav.append(f'<a href="#{anchor}">{esc(track["title"])}</a>')
                body.append(f'<h2 id="{anchor}">{esc(track["title"])}</h2><p>{esc(track["description"])}</p>')
                body.append(f'<p>{esc(track["owner"])} {sources(track)}</p>')
            for name, card in data['scorecards'].items():
                if card['track'] != key:
                    continue
                anchor = esc(portal + '-card-' + name)
                title = esc(card['title'])
                nav.append(f'<a class="sub" href="#{anchor}">{title}</a>')
                body += [f'<section id="{anchor}"><h3>{title}</h3>',
                         f'<code>{esc(name)} · {esc(card["kind"])} · {esc(card["owner"])}</code>',
                         f'<p>{esc(card["description"])}</p><p>{esc(card["rationale"])}</p>', sources(card),
                         '<p>Related reading · These links do not imply identical checks.</p>']
                for slug in card['reading']:
                    backlinks[slug].append((portal + '-card-' + name, portal + ' · ' + card['title']))
                    body.append(f'<a class="related" href="index.html#{slug}">{esc(pages[slug]["guide"]["title"])}</a>')
                body.extend(rule_text(anchor, k, v) for k, v in card['rules'].items())
                body.append('<a href="#directory">Return to contents ↑</a></section>')
        for group in ('rubrics', 'campaigns'):
            if not data[group]:
                continue
            title = 'Professional reviews' if group == 'rubrics' else 'Campaign targets'
            nav.append(f'<a href="#{portal}-{group}">{title}</a>')
            body.append(f'<h2 id="{portal}-{group}">{title}</h2>')
            for key, row in data[group].items():
                anchor = esc(portal + '-' + group + '-' + key.split('/')[-1])
                label = row['name'] if group == 'rubrics' else row['title']
                nav.append(f'<a class="sub" href="#{anchor}">{esc(label)}</a>')
                body.append(f'<section id="{anchor}">')
                if group == 'rubrics':
                    body.append(rubric_text(row))
                else:
                    body += [f'<h3>{esc(label)}</h3><p>{esc(row["description"])}</p>',
                             f'<p>{esc(row["owner"])} · {esc(row["start"])} to {esc(row["end"])} · '
                             f'{esc(row["targetPercent"])}% {"· draft" if row["draft"] else ""}</p>']
                    for inc in row['includes']:
                        target = esc(portal + '-card-' + inc['scorecard'])
                        detail = inc.get('atLeast') or ', '.join(inc.get('rules', []))
                        body.append(f'<p><a href="#{target}">{esc(inc["scorecard"])}</a> · {esc(detail)}</p>')
                body.append('</section>')
    css = HERE.joinpath('reader.css').read_text()
    html = f"""<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'">
<title>Maintainer policy reference</title><style>{css}
main {{ padding: 20px; background:white }} nav .sub {{ font-size:.86rem; padding-left:18px }}
h3 {{ font-size:1.4rem }} h4 {{ border-top:1px solid #ccc; padding-top:1rem }}
.sample, pre {{ padding:10px; background:#edf7f1 }}
</style></head><body><nav id="directory"><a href="index.html">← Standards handbook</a>{''.join(nav)}</nav>
<main><h1>Maintainer policy</h1><p>Use the exact expression, level and repair for each portal rule.
Examples come from fixtures. A missing observation cannot establish a current pass.
Campaigns describe targets. To inspect current results, run the portal report on your checkout.</p>
{''.join(body)}</main></body></html>"""
    return html, backlinks


class Directory(HTMLParser):
    """Check local reading paths in the rendered documents, including campaign targets."""

    def __init__(self, html):
        super().__init__()
        self.ids = set()
        self.links = []
        self.feed(html)
        self.close()

    def handle_starttag(self, tag, attrs):
        attributes = dict(attrs)
        if 'id' in attributes:
            anchor = attributes['id']
            require(anchor not in self.ids, f'duplicate anchor {anchor}')
            self.ids.add(anchor)
        if tag == 'a':
            self.links.append(attributes['href'])


def check_links(contents):
    files = {name: Directory(html) for name, html in contents.items() if name.endswith('.html')}
    for name, doc in files.items():
        for link in doc.links:
            if link.startswith('https://'):
                continue
            path, _, anchor = link.partition('#')
            target = files.get(path or name)
            require(target and (not anchor or anchor in target.ids), f'broken link from {name} to {link}')


def publish(root, pages, out):
    reference = compile_reference(root, pages)
    html, backlinks = reference_html(reference, pages)
    contents = {'policy.html': html, 'policy.json': json.dumps(reference, indent=2),
                'index.html': render(pages, backlinks), 'catalog.json': json.dumps(list(pages.values()), indent=2)}
    check_links(contents)
    out.mkdir()
    for name, content in contents.items():
        (out / name).write_text(content, encoding='utf-8')
