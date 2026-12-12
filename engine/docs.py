"""Publish clause views from compiled data and route Open Code Review guidance."""
from html import escape
import json
import re
from pathlib import Path
from urllib.parse import quote


def fmt(value):
    return json.dumps(value, ensure_ascii=False, allow_nan=False)


def prose_html(text):
    """Render paragraph breaks, ordinary backtick spans and fenced code in author prose."""
    # Escape author text before adding the handful of supported HTML elements.
    blocks = []
    paragraph = []
    code = []

    def flush():
        if paragraph:
            lines = escape("\n".join(paragraph))
            spans = re.sub(r"`([^`\n]+)`", r"<code>\1</code>", lines)
            blocks.append("<p>" + spans + "</p>")
            paragraph.clear()

    in_fence = False
    for line in text.splitlines():
        if (line.strip() == "```" if in_fence else re.fullmatch(r"```[\w.+-]*", line.strip())):
            if in_fence:
                blocks.append("<pre><code>" + escape("\n".join(code)) + "</code></pre>")
                code.clear()
            else:
                flush()
            in_fence = not in_fence
        elif in_fence:
            code.append(line)
        elif line.strip():
            paragraph.append(line)
        else:
            flush()
    if in_fence:
        blocks.append("<pre><code>" + escape("\n".join(code)) + "</code></pre>")
    flush()
    return "".join(blocks)


def notes(c, origin, contract):
    applies = c["applies"]
    qualifiers = [f"{k} = {fmt(v)}" for k, v in sorted(applies["labels"].items())]
    scope = f"{applies['kind']} during " + ", ".join(applies["phases"])
    if qualifiers:
        scope += " with " + ", ".join(qualifiers)
    yield "Applies to", scope
    yield "Rationale", c["rationale"]
    yield "Evidence", f"{c['contract']}. {contract['description']}"
    yield "Contract digest", origin["contractDigest"]
    for term in c["check"]["all"]:
        field = contract["fields"][term["field"]]
        operators = {"eq": "=", "gt": ">", "gte": "≥", "lt": "<", "lte": "≤"}
        yield "Check", (f"{term['field']} {operators[term['op']]} {fmt(term['value'])} "
                        f"({field['type']}, {field['unit']}). {field['description']}")
    yield "On failure", c["fix"]


def fragment(clause_id):
    # The DOM id is the canonical clause id. Encode the delimiter when it is in a URL.
    return "#" + quote(clause_id, safe="")


def clause_links(c, origin):
    for key, label in (("requires", "Prerequisites"), ("seeAlso", "Related clauses")):
        if c[key]:
            yield label, [(target, "standard.html" + fragment(target)) for target in c[key]]
    description = (f"{origin['package']} {origin['version']} · {origin['file']}, "
                   f"line {origin['line']} ({origin['pointer']})")
    yield "Definition", [(description, quote(origin["file"], safe="/"))]


def md_clause_links(c, origin, prefix):
    lines = []
    for label, links in clause_links(c, origin):
        items = ", ".join(f"[{text}]({prefix}{url})" for text, url in links)
        lines.append(f"- **{label}** — {items}")
    return lines


def render(bundle, dest: Path):
    title = " · ".join(p["title"] for _, p in sorted(bundle["packages"].items()))
    md = [f"# {title}", ""]
    nested_md = md.copy()
    html = ["<!doctype html><html lang='en'><meta charset='utf-8'>", f"<title>{escape(title)}</title>",
            "<style>body{max-width:60rem;margin:3rem auto;padding:0 1rem;font:1rem/1.55 system-ui;color:#162a35}section{margin:3rem 0}h2,p,dd{overflow-wrap:anywhere}dt{font-weight:650}dd p{margin:.25rem 0}pre{white-space:pre-wrap;overflow-wrap:anywhere}dd{margin:0 0 .7rem}@media print{h2{break-after:avoid}body{margin:0;max-width:none}}</style>",
            f"<main><h1>{escape(title)}</h1>"]
    for key in sorted(bundle["clauses"]):
        c = bundle["clauses"][key]
        o = bundle["origins"][key]
        for rows, prefix in ((md, ""), (nested_md, "../../")):
            url = prefix + "standard.html" + fragment(key)
            rows.extend([f"## {c['title']}", "", f"[`{key}`]({url}) · {c['must']}", ""])
        html += [f'<section id="{escape(key, quote=True)}"><h2>{escape(c["title"])}</h2>'
                 f'<a href="{fragment(key)}"><code>{escape(key)}</code></a>{prose_html(c["must"])}<dl>']
        for name, value in notes(c, o, bundle["contracts"][c["contract"]]):
            for rows in (md, nested_md):
                rows.append(f"- **{name}** — {value}")
            html.append(f"<dt>{escape(name)}</dt><dd>{prose_html(value)}</dd>")
        md.extend(md_clause_links(c, o, ""))
        nested_md.extend(md_clause_links(c, o, "../../"))
        for label, links in clause_links(c, o):
            items = ", ".join(f'<a href="{escape(url, quote=True)}">{escape(text)}</a>' for text, url in links)
            html.append(f"<dt>{escape(label)}</dt><dd>{items}</dd>")
        html.append("</dl>")
        if c["links"]:
            for rows in (md, nested_md):
                rows.extend(["", *[f"- <{url}>" for url in c["links"]]])
            html.append("<ul>" + "".join(f'<li><a href="{escape(url, quote=True)}">{escape(url)}</a></li>' for url in c["links"]) + "</ul>")
        html.append("</section>")
        md.append("")
        nested_md.append("")
    fields_md = ["## Contract fields", "", "The receipt supplies every declared field, including fields unused by an individual comparison.", ""]
    html.append("<h2>Contract fields</h2><p>The receipt supplies every declared field, including fields unused by an individual comparison.</p>")
    for ref, contract in sorted(bundle["contracts"].items()):
        fields_md.extend([f"### {ref}", "", contract["description"], ""])
        html.append(f"<h3>{escape(ref)}</h3>{prose_html(contract['description'])}<dl>")
        for field, schema in contract["fields"].items():
            text = f"{schema['type']} ({schema['unit']}). {schema['description']}"
            fields_md.append(f"- `{field}` — {text}")
            html.append(f"<dt>{escape(field)}</dt><dd>{escape(text)}</dd>")
        fields_md.append("")
        html.append("</dl>")
    (dest/"standard.html").write_text("\n".join(html)+"\n</main></html>\n")
    document = "\n".join(md + fields_md)
    nested_document = "\n".join(nested_md + fields_md)
    (dest/"standard.md").write_text(document)
    guide = ("Identify the enrolled subject, revision, phase and labels independently. "
             "Run `python3 validate.py --subject SUBJECT.json --receipts RECEIPTS.json` at the bundle root. "
             "Cite the clause ID, source location, receipt producer, and source artifact for findings. "
             "For blocked clauses, report the prerequisite IDs and the raw observation. "
             "For unknown clauses, request the missing enrollment fact or evidence. "
             "For failed clauses, use the clause’s remediation. Treat seeAlso links as context.")
    (dest/"agent.md").write_text("# Assess an enrolled subject\n\n"+guide+"\n\n"+document)
    (dest/"SKILL.md").write_text("---\nname: assess-portable-standards\ndescription: Assess an enrolled subject against the portable standards in this bundle.\n---\n\n# Assess the standard\n\n"+guide+"\n\n[Read all clause requirements](agent.md)\n")
    ocr = dest/".opencodereview"
    (ocr/"rules").mkdir(parents=True, exist_ok=True)
    (ocr/"rule.json").write_text(json.dumps({"rules": [{"path": "**/*", "rule": ".opencodereview/rules/standards.md"}]}, indent=2)+"\n")
    (ocr/"rules"/"standards.md").write_text("# Review affected subjects\n\nIdentify the changed component and phase. "
            "Use the matching scope below. Review the original measurement and flag missing receipts or unresolved prerequisites. "
            "Report the origin pointer and concrete remediation with each finding.\n\n"+guide+"\n\n"+nested_document)
