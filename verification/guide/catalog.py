"""Local handbook adoption and observations. The portable reader has no dependency on this module."""
import datetime
from hashlib import sha256
from pathlib import Path
import re
import runpy

import yaml

HERE = Path(__file__).resolve().parent
REF = runpy.run_path(str(HERE.parents[1] / 'openclausespec/reference.py'))
POLICY = HERE.parents[1] / 'standards/publication.yaml'


def require(condition, why):
    if not condition:
        raise ValueError(why)


def text(value):
    return isinstance(value, str) and value.strip() and 'TODO' not in value


def local(root, name):
    require(text(name) and '\\' not in name and not Path(name).is_absolute()
            and all(part not in ('', '.', '..') for part in name.removesuffix('/').split('/')),
            f'expected checkout-relative path, got {name!r}')
    path = root / name
    require(path.resolve().is_relative_to(root), f'outside checkout: {name}')
    return path


def decode(node):
    if isinstance(node, yaml.SequenceNode):
        return [decode(item) for item in node.value]
    if isinstance(node, yaml.MappingNode):
        return REF['unique_object']([(REF['yaml_value'](k), decode(v)) for k, v in node.value])
    return REF['yaml_value'](node)


def load(path):
    raw = path.read_text(encoding='utf-8')
    loader = REF['CoreLoader']
    require(not any(isinstance(t, (yaml.tokens.AliasToken, yaml.tokens.AnchorToken,
                                    yaml.tokens.TagToken, yaml.tokens.DirectiveToken))
                    for t in yaml.scan(raw, Loader=loader)), f'unsupported YAML in {path}')
    return decode(yaml.compose(raw, Loader=loader))


def keys(obj, names):
    require(isinstance(obj, dict) and obj.keys() == set(names.split()), f'expected fields {names}')


def slug_ok(slug):
    return isinstance(slug, str) and slug not in ('contents', 'first-guide') and re.fullmatch('[a-z][a-z0-9-]*', slug)


def validate_context(root, g, slugs, slug):
    require(isinstance(g, dict), 'expected guide mapping')
    g.setdefault('chapter', 'Handbook')
    require(text(g['chapter']), 'missing chapter')
    if 'trial' in g:
        require(g['trial'] in ('gate', 'report', 'review'), 'unknown trial disposition')
    keys(g, ('trial ' if 'trial' in g else '') + 'chapter title clause contract owner paths scope implementation reopen related history examples')
    for name in ('title', 'owner', 'scope', 'reopen'):
        require(text(g[name]), f'fill in {name}')
    require(local(root, g['implementation']).is_file(), 'implementation missing')
    require(isinstance(g['paths'], list) and g['paths'], 'no selectors')
    for selector in g['paths']:
        local(root, selector)
    links = g['related']
    require(isinstance(links, list) and all(slug_ok(s) for s in links)
            and len(set(links)) == len(links) and set(links) <= slugs - {slug}, 'bad related guide')
    require(isinstance(g['history'], list) and g['history'], 'missing history')
    for event in g['history']:
        keys(event, 'date decision')
        datetime.date.fromisoformat(event['date'])
        require(text(event['decision']), 'missing decision')


def inspect(root, slug, slugs, policy, definitions):
    source = f'standards/{slug}.guide.yaml'
    guide = local(root, source)
    g = load(guide)
    validate_context(root, g, slugs, slug)
    clause = local(root, g['clause'])
    contract = local(root, g['contract'])
    c = REF['load_clause'](clause.read_bytes())
    if contract not in definitions:
        definitions[contract] = load(contract)
    d = definitions[contract]
    keys(d, 'id fields procedure insufficient unknown')
    require(isinstance(d['fields'], dict), 'field dictionary required')
    defined = (c['evidence'] == d['id'] and c['require'].keys() <= d['fields'].keys()
               and all(text(s) for s in [d['procedure'], d['insufficient'], d['unknown'], *d['fields'].values()]))
    outcomes, disagreements = set(), 0
    require(isinstance(g['examples'], list), 'expected example list')
    for ex in g['examples']:
        keys(ex, 'situation facts expect reason')
        require(text(ex['situation']) and text(ex['reason']), 'explain the example')
        facts = ex['facts']
        require(REF['valid_facts'](facts) and facts.keys() <= c['require'].keys(), 'unknown example field')
        for name, value in facts.items():
            require(isinstance(c['require'][name], bool) == isinstance(value, bool), f'wrong type for {name}')
        observed = REF['decide'](c['require'], facts)
        if observed == ex['expect']:
            outcomes.add(observed)
        else:
            disagreements += 1
    facts = dict(context_present=True, contract_defined=defined,
                 outcomes_demonstrated=len(outcomes), disagreements=disagreements)
    status = REF['decide'](policy['require'], facts)
    edition = {name: sha256(path.read_bytes()).hexdigest() for name, path in
               [('clause', clause), ('contract', contract), ('guide', guide)]}
    return dict(slug=slug, source=source, guide=g, clause=c, contract=d, sha256=edition,
                publication=dict(id=policy['id'], status=status, facts=facts), observations=[])


def catalog(root):
    roster = load(local(root, 'standards/adopted.yaml'))
    require(isinstance(roster, list) and roster and all(map(slug_ok, roster)), 'invalid adoption list')
    files = {p.name.removesuffix('.guide.yaml') for p in (root / 'standards').glob('*.guide.yaml')}
    require(len(roster) == len(set(roster)) and files == set(roster),
            f'adoption list and guides differ: {files ^ set(roster)}')
    policy = REF['load_clause'](POLICY.read_bytes())
    pages, ids, contracts, definitions, types = {}, set(), {}, {}, {}
    for slug in roster:
        try:
            page = inspect(root, slug, files, policy, definitions)
            c = page['clause']
            require(c['id'] not in ids, 'duplicate clause')
            ids.add(c['id'])
            prev = contracts.setdefault(c['evidence'], page['sha256']['contract'])
            require(prev == page['sha256']['contract'], 'conflicting contract editions')
            for key, rule in c['require'].items():
                flag = type(rule) is bool
                require(types.setdefault((c['evidence'], key), flag) == flag,
                        f'conflicting type for shared observation {key}')
            pages[slug] = page
        except (OSError, TypeError, ValueError, AttributeError, yaml.YAMLError) as e:
            raise ValueError(f'{slug}: {e}') from e
    # Retain the digest of the entire shared contract. A reader sees the
    # fields that actually decide this clause, never a sibling's thresholds.
    for page in pages.values():
        contract, clause = page['contract'], page['clause']
        fields = {k: v for k, v in contract['fields'].items() if k in clause['require']}
        page['contract'] = dict(contract, fields=fields)
    return pages


def matches(page, path):
    g = page['guide']
    selectors = [page['source'], g['clause'], g['contract'], g['implementation'], *g['paths']]
    return [p for p in dict.fromkeys(selectors) if path == p or (p.endswith('/') and path.startswith(p))]
