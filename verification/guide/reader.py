"""Offline reading views. No network, scripts or raw HTML from the handbook."""
from html import escape
import json
from pathlib import Path


def threshold(rule):
    if isinstance(rule, dict):
        return f"at least {rule['min']}" if 'min' in rule else f"at most {rule['max']}"
    return json.dumps(rule)


def observation(item):
    reason = ' '.join(item['reasons']) or item.get('basis', '')
    return f"{item['date']} · {item['status'].upper()} · {item['subject']} · {reason}"


def authority(g):
    if 'trial' not in g:
        return ''
    label = {'report': 'Reporting target', 'gate': 'Proposed gate', 'review': 'Independent review'}[g['trial']]
    return f'{label} · Foundation trial. Check .seikika/STANDARD.md for current portal policy.'


def markdown(page):
    g, c, d = (page[key] for key in ('guide', 'clause', 'contract'))
    lines = [f"# {g['title']} ({page['slug']})", g['chapter'], authority(g), c['must'], f"Owner — {g['owner']}", g['scope'],
             c['why'], f"Repair — {c['fix']}", f"Reopen — {g['reopen']}"]
    if 'matched' in page:
        lines.append("Matched — " + ', '.join(page['matched']))
    if 'trial' in g:
        lines.append('Original repair instructions refer to the trial checkout. For this repository use the current handbook and portal procedures.')
    lines += ['## Worked examples only']
    for x in g['examples']:
        lines.append(f"**{x['expect']}** — {x['situation']} {x['reason']}\n\n`{json.dumps(x['facts'])}`")
    lines += ['## Evidence', d['id'], d['procedure']]
    for k, desc in d['fields'].items():
        lines.append(f"- `{k}` requires `{threshold(c['require'][k])}` — {desc}")
    lines += [d['insufficient'], d['unknown'], '## Trusted local observations']
    lines += [observation(item) for item in page['observations']] or ['None supplied.']
    lines += ['## Decision notes'] + [f"{x['date']} — {x['decision']}" for x in g['history']]
    lines += ['Related — ' + ', '.join(g['related']), c['id'], page['source'], g['clause'],
              g['contract'], g['implementation'], f"Clause SHA-256 — {page['sha256']['clause']}"]
    return '\n\n'.join(lines) + '\n'


def details(label, body):
    return f'<details><summary>{label}</summary>{body}</details>'


def article(page, pages, number, links):
    g, c, d = (page[key] for key in ('guide', 'clause', 'contract'))
    e = escape
    slug = page['slug']
    out = [f'<article id="{slug}" tabindex="-1"><header><small>{e(g["chapter"])} · {number:02} / {len(pages):02}</small>',
           f'<p>{e(authority(g))}</p><h1>{e(g["title"])}</h1><p class="lead">{e(c["must"])}</p>',
           f'<p class="owner">Owned by {e(g["owner"])}</p></header>',
           f'<section><h2>Why it matters</h2><p>{e(c["why"])}</p>',
           f'<h3>Where it applies</h3><p>{e(g["scope"])}</p>',
           f'<h3>How to put it right</h3><p>{e(c["fix"])}</p>',
           ('<p>These instructions refer to the original trial checkout. In this repository, run '
            '<code>mise -C verification run handbook</code> to test the definition. Consult '
            '<code>.seikika/STANDARD.md</code> for the active checks and fixes.</p>' if 'trial' in g else ''),
           '</section>',
           '<section><h2>Try the decision</h2><p>Worked examples · No live result implied</p>']
    for x in g['examples']:
        tag = x['expect']
        facts = e(json.dumps(x['facts'], indent=2))
        out.append(f'<div class="case {tag}"><b>{tag.upper()}</b><div><strong>{e(x["situation"])}</strong>'
                   f'<p>{e(x["reason"])}</p>{details("Example facts", f"<pre>{facts}</pre>")}</div></div>')
    out += [f'</section><section><h2>What counts as evidence</h2><code>{e(d["id"])}</code>',
            f'<p>{e(d["procedure"])}</p><h3>Insufficient</h3><p>{e(d["insufficient"])}</p>',
            f'<h3>When to withhold a fact</h3><p>{e(d["unknown"])}</p><dl>']
    for key, meaning in d['fields'].items():
        rule = e(threshold(c['require'][key]))
        out.append(f'<dt><code>{e(key)}</code> · {rule}</dt><dd>{e(meaning)}</dd>')
    out += ['</dl></section><section><h2>Verification history</h2>']
    if not page['observations']:
        out.append('<p>No observation supplied. Product status is unknown.</p>')
    else:
        out.append('<p>Local receipts rechecked against the supplied files. Dates supplied by the operator.</p>')
        for item in page['observations']:
            out.append(details(e(observation(item)), '<pre>' + e(json.dumps(item, indent=2)) + '</pre>'))
    out.append('<h2>Decision notes</h2><p>Context only · No sign-off implied</p>')
    for item in g['history']:
        out.append(f'<p><time>{e(item["date"])}</time> · {e(item["decision"])}</p>')
    out.append(f'<aside><h3>Reopen the decision</h3>{e(g["reopen"])}</aside></section>')
    out.append('<section><h2>Sources and implementation</h2>')
    for field, value in [('Portable ID', c['id']), ('Clause', g['clause']), ('Guide', page['source']),
                         ('Contract', g['contract']), ('Evidence reference' if 'trial' in g else 'Implementation', g['implementation']),
                         ('Applies to', ', '.join(g['paths']))]:
        out.append(f'<p>{field}<br><code>{e(value)}</code></p>')
    out.append(details('Source editions', '<pre>' + e(json.dumps(page['sha256'], indent=2)) + '</pre>'))
    if links:
        out.append('<h3>Current portal rules</h3><p>Related policy may use different thresholds or scope.</p>')
        for anchor, label in links:
            out.append(f'<a class="related" href="policy.html#{e(anchor)}">{e(label)} →</a>')
    if g['related']:
        out.append('<h3>Related reading</h3>')
        for key in g['related']:
            out.append(f'<a class="related" href="#{key}">{e(pages[key]["guide"]["title"])} →</a>')
    return ''.join(out) + '</section><a href="#contents">↑ All standards</a></article>'


def render(pages, backlinks=None):
    css = Path(__file__).with_name('reader.css').read_text()
    links = '<a href="policy.html">Maintainer policy →</a>' if backlinks else ''
    chapter = None
    for i, (s, p) in enumerate(pages.items(), 1):
        if p['guide']['chapter'] != chapter:
            chapter = p['guide']['chapter']
            links += f'<h3>{escape(chapter)}</h3>'
        links += f'<a href="#{s}"><span>{i:02}</span>{escape(p["guide"]["title"])}</a>'
    articles = ''.join(article(p, pages, i, (backlinks or {}).get(p['slug'], [])) for i, p in enumerate(pages.values(), 1))
    highlights = ''.join(f'body:has(#{s}:target) nav a[href="#{s}"]' + '{background:#245650;color:white}'
                         for s in pages)
    return f"""<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'">
<title>Standards handbook</title><style>{css}{highlights}</style></head>
<body><nav id="contents" aria-label="Standards"><small>FIELD GUIDE</small>
<h2>Standards<br>handbook</h2><a href="#first-guide">Skip to reading ↓</a>{links}</nav><main id="first-guide" tabindex="-1">{articles}</main></body></html>"""
